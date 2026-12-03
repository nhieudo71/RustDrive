//! Resumable tus 1.0 upload session repository (Task 2.5).

use rustdrive_core::{validate_node_name, BlobRecord, Node, UploadSession};
use sqlx::{Row, SqlitePool};

use crate::nodes::row_to_node;
use crate::DbError;

fn row_to_upload(row: &sqlx::sqlite::SqliteRow) -> Result<UploadSession, DbError> {
    Ok(UploadSession {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        parent_id: row.try_get("parent_id")?,
        filename: row.try_get("filename")?,
        mime: row.try_get("mime")?,
        total_size: row.try_get("total_size")?,
        received_bytes: row.try_get("received_bytes")?,
        sha256: row.try_get("sha256")?,
        temp_path: row.try_get("temp_path")?,
        expires_at: row.try_get("expires_at")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/// Maximum concurrent in-progress tus upload sessions allowed per user (MEDIUM-06).
pub const MAX_OPEN_UPLOADS_PER_USER: i64 = 32;

#[allow(clippy::too_many_arguments)]
pub async fn create_upload(
    pool: &SqlitePool,
    id: &str,
    user_id: i64,
    parent_id: Option<i64>,
    filename: &str,
    mime: &str,
    total_size: i64,
    temp_path: &str,
    expires_at: &str,
) -> Result<UploadSession, DbError> {
    validate_node_name(filename)?;
    if total_size < 0 {
        return Err(DbError::InvalidInput("total_size must be >= 0".to_string()));
    }

    let mut tx = pool.begin().await?;

    // Check user quota including pending tus uploads & enforce open upload cap (MEDIUM-06).
    let quota_row = sqlx::query("SELECT quota_bytes, used_bytes FROM users WHERE id = ?1")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| DbError::NotFound("User not found".to_string()))?;
    let quota_bytes: i64 = quota_row.try_get("quota_bytes")?;
    let used_bytes: i64 = quota_row.try_get("used_bytes")?;

    let pending_row = sqlx::query(
        "SELECT COUNT(*) AS open_cnt, COALESCE(SUM(total_size), 0) AS pending_bytes \
         FROM uploads WHERE user_id = ?1",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    let open_cnt: i64 = pending_row.try_get("open_cnt")?;
    let pending_bytes: i64 = pending_row.try_get("pending_bytes")?;

    if open_cnt >= MAX_OPEN_UPLOADS_PER_USER {
        return Err(DbError::Core(rustdrive_core::AppError::too_many_requests(
            "TOO_MANY_OPEN_UPLOADS",
            format!("Maximum of {MAX_OPEN_UPLOADS_PER_USER} concurrent open uploads reached"),
            60,
        )));
    }

    if quota_bytes > 0
        && used_bytes
            .saturating_add(pending_bytes)
            .saturating_add(total_size)
            > quota_bytes
    {
        return Err(DbError::QuotaExceeded);
    }

    if let Some(pid) = parent_id {
        let p_row =
            sqlx::query("SELECT kind, trashed_at FROM nodes WHERE id = ?1 AND owner_id = ?2")
                .bind(pid)
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| DbError::NotFound("Parent folder not found".to_string()))?;
        let kind: String = p_row.try_get("kind")?;
        let trashed_at: Option<String> = p_row.try_get("trashed_at")?;
        if kind != "folder" || trashed_at.is_some() {
            return Err(DbError::NotFound("Parent folder not available".to_string()));
        }
    }

    let row = sqlx::query(
        "INSERT INTO uploads (id, user_id, parent_id, filename, mime, total_size, received_bytes, temp_path, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8) \
         RETURNING id, user_id, parent_id, filename, mime, total_size, received_bytes, \
                   sha256, temp_path, expires_at, created_at, updated_at",
    )
    .bind(id)
    .bind(user_id)
    .bind(parent_id)
    .bind(filename)
    .bind(mime)
    .bind(total_size)
    .bind(temp_path)
    .bind(expires_at)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    row_to_upload(&row)
}

pub async fn get_upload(
    pool: &SqlitePool,
    id: &str,
    user_id: i64,
) -> Result<Option<UploadSession>, DbError> {
    let row = sqlx::query(
        "SELECT id, user_id, parent_id, filename, mime, total_size, received_bytes, \
                sha256, temp_path, expires_at, created_at, updated_at \
         FROM uploads WHERE id = ?1 AND user_id = ?2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_upload).transpose()
}

pub async fn update_upload_offset(
    pool: &SqlitePool,
    id: &str,
    received_bytes: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE uploads SET received_bytes = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         WHERE id = ?2",
    )
    .bind(received_bytes)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_upload(
    pool: &SqlitePool,
    id: &str,
    user_id: i64,
) -> Result<Option<UploadSession>, DbError> {
    let existing = get_upload(pool, id, user_id).await?;
    if existing.is_some() {
        sqlx::query("DELETE FROM uploads WHERE id = ?1 AND user_id = ?2")
            .bind(id)
            .bind(user_id)
            .execute(pool)
            .await?;
    }
    Ok(existing)
}

pub async fn count_active_uploads(pool: &SqlitePool) -> Result<i64, DbError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM uploads")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn list_active_upload_ids(pool: &SqlitePool) -> Result<Vec<String>, DbError> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM uploads")
        .fetch_all(pool)
        .await?;
    Ok(ids)
}

/// Removes expired `uploads` rows (`expires_at <= now_iso`) and returns their IDs
/// so the caller can unlink stale `.part` files on SSD `tmp_dir` (MEDIUM-06).
pub async fn purge_expired_uploads(
    pool: &SqlitePool,
    now_iso: &str,
) -> Result<Vec<String>, DbError> {
    let mut tx = pool.begin().await?;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM uploads WHERE expires_at <= ?1")
        .bind(now_iso)
        .fetch_all(&mut *tx)
        .await?;
    if !ids.is_empty() {
        sqlx::query("DELETE FROM uploads WHERE expires_at <= ?1")
            .bind(now_iso)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(ids)
}

/// Atomically commits a completed upload into `blobs`, `nodes`, updates `users.used_bytes`,
/// and removes the row from `uploads`.
#[allow(clippy::too_many_arguments)]
pub async fn finalize_upload_tx(
    pool: &SqlitePool,
    upload_id: &str,
    user_id: i64,
    parent_id: Option<i64>,
    filename: &str,
    mime: &str,
    size_bytes: i64,
    blob_uuid: &str,
    sha256: &str,
    backup_device_and_media: Option<(i64, &str)>,
) -> Result<(Node, BlobRecord), DbError> {
    let mut tx = pool.begin().await?;

    let quota_row = sqlx::query("SELECT quota_bytes, used_bytes FROM users WHERE id = ?1")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    let quota_bytes: i64 = quota_row.try_get("quota_bytes")?;
    let used_bytes: i64 = quota_row.try_get("used_bytes")?;
    if quota_bytes > 0 && used_bytes.saturating_add(size_bytes) > quota_bytes {
        return Err(DbError::QuotaExceeded);
    }

    let blob_row = sqlx::query(
        "INSERT INTO blobs (uuid, sha256, size_bytes, ref_count) \
         VALUES (?1, ?2, ?3, 1) \
         RETURNING id, uuid, sha256, size_bytes, ref_count, created_at",
    )
    .bind(blob_uuid)
    .bind(sha256)
    .bind(size_bytes)
    .fetch_one(&mut *tx)
    .await?;

    let blob = BlobRecord {
        id: blob_row.try_get("id")?,
        uuid: blob_row.try_get("uuid")?,
        sha256: blob_row.try_get("sha256")?,
        size_bytes: blob_row.try_get("size_bytes")?,
        ref_count: blob_row.try_get("ref_count")?,
        created_at: blob_row.try_get("created_at")?,
    };

    let node_row = sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, kind, blob_id, size_bytes, mime) \
         VALUES (?1, ?2, ?3, 'file', ?4, ?5, ?6) \
         RETURNING id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                   starred, trashed_at, created_at, updated_at",
    )
    .bind(user_id)
    .bind(parent_id)
    .bind(filename)
    .bind(blob.id)
    .bind(size_bytes)
    .bind(mime)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| DbError::from_sqlx(e, "An item with that name already exists in this folder"))?;

    let node = row_to_node(&node_row)?;

    sqlx::query(
        "UPDATE users SET used_bytes = used_bytes + ?1, \
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
    )
    .bind(size_bytes)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM uploads WHERE id = ?1")
        .bind(upload_id)
        .execute(&mut *tx)
        .await?;

    if let Some((device_id, media_id)) = backup_device_and_media {
        sqlx::query(
            "INSERT INTO backup_items (device_id, media_id, sha256, node_id) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(device_id, media_id) DO UPDATE SET \
               sha256 = excluded.sha256, node_id = excluded.node_id, \
               backed_up_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        )
        .bind(device_id)
        .bind(media_id)
        .bind(sha256)
        .bind(node.id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok((node, blob))
}
