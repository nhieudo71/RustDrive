//! Web cookie sessions repository (Task 2.2, LOW-01 hashed session tokens, Gói 1 session tracking).

use rustdrive_core::auth::{generate_session_id, hash_token};
use rustdrive_core::{SessionInfo, User};
use sqlx::{Row, SqlitePool};

use crate::users::row_to_user_record;
use crate::DbError;

const MAX_USER_AGENT_CHARS: usize = 160;
const MAX_IP_HINT_CHARS: usize = 64;

fn truncate_chars(input: &str, max_chars: usize) -> String {
    input.chars().take(max_chars).collect()
}

pub async fn create_session(
    pool: &SqlitePool,
    raw_token: &str,
    user_id: i64,
    expires_at: &str,
) -> Result<(), DbError> {
    create_session_with_meta(pool, raw_token, user_id, expires_at, "", "").await?;
    Ok(())
}

pub async fn create_session_with_meta(
    pool: &SqlitePool,
    raw_token: &str,
    user_id: i64,
    expires_at: &str,
    user_agent: &str,
    ip_hint: &str,
) -> Result<String, DbError> {
    let token_hash = hash_token(raw_token);
    let session_id = generate_session_id();
    let ua = truncate_chars(user_agent.trim(), MAX_USER_AGENT_CHARS);
    let ip = truncate_chars(ip_hint.trim(), MAX_IP_HINT_CHARS);

    sqlx::query(
        "INSERT INTO sessions (token, user_id, expires_at, session_id, user_agent, ip_hint, last_seen_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
    )
    .bind(&token_hash)
    .bind(user_id)
    .bind(expires_at)
    .bind(&session_id)
    .bind(&ua)
    .bind(&ip)
    .execute(pool)
    .await?;

    Ok(session_id)
}

pub async fn get_session_user(
    pool: &SqlitePool,
    raw_token: &str,
    now_iso: &str,
) -> Result<Option<User>, DbError> {
    Ok(get_session_with_id(pool, raw_token, now_iso)
        .await?
        .map(|(user, _, _)| user))
}

/// Validates an active cookie session and updates `last_seen_at`.
/// Returns `(User, session_id, token_hash)` when valid.
pub async fn get_session_with_id(
    pool: &SqlitePool,
    raw_token: &str,
    now_iso: &str,
) -> Result<Option<(User, String, String)>, DbError> {
    let token_hash = hash_token(raw_token);
    let row = sqlx::query(
        "SELECT s.session_id, u.id, u.username, u.password_hash, u.role, u.quota_bytes, \
                u.used_bytes, u.disabled, u.created_at, u.updated_at \
         FROM sessions s \
         JOIN users u ON u.id = s.user_id \
         WHERE s.token = ?1 AND s.expires_at > ?2 AND u.disabled = 0",
    )
    .bind(&token_hash)
    .bind(now_iso)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };

    let session_id: String = r.try_get("session_id")?;
    let user = row_to_user_record(&r)?.user;

    sqlx::query("UPDATE sessions SET last_seen_at = ?1 WHERE token = ?2")
        .bind(now_iso)
        .bind(&token_hash)
        .execute(pool)
        .await?;

    Ok(Some((user, session_id, token_hash)))
}

pub async fn list_user_sessions(
    pool: &SqlitePool,
    user_id: i64,
    current_token_hash: Option<&str>,
) -> Result<Vec<SessionInfo>, DbError> {
    let rows = sqlx::query(
        "SELECT token, session_id, user_agent, ip_hint, created_at, last_seen_at, expires_at \
         FROM sessions \
         WHERE user_id = ?1 AND expires_at > strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         ORDER BY last_seen_at DESC, created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let token: String = r.try_get("token")?;
        let is_current = current_token_hash.is_some_and(|h| h == token);
        out.push(SessionInfo {
            session_id: r.try_get("session_id")?,
            user_agent: r.try_get("user_agent")?,
            ip_hint: r.try_get("ip_hint")?,
            created_at: r.try_get("created_at")?,
            last_seen_at: r.try_get("last_seen_at")?,
            expires_at: r.try_get("expires_at")?,
            is_current,
        });
    }
    Ok(out)
}

pub async fn delete_session(pool: &SqlitePool, raw_token: &str) -> Result<bool, DbError> {
    let token_hash = hash_token(raw_token);
    let res = sqlx::query("DELETE FROM sessions WHERE token = ?1")
        .bind(&token_hash)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_user_session_by_id(
    pool: &SqlitePool,
    user_id: i64,
    session_id: &str,
) -> Result<bool, DbError> {
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = ?1 AND session_id = ?2")
        .bind(user_id)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_other_user_sessions(
    pool: &SqlitePool,
    user_id: i64,
    keep_token_hash: &str,
) -> Result<u64, DbError> {
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = ?1 AND token != ?2")
        .bind(user_id)
        .bind(keep_token_hash)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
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
