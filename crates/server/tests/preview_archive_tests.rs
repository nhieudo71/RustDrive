use std::io::{Cursor, Write};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http_body_util::BodyExt;
use rustdrive_db::init_pool;
use rustdrive_server::build_router;
use rustdrive_server::config::AppConfig;
use rustdrive_server::state::AppState;
use rustdrive_sysmon::{AlertNotifier, MockNotifier};
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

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

async fn upload_file(
    app: &axum::Router,
    cookie: &str,
    filename: &str,
    mime: &str,
    parent_id: Option<i64>,
    data: Vec<u8>,
) -> i64 {
    let mut meta_parts = vec![
        format!("filename {}", STANDARD.encode(filename)),
        format!("mime {}", STANDARD.encode(mime)),
    ];
    if let Some(pid) = parent_id {
        meta_parts.push(format!("parent_id {}", STANDARD.encode(pid.to_string())));
    }

    let create_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/uploads")
                .header(header::COOKIE, cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Length", data.len().to_string())
                .header("Upload-Metadata", meta_parts.join(","))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    let location = create_resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    let patch_resp = app
        .clone()
        .oneshot(
            Request::patch(&location)
                .header(header::COOKIE, cookie)
                .header("Tus-Resumable", "1.0.0")
                .header("Upload-Offset", "0")
                .header(header::CONTENT_TYPE, "application/offset+octet-stream")
                .body(Body::from(data))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_resp.status(), StatusCode::NO_CONTENT);
    patch_resp
        .headers()
        .get("X-Node-Id")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap()
}

fn build_sample_xlsx() -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(&mut buf);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#,
    )
    .unwrap();

    zip.start_file("_rels/.rels", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#,
    )
    .unwrap();

    zip.start_file("xl/workbook.xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
          xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Sales" sheetId="1" r:id="rId1"/>
    <sheet name="Summary" sheetId="2" r:id="rId2"/>
  </sheets>
</workbook>"#,
    )
    .unwrap();

    zip.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/>
</Relationships>"#,
    )
    .unwrap();

    zip.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1" t="inlineStr"><is><t>Qty</t></is></c></row>
    <row r="2"><c r="A2" t="inlineStr"><is><t>Apple</t></is></c><c r="B2"><v>10</v></c></row>
    <row r="3"><c r="A3" t="inlineStr"><is><t>Banana</t></is></c><c r="B3"><v>20</v></c></row>
    <row r="4"><c r="A4" t="inlineStr"><is><t>Cherry</t></is></c><c r="B4"><v>30</v></c></row>
    <row r="5"><c r="A5" t="inlineStr"><is><t>Date</t></is></c><c r="B5"><v>40</v></c></row>
  </sheetData>
</worksheet>"#,
    )
    .unwrap();

    zip.start_file("xl/worksheets/sheet2.xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1"><c r="A1" t="inlineStr"><is><t>Total</t></is></c><c r="B1"><v>100</v></c></row>
  </sheetData>
</worksheet>"#,
    )
    .unwrap();

    zip.finish().unwrap();
    buf.into_inner()
}

fn build_zip(entries: &[(&str, Option<&[u8]>)]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(&mut buf);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for (name, content) in entries {
        match content {
            Some(bytes) => {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(bytes).unwrap();
            }
            None => {
                zip.add_directory(*name, opts).unwrap();
            }
        }
    }

    zip.finish().unwrap();
    buf.into_inner()
}

#[tokio::test]
async fn spreadsheet_preview_xlsx_pagination_and_guards() {
    let (app, _state, _dir) = setup_test_app().await;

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
    let admin_cookie = extract_session_cookie(&setup_resp);

    // Create second user to verify ownership isolation
    let create_user = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "bob",
                        "password": "bob-password-123",
                        "role": "user",
                        "quota_bytes": 10_000_000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_user.status(), StatusCode::CREATED);

    let login_bob = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "bob", "password": "bob-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bob_cookie = extract_session_cookie(&login_bob);

    let xlsx_bytes = build_sample_xlsx();
    let xlsx_id = upload_file(
        &app,
        &admin_cookie,
        "report.xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        xlsx_bytes,
    )
    .await;

    // 1. Page through sheet 0
    let r = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/nodes/{xlsx_id}/preview/sheets?sheet=0&offset=1&limit=2"
            ))
            .header(header::COOKIE, &admin_cookie)
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let j = body_json(r).await;
    assert_eq!(j["sheets"], json!(["Sales", "Summary"]));
    assert_eq!(j["active_sheet"], 0);
    assert_eq!(j["sheet_name"], "Sales");
    assert_eq!(j["total_rows"], 5);
    assert_eq!(j["total_cols"], 2);
    assert_eq!(j["offset"], 1);
    assert_eq!(j["limit"], 2);
    assert_eq!(j["rows"], json!([["Apple", "10"], ["Banana", "20"]]));

    // 2. Second sheet
    let r = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/nodes/{xlsx_id}/preview/sheets?sheet=1&offset=0&limit=50"
            ))
            .header(header::COOKIE, &admin_cookie)
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let j = body_json(r).await;
    assert_eq!(j["sheet_name"], "Summary");
    assert_eq!(j["rows"], json!([["Total", "100"]]));

    // 3. Out-of-bounds sheet index -> 400
    let r = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{xlsx_id}/preview/sheets?sheet=5"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);

    // 4. Other user cannot access -> 404
    let r = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{xlsx_id}/preview/sheets"))
                .header(header::COOKIE, &bob_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::NOT_FOUND);

    // 5. Non-spreadsheet file -> 415
    let txt_id = upload_file(
        &app,
        &admin_cookie,
        "notes.txt",
        "text/plain",
        None,
        b"hello world".to_vec(),
    )
    .await;
    let r = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{txt_id}/preview/sheets"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn archive_list_entry_xss_and_traversal_guards() {
    let (app, _state, _dir) = setup_test_app().await;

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
    let cookie = extract_session_cookie(&setup_resp);

    let zip_bytes = build_zip(&[
        ("docs/", None),
        ("docs/hello.txt", Some(b"hello inside zip")),
        ("docs/page.html", Some(b"<script>alert(1)</script>")),
        ("docs/icon.svg", Some(b"<svg onload=alert(1)/>")),
    ]);
    let zip_id = upload_file(
        &app,
        &cookie,
        "bundle.zip",
        "application/zip",
        None,
        zip_bytes,
    )
    .await;

    // 1. List archive
    let r = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{zip_id}/archive/list"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let list_json = body_json(r).await;
    let entries = list_json["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0]["path"], "docs");
    assert_eq!(entries[0]["is_dir"], true);
    assert_eq!(entries[1]["path"], "docs/hello.txt");
    assert_eq!(entries[1]["is_dir"], false);
    assert_eq!(entries[1]["size_bytes"], 16);

    // 2. Entry inline vs download
    let r = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/nodes/{zip_id}/archive/entry?path=docs/hello.txt&download=false"
            ))
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(r
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("inline;"));
    let body = r.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"hello inside zip");

    // 3. Active MIME types (HTML, SVG) must never be served inline with active Content-Type
    for active_path in ["docs/page.html", "docs/icon.svg"] {
        let r = app
            .clone()
            .oneshot(
                Request::get(format!(
                    "/api/v1/nodes/{zip_id}/archive/entry?path={active_path}&download=false"
                ))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(
            r.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/octet-stream"
        );
        assert!(r
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("attachment;"));
    }

    // 4. Path traversal in query parameter -> 400
    for bad_path in ["../evil.txt", "docs/../../evil.txt", "/etc/passwd", "..\\evil.txt"] {
        let r = app
            .clone()
            .oneshot(
                Request::get(format!(
                    "/api/v1/nodes/{zip_id}/archive/entry?path={bad_path}"
                ))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r.status(),
            StatusCode::BAD_REQUEST,
            "expected 400 for {bad_path}"
        );
    }

    // 5. Malicious ZIP containing `../evil.txt` -> rejected on list & extract
    let evil_zip = build_zip(&[("../evil.txt", Some(b"pwned"))]);
    let evil_id = upload_file(
        &app,
        &cookie,
        "evil.zip",
        "application/zip",
        None,
        evil_zip,
    )
    .await;

    let r = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{evil_id}/archive/list"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);

    let r = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/nodes/{evil_id}/archive/extract"))
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn archive_extract_tree_and_quota_guard() {
    let (app, _state, _dir) = setup_test_app().await;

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

    // Create target folder
    let folder_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/nodes/folder")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"name": "Extracted"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(folder_resp.status(), StatusCode::CREATED);
    let folder_id = body_json(folder_resp).await["id"].as_i64().unwrap();

    let zip_bytes = build_zip(&[
        ("sub/a.txt", Some(&vec![b'a'; 100])),
        ("sub/b.txt", Some(&vec![b'b'; 200])),
    ]);
    let zip_id = upload_file(
        &app,
        &admin_cookie,
        "archive.zip",
        "application/zip",
        None,
        zip_bytes,
    )
    .await;

    // Extract into Extracted folder
    let ext_resp = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/nodes/{zip_id}/archive/extract"))
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"target_parent_id": folder_id}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ext_resp.status(), StatusCode::OK);
    let ext_json = body_json(ext_resp).await;
    assert_eq!(ext_json["extracted_files"], 2);
    assert_eq!(ext_json["created_folders"], 1);
    assert_eq!(ext_json["total_bytes"], 300);
    assert_eq!(ext_json["target_parent_id"], folder_id);

    // Verify tree structure
    let children_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{folder_id}/children"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let children = body_json(children_resp).await;
    let sub_id = children["items"][0]["id"].as_i64().unwrap();
    assert_eq!(children["items"][0]["name"], "sub");

    let sub_children = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/{sub_id}/children"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let sub_items = body_json(sub_children).await["items"].as_array().unwrap().clone();
    assert_eq!(sub_items.len(), 2);
    assert_eq!(sub_items[0]["name"], "a.txt");
    assert_eq!(sub_items[1]["name"], "b.txt");

    // Quota guard test: create user with tight quota (500 bytes)
    let small_zip = build_zip(&[("big.bin", Some(&vec![b'x'; 400]))]);
    let small_zip_len = small_zip.len() as i64;
    let quota_bytes = small_zip_len + 100; // enough for zip, NOT enough for 400-byte extracted file

    app.clone()
        .oneshot(
            Request::post("/api/v1/admin/users")
                .header(header::COOKIE, &admin_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "tightuser",
                        "password": "tight-password-123",
                        "role": "user",
                        "quota_bytes": quota_bytes
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    let login_tight = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username": "tightuser", "password": "tight-password-123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let tight_cookie = extract_session_cookie(&login_tight);

    let tight_zip_id = upload_file(
        &app,
        &tight_cookie,
        "tight.zip",
        "application/zip",
        None,
        small_zip,
    )
    .await;

    let fail_ext = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/nodes/{tight_zip_id}/archive/extract"))
                .header(header::COOKIE, &tight_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fail_ext.status(), StatusCode::INSUFFICIENT_STORAGE);

    // Verify used_bytes was NOT corrupted
    let storage_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/me/storage")
                .header(header::COOKIE, &tight_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let storage_json = body_json(storage_resp).await;
    assert_eq!(storage_json["used_bytes"], small_zip_len);
}
