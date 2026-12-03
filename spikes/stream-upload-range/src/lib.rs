use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, head, post};
use axum::Router;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufWriter};
use tokio::sync::{Mutex, RwLock};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

pub const STREAM_BUFFER_BYTES: usize = 64 * 1024;
pub const DEFAULT_MAX_CHUNK_BYTES: u64 = 50 * 1024 * 1024;
pub const TUS_VERSION: &str = "1.0.0";

#[derive(Clone)]
pub struct AppState {
    pub tmp_dir: PathBuf,
    pub blobs_dir: PathBuf,
    pub max_chunk_bytes: u64,
    uploads: Arc<RwLock<HashMap<String, Arc<Mutex<UploadSession>>>>>,
}

struct UploadSession {
    id: String,
    total_length: u64,
    offset: u64,
    #[allow(dead_code)]
    metadata: Option<String>,
    tmp_path: PathBuf,
    hasher: Sha256,
    completed: bool,
    sha256_hex: Option<String>,
}

impl AppState {
    pub fn new(tmp_dir: impl Into<PathBuf>, blobs_dir: impl Into<PathBuf>) -> Self {
        Self::with_max_chunk(tmp_dir, blobs_dir, DEFAULT_MAX_CHUNK_BYTES)
    }

    pub fn with_max_chunk(
        tmp_dir: impl Into<PathBuf>,
        blobs_dir: impl Into<PathBuf>,
        max_chunk_bytes: u64,
    ) -> Self {
        Self {
            tmp_dir: tmp_dir.into(),
            blobs_dir: blobs_dir.into(),
            max_chunk_bytes,
            uploads: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/uploads", post(create_upload_handler))
        .route(
            "/uploads/{id}",
            head(head_upload_handler).patch(patch_upload_handler),
        )
        .route("/blobs/{id}", get(get_blob_handler))
        .layer(DefaultBodyLimit::disable())
        .with_state(state)
}

async fn health_handler() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn create_upload_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, &'static str)> {
    let total_length = parse_u64_header(&headers, "upload-length")
        .ok_or((StatusCode::BAD_REQUEST, "missing or invalid Upload-Length"))?;

    let metadata = headers
        .get("upload-metadata")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    fs::create_dir_all(&state.tmp_dir)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "failed to create tmp dir"))?;
    fs::create_dir_all(&state.blobs_dir).await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "failed to create blobs dir",
        )
    })?;

    let id = Uuid::new_v4().to_string();
    let tmp_path = state.tmp_dir.join(format!("{id}.part"));

    File::create(&tmp_path)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "failed to create tmp file"))?;

    let session = Arc::new(Mutex::new(UploadSession {
        id: id.clone(),
        total_length,
        offset: 0,
        metadata,
        tmp_path,
        hasher: Sha256::new(),
        completed: false,
        sha256_hex: None,
    }));

    state.uploads.write().await.insert(id.clone(), session);

    let mut resp = StatusCode::CREATED.into_response();
    let h = resp.headers_mut();
    h.insert(
        header::LOCATION,
        HeaderValue::from_str(&format!("/uploads/{id}")).unwrap(),
    );
    h.insert("Tus-Resumable", HeaderValue::from_static(TUS_VERSION));
    h.insert("Upload-Offset", HeaderValue::from_static("0"));
    Ok(resp)
}

async fn head_upload_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, (StatusCode, &'static str)> {
    let session_arc = state
        .uploads
        .read()
        .await
        .get(&id)
        .cloned()
        .ok_or((StatusCode::NOT_FOUND, "upload not found"))?;

    let session = session_arc.lock().await;
    let mut resp = StatusCode::OK.into_response();
    let h = resp.headers_mut();
    h.insert(
        "Upload-Offset",
        HeaderValue::from_str(&session.offset.to_string()).unwrap(),
    );
    h.insert(
        "Upload-Length",
        HeaderValue::from_str(&session.total_length.to_string()).unwrap(),
    );
    h.insert("Tus-Resumable", HeaderValue::from_static(TUS_VERSION));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(ref digest) = session.sha256_hex {
        if let Ok(hv) = HeaderValue::from_str(digest) {
            h.insert("X-Blob-Sha256", hv);
        }
    }
    Ok(resp)
}

async fn patch_upload_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, (StatusCode, &'static str)> {
    let req_offset = parse_u64_header(&headers, "upload-offset")
        .ok_or((StatusCode::BAD_REQUEST, "missing or invalid Upload-Offset"))?;

    if let Some(content_len) = parse_u64_header(&headers, "content-length") {
        if content_len > state.max_chunk_bytes {
            return Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                "chunk exceeds 50 MiB limit",
            ));
        }
    }

    let session_arc = state
        .uploads
        .read()
        .await
        .get(&id)
        .cloned()
        .ok_or((StatusCode::NOT_FOUND, "upload not found"))?;

    let mut session = session_arc.lock().await;
    if session.completed {
        return Err((StatusCode::CONFLICT, "upload already completed"));
    }
    if req_offset != session.offset {
        return Err((StatusCode::CONFLICT, "Upload-Offset mismatch"));
    }

    if let Some(content_len) = parse_u64_header(&headers, "content-length") {
        if session.offset.saturating_add(content_len) > session.total_length {
            return Err((StatusCode::CONFLICT, "chunk exceeds Upload-Length"));
        }
    }

    let mut file = OpenOptions::new()
        .write(true)
        .open(&session.tmp_path)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "failed to open tmp file"))?;
    file.seek(SeekFrom::Start(session.offset))
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "failed to seek tmp file"))?;

    let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, file);
    let mut stream = body.into_data_stream();
    let mut chunk_written: u64 = 0;

    while let Some(item) = stream.next().await {
        match item {
            Ok(bytes) => {
                let len = bytes.len() as u64;
                if chunk_written.saturating_add(len) > state.max_chunk_bytes {
                    let _ = writer.flush().await;
                    let _ = writer.get_ref().sync_all().await;
                    session.offset = session.offset.saturating_add(chunk_written);
                    return Err((
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "streamed chunk exceeds 50 MiB limit",
                    ));
                }
                if session
                    .offset
                    .saturating_add(chunk_written)
                    .saturating_add(len)
                    > session.total_length
                {
                    let _ = writer.flush().await;
                    let _ = writer.get_ref().sync_all().await;
                    session.offset = session.offset.saturating_add(chunk_written);
                    return Err((StatusCode::CONFLICT, "upload exceeds Upload-Length"));
                }

                writer
                    .write_all(&bytes)
                    .await
                    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "disk write failed"))?;
                session.hasher.update(&bytes);
                chunk_written = chunk_written.saturating_add(len);
            }
            Err(_) => {
                // Persist partial bytes already written to disk so HEAD + resume stays exact.
                let _ = writer.flush().await;
                let _ = writer.get_ref().sync_all().await;
                session.offset = session.offset.saturating_add(chunk_written);
                return Err((StatusCode::BAD_REQUEST, "request stream interrupted"));
            }
        }
    }

    writer
        .flush()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "disk flush failed"))?;
    writer
        .get_ref()
        .sync_all()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "disk sync failed"))?;
    drop(writer);

    session.offset = session.offset.saturating_add(chunk_written);

    let mut finalized_sha256: Option<String> = None;
    if session.offset == session.total_length {
        let digest = hex_lower(&session.hasher.clone().finalize());
        let blob_path = state.blobs_dir.join(&session.id);
        move_or_copy_streaming(&session.tmp_path, &blob_path)
            .await
            .map_err(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "failed to finalize blob",
                )
            })?;
        session.completed = true;
        session.sha256_hex = Some(digest.clone());
        finalized_sha256 = Some(digest);
    }

    let mut resp = StatusCode::NO_CONTENT.into_response();
    let h = resp.headers_mut();
    h.insert(
        "Upload-Offset",
        HeaderValue::from_str(&session.offset.to_string()).unwrap(),
    );
    h.insert("Tus-Resumable", HeaderValue::from_static(TUS_VERSION));
    if let Some(digest) = finalized_sha256 {
        if let Ok(hv) = HeaderValue::from_str(&digest) {
            h.insert("X-Blob-Sha256", hv);
        }
    }
    Ok(resp)
}

async fn get_blob_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, &'static str)> {
    if !is_safe_id(&id) {
        return Err((StatusCode::BAD_REQUEST, "invalid blob id"));
    }

    let blob_path = state.blobs_dir.join(&id);
    let mut file = File::open(&blob_path)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "blob not found"))?;
    let total_size = file
        .metadata()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "stat failed"))?
        .len();

    if let Some(range_val) = headers.get(header::RANGE) {
        let range_str = range_val
            .to_str()
            .map_err(|_| (StatusCode::RANGE_NOT_SATISFIABLE, "invalid Range header"))?;
        match parse_byte_range(range_str, total_size) {
            Ok((start, end)) => {
                let len = end - start + 1;
                file.seek(SeekFrom::Start(start))
                    .await
                    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "seek failed"))?;
                let limited = file.take(len);
                let stream = ReaderStream::with_capacity(limited, STREAM_BUFFER_BYTES);

                let mut resp = Response::new(Body::from_stream(stream));
                *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
                let h = resp.headers_mut();
                h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                h.insert(
                    header::CONTENT_RANGE,
                    HeaderValue::from_str(&format!("bytes {start}-{end}/{total_size}")).unwrap(),
                );
                h.insert(
                    header::CONTENT_LENGTH,
                    HeaderValue::from_str(&len.to_string()).unwrap(),
                );
                h.insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/octet-stream"),
                );
                Ok(resp)
            }
            Err(()) => {
                let mut resp = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
                let h = resp.headers_mut();
                h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                h.insert(
                    header::CONTENT_RANGE,
                    HeaderValue::from_str(&format!("bytes */{total_size}")).unwrap(),
                );
                Ok(resp)
            }
        }
    } else {
        let stream = ReaderStream::with_capacity(file, STREAM_BUFFER_BYTES);
        let mut resp = Response::new(Body::from_stream(stream));
        *resp.status_mut() = StatusCode::OK;
        let h = resp.headers_mut();
        h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        h.insert(
            header::CONTENT_LENGTH,
            HeaderValue::from_str(&total_size.to_string()).unwrap(),
        );
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        );
        Ok(resp)
    }
}

/// Move `src` to `dst` atomically when on the same filesystem, or fall back to
/// 64 KB buffered streaming copy + sync + rename + unlink across filesystems
/// (e.g., SSD `tmp/` to HDD `blobs/`).
async fn move_or_copy_streaming(src: &Path, dst: &Path) -> std::io::Result<()> {
    match fs::rename(src, dst).await {
        Ok(()) => Ok(()),
        Err(_) => {
            let staging = dst.with_extension("staging");
            let mut reader = File::open(src).await?;
            let writer_file = File::create(&staging).await?;
            let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, writer_file);
            let mut buf = vec![0u8; STREAM_BUFFER_BYTES];

            loop {
                let n = reader.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buf[..n]).await?;
            }
            writer.flush().await?;
            writer.get_ref().sync_all().await?;
            drop(writer);
            drop(reader);

            fs::rename(&staging, dst).await?;
            fs::remove_file(src).await?;
            Ok(())
        }
    }
}

pub fn parse_byte_range(header: &str, total_size: u64) -> Result<(u64, u64), ()> {
    let trimmed = header.trim();
    let spec = trimmed.strip_prefix("bytes=").ok_or(())?;
    if spec.is_empty() || spec.contains(',') {
        return Err(());
    }
    let (start_s, end_s) = spec.split_once('-').ok_or(())?;
    if total_size == 0 {
        return Err(());
    }

    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = total_size.saturating_sub(suffix);
        return Ok((start, total_size - 1));
    }

    let start: u64 = start_s.trim().parse().map_err(|_| ())?;
    if start >= total_size {
        return Err(());
    }

    if end_s.is_empty() {
        return Ok((start, total_size - 1));
    }

    let end: u64 = end_s.trim().parse().map_err(|_| ())?;
    if start > end {
        return Err(());
    }
    Ok((start, end.min(total_size - 1)))
}

fn parse_u64_header(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && !id.contains('/') && !id.contains('\\') && !id.contains("..")
}

pub fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn read_linux_proc_mem() -> Option<(u64, u64)> {
    let content = std::fs::read_to_string("/proc/self/status").ok()?;
    let mut rss_kb = None;
    let mut hwm_kb = None;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss_kb = rest.split_whitespace().next()?.parse::<u64>().ok();
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            hwm_kb = rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    Some((rss_kb?, hwm_kb.unwrap_or(0)))
}
