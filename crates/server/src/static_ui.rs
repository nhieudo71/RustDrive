//! Embedded Svelte 5 frontend assets (`web/dist`) and SPA fallback handler (Task 4.1).

use axum::body::Body;
use axum::http::{header, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;
use rustdrive_core::AppError;

use crate::error::ApiError;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
pub struct WebAssets;

/// Serves embedded static assets from `web/dist` with cache policies and SPA fallback.
///
/// - Unmatched `/api/*` paths return JSON `404` (`ErrorResponse`), never `index.html`.
/// - `/assets/*` files receive `Cache-Control: public, max-age=31536000, immutable`.
/// - `sw.js`, `manifest.webmanifest`, and `index.html` receive `Cache-Control: no-cache`.
/// - Non-file client routes (`/`, `/drive/folder/123`, `/admin/system`, `/s/abc`) serve `index.html`.
pub async fn spa_fallback(uri: Uri) -> Response {
    let raw_path = uri.path();

    if raw_path == "/api" || raw_path.starts_with("/api/") {
        return ApiError::from(AppError::not_found(
            "NOT_FOUND",
            format!("API endpoint not found: {raw_path}"),
        ))
        .into_response();
    }

    let trimmed = raw_path.trim_start_matches('/');

    if !trimmed.is_empty() {
        if let Some(asset) = WebAssets::get(trimmed) {
            return build_asset_response(trimmed, asset.data.into_owned());
        }
        if trimmed.starts_with("assets/") {
            return ApiError::from(AppError::not_found(
                "ASSET_NOT_FOUND",
                format!("Static asset not found: {raw_path}"),
            ))
            .into_response();
        }
    }

    match WebAssets::get("index.html") {
        Some(index) => build_asset_response("index.html", index.data.into_owned()),
        None => ApiError::from(AppError::Internal(
            "Embedded index.html missing".to_string(),
        ))
        .into_response(),
    }
}

fn build_asset_response(path: &str, bytes: Vec<u8>) -> Response {
    let content_type = if path == "index.html" {
        "text/html; charset=utf-8".to_string()
    } else if path.ends_with(".webmanifest") {
        "application/manifest+json".to_string()
    } else {
        mime_guess::from_path(path)
            .first_or_octet_stream()
            .essence_str()
            .to_string()
    };

    let cache_control = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };

    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    let h = resp.headers_mut();
    if let Ok(hv) = HeaderValue::from_str(&content_type) {
        h.insert(header::CONTENT_TYPE, hv);
    }
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache_control),
    );
    resp
}
