//! Personal account management endpoints: password change, sessions, self-devices, and storage breakdown.

use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rustdrive_core::auth::{hash_password, validate_password, verify_password};
use rustdrive_core::{AppError, ChangePasswordRequest, Device, SessionInfo, StorageBreakdown};
use rustdrive_db::{devices, sessions, users};

use crate::error::ApiError;
use crate::middleware::AuthUser;
use crate::state::AppState;

pub async fn change_password(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<StatusCode, ApiError> {
    state.rate_limiter.check_and_record(
        "account_password",
        &auth.user.id.to_string(),
        10,
        Duration::from_secs(900),
    )?;

    let record = users::get_user_by_id(&state.db, auth.user.id)
        .await?
        .ok_or_else(|| AppError::not_found("USER_NOT_FOUND", "User not found"))?;

    if !verify_password(&req.current_password, &record.password_hash)? {
        return Err(
            AppError::unauthorized("INVALID_CREDENTIALS", "Current password is incorrect").into(),
        );
    }

    validate_password(&req.new_password)?;
    let new_hash = hash_password(&req.new_password)?;
    users::update_password_hash(&state.db, auth.user.id, &new_hash).await?;

    if let Some(ref keep_hash) = auth.raw_session_token_hash {
        sessions::delete_other_user_sessions(&state.db, auth.user.id, keep_hash).await?;
    } else {
        sessions::delete_user_sessions(&state.db, auth.user.id).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<SessionInfo>>, ApiError> {
    let list = sessions::list_user_sessions(
        &state.db,
        auth.user.id,
        auth.raw_session_token_hash.as_deref(),
    )
    .await?;
    Ok(Json(list))
}

pub async fn revoke_session(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(session_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = sessions::delete_user_session_by_id(&state.db, auth.user.id, &session_id).await?;
    if !deleted {
        return Err(AppError::not_found("SESSION_NOT_FOUND", "Session not found").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_devices(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<Device>>, ApiError> {
    let list = devices::list_user_devices(&state.db, auth.user.id).await?;
    Ok(Json(list))
}

pub async fn revoke_device(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let revoked = devices::revoke_user_device(&state.db, auth.user.id, id).await?;
    if !revoked {
        return Err(AppError::not_found("DEVICE_NOT_FOUND", "Device not found").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_storage_breakdown(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<StorageBreakdown>, ApiError> {
    let breakdown = users::get_storage_breakdown(&state.db, auth.user.id)
        .await?
        .ok_or_else(|| AppError::not_found("USER_NOT_FOUND", "User not found"))?;
    Ok(Json(breakdown))
}
