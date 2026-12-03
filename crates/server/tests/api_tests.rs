use std::io::Cursor;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use rustdrive_db::init_pool;
use rustdrive_server::build_router;
use rustdrive_server::config::AppConfig;
use rustdrive_server::state::AppState;
use rustdrive_sysmon::{AlertNotifier, MockNotifier};
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_test_app(
    max_tus_chunk_bytes: u64,
) -> (axum::Router, AppState, Arc<MockNotifier>, TempDir) {
    let dir = TempDir::new().expect("temp dir");
    let qt_path = dir.path().join("quick-tunnel-url");
    std::fs::write(&qt_path, "https://test-rustdrive.trycloudflare.com\n").unwrap();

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
        ..AppConfig::default()
    };
    cfg.ensure_parent_dirs().unwrap();
    let db_url = format!(
        "sqlite://{}",
        cfg.db_path.to_string_lossy().replace('\\', "/")
    );
    let pool = init_pool(&db_url).await.expect("init db pool");
    let mock_notifier = Arc::new(MockNotifier::default());
    let notifier_trait: Arc<dyn AlertNotifier> = mock_notifier.clone();
    let state = AppState::new(cfg, pool, Some(notifier_trait))
        .await
        .expect("app state");
    let router = build_router(state.clone());
    (router, state, mock_notifier, dir)
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes)
        .unwrap_or_else(|e| panic!("invalid json ({e}): {}", String::from_utf8_lossy(&bytes)))
}

fn extract_session_cookie(resp: &axum::response::Response) -> String {
    let set_cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .expect("Set-Cookie header")
        .to_str()
        .unwrap();
    set_cookie.split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn health_well_known_auth_rate_limit_and_rbac() {
    let (app, _state, _notifier, _dir) = setup_test_app(50 * 1024 * 1024).await;

    // 1. Health before setup
    let resp = app
        .clone()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let j = body_json(resp).await;
    assert_eq!(j["status"], "ok");
    assert_eq!(j["setup_required"], true);

    // 2. Well-known discovery
    let resp = app
        .clone()
        .oneshot(
            Request::get("/.well-known/rustdrive")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let wk = body_json(resp).await;
    assert_eq!(wk["service"], "rustdrive");
    assert_eq!(
        wk["endpoints"]["quick_tunnel"],
        "https://test-rustdrive.trycloudflare.com"
    );

    // 3. Initial admin setup
    let resp = app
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
    assert_eq!(resp.status(), StatusCode::CREATED);
    let admin_cookie = extract_session_cookie(&resp);

    // Duplicate setup returns 409 Conflict
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "admin2", "password": "admin-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CONFLICT);

    // 4. Create regular user with 1000 byte quota
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "alice",
                        "password": "alice-password-123",
                        "role": "user",
                        "quota_bytes": 1000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    // 5. Rate-limit login brute force (10 failures -> 11th returns 429)
    for i in 0..10 {
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("x-forwarded-for", "203.0.113.9")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "alice", "password": "wrong-password"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "attempt {i}");
    }
    let resp_429 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header("x-forwarded-for", "203.0.113.9")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "alice", "password": "wrong-password"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_429.status(), StatusCode::TOO_MANY_REQUESTS);

    // 6. Regular user login from clean IP + RBAC 403 check on /system/* and /admin/*
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header("x-forwarded-for", "192.168.1.50")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "alice", "password": "alice-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let user_cookie = extract_session_cookie(&resp);

    for path in [
        "/api/v1/system/stats",
        "/api/v1/system/alerts",
        "/api/v1/system/history?range=24h",
        "/api/v1/system/disks",
        "/api/v1/system/connectivity",
        "/api/v1/admin/users",
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::get(path)
                    .header(header::COOKIE, &user_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::FORBIDDEN, "expected 403 on {path}");
    }

    // Admin can access /api/v1/system/stats (200)
    let r = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/stats")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
}

#[tokio::test]
async fn qr_pairing_single_use_and_immediate_device_revocation() {
    let (app, _state, _notifier, _dir) = setup_test_app(50 * 1024 * 1024).await;

    let resp = app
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
    let admin_cookie = extract_session_cookie(&resp);

    let init_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair/init")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_resp.status(), StatusCode::CREATED);
    let init_json = body_json(init_resp).await;
    assert_eq!(init_json["ttl_seconds"], 300);
    let pairing_token = init_json["pairing_token"].as_str().unwrap().to_string();

    // Complete pairing
    let pair_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "pairing_token": pairing_token,
                        "device_name": "Pixel 8 Pro",
                        "platform": "android"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pair_resp.status(), StatusCode::CREATED);
    let pair_json = body_json(pair_resp).await;
    let dev_id = pair_json["device"]["id"].as_i64().unwrap();
    let dev_token = pair_json["device_token"].as_str().unwrap().to_string();

    // Reuse pairing token -> 410 Gone
    let reuse_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "pairing_token": init_json["pairing_token"],
                        "device_name": "Attacker Phone",
                        "platform": "android"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reuse_resp.status(), StatusCode::GONE);

    // Bearer token works on /auth/me
    let me_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {dev_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_resp.status(), StatusCode::OK);

    // Revoke device -> immediate 401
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

    let me_after = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {dev_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn full_file_lifecycle_tus_range_zip_thumb_search_shares_backup_sysmon_sse() {
    let (app, _state, notifier, _dir) = setup_test_app(1024).await;

    // Setup admin + create limited user (quota = 5000 bytes)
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
    let admin_cookie = extract_session_cookie(&setup_resp);

    // Path traversal rejected
    let bad_folder = app
        .clone()
        .oneshot(
            Request::post("/api/v1/nodes/folder")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"name": "../etc"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_folder.status(), StatusCode::BAD_REQUEST);

    // Create Vietnamese folder
    let folder_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/nodes/folder")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"name": "Tài liệu"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(folder_resp.status(), StatusCode::CREATED);
    let folder_id = body_json(folder_resp).await["id"].as_i64().unwrap();

    // tus upload: 2 chunks of 8 bytes ("Báo cáo 2026.txt")
    let meta = format!(
        "filename {},parent_id {}",
        STANDARD.encode("Báo cáo 2026.txt".as_bytes()),
        STANDARD.encode(folder_id.to_string().as_bytes())
    );
    let up_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "16")
                .header("Upload-Metadata", &meta)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_init.status(), StatusCode::CREATED);
    let loc = up_init
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // Oversized chunk -> 413
    let too_big = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .header(header::CONTENT_LENGTH, "1025")
                .body(Body::from(vec![b'x'; 1025]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(too_big.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Offset mismatch -> 409
    let bad_off = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "5")
                .body(Body::from("hello"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_off.status(), StatusCode::CONFLICT);

    // Chunk 1 (8 bytes)
    let p1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .body(Body::from("01234567"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p1.status(), StatusCode::NO_CONTENT);

    // HEAD checks offset == 8
    let head_r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::HEAD)
                .uri(&loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(head_r.status(), StatusCode::OK);
    assert_eq!(head_r.headers().get("Upload-Offset").unwrap(), "8");

    // Chunk 2 (8 bytes) -> finalized
    let p2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "8")
                .body(Body::from("89ABCDEF"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p2.status(), StatusCode::NO_CONTENT);
    let txt_node_id: i64 = p2
        .headers()
        .get("X-Node-Id")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    let txt_sha = p2
        .headers()
        .get("X-Blob-Sha256")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // Range 206 + ETag 304 + Invalid Range 416
    let r206 = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{txt_node_id}/content"))
                .header(header::COOKIE, &admin_cookie)
                .header(header::RANGE, "bytes=4-9")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r206.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        r206.headers().get(header::CONTENT_RANGE).unwrap(),
        "bytes 4-9/16"
    );
    let etag = r206
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let body206 = r206.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body206[..], b"456789");

    let r304 = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{txt_node_id}/content"))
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
            Request::get(format!("/api/v1/nodes/{txt_node_id}/content"))
                .header(header::COOKIE, &admin_cookie)
                .header(header::RANGE, "bytes=999-1000")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r416.status(), StatusCode::RANGE_NOT_SATISFIABLE);

    // Text file thumbnail -> 415 Unsupported Media Type
    let t415 = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{txt_node_id}/thumb"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(t415.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Upload a real PNG image (<1024 bytes) and test WebP thumbnail
    let img = RgbaImage::from_pixel(64, 32, Rgba([10, 200, 100, 255]));
    let mut png_bytes = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .unwrap();
    assert!(png_bytes.len() <= 1024);

    let img_meta = format!("filename {}", STANDARD.encode(b"sample.png"));
    let img_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", png_bytes.len().to_string())
                .header("Upload-Metadata", &img_meta)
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
                .body(Body::from(png_bytes))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(img_patch.status(), StatusCode::NO_CONTENT);
    let img_node_id: i64 = img_patch
        .headers()
        .get("X-Node-Id")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();

    let thumb_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{img_node_id}/thumb?size=256"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(thumb_resp.status(), StatusCode::OK);
    assert_eq!(
        thumb_resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/webp"
    );
    let thumb_bytes = thumb_resp.into_body().collect().await.unwrap().to_bytes();
    assert!(thumb_bytes.starts_with(b"RIFF") && &thumb_bytes[8..12] == b"WEBP");

    // ZIP stream download
    let zip_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/download/zip")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"node_ids": [folder_id, img_node_id]}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(zip_resp.status(), StatusCode::OK);
    let zip_bytes = zip_resp.into_body().collect().await.unwrap().to_bytes();
    assert!(zip_bytes.starts_with(b"PK\x03\x04"));

    // Vietnamese FTS5 search
    let search_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/search?q=bao%20cao")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_resp.status(), StatusCode::OK);
    let search_json = body_json(search_resp).await;
    assert_eq!(search_json["items"].as_array().unwrap().len(), 1);
    assert_eq!(search_json["items"][0]["name"], "Báo cáo 2026.txt");

    // Public share with password + Range
    let share_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/shares")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "node_id": txt_node_id,
                        "password": "secret-share-pw",
                        "allow_download": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(share_resp.status(), StatusCode::CREATED);
    let share_token = body_json(share_resp).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    let s_wrong = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/s/{share_token}?download=true"))
                .header("X-Share-Password", "bad-pw")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(s_wrong.status(), StatusCode::FORBIDDEN);

    let s_ok = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/s/{share_token}?download=true"))
                .header("X-Share-Password", "secret-share-pw")
                .header(header::RANGE, "bytes=0-3")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(s_ok.status(), StatusCode::PARTIAL_CONTENT);
    let s_bytes = s_ok.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&s_bytes[..], b"0123");

    // /backup/check
    let b_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/backup/check")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "items": [
                            {"media_id": "have", "sha256": txt_sha},
                            {"media_id": "need", "sha256": "b".repeat(64)}
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(b_resp.status(), StatusCode::OK);
    let b_json = body_json(b_resp).await;
    assert_eq!(b_json["existing_count"], 1);
    assert_eq!(b_json["missing_count"], 1);
    assert_eq!(b_json["missing_media_ids"], json!(["need"]));

    // Notify Quick Tunnel URL via MockNotifier
    let notify_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/system/connectivity/notify-tunnel")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(notify_resp.status(), StatusCode::ACCEPTED);
    assert_eq!(notifier.sent.lock().unwrap().len(), 1);
    assert!(notifier.sent.lock().unwrap()[0]
        .message
        .contains("https://test-rustdrive.trycloudflare.com"));

    // Quota 507 check on regular user with small quota
    let u_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "tiny",
                        "password": "tiny-password-123",
                        "role": "user",
                        "quota_bytes": 100
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(u_resp.status(), StatusCode::CREATED);
    let u_login = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "tiny", "password": "tiny-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let tiny_cookie = extract_session_cookie(&u_login);
    let q507 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &tiny_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "101")
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"big.bin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(q507.status(), StatusCode::INSUFFICIENT_STORAGE);

    // SSE stream sends initial stats event immediately
    let sse_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/stream")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let mut sse_body = sse_resp.into_body();
    let first_frame = sse_body.frame().await.unwrap().unwrap();
    let frame_str = String::from_utf8_lossy(first_frame.data_ref().unwrap());
    assert!(frame_str.contains("event: stats"));
    assert!(frame_str.contains("collected_at"));

    // 0-byte tus upload -> rename -> star -> copy -> soft-delete -> empty trash
    let zero_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "0")
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"empty.txt")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(zero_init.status(), StatusCode::CREATED);
    let zero_loc = zero_init
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let zero_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(&zero_loc)
                .header(header::COOKIE, &admin_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(zero_patch.status(), StatusCode::NO_CONTENT);
    let zero_node_id: i64 = zero_patch
        .headers()
        .get("X-Node-Id")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();

    let zero_dl = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{zero_node_id}/content"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(zero_dl.status(), StatusCode::OK);
    assert_eq!(zero_dl.headers().get(header::CONTENT_LENGTH).unwrap(), "0");

    // Rename & star node
    let patch_node = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/nodes/{zero_node_id}"))
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"name": "empty-renamed.txt", "starred": true}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_node.status(), StatusCode::OK);
    let patch_json = body_json(patch_node).await;
    assert_eq!(patch_json["name"], "empty-renamed.txt");
    assert_eq!(patch_json["starred"], true);

    // Copy node, trash copy, empty trash
    let copy_resp = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/nodes/{zero_node_id}/copy"))
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"target_parent_id": null, "name": "empty-copy.txt"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(copy_resp.status(), StatusCode::CREATED);
    let copy_id = body_json(copy_resp).await["id"].as_i64().unwrap();

    let del_copy = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/nodes/{copy_id}"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_copy.status(), StatusCode::NO_CONTENT);

    let purge_trash = app
        .clone()
        .oneshot(
            Request::delete("/api/v1/trash")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(purge_trash.status(), StatusCode::OK);
    assert_eq!(body_json(purge_trash).await["deleted_nodes"], 1);
}

#[tokio::test]
async fn cli_create_admin_reset_password_and_fsck_work_end_to_end() {
    use rustdrive_server::cli::{
        run_create_admin_command, run_fsck_command, run_reset_password_command,
    };

    let dir = TempDir::new().unwrap();
    let cfg = AppConfig {
        db_path: dir.path().join("cli.db"),
        tmp_dir: dir.path().join("tmp"),
        thumbs_dir: dir.path().join("thumbs"),
        blobs_dir: dir.path().join("blobs"),
        ..AppConfig::default()
    };

    run_create_admin_command(&cfg, "cliadmin", "initial-pass-123", 0)
        .await
        .expect("create admin");
    run_reset_password_command(&cfg, "cliadmin", "updated-pass-456")
        .await
        .expect("reset password");

    // Create an orphan blob on disk and verify fsck --repair removes it.
    let orphan = cfg
        .blobs_dir
        .join("aa")
        .join("bb")
        .join("aabbccdd-0000-0000-0000-000000000000");
    std::fs::create_dir_all(orphan.parent().unwrap()).unwrap();
    std::fs::write(&orphan, b"orphan-data").unwrap();

    let report = run_fsck_command(&cfg, true, true).await.expect("fsck");
    assert_eq!(report.orphan_blob_files.len(), 1);
    assert_eq!(report.removed_files, 1);
    assert!(!orphan.exists());
}
