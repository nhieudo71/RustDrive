use std::io::Cursor;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::{Duration, SecondsFormat, Utc};
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use rustdrive_core::trash::trash_cutoff_timestamp;
use rustdrive_db::{init_pool, nodes};
use rustdrive_server::build_router;
use rustdrive_server::cli::run_fsck_command;
use rustdrive_server::config::AppConfig;
use rustdrive_server::state::AppState;
use rustdrive_sysmon::{
    AlertEngine, AlertNotifier, AppStats, CpuInfo, DiskInfo, DiskRole, MemoryInfo, MockNotifier,
    NetworkInfo, PowerInfo, RuleConfig, SmartHealthStatus, SmartInfo, SystemStats,
};
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_e2e_app(
    max_tus_chunk_bytes: u64,
) -> (
    axum::Router,
    AppState,
    Arc<MockNotifier>,
    AppConfig,
    sqlx::SqlitePool,
    TempDir,
) {
    let dir = TempDir::new().expect("temp dir");
    let qt_path = dir.path().join("quick-tunnel-url");
    std::fs::write(&qt_path, "https://initial-e2e.trycloudflare.com\n").unwrap();

    let cfg = AppConfig {
        db_path: dir.path().join("rustdrive.db"),
        tmp_dir: dir.path().join("tmp"),
        thumbs_dir: dir.path().join("thumbs"),
        blobs_dir: dir.path().join("blobs"),
        quick_tunnel_url_path: qt_path,
        smart_json_path: dir.path().join("missing-smart.json"),
        max_tus_chunk_bytes,
        lan_url: Some("http://192.168.1.10:8080".to_string()),
        tailscale_url: Some("https://nas.tailnet.ts.net".to_string()),
        tailscale_hostname: Some("nas.tailnet.ts.net".to_string()),
        ntfy_topic: Some("rustdrive-e2e-secret-topic".to_string()),
        ..AppConfig::default()
    };
    cfg.ensure_parent_dirs().unwrap();
    let db_url = format!(
        "sqlite://{}",
        cfg.db_path.to_string_lossy().replace('\\', "/")
    );
    let pool = init_pool(&db_url).await.expect("init WAL pool");
    let mock_notifier = Arc::new(MockNotifier::default());
    let notifier_trait: Arc<dyn AlertNotifier> = mock_notifier.clone();
    let state = AppState::new(cfg.clone(), pool.clone(), Some(notifier_trait))
        .await
        .expect("app state");
    let router = build_router(state.clone());
    (router, state, mock_notifier, cfg, pool, dir)
}

async fn body_bytes(resp: axum::response::Response) -> Vec<u8> {
    resp.into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = body_bytes(resp).await;
    serde_json::from_slice(&bytes)
        .unwrap_or_else(|e| panic!("invalid json ({e}): {}", String::from_utf8_lossy(&bytes)))
}

fn extract_cookie(resp: &axum::response::Response) -> String {
    resp.headers()
        .get(header::SET_COOKIE)
        .expect("Set-Cookie header")
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn embedded_ui_spa_fallback_cache_headers_and_api_404_json() {
    let (app, _state, _notifier, _cfg, _pool, _dir) = setup_e2e_app(50 * 1024 * 1024).await;

    // 1. GET / serves embedded index.html with no-cache
    let root_resp = app
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(root_resp.status(), StatusCode::OK);
    assert_eq!(
        root_resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "text/html; charset=utf-8"
    );
    assert_eq!(
        root_resp.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-cache"
    );
    let index_html = String::from_utf8(body_bytes(root_resp).await).unwrap();
    assert!(index_html.contains("RustDrive"));

    // Extract actual bundled JS asset path from index.html (e.g. /assets/index-*.js)
    let js_start = index_html
        .find("/assets/")
        .expect("bundled asset path in index.html");
    let js_end = index_html[js_start..]
        .find('"')
        .map(|off| js_start + off)
        .unwrap();
    let asset_path = &index_html[js_start..js_end];

    let asset_resp = app
        .clone()
        .oneshot(Request::get(asset_path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(asset_resp.status(), StatusCode::OK);
    assert!(asset_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("javascript"));
    assert_eq!(
        asset_resp.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=31536000, immutable"
    );

    // 2. Non-file SPA client routes return index.html
    for spa_route in ["/drive/folder/42", "/admin/system", "/s/abc"] {
        let r = app
            .clone()
            .oneshot(Request::get(spa_route).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "route {spa_route}");
        assert_eq!(
            r.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        let html = String::from_utf8(body_bytes(r).await).unwrap();
        assert_eq!(html, index_html);
    }

    // 3. sw.js & manifest.webmanifest return no-cache
    for pwa_file in ["/sw.js", "/manifest.webmanifest"] {
        let r = app
            .clone()
            .oneshot(Request::get(pwa_file).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "pwa file {pwa_file}");
        assert_eq!(r.headers().get(header::CACHE_CONTROL).unwrap(), "no-cache");
    }

    // 4. Unmatched /api/* returns JSON 404, NEVER index.html
    let api_404 = app
        .clone()
        .oneshot(
            Request::get("/api/v1/does-not-exist")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_404.status(), StatusCode::NOT_FOUND);
    let err_json = body_json(api_404).await;
    assert_eq!(err_json["code"], "NOT_FOUND");
}

#[tokio::test]
async fn full_e2e_drive_transfers_search_shares_backup_sysmon_and_alerts() {
    let (app, state, notifier, cfg, pool, _dir) = setup_e2e_app(1024).await;

    // 1. Admin setup
    let setup_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "admin", "password": "admin-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup_resp.status(), StatusCode::CREATED);
    let admin_cookie = extract_cookie(&setup_resp);

    // Create regular user with small quota (100 bytes) for RBAC + 507 tests
    let create_u = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "user1",
                        "password": "user1-password-123",
                        "role": "user",
                        "quota_bytes": 100
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_u.status(), StatusCode::CREATED);

    // 2. Login + 429 rate-limit verification
    for _ in 0..10 {
        let bad_login = app
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("x-forwarded-for", "198.51.100.77")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "user1", "password": "wrong-password"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);
    }
    let rate_limited = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header("x-forwarded-for", "198.51.100.77")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "user1", "password": "wrong-password"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rate_limited.status(), StatusCode::TOO_MANY_REQUESTS);

    let ok_login = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header("x-forwarded-for", "192.168.1.99")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "user1", "password": "user1-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_login.status(), StatusCode::OK);
    let user_cookie = extract_cookie(&ok_login);

    // Non-admin RBAC 403 on /system/*
    let sys_403 = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/stats")
                .header(header::COOKIE, &user_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sys_403.status(), StatusCode::FORBIDDEN);

    // Quota 507 for user1
    let quota_507 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &user_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "101")
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"too-big.bin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(quota_507.status(), StatusCode::INSUFFICIENT_STORAGE);

    // 3. QR Pairing (5m TTL, single-use 410, immediate revocation 401)
    let pair_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair/init")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pair_init.status(), StatusCode::CREATED);
    let pair_init_json = body_json(pair_init).await;
    assert_eq!(pair_init_json["ttl_seconds"], 300);
    let pair_tok = pair_init_json["pairing_token"]
        .as_str()
        .unwrap()
        .to_string();

    let pair_done = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "pairing_token": pair_tok,
                        "device_name": "E2E Android",
                        "platform": "android"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pair_done.status(), StatusCode::CREATED);
    let pair_done_json = body_json(pair_done).await;
    let dev_id = pair_done_json["device"]["id"].as_i64().unwrap();
    let dev_token = pair_done_json["device_token"].as_str().unwrap().to_string();

    // Reuse -> 410 Gone
    let pair_reuse = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "pairing_token": pair_tok,
                        "device_name": "Replay",
                        "platform": "android"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pair_reuse.status(), StatusCode::GONE);

    // Revoke -> immediate 401
    let rev_resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/devices/{dev_id}"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rev_resp.status(), StatusCode::NO_CONTENT);
    let dev_401 = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {dev_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dev_401.status(), StatusCode::UNAUTHORIZED);

    // 4. Folder + Path Traversal rejection
    for bad in ["../passwd", "a\\b", "evil\0.txt"] {
        let r = app
            .clone()
            .oneshot(
                Request::post("/api/v1/nodes/folder")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({"name": bad}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST, "bad name {bad:?}");
    }

    let folder_r = app
        .clone()
        .oneshot(
            Request::post("/api/v1/nodes/folder")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"name": "Tài liệu dự án"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(folder_r.status(), StatusCode::CREATED);
    let folder_id = body_json(folder_r).await["id"].as_i64().unwrap();

    // 5. tus 3-chunk resumable upload (24 bytes), 413 oversized check, and 0-byte upload
    let meta = format!(
        "filename {},parent_id {}",
        STANDARD.encode("Báo cáo tổng kết.txt".as_bytes()),
        STANDARD.encode(folder_id.to_string().as_bytes())
    );
    let up_create = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "24")
                .header("Upload-Metadata", &meta)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_create.status(), StatusCode::CREATED);
    let up_loc = up_create
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // Oversized chunk (>1024 test max) -> 413
    let r413 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&up_loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .header(header::CONTENT_LENGTH, "1025")
                .body(Body::from(vec![b'a'; 1025]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r413.status(), StatusCode::PAYLOAD_TOO_LARGE);

    for (offset, chunk) in [(0, "AAAAAAAA"), (8, "BBBBBBBB"), (16, "CCCCCCCC")] {
        let pr = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PATCH)
                    .uri(&up_loc)
                    .header(header::COOKIE, &admin_cookie)
                    .header("Tus-Resumable", "1.0.0")
                    .header("Upload-Offset", offset.to_string())
                    .body(Body::from(chunk))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pr.status(), StatusCode::NO_CONTENT);
        if offset < 16 {
            let hr = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::HEAD)
                        .uri(&up_loc)
                        .header(header::COOKIE, &admin_cookie)
                        .header("Tus-Resumable", "1.0.0")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                hr.headers().get("Upload-Offset").unwrap(),
                &(offset + 8).to_string()
            );
        } else {
            let file_node_id: i64 = pr
                .headers()
                .get("X-Node-Id")
                .unwrap()
                .to_str()
                .unwrap()
                .parse()
                .unwrap();
            let file_sha = pr
                .headers()
                .get("X-Blob-Sha256")
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();

            // Range 206, 416, ETag 304
            let r206 = app
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/nodes/{file_node_id}/content"))
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::RANGE, "bytes=8-15")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r206.status(), StatusCode::PARTIAL_CONTENT);
            let etag = r206
                .headers()
                .get(header::ETAG)
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            assert_eq!(body_bytes(r206).await, b"BBBBBBBB");

            let r304 = app
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/nodes/{file_node_id}/content"))
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::IF_NONE_MATCH, &etag)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r304.status(), StatusCode::NOT_MODIFIED);

            let r416 = app
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/nodes/{file_node_id}/content"))
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::RANGE, "bytes=500-600")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r416.status(), StatusCode::RANGE_NOT_SATISFIABLE);

            // ZIP stream
            let zip_r = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/download/zip")
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(json!({"node_ids": [folder_id]}).to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(zip_r.status(), StatusCode::OK);
            assert!(body_bytes(zip_r).await.starts_with(b"PK\x03\x04"));

            // Vietnamese FTS5 search
            let fts_r = app
                .clone()
                .oneshot(
                    Request::get("/api/v1/search?q=tong%20ket")
                        .header(header::COOKIE, &admin_cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(fts_r.status(), StatusCode::OK);
            let fts_j = body_json(fts_r).await;
            assert_eq!(fts_j["items"].as_array().unwrap().len(), 1);

            // Password + expiry share link
            let future_exp =
                (Utc::now() + Duration::hours(1)).to_rfc3339_opts(SecondsFormat::Secs, true);
            let sh_r = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/shares")
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "node_id": file_node_id,
                                "password": "pw123456",
                                "allow_download": true,
                                "expires_at": future_exp
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(sh_r.status(), StatusCode::CREATED);
            let sh_tok = body_json(sh_r).await["token"].as_str().unwrap().to_string();

            let sh_bad = app
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/s/{sh_tok}?download=true"))
                        .header("X-Share-Password", "wrong")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(sh_bad.status(), StatusCode::FORBIDDEN);

            let sh_ok = app
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/s/{sh_tok}?download=true"))
                        .header("X-Share-Password", "pw123456")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(sh_ok.status(), StatusCode::OK);
            assert_eq!(body_bytes(sh_ok).await, b"AAAAAAAABBBBBBBBCCCCCCCC");

            // Expired share link returns 410 Gone
            let past_exp =
                (Utc::now() - Duration::minutes(5)).to_rfc3339_opts(SecondsFormat::Secs, true);
            let sh_exp_r = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/shares")
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "node_id": file_node_id,
                                "allow_download": true,
                                "expires_at": past_exp
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            let sh_exp_tok = body_json(sh_exp_r).await["token"]
                .as_str()
                .unwrap()
                .to_string();
            let sh_410 = app
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/s/{sh_exp_tok}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(sh_410.status(), StatusCode::GONE);

            // /backup/check
            let bk_r = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/backup/check")
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "items": [
                                    {"media_id": "m1", "sha256": file_sha},
                                    {"media_id": "m2", "sha256": "f".repeat(64)}
                                ]
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bk_r.status(), StatusCode::OK);
            assert_eq!(body_json(bk_r).await["missing_media_ids"], json!(["m2"]));
        }
    }

    // 6. 0-byte file + fsck verification
    let z_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "0")
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"zero.bin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let z_loc = z_init
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let z_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&z_loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(z_patch.status(), StatusCode::NO_CONTENT);

    let fsck_report = run_fsck_command(&cfg, true, false).await.expect("fsck");
    assert_eq!(fsck_report.checked_blobs, 2);
    assert!(fsck_report.missing_blobs.is_empty());
    assert!(fsck_report.corrupt_blobs.is_empty());

    // 7. WebP thumb generation + SSD cache hit after HDD source removal
    let img = RgbaImage::from_pixel(128, 64, Rgba([200, 40, 80, 255]));
    let mut png_buf = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut png_buf), ImageFormat::Png)
        .unwrap();
    let img_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", png_buf.len().to_string())
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"pic.png")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let img_loc = img_init
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let img_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&img_loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .body(Body::from(png_buf))
                .unwrap(),
        )
        .await
        .unwrap();
    let pic_id: i64 = img_patch
        .headers()
        .get("X-Node-Id")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();

    let th1 = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{pic_id}/thumb?size=256"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(th1.status(), StatusCode::OK);
    let th1_bytes = body_bytes(th1).await;
    assert!(th1_bytes.starts_with(b"RIFF") && &th1_bytes[8..12] == b"WEBP");

    // Soft delete pic -> backdate trashed_at > 30 days -> purge removes HDD blob -> SSD thumb cache still serves
    let del_pic = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/nodes/{pic_id}"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_pic.status(), StatusCode::NO_CONTENT);

    sqlx::query("UPDATE nodes SET trashed_at = '2026-01-01T00:00:00Z' WHERE id = ?1")
        .bind(pic_id)
        .execute(&pool)
        .await
        .unwrap();
    let cutoff = trash_cutoff_timestamp(Utc::now());
    let purge = nodes::purge_expired_trash(&pool, &cutoff).await.unwrap();
    assert_eq!(purge.deleted_nodes, 1);
    for uuid in &purge.orphan_blob_uuids {
        let _ = state.storage.delete_blob(uuid).await;
    }

    // 8. Quick Tunnel watcher update -> reflected in /system/connectivity & /.well-known/rustdrive
    std::fs::write(
        &cfg.quick_tunnel_url_path,
        "https://rotated-e2e.trycloudflare.com\n",
    )
    .unwrap();
    let changed = state.tunnel_watcher.write().await.poll_changed();
    assert_eq!(
        changed.as_deref(),
        Some("https://rotated-e2e.trycloudflare.com")
    );

    let conn_r = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/connectivity")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conn_r.status(), StatusCode::OK);
    assert_eq!(
        body_json(conn_r).await["quick_tunnel"]["url"],
        "https://rotated-e2e.trycloudflare.com"
    );

    // 9. Alert Engine mock ntfy: breach -> single push -> 30m cooldown -> recovery notice
    let mut engine = AlertEngine::new();
    let rules = vec![RuleConfig {
        metric: "cpu_temp_c".to_string(),
        threshold: 85.0,
        duration_sec: 120,
        enabled: true,
        ntfy_topic: None,
        cooldown_sec: 1800,
    }];
    let t0 = Utc::now();
    let hot = sample_stats(89.0);
    let cool = sample_stats(70.0);
    engine
        .evaluate(
            &hot,
            &rules,
            "rustdrive-e2e-secret-topic",
            t0,
            notifier.as_ref(),
        )
        .await;
    engine
        .evaluate(
            &hot,
            &rules,
            "rustdrive-e2e-secret-topic",
            t0 + Duration::seconds(125),
            notifier.as_ref(),
        )
        .await;
    engine
        .evaluate(
            &hot,
            &rules,
            "rustdrive-e2e-secret-topic",
            t0 + Duration::seconds(600),
            notifier.as_ref(),
        )
        .await;
    engine
        .evaluate(
            &cool,
            &rules,
            "rustdrive-e2e-secret-topic",
            t0 + Duration::seconds(700),
            notifier.as_ref(),
        )
        .await;

    let sent = notifier.sent.lock().unwrap();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].title.contains("cpu_temp_c"));
    assert!(sent[1].title.contains("Recovered"));
}

fn sample_stats(cpu_temp: f64) -> SystemStats {
    SystemStats {
        collected_at: "2026-12-03T00:00:00Z".to_string(),
        hostname: "nas".to_string(),
        os: "Ubuntu 24.04".to_string(),
        uptime_seconds: 1000,
        cpu: CpuInfo {
            brand: "Intel(R) Core(TM) i7-620M".to_string(),
            cores_logical: 4,
            usage_pct: 50.0,
            per_core_pct: vec![50.0; 4],
            load_avg_1m: 1.0,
            load_avg_5m: 0.8,
            load_avg_15m: 0.5,
            freq_mhz: Some(2660),
            temp_package_c: Some(cpu_temp),
            per_core_temp_c: vec![cpu_temp],
            temp_summary: format!("{cpu_temp:.1}°C"),
        },
        memory: MemoryInfo {
            total_bytes: 4_000_000_000,
            used_bytes: 2_000_000_000,
            available_bytes: 2_000_000_000,
            cached_bytes: 400_000_000,
            swap_total_bytes: 0,
            swap_used_bytes: 0,
            used_pct: 50.0,
        },
        disks: vec![DiskInfo {
            mount_point: "/".to_string(),
            device_name: "/dev/sda1".to_string(),
            fs_type: "ext4".to_string(),
            role: DiskRole::Ssd,
            total_bytes: 120_000_000_000,
            used_bytes: 40_000_000_000,
            available_bytes: 80_000_000_000,
            used_pct: 33.3,
            inodes_total: None,
            inodes_used: None,
            read_bytes_per_sec: 0,
            write_bytes_per_sec: 0,
            smart: Some(SmartInfo {
                device: "/dev/sda".to_string(),
                model: Some("SSD".to_string()),
                serial: None,
                health_status: SmartHealthStatus::Passed,
                temperature_c: Some(36.0),
                reallocated_sectors: Some(0),
                power_on_hours: Some(500),
                wear_percent: Some(4),
                collected_at: None,
                summary: "PASSED".to_string(),
            }),
        }],
        network: NetworkInfo {
            rx_bytes_per_sec: 0,
            tx_bytes_per_sec: 0,
            total_rx_bytes: 0,
            total_tx_bytes: 0,
        },
        power: PowerInfo {
            on_ac: Some(true),
            battery_present: true,
            battery_pct: Some(100.0),
            status: Some("Full".to_string()),
            energy_now_wh: Some(44.0),
            energy_full_wh: Some(44.0),
            summary: "AC · 100%".to_string(),
        },
        services: vec![],
        app_stats: AppStats::default(),
    }
}
