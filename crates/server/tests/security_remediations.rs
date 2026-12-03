use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http_body_util::BodyExt;
use rustdrive_db::{init_pool, uploads};
use rustdrive_server::build_router;
use rustdrive_server::config::AppConfig;
use rustdrive_server::state::AppState;
use rustdrive_sysmon::{AlertNotifier, MockNotifier};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_sec_app(
    allowed_origins: Vec<String>,
) -> (axum::Router, AppState, SqlitePool, TempDir) {
    let dir = TempDir::new().expect("temp dir");
    let cfg = AppConfig {
        db_path: dir.path().join("sec.db"),
        tmp_dir: dir.path().join("tmp"),
        thumbs_dir: dir.path().join("thumbs"),
        blobs_dir: dir.path().join("blobs"),
        smart_json_path: dir.path().join("missing-smart.json"),
        quick_tunnel_url_path: dir.path().join("missing-qt"),
        allowed_origins,
        ..AppConfig::default()
    };
    cfg.ensure_parent_dirs().unwrap();
    let db_url = format!(
        "sqlite://{}",
        cfg.db_path.to_string_lossy().replace('\\', "/")
    );
    let pool = init_pool(&db_url).await.expect("init db");
    let mock_notifier: Arc<dyn AlertNotifier> = Arc::new(MockNotifier::default());
    let state = AppState::new(cfg, pool.clone(), Some(mock_notifier))
        .await
        .expect("app state");
    let router = build_router(state.clone());
    (router, state, pool, dir)
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn cookie_header_and_raw(resp: &axum::response::Response) -> (String, String) {
    let raw_set = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let kv = raw_set.split(';').next().unwrap().to_string();
    (kv, raw_set)
}

#[tokio::test]
async fn rate_limit_rejects_spoofed_ip_headers_and_limits_by_username() {
    let (app, _state, _pool, _dir) = setup_sec_app(vec![]).await;

    let setup = app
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
    assert_eq!(setup.status(), StatusCode::CREATED);
    let (admin_cookie, _) = cookie_header_and_raw(&setup);

    let create_u2 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "user2",
                        "password": "user2-password-123",
                        "role": "user",
                        "quota_bytes": 1000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_u2.status(), StatusCode::CREATED);

    // Direct untrusted LAN peer (192.168.1.55) trying to spoof CF-Connecting-IP on every attempt
    let untrusted_peer = ConnectInfo(SocketAddr::from(([192, 168, 1, 55], 50000)));
    for i in 0..10 {
        let mut req = Request::post("/api/v1/auth/login")
            .header("cf-connecting-ip", format!("198.51.100.{i}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({"username": "admin", "password": "wrong-password"}).to_string(),
            ))
            .unwrap();
        req.extensions_mut().insert(untrusted_peer);
        let r = app.clone().oneshot(req).await.unwrap();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "attempt {i}");
    }
    // 11th request from same untrusted peer MUST return 429 even with fresh spoofed header
    let mut req_11 = Request::post("/api/v1/auth/login")
        .header("cf-connecting-ip", "203.0.113.250")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"username": "admin", "password": "wrong-password"}).to_string(),
        ))
        .unwrap();
    req_11.extensions_mut().insert(untrusted_peer);
    let r_11 = app.clone().oneshot(req_11).await.unwrap();
    assert_eq!(r_11.status(), StatusCode::TOO_MANY_REQUESTS);

    // Distributed attack via trusted loopback proxy across 20 distinct IPs hits per-username limit on 21st
    let trusted_loopback = ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 44444)));
    for i in 0..20 {
        let mut req = Request::post("/api/v1/auth/login")
            .header("cf-connecting-ip", format!("198.51.101.{}", i + 1))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({"username": "user2", "password": "wrong-password"}).to_string(),
            ))
            .unwrap();
        req.extensions_mut().insert(trusted_loopback);
        let r = app.clone().oneshot(req).await.unwrap();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    }
    let mut req_21 = Request::post("/api/v1/auth/login")
        .header("cf-connecting-ip", "198.51.101.200")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"username": "user2", "password": "wrong-password"}).to_string(),
        ))
        .unwrap();
    req_21.extensions_mut().insert(trusted_loopback);
    let r_21 = app.clone().oneshot(req_21).await.unwrap();
    assert_eq!(r_21.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn security_headers_cors_dynamic_secure_cookie_body_limit_and_html_sandbox() {
    let (app, _state, pool, _dir) = setup_sec_app(vec![]).await;

    // 1. Setup over trusted loopback proxy with X-Forwarded-Proto: https -> Secure cookie
    let loopback = ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 39001)));
    let mut setup_req = Request::post("/api/v1/auth/setup")
        .header("x-forwarded-proto", "https")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"username": "admin", "password": "admin-password-123"}).to_string(),
        ))
        .unwrap();
    setup_req.extensions_mut().insert(loopback);
    let setup_resp = app.clone().oneshot(setup_req).await.unwrap();
    assert_eq!(setup_resp.status(), StatusCode::CREATED);
    let (cookie, raw_set_cookie) = cookie_header_and_raw(&setup_resp);
    assert!(raw_set_cookie.contains("; Secure"));

    // Verify session token is stored hashed in SQLite (LOW-01)
    let raw_token = cookie.split_once('=').unwrap().1;
    let stored_token: String = sqlx::query_scalar("SELECT token FROM sessions LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(stored_token, raw_token);
    assert_eq!(stored_token.len(), 64);

    // 2. Default SPA/API response headers (CSP, X-Frame-Options, nosniff, no wildcard CORS)
    let root = app
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(
        root.headers().get(header::X_FRAME_OPTIONS).unwrap(),
        "SAMEORIGIN"
    );
    assert_eq!(
        root.headers().get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    assert!(root
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("default-src 'self'"));
    assert!(root
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());

    // 3. Non-upload JSON endpoint enforces Axum default 2 MiB body limit (MEDIUM-01)
    let oversized_login = vec![b'a'; 3 * 1024 * 1024];
    let r_413 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(oversized_login))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_413.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // 4. Inline HTML/SVG file forces attachment + sandbox CSP (MEDIUM-02)
    let html_bytes = b"<script>alert(document.cookie)</script>";
    let meta = format!(
        "filename {},mime {}",
        STANDARD.encode(b"evil.html"),
        STANDARD.encode(b"text/html")
    );
    let up_init = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", html_bytes.len().to_string())
                .header("Upload-Metadata", &meta)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let loc = up_init
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let up_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(&loc)
                .header(header::COOKIE, &cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .body(Body::from(&html_bytes[..]))
                .unwrap(),
        )
        .await
        .unwrap();
    let html_node_id = up_patch
        .headers()
        .get("X-Node-Id")
        .unwrap()
        .to_str()
        .unwrap();

    let content_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{html_node_id}/content"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(content_resp.status(), StatusCode::OK);
    assert_eq!(
        content_resp
            .headers()
            .get(header::CONTENT_SECURITY_POLICY)
            .unwrap(),
        "sandbox"
    );
    assert!(content_resp
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("attachment;"));

    // 5. LOW-03: invalid ntfy_topic rejected with 400; LOW-04: short share pw rejected with 400
    let bad_ntfy = app
        .clone()
        .oneshot(
            Request::put("/api/v1/system/alerts")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"ntfy_topic": "../bad"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_ntfy.status(), StatusCode::BAD_REQUEST);

    let short_share_pw = app
        .clone()
        .oneshot(
            Request::post("/api/v1/shares")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"node_id": html_node_id.parse::<i64>().unwrap(), "password": "12345"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(short_share_pw.status(), StatusCode::BAD_REQUEST);

    // 6. LOW-01: admin password reset revokes existing sessions
    let reset_resp = app
        .clone()
        .oneshot(
            Request::patch("/api/v1/admin/users/1")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"password": "new-admin-password-456"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset_resp.status(), StatusCode::OK);

    let me_after_reset = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after_reset.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pending_upload_quota_prevents_over_allocation_and_expired_cleanup() {
    let (app, state, pool, _dir) = setup_sec_app(vec![]).await;

    let setup = app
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
    let (admin_cookie, _) = cookie_header_and_raw(&setup);

    // Create user with 1000-byte quota
    let u_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "limited",
                        "password": "limited-password-123",
                        "role": "user",
                        "quota_bytes": 1000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(u_resp.status(), StatusCode::CREATED);

    let login = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "limited", "password": "limited-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let (user_cookie, _) = cookie_header_and_raw(&login);

    // Open first 600-byte pending upload -> 201 Created
    let up1 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &user_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "600")
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"part1.bin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up1.status(), StatusCode::CREATED);
    let up1_id = up1
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .to_string();

    // Second 500-byte pending upload exceeds 1000-byte quota (600 + 500 > 1000) -> 507!
    let up2 = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, &user_cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", "500")
                .header(
                    "Upload-Metadata",
                    format!("filename {}", STANDARD.encode(b"part2.bin")),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up2.status(), StatusCode::INSUFFICIENT_STORAGE);
    let err = body_json(up2).await;
    assert_eq!(err["code"], "QUOTA_EXCEEDED");

    // Backdate up1 expiry and run purge_expired_uploads -> removes row and .part file
    assert!(state.storage.part_path(&up1_id).exists());
    sqlx::query("UPDATE uploads SET expires_at = '2026-01-01T00:00:00Z' WHERE id = ?1")
        .bind(&up1_id)
        .execute(&pool)
        .await
        .unwrap();
    let purged = uploads::purge_expired_uploads(&pool, "2026-12-03T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(purged, vec![up1_id.clone()]);
    state.storage.delete_part_file(&up1_id).await.unwrap();
    assert!(!state.storage.part_path(&up1_id).exists());
}

#[tokio::test]
async fn explicit_allowed_origins_permits_only_configured_origins() {
    let (app, _state, _pool, _dir) =
        setup_sec_app(vec!["https://nas.example.com".to_string()]).await;

    let ok_resp = app
        .clone()
        .oneshot(
            Request::get("/health")
                .header(header::ORIGIN, "https://nas.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        ok_resp
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .unwrap(),
        "https://nas.example.com"
    );

    let evil_resp = app
        .clone()
        .oneshot(
            Request::get("/health")
                .header(header::ORIGIN, "https://evil.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(evil_resp
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());
}
