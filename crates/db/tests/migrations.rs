use std::collections::BTreeSet;

use rustdrive_db::init_pool;
use sqlx::Row;
use tempfile::NamedTempFile;

fn sqlite_file_url(file: &NamedTempFile) -> String {
    format!(
        "sqlite://{}",
        file.path().to_string_lossy().replace('\\', "/")
    )
}

#[tokio::test]
async fn init_pool_configures_wal_and_foreign_keys() {
    let tmp = NamedTempFile::new().expect("temp sqlite file");
    let pool = init_pool(&sqlite_file_url(&tmp))
        .await
        .expect("init_pool succeeds");

    let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode;")
        .fetch_one(&pool)
        .await
        .expect("read journal_mode");
    assert_eq!(journal_mode.to_lowercase(), "wal");

    let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys;")
        .fetch_one(&pool)
        .await
        .expect("read foreign_keys");
    assert_eq!(foreign_keys, 1);
}

#[tokio::test]
async fn seeds_seven_default_core_i7_620m_alert_rules() {
    let tmp = NamedTempFile::new().expect("temp sqlite file");
    let pool = init_pool(&sqlite_file_url(&tmp))
        .await
        .expect("init_pool succeeds");

    let metrics: Vec<String> = sqlx::query_scalar("SELECT metric FROM alert_rules ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("fetch seeded alert rules");

    let actual: BTreeSet<String> = metrics.into_iter().collect();
    let expected: BTreeSet<String> = [
        "cpu_temp_c",
        "hdd_temp_c",
        "ssd_temp_c",
        "ram_used_pct",
        "disk_used_pct",
        "battery_pct_low",
        "ac_lost",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();

    assert_eq!(actual, expected);
}

#[tokio::test]
async fn nodes_fts_supports_vietnamese_diacritics_update_and_delete() {
    let tmp = NamedTempFile::new().expect("temp sqlite file");
    let pool = init_pool(&sqlite_file_url(&tmp))
        .await
        .expect("init_pool succeeds");

    let user_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, password_hash, role) VALUES (?1, ?2, 'admin') RETURNING id",
    )
    .bind("admin")
    .bind("$argon2id$v=19$m=19456,t=2,p=1$placeholder")
    .fetch_one(&pool)
    .await
    .expect("insert user");

    let folder_id: i64 = sqlx::query_scalar(
        "INSERT INTO nodes (owner_id, parent_id, name, kind) VALUES (?1, NULL, ?2, 'folder') RETURNING id",
    )
    .bind(user_id)
    .bind("Tài liệu")
    .fetch_one(&pool)
    .await
    .expect("insert folder");

    let file_id: i64 = sqlx::query_scalar(
        "INSERT INTO nodes (owner_id, parent_id, name, kind, size_bytes, mime) \
         VALUES (?1, ?2, ?3, 'file', 1024, 'application/pdf') RETURNING id",
    )
    .bind(user_id)
    .bind(folder_id)
    .bind("Báo cáo tài chính 2026.pdf")
    .fetch_one(&pool)
    .await
    .expect("insert Vietnamese file");

    let matched_ids: Vec<i64> =
        sqlx::query_scalar("SELECT rowid FROM nodes_fts WHERE nodes_fts MATCH 'bao cao'")
            .fetch_all(&pool)
            .await
            .expect("fts match initial");
    assert_eq!(matched_ids, vec![file_id]);

    sqlx::query("UPDATE nodes SET name = ?1 WHERE id = ?2")
        .bind("Báo cáo quý 4 2026.pdf")
        .bind(file_id)
        .execute(&pool)
        .await
        .expect("update file name");

    let old_term_hits: Vec<i64> =
        sqlx::query_scalar("SELECT rowid FROM nodes_fts WHERE nodes_fts MATCH 'tai chinh'")
            .fetch_all(&pool)
            .await
            .expect("fts query old term");
    assert!(
        old_term_hits.is_empty(),
        "old term should be removed from FTS5"
    );

    let new_term_hits: Vec<i64> =
        sqlx::query_scalar("SELECT rowid FROM nodes_fts WHERE nodes_fts MATCH 'quy 4'")
            .fetch_all(&pool)
            .await
            .expect("fts query updated term");
    assert_eq!(new_term_hits, vec![file_id]);

    sqlx::query("DELETE FROM nodes WHERE id = ?1")
        .bind(file_id)
        .execute(&pool)
        .await
        .expect("delete file node");

    let after_delete_hits: Vec<i64> =
        sqlx::query_scalar("SELECT rowid FROM nodes_fts WHERE nodes_fts MATCH 'bao cao'")
            .fetch_all(&pool)
            .await
            .expect("fts query after delete");
    assert!(
        after_delete_hits.is_empty(),
        "deleted node must be removed from FTS5"
    );
}

#[tokio::test]
async fn cursor_pagination_queries_use_idx_nodes_parent_cursor() {
    let tmp = NamedTempFile::new().expect("temp sqlite file");
    let pool = init_pool(&sqlite_file_url(&tmp))
        .await
        .expect("init_pool succeeds");

    let root_plan_rows = sqlx::query(
        "EXPLAIN QUERY PLAN \
         SELECT id, name, kind \
         FROM nodes \
         WHERE owner_id = ?1 AND parent_id IS NULL AND trashed_at IS NULL \
         ORDER BY kind, name, id \
         LIMIT 50",
    )
    .bind(1_i64)
    .fetch_all(&pool)
    .await
    .expect("explain root cursor query");

    let root_details: Vec<String> = root_plan_rows
        .iter()
        .map(|row| row.get::<String, _>("detail"))
        .collect();
    assert!(
        root_details
            .iter()
            .any(|d| d.contains("idx_nodes_parent_cursor")),
        "expected root query plan to use idx_nodes_parent_cursor, got: {root_details:?}"
    );

    let child_plan_rows = sqlx::query(
        "EXPLAIN QUERY PLAN \
         SELECT id, name, kind \
         FROM nodes \
         WHERE owner_id = ?1 AND parent_id = ?2 AND trashed_at IS NULL \
         ORDER BY kind, name, id \
         LIMIT 50",
    )
    .bind(1_i64)
    .bind(10_i64)
    .fetch_all(&pool)
    .await
    .expect("explain child cursor query");

    let child_details: Vec<String> = child_plan_rows
        .iter()
        .map(|row| row.get::<String, _>("detail"))
        .collect();
    assert!(
        child_details
            .iter()
            .any(|d| d.contains("idx_nodes_parent_cursor")),
        "expected child query plan to use idx_nodes_parent_cursor, got: {child_details:?}"
    );
}
