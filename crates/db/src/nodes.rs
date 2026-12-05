//! Virtual drive tree (`nodes`) repository with keyset cursor pagination,
//! SSD metadata-only rename/move/star, subtree copy, and trash/restore/purge (Tasks 2.4, 2.6, 2.7).

use std::collections::HashMap;

use rustdrive_core::nodes::{is_image_thumb_mime, PageCursor};
use rustdrive_core::{
    validate_node_name, BlobRecord, CursorPageNodes, Node, NodeKind, NodeSortField, SortOrder,
};
use sqlx::{Row, SqlitePool};

use crate::DbError;

#[derive(Debug, Clone)]
pub struct ZipEntryMeta {
    pub archive_path: String,
    pub blob_uuid: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone)]
pub struct PurgeOutcome {
    pub deleted_nodes: i64,
    pub reclaimed_bytes: i64,
    pub orphan_blob_uuids: Vec<String>,
}

pub(crate) fn row_to_node(row: &sqlx::sqlite::SqliteRow) -> Result<Node, DbError> {
    let kind_str: String = row.try_get("kind")?;
    let kind = NodeKind::from_db_str(&kind_str)
        .ok_or_else(|| DbError::InvalidInput(format!("unknown node kind: {kind_str}")))?;
    let starred_int: i64 = row.try_get("starred")?;
    let mime: Option<String> = row.try_get("mime")?;
    let has_thumbnail = kind == NodeKind::File && mime.as_deref().is_some_and(is_image_thumb_mime);

    Ok(Node {
        id: row.try_get("id")?,
        owner_id: row.try_get("owner_id")?,
        parent_id: row.try_get("parent_id")?,
        name: row.try_get("name")?,
        kind,
        blob_id: row.try_get("blob_id")?,
        size_bytes: row.try_get("size_bytes")?,
        mime,
        starred: starred_int != 0,
        trashed_at: row.try_get("trashed_at")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        has_thumbnail,
    })
}

pub async fn get_node_for_owner(
    pool: &SqlitePool,
    node_id: i64,
    owner_id: i64,
) -> Result<Option<Node>, DbError> {
    let row = sqlx::query(
        "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                starred, trashed_at, created_at, updated_at \
         FROM nodes WHERE id = ?1 AND owner_id = ?2",
    )
    .bind(node_id)
    .bind(owner_id)
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_node).transpose()
}

pub async fn get_node_with_blob_for_owner(
    pool: &SqlitePool,
    node_id: i64,
    owner_id: i64,
) -> Result<Option<(Node, Option<BlobRecord>)>, DbError> {
    let row = sqlx::query(
        "SELECT n.id, n.owner_id, n.parent_id, n.name, n.kind, n.blob_id, n.size_bytes, \
                n.mime, n.starred, n.trashed_at, n.created_at, n.updated_at, \
                b.id AS b_id, b.uuid AS b_uuid, b.sha256 AS b_sha256, \
                b.size_bytes AS b_size_bytes, b.ref_count AS b_ref_count, b.created_at AS b_created_at \
         FROM nodes n \
         LEFT JOIN blobs b ON b.id = n.blob_id \
         WHERE n.id = ?1 AND n.owner_id = ?2",
    )
    .bind(node_id)
    .bind(owner_id)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let node = row_to_node(&r)?;
    let b_id: Option<i64> = r.try_get("b_id")?;
    let blob = if let Some(bid) = b_id {
        Some(BlobRecord {
            id: bid,
            uuid: r.try_get("b_uuid")?,
            sha256: r.try_get("b_sha256")?,
            size_bytes: r.try_get("b_size_bytes")?,
            ref_count: r.try_get("b_ref_count")?,
            created_at: r.try_get("b_created_at")?,
        })
    } else {
        None
    };
    Ok(Some((node, blob)))
}

async fn ensure_active_folder(
    pool: &SqlitePool,
    owner_id: i64,
    folder_id: i64,
) -> Result<(), DbError> {
    let row = sqlx::query("SELECT kind, trashed_at FROM nodes WHERE id = ?1 AND owner_id = ?2")
        .bind(folder_id)
        .bind(owner_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| DbError::NotFound("Parent folder not found".to_string()))?;

    let kind: String = row.try_get("kind")?;
    let trashed_at: Option<String> = row.try_get("trashed_at")?;
    if kind != "folder" {
        return Err(DbError::InvalidInput(
            "Target parent is not a folder".to_string(),
        ));
    }
    if trashed_at.is_some() {
        return Err(DbError::NotFound("Parent folder is in trash".to_string()));
    }
    Ok(())
}

pub async fn create_folder(
    pool: &SqlitePool,
    owner_id: i64,
    parent_id: Option<i64>,
    name: &str,
) -> Result<Node, DbError> {
    validate_node_name(name)?;
    if let Some(pid) = parent_id {
        ensure_active_folder(pool, owner_id, pid).await?;
    }

    let row = sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, kind, size_bytes) \
         VALUES (?1, ?2, ?3, 'folder', 0) \
         RETURNING id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                   starred, trashed_at, created_at, updated_at",
    )
    .bind(owner_id)
    .bind(parent_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .map_err(|e| DbError::from_sqlx(e, "An item with that name already exists in this folder"))?;

    row_to_node(&row)
}

#[allow(clippy::too_many_arguments)]
pub async fn list_children(
    pool: &SqlitePool,
    owner_id: i64,
    parent_id: Option<i64>,
    cursor: Option<&str>,
    limit: i64,
    sort: NodeSortField,
    order: SortOrder,
) -> Result<CursorPageNodes, DbError> {
    if let Some(pid) = parent_id {
        ensure_active_folder(pool, owner_id, pid).await?;
    }

    let clamped_limit = limit.clamp(1, 500);
    let fetch_limit = clamped_limit + 1;

    let decoded_cursor = cursor.map(PageCursor::decode).transpose()?;
    if let Some(ref c) = decoded_cursor {
        if c.sort != sort || c.order != order {
            return Err(DbError::InvalidInput(
                "Cursor does not match requested sort/order".to_string(),
            ));
        }
    }

    let parent_clause = if parent_id.is_some() {
        "parent_id = ?2"
    } else {
        "parent_id IS NULL"
    };

    let (cursor_clause, order_clause) = match (sort, order, &decoded_cursor) {
        (NodeSortField::Name, SortOrder::Asc, None) => ("", "ORDER BY kind ASC, name ASC, id ASC"),
        (NodeSortField::Name, SortOrder::Asc, Some(_)) => (
            "AND (kind, name, id) > (?3, ?4, ?5)",
            "ORDER BY kind ASC, name ASC, id ASC",
        ),
        (NodeSortField::Name, SortOrder::Desc, None) => {
            ("", "ORDER BY kind ASC, name DESC, id DESC")
        }
        (NodeSortField::Name, SortOrder::Desc, Some(_)) => (
            "AND (kind > ?3 OR (kind = ?3 AND (name < ?4 OR (name = ?4 AND id < ?5))))",
            "ORDER BY kind ASC, name DESC, id DESC",
        ),
        (NodeSortField::UpdatedAt, SortOrder::Asc, None) => {
            ("", "ORDER BY kind ASC, updated_at ASC, id ASC")
        }
        (NodeSortField::UpdatedAt, SortOrder::Asc, Some(_)) => (
            "AND (kind > ?3 OR (kind = ?3 AND (updated_at > ?4 OR (updated_at = ?4 AND id > ?5))))",
            "ORDER BY kind ASC, updated_at ASC, id ASC",
        ),
        (NodeSortField::UpdatedAt, SortOrder::Desc, None) => {
            ("", "ORDER BY kind ASC, updated_at DESC, id DESC")
        }
        (NodeSortField::UpdatedAt, SortOrder::Desc, Some(_)) => (
            "AND (kind > ?3 OR (kind = ?3 AND (updated_at < ?4 OR (updated_at = ?4 AND id < ?5))))",
            "ORDER BY kind ASC, updated_at DESC, id DESC",
        ),
        (NodeSortField::SizeBytes, SortOrder::Asc, None) => {
            ("", "ORDER BY kind ASC, size_bytes ASC, id ASC")
        }
        (NodeSortField::SizeBytes, SortOrder::Asc, Some(_)) => (
            "AND (kind > ?3 OR (kind = ?3 AND (size_bytes > ?4 OR (size_bytes = ?4 AND id > ?5))))",
            "ORDER BY kind ASC, size_bytes ASC, id ASC",
        ),
        (NodeSortField::SizeBytes, SortOrder::Desc, None) => {
            ("", "ORDER BY kind ASC, size_bytes DESC, id DESC")
        }
        (NodeSortField::SizeBytes, SortOrder::Desc, Some(_)) => (
            "AND (kind > ?3 OR (kind = ?3 AND (size_bytes < ?4 OR (size_bytes = ?4 AND id < ?5))))",
            "ORDER BY kind ASC, size_bytes DESC, id DESC",
        ),
    };

    let sql = format!(
        "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                starred, trashed_at, created_at, updated_at \
         FROM nodes \
         WHERE owner_id = ?1 AND {parent_clause} AND trashed_at IS NULL {cursor_clause} \
         {order_clause} \
         LIMIT ?6"
    );

    let rows = if let Some(ref c) = decoded_cursor {
        let mut query = sqlx::query(&sql)
            .bind(owner_id)
            .bind(parent_id)
            .bind(c.kind.as_str());
        match sort {
            NodeSortField::Name => {
                query = query.bind(&c.name);
            }
            NodeSortField::UpdatedAt => {
                query = query.bind(&c.updated_at);
            }
            NodeSortField::SizeBytes => {
                query = query.bind(c.size_bytes);
            }
        }
        query.bind(c.id).bind(fetch_limit).fetch_all(pool).await?
    } else {
        let sql_no_cursor = format!(
            "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                    starred, trashed_at, created_at, updated_at \
             FROM nodes \
             WHERE owner_id = ?1 AND {parent_clause} AND trashed_at IS NULL \
             {order_clause} \
             LIMIT ?3"
        );
        sqlx::query(&sql_no_cursor)
            .bind(owner_id)
            .bind(parent_id)
            .bind(fetch_limit)
            .fetch_all(pool)
            .await?
    };

    let mut items: Vec<Node> = rows.iter().map(row_to_node).collect::<Result<_, _>>()?;
    let has_more = items.len() as i64 > clamped_limit;
    if has_more {
        items.truncate(clamped_limit as usize);
    }

    let next_cursor = if has_more {
        items
            .last()
            .map(|last| {
                PageCursor {
                    sort,
                    order,
                    kind: last.kind,
                    name: last.name.clone(),
                    updated_at: last.updated_at.clone(),
                    size_bytes: last.size_bytes,
                    id: last.id,
                }
                .encode()
            })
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

/// Checks if `candidate_parent_id` is `node_id` or a descendant of `node_id` (cycle prevention).
async fn is_descendant_or_self(
    pool: &SqlitePool,
    owner_id: i64,
    node_id: i64,
    candidate_parent_id: i64,
) -> Result<bool, DbError> {
    if node_id == candidate_parent_id {
        return Ok(true);
    }
    let found: Option<i64> = sqlx::query_scalar(
        "WITH RECURSIVE anc(id, parent_id) AS ( \
             SELECT id, parent_id FROM nodes WHERE id = ?1 AND owner_id = ?2 \
             UNION ALL \
             SELECT n.id, n.parent_id FROM nodes n JOIN anc a ON n.id = a.parent_id WHERE n.owner_id = ?2 \
         ) \
         SELECT 1 FROM anc WHERE id = ?3 LIMIT 1",
    )
    .bind(candidate_parent_id)
    .bind(owner_id)
    .bind(node_id)
    .fetch_optional(pool)
    .await?;

    Ok(found.is_some())
}

/// Metadata-only update on SSD (`nodes` table). Never touches HDD blobs.
pub async fn update_node(
    pool: &SqlitePool,
    owner_id: i64,
    node_id: i64,
    name: Option<&str>,
    parent_id: Option<i64>,
    move_to_root: Option<bool>,
    starred: Option<bool>,
) -> Result<Option<Node>, DbError> {
    let Some(existing) = get_node_for_owner(pool, node_id, owner_id).await? else {
        return Ok(None);
    };
    if existing.trashed_at.is_some() {
        return Err(DbError::NotFound("Node is in trash".to_string()));
    }

    let new_name = match name {
        Some(n) => {
            validate_node_name(n)?;
            n.to_string()
        }
        None => existing.name.clone(),
    };

    let new_parent_id = if move_to_root == Some(true) {
        None
    } else if let Some(pid) = parent_id {
        ensure_active_folder(pool, owner_id, pid).await?;
        if existing.kind == NodeKind::Folder
            && is_descendant_or_self(pool, owner_id, node_id, pid).await?
        {
            return Err(DbError::InvalidInput(
                "Cannot move a folder into itself or one of its descendants".to_string(),
            ));
        }
        Some(pid)
    } else {
        existing.parent_id
    };

    let new_starred = if starred.unwrap_or(existing.starred) {
        1_i64
    } else {
        0_i64
    };

    let row = sqlx::query(
        "UPDATE nodes \
         SET name = ?1, parent_id = ?2, starred = ?3, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         WHERE id = ?4 AND owner_id = ?5 \
         RETURNING id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                   starred, trashed_at, created_at, updated_at",
    )
    .bind(&new_name)
    .bind(new_parent_id)
    .bind(new_starred)
    .bind(node_id)
    .bind(owner_id)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        DbError::from_sqlx(
            e,
            "An item with that name already exists in the destination folder",
        )
    })?;

    Ok(Some(row_to_node(&row)?))
}

/// Copies a file or folder subtree into `target_parent_id` (or root), enforcing quota
/// and incrementing `blobs.ref_count` without copying HDD bytes.
pub async fn copy_node(
    pool: &SqlitePool,
    owner_id: i64,
    node_id: i64,
    target_parent_id: Option<i64>,
    new_name: Option<&str>,
) -> Result<Option<Node>, DbError> {
    let Some(source) = get_node_for_owner(pool, node_id, owner_id).await? else {
        return Ok(None);
    };
    if source.trashed_at.is_some() {
        return Err(DbError::NotFound("Cannot copy a trashed item".to_string()));
    }

    if let Some(pid) = target_parent_id {
        ensure_active_folder(pool, owner_id, pid).await?;
        if source.kind == NodeKind::Folder
            && is_descendant_or_self(pool, owner_id, node_id, pid).await?
        {
            return Err(DbError::InvalidInput(
                "Cannot copy a folder into itself or one of its descendants".to_string(),
            ));
        }
    }

    let root_copy_name = match new_name {
        Some(n) => {
            validate_node_name(n)?;
            n.to_string()
        }
        None => source.name.clone(),
    };

    let mut tx = pool.begin().await?;

    // Collect full active subtree in breadth-first order.
    let rows = sqlx::query(
        "WITH RECURSIVE sub(id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, starred, trashed_at, created_at, updated_at, depth) AS ( \
             SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, starred, trashed_at, created_at, updated_at, 0 \
             FROM nodes WHERE id = ?1 AND owner_id = ?2 AND trashed_at IS NULL \
             UNION ALL \
             SELECT n.id, n.owner_id, n.parent_id, n.name, n.kind, n.blob_id, n.size_bytes, n.mime, n.starred, n.trashed_at, n.created_at, n.updated_at, sub.depth + 1 \
             FROM nodes n JOIN sub ON n.parent_id = sub.id \
             WHERE n.owner_id = ?2 AND n.trashed_at IS NULL \
         ) \
         SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, starred, trashed_at, created_at, updated_at \
         FROM sub ORDER BY depth ASC, id ASC",
    )
    .bind(node_id)
    .bind(owner_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut nodes_to_copy = Vec::with_capacity(rows.len());
    let mut total_added_bytes: i64 = 0;
    for r in &rows {
        let n = row_to_node(r)?;
        if n.kind == NodeKind::File {
            total_added_bytes = total_added_bytes.saturating_add(n.size_bytes);
        }
        nodes_to_copy.push(n);
    }

    // Check user quota.
    let quota_row = sqlx::query("SELECT quota_bytes, used_bytes FROM users WHERE id = ?1")
        .bind(owner_id)
        .fetch_one(&mut *tx)
        .await?;
    let quota_bytes: i64 = quota_row.try_get("quota_bytes")?;
    let used_bytes: i64 = quota_row.try_get("used_bytes")?;
    if quota_bytes > 0 && used_bytes.saturating_add(total_added_bytes) > quota_bytes {
        return Err(DbError::QuotaExceeded);
    }

    let mut id_map: HashMap<i64, i64> = HashMap::new();
    let mut created_root: Option<Node> = None;

    for (idx, item) in nodes_to_copy.iter().enumerate() {
        let dest_parent = if idx == 0 {
            target_parent_id
        } else {
            item.parent_id.and_then(|pid| id_map.get(&pid).copied())
        };
        let dest_name = if idx == 0 {
            root_copy_name.as_str()
        } else {
            item.name.as_str()
        };

        let inserted = sqlx::query(
            "INSERT INTO nodes (owner_id, parent_id, name, kind, blob_id, size_bytes, mime, starred) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0) \
             RETURNING id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                       starred, trashed_at, created_at, updated_at",
        )
        .bind(owner_id)
        .bind(dest_parent)
        .bind(dest_name)
        .bind(item.kind.as_str())
        .bind(item.blob_id)
        .bind(item.size_bytes)
        .bind(&item.mime)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::from_sqlx(e, "An item with that name already exists in the destination folder"))?;

        let new_node = row_to_node(&inserted)?;
        id_map.insert(item.id, new_node.id);
        if let Some(bid) = item.blob_id {
            sqlx::query("UPDATE blobs SET ref_count = ref_count + 1 WHERE id = ?1")
                .bind(bid)
                .execute(&mut *tx)
                .await?;
        }
        if idx == 0 {
            created_root = Some(new_node);
        }
    }

    if total_added_bytes > 0 {
        sqlx::query(
            "UPDATE users SET used_bytes = used_bytes + ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
        )
        .bind(total_added_bytes)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(created_root)
}

/// Soft deletes a node and its active descendants into Trash.
pub async fn soft_delete_node(
    pool: &SqlitePool,
    owner_id: i64,
    node_id: i64,
) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    let existing: Option<(Option<String>,)> =
        sqlx::query_as("SELECT trashed_at FROM nodes WHERE id = ?1 AND owner_id = ?2")
            .bind(node_id)
            .bind(owner_id)
            .fetch_optional(&mut *tx)
            .await?;

    let Some((trashed_at,)) = existing else {
        return Ok(false);
    };
    if trashed_at.is_some() {
        return Ok(true);
    }

    sqlx::query(
        "WITH RECURSIVE sub(id) AS ( \
             SELECT id FROM nodes WHERE id = ?1 AND owner_id = ?2 AND trashed_at IS NULL \
             UNION ALL \
             SELECT n.id FROM nodes n JOIN sub ON n.parent_id = sub.id \
             WHERE n.owner_id = ?2 AND n.trashed_at IS NULL \
         ) \
         UPDATE nodes \
         SET trashed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), \
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         WHERE id IN (SELECT id FROM sub)",
    )
    .bind(node_id)
    .bind(owner_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}

/// Restores a trashed node (and descendants trashed at the same time) back to active Drive.
pub async fn restore_node(
    pool: &SqlitePool,
    owner_id: i64,
    node_id: i64,
) -> Result<Option<Node>, DbError> {
    let mut tx = pool.begin().await?;
    let Some(existing) = get_node_for_owner(pool, node_id, owner_id).await? else {
        return Ok(None);
    };
    let Some(ref target_trashed_at) = existing.trashed_at else {
        return Err(DbError::Conflict("Node is not in trash".to_string()));
    };

    if let Some(pid) = existing.parent_id {
        let parent_row =
            sqlx::query("SELECT trashed_at FROM nodes WHERE id = ?1 AND owner_id = ?2")
                .bind(pid)
                .bind(owner_id)
                .fetch_optional(&mut *tx)
                .await?;
        match parent_row {
            None => {
                return Err(DbError::Conflict(
                    "Original parent folder no longer exists".to_string(),
                ));
            }
            Some(r) => {
                let p_trashed: Option<String> = r.try_get("trashed_at")?;
                if p_trashed.is_some() {
                    return Err(DbError::Conflict(
                        "Original parent folder is also in trash; restore parent first".to_string(),
                    ));
                }
            }
        }
    }

    // Check active sibling collision on the restored root item.
    let collision: Option<i64> = if let Some(pid) = existing.parent_id {
        sqlx::query_scalar(
            "SELECT id FROM nodes WHERE owner_id = ?1 AND parent_id = ?2 AND name = ?3 AND trashed_at IS NULL LIMIT 1",
        )
        .bind(owner_id)
        .bind(pid)
        .bind(&existing.name)
        .fetch_optional(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar(
            "SELECT id FROM nodes WHERE owner_id = ?1 AND parent_id IS NULL AND name = ?2 AND trashed_at IS NULL LIMIT 1",
        )
        .bind(owner_id)
        .bind(&existing.name)
        .fetch_optional(&mut *tx)
        .await?
    };

    if collision.is_some() {
        return Err(DbError::Conflict(
            "An active item with the same name already exists at the destination".to_string(),
        ));
    }

    sqlx::query(
        "WITH RECURSIVE sub(id) AS ( \
             SELECT id FROM nodes WHERE id = ?1 AND owner_id = ?2 \
             UNION ALL \
             SELECT n.id FROM nodes n JOIN sub ON n.parent_id = sub.id \
             WHERE n.owner_id = ?2 AND n.trashed_at = ?3 \
         ) \
         UPDATE nodes \
         SET trashed_at = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') \
         WHERE id IN (SELECT id FROM sub)",
    )
    .bind(node_id)
    .bind(owner_id)
    .bind(target_trashed_at)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query(
        "SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                starred, trashed_at, created_at, updated_at \
         FROM nodes WHERE id = ?1 AND owner_id = ?2",
    )
    .bind(node_id)
    .bind(owner_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Some(row_to_node(&row)?))
}

/// Permanently deletes a single node (and its subtree), decrementing `blobs.ref_count`
/// and user `used_bytes`, returning orphan blob UUIDs to unlink from HDD.
pub async fn permanent_delete_node(
    pool: &SqlitePool,
    owner_id: i64,
    node_id: i64,
) -> Result<Option<PurgeOutcome>, DbError> {
    let mut tx = pool.begin().await?;

    let exists: Option<i64> =
        sqlx::query_scalar("SELECT id FROM nodes WHERE id = ?1 AND owner_id = ?2")
            .bind(node_id)
            .bind(owner_id)
            .fetch_optional(&mut *tx)
            .await?;
    if exists.is_none() {
        return Ok(None);
    }

    let sub_rows = sqlx::query(
        "WITH RECURSIVE sub(id, kind, blob_id, size_bytes) AS ( \
             SELECT id, kind, blob_id, size_bytes FROM nodes WHERE id = ?1 AND owner_id = ?2 \
             UNION ALL \
             SELECT n.id, n.kind, n.blob_id, n.size_bytes FROM nodes n JOIN sub ON n.parent_id = sub.id \
             WHERE n.owner_id = ?2 \
         ) \
         SELECT id, kind, blob_id, size_bytes FROM sub",
    )
    .bind(node_id)
    .bind(owner_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut deleted_nodes: i64 = 0;
    let mut reclaimed_bytes: i64 = 0;
    let mut blob_decrements: HashMap<i64, i64> = HashMap::new();

    for r in &sub_rows {
        deleted_nodes += 1;
        let kind: String = r.try_get("kind")?;
        let size_bytes: i64 = r.try_get("size_bytes")?;
        let blob_id: Option<i64> = r.try_get("blob_id")?;
        if kind == "file" {
            reclaimed_bytes = reclaimed_bytes.saturating_add(size_bytes);
        }
        if let Some(bid) = blob_id {
            *blob_decrements.entry(bid).or_insert(0) += 1;
        }
    }

    sqlx::query("DELETE FROM nodes WHERE id = ?1 AND owner_id = ?2")
        .bind(node_id)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;

    for (bid, dec) in blob_decrements {
        sqlx::query("UPDATE blobs SET ref_count = MAX(0, ref_count - ?1) WHERE id = ?2")
            .bind(dec)
            .bind(bid)
            .execute(&mut *tx)
            .await?;
    }

    if reclaimed_bytes > 0 {
        sqlx::query(
            "UPDATE users SET used_bytes = MAX(0, used_bytes - ?1), \
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
        )
        .bind(reclaimed_bytes)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;
    }

    let orphan_blob_uuids: Vec<String> =
        sqlx::query_scalar("SELECT uuid FROM blobs WHERE ref_count <= 0")
            .fetch_all(&mut *tx)
            .await?;

    sqlx::query("DELETE FROM blobs WHERE ref_count <= 0")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(Some(PurgeOutcome {
        deleted_nodes,
        reclaimed_bytes,
        orphan_blob_uuids,
    }))
}

/// Empties all trashed items for a single user, returning reclaimed bytes and orphan blob UUIDs.
pub async fn empty_trash(pool: &SqlitePool, owner_id: i64) -> Result<PurgeOutcome, DbError> {
    let mut tx = pool.begin().await?;

    let rows = sqlx::query(
        "SELECT id, kind, blob_id, size_bytes FROM nodes WHERE owner_id = ?1 AND trashed_at IS NOT NULL",
    )
    .bind(owner_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut deleted_nodes: i64 = 0;
    let mut reclaimed_bytes: i64 = 0;
    let mut blob_decrements: HashMap<i64, i64> = HashMap::new();

    for r in &rows {
        deleted_nodes += 1;
        let kind: String = r.try_get("kind")?;
        let size_bytes: i64 = r.try_get("size_bytes")?;
        let blob_id: Option<i64> = r.try_get("blob_id")?;
        if kind == "file" {
            reclaimed_bytes = reclaimed_bytes.saturating_add(size_bytes);
        }
        if let Some(bid) = blob_id {
            *blob_decrements.entry(bid).or_insert(0) += 1;
        }
    }

    sqlx::query("DELETE FROM nodes WHERE owner_id = ?1 AND trashed_at IS NOT NULL")
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;

    for (bid, dec) in blob_decrements {
        sqlx::query("UPDATE blobs SET ref_count = MAX(0, ref_count - ?1) WHERE id = ?2")
            .bind(dec)
            .bind(bid)
            .execute(&mut *tx)
            .await?;
    }

    if reclaimed_bytes > 0 {
        sqlx::query(
            "UPDATE users SET used_bytes = MAX(0, used_bytes - ?1), \
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
        )
        .bind(reclaimed_bytes)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;
    }

    let orphan_blob_uuids: Vec<String> =
        sqlx::query_scalar("SELECT uuid FROM blobs WHERE ref_count <= 0")
            .fetch_all(&mut *tx)
            .await?;

    sqlx::query("DELETE FROM blobs WHERE ref_count <= 0")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(PurgeOutcome {
        deleted_nodes,
        reclaimed_bytes,
        orphan_blob_uuids,
    })
}

/// Global 30-day trash cleanup job across all users.
pub async fn purge_expired_trash(
    pool: &SqlitePool,
    cutoff_iso: &str,
) -> Result<PurgeOutcome, DbError> {
    let mut tx = pool.begin().await?;

    let rows = sqlx::query(
        "SELECT id, owner_id, kind, blob_id, size_bytes \
         FROM nodes WHERE trashed_at IS NOT NULL AND trashed_at <= ?1",
    )
    .bind(cutoff_iso)
    .fetch_all(&mut *tx)
    .await?;

    if rows.is_empty() {
        return Ok(PurgeOutcome {
            deleted_nodes: 0,
            reclaimed_bytes: 0,
            orphan_blob_uuids: Vec::new(),
        });
    }

    let mut deleted_nodes: i64 = 0;
    let mut total_reclaimed: i64 = 0;
    let mut user_reclaims: HashMap<i64, i64> = HashMap::new();
    let mut blob_decrements: HashMap<i64, i64> = HashMap::new();

    for r in &rows {
        deleted_nodes += 1;
        let owner_id: i64 = r.try_get("owner_id")?;
        let kind: String = r.try_get("kind")?;
        let size_bytes: i64 = r.try_get("size_bytes")?;
        let blob_id: Option<i64> = r.try_get("blob_id")?;
        if kind == "file" {
            total_reclaimed = total_reclaimed.saturating_add(size_bytes);
            *user_reclaims.entry(owner_id).or_insert(0) += size_bytes;
        }
        if let Some(bid) = blob_id {
            *blob_decrements.entry(bid).or_insert(0) += 1;
        }
    }

    sqlx::query("DELETE FROM nodes WHERE trashed_at IS NOT NULL AND trashed_at <= ?1")
        .bind(cutoff_iso)
        .execute(&mut *tx)
        .await?;

    for (bid, dec) in blob_decrements {
        sqlx::query("UPDATE blobs SET ref_count = MAX(0, ref_count - ?1) WHERE id = ?2")
            .bind(dec)
            .bind(bid)
            .execute(&mut *tx)
            .await?;
    }

    for (uid, reclaimed) in user_reclaims {
        if reclaimed > 0 {
            sqlx::query(
                "UPDATE users SET used_bytes = MAX(0, used_bytes - ?1), \
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
            )
            .bind(reclaimed)
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        }
    }

    let orphan_blob_uuids: Vec<String> =
        sqlx::query_scalar("SELECT uuid FROM blobs WHERE ref_count <= 0")
            .fetch_all(&mut *tx)
            .await?;

    sqlx::query("DELETE FROM blobs WHERE ref_count <= 0")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(PurgeOutcome {
        deleted_nodes,
        reclaimed_bytes: total_reclaimed,
        orphan_blob_uuids,
    })
}

/// Collects all active file entries under the requested `node_ids` (recursively for folders)
/// with deterministic relative archive paths for streaming ZIP downloads.
pub async fn collect_zip_entries(
    pool: &SqlitePool,
    owner_id: i64,
    node_ids: &[i64],
) -> Result<Vec<ZipEntryMeta>, DbError> {
    if node_ids.is_empty() {
        return Err(DbError::InvalidInput(
            "node_ids must not be empty".to_string(),
        ));
    }

    let mut result = Vec::new();
    for &root_id in node_ids {
        let Some(root) = get_node_for_owner(pool, root_id, owner_id).await? else {
            return Err(DbError::NotFound(format!("Node {root_id} not found")));
        };
        if root.trashed_at.is_some() {
            return Err(DbError::NotFound(format!("Node {root_id} is in trash")));
        }

        let rows = sqlx::query(
            "WITH RECURSIVE tree(id, name, kind, blob_id, size_bytes, rel_path) AS ( \
                 SELECT id, name, kind, blob_id, size_bytes, name FROM nodes \
                 WHERE id = ?1 AND owner_id = ?2 AND trashed_at IS NULL \
                 UNION ALL \
                 SELECT n.id, n.name, n.kind, n.blob_id, n.size_bytes, tree.rel_path || '/' || n.name \
                 FROM nodes n JOIN tree ON n.parent_id = tree.id \
                 WHERE n.owner_id = ?2 AND n.trashed_at IS NULL \
             ) \
             SELECT t.rel_path, t.size_bytes, b.uuid AS blob_uuid \
             FROM tree t \
             JOIN blobs b ON b.id = t.blob_id \
             WHERE t.kind = 'file' \
             ORDER BY t.rel_path ASC",
        )
        .bind(root_id)
        .bind(owner_id)
        .fetch_all(pool)
        .await?;

        for r in rows {
            result.push(ZipEntryMeta {
                archive_path: r.try_get("rel_path")?,
                blob_uuid: r.try_get("blob_uuid")?,
                size_bytes: r.try_get("size_bytes")?,
            });
        }
    }

    Ok(result)
}

#[derive(Debug, Clone)]
pub struct ExtractedFileInput {
    pub path_segments: Vec<String>,
    pub mime: String,
    pub size_bytes: i64,
    pub blob_uuid: String,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct ExtractCommitOutcome {
    pub extracted_files: usize,
    pub created_folders: usize,
    pub total_bytes: i64,
    pub target_parent_id: Option<i64>,
}

/// Returns `Ok(None)` if user has unlimited quota (`quota_bytes == 0`),
/// or `Ok(Some(remaining))` where `remaining >= 0`.
pub async fn get_user_remaining_quota(
    pool: &SqlitePool,
    user_id: i64,
) -> Result<Option<i64>, DbError> {
    let row = sqlx::query("SELECT quota_bytes, used_bytes FROM users WHERE id = ?1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| DbError::NotFound("User not found".to_string()))?;
    let quota_bytes: i64 = row.try_get("quota_bytes")?;
    let used_bytes: i64 = row.try_get("used_bytes")?;
    if quota_bytes == 0 {
        Ok(None)
    } else {
        Ok(Some((quota_bytes - used_bytes).max(0)))
    }
}

pub async fn verify_active_folder_for_owner(
    pool: &SqlitePool,
    owner_id: i64,
    folder_id: i64,
) -> Result<(), DbError> {
    ensure_active_folder(pool, owner_id, folder_id).await
}

async fn ensure_folder_chain_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    owner_id: i64,
    root_parent_id: Option<i64>,
    segments: &[String],
    cache: &mut HashMap<Vec<String>, i64>,
    created_folders: &mut usize,
) -> Result<Option<i64>, DbError> {
    let mut current_parent = root_parent_id;
    for i in 0..segments.len() {
        let prefix = &segments[..=i];
        if let Some(&cached_id) = cache.get(prefix) {
            current_parent = Some(cached_id);
            continue;
        }

        let seg = &segments[i];
        validate_node_name(seg)?;

        let existing = if let Some(pid) = current_parent {
            sqlx::query(
                "SELECT id, kind FROM nodes \
                 WHERE owner_id = ?1 AND parent_id = ?2 AND name = ?3 AND trashed_at IS NULL",
            )
            .bind(owner_id)
            .bind(pid)
            .bind(seg)
            .fetch_optional(&mut **tx)
            .await?
        } else {
            sqlx::query(
                "SELECT id, kind FROM nodes \
                 WHERE owner_id = ?1 AND parent_id IS NULL AND name = ?2 AND trashed_at IS NULL",
            )
            .bind(owner_id)
            .bind(seg)
            .fetch_optional(&mut **tx)
            .await?
        };

        let folder_id = if let Some(row) = existing {
            let id: i64 = row.try_get("id")?;
            let kind: String = row.try_get("kind")?;
            if kind != "folder" {
                return Err(DbError::Conflict(format!(
                    "Cannot create folder '{seg}': a file with that name already exists"
                )));
            }
            id
        } else {
            let row = sqlx::query(
                "INSERT INTO nodes (owner_id, parent_id, name, kind, size_bytes) \
                 VALUES (?1, ?2, ?3, 'folder', 0) RETURNING id",
            )
            .bind(owner_id)
            .bind(current_parent)
            .bind(seg)
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| DbError::from_sqlx(e, "An item with that name already exists"))?;
            *created_folders += 1;
            row.try_get("id")?
        };

        cache.insert(prefix.to_vec(), folder_id);
        current_parent = Some(folder_id);
    }

    Ok(current_parent)
}

/// Atomically commits extracted archive folders, blobs, file nodes, and user quota usage.
pub async fn commit_extracted_archive(
    pool: &SqlitePool,
    owner_id: i64,
    target_parent_id: Option<i64>,
    folders: &[Vec<String>],
    files: &[ExtractedFileInput],
) -> Result<ExtractCommitOutcome, DbError> {
    let mut tx = pool.begin().await?;

    if let Some(pid) = target_parent_id {
        let row =
            sqlx::query("SELECT kind, trashed_at FROM nodes WHERE id = ?1 AND owner_id = ?2")
                .bind(pid)
                .bind(owner_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| DbError::NotFound("Target parent folder not found".to_string()))?;
        let kind: String = row.try_get("kind")?;
        let trashed_at: Option<String> = row.try_get("trashed_at")?;
        if kind != "folder" {
            return Err(DbError::InvalidInput(
                "Target parent is not a folder".to_string(),
            ));
        }
        if trashed_at.is_some() {
            return Err(DbError::NotFound("Target parent folder is in trash".to_string()));
        }
    }

    let mut total_bytes: i64 = 0;
    for f in files {
        total_bytes = total_bytes.saturating_add(f.size_bytes);
    }

    let quota_row = sqlx::query("SELECT quota_bytes, used_bytes FROM users WHERE id = ?1")
        .bind(owner_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| DbError::NotFound("User not found".to_string()))?;
    let quota_bytes: i64 = quota_row.try_get("quota_bytes")?;
    let used_bytes: i64 = quota_row.try_get("used_bytes")?;
    if quota_bytes > 0 && used_bytes.saturating_add(total_bytes) > quota_bytes {
        return Err(DbError::QuotaExceeded);
    }

    let mut folder_cache: HashMap<Vec<String>, i64> = HashMap::new();
    let mut created_folders: usize = 0;

    for folder_segs in folders {
        if !folder_segs.is_empty() {
            ensure_folder_chain_tx(
                &mut tx,
                owner_id,
                target_parent_id,
                folder_segs,
                &mut folder_cache,
                &mut created_folders,
            )
            .await?;
        }
    }

    for file in files {
        if file.path_segments.is_empty() {
            return Err(DbError::InvalidInput("Empty archive file path".to_string()));
        }
        let parent_segs = &file.path_segments[..file.path_segments.len() - 1];
        let file_name = &file.path_segments[file.path_segments.len() - 1];
        validate_node_name(file_name)?;

        let file_parent_id = ensure_folder_chain_tx(
            &mut tx,
            owner_id,
            target_parent_id,
            parent_segs,
            &mut folder_cache,
            &mut created_folders,
        )
        .await?;

        let blob_row = sqlx::query(
            "INSERT INTO blobs (uuid, sha256, size_bytes, ref_count) \
             VALUES (?1, ?2, ?3, 1) RETURNING id",
        )
        .bind(&file.blob_uuid)
        .bind(&file.sha256)
        .bind(file.size_bytes)
        .fetch_one(&mut *tx)
        .await?;
        let blob_id: i64 = blob_row.try_get("id")?;

        sqlx::query(
            "INSERT INTO nodes (owner_id, parent_id, name, kind, blob_id, size_bytes, mime) \
             VALUES (?1, ?2, ?3, 'file', ?4, ?5, ?6)",
        )
        .bind(owner_id)
        .bind(file_parent_id)
        .bind(file_name)
        .bind(blob_id)
        .bind(file.size_bytes)
        .bind(&file.mime)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            DbError::from_sqlx(
                e,
                &format!("An item named '{file_name}' already exists in target folder"),
            )
        })?;
    }

    sqlx::query(
        "UPDATE users SET used_bytes = used_bytes + ?1, \
         updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
    )
    .bind(total_bytes)
    .bind(owner_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ExtractCommitOutcome {
        extracted_files: files.len(),
        created_folders,
        total_bytes,
        target_parent_id,
    })
}
