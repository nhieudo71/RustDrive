//! Hardware telemetry probes, SMART summaries, 24h ring buffer, Quick Tunnel watcher, and ntfy alert engine.

pub mod alerts;
pub mod collector;
pub mod history;
pub mod models;
pub mod smart;
pub mod watcher;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use alerts::{
    generate_default_ntfy_topic, validate_ntfy_topic, AlertEngine, AlertNotification,
    AlertNotifier, MockNotifier, NtfyNotifier, RuleConfig, RuleRuntimeState,
};
pub use collector::{SensorPaths, SystemCollector};
pub use history::{RingHistory, RING_CAPACITY_24H};
pub use models::*;
pub use smart::{parse_smart_payload, read_smart_file};
pub use watcher::QuickTunnelWatcher;

/// Point-in-time host hardware telemetry snapshot for the RustDrive server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub cpu_pct: f32,
    pub cpu_temp_c: Option<f32>,
    pub ram_used_pct: f32,
    pub disk_ssd_used_pct: f32,
    pub disk_hdd_used_pct: Option<f32>,
    pub battery_pct: Option<f32>,
    pub ac_online: Option<bool>,
}

/// Alert threshold configuration matching `alert_rules` rows in SQLite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertRule {
    pub metric: String,
    pub threshold: f64,
    pub duration_sec: u32,
    pub enabled: bool,
    pub cooldown_sec: u32,
}

/// Errors emitted while probing OS sensors or dispatching ntfy notifications.
#[derive(Debug, Error)]
pub enum SysmonError {
    #[error("sensor unavailable: {0}")]
    SensorUnavailable(String),

    #[error("alert dispatch failed: {0}")]
    AlertDispatch(String),
}

/// Evaluates whether a sampled metric exceeds a configured upper-bound threshold.
pub fn exceeds_threshold(value: f64, rule: &AlertRule) -> bool {
    rule.enabled && value >= rule.threshold
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_alert_threshold_only_when_enabled() {
        let rule = AlertRule {
            metric: "cpu_temp_c".to_string(),
            threshold: 85.0,
            duration_sec: 120,
            enabled: true,
            cooldown_sec: 1800,
        };
        assert!(exceeds_threshold(86.2, &rule));
        assert!(!exceeds_threshold(72.0, &rule));

        let disabled = AlertRule {
            enabled: false,
            ..rule
        };
        assert!(!exceeds_threshold(95.0, &disabled));
    }
}
