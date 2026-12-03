//! User accounts & storage quota repository (Tasks 2.2, 2.16).

use rustdrive_core::{StorageQuota, User, UserRecord, UserRole};
use sqlx::{Row, SqlitePool};

use crate::DbError;

pub(crate) fn row_to_user_record(row: &sqlx::sqlite::SqliteRow) -> Result<UserRecord, DbError> {
    let role_str: String = row.try_get("role")?;
    let role = UserRole::from_db_str(&role_str)
        .ok_or_else(|| DbError::InvalidInput(format!("unknown user role: {role_str}")))?;
    let disabled_int: i64 = row.try_get("disabled")?;
    Ok(UserRecord {
        user: User {
            id: row.try_get("id")?,
            username: row.try_get("username")?,
            role,
            quota_bytes: row.try_get("quota_bytes")?,
            used_bytes: row.try_get("used_bytes")?,
            disabled: disabled_int != 0,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        },
        password_hash: row.try_get("password_hash")?,
    })
}

pub async fn count_users(pool: &SqlitePool) -> Result<i64, DbError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn create_user(
    pool: &SqlitePool,
    username: &str,
    password_hash: &str,
    role: UserRole,
    quota_bytes: i64,
) -> Result<User, DbError> {
    if quota_bytes < 0 {
        return Err(DbError::InvalidInput(
            "quota_bytes must be >= 0".to_string(),
        ));
    }
    let row = sqlx::query(
        "INSERT INTO users (username, password_hash, role, quota_bytes) \
         VALUES (?1, ?2, ?3, ?4) \
         RETURNING id, username, password_hash, role, quota_bytes, used_bytes, disabled, created_at, updated_at",
    )
    .bind(username)
    .bind(password_hash)
    .bind(role.as_str())
    .bind(quota_bytes)
    .fetch_one(pool)
    .await
    .map_err(|e| DbError::from_sqlx(e, "Username already exists"))?;

    Ok(row_to_user_record(&row)?.user)
}

pub async fn get_user_by_id(pool: &SqlitePool, id: i64) -> Result<Option<UserRecord>, DbError> {
    let row = sqlx::query(
        "SELECT id, username, password_hash, role, quota_bytes, used_bytes, disabled, created_at, updated_at \
         FROM users WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_user_record).transpose()
}

pub async fn get_user_by_username(
    pool: &SqlitePool,
    username: &str,
) -> Result<Option<UserRecord>, DbError> {
    let row = sqlx::query(
        "SELECT id, username, password_hash, role, quota_bytes, used_bytes, disabled, created_at, updated_at \
         FROM users WHERE username = ?1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_user_record).transpose()
}

pub async fn list_users(pool: &SqlitePool) -> Result<Vec<User>, DbError> {
    let rows = sqlx::query(
        "SELECT id, username, password_hash, role, quota_bytes, used_bytes, disabled, created_at, updated_at \
         FROM users ORDER BY id ASC",
    )
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|r| Ok(row_to_user_record(r)?.user))
        .collect()
}

pub async fn update_user(
    pool: &SqlitePool,
    id: i64,
    password_hash: Option<&str>,
    role: Option<UserRole>,
    quota_bytes: Option<i64>,
    disabled: Option<bool>,
) -> Result<Option<User>, DbError> {
    if let Some(q) = quota_bytes {
        if q < 0 {
            return Err(DbError::InvalidInput(
                "quota_bytes must be >= 0".to_string(),
            ));
        }
    }
    let Some(existing) = get_user_by_id(pool, id).await? else {
        return Ok(None);
    };

    let new_hash = password_hash.unwrap_or(&existing.password_hash);
    let new_role = role.unwrap_or(existing.user.role).as_str();
    let new_quota = quota_bytes.unwrap_or(existing.user.quota_bytes);
    let new_disabled = if disabled.unwrap_or(existing.user.disabled) {
        1_i64
    } else {
        0_i64
    };

    let row = sqlx::query(
        "UPDATE users \
         SET password_hash = ?1, role = ?2, quota_bytes = ?3, disabled = ?4, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         WHERE id = ?5 \
         RETURNING id, username, password_hash, role, quota_bytes, used_bytes, disabled, created_at, updated_at",
    )
    .bind(new_hash)
    .bind(new_role)
    .bind(new_quota)
    .bind(new_disabled)
    .bind(id)
    .fetch_one(pool)
    .await?;

    // Revoke all active sessions whenever account is disabled or password changes (LOW-01).
    if new_disabled == 1 || password_hash.is_some() {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1")
            .bind(id)
            .execute(pool)
            .await?;
    }

    Ok(Some(row_to_user_record(&row)?.user))
}

/// Deletes a user account and decrements `ref_count` for all blobs referenced by their nodes.
/// Returns the UUIDs of any orphaned blobs (`ref_count == 0`) that should be deleted from HDD.
pub async fn delete_user(pool: &SqlitePool, id: i64) -> Result<Option<Vec<String>>, DbError> {
    let mut tx = pool.begin().await?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id = ?1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Ok(None);
    }

    // Count references per blob_id owned by this user before cascade delete removes nodes.
    let blob_counts = sqlx::query(
        "SELECT blob_id, COUNT(*) AS cnt FROM nodes \
         WHERE owner_id = ?1 AND blob_id IS NOT NULL GROUP BY blob_id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    for row in &blob_counts {
        let blob_id: i64 = row.try_get("blob_id")?;
        let cnt: i64 = row.try_get("cnt")?;
        sqlx::query("UPDATE blobs SET ref_count = MAX(0, ref_count - ?1) WHERE id = ?2")
            .bind(cnt)
            .bind(blob_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query("DELETE FROM users WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let orphan_uuids: Vec<String> =
        sqlx::query_scalar("SELECT uuid FROM blobs WHERE ref_count <= 0")
            .fetch_all(&mut *tx)
            .await?;

    sqlx::query("DELETE FROM blobs WHERE ref_count <= 0")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(Some(orphan_uuids))
}

pub async fn get_storage_quota(
    pool: &SqlitePool,
    user_id: i64,
) -> Result<Option<StorageQuota>, DbError> {
    let Some(record) = get_user_by_id(pool, user_id).await? else {
        return Ok(None);
    };
    let u = record.user;
    let (available_bytes, usage_pct) = if u.quota_bytes == 0 {
        (None, None)
    } else {
        let avail = (u.quota_bytes - u.used_bytes).max(0);
        let pct = (u.used_bytes as f64 / u.quota_bytes as f64) * 100.0;
        (Some(avail), Some((pct * 100.0).round() / 100.0))
    };
    Ok(Some(StorageQuota {
        user_id: u.id,
        quota_bytes: u.quota_bytes,
        used_bytes: u.used_bytes,
        available_bytes,
        usage_pct,
    }))
}

pub async fn total_storage_stats(pool: &SqlitePool) -> Result<(i64, i64), DbError> {
    let row = sqlx::query(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(used_bytes), 0) AS total_used FROM users",
    )
    .fetch_one(pool)
    .await?;
    Ok((row.try_get("cnt")?, row.try_get("total_used")?))
}
