use chrono::{Duration, SecondsFormat, Utc};
use rustdrive_core::auth::{generate_device_token, hash_password, hash_token};
use rustdrive_core::devices::generate_pairing_token;
use rustdrive_core::trash::trash_cutoff_timestamp;
use rustdrive_core::{
    BackupCheckItem, DevicePlatform, NodeKind, NodeSortField, SortOrder, UserRole,
};
use rustdrive_db::{
    backup, devices, init_pool, metrics, nodes, search, sessions, shares, uploads, users,
};
use sqlx::Row;
use tempfile::NamedTempFile;

fn sqlite_file_url(file: &NamedTempFile) -> String {
    format!(
        "sqlite://{}",
        file.path().to_string_lossy().replace('\\', "/")
    )
}

#[tokio::test]
async fn user_session_and_qr_pairing_lifecycle() {
    let tmp = NamedTempFile::new().expect("temp sqlite");
    let pool = init_pool(&sqlite_file_url(&tmp)).await.expect("pool");

    let pw_hash = hash_password("supersecret123").expect("hash pw");
    let admin = users::create_user(&pool, "admin", &pw_hash, UserRole::Admin, 0)
        .await
        .expect("create admin");
    assert_eq!(admin.role, UserRole::Admin);

    // Session create & expire check
    let now = Utc::now();
    let exp = (now + Duration::hours(24)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let sess_tok = "a".repeat(64);
    sessions::create_session(&pool, &sess_tok, admin.id, &exp)
        .await
        .expect("create session");
    let u = sessions::get_session_user(
        &pool,
        &sess_tok,
        &now.to_rfc3339_opts(SecondsFormat::Secs, true),
    )
    .await
    .expect("get session")
    .expect("session user");
    assert_eq!(u.id, admin.id);

    // QR single-use 5-minute pairing
    let (raw_pair, pair_hash, pair_exp) = generate_pairing_token(now);
    assert!(!raw_pair.is_empty());
    devices::create_pairing_token(&pool, &pair_hash, admin.id, None, &pair_exp)
        .await
        .expect("create pairing token");

    let dev_tok = generate_device_token();
    let dev_hash = hash_token(&dev_tok);
    let (dev, paired_user) = devices::consume_pairing_token_and_create_device(
        &pool,
        &pair_hash,
        "Pixel 8",
        DevicePlatform::Android,
        &dev_hash,
        now + Duration::seconds(30),
    )
    .await
    .expect("pair device");
    assert_eq!(paired_user.id, admin.id);
    assert_eq!(dev.name, "Pixel 8");

    // Second use of same QR token must fail with Gone (410)
    let dev_hash_2 = hash_token(&generate_device_token());
    let err = devices::consume_pairing_token_and_create_device(
        &pool,
        &pair_hash,
        "Other",
        DevicePlatform::Android,
        &dev_hash_2,
        now + Duration::seconds(40),
    )
    .await
    .expect_err("reuse must fail");
    assert!(matches!(err, rustdrive_db::DbError::Core(ref e) if e.status_code_u16() == 410));

    // Expired pairing token (> 5 min) must fail
    let (_, pair_hash_exp, exp_ts) = generate_pairing_token(now);
    devices::create_pairing_token(&pool, &pair_hash_exp, admin.id, None, &exp_ts)
        .await
        .expect("create second pairing token");
    let err_exp = devices::consume_pairing_token_and_create_device(
        &pool,
        &pair_hash_exp,
        "Late",
        DevicePlatform::Android,
        &dev_hash_2,
        now + Duration::seconds(301),
    )
    .await
    .expect_err("expired must fail");
    assert!(matches!(err_exp, rustdrive_db::DbError::Core(ref e) if e.status_code_u16() == 410));

    // Device token authentication works, then fails immediately after revocation
    assert!(devices::authenticate_device_token(&pool, &dev_hash)
        .await
        .expect("auth dev")
        .is_some());
    assert!(devices::revoke_device(&pool, dev.id)
        .await
        .expect("revoke dev"));
    assert!(devices::authenticate_device_token(&pool, &dev_hash)
        .await
        .expect("auth revoked")
        .is_none());
}

#[tokio::test]
async fn cursor_pagination_fts5_vietnamese_and_trash_30d() {
    let tmp = NamedTempFile::new().expect("temp sqlite");
    let pool = init_pool(&sqlite_file_url(&tmp)).await.expect("pool");
    let user = users::create_user(&pool, "alice", "hash", UserRole::User, 10_000)
        .await
        .expect("create user");

    let folder = nodes::create_folder(&pool, user.id, None, "Tài liệu")
        .await
        .expect("folder");

    // Upload 15 files with Vietnamese names
    for i in 0..15 {
        let up = uploads::create_upload(
            &pool,
            &format!("upload-id-0000000{i:02}"),
            user.id,
            Some(folder.id),
            &format!("Báo cáo số {i:02}.pdf"),
            "application/pdf",
            100,
            "/tmp/part",
            "2099-01-01T00:00:00Z",
        )
        .await
        .expect("create upload");
        uploads::finalize_upload_tx(
            &pool,
            &up.id,
            user.id,
            up.parent_id,
            &up.filename,
            &up.mime,
            up.total_size,
            &uuid::Uuid::new_v4().to_string(),
            &format!("{i:064}"),
            None,
        )
        .await
        .expect("finalize upload");
    }

    // Keyset cursor pagination across 2 pages
    let p1 = nodes::list_children(
        &pool,
        user.id,
        Some(folder.id),
        None,
        10,
        NodeSortField::Name,
        SortOrder::Asc,
    )
    .await
    .expect("page 1");
    assert_eq!(p1.items.len(), 10);
    assert!(p1.has_more);
    let p2 = nodes::list_children(
        &pool,
        user.id,
        Some(folder.id),
        p1.next_cursor.as_deref(),
        10,
        NodeSortField::Name,
        SortOrder::Asc,
    )
    .await
    .expect("page 2");
    assert_eq!(p2.items.len(), 5);
    assert!(!p2.has_more);

    // Check EXPLAIN QUERY PLAN for cursor query uses idx_nodes_parent_cursor
    let plan = sqlx::query(
        "EXPLAIN QUERY PLAN \
         SELECT id, owner_id, parent_id, name, kind, blob_id, size_bytes, mime, \
                starred, trashed_at, created_at, updated_at \
         FROM nodes \
         WHERE owner_id = ?1 AND parent_id = ?2 AND trashed_at IS NULL \
           AND (kind, name, id) > (?3, ?4, ?5) \
         ORDER BY kind ASC, name ASC, id ASC \
         LIMIT ?6",
    )
    .bind(user.id)
    .bind(folder.id)
    .bind("file")
    .bind("Báo cáo số 09.pdf")
    .bind(10_i64)
    .bind(11_i64)
    .fetch_all(&pool)
    .await
    .expect("explain");
    let details: Vec<String> = plan.iter().map(|r| r.get("detail")).collect();
    assert!(
        details
            .iter()
            .any(|d| d.contains("idx_nodes_parent_cursor")),
        "expected idx_nodes_parent_cursor in {details:?}"
    );

    // FTS5 Vietnamese search (diacritic-insensitive + safe against special chars)
    let search_res = search::search_nodes(
        &pool,
        user.id,
        "bao cao \"05\"",
        Some(NodeKind::File),
        Some("application/"),
        None,
        50,
    )
    .await
    .expect("fts5 search");
    assert_eq!(search_res.items.len(), 1);
    assert_eq!(search_res.items[0].name, "Báo cáo số 05.pdf");

    // Special FTS5 syntax characters must never produce SQL errors
    let safe_err_free = search::search_nodes(
        &pool,
        user.id,
        "bao* (cao) -nonexistent:^",
        None,
        None,
        None,
        50,
    )
    .await
    .expect("fts5 special chars must not error");
    assert!(safe_err_free.items.is_empty());

    // Trash folder -> search excludes trashed items
    assert!(nodes::soft_delete_node(&pool, user.id, folder.id)
        .await
        .expect("soft delete"));
    let search_after_trash = search::search_nodes(&pool, user.id, "bao cao", None, None, None, 50)
        .await
        .expect("search after trash");
    assert!(search_after_trash.items.is_empty());

    // Simulate >30 day old trashed_at and run purge_expired_trash
    sqlx::query("UPDATE nodes SET trashed_at = '2026-10-01T00:00:00Z' WHERE owner_id = ?1")
        .bind(user.id)
        .execute(&pool)
        .await
        .expect("backdate trash");

    let cutoff = trash_cutoff_timestamp(
        chrono::DateTime::parse_from_rfc3339("2026-12-03T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc),
    );
    let purge = nodes::purge_expired_trash(&pool, &cutoff)
        .await
        .expect("purge expired");
    assert_eq!(purge.deleted_nodes, 16);
    assert_eq!(purge.reclaimed_bytes, 1500);
    assert_eq!(purge.orphan_blob_uuids.len(), 15);

    let quota = users::get_storage_quota(&pool, user.id)
        .await
        .expect("quota")
        .expect("some quota");
    assert_eq!(quota.used_bytes, 0);
}

#[tokio::test]
async fn backup_check_batch_and_shares_and_metrics() {
    let tmp = NamedTempFile::new().expect("temp sqlite");
    let pool = init_pool(&sqlite_file_url(&tmp)).await.expect("pool");
    let user = users::create_user(&pool, "bob", "hash", UserRole::User, 0)
        .await
        .expect("user");

    let up = uploads::create_upload(
        &pool,
        "upload-backup-test-1",
        user.id,
        None,
        "photo.jpg",
        "image/jpeg",
        512,
        "/tmp/p",
        "2099-01-01T00:00:00Z",
    )
    .await
    .expect("upload");
    let existing_sha = "a".repeat(64);
    let (node, _) = uploads::finalize_upload_tx(
        &pool,
        &up.id,
        user.id,
        None,
        &up.filename,
        &up.mime,
        up.total_size,
        &uuid::Uuid::new_v4().to_string(),
        &existing_sha,
        None,
    )
    .await
    .expect("finalize");

    // Batch check of 600 hashes (chunks into 500 + 100)
    let mut items = vec![BackupCheckItem {
        media_id: "m0".to_string(),
        sha256: existing_sha.clone(),
    }];
    for i in 1..600 {
        items.push(BackupCheckItem {
            media_id: format!("m{i}"),
            sha256: format!("{i:064x}"),
        });
    }
    let resp = backup::check_backup_items(&pool, user.id, None, &items)
        .await
        .expect("backup check");
    assert_eq!(resp.existing_count, 1);
    assert_eq!(resp.missing_count, 599);
    assert!(!resp.missing_media_ids.contains(&"m0".to_string()));

    // Share link
    let share = shares::create_share(
        &pool,
        node.id,
        user.id,
        "sharetoken12345678",
        None,
        true,
        None,
    )
    .await
    .expect("create share");
    assert_eq!(share.node_name, "photo.jpg");
    assert!(shares::get_share_by_token(&pool, "sharetoken12345678")
        .await
        .expect("get share")
        .is_some());

    // Metrics hourly + alert rules
    let updated_rules = metrics::update_alert_rules(
        &pool,
        Some("rustdrive-secret-topic-123"),
        &[metrics::AlertRulePatch {
            metric: "cpu_temp_c".to_string(),
            threshold: Some(82.5),
            duration_sec: None,
            enabled: Some(true),
            cooldown_sec: None,
        }],
    )
    .await
    .expect("update alerts");
    let cpu_rule = updated_rules
        .iter()
        .find(|r| r.metric == "cpu_temp_c")
        .expect("cpu rule");
    assert_eq!(cpu_rule.threshold, 82.5);
    assert_eq!(
        cpu_rule.ntfy_topic.as_deref(),
        Some("rustdrive-secret-topic-123")
    );
}
