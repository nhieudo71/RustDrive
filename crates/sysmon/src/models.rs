//! Telemetry, SMART, history, connectivity, and alert DTOs matching `docs/openapi.yaml`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuInfo {
    pub brand: String,
    pub cores_logical: usize,
    pub usage_pct: f64,
    pub per_core_pct: Vec<f64>,
    pub load_avg_1m: f64,
    pub load_avg_5m: f64,
    pub load_avg_15m: f64,
    pub freq_mhz: Option<u64>,
    pub temp_package_c: Option<f64>,
    pub per_core_temp_c: Vec<f64>,
    pub temp_summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_bytes: i64,
    pub used_bytes: i64,
    pub available_bytes: i64,
    pub cached_bytes: i64,
    pub swap_total_bytes: i64,
    pub swap_used_bytes: i64,
    pub used_pct: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SmartHealthStatus {
    Passed,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmartInfo {
    pub device: String,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub health_status: SmartHealthStatus,
    pub temperature_c: Option<f64>,
    pub reallocated_sectors: Option<i64>,
    pub power_on_hours: Option<i64>,
    pub wear_percent: Option<u8>,
    pub collected_at: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiskRole {
    Ssd,
    Hdd,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskInfo {
    pub mount_point: String,
    pub device_name: String,
    pub fs_type: String,
    pub role: DiskRole,
    pub total_bytes: i64,
    pub used_bytes: i64,
    pub available_bytes: i64,
    pub used_pct: f64,
    pub inodes_total: Option<i64>,
    pub inodes_used: Option<i64>,
    pub read_bytes_per_sec: i64,
    pub write_bytes_per_sec: i64,
    pub smart: Option<SmartInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerInfo {
    pub on_ac: Option<bool>,
    pub battery_present: bool,
    pub battery_pct: Option<f64>,
    pub status: Option<String>,
    pub energy_now_wh: Option<f64>,
    pub energy_full_wh: Option<f64>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub rx_bytes_per_sec: i64,
    pub tx_bytes_per_sec: i64,
    pub total_rx_bytes: i64,
    pub total_tx_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub name: String,
    pub active: bool,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppStats {
    pub rss_bytes: i64,
    pub active_uploads: i64,
    pub total_users: i64,
    pub total_used_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemStats {
    pub collected_at: String,
    pub hostname: String,
    pub os: String,
    pub uptime_seconds: i64,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub disks: Vec<DiskInfo>,
    pub network: NetworkInfo,
    pub power: PowerInfo,
    pub services: Vec<ServiceStatus>,
    pub app_stats: AppStats,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricsHistoryPoint {
    pub ts: String,
    pub cpu_temp_max: Option<f64>,
    pub cpu_pct_avg: f64,
    pub ram_used_pct: f64,
    pub disk_ssd_used_pct: f64,
    pub disk_hdd_used_pct: Option<f64>,
    pub battery_pct_min: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailscaleStatus {
    pub installed: bool,
    pub running: bool,
    pub hostname: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickTunnelStatus {
    pub running: bool,
    pub url: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshStatus {
    pub running: bool,
    pub port: u16,
    pub key_only: bool,
    pub lan_host: Option<String>,
    pub tailscale_host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectivityStatus {
    pub lan_url: Option<String>,
    pub tailscale: TailscaleStatus,
    pub quick_tunnel: QuickTunnelStatus,
    pub ssh: SshStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertRuleView {
    pub id: i64,
    pub metric: String,
    pub threshold: f64,
    pub duration_sec: i64,
    pub enabled: bool,
    pub ntfy_topic: Option<String>,
    pub cooldown_sec: i64,
    pub active: bool,
    pub last_triggered_at: Option<String>,
    pub last_value: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateAlertsRequest {
    pub ntfy_topic: Option<String>,
    #[serde(default)]
    pub rules: Vec<AlertRuleUpdateItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AlertRuleUpdateItem {
    pub metric: String,
    pub threshold: Option<f64>,
    pub duration_sec: Option<i64>,
    pub enabled: Option<bool>,
    pub cooldown_sec: Option<i64>,
}
