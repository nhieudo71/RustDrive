//! Android media backup SHA-256 deduplication endpoint (Task 2.11).

use axum::extract::State;
use axum::Json;
use rustdrive_core::{BackupCheckRequest, BackupCheckResponse};
use rustdrive_db::backup;

use crate::error::ApiError;
use crate::middleware::AuthUser;
use crate::state::AppState;

pub async fn check_backup_items(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<BackupCheckRequest>,
) -> Result<Json<BackupCheckResponse>, ApiError> {
    let resp =
        backup::check_backup_items(&state.db, auth.user.id, auth.device_id, &req.items).await?;
    Ok(Json(resp))
}
