use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use rustdrive_db::init_pool;
use rustdrive_server::build_router;
use rustdrive_server::config::AppConfig;
use rustdrive_server::state::AppState;
use rustdrive_sysmon::{AlertNotifier, MockNotifier};
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_test_app() -> (axum::Router, AppState, TempDir) {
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
        max_tus_chunk_bytes: 50 * 1024 * 1024,
        ..AppConfig::default()
    };
    cfg.ensure_parent_dirs().unwrap();
    let db_url = format!(
        "sqlite://{}",
        cfg.db_path.to_string_lossy().replace('\\', "/")
    );
    let pool = init_pool(&db_url).await.expect("init db pool");
    let mock_notifier = Arc::new(MockNotifier::default());
    let notifier_trait: Arc<dyn AlertNotifier> = mock_notifier;
    let state = AppState::new(cfg, pool, Some(notifier_trait))
        .await
        .expect("app state");
    let router = build_router(state.clone());
    (router, state, dir)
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

async fn login_with_ua(
    app: &axum::Router,
    username: &str,
    password: &str,
    ua: &str,
) -> (StatusCode, Option<String>) {
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::USER_AGENT, ua)
                .body(Body::from(
                    json!({"username": username, "password": password}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let cookie = if status == StatusCode::OK {
        Some(extract_session_cookie(&resp))
    } else {
        None
    };
    (status, cookie)
}

#[tokio::test]
async fn account_sessions_password_and_logout_all_flow() {
    let (app, _state, _dir) = setup_test_app().await;

    // 1. Setup admin with a very long User-Agent (> 160 chars) to verify truncation.
    let long_ua = "A".repeat(220);
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::USER_AGENT, &long_ua)
                .body(Body::from(
                    json!({"username": "admin", "password": "AdminPassword123!"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let admin_cookie = extract_session_cookie(&resp);

    // 2. Create two regular users: alice and bob.
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "alice",
                        "password": "AlicePassword1!",
                        "role": "user",
                        "quota_bytes": 10_000_000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let alice_id = body_json(resp).await["id"].as_i64().unwrap();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "bob",
                        "password": "BobPassword1!",
                        "role": "user",
                        "quota_bytes": 5_000_000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    // 3. Alice logs in from two sessions, Bob logs in from one session.
    let (st, alice_cookie_1) = login_with_ua(&app, "alice", "AlicePassword1!", "Firefox/130").await;
    assert_eq!(st, StatusCode::OK);
    let alice_cookie_1 = alice_cookie_1.unwrap();

    let (st, alice_cookie_2) = login_with_ua(&app, "alice", "AlicePassword1!", "Chrome/131").await;
    assert_eq!(st, StatusCode::OK);
    let alice_cookie_2 = alice_cookie_2.unwrap();

    let (st, bob_cookie) = login_with_ua(&app, "bob", "BobPassword1!", "Safari/18").await;
    assert_eq!(st, StatusCode::OK);
    let bob_cookie = bob_cookie.unwrap();

    // 4. Verify admin's UA was truncated to 160 chars.
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/account/sessions")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let admin_sessions = body_json(resp).await;
    let admin_s = admin_sessions.as_array().unwrap();
    assert_eq!(admin_s.len(), 1);
    assert_eq!(admin_s[0]["user_agent"].as_str().unwrap().len(), 160);
    assert_eq!(admin_s[0]["is_current"], true);
    assert_eq!(admin_s[0]["session_id"].as_str().unwrap().len(), 16);

    // 5. Alice lists her sessions -> 2 sessions, exactly 1 marked is_current.
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/account/sessions")
                .header(header::COOKIE, &alice_cookie_1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let alice_sessions = body_json(resp).await;
    let alice_arr = alice_sessions.as_array().unwrap();
    assert_eq!(alice_arr.len(), 2);
    assert_eq!(
        alice_arr.iter().filter(|s| s["is_current"] == true).count(),
        1
    );
    let alice_other_session_id = alice_arr.iter().find(|s| s["is_current"] == false).unwrap()
        ["session_id"]
        .as_str()
        .unwrap()
        .to_string();

    // 6. IDOR check: Bob tries to delete Alice's session -> 404.
    let resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/account/sessions/{alice_other_session_id}"))
                .header(header::COOKIE, &bob_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // 7. Alice revokes her own other session -> 204, and alice_cookie_2 is now 401.
    let resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/account/sessions/{alice_other_session_id}"))
                .header(header::COOKIE, &alice_cookie_1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::COOKIE, &alice_cookie_2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 8. Alice creates a new session, then changes password:
    //    - wrong current_password -> 401
    //    - short new_password -> 400
    //    - valid change -> 204, keeps alice_cookie_1 active, revokes alice_cookie_3.
    let (_, alice_cookie_3) = login_with_ua(&app, "alice", "AlicePassword1!", "Edge/130").await;
    let alice_cookie_3 = alice_cookie_3.unwrap();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/account/password")
                .header(header::COOKIE, &alice_cookie_1)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"current_password": "WrongPassword!", "new_password": "NewAlicePass1!"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/account/password")
                .header(header::COOKIE, &alice_cookie_1)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"current_password": "AlicePassword1!", "new_password": "short"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/account/password")
                .header(header::COOKIE, &alice_cookie_1)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"current_password": "AlicePassword1!", "new_password": "NewAlicePass1!"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    // Current session still works, other session revoked:
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::COOKIE, &alice_cookie_1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::COOKIE, &alice_cookie_3)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 9. Logout-all with keep_current = true, then keep_current = false:
    let (_, alice_cookie_4) = login_with_ua(&app, "alice", "NewAlicePass1!", "Mobile/1").await;
    let alice_cookie_4 = alice_cookie_4.unwrap();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/logout-all")
                .header(header::COOKIE, &alice_cookie_1)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"keep_current": true}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["revoked_sessions"], 1);

    // alice_cookie_4 revoked, alice_cookie_1 still alive
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::COOKIE, &alice_cookie_4)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/logout-all")
                .header(header::COOKIE, &alice_cookie_1)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"keep_current": false}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let set_cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(set_cookie.contains("Max-Age=0"));
    assert_eq!(body_json(resp).await["revoked_sessions"], 1);

    // 10. Admin revoke-sessions RBAC & functionality:
    let (_, alice_cookie_5) = login_with_ua(&app, "alice", "NewAlicePass1!", "Desktop/1").await;
    let alice_cookie_5 = alice_cookie_5.unwrap();

    // Non-admin (Bob) gets 403
    let resp = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/admin/users/{alice_id}/revoke-sessions"))
                .header(header::COOKIE, &bob_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Admin revokes Alice's sessions -> 200 & alice_cookie_5 becomes 401
    let resp = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/admin/users/{alice_id}/revoke-sessions"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["revoked_sessions"], 1);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::COOKIE, &alice_cookie_5)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn account_devices_idor_and_storage_breakdown_and_admin_summary() {
    let (app, state, _dir) = setup_test_app().await;

    // Setup admin + create alice & bob
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "admin", "password": "AdminPassword123!"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let admin_cookie = extract_session_cookie(&resp);

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "alice",
                        "password": "AlicePassword1!",
                        "role": "user",
                        "quota_bytes": 10_000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let alice_id = body_json(resp).await["id"].as_i64().unwrap();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "bob",
                        "password": "BobPassword1!",
                        "role": "user",
                        "quota_bytes": 20_000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let (_, alice_cookie) = login_with_ua(&app, "alice", "AlicePassword1!", "Web").await;
    let alice_cookie = alice_cookie.unwrap();
    let (_, bob_cookie) = login_with_ua(&app, "bob", "BobPassword1!", "Web").await;
    let bob_cookie = bob_cookie.unwrap();

    // Pair one device for Alice and one for Bob
    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair/init")
                .header(header::COOKIE, &alice_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let alice_pair_token = body_json(resp).await["pairing_token"]
        .as_str()
        .unwrap()
        .to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "pairing_token": alice_pair_token,
                        "device_name": "Alice Pixel",
                        "platform": "android"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let alice_dev_json = body_json(resp).await;
    let alice_dev_id = alice_dev_json["device"]["id"].as_i64().unwrap();
    let alice_dev_token = alice_dev_json["device_token"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair/init")
                .header(header::COOKIE, &bob_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bob_pair_token = body_json(resp).await["pairing_token"]
        .as_str()
        .unwrap()
        .to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/devices/pair")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "pairing_token": bob_pair_token,
                        "device_name": "Bob Galaxy",
                        "platform": "android"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bob_dev_id = body_json(resp).await["device"]["id"].as_i64().unwrap();

    // Alice lists /api/v1/account/devices -> sees only her device
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/account/devices")
                .header(header::COOKIE, &alice_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let devs = body_json(resp).await;
    assert_eq!(devs.as_array().unwrap().len(), 1);
    assert_eq!(devs[0]["name"], "Alice Pixel");

    // IDOR check: Alice tries to delete Bob's device via /api/v1/account/devices/{id} -> 404
    let resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/account/devices/{bob_dev_id}"))
                .header(header::COOKIE, &alice_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Alice revokes her own device -> 204, bearer token becomes 401
    let resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/account/devices/{alice_dev_id}"))
                .header(header::COOKIE, &alice_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {alice_dev_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Insert categorized file nodes for Alice directly in SQLite to test storage-breakdown
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, kind, size_bytes, mime, trashed_at) VALUES \
         (?1, NULL, 'photo.jpg', 'file', 1000, 'image/jpeg', NULL), \
         (?1, NULL, 'clip.mp4', 'file', 2500, 'video/mp4', NULL), \
         (?1, NULL, 'report.pdf', 'file', 400, 'application/pdf', NULL), \
         (?1, NULL, 'notes.txt', 'file', 100, 'text/plain', NULL), \
         (?1, NULL, 'archive.bin', 'file', 300, NULL, NULL), \
         (?1, NULL, 'old.png', 'file', 700, 'image/png', '2026-01-01T00:00:00Z')",
    )
    .bind(alice_id)
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query("UPDATE users SET used_bytes = 5000 WHERE id = ?1")
        .bind(alice_id)
        .execute(&state.db)
        .await
        .unwrap();

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/account/storage-breakdown")
                .header(header::COOKIE, &alice_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bd = body_json(resp).await;
    assert_eq!(bd["images_bytes"], 1000);
    assert_eq!(bd["videos_bytes"], 2500);
    assert_eq!(bd["documents_bytes"], 500);
    assert_eq!(bd["other_bytes"], 300);
    assert_eq!(bd["trash_bytes"], 700);
    assert_eq!(bd["total_used_bytes"], 5000);
    assert_eq!(bd["quota_bytes"], 10_000);

    // Admin storage-summary: 403 for Alice, 200 for Admin
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/admin/storage-summary")
                .header(header::COOKIE, &alice_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/admin/storage-summary")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let summary = body_json(resp).await;
    assert_eq!(summary["allocated_quota_bytes"], 30_000);
    assert_eq!(summary["total_used_bytes"], 5000);
    assert_eq!(summary["user_count"], 3);
}
