//! FTS5 Vietnamese search, recent, starred, and trash view repositories (Task 2.9).

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rustdrive_core::{CursorPageNodes, Node, NodeKind};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

use crate::nodes::row_to_node;
use crate::DbError;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ViewCursor {
    key: String,
    id: i64,
}

fn encode_view_cursor(key: &str, id: i64) -> Result<String, DbError> {
    let json = serde_json::to_vec(&ViewCursor {
        key: key.to_string(),
        id,
    })
    .map_err(|e| DbError::InvalidInput(format!("cursor serialize: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(json))
}

fn decode_view_cursor(raw: &str) -> Result<ViewCursor, DbError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(raw)
        .map_err(|_| DbError::InvalidInput("Malformed cursor".to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|_| DbError::InvalidInput("Malformed cursor".to_string()))
}

/// Escapes arbitrary user input into a safe FTS5 MATCH expression using quoted prefix tokens.
/// Returns `None` if there are no searchable tokens.
pub fn build_safe_fts5_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|t| t.replace('"', "").trim().to_string())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

/// Full-text search across active (non-trashed) nodes owned by `owner_id` using SQLite FTS5.
pub async fn search_nodes(
    pool: &SqlitePool,
    owner_id: i64,
    raw_query: &str,
    kind_filter: Option<NodeKind>,
    mime_prefix: Option<&str>,
    cursor: Option<&str>,
    limit: i64,
) -> Result<CursorPageNodes, DbError> {
    let Some(fts_query) = build_safe_fts5_query(raw_query) else {
        return Err(DbError::InvalidInput(
            "Search query must not be empty".to_string(),
        ));
    };

    let clamped_limit = limit.clamp(1, 500);
    let fetch_limit = clamped_limit + 1;
    let decoded = cursor.map(decode_view_cursor).transpose()?;
    let last_id = decoded.map(|c| c.id);

    let kind_str = kind_filter.map(NodeKind::as_str);
    let mime_like = mime_prefix.map(|p| format!("{p}%"));

    let rows = if let Some(cid) = last_id {
        sqlx::query(
            "SELECT n.id, n.owner_id, n.parent_id, n.name, n.kind, n.blob_id, n.size_bytes, \
                    n.mime, n.starred, n.trashed_at, n.created_at, n.updated_at \
             FROM nodes_fts f \
             JOIN nodes n ON n.id = f.rowid \
             WHERE nodes_fts MATCH ?1 \
               AND n.owner_id = ?2 \
               AND n.trashed_at IS NULL \
               AND (?3 IS NULL OR n.kind = ?3) \
               AND (?4 IS NULL OR n.mime LIKE ?4) \
               AND n.id > ?5 \
             ORDER BY n.id ASC \
             LIMIT ?6",
        )
        .bind(&fts_query)
        .bind(owner_id)
        .bind(kind_str)
        .bind(mime_like.as_deref())
        .bind(cid)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            "SELECT n.id, n.owner_id, n.parent_id, n.name, n.kind, n.blob_id, n.size_bytes, \
                    n.mime, n.starred, n.trashed_at, n.created_at, n.updated_at \
             FROM nodes_fts f \
             JOIN nodes n ON n.id = f.rowid \
             WHERE nodes_fts MATCH ?1 \
               AND n.owner_id = ?2 \
               AND n.trashed_at IS NULL \
               AND (?3 IS NULL OR n.kind = ?3) \
               AND (?4 IS NULL OR n.mime LIKE ?4) \
             ORDER BY n.id ASC \
             LIMIT ?5",
        )
        .bind(&fts_query)
        .bind(owner_id)
        .bind(kind_str)
        .bind(mime_like.as_deref())
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    };

    paginate_view_rows(&rows, clamped_limit, |n| n.id.to_string())
}

pub async fn list_recent_nodes(
    pool: &SqlitePool,
    owner_id: i64,
    cursor: Option<&str>,
    limit: i64,
) -> Result<CursorPageNodes, DbError> {
    let clamped_limit = limit.clamp(1, 500);
    let fetch_limit = clamped_limit + 1;
    let decoded = cursor.map(decode_view_cursor).transpose()?;

    let rows = if let Some(c) = decoded {
        sqlx::query(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND trashed_at IS NULL AND kind = 'file' \
               AND (updated_at < ?2 OR (updated_at = ?2 AND id < ?3)) \
             ORDER BY updated_at DESC, id DESC \
             LIMIT ?4",
        )
        .bind(owner_id)
        .bind(&c.key)
        .bind(c.id)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND trashed_at IS NULL AND kind = 'file' \
             ORDER BY updated_at DESC, id DESC \
             LIMIT ?2",
        )
        .bind(owner_id)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    };

    paginate_view_rows(&rows, clamped_limit, |n| n.updated_at.clone())
}

pub async fn list_starred_nodes(
    pool: &SqlitePool,
    owner_id: i64,
    cursor: Option<&str>,
    limit: i64,
) -> Result<CursorPageNodes, DbError> {
    let clamped_limit = limit.clamp(1, 500);
    let fetch_limit = clamped_limit + 1;
    let decoded = cursor.map(decode_view_cursor).transpose()?;

    let rows = if let Some(c) = decoded {
        sqlx::query(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND starred = 1 AND trashed_at IS NULL \
               AND (updated_at < ?2 OR (updated_at = ?2 AND id < ?3)) \
             ORDER BY updated_at DESC, id DESC \
             LIMIT ?4",
        )
        .bind(owner_id)
        .bind(&c.key)
        .bind(c.id)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND starred = 1 AND trashed_at IS NULL \
             ORDER BY updated_at DESC, id DESC \
             LIMIT ?2",
        )
        .bind(owner_id)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    };

    paginate_view_rows(&rows, clamped_limit, |n| n.updated_at.clone())
}

pub async fn list_trashed_nodes(
    pool: &SqlitePool,
    owner_id: i64,
    cursor: Option<&str>,
    limit: i64,
) -> Result<CursorPageNodes, DbError> {
    let clamped_limit = limit.clamp(1, 500);
    let fetch_limit = clamped_limit + 1;
    let decoded = cursor.map(decode_view_cursor).transpose()?;

    let rows = if let Some(c) = decoded {
        sqlx::query(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND trashed_at IS NOT NULL \
               AND (trashed_at < ?2 OR (trashed_at = ?2 AND id < ?3)) \
             ORDER BY trashed_at DESC, id DESC \
             LIMIT ?4",
        )
        .bind(owner_id)
        .bind(&c.key)
        .bind(c.id)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND trashed_at IS NOT NULL \
             ORDER BY trashed_at DESC, id DESC \
             LIMIT ?2",
        )
        .bind(owner_id)
        .bind(fetch_limit)
        .fetch_all(pool)
        .await?
    };

    paginate_view_rows(&rows, clamped_limit, |n| {
        n.trashed_at.clone().unwrap_or_default()
    })
}

fn paginate_view_rows<F>(
    rows: &[sqlx::sqlite::SqliteRow],
    clamped_limit: i64,
    key_fn: F,
) -> Result<CursorPageNodes, DbError>
where
    F: Fn(&Node) -> String,
{
    let mut items: Vec<Node> = rows.iter().map(row_to_node).collect::<Result<_, _>>()?;
    let has_more = items.len() as i64 > clamped_limit;
    if has_more {
        items.truncate(clamped_limit as usize);
    }
    let next_cursor = if has_more {
        items
            .last()
            .map(|last| encode_view_cursor(&key_fn(last), last.id))
            .transpose()?
    } else {
        None
    };

    Ok(CursorPageNodes {
        items,
        next_cursor,
        has_more,
        total_count: None,
    })
}

/// Also used for `SELECT rowid` check in tests.
#[allow(dead_code)]
fn _check_row_id(row: &sqlx::sqlite::SqliteRow) -> Result<i64, sqlx::Error> {
    row.try_get("id")
}
