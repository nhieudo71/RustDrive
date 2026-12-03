//! Background tasks: 30-day trash cleanup, adaptive sysmon sampler (60s idle / 2s SSE active),
//! hourly SQLite rollup, alert engine evaluation, and Quick Tunnel URL watcher.

use std::sync::atomic::Ordering;
use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use rustdrive_core::trash::trash_cutoff_timestamp;
use rustdrive_db::{metrics as db_metrics, nodes, sessions, uploads, users};
use rustdrive_sysmon::{AppStats, RuleConfig, SensorPaths, SystemCollector};
use tokio::time::sleep;

use crate::state::AppState;

/// Spawns background maintenance and telemetry tasks.
pub fn spawn_background_tasks(state: AppState) {
    tokio::spawn(trash_and_session_cleanup_loop(state.clone()));
    tokio::spawn(quick_tunnel_watcher_loop(state.clone()));
    tokio::spawn(sysmon_and_alert_loop(state));
}

async fn quick_tunnel_watcher_loop(state: AppState) {
    loop {
        let changed_url = { state.tunnel_watcher.write().await.poll_changed() };
        if let Some(new_url) = changed_url {
            let default_topic = state.default_ntfy_topic.read().await.clone();
            let engine = state.alert_engine.lock().await;
            if let Err(err) = engine
                .notify_quick_tunnel_url(&new_url, &default_topic, state.notifier.as_ref())
                .await
            {
                tracing::warn!(error = %err, "failed to push quick tunnel URL via ntfy");
            }
        }
        sleep(Duration::from_secs(5)).await;
    }
}

async fn trash_and_session_cleanup_loop(state: AppState) {
    loop {
        let now = Utc::now();
        let cutoff = trash_cutoff_timestamp(now);
        match nodes::purge_expired_trash(&state.db, &cutoff).await {
            Ok(outcome) => {
                for uuid in outcome.orphan_blob_uuids {
                    let _ = state.storage.delete_blob(&uuid).await;
                }
                if outcome.deleted_nodes > 0 {
                    tracing::info!(
                        deleted_nodes = outcome.deleted_nodes,
                        reclaimed_bytes = outcome.reclaimed_bytes,
                        "purged expired trash items (>30 days)"
                    );
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "trash cleanup failed");
            }
        }

        let now_iso = now.to_rfc3339_opts(SecondsFormat::Secs, true);
        let _ = sessions::purge_expired_sessions(&state.db, &now_iso).await;

        // Purge expired tus upload sessions and remove stale .part files from SSD tmp_dir (MEDIUM-06).
        if let Ok(expired_ids) = uploads::purge_expired_uploads(&state.db, &now_iso).await {
            for upload_id in &expired_ids {
                let _ = state.storage.delete_part_file(upload_id).await;
                state.remove_upload_lock(upload_id);
            }
            if !expired_ids.is_empty() {
                tracing::info!(
                    expired_uploads = expired_ids.len(),
                    "purged expired tus upload sessions"
                );
            }
        }

        sleep(Duration::from_secs(6 * 3600)).await;
    }
}

async fn sysmon_and_alert_loop(state: AppState) {
    let sensor_paths = SensorPaths {
        smart_json_path: state.config.smart_json_path.clone(),
        ssd_mount: state.config.ssd_mount.clone(),
        hdd_mount: state.config.hdd_mount.clone(),
        ..SensorPaths::default()
    };
    let mut collector = SystemCollector::new(sensor_paths);

    loop {
        let active_uploads = uploads::count_active_uploads(&state.db).await.unwrap_or(0);
        let (total_users, total_used_bytes) = users::total_storage_stats(&state.db)
            .await
            .unwrap_or((0, 0));

        let app_stats = AppStats {
            rss_bytes: 0, // collector fills /proc/self/status VmRSS on Linux
            active_uploads,
            total_users,
            total_used_bytes,
        };

        let stats = collector.collect(app_stats);
        let now = Utc::now();

        *state.sysmon_stats.write().await = stats.clone();
        let _ = state.sysmon_tx.send(stats.clone());

        let rollup = {
            let mut hist = state.sysmon_history.write().await;
            hist.record_sample(&stats, now)
        };
        if let Some(point) = rollup {
            let row = db_metrics::MetricsHourlyRow {
                ts: point.ts,
                cpu_temp_max: point.cpu_temp_max,
                cpu_pct_avg: point.cpu_pct_avg,
                ram_used_pct: point.ram_used_pct,
                disk_ssd_used_pct: point.disk_ssd_used_pct,
                disk_hdd_used_pct: point.disk_hdd_used_pct,
                battery_pct_min: point.battery_pct_min,
            };
            if let Err(err) = db_metrics::upsert_hourly_metric(&state.db, &row, now).await {
                tracing::warn!(error = %err, "failed to persist hourly metrics rollup");
            }
        }

        let default_topic = state.default_ntfy_topic.read().await.clone();

        // Evaluate threshold alerts.
        if let Ok(rule_rows) = db_metrics::list_alert_rules(&state.db).await {
            let rules: Vec<RuleConfig> = rule_rows
                .into_iter()
                .map(|r| RuleConfig {
                    metric: r.metric,
                    threshold: r.threshold,
                    duration_sec: r.duration_sec,
                    enabled: r.enabled,
                    ntfy_topic: r.ntfy_topic,
                    cooldown_sec: r.cooldown_sec,
                })
                .collect();

            let state_updates = {
                let mut engine = state.alert_engine.lock().await;
                engine
                    .evaluate(&stats, &rules, &default_topic, now, state.notifier.as_ref())
                    .await
            };
            for (metric, st) in state_updates {
                let first_iso = st
                    .first_triggered_at
                    .map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true));
                let notif_iso = st
                    .last_notified_at
                    .map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true));
                let _ = db_metrics::upsert_alert_state(
                    &state.db,
                    &metric,
                    st.active,
                    first_iso.as_deref(),
                    notif_iso.as_deref(),
                    st.last_value,
                )
                .await;
            }
        }

        let interval_secs = if state.sse_subscribers.load(Ordering::SeqCst) > 0 {
            2
        } else {
            60
        };

        tokio::select! {
            _ = sleep(Duration::from_secs(interval_secs)) => {}
            _ = state.sse_notify.notified() => {}
        }
    }
}
