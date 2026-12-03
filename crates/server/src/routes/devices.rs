//! Paired devices & single-use 5-minute QR pairing endpoints (Task 2.3).

use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use rustdrive_core::auth::{generate_device_token, hash_token};
use rustdrive_core::devices::{
    build_qr_payload, generate_pairing_token, validate_device_name, PAIRING_TTL_SECONDS,
};
use rustdrive_core::{
    AppError, Device, PairCompleteRequest, PairCompleteResponse, PairInitResponse, UserRole,
};
use rustdrive_db::devices;

use crate::error::ApiError;
use crate::middleware::{client_ip_key, AuthUser, OptionalPeerIp};
use crate::state::AppState;

pub async fn list_devices(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<Device>>, ApiError> {
    let list = if auth.user.role == UserRole::Admin {
        devices::list_all_devices(&state.db).await?
    } else {
        devices::list_devices_for_user(&state.db, auth.user.id).await?
    };
    Ok(Json(list))
}

pub async fn init_device_pairing(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<(StatusCode, Json<PairInitResponse>), ApiError> {
    let now = Utc::now();
    let (raw_token, token_hash, expires_at) = generate_pairing_token(now);

    devices::create_pairing_token(&state.db, &token_hash, auth.user.id, None, &expires_at).await?;

    let well_known = state.well_known_info().await;
    let qr_payload = build_qr_payload(&well_known.endpoints, &raw_token, &expires_at)?;

    Ok((
        StatusCode::CREATED,
        Json(PairInitResponse {
            pairing_token: raw_token,
            qr_payload,
            expires_at,
            ttl_seconds: PAIRING_TTL_SECONDS,
        }),
    ))
}

pub async fn complete_device_pairing(
    State(state): State<AppState>,
    OptionalPeerIp(peer_ip): OptionalPeerIp,
    headers: HeaderMap,
    Json(req): Json<PairCompleteRequest>,
) -> Result<(StatusCode, Json<PairCompleteResponse>), ApiError> {
    let ip = client_ip_key(&headers, peer_ip, &state.config.trusted_proxies);
    state
        .rate_limiter
        .check_and_record("device_pair", &ip, 10, Duration::from_secs(60))?;

    if req.pairing_token.trim().is_empty() {
        return Err(AppError::bad_request("INVALID_PAIRING_TOKEN", "Missing pairing token").into());
    }
    let device_name = validate_device_name(&req.device_name)?;
    let pairing_hash = hash_token(req.pairing_token.trim());
    let device_token = generate_device_token();
    let device_token_hash = hash_token(&device_token);

    let (device, user) = devices::consume_pairing_token_and_create_device(
        &state.db,
        &pairing_hash,
        &device_name,
        req.platform,
        &device_token_hash,
        Utc::now(),
    )
    .await?;

    let well_known = state.well_known_info().await;

    Ok((
        StatusCode::CREATED,
        Json(PairCompleteResponse {
            device,
            device_token,
            user,
            well_known,
        }),
    ))
}

pub async fn revoke_device(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let Some(dev) = devices::get_device_by_id(&state.db, id).await? else {
        return Err(AppError::not_found("DEVICE_NOT_FOUND", "Device not found").into());
    };
    if dev.user_id != auth.user.id && auth.user.role != UserRole::Admin {
        return Err(AppError::forbidden("FORBIDDEN", "Cannot revoke another user's device").into());
    }
    devices::revoke_device(&state.db, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
