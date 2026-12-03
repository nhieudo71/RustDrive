//! Android media backup SHA-256 deduplication repository (Task 2.11).

use std::collections::HashSet;

use rustdrive_core::{BackupCheckItem, BackupCheckResponse};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use crate::DbError;

const BATCH_SIZE: usize = 500;

/// Checks a list of `(media_id, sha256)` items against existing backed-up hashes
/// in batches of up to 500 hashes per SQL query.
pub async fn check_backup_items(
    pool: &SqlitePool,
    user_id: i64,
    device_id: Option<i64>,
    items: &[BackupCheckItem],
) -> Result<BackupCheckResponse, DbError> {
    if items.len() > 1000 {
        return Err(DbError::InvalidInput(
            "items batch must not exceed 1000 entries".to_string(),
        ));
    }
    for item in items {
        if item.media_id.trim().is_empty() {
            return Err(DbError::InvalidInput(
                "media_id must not be empty".to_string(),
            ));
        }
        if item.sha256.len() != 64 || !item.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(DbError::InvalidInput(format!(
                "invalid sha256 format for media_id '{}'",
                item.media_id
            )));
        }
    }

    let mut existing_hashes: HashSet<String> = HashSet::new();

    for chunk in items.chunks(BATCH_SIZE) {
        let normalized: Vec<String> = chunk
            .iter()
            .map(|i| i.sha256.to_ascii_lowercase())
            .collect();
        if normalized.is_empty() {
            continue;
        }

        // Check active user files in `nodes JOIN blobs`.
        let mut qb_nodes: QueryBuilder<Sqlite> = QueryBuilder::new(
            "SELECT DISTINCT b.sha256 FROM nodes n JOIN blobs b ON b.id = n.blob_id \
             WHERE n.owner_id = ",
        );
        qb_nodes.push_bind(user_id);
        qb_nodes.push(" AND n.trashed_at IS NULL AND b.sha256 IN (");
        let mut sep = qb_nodes.separated(", ");
        for h in &normalized {
            sep.push_bind(h);
        }
        sep.push_unseparated(")");

        let node_hashes: Vec<String> = qb_nodes.build_query_scalar().fetch_all(pool).await?;
        for h in node_hashes {
            existing_hashes.insert(h.to_ascii_lowercase());
        }

        // Check `backup_items` for the calling device (or any device of this user).
        let mut qb_backup: QueryBuilder<Sqlite> = if let Some(dev_id) = device_id {
            let mut qb =
                QueryBuilder::new("SELECT DISTINCT sha256 FROM backup_items WHERE device_id = ");
            qb.push_bind(dev_id);
            qb
        } else {
            let mut qb = QueryBuilder::new(
                "SELECT DISTINCT bi.sha256 FROM backup_items bi \
                 JOIN devices d ON d.id = bi.device_id WHERE d.user_id = ",
            );
            qb.push_bind(user_id);
            qb
        };
        qb_backup.push(" AND sha256 IN (");
        let mut sep2 = qb_backup.separated(", ");
        for h in &normalized {
            sep2.push_bind(h);
        }
        sep2.push_unseparated(")");

        let backup_hashes: Vec<String> = qb_backup.build_query_scalar().fetch_all(pool).await?;
        for h in backup_hashes {
            existing_hashes.insert(h.to_ascii_lowercase());
        }
    }

    let mut missing_media_ids = Vec::new();
    let mut existing_count = 0usize;
    for item in items {
        let lower = item.sha256.to_ascii_lowercase();
        if existing_hashes.contains(&lower) {
            existing_count += 1;
        } else {
            missing_media_ids.push(item.media_id.clone());
        }
    }
    let missing_count = missing_media_ids.len();

    Ok(BackupCheckResponse {
        missing_media_ids,
        existing_count,
        missing_count,
    })
}

pub async fn record_backup_item(
    pool: &SqlitePool,
    device_id: i64,
    media_id: &str,
    sha256: &str,
    node_id: Option<i64>,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO backup_items (device_id, media_id, sha256, node_id) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(device_id, media_id) DO UPDATE SET \
           sha256 = excluded.sha256, node_id = excluded.node_id, \
           backed_up_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
    )
    .bind(device_id)
    .bind(media_id)
    .bind(sha256.to_ascii_lowercase())
    .bind(node_id)
    .execute(pool)
    .await?;
    Ok(())
}
