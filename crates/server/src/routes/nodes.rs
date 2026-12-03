//! Virtual drive tree (`nodes`) CRUD endpoints (Tasks 2.4, 2.7).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use rustdrive_core::{
    AppError, CopyNodeRequest, CreateFolderRequest, CursorPageNodes, Node, NodeSortField,
    SortOrder, UpdateNodeRequest,
};
use rustdrive_db::nodes;
use serde::Deserialize;

use crate::error::ApiError;
use crate::middleware::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ListChildrenQuery {
    pub cursor: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i64,
    #[serde(default)]
    pub sort: NodeSortField,
    #[serde(default)]
    pub order: SortOrder,
}

const fn default_limit() -> i64 {
    100
}

#[derive(Debug, Deserialize)]
pub struct DeleteNodeQuery {
    #[serde(default)]
    pub permanent: bool,
}

pub async fn list_node_children(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Query(q): Query<ListChildrenQuery>,
) -> Result<Json<CursorPageNodes>, ApiError> {
    let parent_id = if id == "root" {
        None
    } else {
        let parsed: i64 = id
            .parse()
            .map_err(|_| AppError::bad_request("INVALID_NODE_ID", "Invalid folder ID"))?;
        if parsed < 1 {
            return Err(AppError::bad_request("INVALID_NODE_ID", "Folder ID must be >= 1").into());
        }
        Some(parsed)
    };

    let page = nodes::list_children(
        &state.db,
        auth.user.id,
        parent_id,
        q.cursor.as_deref(),
        q.limit,
        q.sort,
        q.order,
    )
    .await?;

    Ok(Json(page))
}

pub async fn create_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateFolderRequest>,
) -> Result<(StatusCode, Json<Node>), ApiError> {
    let folder = nodes::create_folder(&state.db, auth.user.id, req.parent_id, &req.name).await?;
    Ok((StatusCode::CREATED, Json(folder)))
}

pub async fn get_node(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<Node>, ApiError> {
    let node = nodes::get_node_for_owner(&state.db, id, auth.user.id)
        .await?
        .ok_or_else(|| AppError::not_found("NODE_NOT_FOUND", "Node not found"))?;
    Ok(Json(node))
}

pub async fn update_node(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<UpdateNodeRequest>,
) -> Result<Json<Node>, ApiError> {
    let updated = nodes::update_node(
        &state.db,
        auth.user.id,
        id,
        req.name.as_deref(),
        req.parent_id,
        req.move_to_root,
        req.starred,
    )
    .await?
    .ok_or_else(|| AppError::not_found("NODE_NOT_FOUND", "Node not found"))?;
    Ok(Json(updated))
}

pub async fn delete_node(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<DeleteNodeQuery>,
) -> Result<StatusCode, ApiError> {
    if q.permanent {
        let Some(outcome) = nodes::permanent_delete_node(&state.db, auth.user.id, id).await? else {
            return Err(AppError::not_found("NODE_NOT_FOUND", "Node not found").into());
        };
        for uuid in outcome.orphan_blob_uuids {
            let _ = state.storage.delete_blob(&uuid).await;
        }
    } else {
        let found = nodes::soft_delete_node(&state.db, auth.user.id, id).await?;
        if !found {
            return Err(AppError::not_found("NODE_NOT_FOUND", "Node not found").into());
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn copy_node(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<CopyNodeRequest>,
) -> Result<(StatusCode, Json<Node>), ApiError> {
    let copied = nodes::copy_node(
        &state.db,
        auth.user.id,
        id,
        req.target_parent_id,
        req.name.as_deref(),
    )
    .await?
    .ok_or_else(|| AppError::not_found("NODE_NOT_FOUND", "Node not found"))?;
    Ok((StatusCode::CREATED, Json(copied)))
}

pub async fn restore_node(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<Node>, ApiError> {
    let restored = nodes::restore_node(&state.db, auth.user.id, id)
        .await?
        .ok_or_else(|| AppError::not_found("NODE_NOT_FOUND", "Node not found"))?;
    Ok(Json(restored))
}
