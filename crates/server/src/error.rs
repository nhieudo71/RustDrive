//! Axum error wrapper converting domain, DB, storage, thumbnail, and sysmon errors
//! into canonical OpenAPI `ErrorResponse` JSON responses.

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rustdrive_core::{AppError, DomainError};
use rustdrive_db::DbError;
use rustdrive_storage::StorageError;
use rustdrive_sysmon::SysmonError;
use rustdrive_thumbs::ThumbError;

pub struct ApiError(pub AppError);

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        Self(err)
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        Self(err.into())
    }
}

impl From<DbError> for ApiError {
    fn from(err: DbError) -> Self {
        Self(err.into())
    }
}

impl From<StorageError> for ApiError {
    fn from(err: StorageError) -> Self {
        Self(err.into())
    }
}

impl From<ThumbError> for ApiError {
    fn from(err: ThumbError) -> Self {
        let app = match err {
            ThumbError::UnsupportedMime(m) => AppError::unsupported_media_type(
                "UNSUPPORTED_MEDIA_TYPE",
                format!("Thumbnail generation unsupported for MIME type '{m}'"),
            ),
            ThumbError::QueueBusy => AppError::service_unavailable(
                "THUMB_QUEUE_BUSY",
                "Thumbnail worker queue is busy; retry shortly",
            ),
            ThumbError::EncodeFailed(msg) => AppError::Internal(msg),
            ThumbError::Io(e) => AppError::Internal(format!("thumbnail I/O: {e}")),
        };
        Self(app)
    }
}

impl From<SysmonError> for ApiError {
    fn from(err: SysmonError) -> Self {
        let app = match err {
            SysmonError::SensorUnavailable(msg) => {
                AppError::service_unavailable("SENSOR_UNAVAILABLE", msg)
            }
            SysmonError::AlertDispatch(msg) => {
                AppError::service_unavailable("ALERT_DISPATCH_FAILED", msg)
            }
        };
        Self(app)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let err = self.0;
        let status = StatusCode::from_u16(err.status_code_u16())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!(error = %err, "internal server error");
        }

        let body = Json(err.to_error_response());
        let mut resp = (status, body).into_response();

        match err {
            AppError::TooManyRequests {
                retry_after_secs, ..
            } => {
                if let Ok(hv) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                    resp.headers_mut().insert(header::RETRY_AFTER, hv);
                }
            }
            AppError::RangeNotSatisfiable { total_size } => {
                resp.headers_mut()
                    .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                if let Ok(hv) = HeaderValue::from_str(&format!("bytes */{total_size}")) {
                    resp.headers_mut().insert(header::CONTENT_RANGE, hv);
                }
            }
            _ => {}
        }

        resp
    }
}
