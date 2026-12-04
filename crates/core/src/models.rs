//! Canonical domain and API DTO models matching `docs/openapi.yaml` and SQLite schema.

use serde::{Deserialize, Serialize};

/// Distinguishes directories from regular files in the virtual drive tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Folder,
    File,
}

impl NodeKind {
    /// Returns the canonical database string representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::File => "file",
        }
    }

    pub fn from_db_str(s: &str) -> Option<Self> {
        match s {
            "folder" => Some(Self::Folder),
            "file" => Some(Self::File),
            _ => None,
        }
    }
}

/// User authorization role within a RustDrive instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserRole {
    Admin,
    User,
}

impl UserRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::User => "user",
        }
    }

    pub fn from_db_str(s: &str) -> Option<Self> {
        match s {
            "admin" => Some(Self::Admin),
            "user" => Some(Self::User),
            _ => None,
        }
    }
}

/// Registered client device platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DevicePlatform {
    #[default]
    Android,
    Web,
    Desktop,
    Cli,
}

impl DevicePlatform {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Cli => "cli",
        }
    }

    pub fn from_db_str(s: &str) -> Option<Self> {
        match s {
            "android" => Some(Self::Android),
            "web" => Some(Self::Web),
            "desktop" => Some(Self::Desktop),
            "cli" => Some(Self::Cli),
            _ => None,
        }
    }
}

/// Public user profile returned by API endpoints (never contains password hash).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub role: UserRole,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub disabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// Internal user record including Argon2id password hash.
#[derive(Debug, Clone)]
pub struct UserRecord {
    pub user: User,
    pub password_hash: String,
}

/// Paired device record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub platform: DevicePlatform,
    pub last_seen_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

/// Virtual file or folder node stored in SQLite (`nodes` table).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: i64,
    pub owner_id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: NodeKind,
    pub blob_id: Option<i64>,
    pub size_bytes: i64,
    pub mime: Option<String>,
    pub starred: bool,
    pub trashed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub has_thumbnail: bool,
}

/// Cursor payload for deterministic keyset pagination over `nodes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeCursor {
    pub kind: NodeKind,
    pub name: String,
    pub id: i64,
}

/// Supported node sort fields matching OpenAPI `listNodeChildren`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NodeSortField {
    #[default]
    Name,
    UpdatedAt,
    SizeBytes,
}

/// Sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortOrder {
    #[default]
    Asc,
    Desc,
}

/// Paginated response envelope for `nodes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorPageNodes {
    pub items: Vec<Node>,
    pub next_cursor: Option<String>,
    pub has_more: bool,
    pub total_count: Option<i64>,
}

/// Immutable blob metadata stored in `blobs` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobRecord {
    pub id: i64,
    pub uuid: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub ref_count: i64,
    pub created_at: String,
}

/// In-progress tus 1.0 upload session stored in `uploads` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadSession {
    pub id: String,
    pub user_id: i64,
    pub parent_id: Option<i64>,
    pub filename: String,
    pub mime: String,
    pub total_size: i64,
    pub received_bytes: i64,
    pub sha256: Option<String>,
    pub temp_path: String,
    pub expires_at: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Public share link metadata returned to authenticated creator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub id: i64,
    pub node_id: i64,
    pub node_name: String,
    pub node_kind: NodeKind,
    pub created_by: i64,
    pub token: String,
    pub has_password: bool,
    pub allow_download: bool,
    pub expires_at: Option<String>,
    pub created_at: String,
    pub share_url: String,
}

/// Internal DB join row for public share inspection/download.
#[derive(Debug, Clone)]
pub struct ShareWithNode {
    pub id: i64,
    pub node_id: i64,
    pub owner_id: i64,
    pub node_name: String,
    pub node_kind: NodeKind,
    pub size_bytes: i64,
    pub mime: Option<String>,
    pub trashed_at: Option<String>,
    pub blob_uuid: Option<String>,
    pub blob_sha256: Option<String>,
    pub token: String,
    pub password_hash: Option<String>,
    pub allow_download: bool,
    pub expires_at: Option<String>,
}

/// Public share metadata returned on `GET /api/v1/s/{token}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicShareInfo {
    pub token: String,
    pub node_name: String,
    pub node_kind: NodeKind,
    pub size_bytes: i64,
    pub mime: Option<String>,
    pub requires_password: bool,
    pub allow_download: bool,
    pub expires_at: Option<String>,
    pub download_url: String,
}

/// Storage quota summary for `GET /api/v1/me/storage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageQuota {
    pub user_id: i64,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub available_bytes: Option<i64>,
    pub usage_pct: Option<f64>,
}

/// Android media backup deduplication check item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCheckItem {
    pub media_id: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCheckRequest {
    pub items: Vec<BackupCheckItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCheckResponse {
    pub missing_media_ids: Vec<String>,
    pub existing_count: usize,
    pub missing_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WellKnownEndpoints {
    pub lan: Option<String>,
    pub tailscale: Option<String>,
    pub quick_tunnel: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WellKnownInfo {
    pub service: String,
    pub version: String,
    pub server_name: String,
    pub endpoints: WellKnownEndpoints,
    pub tus_max_chunk_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub setup_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetupRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairInitResponse {
    pub pairing_token: String,
    pub qr_payload: String,
    pub expires_at: String,
    pub ttl_seconds: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PairCompleteRequest {
    pub pairing_token: String,
    pub device_name: String,
    #[serde(default)]
    pub platform: DevicePlatform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairCompleteResponse {
    pub device: Device,
    pub device_token: String,
    pub user: User,
    pub well_known: WellKnownInfo,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateFolderRequest {
    pub parent_id: Option<i64>,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateNodeRequest {
    pub name: Option<String>,
    pub parent_id: Option<i64>,
    pub move_to_root: Option<bool>,
    pub starred: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CopyNodeRequest {
    pub target_parent_id: Option<i64>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DownloadZipRequest {
    pub node_ids: Vec<i64>,
    pub filename: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashPurgeResponse {
    pub deleted_nodes: i64,
    pub reclaimed_bytes: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateShareRequest {
    pub node_id: i64,
    pub password: Option<String>,
    #[serde(default = "default_true")]
    pub allow_download: bool,
    pub expires_at: Option<String>,
}

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
    pub role: UserRole,
    pub quota_bytes: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateUserRequest {
    pub password: Option<String>,
    pub role: Option<UserRole>,
    pub quota_bytes: Option<i64>,
    pub disabled: Option<bool>,
}

/// Request payload for `POST /api/v1/account/password`.
#[derive(Debug, Clone, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

/// Public session metadata returned by `GET /api/v1/account/sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub session_id: String,
    pub user_agent: String,
    pub ip_hint: String,
    pub created_at: String,
    pub last_seen_at: String,
    pub expires_at: String,
    pub is_current: bool,
}

/// Request payload for `POST /api/v1/auth/logout-all`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LogoutAllRequest {
    pub keep_current: Option<bool>,
}

/// Response payload for `POST /api/v1/auth/logout-all`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogoutAllResponse {
    pub revoked_sessions: u64,
}

/// Per-category storage breakdown for `GET /api/v1/account/storage-breakdown`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageBreakdown {
    pub images_bytes: i64,
    pub videos_bytes: i64,
    pub documents_bytes: i64,
    pub other_bytes: i64,
    pub trash_bytes: i64,
    pub total_used_bytes: i64,
    pub quota_bytes: i64,
}

/// Server-wide HDD and user quota allocation summary for `GET /api/v1/admin/storage-summary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminStorageSummary {
    pub total_hdd_bytes: i64,
    pub free_hdd_bytes: i64,
    pub allocated_quota_bytes: i64,
    pub total_used_bytes: i64,
    pub user_count: i64,
}

/// Response payload for `POST /api/v1/admin/users/{id}/revoke-sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokeSessionsResponse {
    pub revoked_sessions: u64,
}
