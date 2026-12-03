//! SQLite connection pool initialization, embedded migrations, and repositories for RustDrive.

pub mod backup;
pub mod devices;
pub mod fsck;
pub mod metrics;
pub mod nodes;
pub mod search;
pub mod sessions;
pub mod shares;
pub mod uploads;
pub mod users;

use std::str::FromStr;
use std::time::Duration;

use rustdrive_core::AppError;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;
use thiserror::Error;

/// Database initialization and repository errors.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlx(#[from] sqlx::Error),

    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("gone: {0}")]
    Gone(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("quota exceeded")]
    QuotaExceeded,

    #[error("domain error: {0}")]
    Domain(#[from] rustdrive_core::DomainError),

    #[error("core error: {0}")]
    Core(#[from] AppError),
}

impl DbError {
    pub fn from_sqlx(err: sqlx::Error, conflict_msg: &str) -> Self {
        if let Some(db_err) = err.as_database_error() {
            if db_err.is_unique_violation() {
                return Self::Conflict(conflict_msg.to_string());
            }
        }
        Self::Sqlx(err)
    }
}

impl From<DbError> for AppError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Conflict(msg) => AppError::conflict("CONFLICT", msg),
            DbError::NotFound(msg) => AppError::not_found("NOT_FOUND", msg),
            DbError::Gone(msg) => AppError::gone("GONE", msg),
            DbError::InvalidInput(msg) => AppError::bad_request("INVALID_INPUT", msg),
            DbError::QuotaExceeded => {
                AppError::insufficient_storage("QUOTA_EXCEEDED", "User storage quota exceeded")
            }
            DbError::Domain(e) => e.into(),
            DbError::Core(e) => e,
            DbError::Sqlx(e) => AppError::Internal(format!("database error: {e}")),
            DbError::Migrate(e) => AppError::Internal(format!("migration error: {e}")),
        }
    }
}

/// Opens a bounded SQLite pool (max 4 connections) configured with WAL mode,
/// `NORMAL` synchronization, `foreign_keys = ON`, and runs embedded migrations.
pub async fn init_pool(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_millis(5000));

    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn init_pool_runs_migrations_in_memory() {
        let pool = init_pool("sqlite::memory:").await.expect("in-memory pool");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM alert_rules")
            .fetch_one(&pool)
            .await
            .expect("query alert_rules");
        assert_eq!(count, 7);
    }
}
