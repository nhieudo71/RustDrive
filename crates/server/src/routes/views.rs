//! Views endpoints: `/api/v1/{search,recent,starred,trash}` (Tasks 2.7, 2.9).

use axum::extract::{Query, State};
use axum::Json;
use rustdrive_core::{CursorPageNodes, NodeKind, TrashPurgeResponse};
use rustdrive_db::{nodes, search};
use serde::Deserialize;

use crate::error::ApiError;
use crate::middleware::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub cursor: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i64,
    pub kind: Option<NodeKind>,
    pub mime_prefix: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ViewPageQuery {
    pub cursor: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i64,
}

const fn default_limit() -> i64 {
    100
}

pub async fn search_nodes(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<SearchQuery>,
) -> Result<Json<CursorPageNodes>, ApiError> {
    let page = search::search_nodes(
        &state.db,
        auth.user.id,
        &q.q,
        q.kind,
        q.mime_prefix.as_deref(),
        q.cursor.as_deref(),
        q.limit,
    )
    .await?;
    Ok(Json(page))
}

pub async fn list_recent_nodes(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ViewPageQuery>,
) -> Result<Json<CursorPageNodes>, ApiError> {
    let page =
        search::list_recent_nodes(&state.db, auth.user.id, q.cursor.as_deref(), q.limit).await?;
    Ok(Json(page))
}

pub async fn list_starred_nodes(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ViewPageQuery>,
) -> Result<Json<CursorPageNodes>, ApiError> {
    let page =
        search::list_starred_nodes(&state.db, auth.user.id, q.cursor.as_deref(), q.limit).await?;
    Ok(Json(page))
}

pub async fn list_trashed_nodes(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ViewPageQuery>,
) -> Result<Json<CursorPageNodes>, ApiError> {
    let page =
        search::list_trashed_nodes(&state.db, auth.user.id, q.cursor.as_deref(), q.limit).await?;
    Ok(Json(page))
}

pub async fn empty_trash(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<TrashPurgeResponse>, ApiError> {
    let outcome = nodes::empty_trash(&state.db, auth.user.id).await?;
    for uuid in outcome.orphan_blob_uuids {
        let _ = state.storage.delete_blob(&uuid).await;
    }
    Ok(Json(TrashPurgeResponse {
        deleted_nodes: outcome.deleted_nodes,
        reclaimed_bytes: outcome.reclaimed_bytes,
    }))
}
