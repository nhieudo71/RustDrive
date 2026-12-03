//! Alert engine with duration gating (e.g. CPU > 85°C for 120s),
//! 30-minute cooldown anti-spam, recovery notifications, and `ntfy` HTTP push (Task 2.15).

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use rand::RngCore;
use reqwest::Client;

use crate::models::{DiskRole, SmartHealthStatus, SystemStats};
use crate::SysmonError;

/// Notification payload sent to `ntfy` (never contains passwords or auth tokens).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertNotification {
    pub topic: String,
    pub title: String,
    pub message: String,
    pub priority: String,
    pub tags: String,
}

/// Async notification transport abstraction (`NtfyNotifier` in prod, `MockNotifier` in tests).
pub trait AlertNotifier: Send + Sync {
    fn send<'a>(
        &'a self,
        notif: &'a AlertNotification,
    ) -> Pin<Box<dyn Future<Output = Result<(), SysmonError>> + Send + 'a>>;
}

/// Production `ntfy` HTTP POST client using `rustls-tls`.
#[derive(Clone)]
pub struct NtfyNotifier {
    base_url: String,
    client: Client,
}

impl NtfyNotifier {
    pub fn new(base_url: impl Into<String>) -> Result<Self, SysmonError> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|e| SysmonError::AlertDispatch(format!("build reqwest client: {e}")))?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            client,
        })
    }
}

impl AlertNotifier for NtfyNotifier {
    fn send<'a>(
        &'a self,
        notif: &'a AlertNotification,
    ) -> Pin<Box<dyn Future<Output = Result<(), SysmonError>> + Send + 'a>> {
        Box::pin(async move {
            let url = format!("{}/{}", self.base_url, notif.topic.trim_start_matches('/'));
            let resp = self
                .client
                .post(&url)
                .header("Title", &notif.title)
                .header("Priority", &notif.priority)
                .header("Tags", &notif.tags)
                .body(notif.message.clone())
                .send()
                .await
                .map_err(|e| {
                    let sanitized = e.without_url();
                    SysmonError::AlertDispatch(format!("ntfy request failed: {sanitized}"))
                })?;

            if !resp.status().is_success() {
                return Err(SysmonError::AlertDispatch(format!(
                    "ntfy returned status {}",
                    resp.status()
                )));
            }
            Ok(())
        })
    }
}

/// In-memory mock notifier for unit & integration tests.
#[derive(Debug, Default, Clone)]
pub struct MockNotifier {
    pub sent: Arc<Mutex<Vec<AlertNotification>>>,
}

impl AlertNotifier for MockNotifier {
    fn send<'a>(
        &'a self,
        notif: &'a AlertNotification,
    ) -> Pin<Box<dyn Future<Output = Result<(), SysmonError>> + Send + 'a>> {
        Box::pin(async move {
            self.sent.lock().unwrap().push(notif.clone());
            Ok(())
        })
    }
}

/// Validates an `ntfy` topic name (`^[A-Za-z0-9_-]{8,64}$`, LOW-03).
pub fn validate_ntfy_topic(topic: &str) -> Result<String, SysmonError> {
    let trimmed = topic.trim();
    if trimmed.len() < 8
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(SysmonError::AlertDispatch(
            "ntfy_topic must be 8..=64 characters matching [A-Za-z0-9_-]".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Generates a high-entropy random default `ntfy` topic (`rustdrive-<24-hex>`).
pub fn generate_default_ntfy_topic() -> String {
    let mut bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut bytes);
    let mut hex = String::with_capacity(24);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    format!("rustdrive-{hex}")
}

#[derive(Debug, Clone)]
pub struct RuleConfig {
    pub metric: String,
    pub threshold: f64,
    pub duration_sec: i64,
    pub enabled: bool,
    pub ntfy_topic: Option<String>,
    pub cooldown_sec: i64,
}

#[derive(Debug, Clone, Default)]
pub struct RuleRuntimeState {
    pub active: bool,
    pub first_triggered_at: Option<DateTime<Utc>>,
    pub last_notified_at: Option<DateTime<Utc>>,
    pub last_value: Option<f64>,
}

/// Stateful threshold & cooldown evaluator for `sysmon`.
#[derive(Debug, Default)]
pub struct AlertEngine {
    states: HashMap<String, RuleRuntimeState>,
    seen_services_active: HashMap<String, bool>,
}

impl AlertEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn state_for(&self, metric: &str) -> Option<&RuleRuntimeState> {
        self.states.get(metric)
    }

    /// Evaluates one `SystemStats` snapshot against `rules` and dispatches firing/recovery alerts.
    /// Returns metrics whose state changed or notified so the caller can persist `alert_state`.
    pub async fn evaluate(
        &mut self,
        stats: &SystemStats,
        rules: &[RuleConfig],
        default_topic: &str,
        now: DateTime<Utc>,
        notifier: &dyn AlertNotifier,
    ) -> Vec<(String, RuleRuntimeState)> {
        let mut updates = Vec::new();

        for rule in rules {
            if !rule.enabled {
                continue;
            }
            let topic = rule
                .ntfy_topic
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(default_topic);

            let Some((sampled_val, breached, recovered_ok, desc)) =
                sample_metric_for_rule(stats, rule)
            else {
                continue;
            };

            let state = self.states.entry(rule.metric.clone()).or_default();
            state.last_value = Some(sampled_val);

            let mut state_changed = false;

            if breached {
                let first = state.first_triggered_at.get_or_insert(now);
                let elapsed = (now - *first).num_seconds();
                if elapsed >= rule.duration_sec {
                    let cooldown_elapsed = state
                        .last_notified_at
                        .map(|last| (now - last).num_seconds() >= rule.cooldown_sec)
                        .unwrap_or(true);

                    if !state.active || cooldown_elapsed {
                        let notif = AlertNotification {
                            topic: topic.to_string(),
                            title: format!("RustDrive Alert: {}", rule.metric),
                            message: desc,
                            priority: if rule.metric == "battery_pct_low"
                                || rule.metric == "cpu_temp_c"
                            {
                                "high".to_string()
                            } else {
                                "default".to_string()
                            },
                            tags: "warning,computer".to_string(),
                        };
                        if notifier.send(&notif).await.is_ok() {
                            state.active = true;
                            state.last_notified_at = Some(now);
                            state_changed = true;
                        }
                    }
                }
            } else if recovered_ok {
                if state.active {
                    let notif = AlertNotification {
                        topic: topic.to_string(),
                        title: format!("RustDrive Recovered: {}", rule.metric),
                        message: format!(
                            "Đã hồi phục ({}): giá trị hiện tại {:.1} (ngưỡng {:.1})",
                            rule.metric, sampled_val, rule.threshold
                        ),
                        priority: "default".to_string(),
                        tags: "white_check_mark".to_string(),
                    };
                    let _ = notifier.send(&notif).await;
                    state.active = false;
                    state.first_triggered_at = None;
                    state_changed = true;
                } else if state.first_triggered_at.is_some() {
                    state.first_triggered_at = None;
                    state_changed = true;
                }
            }

            if state_changed {
                updates.push((rule.metric.clone(), state.clone()));
            }
        }

        // Check SMART FAILED status across disks.
        for disk in &stats.disks {
            if let Some(ref smart) = disk.smart {
                let key = format!("smart_{}", disk.device_name);
                let failed = smart.health_status == SmartHealthStatus::Failed;
                let state = self.states.entry(key.clone()).or_default();
                let cooldown_ok = state
                    .last_notified_at
                    .map(|t| (now - t).num_seconds() >= 1800)
                    .unwrap_or(true);
                if failed && (!state.active || cooldown_ok) {
                    let notif = AlertNotification {
                        topic: default_topic.to_string(),
                        title: format!("RustDrive SMART FAILED: {}", disk.device_name),
                        message: format!(
                            "Disk {} ({}) reported SMART FAILED! Backup immediately.",
                            disk.device_name,
                            smart.model.as_deref().unwrap_or("unknown")
                        ),
                        priority: "urgent".to_string(),
                        tags: "rotating_light,warning".to_string(),
                    };
                    if notifier.send(&notif).await.is_ok() {
                        state.active = true;
                        state.first_triggered_at.get_or_insert(now);
                        state.last_notified_at = Some(now);
                    }
                } else if !failed && state.active {
                    state.active = false;
                    state.first_triggered_at = None;
                }
            }
        }

        // Check service down transitions (tailscaled / cloudflared).
        for svc in &stats.services {
            if svc.name != "tailscaled" && svc.name != "cloudflared" {
                continue;
            }
            let was_active = self
                .seen_services_active
                .get(&svc.name)
                .copied()
                .unwrap_or(false);
            if svc.active {
                if !was_active {
                    let key = format!("service_{}", svc.name);
                    if let Some(st) = self.states.get_mut(&key) {
                        if st.active {
                            let _ = notifier
                                .send(&AlertNotification {
                                    topic: default_topic.to_string(),
                                    title: format!("RustDrive Service Recovered: {}", svc.name),
                                    message: format!("Service {} is active again.", svc.name),
                                    priority: "default".to_string(),
                                    tags: "white_check_mark".to_string(),
                                })
                                .await;
                            st.active = false;
                        }
                    }
                }
                self.seen_services_active.insert(svc.name.clone(), true);
            } else if was_active {
                let key = format!("service_{}", svc.name);
                let state = self.states.entry(key).or_default();
                let cooldown_ok = state
                    .last_notified_at
                    .map(|t| (now - t).num_seconds() >= 1800)
                    .unwrap_or(true);
                if !state.active || cooldown_ok {
                    let _ = notifier
                        .send(&AlertNotification {
                            topic: default_topic.to_string(),
                            title: format!("RustDrive Service Down: {}", svc.name),
                            message: format!(
                                "Service {} stopped (state: {}).",
                                svc.name, svc.state
                            ),
                            priority: "high".to_string(),
                            tags: "warning".to_string(),
                        })
                        .await;
                    state.active = true;
                    state.first_triggered_at.get_or_insert(now);
                    state.last_notified_at = Some(now);
                }
                self.seen_services_active.insert(svc.name.clone(), false);
            }
        }

        updates
    }

    /// Sends a push notification when Cloudflare Quick Tunnel URL changes.
    pub async fn notify_quick_tunnel_url(
        &self,
        url: &str,
        topic: &str,
        notifier: &dyn AlertNotifier,
    ) -> Result<(), SysmonError> {
        let notif = AlertNotification {
            topic: topic.to_string(),
            title: "RustDrive Quick Tunnel URL Updated".to_string(),
            message: format!("New Quick Tunnel URL: {url}"),
            priority: "default".to_string(),
            tags: "globe_with_meridians,link".to_string(),
        };
        notifier.send(&notif).await
    }
}

fn sample_metric_for_rule(
    stats: &SystemStats,
    rule: &RuleConfig,
) -> Option<(f64, bool, bool, String)> {
    match rule.metric.as_str() {
        "cpu_temp_c" => {
            let val = stats.cpu.temp_package_c?;
            let breached = val > rule.threshold;
            let recovered = val <= rule.threshold - 2.0;
            Some((
                val,
                breached,
                recovered,
                format!(
                    "CPU temperature is {val:.1}°C (threshold > {:.1}°C)",
                    rule.threshold
                ),
            ))
        }
        "hdd_temp_c" => {
            let val = stats
                .disks
                .iter()
                .filter(|d| d.role == DiskRole::Hdd)
                .filter_map(|d| d.smart.as_ref().and_then(|s| s.temperature_c))
                .reduce(f64::max)?;
            let breached = val > rule.threshold;
            let recovered = val <= rule.threshold - 2.0;
            Some((
                val,
                breached,
                recovered,
                format!(
                    "HDD temperature is {val:.1}°C (threshold > {:.1}°C)",
                    rule.threshold
                ),
            ))
        }
        "ssd_temp_c" => {
            let val = stats
                .disks
                .iter()
                .filter(|d| d.role == DiskRole::Ssd)
                .filter_map(|d| d.smart.as_ref().and_then(|s| s.temperature_c))
                .reduce(f64::max)?;
            let breached = val > rule.threshold;
            let recovered = val <= rule.threshold - 2.0;
            Some((
                val,
                breached,
                recovered,
                format!(
                    "SSD temperature is {val:.1}°C (threshold > {:.1}°C)",
                    rule.threshold
                ),
            ))
        }
        "ram_used_pct" => {
            let val = stats.memory.used_pct;
            let breached = val > rule.threshold;
            let recovered = val <= rule.threshold - 2.0;
            Some((
                val,
                breached,
                recovered,
                format!(
                    "RAM usage is {val:.1}% (threshold > {:.1}%)",
                    rule.threshold
                ),
            ))
        }
        "disk_used_pct" => {
            let val = stats
                .disks
                .iter()
                .filter(|d| matches!(d.role, DiskRole::Ssd | DiskRole::Hdd))
                .map(|d| d.used_pct)
                .reduce(f64::max)
                .or_else(|| stats.disks.iter().map(|d| d.used_pct).reduce(f64::max))?;
            let breached = val > rule.threshold;
            let recovered = val <= rule.threshold - 2.0;
            Some((
                val,
                breached,
                recovered,
                format!(
                    "Disk usage is {val:.1}% (threshold > {:.1}%)",
                    rule.threshold
                ),
            ))
        }
        "battery_pct_low" => {
            if !stats.power.battery_present {
                return None;
            }
            let pct = stats.power.battery_pct?;
            let on_battery = stats.power.on_ac == Some(false);
            let breached = on_battery && pct < rule.threshold;
            let recovered = !on_battery || pct >= rule.threshold + 2.0;
            Some((
                pct,
                breached,
                recovered,
                format!(
                    "Laptop battery low: {pct:.0}% on battery (threshold < {:.0}%)",
                    rule.threshold
                ),
            ))
        }
        "ac_lost" => {
            let on_ac = stats.power.on_ac?;
            let val = if on_ac { 0.0 } else { 1.0 };
            let breached = !on_ac && rule.threshold >= 1.0;
            let recovered = on_ac;
            Some((
                val,
                breached,
                recovered,
                "AC power lost — laptop is running on battery!".to_string(),
            ))
        }
        _ => None,
    }
}
