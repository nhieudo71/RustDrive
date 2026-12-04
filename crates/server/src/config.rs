//! TOML + `RUSTDRIVE_*` environment configuration loader (Task 2.1, HIGH-03 schema alignment).

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind_addr: SocketAddr,
    pub worker_threads: usize,
    pub server_name: String,
    pub db_path: PathBuf,
    pub tmp_dir: PathBuf,
    pub thumbs_dir: PathBuf,
    pub blobs_dir: PathBuf,
    pub ntfy_url: String,
    pub ntfy_topic: Option<String>,
    pub quick_tunnel_url_path: PathBuf,
    pub smart_json_path: PathBuf,
    pub lan_url: Option<String>,
    pub tailscale_url: Option<String>,
    pub tailscale_hostname: Option<String>,
    pub max_tus_chunk_bytes: u64,
    pub cookie_secure: bool,
    pub ssd_mount: String,
    pub hdd_mount: String,
    pub allowed_origins: Vec<String>,
    pub trusted_proxies: Vec<IpAddr>,
    pub session_ttl_hours: i64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0:8181".parse().expect("valid default socket addr"),
            worker_threads: 4,
            server_name: "RustDrive".to_string(),
            db_path: PathBuf::from("data/rustdrive.db"),
            tmp_dir: PathBuf::from("data/tmp"),
            thumbs_dir: PathBuf::from("data/thumbs"),
            blobs_dir: PathBuf::from("data/blobs"),
            ntfy_url: "https://ntfy.sh".to_string(),
            ntfy_topic: None,
            quick_tunnel_url_path: PathBuf::from("/run/rustdrive/tunnel/quick-tunnel-url"),
            smart_json_path: PathBuf::from("/run/rustdrive/smart.json"),
            lan_url: None,
            tailscale_url: None,
            tailscale_hostname: None,
            max_tus_chunk_bytes: rustdrive_core::tus::MAX_TUS_CHUNK_BYTES,
            cookie_secure: false,
            ssd_mount: "/".to_string(),
            hdd_mount: "/mnt/data".to_string(),
            allowed_origins: Vec::new(),
            trusted_proxies: Vec::new(),
            session_ttl_hours: 168,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawTomlConfig {
    // Nested production sections (aligned with deploy/rustdrive.toml.example)
    server: Option<ServerSection>,
    storage: Option<StorageSection>,
    database: Option<DatabaseSection>,
    thumbs: Option<ThumbsSection>,
    sysmon: Option<SysmonSection>,
    alerts: Option<AlertsSection>,
    auth: Option<AuthSection>,

    // Flat top-level keys (backward-compatible)
    bind_addr: Option<SocketAddr>,
    worker_threads: Option<usize>,
    server_name: Option<String>,
    db_path: Option<PathBuf>,
    tmp_dir: Option<PathBuf>,
    #[serde(alias = "thumb_cache_dir")]
    thumbs_dir: Option<PathBuf>,
    blobs_dir: Option<PathBuf>,
    #[serde(alias = "ntfy_server")]
    ntfy_url: Option<String>,
    ntfy_topic: Option<String>,
    quick_tunnel_url_path: Option<PathBuf>,
    smart_json_path: Option<PathBuf>,
    lan_url: Option<String>,
    tailscale_url: Option<String>,
    tailscale_hostname: Option<String>,
    max_tus_chunk_bytes: Option<u64>,
    cookie_secure: Option<bool>,
    ssd_mount: Option<String>,
    hdd_mount: Option<String>,
    allowed_origins: Option<Vec<String>>,
    trusted_proxies: Option<Vec<IpAddr>>,
    session_ttl_hours: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ServerSection {
    bind_addr: Option<SocketAddr>,
    worker_threads: Option<usize>,
    server_name: Option<String>,
    lan_url: Option<String>,
    tailscale_url: Option<String>,
    tailscale_hostname: Option<String>,
    allowed_origins: Option<Vec<String>>,
    trusted_proxies: Option<Vec<IpAddr>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct StorageSection {
    db_path: Option<PathBuf>,
    tmp_dir: Option<PathBuf>,
    #[serde(alias = "thumb_cache_dir")]
    thumbs_dir: Option<PathBuf>,
    blobs_dir: Option<PathBuf>,
    backup_dir: Option<PathBuf>,
    stream_buffer_bytes: Option<usize>,
    max_tus_chunk_bytes: Option<u64>,
    trash_retention_days: Option<i64>,
    ssd_mount: Option<String>,
    hdd_mount: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct DatabaseSection {
    max_connections: Option<u32>,
    journal_mode: Option<String>,
    synchronous: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ThumbsSection {
    workers: Option<usize>,
    nice: Option<i32>,
    max_dimension: Option<u32>,
    webp_quality: Option<u8>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct SysmonSection {
    idle_interval_sec: Option<u64>,
    active_sse_interval_sec: Option<u64>,
    history_retention_days: Option<i64>,
    smart_json_path: Option<PathBuf>,
    quick_tunnel_url_path: Option<PathBuf>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct AlertsSection {
    #[serde(alias = "ntfy_server")]
    ntfy_url: Option<String>,
    ntfy_topic: Option<String>,
    webhook_url: Option<String>,
    cooldown_sec: Option<i64>,
    cpu_temp_warn_c: Option<f64>,
    cpu_temp_duration_sec: Option<i64>,
    ssd_temp_warn_c: Option<f64>,
    hdd_temp_warn_c: Option<f64>,
    ram_used_pct_warn: Option<f64>,
    disk_used_pct_warn: Option<f64>,
    battery_low_pct: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct AuthSection {
    argon2_memory_kib: Option<u32>,
    argon2_iterations: Option<u32>,
    argon2_parallelism: Option<u32>,
    session_ttl_hours: Option<i64>,
    cookie_secure: Option<bool>,
}

impl AppConfig {
    /// Parses either flat or nested TOML configuration, failing loudly on unknown keys.
    pub fn from_toml_str(content: &str) -> Result<Self, String> {
        let raw: RawTomlConfig =
            toml::from_str(content).map_err(|e| format!("invalid TOML config: {e}"))?;

        let mut cfg = AppConfig::default();

        // Apply flat fields first, then nested sections so nested canonical keys take precedence.
        if let Some(v) = raw.bind_addr {
            cfg.bind_addr = v;
        }
        if let Some(v) = raw.worker_threads {
            cfg.worker_threads = v;
        }
        if let Some(v) = raw.server_name {
            cfg.server_name = v;
        }
        if let Some(v) = raw.db_path {
            cfg.db_path = v;
        }
        if let Some(v) = raw.tmp_dir {
            cfg.tmp_dir = v;
        }
        if let Some(v) = raw.thumbs_dir {
            cfg.thumbs_dir = v;
        }
        if let Some(v) = raw.blobs_dir {
            cfg.blobs_dir = v;
        }
        if let Some(v) = raw.ntfy_url {
            cfg.ntfy_url = v;
        }
        if let Some(v) = raw.ntfy_topic {
            let t = v.trim();
            if !t.is_empty() {
                cfg.ntfy_topic = Some(t.to_string());
            }
        }
        if let Some(v) = raw.quick_tunnel_url_path {
            cfg.quick_tunnel_url_path = v;
        }
        if let Some(v) = raw.smart_json_path {
            cfg.smart_json_path = v;
        }
        if let Some(v) = raw.lan_url {
            if !v.trim().is_empty() {
                cfg.lan_url = Some(v);
            }
        }
        if let Some(v) = raw.tailscale_url {
            if !v.trim().is_empty() {
                cfg.tailscale_url = Some(v);
            }
        }
        if let Some(v) = raw.tailscale_hostname {
            if !v.trim().is_empty() {
                cfg.tailscale_hostname = Some(v);
            }
        }
        if let Some(v) = raw.max_tus_chunk_bytes {
            cfg.max_tus_chunk_bytes = v;
        }
        if let Some(v) = raw.cookie_secure {
            cfg.cookie_secure = v;
        }
        if let Some(v) = raw.ssd_mount {
            cfg.ssd_mount = v;
        }
        if let Some(v) = raw.hdd_mount {
            cfg.hdd_mount = v;
        }
        if let Some(v) = raw.allowed_origins {
            cfg.allowed_origins = v;
        }
        if let Some(v) = raw.trusted_proxies {
            cfg.trusted_proxies = v;
        }
        if let Some(v) = raw.session_ttl_hours {
            cfg.session_ttl_hours = v;
        }

        if let Some(s) = raw.server {
            if let Some(v) = s.bind_addr {
                cfg.bind_addr = v;
            }
            if let Some(v) = s.worker_threads {
                cfg.worker_threads = v;
            }
            if let Some(v) = s.server_name {
                cfg.server_name = v;
            }
            if let Some(v) = s.lan_url {
                if !v.trim().is_empty() {
                    cfg.lan_url = Some(v);
                }
            }
            if let Some(v) = s.tailscale_url {
                if !v.trim().is_empty() {
                    cfg.tailscale_url = Some(v);
                }
            }
            if let Some(v) = s.tailscale_hostname {
                if !v.trim().is_empty() {
                    cfg.tailscale_hostname = Some(v);
                }
            }
            if let Some(v) = s.allowed_origins {
                cfg.allowed_origins = v;
            }
            if let Some(v) = s.trusted_proxies {
                cfg.trusted_proxies = v;
            }
        }

        if let Some(st) = raw.storage {
            if let Some(v) = st.db_path {
                cfg.db_path = v;
            }
            if let Some(v) = st.tmp_dir {
                cfg.tmp_dir = v;
            }
            if let Some(v) = st.thumbs_dir {
                cfg.thumbs_dir = v;
            }
            if let Some(v) = st.blobs_dir {
                cfg.blobs_dir = v;
            }
            if let Some(v) = st.max_tus_chunk_bytes {
                cfg.max_tus_chunk_bytes = v;
            }
            if let Some(v) = st.ssd_mount {
                cfg.ssd_mount = v;
            }
            if let Some(v) = st.hdd_mount {
                cfg.hdd_mount = v;
            }
        }

        if let Some(sys) = raw.sysmon {
            if let Some(v) = sys.smart_json_path {
                cfg.smart_json_path = v;
            }
            if let Some(v) = sys.quick_tunnel_url_path {
                cfg.quick_tunnel_url_path = v;
            }
        }

        if let Some(al) = raw.alerts {
            if let Some(v) = al.ntfy_url {
                cfg.ntfy_url = v;
            }
            if let Some(v) = al.ntfy_topic {
                let t = v.trim();
                if !t.is_empty() {
                    cfg.ntfy_topic = Some(t.to_string());
                }
            }
        }

        if let Some(au) = raw.auth {
            if let Some(v) = au.cookie_secure {
                cfg.cookie_secure = v;
            }
            if let Some(v) = au.session_ttl_hours {
                cfg.session_ttl_hours = v;
            }
        }

        Ok(cfg)
    }

    /// Loads configuration from an optional TOML file, overridden by `RUSTDRIVE_*` env vars.
    pub fn load(config_path: Option<&Path>) -> Result<Self, String> {
        let mut cfg = if let Some(path) = config_path {
            let content = std::fs::read_to_string(path)
                .map_err(|e| format!("failed to read config {}: {e}", path.display()))?;
            Self::from_toml_str(&content)
                .map_err(|e| format!("failed to parse config {}: {e}", path.display()))?
        } else if let Ok(env_path) = std::env::var("RUSTDRIVE_CONFIG") {
            let p = PathBuf::from(env_path);
            let content = std::fs::read_to_string(&p)
                .map_err(|e| format!("failed to read config {}: {e}", p.display()))?;
            Self::from_toml_str(&content)
                .map_err(|e| format!("failed to parse config {}: {e}", p.display()))?
        } else {
            AppConfig::default()
        };

        if let Ok(v) = std::env::var("RUSTDRIVE_ADDR") {
            cfg.bind_addr = v
                .parse()
                .map_err(|e| format!("invalid RUSTDRIVE_ADDR '{v}': {e}"))?;
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_SERVER_NAME") {
            if !v.trim().is_empty() {
                cfg.server_name = v;
            }
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_DB_PATH") {
            cfg.db_path = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_TMP_DIR") {
            cfg.tmp_dir = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_THUMBS_DIR") {
            cfg.thumbs_dir = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_BLOBS_DIR") {
            cfg.blobs_dir = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_NTFY_URL") {
            cfg.ntfy_url = v;
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_NTFY_TOPIC") {
            if !v.trim().is_empty() {
                cfg.ntfy_topic = Some(v);
            }
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_QUICK_TUNNEL_URL_PATH") {
            cfg.quick_tunnel_url_path = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_SMART_JSON_PATH") {
            cfg.smart_json_path = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_LAN_URL") {
            if !v.trim().is_empty() {
                cfg.lan_url = Some(v);
            }
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_TAILSCALE_URL") {
            if !v.trim().is_empty() {
                cfg.tailscale_url = Some(v);
            }
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_TAILSCALE_HOSTNAME") {
            if !v.trim().is_empty() {
                cfg.tailscale_hostname = Some(v);
            }
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_COOKIE_SECURE") {
            cfg.cookie_secure = v == "1" || v.eq_ignore_ascii_case("true");
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_SSD_MOUNT") {
            cfg.ssd_mount = v;
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_HDD_MOUNT") {
            cfg.hdd_mount = v;
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_ALLOWED_ORIGINS") {
            cfg.allowed_origins = v
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
        }
        if let Ok(v) = std::env::var("RUSTDRIVE_TRUSTED_PROXIES") {
            let mut proxies = Vec::new();
            for item in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let ip: IpAddr = item
                    .parse()
                    .map_err(|e| format!("invalid RUSTDRIVE_TRUSTED_PROXIES '{item}': {e}"))?;
                proxies.push(ip);
            }
            cfg.trusted_proxies = proxies;
        }

        Ok(cfg)
    }

    pub fn sqlite_url(&self) -> String {
        if let Ok(url) = std::env::var("RUSTDRIVE_DATABASE_URL") {
            return url;
        }
        format!(
            "sqlite://{}",
            self.db_path.to_string_lossy().replace('\\', "/")
        )
    }

    pub fn ensure_parent_dirs(&self) -> std::io::Result<()> {
        if let Some(parent) = self.db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::create_dir_all(&self.tmp_dir)?;
        std::fs::create_dir_all(&self.thumbs_dir)?;
        std::fs::create_dir_all(&self.blobs_dir)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_deploy_toml_example_and_nested_and_flat_schemas() {
        let example_toml = include_str!("../../../deploy/rustdrive.toml.example");
        let parsed = AppConfig::from_toml_str(example_toml).expect("parse rustdrive.toml.example");
        assert_eq!(parsed.bind_addr.port(), 8181);
        assert_eq!(
            parsed.db_path,
            PathBuf::from("/var/lib/rustdrive/rustdrive.db")
        );
        assert_eq!(
            parsed.thumbs_dir,
            PathBuf::from("/var/cache/rustdrive/thumbs")
        );
        assert_eq!(parsed.blobs_dir, PathBuf::from("/mnt/data/blobs"));
        assert_eq!(
            parsed.ntfy_topic.as_deref(),
            Some("rustdrive-CHANGE_ME_TO_HIGH_ENTROPY_SECRET")
        );

        let nested = r#"
[server]
bind_addr = "127.0.0.1:9090"
allowed_origins = ["https://nas.example.com"]
trusted_proxies = ["10.0.0.1"]

[storage]
db_path = "/ssd/rustdrive.db"
tmp_dir = "/ssd/tmp"
thumbs_dir = "/ssd/thumbs"
blobs_dir = "/hdd/blobs"

[sysmon]
smart_json_path = "/run/rustdrive/smart.json"
quick_tunnel_url_path = "/run/rustdrive/tunnel/quick-tunnel-url"

[alerts]
ntfy_url = "https://ntfy.local"
ntfy_topic = "rustdrive-secret-topic"

[auth]
cookie_secure = true
session_ttl_hours = 72
"#;
        let n_cfg = AppConfig::from_toml_str(nested).expect("parse nested");
        assert_eq!(n_cfg.bind_addr.port(), 9090);
        assert_eq!(n_cfg.ntfy_url, "https://ntfy.local");
        assert_eq!(n_cfg.thumbs_dir, PathBuf::from("/ssd/thumbs"));
        assert!(n_cfg.cookie_secure);
        assert_eq!(n_cfg.allowed_origins, vec!["https://nas.example.com"]);
        assert_eq!(
            n_cfg.trusted_proxies,
            vec!["10.0.0.1".parse::<IpAddr>().unwrap()]
        );

        let flat = r#"
ntfy_url = "https://flat.ntfy.sh"
thumbs_dir = "/flat/thumbs"
cookie_secure = true
"#;
        let f_cfg = AppConfig::from_toml_str(flat).expect("parse flat");
        assert_eq!(f_cfg.ntfy_url, "https://flat.ntfy.sh");
        assert_eq!(f_cfg.thumbs_dir, PathBuf::from("/flat/thumbs"));
        assert!(f_cfg.cookie_secure);
    }

    #[test]
    fn rejects_unknown_toml_keys_loudly() {
        let bad = r#"
[alerts]
ntfy_topci = "typo-key"
"#;
        assert!(AppConfig::from_toml_str(bad).is_err());
    }
}
