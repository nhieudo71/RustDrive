//! RustDrive HTTP server & CLI binary entrypoint.

use std::net::SocketAddr;

use clap::Parser;
use rustdrive_db::init_pool;
use rustdrive_server::build_router;
use rustdrive_server::cli::{
    run_create_admin_command, run_fsck_command, run_reset_password_command, Cli, Commands,
};
use rustdrive_server::config::AppConfig;
use rustdrive_server::state::AppState;
use rustdrive_server::tasks::spawn_background_tasks;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rustdrive_server=info,tower_http=info".into()),
        )
        .init();

    let cli = Cli::parse();
    let mut cfg = AppConfig::load(cli.config.as_deref())?;

    match cli.command.unwrap_or(Commands::Serve { addr: None }) {
        Commands::Serve { addr } => {
            if let Some(a) = addr {
                cfg.bind_addr = a.parse()?;
            }
            cfg.ensure_parent_dirs()?;
            let pool = init_pool(&cfg.sqlite_url()).await?;
            let bind_addr = cfg.bind_addr;
            let state = AppState::new(cfg, pool, None).await?;
            spawn_background_tasks(state.clone());

            let listener = tokio::net::TcpListener::bind(bind_addr).await?;
            tracing::info!(%bind_addr, "RustDrive server listening");
            axum::serve(
                listener,
                build_router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await?;
        }
        Commands::Fsck {
            verify_sha256,
            repair,
        } => {
            let report = run_fsck_command(&cfg, verify_sha256, repair).await?;
            if !report.missing_blobs.is_empty() || !report.corrupt_blobs.is_empty() {
                std::process::exit(1);
            }
        }
        Commands::CreateAdmin {
            username,
            password,
            quota_bytes,
        } => {
            run_create_admin_command(&cfg, &username, &password, quota_bytes).await?;
        }
        Commands::ResetPassword { username, password } => {
            run_reset_password_command(&cfg, &username, &password).await?;
        }
    }

    Ok(())
}
