//! Admin user/quota management and personal storage quota endpoints (Task 2.16).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rustdrive_core::auth::{hash_password, validate_password, validate_username};
use rustdrive_core::{AppError, CreateUserRequest, StorageQuota, UpdateUserRequest, User};
use rustdrive_db::users;

use crate::error::ApiError;
use crate::middleware::{AdminUser, AuthUser};
use crate::state::AppState;

pub async fn list_users(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<User>>, ApiError> {
    let list = users::list_users(&state.db).await?;
    Ok(Json(list))
}

pub async fn create_user(
    State(state): State<AppState>,
    _admin: AdminUser,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<User>), ApiError> {
    let username = validate_username(&req.username)?;
    validate_password(&req.password)?;
    let pw_hash = hash_password(&req.password)?;
    let user =
        users::create_user(&state.db, &username, &pw_hash, req.role, req.quota_bytes).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

pub async fn update_user(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(id): Path<i64>,
    Json(req): Json<UpdateUserRequest>,
) -> Result<Json<User>, ApiError> {
    let pw_hash = match req.password {
        Some(ref pw) => {
            validate_password(pw)?;
            Some(hash_password(pw)?)
        }
        None => None,
    };

    let updated = users::update_user(
        &state.db,
        id,
        pw_hash.as_deref(),
        req.role,
        req.quota_bytes,
        req.disabled,
    )
    .await?
    .ok_or_else(|| AppError::not_found("USER_NOT_FOUND", "User not found"))?;

    Ok(Json(updated))
}

pub async fn delete_user(
    State(state): State<AppState>,
    AdminUser(admin_auth): AdminUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if admin_auth.user.id == id {
        return Err(AppError::bad_request(
            "CANNOT_DELETE_SELF",
            "Administrators cannot delete their own active account",
        )
        .into());
    }

    let Some(orphan_uuids) = users::delete_user(&state.db, id).await? else {
        return Err(AppError::not_found("USER_NOT_FOUND", "User not found").into());
    };
    for uuid in orphan_uuids {
        let _ = state.storage.delete_blob(&uuid).await;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_my_storage_quota(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<StorageQuota>, ApiError> {
    let quota = users::get_storage_quota(&state.db, auth.user.id)
        .await?
        .ok_or_else(|| AppError::not_found("USER_NOT_FOUND", "User not found"))?;
    Ok(Json(quota))
}
