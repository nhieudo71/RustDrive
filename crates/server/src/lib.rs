//! RustDrive HTTP server library: router construction, configuration, middleware, and background tasks.

pub mod cli;
pub mod config;
pub mod error;
pub mod middleware;
pub mod routes;
pub mod state;
pub mod static_ui;
pub mod tasks;

use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::routing::{delete, get, head, post};
use axum::Router;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::routes::{
    account, admin, auth, backup, devices, nodes, preview, shares, system, transfers, views,
};
use crate::state::AppState;

const DEFAULT_SPA_CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'self'";

/// Builds the complete RustDrive Axum router conforming to `docs/openapi.yaml`.
pub fn build_router(state: AppState) -> Router {
    let tus_chunk_route = Router::new()
        .route(
            "/uploads/{id}",
            head(transfers::get_upload_offset)
                .patch(transfers::patch_upload_chunk)
                .delete(transfers::delete_upload),
        )
        // Only the tus chunk upload endpoint bypasses Axum's default 2 MiB body limit;
        // `append_chunk_stream` enforces `max_tus_chunk_bytes` (50 MiB) while streaming (MEDIUM-01).
        .layer(DefaultBodyLimit::disable());

    let api_v1 = Router::new()
        // Auth
        .route("/auth/setup", post(auth::setup_admin))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/logout-all", post(auth::logout_all))
        .route("/auth/me", get(auth::get_me))
        // Account (personal self-service)
        .route("/account/password", post(account::change_password))
        .route("/account/sessions", get(account::list_sessions))
        .route(
            "/account/sessions/{session_id}",
            delete(account::revoke_session),
        )
        .route("/account/devices", get(account::list_devices))
        .route("/account/devices/{id}", delete(account::revoke_device))
        .route(
            "/account/storage-breakdown",
            get(account::get_storage_breakdown),
        )
        // Devices
        .route("/devices", get(devices::list_devices))
        .route("/devices/pair/init", post(devices::init_device_pairing))
        .route("/devices/pair", post(devices::complete_device_pairing))
        .route("/devices/{id}", delete(devices::revoke_device))
        // Nodes
        .route("/nodes/{id}/children", get(nodes::list_node_children))
        .route("/nodes/folder", post(nodes::create_folder))
        .route(
            "/nodes/{id}",
            get(nodes::get_node)
                .patch(nodes::update_node)
                .delete(nodes::delete_node),
        )
        .route("/nodes/{id}/copy", post(nodes::copy_node))
        .route("/nodes/{id}/restore", post(nodes::restore_node))
        // Document & archive preview / extract
        .route("/nodes/{id}/preview/sheets", get(preview::preview_sheets))
        .route("/nodes/{id}/archive/list", get(preview::list_archive))
        .route("/nodes/{id}/archive/entry", get(preview::get_archive_entry))
        .route("/nodes/{id}/archive/extract", post(preview::extract_archive))
        // Transfers
        .route("/uploads", post(transfers::create_upload))
        .merge(tus_chunk_route)
        .route("/nodes/{id}/content", get(transfers::download_node_content))
        .route("/download/zip", post(transfers::download_zip))
        .route("/nodes/{id}/thumb", get(transfers::get_node_thumbnail))
        // Views
        .route("/search", get(views::search_nodes))
        .route("/recent", get(views::list_recent_nodes))
        .route("/starred", get(views::list_starred_nodes))
        .route(
            "/trash",
            get(views::list_trashed_nodes).delete(views::empty_trash),
        )
        // Shares
        .route(
            "/shares",
            get(shares::list_shares).post(shares::create_share),
        )
        .route("/shares/{id}", delete(shares::delete_share))
        .route("/s/{token}", get(shares::access_public_share))
        // Backup
        .route("/backup/check", post(backup::check_backup_items))
        // System monitoring (admin-only)
        .route("/system/stats", get(system::get_system_stats))
        .route("/system/stream", get(system::stream_system_stats))
        .route("/system/history", get(system::get_system_history))
        .route("/system/disks", get(system::get_system_disks))
        .route(
            "/system/alerts",
            get(system::get_system_alerts).put(system::update_system_alerts),
        )
        .route("/system/connectivity", get(system::get_system_connectivity))
        .route(
            "/system/connectivity/notify-tunnel",
            post(system::notify_tunnel_url),
        )
        // Admin & personal storage
        .route(
            "/admin/users",
            get(admin::list_users).post(admin::create_user),
        )
        .route(
            "/admin/users/{id}",
            axum::routing::patch(admin::update_user).delete(admin::delete_user),
        )
        .route(
            "/admin/users/{id}/revoke-sessions",
            post(admin::revoke_user_sessions),
        )
        .route("/admin/storage-summary", get(admin::get_storage_summary))
        .route("/me/storage", get(admin::get_my_storage_quota));

    let mut router = Router::new()
        .route("/health", get(system::health))
        .route("/.well-known/rustdrive", get(system::well_known))
        .nest("/api/v1", api_v1)
        .fallback(static_ui::spa_fallback)
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(DEFAULT_SPA_CSP),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(TraceLayer::new_for_http());

    let allowed_origins: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o.trim()).ok())
        .collect();
    if !allowed_origins.is_empty() {
        let cors = CorsLayer::new()
            .allow_origin(AllowOrigin::list(allowed_origins))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PATCH,
                Method::PUT,
                Method::DELETE,
                Method::HEAD,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::RANGE,
                header::IF_NONE_MATCH,
                HeaderName::from_static("tus-resumable"),
                HeaderName::from_static("upload-length"),
                HeaderName::from_static("upload-offset"),
                HeaderName::from_static("upload-metadata"),
                HeaderName::from_static("x-share-password"),
                HeaderName::from_static("x-backup-media-id"),
            ])
            .allow_credentials(true);
        router = router.layer(cors);
    }

    router.with_state(state)
}
