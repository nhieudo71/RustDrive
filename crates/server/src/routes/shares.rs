//! Public share link CRUD & anonymous access endpoints (Task 2.10).

use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use rustdrive_core::auth::{hash_password, verify_password};
use rustdrive_core::shares::{build_download_url, generate_share_token, is_share_expired};
use rustdrive_core::{AppError, CreateShareRequest, NodeKind, PublicShareInfo, Share};
use rustdrive_db::shares;
use rustdrive_storage::{stream_zip_entries, ZipEntrySource};
use serde::Deserialize;

use crate::error::ApiError;
use crate::middleware::{client_ip_key, AuthUser, OptionalPeerIp};
use crate::routes::transfers::{sanitize_header_filename, stream_file_response};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct PublicShareQuery {
    #[serde(default)]
    pub download: bool,
}

pub async fn list_shares(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<Share>>, ApiError> {
    let list = shares::list_shares_by_user(&state.db, auth.user.id).await?;
    Ok(Json(list))
}

pub async fn create_share(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateShareRequest>,
) -> Result<(StatusCode, Json<Share>), ApiError> {
    if let Some(ref exp) = req.expires_at {
        DateTime::parse_from_rfc3339(exp).map_err(|_| {
            AppError::bad_request(
                "INVALID_EXPIRES_AT",
                "expires_at must be a valid RFC3339 timestamp",
            )
        })?;
    }
    let pw_hash = match req.password {
        Some(ref pw) if !pw.is_empty() => {
            if pw.len() < 6 || pw.len() > 128 {
                return Err(AppError::bad_request(
                    "INVALID_SHARE_PASSWORD",
                    "Share password must be between 6 and 128 characters",
                )
                .into());
            }
            Some(hash_password(pw)?)
        }
        _ => None,
    };

    let token = generate_share_token();
    let share = shares::create_share(
        &state.db,
        req.node_id,
        auth.user.id,
        &token,
        pw_hash.as_deref(),
        req.allow_download,
        req.expires_at.as_deref(),
    )
    .await?;

    Ok((StatusCode::CREATED, Json(share)))
}

pub async fn delete_share(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let deleted = shares::delete_share(&state.db, id, auth.user.id).await?;
    if !deleted {
        return Err(AppError::not_found("SHARE_NOT_FOUND", "Share link not found").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn access_public_share(
    State(state): State<AppState>,
    OptionalPeerIp(peer_ip): OptionalPeerIp,
    Path(token): Path<String>,
    Query(q): Query<PublicShareQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if token.len() < 16 {
        return Err(AppError::not_found("SHARE_NOT_FOUND", "Share link not found").into());
    }

    let Some(share) = shares::get_share_by_token(&state.db, &token).await? else {
        return Err(AppError::not_found("SHARE_NOT_FOUND", "Share link not found").into());
    };
    if share.trashed_at.is_some() {
        return Err(
            AppError::not_found("SHARE_NOT_FOUND", "Shared item is no longer available").into(),
        );
    }
    if is_share_expired(share.expires_at.as_deref(), Utc::now()) {
        return Err(AppError::gone("SHARE_EXPIRED", "Share link has expired").into());
    }

    let supplied_pw = headers
        .get("x-share-password")
        .and_then(|v| v.to_str().ok());

    if let Some(ref pw_hash) = share.password_hash {
        match supplied_pw {
            None => {
                if !q.download {
                    return Ok(Json(PublicShareInfo {
                        token: share.token.clone(),
                        node_name: share.node_name.clone(),
                        node_kind: share.node_kind,
                        size_bytes: share.size_bytes,
                        mime: share.mime.clone(),
                        requires_password: true,
                        allow_download: share.allow_download,
                        expires_at: share.expires_at.clone(),
                        download_url: build_download_url(&share.token),
                    })
                    .into_response());
                }
                return Err(AppError::unauthorized(
                    "SHARE_PASSWORD_REQUIRED",
                    "X-Share-Password header is required",
                )
                .into());
            }
            Some(pw) => {
                let ip = client_ip_key(&headers, peer_ip, &state.config.trusted_proxies);
                let rate_key = format!("{ip}:{token}");
                state.rate_limiter.check_and_record(
                    "public_share",
                    &rate_key,
                    10,
                    Duration::from_secs(60),
                )?;
                if !verify_password(pw, pw_hash)? {
                    return Err(AppError::forbidden(
                        "INVALID_SHARE_PASSWORD",
                        "Incorrect share password",
                    )
                    .into());
                }
                state.rate_limiter.reset_key("public_share", &rate_key);
            }
        }
    }

    if !q.download {
        return Ok(Json(PublicShareInfo {
            token: share.token.clone(),
            node_name: share.node_name.clone(),
            node_kind: share.node_kind,
            size_bytes: share.size_bytes,
            mime: share.mime.clone(),
            requires_password: share.password_hash.is_some(),
            allow_download: share.allow_download,
            expires_at: share.expires_at.clone(),
            download_url: build_download_url(&share.token),
        })
        .into_response());
    }

    if !share.allow_download {
        return Err(AppError::forbidden(
            "DOWNLOAD_DISABLED",
            "Downloads are disabled for this share link",
        )
        .into());
    }

    match share.node_kind {
        NodeKind::File => {
            let uuid = share
                .blob_uuid
                .as_deref()
                .ok_or_else(|| AppError::not_found("BLOB_MISSING", "Shared file blob missing"))?;
            let sha = share.blob_sha256.as_deref().unwrap_or(uuid);
            let blob_path = state.storage.blob_path(uuid);
            let mime = share.mime.as_deref().unwrap_or("application/octet-stream");
            stream_file_response(&blob_path, sha, &share.node_name, mime, true, &headers).await
        }
        NodeKind::Folder => {
            let metas =
                shares::collect_shared_folder_zip_entries(&state.db, share.node_id, share.owner_id)
                    .await?;
            let sources: Vec<ZipEntrySource> = metas
                .into_iter()
                .map(|m| ZipEntrySource {
                    archive_path: m.archive_path,
                    disk_path: state.storage.blob_path(&m.blob_uuid),
                    size_bytes: m.size_bytes.max(0) as u64,
                })
                .collect();
            let zip_name = format!("{}.zip", sanitize_header_filename(&share.node_name));
            let stream = stream_zip_entries(sources);
            let mut resp = Response::new(Body::from_stream(stream));
            *resp.status_mut() = StatusCode::OK;
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/zip"),
            );
            if let Ok(hv) = HeaderValue::from_str(&format!("attachment; filename=\"{zip_name}\"")) {
                resp.headers_mut().insert(header::CONTENT_DISPOSITION, hv);
            }
            Ok(resp)
        }
    }
}
