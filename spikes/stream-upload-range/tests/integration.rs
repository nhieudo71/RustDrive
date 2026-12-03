use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::Router;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::http::{Method, Request, Response, StatusCode};
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use rustdrive_spike_upload::{build_router, hex_lower, AppState, DEFAULT_MAX_CHUNK_BYTES};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tower::ServiceExt;

struct TempDirs {
    root: PathBuf,
    tmp: PathBuf,
    blobs: PathBuf,
}

impl TempDirs {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "rustdrive_spike_{prefix}_{}_{}",
            std::process::id(),
            nanos
        ));
        let tmp = root.join("tmp");
        let blobs = root.join("blobs");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::create_dir_all(&blobs).unwrap();
        Self { root, tmp, blobs }
    }
}

impl Drop for TempDirs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Connect an in-memory bidirectional HTTP/1.1 stream (`tokio::io::duplex`) to the Axum router.
/// Exercises real HTTP/1.1 wire framing, streaming bodies, and abrupt disconnect without OS sockets.
fn connect_duplex(app: &Router) -> DuplexStream {
    let (client_io, server_io) = tokio::io::duplex(64 * 1024);
    let app_clone = app.clone();
    tokio::spawn(async move {
        let svc = service_fn(move |req: Request<Incoming>| {
            let app = app_clone.clone();
            async move { app.oneshot(req.map(Body::new)).await }
        });
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(TokioIo::new(server_io), svc)
            .await;
    });
    client_io
}

async fn send_req(app: &Router, req: Request<Full<Bytes>>) -> Response<Incoming> {
    let stream = connect_duplex(app);
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(async move {
        let _ = conn.await;
    });
    sender.send_request(req).await.unwrap()
}

fn make_pattern_data(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 17) % 251) as u8).collect()
}

#[tokio::test]
async fn test_health_endpoint() {
    let dirs = TempDirs::new("health");
    let app = build_router(AppState::new(&dirs.tmp, &dirs.blobs));

    let req = Request::builder()
        .method(Method::GET)
        .uri("/health")
        .header("Host", "localhost")
        .body(Full::new(Bytes::new()))
        .unwrap();
    let resp = send_req(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"ok");
}

#[tokio::test]
async fn test_resumable_upload_3_chunks_and_cleanup() {
    let dirs = TempDirs::new("resume3");
    let app = build_router(AppState::new(&dirs.tmp, &dirs.blobs));

    let payload = make_pattern_data(300_000);
    let expected_sha256 = hex_lower(&Sha256::digest(&payload));

    // 1. POST /uploads
    let create_req = Request::builder()
        .method(Method::POST)
        .uri("/uploads")
        .header("Host", "localhost")
        .header("Upload-Length", payload.len().to_string())
        .header("Upload-Metadata", "filename dGVzdC5iaW4=")
        .body(Full::new(Bytes::new()))
        .unwrap();
    let create_resp = send_req(&app, create_req).await;
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    assert_eq!(
        create_resp.headers().get("Tus-Resumable").unwrap(),
        "1.0.0"
    );
    let location = create_resp
        .headers()
        .get("Location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(location.starts_with("/uploads/"));
    let upload_id = location.trim_start_matches("/uploads/").to_string();

    // 2. PATCH chunk 1 (0..100_000)
    let p1 = Request::builder()
        .method(Method::PATCH)
        .uri(&location)
        .header("Host", "localhost")
        .header("Upload-Offset", "0")
        .header("Content-Type", "application/offset+octet-stream")
        .body(Full::new(Bytes::copy_from_slice(&payload[..100_000])))
        .unwrap();
    let r1 = send_req(&app, p1).await;
    assert_eq!(r1.status(), StatusCode::NO_CONTENT);
    assert_eq!(r1.headers().get("Upload-Offset").unwrap(), "100000");

    // 3. Simulated disconnect -> check HEAD offset mid-way
    let head_req = Request::builder()
        .method(Method::HEAD)
        .uri(&location)
        .header("Host", "localhost")
        .body(Full::new(Bytes::new()))
        .unwrap();
    let head_resp = send_req(&app, head_req).await;
    assert_eq!(head_resp.status(), StatusCode::OK);
    assert_eq!(head_resp.headers().get("Upload-Offset").unwrap(), "100000");
    assert_eq!(head_resp.headers().get("Upload-Length").unwrap(), "300000");
    assert_eq!(
        head_resp.headers().get("Tus-Resumable").unwrap(),
        "1.0.0"
    );
    assert_eq!(
        head_resp.headers().get("Cache-Control").unwrap(),
        "no-store"
    );

    // 4. PATCH chunk 2 (100_000..220_000)
    let p2 = Request::builder()
        .method(Method::PATCH)
        .uri(&location)
        .header("Host", "localhost")
        .header("Upload-Offset", "100000")
        .header("Content-Type", "application/offset+octet-stream")
        .body(Full::new(Bytes::copy_from_slice(&payload[100_000..220_000])))
        .unwrap();
    let r2 = send_req(&app, p2).await;
    assert_eq!(r2.status(), StatusCode::NO_CONTENT);
    assert_eq!(r2.headers().get("Upload-Offset").unwrap(), "220000");

    // 5. PATCH chunk 3 (220_000..300_000) -> finalizes blob
    let p3 = Request::builder()
        .method(Method::PATCH)
        .uri(&location)
        .header("Host", "localhost")
        .header("Upload-Offset", "220000")
        .header("Content-Type", "application/offset+octet-stream")
        .body(Full::new(Bytes::copy_from_slice(&payload[220_000..])))
        .unwrap();
    let r3 = send_req(&app, p3).await;
    assert_eq!(r3.status(), StatusCode::NO_CONTENT);
    assert_eq!(r3.headers().get("Upload-Offset").unwrap(), "300000");
    assert_eq!(
        r3.headers()
            .get("X-Blob-Sha256")
            .unwrap()
            .to_str()
            .unwrap(),
        expected_sha256
    );

    // Verify blob in blobs/ and cleanup of tmp/
    let blob_path = dirs.blobs.join(&upload_id);
    let tmp_path = dirs.tmp.join(format!("{upload_id}.part"));
    assert!(blob_path.exists(), "final blob must exist in blobs/");
    assert!(!tmp_path.exists(), "tmp part file must be cleaned up");

    let stored = std::fs::read(&blob_path).unwrap();
    assert_eq!(stored, payload);
    assert_eq!(hex_lower(&Sha256::digest(&stored)), expected_sha256);
}

#[tokio::test]
async fn test_mid_patch_disconnect_preserves_offset_and_resumes() {
    let dirs = TempDirs::new("streamdrop");
    let app = build_router(AppState::new(&dirs.tmp, &dirs.blobs));

    let payload = make_pattern_data(200_000);
    let expected_sha256 = hex_lower(&Sha256::digest(&payload));

    let create_req = Request::builder()
        .method(Method::POST)
        .uri("/uploads")
        .header("Host", "localhost")
        .header("Upload-Length", payload.len().to_string())
        .body(Full::new(Bytes::new()))
        .unwrap();
    let create_resp = send_req(&app, create_req).await;
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    let location = create_resp
        .headers()
        .get("Location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let upload_id = location.trim_start_matches("/uploads/").to_string();

    // Send raw partial PATCH (claim 100_000 bytes, send 70_000 bytes, drop connection)
    {
        let mut io = connect_duplex(&app);
        let header = format!(
            "PATCH {location} HTTP/1.1\r\nHost: localhost\r\nUpload-Offset: 0\r\nContent-Length: 100000\r\nConnection: close\r\n\r\n"
        );
        io.write_all(header.as_bytes()).await.unwrap();
        io.write_all(&payload[..70_000]).await.unwrap();
        io.flush().await.unwrap();
        drop(io);
    }

    // Wait briefly for server task to observe EOF and flush partial write
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let head_req = Request::builder()
        .method(Method::HEAD)
        .uri(&location)
        .header("Host", "localhost")
        .body(Full::new(Bytes::new()))
        .unwrap();
    let head_resp = send_req(&app, head_req).await;
    assert_eq!(head_resp.status(), StatusCode::OK);
    let resumed_offset: usize = head_resp
        .headers()
        .get("Upload-Offset")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(resumed_offset, 70_000);

    // Resume the rest in one PATCH
    let p_rest = Request::builder()
        .method(Method::PATCH)
        .uri(&location)
        .header("Host", "localhost")
        .header("Upload-Offset", resumed_offset.to_string())
        .body(Full::new(Bytes::copy_from_slice(&payload[resumed_offset..])))
        .unwrap();
    let r_rest = send_req(&app, p_rest).await;
    assert_eq!(r_rest.status(), StatusCode::NO_CONTENT);
    assert_eq!(r_rest.headers().get("Upload-Offset").unwrap(), "200000");

    let stored = std::fs::read(dirs.blobs.join(&upload_id)).unwrap();
    assert_eq!(hex_lower(&Sha256::digest(&stored)), expected_sha256);
}

#[tokio::test]
async fn test_reject_oversized_chunk_413_and_offset_conflict_409() {
    let dirs = TempDirs::new("limits");
    let app = build_router(AppState::new(&dirs.tmp, &dirs.blobs));

    // Create 100 MiB upload session
    let total_len: u64 = 100 * 1024 * 1024;
    let create_req = Request::builder()
        .method(Method::POST)
        .uri("/uploads")
        .header("Host", "localhost")
        .header("Upload-Length", total_len.to_string())
        .body(Full::new(Bytes::new()))
        .unwrap();
    let create_resp = send_req(&app, create_req).await;
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    let location = create_resp
        .headers()
        .get("Location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // 1. Over 50 MiB Content-Length -> 413 Payload Too Large
    {
        let over_limit = DEFAULT_MAX_CHUNK_BYTES + 1;
        let mut io = connect_duplex(&app);
        let req = format!(
            "PATCH {location} HTTP/1.1\r\nHost: localhost\r\nUpload-Offset: 0\r\nContent-Length: {over_limit}\r\nConnection: close\r\n\r\n"
        );
        io.write_all(req.as_bytes()).await.unwrap();
        io.flush().await.unwrap();

        let mut resp_buf = Vec::new();
        io.read_to_end(&mut resp_buf).await.unwrap();
        let resp_str = String::from_utf8_lossy(&resp_buf);
        assert!(
            resp_str.starts_with("HTTP/1.1 413 "),
            "expected 413, got: {resp_str}"
        );
    }

    // 2. Mismatched Upload-Offset -> 409 Conflict
    let bad_offset_req = Request::builder()
        .method(Method::PATCH)
        .uri(&location)
        .header("Host", "localhost")
        .header("Upload-Offset", "1234")
        .body(Full::new(Bytes::from_static(b"hello")))
        .unwrap();
    let bad_offset_resp = send_req(&app, bad_offset_req).await;
    assert_eq!(bad_offset_resp.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_range_download_slices_and_416() {
    let dirs = TempDirs::new("range");
    let app = build_router(AppState::new(&dirs.tmp, &dirs.blobs));

    let payload = make_pattern_data(4096);
    let create_req = Request::builder()
        .method(Method::POST)
        .uri("/uploads")
        .header("Host", "localhost")
        .header("Upload-Length", payload.len().to_string())
        .body(Full::new(Bytes::new()))
        .unwrap();
    let create_resp = send_req(&app, create_req).await;
    let location = create_resp
        .headers()
        .get("Location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let blob_id = location.trim_start_matches("/uploads/").to_string();

    let patch_req = Request::builder()
        .method(Method::PATCH)
        .uri(&location)
        .header("Host", "localhost")
        .header("Upload-Offset", "0")
        .body(Full::new(Bytes::copy_from_slice(&payload)))
        .unwrap();
    let patch_resp = send_req(&app, patch_req).await;
    assert_eq!(patch_resp.status(), StatusCode::NO_CONTENT);

    // 1. bytes=0-1023
    let r1 = send_req(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri(format!("/blobs/{blob_id}"))
            .header("Host", "localhost")
            .header("Range", "bytes=0-1023")
            .body(Full::new(Bytes::new()))
            .unwrap(),
    )
    .await;
    assert_eq!(r1.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(r1.headers().get("Accept-Ranges").unwrap(), "bytes");
    assert_eq!(
        r1.headers().get("Content-Range").unwrap(),
        "bytes 0-1023/4096"
    );
    assert_eq!(r1.headers().get("Content-Length").unwrap(), "1024");
    let b1 = r1.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&b1[..], &payload[0..=1023]);

    // 2. bytes=1024-2047
    let r2 = send_req(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri(format!("/blobs/{blob_id}"))
            .header("Host", "localhost")
            .header("Range", "bytes=1024-2047")
            .body(Full::new(Bytes::new()))
            .unwrap(),
    )
    .await;
    assert_eq!(r2.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        r2.headers().get("Content-Range").unwrap(),
        "bytes 1024-2047/4096"
    );
    assert_eq!(r2.headers().get("Content-Length").unwrap(), "1024");
    let b2 = r2.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&b2[..], &payload[1024..=2047]);

    // 3. Open-ended range bytes=500-
    let r3 = send_req(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri(format!("/blobs/{blob_id}"))
            .header("Host", "localhost")
            .header("Range", "bytes=500-")
            .body(Full::new(Bytes::new()))
            .unwrap(),
    )
    .await;
    assert_eq!(r3.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        r3.headers().get("Content-Range").unwrap(),
        "bytes 500-4095/4096"
    );
    assert_eq!(r3.headers().get("Content-Length").unwrap(), "3596");
    let b3 = r3.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&b3[..], &payload[500..]);

    // 4. Suffix range bytes=-256
    let r4 = send_req(
        &app,
        Request::builder()
            .method(Method::GET)
            .uri(format!("/blobs/{blob_id}"))
            .header("Host", "localhost")
            .header("Range", "bytes=-256")
            .body(Full::new(Bytes::new()))
            .unwrap(),
    )
    .await;
    assert_eq!(r4.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        r4.headers().get("Content-Range").unwrap(),
        "bytes 3840-4095/4096"
    );
    let b4 = r4.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&b4[..], &payload[4096 - 256..]);

    // 5. Invalid ranges -> 416
    for bad in ["bytes=4096-", "bytes=200-100", "bytes=invalid"] {
        let r_bad = send_req(
            &app,
            Request::builder()
                .method(Method::GET)
                .uri(format!("/blobs/{blob_id}"))
                .header("Host", "localhost")
                .header("Range", bad)
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await;
        assert_eq!(
            r_bad.status(),
            StatusCode::RANGE_NOT_SATISFIABLE,
            "failed for range {bad}"
        );
        assert_eq!(
            r_bad.headers().get("Content-Range").unwrap(),
            "bytes */4096"
        );
    }
}
