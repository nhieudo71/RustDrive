//! Resumable tus 1.0 uploads, HTTP Range/ETag downloads, streaming ZIP, and lazy WebP thumbnails (Tasks 2.5, 2.6, 2.8).

use std::path::PathBuf;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Duration as ChronoDuration, SecondsFormat, Utc};
use rustdrive_core::tus::{parse_tus_metadata, MAX_TUS_CHUNK_BYTES, TUS_VERSION};
use rustdrive_core::{validate_node_name, AppError, DownloadZipRequest, NodeKind};
use rustdrive_db::{nodes, uploads};
use rustdrive_storage::{
    open_blob_stream, parse_byte_range, stream_zip_entries, StorageError, ZipEntrySource,
};
use rustdrive_thumbs::ThumbnailSize;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::ApiError;
use crate::middleware::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct DownloadContentQuery {
    #[serde(default)]
    pub download: bool,
}

#[derive(Debug, Deserialize)]
pub struct ThumbQuery {
    #[serde(default = "default_thumb_size")]
    pub size: u32,
}

const fn default_thumb_size() -> u32 {
    256
}

fn require_tus_resumable(headers: &HeaderMap) -> Result<(), AppError> {
    let val = headers
        .get("tus-resumable")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);
    if val != Some(TUS_VERSION) {
        return Err(AppError::precondition_failed(
            "UNSUPPORTED_TUS_VERSION",
            "Tus-Resumable: 1.0.0 header is required",
        ));
    }
    Ok(())
}

fn parse_u64_header(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

pub(crate) fn sanitize_header_filename(name: &str) -> String {
    name.replace(['"', '\r', '\n', '\\'], "_")
}

pub(crate) fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    let Some(val) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    val.split(',')
        .map(str::trim)
        .any(|candidate| candidate == "*" || candidate == etag)
}

pub async fn create_upload(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    require_tus_resumable(&headers)?;

    let total_length = parse_u64_header(&headers, "upload-length").ok_or_else(|| {
        AppError::bad_request(
            "INVALID_UPLOAD_LENGTH",
            "Missing or invalid Upload-Length header",
        )
    })?;
    let total_size_i64 = i64::try_from(total_length).map_err(|_| {
        AppError::bad_request(
            "INVALID_UPLOAD_LENGTH",
            "Upload-Length exceeds maximum supported size",
        )
    })?;

    let metadata = match headers.get("upload-metadata").and_then(|v| v.to_str().ok()) {
        Some(raw) => parse_tus_metadata(raw)?,
        None => Default::default(),
    };

    let filename = metadata
        .get("filename")
        .cloned()
        .unwrap_or_else(|| "upload.bin".to_string());
    validate_node_name(&filename)?;

    let parent_id = match metadata.get("parent_id") {
        Some(raw) if !raw.trim().is_empty() => Some(raw.trim().parse::<i64>().map_err(|_| {
            AppError::bad_request("INVALID_PARENT_ID", "Invalid parent_id in Upload-Metadata")
        })?),
        _ => None,
    };

    let mime = metadata
        .get("mime")
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| {
            mime_guess::from_path(&filename)
                .first_or_octet_stream()
                .essence_str()
                .to_string()
        });

    let upload_id = Uuid::new_v4().to_string();
    let part_path = state.storage.part_path(&upload_id);
    let expires_at =
        (Utc::now() + ChronoDuration::hours(24)).to_rfc3339_opts(SecondsFormat::Secs, true);

    let session = uploads::create_upload(
        &state.db,
        &upload_id,
        auth.user.id,
        parent_id,
        &filename,
        &mime,
        total_size_i64,
        &part_path.to_string_lossy(),
        &expires_at,
    )
    .await?;

    if let Err(err) = state.storage.create_part_file(&session.id).await {
        let _ = uploads::delete_upload(&state.db, &session.id, auth.user.id).await;
        return Err(err.into());
    }

    let mut resp = StatusCode::CREATED.into_response();
    let h = resp.headers_mut();
    if let Ok(hv) = HeaderValue::from_str(&format!("/api/v1/uploads/{}", session.id)) {
        h.insert(header::LOCATION, hv);
    }
    h.insert("Tus-Resumable", HeaderValue::from_static(TUS_VERSION));
    h.insert("Upload-Offset", HeaderValue::from_static("0"));
    if let Ok(hv) = HeaderValue::from_str(&MAX_TUS_CHUNK_BYTES.to_string()) {
        h.insert("Tus-Max-Size", hv);
    }
    h.insert(
        "Tus-Extension",
        HeaderValue::from_static("creation,termination"),
    );
    Ok(resp)
}

pub async fn get_upload_offset(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    require_tus_resumable(&headers)?;

    let session = uploads::get_upload(&state.db, &id, auth.user.id)
        .await?
        .ok_or_else(|| AppError::not_found("UPLOAD_NOT_FOUND", "Upload session not found"))?;

    let mut resp = StatusCode::OK.into_response();
    let h = resp.headers_mut();
    h.insert("Tus-Resumable", HeaderValue::from_static(TUS_VERSION));
    if let Ok(hv) = HeaderValue::from_str(&session.received_bytes.to_string()) {
        h.insert("Upload-Offset", hv);
    }
    if let Ok(hv) = HeaderValue::from_str(&session.total_size.to_string()) {
        h.insert("Upload-Length", hv);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(resp)
}

pub async fn patch_upload_chunk(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<impl IntoResponse, ApiError> {
    require_tus_resumable(&headers)?;

    let req_offset = parse_u64_header(&headers, "upload-offset").ok_or_else(|| {
        AppError::bad_request(
            "INVALID_UPLOAD_OFFSET",
            "Missing or invalid Upload-Offset header",
        )
    })?;
    let declared_len = parse_u64_header(&headers, "content-length");

    let lock = state.acquire_upload_lock(&id);
    let _guard = lock.lock().await;

    let session = uploads::get_upload(&state.db, &id, auth.user.id)
        .await?
        .ok_or_else(|| AppError::not_found("UPLOAD_NOT_FOUND", "Upload session not found"))?;

    let part_path = PathBuf::from(&session.temp_path);
    let expected_offset = session.received_bytes.max(0) as u64;
    let total_size = session.total_size.max(0) as u64;

    let new_offset = match state
        .storage
        .append_chunk_stream(
            &part_path,
            req_offset,
            expected_offset,
            total_size,
            declared_len,
            body.into_data_stream(),
        )
        .await
    {
        Ok(off) => off,
        Err(StorageError::StreamInterrupted {
            persisted_offset,
            reason,
        }) => {
            let _ = uploads::update_upload_offset(&state.db, &id, persisted_offset as i64).await;
            return Err(StorageError::StreamInterrupted {
                persisted_offset,
                reason,
            }
            .into());
        }
        Err(err) => return Err(err.into()),
    };

    uploads::update_upload_offset(&state.db, &id, new_offset as i64).await?;

    let mut finalized_node_id: Option<i64> = None;
    let mut finalized_sha256: Option<String> = None;

    if new_offset == total_size {
        let blob_uuid = Uuid::new_v4().to_string();
        let (_, sha256, written_bytes) = state
            .storage
            .finalize_part_to_blob(&part_path, &blob_uuid)
            .await?;

        let backup_link = auth.device_id.zip(
            headers
                .get("x-backup-media-id")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        );

        match uploads::finalize_upload_tx(
            &state.db,
            &id,
            auth.user.id,
            session.parent_id,
            &session.filename,
            &session.mime,
            written_bytes as i64,
            &blob_uuid,
            &sha256,
            backup_link,
        )
        .await
        {
            Ok((node, _blob)) => {
                finalized_node_id = Some(node.id);
                finalized_sha256 = Some(sha256);
                state.remove_upload_lock(&id);
            }
            Err(err) => {
                // Clean up orphaned blob file if DB commit fails (e.g. quota or conflict).
                let _ = state.storage.delete_blob(&blob_uuid).await;
                return Err(err.into());
            }
        }
    }

    let mut resp = StatusCode::NO_CONTENT.into_response();
    let h = resp.headers_mut();
    h.insert("Tus-Resumable", HeaderValue::from_static(TUS_VERSION));
    if let Ok(hv) = HeaderValue::from_str(&new_offset.to_string()) {
        h.insert("Upload-Offset", hv);
    }
    if let Some(nid) = finalized_node_id {
        if let Ok(hv) = HeaderValue::from_str(&nid.to_string()) {
            h.insert("X-Node-Id", hv);
        }
    }
    if let Some(sha) = finalized_sha256 {
        if let Ok(hv) = HeaderValue::from_str(&sha) {
            h.insert("X-Blob-Sha256", hv);
        }
    }
    Ok(resp)
}

pub async fn delete_upload(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    require_tus_resumable(&headers)?;
    let Some(_session) = uploads::delete_upload(&state.db, &id, auth.user.id).await? else {
        return Err(AppError::not_found("UPLOAD_NOT_FOUND", "Upload session not found").into());
    };
    state.storage.delete_part_file(&id).await?;
    state.remove_upload_lock(&id);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn download_node_content(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<DownloadContentQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Some((node, maybe_blob)) =
        nodes::get_node_with_blob_for_owner(&state.db, id, auth.user.id).await?
    else {
        return Err(AppError::not_found("NODE_NOT_FOUND", "Node not found").into());
    };

    if node.trashed_at.is_some() {
        return Err(AppError::not_found("NODE_TRASHED", "File is in trash").into());
    }
    if node.kind != NodeKind::File {
        return Err(AppError::bad_request(
            "NOT_A_FILE",
            "Use POST /api/v1/download/zip to download folders",
        )
        .into());
    }

    let blob = maybe_blob
        .ok_or_else(|| AppError::not_found("BLOB_MISSING", "File blob metadata missing"))?;
    let blob_path = state.storage.blob_path(&blob.uuid);
    let mime = node.mime.as_deref().unwrap_or("application/octet-stream");

    stream_file_response(
        &blob_path,
        &blob.sha256,
        &node.name,
        mime,
        q.download,
        &headers,
    )
    .await
}

pub(crate) fn is_scriptable_or_sniffable_mime(mime: &str) -> bool {
    let base = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(
        base.as_str(),
        "" | "text/html"
            | "application/xhtml+xml"
            | "image/svg+xml"
            | "application/xml"
            | "text/xml"
            | "application/javascript"
            | "text/javascript"
            | "application/ecmascript"
            | "application/octet-stream"
    )
}

pub(crate) async fn stream_file_response(
    blob_path: &std::path::Path,
    sha256: &str,
    filename: &str,
    mime: &str,
    as_attachment: bool,
    headers: &HeaderMap,
) -> Result<Response, ApiError> {
    let etag = format!("\"{sha256}\"");
    if etag_matches(headers, &etag) {
        let mut resp = StatusCode::NOT_MODIFIED.into_response();
        let h = resp.headers_mut();
        if let Ok(hv) = HeaderValue::from_str(&etag) {
            h.insert(header::ETAG, hv);
        }
        h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        return Ok(resp);
    }

    let meta = tokio::fs::metadata(blob_path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::not_found("BLOB_NOT_FOUND", "Blob missing from storage")
        } else {
            AppError::Internal(format!("stat blob: {e}"))
        }
    })?;
    let total_size = meta.len();

    let force_attachment = as_attachment || is_scriptable_or_sniffable_mime(mime);
    let disposition_kind = if force_attachment {
        "attachment"
    } else {
        "inline"
    };
    let disp_val = format!(
        "{disposition_kind}; filename=\"{}\"",
        sanitize_header_filename(filename)
    );

    if let Some(range_hdr) = headers.get(header::RANGE) {
        let range_str = range_hdr
            .to_str()
            .map_err(|_| AppError::RangeNotSatisfiable { total_size })?;
        let (start, end) = parse_byte_range(range_str, total_size)
            .map_err(|_| AppError::RangeNotSatisfiable { total_size })?;
        let len = end - start + 1;
        let (_, stream) = open_blob_stream(blob_path, Some((start, end))).await?;

        let mut resp = Response::new(Body::from_stream(stream));
        *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
        let h = resp.headers_mut();
        h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("sandbox"),
        );
        if let Ok(hv) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total_size}")) {
            h.insert(header::CONTENT_RANGE, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(&len.to_string()) {
            h.insert(header::CONTENT_LENGTH, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(&etag) {
            h.insert(header::ETAG, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(mime) {
            h.insert(header::CONTENT_TYPE, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(&disp_val) {
            h.insert(header::CONTENT_DISPOSITION, hv);
        }
        Ok(resp)
    } else {
        let (_, stream) = open_blob_stream(blob_path, None).await?;
        let mut resp = Response::new(Body::from_stream(stream));
        *resp.status_mut() = StatusCode::OK;
        let h = resp.headers_mut();
        h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("sandbox"),
        );
        if let Ok(hv) = HeaderValue::from_str(&total_size.to_string()) {
            h.insert(header::CONTENT_LENGTH, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(&etag) {
            h.insert(header::ETAG, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(mime) {
            h.insert(header::CONTENT_TYPE, hv);
        }
        if let Ok(hv) = HeaderValue::from_str(&disp_val) {
            h.insert(header::CONTENT_DISPOSITION, hv);
        }
        Ok(resp)
    }
}

pub async fn download_zip(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<DownloadZipRequest>,
) -> Result<Response, ApiError> {
    let entries_meta = nodes::collect_zip_entries(&state.db, auth.user.id, &req.node_ids).await?;
    let sources: Vec<ZipEntrySource> = entries_meta
        .into_iter()
        .map(|m| ZipEntrySource {
            archive_path: m.archive_path,
            disk_path: state.storage.blob_path(&m.blob_uuid),
            size_bytes: m.size_bytes.max(0) as u64,
        })
        .collect();

    let zip_name = req
        .filename
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(sanitize_header_filename)
        .unwrap_or_else(|| "rustdrive-download.zip".to_string());

    let stream = stream_zip_entries(sources);
    let mut resp = Response::new(Body::from_stream(stream));
    *resp.status_mut() = StatusCode::OK;
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    if let Ok(hv) = HeaderValue::from_str(&format!("attachment; filename=\"{zip_name}\"")) {
        h.insert(header::CONTENT_DISPOSITION, hv);
    }
    Ok(resp)
}

pub async fn get_node_thumbnail(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<ThumbQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let size = ThumbnailSize::from_edge_px(q.size).ok_or_else(|| {
        AppError::bad_request("INVALID_THUMB_SIZE", "Thumbnail size must be 256 or 512")
    })?;

    let Some((node, maybe_blob)) =
        nodes::get_node_with_blob_for_owner(&state.db, id, auth.user.id).await?
    else {
        return Err(AppError::not_found("NODE_NOT_FOUND", "Node not found").into());
    };
    if node.trashed_at.is_some() || node.kind != NodeKind::File {
        return Err(AppError::not_found("NODE_NOT_FOUND", "File not found").into());
    }
    let blob =
        maybe_blob.ok_or_else(|| AppError::not_found("BLOB_MISSING", "File blob missing"))?;
    let mime = node.mime.as_deref().unwrap_or("application/octet-stream");

    let etag = format!("\"{}:{}\"", blob.sha256, size.max_edge_px());
    if etag_matches(&headers, &etag) {
        let mut resp = StatusCode::NOT_MODIFIED.into_response();
        if let Ok(hv) = HeaderValue::from_str(&etag) {
            resp.headers_mut().insert(header::ETAG, hv);
        }
        return Ok(resp);
    }

    let blob_path = state.storage.blob_path(&blob.uuid);
    let webp = state
        .thumbs
        .get_or_generate(&blob.uuid, blob_path, mime, size)
        .await?;

    let mut resp = Response::new(Body::from(webp));
    *resp.status_mut() = StatusCode::OK;
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/webp"));
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        h.insert(header::ETAG, hv);
    }
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );
    Ok(resp)
}
