//! Document spreadsheet preview (`calamine`) and ZIP archive list/entry/extract endpoints.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path as StdPath, PathBuf};

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use calamine::{Data, Ods, Reader, Xls, Xlsb, Xlsx};
use rustdrive_core::{validate_node_name, AppError, Node, NodeKind};
use rustdrive_db::nodes::{self, ExtractedFileInput};
use rustdrive_storage::{sharded_blob_path, STREAM_BUFFER_BYTES};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zip::ZipArchive;

use crate::error::ApiError;
use crate::middleware::AuthUser;
use crate::routes::transfers::{is_scriptable_or_sniffable_mime, sanitize_header_filename};
use crate::state::AppState;

/// Maximum spreadsheet file size allowed for server-side preview (50 MiB).
pub const MAX_SPREADSHEET_PREVIEW_BYTES: u64 = 50 * 1024 * 1024;
/// Maximum rows returned per sheet preview page.
pub const MAX_SHEET_ROWS_LIMIT: usize = 500;
/// Maximum entries allowed when listing a ZIP archive.
pub const MAX_ARCHIVE_LIST_ENTRIES: usize = 5000;
/// Maximum uncompressed size allowed when streaming a single ZIP entry (50 MiB).
pub const MAX_ARCHIVE_ENTRY_BYTES: u64 = 50 * 1024 * 1024;
/// Maximum entries allowed when extracting a ZIP archive.
pub const MAX_EXTRACT_ENTRIES: usize = 2000;
/// Maximum total uncompressed bytes allowed per ZIP extraction (512 MiB).
pub const MAX_EXTRACT_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Deserialize)]
pub struct SheetsPreviewQuery {
    #[serde(default)]
    pub sheet: usize,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_sheet_limit")]
    pub limit: usize,
}

const fn default_sheet_limit() -> usize {
    200
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SheetsPreviewResponse {
    pub sheets: Vec<String>,
    pub active_sheet: usize,
    pub sheet_name: String,
    pub total_rows: usize,
    pub total_cols: usize,
    pub offset: usize,
    pub limit: usize,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ArchiveEntryDto {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub compressed_bytes: u64,
    pub modified_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ArchiveListResponse {
    pub entries: Vec<ArchiveEntryDto>,
}

#[derive(Debug, Deserialize)]
pub struct ArchiveEntryQuery {
    pub path: String,
    #[serde(default)]
    pub download: bool,
}

#[derive(Debug, Deserialize)]
pub struct ExtractArchiveRequest {
    #[serde(default)]
    pub target_parent_id: Option<i64>,
    #[serde(default)]
    pub paths: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExtractArchiveResponse {
    pub extracted_files: usize,
    pub created_folders: usize,
    pub total_bytes: u64,
    pub target_parent_id: Option<i64>,
}

async fn load_owned_active_file(
    state: &AppState,
    node_id: i64,
    user_id: i64,
) -> Result<(Node, PathBuf), AppError> {
    let Some((node, maybe_blob)) =
        nodes::get_node_with_blob_for_owner(&state.db, node_id, user_id).await?
    else {
        return Err(AppError::not_found("NODE_NOT_FOUND", "Node not found"));
    };

    if node.trashed_at.is_some() {
        return Err(AppError::not_found("NODE_TRASHED", "File is in trash"));
    }
    if node.kind != NodeKind::File {
        return Err(AppError::bad_request("NOT_A_FILE", "Node is not a file"));
    }

    let blob = maybe_blob
        .ok_or_else(|| AppError::not_found("BLOB_MISSING", "File blob metadata missing"))?;
    let blob_path = state.storage.blob_path(&blob.uuid);
    if !tokio::fs::try_exists(&blob_path).await.unwrap_or(false) {
        return Err(AppError::not_found(
            "BLOB_NOT_FOUND",
            "Blob missing from storage",
        ));
    }

    Ok((node, blob_path))
}

fn file_extension_lower(name: &str) -> String {
    StdPath::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn ensure_zip_file(node: &Node) -> Result<(), AppError> {
    let ext = file_extension_lower(&node.name);
    let is_zip_mime = node
        .mime
        .as_deref()
        .map(|m| {
            let base = m.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            base == "application/zip" || base == "application/x-zip-compressed"
        })
        .unwrap_or(false);

    if ext != "zip" && !is_zip_mime {
        return Err(AppError::unsupported_media_type(
            "UNSUPPORTED_MEDIA_TYPE",
            "File is not a ZIP archive",
        ));
    }
    Ok(())
}

/// Strictly validates and normalizes a relative archive path against Zip Slip / Path Traversal.
/// Returns `(normalized_path, segments, is_trailing_dir_slash)`.
pub(crate) fn sanitize_archive_path(
    raw: &str,
    allow_trailing_slash: bool,
) -> Result<(String, Vec<String>, bool), AppError> {
    if raw.is_empty() || raw.contains('\0') || raw.chars().any(char::is_control) {
        return Err(AppError::bad_request(
            "INVALID_ARCHIVE_PATH",
            "Archive path contains invalid characters",
        ));
    }

    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(AppError::bad_request(
            "INVALID_ARCHIVE_PATH",
            "Absolute paths are not allowed in archive",
        ));
    }

    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(AppError::bad_request(
            "INVALID_ARCHIVE_PATH",
            "Drive-prefixed paths are not allowed in archive",
        ));
    }

    let has_trailing_slash = normalized.ends_with('/');
    if has_trailing_slash && !allow_trailing_slash {
        return Err(AppError::bad_request(
            "INVALID_ARCHIVE_PATH",
            "Archive entry path must refer to a file",
        ));
    }

    let trimmed = if has_trailing_slash {
        normalized.trim_end_matches('/')
    } else {
        normalized.as_str()
    };

    if trimmed.is_empty() {
        return Err(AppError::bad_request(
            "INVALID_ARCHIVE_PATH",
            "Archive path must not be empty",
        ));
    }

    let mut segments = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(AppError::bad_request(
                "INVALID_ARCHIVE_PATH",
                "Path traversal or empty segment is not allowed in archive path",
            ));
        }
        validate_node_name(seg).map_err(|_| {
            AppError::bad_request("INVALID_ARCHIVE_PATH", format!("Invalid segment '{seg}'"))
        })?;
        segments.push(seg.to_string());
    }

    Ok((segments.join("/"), segments, has_trailing_slash))
}

fn is_symlink_mode(unix_mode: Option<u32>) -> bool {
    unix_mode.is_some_and(|m| (m & 0o170000) == 0o120000)
}

fn check_zip_bomb_metrics(uncompressed: u64, compressed: u64) -> Result<(), AppError> {
    if uncompressed > MAX_EXTRACT_BYTES {
        return Err(AppError::payload_too_large(
            "ZIP_BOMB_DETECTED",
            "Archive entry exceeds maximum allowed uncompressed size",
        ));
    }
    if uncompressed > 10 * 1024 * 1024 && (compressed == 0 || uncompressed / compressed > 100) {
        return Err(AppError::payload_too_large(
            "ZIP_BOMB_DETECTED",
            "Archive entry has suspicious compression ratio",
        ));
    }
    Ok(())
}

fn format_zip_datetime(dt: Option<zip::DateTime>) -> Option<String> {
    let dt = dt?;
    if !dt.is_valid() {
        return None;
    }
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        dt.year(),
        dt.month(),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    ))
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => f.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

fn extract_sheet_data<R: Reader<BufReader<File>>>(
    mut wb: R,
    sheet_idx: usize,
    offset: usize,
    limit: usize,
) -> Result<SheetsPreviewResponse, AppError>
where
    R::Error: std::fmt::Display,
{
    let sheets = wb.sheet_names().to_vec();
    if sheets.is_empty() {
        return Ok(SheetsPreviewResponse {
            sheets,
            active_sheet: 0,
            sheet_name: String::new(),
            total_rows: 0,
            total_cols: 0,
            offset,
            limit,
            rows: Vec::new(),
        });
    }

    if sheet_idx >= sheets.len() {
        return Err(AppError::bad_request(
            "INVALID_SHEET_INDEX",
            format!("Sheet index {sheet_idx} out of range (total sheets: {})", sheets.len()),
        ));
    }

    let sheet_name = sheets[sheet_idx].clone();
    let range = wb.worksheet_range(&sheet_name).map_err(|e| {
        AppError::bad_request(
            "SPREADSHEET_PARSE_ERROR",
            format!("Failed to read sheet '{sheet_name}': {e}"),
        )
    })?;

    let (total_rows, total_cols) = range.get_size();
    let rows: Vec<Vec<String>> = range
        .rows()
        .skip(offset)
        .take(limit)
        .map(|row| row.iter().map(cell_to_string).collect())
        .collect();

    Ok(SheetsPreviewResponse {
        sheets,
        active_sheet: sheet_idx,
        sheet_name,
        total_rows,
        total_cols,
        offset,
        limit,
        rows,
    })
}

/// `GET /api/v1/nodes/{id}/preview/sheets?sheet=0&offset=0&limit=200`
pub async fn preview_sheets(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<SheetsPreviewQuery>,
) -> Result<Json<SheetsPreviewResponse>, ApiError> {
    let (node, blob_path) = load_owned_active_file(&state, id, auth.user.id).await?;
    let ext = file_extension_lower(&node.name);
    if !matches!(ext.as_str(), "xlsx" | "xlsm" | "xls" | "xlsb" | "ods") {
        return Err(AppError::unsupported_media_type(
            "UNSUPPORTED_MEDIA_TYPE",
            "File is not a supported spreadsheet format (.xlsx, .xls, .xlsm, .xlsb, .ods)",
        )
        .into());
    }

    let meta = tokio::fs::metadata(&blob_path)
        .await
        .map_err(|e| AppError::Internal(format!("stat blob: {e}")))?;
    if meta.len() > MAX_SPREADSHEET_PREVIEW_BYTES {
        return Err(AppError::payload_too_large(
            "FILE_TOO_LARGE",
            "Spreadsheet exceeds maximum preview size of 50 MiB",
        )
        .into());
    }

    let limit = q.limit.clamp(1, MAX_SHEET_ROWS_LIMIT);
    let sheet_idx = q.sheet;
    let offset = q.offset;

    let result = tokio::task::spawn_blocking(move || -> Result<SheetsPreviewResponse, AppError> {
        let file = File::open(&blob_path)
            .map_err(|e| AppError::Internal(format!("open spreadsheet blob: {e}")))?;
        let reader = BufReader::new(file);

        match ext.as_str() {
            "xlsx" | "xlsm" => {
                let wb = Xlsx::new(reader).map_err(|e| {
                    AppError::bad_request(
                        "SPREADSHEET_PARSE_ERROR",
                        format!("Invalid XLSX/XLSM workbook: {e}"),
                    )
                })?;
                extract_sheet_data(wb, sheet_idx, offset, limit)
            }
            "xls" => {
                let wb = Xls::new(reader).map_err(|e| {
                    AppError::bad_request(
                        "SPREADSHEET_PARSE_ERROR",
                        format!("Invalid XLS workbook: {e}"),
                    )
                })?;
                extract_sheet_data(wb, sheet_idx, offset, limit)
            }
            "xlsb" => {
                let wb = Xlsb::new(reader).map_err(|e| {
                    AppError::bad_request(
                        "SPREADSHEET_PARSE_ERROR",
                        format!("Invalid XLSB workbook: {e}"),
                    )
                })?;
                extract_sheet_data(wb, sheet_idx, offset, limit)
            }
            "ods" => {
                let wb = Ods::new(reader).map_err(|e| {
                    AppError::bad_request(
                        "SPREADSHEET_PARSE_ERROR",
                        format!("Invalid ODS workbook: {e}"),
                    )
                })?;
                extract_sheet_data(wb, sheet_idx, offset, limit)
            }
            _ => Err(AppError::unsupported_media_type(
                "UNSUPPORTED_MEDIA_TYPE",
                "Unsupported spreadsheet format",
            )),
        }
    })
    .await
    .map_err(|e| AppError::Internal(format!("spreadsheet worker failed: {e}")))??;

    Ok(Json(result))
}

/// `GET /api/v1/nodes/{id}/archive/list`
pub async fn list_archive(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ArchiveListResponse>, ApiError> {
    let (node, blob_path) = load_owned_active_file(&state, id, auth.user.id).await?;
    ensure_zip_file(&node)?;

    let entries = tokio::task::spawn_blocking(move || -> Result<Vec<ArchiveEntryDto>, AppError> {
        let file = File::open(&blob_path)
            .map_err(|e| AppError::Internal(format!("open zip blob: {e}")))?;
        let mut archive = ZipArchive::new(BufReader::new(file))
            .map_err(|e| AppError::bad_request("INVALID_ARCHIVE", format!("Invalid ZIP: {e}")))?;

        if archive.len() > MAX_ARCHIVE_LIST_ENTRIES {
            return Err(AppError::payload_too_large(
                "ARCHIVE_TOO_MANY_ENTRIES",
                format!("Archive exceeds maximum list limit of {MAX_ARCHIVE_LIST_ENTRIES} entries"),
            ));
        }

        let mut list = Vec::with_capacity(archive.len());
        for i in 0..archive.len() {
            let entry = archive.by_index_raw(i).map_err(|e| {
                AppError::bad_request("INVALID_ARCHIVE", format!("Corrupt ZIP entry: {e}"))
            })?;

            if is_symlink_mode(entry.unix_mode()) {
                return Err(AppError::bad_request(
                    "UNSAFE_ARCHIVE_ENTRY",
                    "Symbolic links are not allowed in ZIP archives",
                ));
            }

            let (norm_path, segments, has_trailing_slash) =
                sanitize_archive_path(entry.name(), true)?;
            let is_dir = entry.is_dir() || has_trailing_slash;
            let size_bytes = entry.size();
            let compressed_bytes = entry.compressed_size();

            if !is_dir {
                check_zip_bomb_metrics(size_bytes, compressed_bytes)?;
            }

            let name = segments.last().cloned().unwrap_or_default();
            let modified_at = format_zip_datetime(entry.last_modified());

            list.push(ArchiveEntryDto {
                path: norm_path,
                name,
                is_dir,
                size_bytes,
                compressed_bytes,
                modified_at,
            });
        }

        Ok(list)
    })
    .await
    .map_err(|e| AppError::Internal(format!("archive list worker failed: {e}")))??;

    Ok(Json(ArchiveListResponse { entries }))
}

/// `GET /api/v1/nodes/{id}/archive/entry?path=...&download=false`
pub async fn get_archive_entry(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<ArchiveEntryQuery>,
) -> Result<Response, ApiError> {
    let (node, blob_path) = load_owned_active_file(&state, id, auth.user.id).await?;
    ensure_zip_file(&node)?;

    let (target_path, target_segments, _) = sanitize_archive_path(&q.path, false)?;
    let filename = target_segments
        .last()
        .cloned()
        .unwrap_or_else(|| "entry.bin".to_string());

    let data = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, AppError> {
        let file = File::open(&blob_path)
            .map_err(|e| AppError::Internal(format!("open zip blob: {e}")))?;
        let mut archive = ZipArchive::new(BufReader::new(file))
            .map_err(|e| AppError::bad_request("INVALID_ARCHIVE", format!("Invalid ZIP: {e}")))?;

        if archive.len() > MAX_ARCHIVE_LIST_ENTRIES {
            return Err(AppError::payload_too_large(
                "ARCHIVE_TOO_MANY_ENTRIES",
                format!("Archive exceeds maximum limit of {MAX_ARCHIVE_LIST_ENTRIES} entries"),
            ));
        }

        for i in 0..archive.len() {
            let entry = archive.by_index(i).map_err(|e| {
                AppError::bad_request("INVALID_ARCHIVE", format!("Failed to read ZIP entry: {e}"))
            })?;

            let Ok((norm_path, _, has_trailing_slash)) = sanitize_archive_path(entry.name(), true)
            else {
                continue;
            };

            if norm_path != target_path {
                continue;
            }

            if entry.is_dir() || has_trailing_slash {
                return Err(AppError::bad_request(
                    "NOT_A_FILE",
                    "Requested archive entry is a directory",
                ));
            }
            if is_symlink_mode(entry.unix_mode()) {
                return Err(AppError::bad_request(
                    "UNSAFE_ARCHIVE_ENTRY",
                    "Symbolic links are not allowed",
                ));
            }
            if entry.size() > MAX_ARCHIVE_ENTRY_BYTES {
                return Err(AppError::payload_too_large(
                    "ARCHIVE_ENTRY_TOO_LARGE",
                    "Archive entry exceeds maximum preview size of 50 MiB",
                ));
            }
            check_zip_bomb_metrics(entry.size(), entry.compressed_size())?;

            let mut buf = Vec::with_capacity(entry.size().min(1024 * 1024) as usize);
            let mut limited = entry.take(MAX_ARCHIVE_ENTRY_BYTES + 1);
            limited.read_to_end(&mut buf).map_err(|e| {
                AppError::bad_request("INVALID_ARCHIVE", format!("Decompression failed: {e}"))
            })?;

            if buf.len() as u64 > MAX_ARCHIVE_ENTRY_BYTES {
                return Err(AppError::payload_too_large(
                    "ARCHIVE_ENTRY_TOO_LARGE",
                    "Archive entry exceeds maximum preview size of 50 MiB",
                ));
            }

            return Ok(buf);
        }

        Err(AppError::not_found(
            "ARCHIVE_ENTRY_NOT_FOUND",
            "Requested entry was not found in archive",
        ))
    })
    .await
    .map_err(|e| AppError::Internal(format!("archive entry worker failed: {e}")))??;

    let guessed_mime = mime_guess::from_path(&filename)
        .first_or_octet_stream()
        .essence_str()
        .to_string();

    let is_active = is_scriptable_or_sniffable_mime(&guessed_mime);
    let safe_mime = if is_active {
        "application/octet-stream"
    } else {
        guessed_mime.as_str()
    };

    let disposition_kind = if q.download || is_active {
        "attachment"
    } else {
        "inline"
    };
    let disp_val = format!(
        "{disposition_kind}; filename=\"{}\"",
        sanitize_header_filename(&filename)
    );

    let len = data.len();
    let mut resp = Response::new(Body::from(data));
    *resp.status_mut() = StatusCode::OK;
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Ok(hv) = HeaderValue::from_str(&len.to_string()) {
        h.insert(header::CONTENT_LENGTH, hv);
    }
    if let Ok(hv) = HeaderValue::from_str(safe_mime) {
        h.insert(header::CONTENT_TYPE, hv);
    }
    if let Ok(hv) = HeaderValue::from_str(&disp_val) {
        h.insert(header::CONTENT_DISPOSITION, hv);
    }
    Ok(resp)
}

/// `POST /api/v1/nodes/{id}/archive/extract`
pub async fn extract_archive(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<ExtractArchiveRequest>,
) -> Result<Json<ExtractArchiveResponse>, ApiError> {
    let (node, blob_path) = load_owned_active_file(&state, id, auth.user.id).await?;
    ensure_zip_file(&node)?;

    let target_parent_id = req.target_parent_id.or(node.parent_id);
    if let Some(pid) = target_parent_id {
        nodes::verify_active_folder_for_owner(&state.db, auth.user.id, pid).await?;
    }

    let selected_paths: Option<HashSet<String>> = match req.paths {
        Some(paths) => {
            let mut set = HashSet::with_capacity(paths.len());
            for p in paths {
                let (norm, _, _) = sanitize_archive_path(&p, true)?;
                set.insert(norm);
            }
            Some(set)
        }
        None => None,
    };

    let remaining_quota = nodes::get_user_remaining_quota(&state.db, auth.user.id).await?;
    let blobs_dir = state.storage.blobs_dir.clone();

    struct StagedExtract {
        folders: Vec<Vec<String>>,
        files: Vec<ExtractedFileInput>,
        created_blob_uuids: Vec<String>,
    }

    let staged = tokio::task::spawn_blocking(move || -> Result<StagedExtract, AppError> {
        let file = File::open(&blob_path)
            .map_err(|e| AppError::Internal(format!("open zip blob: {e}")))?;
        let mut archive = ZipArchive::new(BufReader::new(file))
            .map_err(|e| AppError::bad_request("INVALID_ARCHIVE", format!("Invalid ZIP: {e}")))?;

        if selected_paths.is_none() && archive.len() > MAX_EXTRACT_ENTRIES {
            return Err(AppError::payload_too_large(
                "ARCHIVE_TOO_MANY_ENTRIES",
                format!("Archive exceeds maximum extract limit of {MAX_EXTRACT_ENTRIES} entries"),
            ));
        }

        let mut folders: Vec<Vec<String>> = Vec::new();
        let mut files: Vec<ExtractedFileInput> = Vec::new();
        let mut created_blob_uuids: Vec<String> = Vec::new();

        let extract_result = (|| -> Result<(), AppError> {
            let mut selected_count: usize = 0;
            let mut total_extracted_bytes: u64 = 0;

            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(|e| {
                    AppError::bad_request(
                        "INVALID_ARCHIVE",
                        format!("Failed to read ZIP entry: {e}"),
                    )
                })?;

                if is_symlink_mode(entry.unix_mode()) {
                    return Err(AppError::bad_request(
                        "UNSAFE_ARCHIVE_ENTRY",
                        "Symbolic links are not allowed in ZIP archives",
                    ));
                }

                let (norm_path, segments, has_trailing_slash) =
                    sanitize_archive_path(entry.name(), true)?;
                let is_dir = entry.is_dir() || has_trailing_slash;

                if let Some(ref filter) = selected_paths {
                    let matched = filter.contains(&norm_path)
                        || filter.iter().any(|p| norm_path.starts_with(&format!("{p}/")));
                    if !matched {
                        continue;
                    }
                }

                selected_count += 1;
                if selected_count > MAX_EXTRACT_ENTRIES {
                    return Err(AppError::payload_too_large(
                        "ARCHIVE_TOO_MANY_ENTRIES",
                        format!(
                            "Extraction exceeds maximum limit of {MAX_EXTRACT_ENTRIES} entries"
                        ),
                    ));
                }

                if is_dir {
                    folders.push(segments);
                    continue;
                }

                let declared_size = entry.size();
                check_zip_bomb_metrics(declared_size, entry.compressed_size())?;

                if total_extracted_bytes.saturating_add(declared_size) > MAX_EXTRACT_BYTES {
                    return Err(AppError::payload_too_large(
                        "ZIP_BOMB_DETECTED",
                        "Total uncompressed size exceeds 512 MiB extraction limit",
                    ));
                }

                if let Some(rem) = remaining_quota {
                    if total_extracted_bytes.saturating_add(declared_size) > rem as u64 {
                        return Err(AppError::insufficient_storage(
                            "QUOTA_EXCEEDED",
                            "User storage quota exceeded",
                        ));
                    }
                }

                let remaining_cap = MAX_EXTRACT_BYTES.saturating_sub(total_extracted_bytes);
                let quota_cap = remaining_quota
                    .map(|r| (r as u64).saturating_sub(total_extracted_bytes))
                    .unwrap_or(u64::MAX);
                let per_entry_cap = remaining_cap.min(quota_cap);

                let blob_uuid = Uuid::new_v4().to_string();
                let dst = sharded_blob_path(&blobs_dir, &blob_uuid);
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| AppError::Internal(format!("create blob dir: {e}")))?;
                }
                let staging = dst.with_extension("staging");

                let write_res = (|| -> Result<(String, u64), AppError> {
                    let writer_file = File::create(&staging)
                        .map_err(|e| AppError::Internal(format!("create staging blob: {e}")))?;
                    let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, writer_file);
                    let mut hasher = Sha256::new();
                    let mut buf = vec![0u8; STREAM_BUFFER_BYTES];
                    let mut written: u64 = 0;

                    loop {
                        let n = entry.read(&mut buf).map_err(|e| {
                            AppError::bad_request(
                                "INVALID_ARCHIVE",
                                format!("Decompression failed: {e}"),
                            )
                        })?;
                        if n == 0 {
                            break;
                        }
                        written = written.saturating_add(n as u64);
                        if written > per_entry_cap {
                            if total_extracted_bytes.saturating_add(written) > MAX_EXTRACT_BYTES {
                                return Err(AppError::payload_too_large(
                                    "ZIP_BOMB_DETECTED",
                                    "Total uncompressed size exceeds 512 MiB extraction limit",
                                ));
                            }
                            return Err(AppError::insufficient_storage(
                                "QUOTA_EXCEEDED",
                                "User storage quota exceeded",
                            ));
                        }
                        hasher.update(&buf[..n]);
                        writer
                            .write_all(&buf[..n])
                            .map_err(|e| AppError::Internal(format!("write staging blob: {e}")))?;
                    }

                    writer
                        .flush()
                        .map_err(|e| AppError::Internal(format!("flush staging blob: {e}")))?;
                    writer
                        .get_ref()
                        .sync_all()
                        .map_err(|e| AppError::Internal(format!("sync staging blob: {e}")))?;
                    drop(writer);
                    fs::rename(&staging, &dst)
                        .map_err(|e| AppError::Internal(format!("finalize blob: {e}")))?;

                    Ok((hex::encode(hasher.finalize()), written))
                })();

                let (sha256, written) = match write_res {
                    Ok(res) => res,
                    Err(e) => {
                        let _ = fs::remove_file(&staging);
                        let _ = fs::remove_file(&dst);
                        return Err(e);
                    }
                };

                created_blob_uuids.push(blob_uuid.clone());
                total_extracted_bytes = total_extracted_bytes.saturating_add(written);

                let file_name = segments.last().map(String::as_str).unwrap_or("file");
                let mime = mime_guess::from_path(file_name)
                    .first_or_octet_stream()
                    .essence_str()
                    .to_string();

                let size_i64 = i64::try_from(written).map_err(|_| {
                    AppError::payload_too_large("FILE_TOO_LARGE", "Extracted file too large")
                })?;

                files.push(ExtractedFileInput {
                    path_segments: segments,
                    mime,
                    size_bytes: size_i64,
                    blob_uuid,
                    sha256,
                });
            }

            Ok(())
        })();

        if let Err(e) = extract_result {
            for uuid in &created_blob_uuids {
                let _ = fs::remove_file(sharded_blob_path(&blobs_dir, uuid));
            }
            return Err(e);
        }

        Ok(StagedExtract {
            folders,
            files,
            created_blob_uuids,
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("archive extract worker failed: {e}")))??;

    match nodes::commit_extracted_archive(
        &state.db,
        auth.user.id,
        target_parent_id,
        &staged.folders,
        &staged.files,
    )
    .await
    {
        Ok(outcome) => Ok(Json(ExtractArchiveResponse {
            extracted_files: outcome.extracted_files,
            created_folders: outcome.created_folders,
            total_bytes: outcome.total_bytes.max(0) as u64,
            target_parent_id: outcome.target_parent_id,
        })),
        Err(err) => {
            for uuid in &staged.created_blob_uuids {
                let _ = state.storage.delete_blob(uuid).await;
            }
            Err(err.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_archive_path_accepts_valid_and_rejects_traversal() {
        assert_eq!(
            sanitize_archive_path("readme.txt", false).unwrap(),
            ("readme.txt".to_string(), vec!["readme.txt".to_string()], false)
        );
        assert_eq!(
            sanitize_archive_path("docs\\sub\\Báo cáo.xlsx", false).unwrap(),
            (
                "docs/sub/Báo cáo.xlsx".to_string(),
                vec!["docs".to_string(), "sub".to_string(), "Báo cáo.xlsx".to_string()],
                false
            )
        );
        assert_eq!(
            sanitize_archive_path("docs/", true).unwrap(),
            ("docs".to_string(), vec!["docs".to_string()], true)
        );

        for bad in [
            "",
            "../evil.txt",
            "..\\evil.txt",
            "a/../../evil.txt",
            "/etc/passwd",
            "\\etc\\passwd",
            "C:\\Windows\\win.ini",
            "a//b",
            "./a.txt",
            "a/\0b",
        ] {
            assert!(
                sanitize_archive_path(bad, true).is_err(),
                "expected error for '{bad}'"
            );
        }
        assert!(sanitize_archive_path("docs/", false).is_err());
    }

    #[test]
    fn zip_bomb_metrics_guard() {
        assert!(check_zip_bomb_metrics(1024, 512).is_ok());
        assert!(check_zip_bomb_metrics(MAX_EXTRACT_BYTES + 1, 1024).is_err());
        // > 10 MiB uncompressed with > 100:1 ratio
        assert!(check_zip_bomb_metrics(20 * 1024 * 1024, 1024).is_err());
        assert!(check_zip_bomb_metrics(20 * 1024 * 1024, 0).is_err());
    }
}
