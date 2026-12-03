//! Database queries supporting `rustdrive fsck` integrity checks and repairs.

use rustdrive_core::BlobRecord;
use sqlx::{Row, SqlitePool};

use crate::DbError;

pub async fn list_all_blobs(pool: &SqlitePool) -> Result<Vec<BlobRecord>, DbError> {
    let rows = sqlx::query(
        "SELECT id, uuid, sha256, size_bytes, ref_count, created_at FROM blobs ORDER BY id ASC",
    )
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|r| {
            Ok(BlobRecord {
                id: r.try_get("id")?,
                uuid: r.try_get("uuid")?,
                sha256: r.try_get("sha256")?,
                size_bytes: r.try_get("size_bytes")?,
                ref_count: r.try_get("ref_count")?,
                created_at: r.try_get("created_at")?,
            })
        })
        .collect()
}

pub async fn find_dangling_file_nodes(pool: &SqlitePool) -> Result<Vec<i64>, DbError> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT n.id FROM nodes n \
         LEFT JOIN blobs b ON b.id = n.blob_id \
         WHERE n.kind = 'file' AND (n.blob_id IS NULL OR b.id IS NULL)",
    )
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

pub async fn delete_unreferenced_blobs(pool: &SqlitePool) -> Result<Vec<String>, DbError> {
    let uuids: Vec<String> = sqlx::query_scalar(
        "SELECT uuid FROM blobs WHERE ref_count <= 0 \
         AND id NOT IN (SELECT blob_id FROM nodes WHERE blob_id IS NOT NULL)",
    )
    .fetch_all(pool)
    .await?;

    if !uuids.is_empty() {
        sqlx::query(
            "DELETE FROM blobs WHERE ref_count <= 0 \
             AND id NOT IN (SELECT blob_id FROM nodes WHERE blob_id IS NOT NULL)",
        )
        .execute(pool)
        .await?;
    }

    Ok(uuids)
}
