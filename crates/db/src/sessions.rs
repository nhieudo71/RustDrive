//! Web cookie sessions repository (Task 2.2, LOW-01 hashed session tokens).

use rustdrive_core::auth::hash_token;
use rustdrive_core::User;
use sqlx::SqlitePool;

use crate::users::row_to_user_record;
use crate::DbError;

pub async fn create_session(
    pool: &SqlitePool,
    raw_token: &str,
    user_id: i64,
    expires_at: &str,
) -> Result<(), DbError> {
    let token_hash = hash_token(raw_token);
    sqlx::query("INSERT INTO sessions (token, user_id, expires_at) VALUES (?1, ?2, ?3)")
        .bind(&token_hash)
        .bind(user_id)
        .bind(expires_at)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_session_user(
    pool: &SqlitePool,
    raw_token: &str,
    now_iso: &str,
) -> Result<Option<User>, DbError> {
    let token_hash = hash_token(raw_token);
    let row = sqlx::query(
        "SELECT u.id, u.username, u.password_hash, u.role, u.quota_bytes, u.used_bytes, \
                u.disabled, u.created_at, u.updated_at \
         FROM sessions s \
         JOIN users u ON u.id = s.user_id \
         WHERE s.token = ?1 AND s.expires_at > ?2 AND u.disabled = 0",
    )
    .bind(&token_hash)
    .bind(now_iso)
    .fetch_optional(pool)
    .await?;

    Ok(row
        .as_ref()
        .map(row_to_user_record)
        .transpose()?
        .map(|r| r.user))
}

pub async fn delete_session(pool: &SqlitePool, raw_token: &str) -> Result<bool, DbError> {
    let token_hash = hash_token(raw_token);
    let res = sqlx::query("DELETE FROM sessions WHERE token = ?1")
        .bind(&token_hash)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_user_sessions(pool: &SqlitePool, user_id: i64) -> Result<u64, DbError> {
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = ?1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn purge_expired_sessions(pool: &SqlitePool, now_iso: &str) -> Result<u64, DbError> {
    let res = sqlx::query("DELETE FROM sessions WHERE expires_at <= ?1")
        .bind(now_iso)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
