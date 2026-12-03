//! Single-use 5-minute QR pairing token generation & device validation (Task 2.3).

use argon2::password_hash::rand_core::OsRng;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::auth::hash_token;
use crate::error::AppError;
use crate::models::WellKnownEndpoints;

/// Single-use QR pairing token lifetime: 5 minutes (300 seconds).
pub const PAIRING_TTL_SECONDS: i64 = 300;

/// Structured QR payload serialized as JSON inside `PairInitResponse.qr_payload`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrPairingPayload {
    pub service: String,
    pub pairing_token: String,
    pub expires_at: String,
    pub endpoints: WellKnownEndpoints,
}

/// Generates a high-entropy single-use pairing token `(raw_token, sha256_hash)` and expiration timestamp.
pub fn generate_pairing_token(now: DateTime<Utc>) -> (String, String, String) {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    let raw = format!("rd_pair_{}", hex::encode(bytes));
    let hash = hash_token(&raw);
    let expires_at =
        (now + Duration::seconds(PAIRING_TTL_SECONDS)).to_rfc3339_opts(SecondsFormat::Secs, true);
    (raw, hash, expires_at)
}

/// Builds the JSON payload string embedded into the admin web QR code.
pub fn build_qr_payload(
    endpoints: &WellKnownEndpoints,
    pairing_token: &str,
    expires_at: &str,
) -> Result<String, AppError> {
    let payload = QrPairingPayload {
        service: "rustdrive".to_string(),
        pairing_token: pairing_token.to_string(),
        expires_at: expires_at.to_string(),
        endpoints: endpoints.clone(),
    };
    serde_json::to_string(&payload)
        .map_err(|e| AppError::Internal(format!("serialize qr payload: {e}")))
}

/// Validates whether a pairing token row is still single-use and within its 5-minute TTL.
pub fn validate_pairing_token_state(
    used_at: Option<&str>,
    expires_at: &str,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    if used_at.is_some() {
        return Err(AppError::gone(
            "PAIRING_TOKEN_USED",
            "Pairing token has already been used",
        ));
    }
    let exp = DateTime::parse_from_rfc3339(expires_at)
        .map_err(|e| AppError::Internal(format!("invalid pairing expiry timestamp: {e}")))?
        .with_timezone(&Utc);
    if now >= exp {
        return Err(AppError::gone(
            "PAIRING_TOKEN_EXPIRED",
            "Pairing token has expired",
        ));
    }
    Ok(())
}

/// Validates a client device display name (`1..=128` chars, no control characters).
pub fn validate_device_name(name: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(char::is_control) {
        return Err(AppError::bad_request(
            "INVALID_DEVICE_NAME",
            "Device name must be 1..=128 characters with no control characters",
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_token_ttl_and_single_use_checks() {
        let now = Utc::now();
        let (raw, hash, exp) = generate_pairing_token(now);
        assert!(raw.starts_with("rd_pair_"));
        assert_eq!(hash.len(), 64);

        assert!(validate_pairing_token_state(None, &exp, now + Duration::seconds(60)).is_ok());

        let err_used = validate_pairing_token_state(
            Some("2026-12-03T00:00:00Z"),
            &exp,
            now + Duration::seconds(10),
        )
        .expect_err("used token must fail");
        assert_eq!(err_used.status_code_u16(), 410);

        let err_expired = validate_pairing_token_state(
            None,
            &exp,
            now + Duration::seconds(PAIRING_TTL_SECONDS + 1),
        )
        .expect_err("expired token must fail");
        assert_eq!(err_expired.status_code_u16(), 410);
    }
}
