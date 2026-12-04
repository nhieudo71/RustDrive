//! Authentication helpers: Argon2id password hashing (4 GB RAM tuned),
//! session/device token generation, SHA-256 token hashing, and constant-time comparison.

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::AppError;

/// Argon2id memory cost in KiB (19 MiB), tuned for 4 GB RAM i7-620M hardware.
pub const ARGON2_M_COST_KIB: u32 = 19_456;
pub const ARGON2_T_COST: u32 = 2;
pub const ARGON2_P_COST: u32 = 1;

/// Validates username length (1..=64 trimmed) and rejects control characters.
pub fn validate_username(username: &str) -> Result<String, AppError> {
    let trimmed = username.trim();
    if trimmed.is_empty() || trimmed.len() > 64 || trimmed.chars().any(char::is_control) {
        return Err(AppError::bad_request(
            "INVALID_USERNAME",
            "Username must be 1..=64 characters with no control characters",
        ));
    }
    Ok(trimmed.to_string())
}

/// Validates password length (8..=128 bytes) per OpenAPI contract.
pub fn validate_password(password: &str) -> Result<(), AppError> {
    if password.len() < 8 || password.len() > 128 {
        return Err(AppError::bad_request(
            "INVALID_PASSWORD",
            "Password must be between 8 and 128 characters",
        ));
    }
    Ok(())
}

/// Hashes a password with Argon2id (`m=19456, t=2, p=1`).
pub fn hash_password(password: &str) -> Result<String, AppError> {
    let params = Params::new(ARGON2_M_COST_KIB, ARGON2_T_COST, ARGON2_P_COST, None)
        .map_err(|e| AppError::Internal(format!("argon2 params: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let salt = SaltString::generate(&mut OsRng);
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(format!("argon2 hash: {e}")))?;
    Ok(hash.to_string())
}

/// Verifies a plaintext password against a stored PHC-format Argon2 hash.
pub fn verify_password(password: &str, phc_hash: &str) -> Result<bool, AppError> {
    let parsed = PasswordHash::new(phc_hash)
        .map_err(|e| AppError::Internal(format!("invalid password hash: {e}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

/// Generates a 256-bit cryptographically random session token (64 hex chars).
pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Generates a random 16-character public session identifier (8 random bytes as hex).
pub fn generate_session_id() -> String {
    let mut bytes = [0u8; 8];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Generates a 256-bit cryptographically random revocable device bearer token.
pub fn generate_device_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("rd_dev_{}", hex::encode(bytes))
}

/// Computes the lowercase hex SHA-256 digest of a token (64 chars).
pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(digest)
}

/// Constant-time string comparison using `subtle::ConstantTimeEq`.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_hash_and_verify_roundtrip() {
        let hash = hash_password("correct-horse-battery").expect("hash password");
        assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(verify_password("correct-horse-battery", &hash).expect("verify right"));
        assert!(!verify_password("wrong-password", &hash).expect("verify wrong"));
    }

    #[test]
    fn token_hashing_and_constant_time_eq() {
        let tok = generate_session_token();
        assert_eq!(tok.len(), 64);
        let dev = generate_device_token();
        assert!(dev.starts_with("rd_dev_"));
        let h1 = hash_token(&dev);
        let h2 = hash_token(&dev);
        assert_eq!(h1.len(), 64);
        assert!(constant_time_eq(&h1, &h2));
        assert!(!constant_time_eq(&h1, &hash_token("other")));
    }

    #[test]
    fn validates_username_and_password_bounds() {
        assert!(validate_username("admin").is_ok());
        assert!(validate_username("  ").is_err());
        assert!(validate_username("bad\nname").is_err());
        assert!(validate_password("short").is_err());
        assert!(validate_password("longenough1").is_ok());
    }
}
