//! Public share link token generation & expiration checks (Task 2.10).

use argon2::password_hash::rand_core::OsRng;
use chrono::{DateTime, Utc};
use rand::RngCore;

/// Generates a random public share token (>= 16 chars, 32 hex chars = 128-bit entropy).
pub fn generate_share_token() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Checks if an optional `expires_at` RFC3339 timestamp has elapsed.
pub fn is_share_expired(expires_at: Option<&str>, now: DateTime<Utc>) -> bool {
    let Some(raw) = expires_at else {
        return false;
    };
    match DateTime::parse_from_rfc3339(raw) {
        Ok(dt) => now >= dt.with_timezone(&Utc),
        Err(_) => true,
    }
}

/// Canonical relative share inspection URL (`/api/v1/s/{token}`).
pub fn build_share_url(token: &str) -> String {
    format!("/api/v1/s/{token}")
}

/// Canonical relative share download URL (`/api/v1/s/{token}?download=true`).
pub fn build_download_url(token: &str) -> String {
    format!("/api/v1/s/{token}?download=true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_token_and_expiry_checks() {
        let tok = generate_share_token();
        assert!(tok.len() >= 16);

        let now = DateTime::parse_from_rfc3339("2026-12-03T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!is_share_expired(None, now));
        assert!(!is_share_expired(Some("2026-12-04T00:00:00Z"), now));
        assert!(is_share_expired(Some("2026-12-03T11:59:59Z"), now));
    }
}
