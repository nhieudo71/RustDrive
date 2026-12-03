//! Public share links repository (Task 2.10).

use rustdrive_core::shares::build_share_url;
use rustdrive_core::{NodeKind, Share, ShareWithNode};
use sqlx::{Row, SqlitePool};

use crate::nodes::ZipEntryMeta;
use crate::DbError;

fn row_to_share(row: &sqlx::sqlite::SqliteRow) -> Result<Share, DbError> {
    let kind_str: String = row.try_get("node_kind")?;
    let node_kind = NodeKind::from_db_str(&kind_str)
        .ok_or_else(|| DbError::InvalidInput(format!("unknown node kind: {kind_str}")))?;
    let token: String = row.try_get("token")?;
    let pw: Option<String> = row.try_get("password_hash")?;
    let allow_dl: i64 = row.try_get("allow_download")?;

    Ok(Share {
        id: row.try_get("id")?,
        node_id: row.try_get("node_id")?,
        node_name: row.try_get("node_name")?,
        node_kind,
        created_by: row.try_get("created_by")?,
        share_url: build_share_url(&token),
        token,
        has_password: pw.is_some(),
        allow_download: allow_dl != 0,
        expires_at: row.try_get("expires_at")?,
        created_at: row.try_get("created_at")?,
    })
}

pub async fn create_share(
    pool: &SqlitePool,
    node_id: i64,
    created_by: i64,
    token: &str,
    password_hash: Option<&str>,
    allow_download: bool,
    expires_at: Option<&str>,
) -> Result<Share, DbError> {
    let node_row =
        sqlx::query("SELECT name, kind, trashed_at FROM nodes WHERE id = ?1 AND owner_id = ?2")
            .bind(node_id)
            .bind(created_by)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| DbError::NotFound("Node not found".to_string()))?;

    let trashed_at: Option<String> = node_row.try_get("trashed_at")?;
    if trashed_at.is_some() {
        return Err(DbError::NotFound("Cannot share a trashed node".to_string()));
    }

    let allow_int: i64 = if allow_download { 1 } else { 0 };
    let inserted_id: i64 = sqlx::query_scalar(
        "INSERT INTO shares (node_id, created_by, token, password_hash, allow_download, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) RETURNING id",
    )
    .bind(node_id)
    .bind(created_by)
    .bind(token)
    .bind(password_hash)
    .bind(allow_int)
    .bind(expires_at)
    .fetch_one(pool)
    .await?;

    let row = sqlx::query(
        "SELECT s.id, s.node_id, n.name AS node_name, n.kind AS node_kind, \
                s.created_by, s.token, s.password_hash, s.allow_download, \
                s.expires_at, s.created_at \
         FROM shares s JOIN nodes n ON n.id = s.node_id \
         WHERE s.id = ?1",
    )
    .bind(inserted_id)
    .fetch_one(pool)
    .await?;

    row_to_share(&row)
}

pub async fn list_shares_by_user(pool: &SqlitePool, user_id: i64) -> Result<Vec<Share>, DbError> {
    let rows = sqlx::query(
        "SELECT s.id, s.node_id, n.name AS node_name, n.kind AS node_kind, \
                s.created_by, s.token, s.password_hash, s.allow_download, \
                s.expires_at, s.created_at \
         FROM shares s \
         JOIN nodes n ON n.id = s.node_id \
         WHERE s.created_by = ?1 AND n.trashed_at IS NULL \
         ORDER BY s.id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    rows.iter().map(row_to_share).collect()
}

pub async fn delete_share(pool: &SqlitePool, share_id: i64, user_id: i64) -> Result<bool, DbError> {
    let res = sqlx::query("DELETE FROM shares WHERE id = ?1 AND created_by = ?2")
        .bind(share_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn get_share_by_token(
    pool: &SqlitePool,
    token: &str,
) -> Result<Option<ShareWithNode>, DbError> {
    let row = sqlx::query(
        "SELECT s.id, s.node_id, n.owner_id, n.name AS node_name, n.kind AS node_kind, \
                n.size_bytes, n.mime, n.trashed_at, \
                b.uuid AS blob_uuid, b.sha256 AS blob_sha256, \
                s.token, s.password_hash, s.allow_download, s.expires_at \
         FROM shares s \
         JOIN nodes n ON n.id = s.node_id \
         LEFT JOIN blobs b ON b.id = n.blob_id \
         WHERE s.token = ?1",
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let kind_str: String = r.try_get("node_kind")?;
    let node_kind = NodeKind::from_db_str(&kind_str)
        .ok_or_else(|| DbError::InvalidInput(format!("unknown node kind: {kind_str}")))?;
    let allow_dl: i64 = r.try_get("allow_download")?;

    Ok(Some(ShareWithNode {
        id: r.try_get("id")?,
        node_id: r.try_get("node_id")?,
        owner_id: r.try_get("owner_id")?,
        node_name: r.try_get("node_name")?,
        node_kind,
        size_bytes: r.try_get("size_bytes")?,
        mime: r.try_get("mime")?,
        trashed_at: r.try_get("trashed_at")?,
        blob_uuid: r.try_get("blob_uuid")?,
        blob_sha256: r.try_get("blob_sha256")?,
        token: r.try_get("token")?,
        password_hash: r.try_get("password_hash")?,
        allow_download: allow_dl != 0,
        expires_at: r.try_get("expires_at")?,
    }))
}

/// Collects active files inside a shared folder for streaming ZIP download.
pub async fn collect_shared_folder_zip_entries(
    pool: &SqlitePool,
    node_id: i64,
    owner_id: i64,
) -> Result<Vec<ZipEntryMeta>, DbError> {
    crate::nodes::collect_zip_entries(pool, owner_id, &[node_id]).await
}
