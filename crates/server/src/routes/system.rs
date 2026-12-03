//! System health, discovery (`/.well-known/rustdrive`), telemetry, SSE stream,
//! SMART disks, history, alerts, and connectivity endpoints (Tasks 2.1, 2.12–2.15).

use std::convert::Infallible;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use chrono::{Duration, SecondsFormat, Utc};
use futures_util::Stream;
use rustdrive_core::{AppError, HealthResponse, WellKnownInfo};
use rustdrive_db::{metrics as db_metrics, uploads, users};
use rustdrive_sysmon::{
    AlertRuleView, ConnectivityStatus, DiskInfo, MetricsHistoryPoint, QuickTunnelStatus, SshStatus,
    SystemStats, TailscaleStatus, UpdateAlertsRequest,
};
use serde::Deserialize;
use tokio::sync::Notify;

use crate::error::ApiError;
use crate::middleware::AdminUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    #[serde(default = "default_range")]
    pub range: String,
}

fn default_range() -> String {
    "24h".to_string()
}

pub async fn health(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    let count = users::count_users(&state.db).await?;
    Ok(Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        setup_required: count == 0,
    }))
}

pub async fn well_known(State(state): State<AppState>) -> Json<WellKnownInfo> {
    Json(state.well_known_info().await)
}

async fn current_app_enriched_stats(state: &AppState) -> SystemStats {
    let mut stats = state.sysmon_stats.read().await.clone();
    if let Ok(active_uploads) = uploads::count_active_uploads(&state.db).await {
        stats.app_stats.active_uploads = active_uploads;
    }
    if let Ok((total_users, total_used_bytes)) = users::total_storage_stats(&state.db).await {
        stats.app_stats.total_users = total_users;
        stats.app_stats.total_used_bytes = total_used_bytes;
    }
    stats
}

pub async fn get_system_stats(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<SystemStats>, ApiError> {
    Ok(Json(current_app_enriched_stats(&state).await))
}

struct SseSubscriberGuard {
    counter: Arc<AtomicUsize>,
    notify: Arc<Notify>,
}

impl SseSubscriberGuard {
    fn new(counter: Arc<AtomicUsize>, notify: Arc<Notify>) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        notify.notify_one();
        Self { counter, notify }
    }
}

impl Drop for SseSubscriberGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
        self.notify.notify_one();
    }
}

pub async fn stream_system_stats(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let guard = SseSubscriberGuard::new(
        Arc::clone(&state.sse_subscribers),
        Arc::clone(&state.sse_notify),
    );
    let mut rx = state.sysmon_tx.subscribe();
    let initial = current_app_enriched_stats(&state).await;

    let stream = async_stream::stream! {
        let _guard = guard;
        if let Ok(ev) = Event::default().event("stats").json_data(&initial) {
            yield Ok(ev);
        }
        loop {
            match rx.recv().await {
                Ok(stats) => {
                    if let Ok(ev) = Event::default().event("stats").json_data(&stats) {
                        yield Ok(ev);
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    };

    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub async fn get_system_history(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<Vec<MetricsHistoryPoint>>, ApiError> {
    match q.range.as_str() {
        "24h" => {
            let points = state.sysmon_history.read().await.points_24h();
            Ok(Json(points))
        }
        "7d" | "30d" => {
            let days = if q.range == "7d" { 7 } else { 30 };
            let since =
                (Utc::now() - Duration::days(days)).to_rfc3339_opts(SecondsFormat::Secs, true);
            let rows = db_metrics::query_hourly_metrics(&state.db, &since).await?;
            let points = rows
                .into_iter()
                .map(|r| MetricsHistoryPoint {
                    ts: r.ts,
                    cpu_temp_max: r.cpu_temp_max,
                    cpu_pct_avg: r.cpu_pct_avg,
                    ram_used_pct: r.ram_used_pct,
                    disk_ssd_used_pct: r.disk_ssd_used_pct,
                    disk_hdd_used_pct: r.disk_hdd_used_pct,
                    battery_pct_min: r.battery_pct_min,
                })
                .collect();
            Ok(Json(points))
        }
        _ => {
            Err(AppError::bad_request("INVALID_RANGE", "range must be one of: 24h, 7d, 30d").into())
        }
    }
}

pub async fn get_system_disks(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<DiskInfo>>, ApiError> {
    let stats = state.sysmon_stats.read().await;
    Ok(Json(stats.disks.clone()))
}

pub async fn get_system_alerts(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<AlertRuleView>>, ApiError> {
    let default_topic = state.default_ntfy_topic.read().await.clone();
    let records = db_metrics::list_alert_rules(&state.db).await?;
    let views = records
        .into_iter()
        .map(|r| AlertRuleView {
            id: r.id,
            metric: r.metric,
            threshold: r.threshold,
            duration_sec: r.duration_sec,
            enabled: r.enabled,
            ntfy_topic: r.ntfy_topic.or_else(|| Some(default_topic.clone())),
            cooldown_sec: r.cooldown_sec,
            active: r.active,
            last_triggered_at: r.last_triggered_at,
            last_value: r.last_value,
        })
        .collect();
    Ok(Json(views))
}

pub async fn update_system_alerts(
    State(state): State<AppState>,
    _admin: AdminUser,
    Json(req): Json<UpdateAlertsRequest>,
) -> Result<Json<Vec<AlertRuleView>>, ApiError> {
    let validated_topic = match req.ntfy_topic {
        Some(ref topic) => {
            let valid = rustdrive_sysmon::validate_ntfy_topic(topic)
                .map_err(|e| AppError::bad_request("INVALID_NTFY_TOPIC", e.to_string()))?;
            *state.default_ntfy_topic.write().await = valid.clone();
            Some(valid)
        }
        None => None,
    };

    let patches: Vec<db_metrics::AlertRulePatch> = req
        .rules
        .into_iter()
        .map(|r| db_metrics::AlertRulePatch {
            metric: r.metric,
            threshold: r.threshold,
            duration_sec: r.duration_sec,
            enabled: r.enabled,
            cooldown_sec: r.cooldown_sec,
        })
        .collect();

    let records =
        db_metrics::update_alert_rules(&state.db, validated_topic.as_deref(), &patches).await?;
    let default_topic = state.default_ntfy_topic.read().await.clone();

    let views = records
        .into_iter()
        .map(|r| AlertRuleView {
            id: r.id,
            metric: r.metric,
            threshold: r.threshold,
            duration_sec: r.duration_sec,
            enabled: r.enabled,
            ntfy_topic: r.ntfy_topic.or_else(|| Some(default_topic.clone())),
            cooldown_sec: r.cooldown_sec,
            active: r.active,
            last_triggered_at: r.last_triggered_at,
            last_value: r.last_value,
        })
        .collect();
    Ok(Json(views))
}

pub async fn get_system_connectivity(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<ConnectivityStatus>, ApiError> {
    let stats = state.sysmon_stats.read().await;
    let ts_svc = stats.services.iter().find(|s| s.name == "tailscaled");
    let ts_running = ts_svc.is_some_and(|s| s.active) || state.config.tailscale_url.is_some();
    let ts_installed =
        ts_svc.is_some_and(|s| s.state != "N/A") || state.config.tailscale_url.is_some();

    let watcher = state.tunnel_watcher.read().await;
    let qt_url = watcher.current_url().map(str::to_string);
    let qt_updated = watcher.updated_at().map(str::to_string);

    let lan_url = state
        .config
        .lan_url
        .clone()
        .or_else(|| Some(format!("http://{}", state.config.bind_addr)));

    let lan_host = lan_url
        .as_deref()
        .and_then(|u| {
            u.strip_prefix("http://")
                .or_else(|| u.strip_prefix("https://"))
        })
        .and_then(|h| h.split(':').next())
        .map(str::to_string);

    Ok(Json(ConnectivityStatus {
        lan_url,
        tailscale: TailscaleStatus {
            installed: ts_installed,
            running: ts_running,
            hostname: state.config.tailscale_hostname.clone(),
            url: state.config.tailscale_url.clone(),
        },
        quick_tunnel: QuickTunnelStatus {
            running: qt_url.is_some(),
            url: qt_url,
            updated_at: qt_updated,
        },
        ssh: SshStatus {
            running: true,
            port: 22,
            key_only: true,
            lan_host,
            tailscale_host: state.config.tailscale_hostname.clone(),
        },
    }))
}

pub async fn notify_tunnel_url(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<StatusCode, ApiError> {
    let Some(url) = state
        .tunnel_watcher
        .read()
        .await
        .current_url()
        .map(str::to_string)
    else {
        return Err(AppError::service_unavailable(
            "QUICK_TUNNEL_UNAVAILABLE",
            "Quick Tunnel URL is currently unavailable",
        )
        .into());
    };

    let topic = state.default_ntfy_topic.read().await.clone();
    let engine = state.alert_engine.lock().await;
    engine
        .notify_quick_tunnel_url(&url, &topic, state.notifier.as_ref())
        .await?;
    Ok(StatusCode::ACCEPTED)
}
