use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use rustdrive_spike_upload::{build_router, read_linux_proc_mem, AppState};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8080);
    let tmp_dir = PathBuf::from(env::var("TMP_DIR").unwrap_or_else(|_| "./tmp".to_string()));
    let blobs_dir =
        PathBuf::from(env::var("BLOBS_DIR").unwrap_or_else(|_| "./blobs".to_string()));

    let state = AppState::new(&tmp_dir, &blobs_dir);
    let app = build_router(state);

    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .expect("invalid HOST:PORT");
    let listener = TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");

    println!(
        "rustdrive-spike-upload listening on http://{addr} (tmp={}, blobs={})",
        tmp_dir.display(),
        blobs_dir.display()
    );
    if let Some((rss_kb, hwm_kb)) = read_linux_proc_mem() {
        println!("Linux memory: VmRSS={rss_kb} kB, VmHWM={hwm_kb} kB");
    } else {
        println!("Linux memory: VmRSS=N/A (non-Linux)");
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            if let Some((rss_kb, hwm_kb)) = read_linux_proc_mem() {
                println!("Shutdown memory: VmRSS={rss_kb} kB, VmHWM={hwm_kb} kB");
            }
        })
        .await
        .expect("axum serve failed");
}
