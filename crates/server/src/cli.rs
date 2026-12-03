//! CLI subcommands (`serve`, `fsck`, `create-admin`, `reset-password`) via `clap`.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use rustdrive_core::auth::{hash_password, validate_password, validate_username};
use rustdrive_core::UserRole;
use rustdrive_db::{fsck as db_fsck, init_pool, uploads, users};
use rustdrive_storage::{run_storage_fsck, FsckBlobExpectation, StorageLayout};

use crate::config::AppConfig;

#[derive(Debug, Parser)]
#[command(name = "rustdrive", version, about = "Self-hosted NAS server")]
pub struct Cli {
    /// Optional path to TOML configuration file.
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Start the HTTP server (default when no subcommand is provided).
    Serve {
        #[arg(long)]
        addr: Option<String>,
    },
    /// Verify blob integrity on HDD against SQLite metadata and clean orphaned files.
    Fsck {
        #[arg(long)]
        verify_sha256: bool,
        #[arg(long)]
        repair: bool,
    },
    /// Create an initial or additional admin account.
    CreateAdmin {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
        #[arg(long, default_value_t = 0)]
        quota_bytes: i64,
    },
    /// Reset password for an existing user account.
    ResetPassword {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
    },
}

pub async fn run_fsck_command(
    cfg: &AppConfig,
    verify_sha256: bool,
    repair: bool,
) -> Result<rustdrive_storage::FsckReport, Box<dyn std::error::Error>> {
    cfg.ensure_parent_dirs()?;
    let pool = init_pool(&cfg.sqlite_url()).await?;
    let dangling = db_fsck::find_dangling_file_nodes(&pool).await?;
    let active_uploads = uploads::list_active_upload_ids(&pool).await?;

    if !dangling.is_empty() {
        eprintln!(
            "WARNING: {} file nodes point to missing blobs: {:?}",
            dangling.len(),
            dangling
        );
    }

    if repair {
        let removed_rows = db_fsck::delete_unreferenced_blobs(&pool).await?;
        if !removed_rows.is_empty() {
            println!("Removed {} unreferenced blob DB rows", removed_rows.len());
        }
    }

    let db_blobs = db_fsck::list_all_blobs(&pool).await?;
    let expectations: Vec<FsckBlobExpectation> = db_blobs
        .into_iter()
        .map(|b| FsckBlobExpectation {
            id: b.id,
            uuid: b.uuid,
            sha256: b.sha256,
            size_bytes: b.size_bytes.max(0) as u64,
            ref_count: b.ref_count,
        })
        .collect();

    let layout = StorageLayout::new(&cfg.tmp_dir, &cfg.blobs_dir, cfg.max_tus_chunk_bytes);
    let report = run_storage_fsck(
        &layout,
        &expectations,
        &active_uploads,
        verify_sha256,
        repair,
    )
    .await?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(report)
}

pub async fn run_create_admin_command(
    cfg: &AppConfig,
    username: &str,
    password: &str,
    quota_bytes: i64,
) -> Result<(), Box<dyn std::error::Error>> {
    cfg.ensure_parent_dirs()?;
    let username = validate_username(username)?;
    validate_password(password)?;
    let pool = init_pool(&cfg.sqlite_url()).await?;
    let hash = hash_password(password)?;
    let user = users::create_user(&pool, &username, &hash, UserRole::Admin, quota_bytes).await?;
    println!("Created admin user '{}' (id={})", user.username, user.id);
    Ok(())
}

pub async fn run_reset_password_command(
    cfg: &AppConfig,
    username: &str,
    password: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    cfg.ensure_parent_dirs()?;
    validate_password(password)?;
    let pool = init_pool(&cfg.sqlite_url()).await?;
    let Some(record) = users::get_user_by_username(&pool, username).await? else {
        return Err(format!("user '{username}' not found").into());
    };
    let hash = hash_password(password)?;
    users::update_user(&pool, record.user.id, Some(&hash), None, None, None).await?;
    println!("Password updated for user '{}'", record.user.username);
    Ok(())
}
