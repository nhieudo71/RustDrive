//! Shared API error response and domain error types.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical JSON error envelope matching `components/schemas/ErrorResponse` in OpenAPI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Core domain errors shared across RustDrive crates.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid node name: {0}")]
    InvalidNodeName(String),

    #[error("invalid relative path: {0}")]
    InvalidPath(String),

    #[error("resource not found: {0}")]
    NotFound(String),

    #[error("permission denied")]
    Forbidden,
}

/// Application-level error carrying semantic HTTP status and machine-readable code.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{code}: {message}")]
    BadRequest { code: String, message: String },

    #[error("{code}: {message}")]
    Unauthorized { code: String, message: String },

    #[error("{code}: {message}")]
    Forbidden { code: String, message: String },

    #[error("{code}: {message}")]
    NotFound { code: String, message: String },

    #[error("{code}: {message}")]
    Conflict { code: String, message: String },

    #[error("{code}: {message}")]
    Gone { code: String, message: String },

    #[error("{code}: {message}")]
    PreconditionFailed { code: String, message: String },

    #[error("{code}: {message}")]
    PayloadTooLarge { code: String, message: String },

    #[error("{code}: {message}")]
    UnsupportedMediaType { code: String, message: String },

    #[error("range not satisfiable for total size {total_size}")]
    RangeNotSatisfiable { total_size: u64 },

    #[error("{code}: {message}")]
    TooManyRequests {
        code: String,
        message: String,
        retry_after_secs: u64,
    },

    #[error("{code}: {message}")]
    InsufficientStorage { code: String, message: String },

    #[error("{code}: {message}")]
    ServiceUnavailable { code: String, message: String },

    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn bad_request(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::BadRequest {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn unauthorized(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Unauthorized {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn forbidden(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Forbidden {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn not_found(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::NotFound {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn conflict(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Conflict {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn gone(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Gone {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn precondition_failed(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::PreconditionFailed {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn payload_too_large(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::PayloadTooLarge {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn unsupported_media_type(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::UnsupportedMediaType {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn too_many_requests(
        code: impl Into<String>,
        message: impl Into<String>,
        retry_after_secs: u64,
    ) -> Self {
        Self::TooManyRequests {
            code: code.into(),
            message: message.into(),
            retry_after_secs,
        }
    }

    pub fn insufficient_storage(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::InsufficientStorage {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn service_unavailable(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::ServiceUnavailable {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn status_code_u16(&self) -> u16 {
        match self {
            Self::BadRequest { .. } => 400,
            Self::Unauthorized { .. } => 401,
            Self::Forbidden { .. } => 403,
            Self::NotFound { .. } => 404,
            Self::Conflict { .. } => 409,
            Self::Gone { .. } => 410,
            Self::PreconditionFailed { .. } => 412,
            Self::PayloadTooLarge { .. } => 413,
            Self::UnsupportedMediaType { .. } => 415,
            Self::RangeNotSatisfiable { .. } => 416,
            Self::TooManyRequests { .. } => 429,
            Self::InsufficientStorage { .. } => 507,
            Self::ServiceUnavailable { .. } => 503,
            Self::Internal(_) => 500,
        }
    }

    pub fn to_error_response(&self) -> ErrorResponse {
        match self {
            Self::BadRequest { code, message }
            | Self::Unauthorized { code, message }
            | Self::Forbidden { code, message }
            | Self::NotFound { code, message }
            | Self::Conflict { code, message }
            | Self::Gone { code, message }
            | Self::PreconditionFailed { code, message }
            | Self::PayloadTooLarge { code, message }
            | Self::UnsupportedMediaType { code, message }
            | Self::TooManyRequests { code, message, .. }
            | Self::InsufficientStorage { code, message }
            | Self::ServiceUnavailable { code, message } => ErrorResponse {
                code: code.clone(),
                message: message.clone(),
                details: None,
            },
            Self::RangeNotSatisfiable { total_size } => ErrorResponse {
                code: "RANGE_NOT_SATISFIABLE".to_string(),
                message: format!("Requested byte range not satisfiable (size={total_size})"),
                details: None,
            },
            Self::Internal(_) => ErrorResponse {
                code: "INTERNAL_ERROR".to_string(),
                message: "Internal server error".to_string(),
                details: None,
            },
        }
    }
}

impl From<DomainError> for AppError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::InvalidNodeName(msg) => {
                Self::bad_request("INVALID_NODE_NAME", format!("Invalid node name: {msg}"))
            }
            DomainError::InvalidPath(msg) => {
                Self::bad_request("INVALID_PATH", format!("Invalid path: {msg}"))
            }
            DomainError::NotFound(msg) => Self::not_found("NOT_FOUND", msg),
            DomainError::Forbidden => Self::forbidden("FORBIDDEN", "Permission denied"),
        }
    }
}
