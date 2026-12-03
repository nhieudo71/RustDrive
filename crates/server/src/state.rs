//! Shared server application state.

use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex as StdMutex};

use rustdrive_core::{WellKnownEndpoints, WellKnownInfo};
use rustdrive_storage::StorageLayout;
use rustdrive_sysmon::{
    generate_default_ntfy_topic, AlertEngine, AlertNotifier, AppStats, NtfyNotifier,
    QuickTunnelWatcher, RingHistory, SensorPaths, SystemCollector, SystemStats,
};
use rustdrive_thumbs::ThumbnailService;
use sqlx::SqlitePool;
use tokio::sync::{broadcast, Mutex, Notify, RwLock};

use crate::config::AppConfig;
use crate::middleware::RateLimiter;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: SqlitePool,
    pub storage: StorageLayout,
    pub thumbs: ThumbnailService,
    pub rate_limiter: RateLimiter,
    pub sysmon_stats: Arc<RwLock<SystemStats>>,
    pub sysmon_history: Arc<RwLock<RingHistory>>,
    pub sysmon_tx: broadcast::Sender<SystemStats>,
    pub sse_subscribers: Arc<AtomicUsize>,
    pub sse_notify: Arc<Notify>,
    pub tunnel_watcher: Arc<RwLock<QuickTunnelWatcher>>,
    pub notifier: Arc<dyn AlertNotifier>,
    pub default_ntfy_topic: Arc<RwLock<String>>,
    pub alert_engine: Arc<Mutex<AlertEngine>>,
    upload_locks: Arc<StdMutex<HashMap<String, Arc<Mutex<()>>>>>,
}

impl AppState {
    pub async fn new(
        config: AppConfig,
        db: SqlitePool,
        notifier: Option<Arc<dyn AlertNotifier>>,
    ) -> Result<Self, String> {
        let storage = StorageLayout::new(
            &config.tmp_dir,
            &config.blobs_dir,
            config.max_tus_chunk_bytes,
        );
        storage
            .ensure_dirs()
            .await
            .map_err(|e| format!("failed to create storage dirs: {e}"))?;

        let thumbs = ThumbnailService::new(&config.thumbs_dir);

        let sensor_paths = SensorPaths {
            smart_json_path: config.smart_json_path.clone(),
            ssd_mount: config.ssd_mount.clone(),
            hdd_mount: config.hdd_mount.clone(),
            ..SensorPaths::default()
        };
        let mut collector = SystemCollector::new(sensor_paths);
        let initial_stats = collector.collect(AppStats::default());
        let mut ring = RingHistory::new();
        let _ = ring.record_sample(&initial_stats, chrono::Utc::now());

        let (sysmon_tx, _) = broadcast::channel(16);
        let tunnel_watcher = QuickTunnelWatcher::new(&config.quick_tunnel_url_path);

        let notifier_arc: Arc<dyn AlertNotifier> = match notifier {
            Some(n) => n,
            None => Arc::new(
                NtfyNotifier::new(&config.ntfy_url)
                    .map_err(|e| format!("failed to build ntfy client: {e}"))?,
            ),
        };

        let topic = config
            .ntfy_topic
            .clone()
            .unwrap_or_else(generate_default_ntfy_topic);

        Ok(Self {
            config: Arc::new(config),
            db,
            storage,
            thumbs,
            rate_limiter: RateLimiter::new(),
            sysmon_stats: Arc::new(RwLock::new(initial_stats)),
            sysmon_history: Arc::new(RwLock::new(ring)),
            sysmon_tx,
            sse_subscribers: Arc::new(AtomicUsize::new(0)),
            sse_notify: Arc::new(Notify::new()),
            tunnel_watcher: Arc::new(RwLock::new(tunnel_watcher)),
            notifier: notifier_arc,
            default_ntfy_topic: Arc::new(RwLock::new(topic)),
            alert_engine: Arc::new(Mutex::new(AlertEngine::new())),
            upload_locks: Arc::new(StdMutex::new(HashMap::new())),
        })
    }

    pub fn acquire_upload_lock(&self, upload_id: &str) -> Arc<Mutex<()>> {
        let mut map = self.upload_locks.lock().unwrap();
        map.entry(upload_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    pub fn remove_upload_lock(&self, upload_id: &str) {
        let mut map = self.upload_locks.lock().unwrap();
        map.remove(upload_id);
    }

    pub async fn well_known_info(&self) -> WellKnownInfo {
        let qt_url = self
            .tunnel_watcher
            .read()
            .await
            .current_url()
            .map(str::to_string);
        let lan = self
            .config
            .lan_url
            .clone()
            .or_else(|| Some(format!("http://{}", self.config.bind_addr)));

        WellKnownInfo {
            service: "rustdrive".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            server_name: self.config.server_name.clone(),
            endpoints: WellKnownEndpoints {
                lan,
                tailscale: self.config.tailscale_url.clone(),
                quick_tunnel: qt_url,
            },
            tus_max_chunk_bytes: self.config.max_tus_chunk_bytes as i64,
        }
    }
}
