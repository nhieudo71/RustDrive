//! Paired devices & single-use 5-minute QR pairing tokens repository (Task 2.3).

use chrono::{DateTime, Utc};
use rustdrive_core::devices::validate_pairing_token_state;
use rustdrive_core::{Device, DevicePlatform, User};
use sqlx::{Row, SqlitePool};

use crate::users::row_to_user_record;
use crate::DbError;

fn row_to_device(row: &sqlx::sqlite::SqliteRow) -> Result<Device, DbError> {
    let platform_str: String = row.try_get("platform")?;
    let platform = DevicePlatform::from_db_str(&platform_str)
        .ok_or_else(|| DbError::InvalidInput(format!("unknown platform: {platform_str}")))?;
    Ok(Device {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        name: row.try_get("name")?,
        platform,
        last_seen_at: row.try_get("last_seen_at")?,
        revoked_at: row.try_get("revoked_at")?,
        created_at: row.try_get("created_at")?,
    })
}

pub async fn create_pairing_token(
    pool: &SqlitePool,
    token_hash: &str,
    user_id: i64,
    device_name: Option<&str>,
    expires_at: &str,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO pairing_tokens (token_hash, user_id, device_name, expires_at) \
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(device_name)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Atomically validates and consumes a single-use QR pairing token, creating the paired device.
pub async fn consume_pairing_token_and_create_device(
    pool: &SqlitePool,
    pairing_token_hash: &str,
    device_name: &str,
    platform: DevicePlatform,
    device_token_hash: &str,
    now: DateTime<Utc>,
) -> Result<(Device, User), DbError> {
    let mut tx = pool.begin().await?;
    let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    let pt_row = sqlx::query(
        "SELECT token_hash, user_id, expires_at, used_at FROM pairing_tokens WHERE token_hash = ?1",
    )
    .bind(pairing_token_hash)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(pt) = pt_row else {
        return Err(DbError::Core(rustdrive_core::AppError::unauthorized(
            "INVALID_PAIRING_TOKEN",
            "Invalid pairing token",
        )));
    };

    let user_id: i64 = pt.try_get("user_id")?;
    let expires_at: String = pt.try_get("expires_at")?;
    let used_at: Option<String> = pt.try_get("used_at")?;

    validate_pairing_token_state(used_at.as_deref(), &expires_at, now)?;

    let mark_used = sqlx::query(
        "UPDATE pairing_tokens SET used_at = ?1 WHERE token_hash = ?2 AND used_at IS NULL",
    )
    .bind(&now_iso)
    .bind(pairing_token_hash)
    .execute(&mut *tx)
    .await?;

    if mark_used.rows_affected() != 1 {
        return Err(DbError::Gone(
            "Pairing token has already been used".to_string(),
        ));
    }

    let user_row = sqlx::query(
        "SELECT id, username, password_hash, role, quota_bytes, used_bytes, disabled, created_at, updated_at \
         FROM users WHERE id = ?1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| DbError::NotFound("Pairing user no longer exists".to_string()))?;

    let user = row_to_user_record(&user_row)?.user;
    if user.disabled {
        return Err(DbError::Core(rustdrive_core::AppError::forbidden(
            "USER_DISABLED",
            "Account is disabled",
        )));
    }

    let dev_row = sqlx::query(
        "INSERT INTO devices (user_id, name, platform, token_hash, last_seen_at) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         RETURNING id, user_id, name, platform, last_seen_at, revoked_at, created_at",
    )
    .bind(user_id)
    .bind(device_name)
    .bind(platform.as_str())
    .bind(device_token_hash)
    .bind(&now_iso)
    .fetch_one(&mut *tx)
    .await?;

    let device = row_to_device(&dev_row)?;
    tx.commit().await?;
    Ok((device, user))
}

pub async fn list_devices_for_user(
    pool: &SqlitePool,
    user_id: i64,
) -> Result<Vec<Device>, DbError> {
    let rows = sqlx::query(
        "SELECT id, user_id, name, platform, last_seen_at, revoked_at, created_at \
         FROM devices WHERE user_id = ?1 ORDER BY id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    rows.iter().map(row_to_device).collect()
}

pub async fn list_all_devices(pool: &SqlitePool) -> Result<Vec<Device>, DbError> {
    let rows = sqlx::query(
        "SELECT id, user_id, name, platform, last_seen_at, revoked_at, created_at \
         FROM devices ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    rows.iter().map(row_to_device).collect()
}

pub async fn get_device_by_id(
    pool: &SqlitePool,
    device_id: i64,
) -> Result<Option<Device>, DbError> {
    let row = sqlx::query(
        "SELECT id, user_id, name, platform, last_seen_at, revoked_at, created_at \
         FROM devices WHERE id = ?1",
    )
    .bind(device_id)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(row_to_device).transpose()
}

/// Authenticates a device bearer token by SHA-256 hash.
/// Immediately rejects revoked devices (`revoked_at IS NOT NULL`) and disabled users.
pub async fn authenticate_device_token(
    pool: &SqlitePool,
    token_hash: &str,
) -> Result<Option<(Device, User)>, DbError> {
    let row = sqlx::query(
        "SELECT d.id AS dev_id, d.user_id AS dev_user_id, d.name AS dev_name, \
                d.platform AS dev_platform, d.last_seen_at AS dev_last_seen_at, \
                d.revoked_at AS dev_revoked_at, d.created_at AS dev_created_at, \
                u.id, u.username, u.password_hash, u.role, u.quota_bytes, u.used_bytes, \
                u.disabled, u.created_at, u.updated_at \
         FROM devices d \
         JOIN users u ON u.id = d.user_id \
         WHERE d.token_hash = ?1 AND d.revoked_at IS NULL AND u.disabled = 0",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };

    let platform_str: String = r.try_get("dev_platform")?;
    let platform = DevicePlatform::from_db_str(&platform_str)
        .ok_or_else(|| DbError::InvalidInput(format!("unknown platform: {platform_str}")))?;
    let device = Device {
        id: r.try_get("dev_id")?,
        user_id: r.try_get("dev_user_id")?,
        name: r.try_get("dev_name")?,
        platform,
        last_seen_at: r.try_get("dev_last_seen_at")?,
        revoked_at: r.try_get("dev_revoked_at")?,
        created_at: r.try_get("dev_created_at")?,
    };
    let user = row_to_user_record(&r)?.user;

    sqlx::query(
        "UPDATE devices SET last_seen_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
    )
    .bind(device.id)
    .execute(pool)
    .await?;

    Ok(Some((device, user)))
}

pub async fn revoke_device(pool: &SqlitePool, device_id: i64) -> Result<bool, DbError> {
    let res = sqlx::query(
        "UPDATE devices SET revoked_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         WHERE id = ?1 AND revoked_at IS NULL",
    )
    .bind(device_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_user_devices(pool: &SqlitePool, user_id: i64) -> Result<Vec<Device>, DbError> {
    list_devices_for_user(pool, user_id).await
}

/// Revokes a paired device only if it belongs to `user_id` (`WHERE id = ?1 AND user_id = ?2`).
pub async fn revoke_user_device(
    pool: &SqlitePool,
    user_id: i64,
    device_id: i64,
) -> Result<bool, DbError> {
    let res = sqlx::query(
        "UPDATE devices \
         SET revoked_at = COALESCE(revoked_at, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')) \
         WHERE id = ?1 AND user_id = ?2",
    )
    .bind(device_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}
