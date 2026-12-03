//! tus 1.0 protocol constants and `Upload-Metadata` parser.

use std::collections::HashMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use crate::error::AppError;

pub const TUS_VERSION: &str = "1.0.0";
/// 50 MiB max chunk per PATCH request for Cloudflare Quick Tunnel compatibility.
pub const MAX_TUS_CHUNK_BYTES: u64 = 50 * 1024 * 1024;

/// Parses a tus 1.0 `Upload-Metadata` header (`key base64val,key2 base64val2`).
pub fn parse_tus_metadata(header: &str) -> Result<HashMap<String, String>, AppError> {
    let mut map = HashMap::new();
    for pair in header.split(',') {
        let trimmed = pair.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, ' ');
        let key = parts.next().unwrap_or("").trim();
        if key.is_empty() {
            return Err(AppError::bad_request(
                "INVALID_TUS_METADATA",
                "Empty key in Upload-Metadata",
            ));
        }
        let val = if let Some(b64) = parts.next() {
            let decoded = STANDARD.decode(b64.trim()).map_err(|_| {
                AppError::bad_request(
                    "INVALID_TUS_METADATA",
                    format!("Invalid base64 value for key '{key}'"),
                )
            })?;
            String::from_utf8(decoded).map_err(|_| {
                AppError::bad_request(
                    "INVALID_TUS_METADATA",
                    format!("Non-UTF-8 value for key '{key}'"),
                )
            })?
        } else {
            String::new()
        };
        map.insert(key.to_string(), val);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tus_metadata_with_vietnamese_filename() {
        let fname_b64 = STANDARD.encode("Báo cáo 2026.pdf".as_bytes());
        let parent_b64 = STANDARD.encode(b"42");
        let header = format!("filename {fname_b64}, parent_id {parent_b64}");
        let parsed = parse_tus_metadata(&header).expect("parse metadata");
        assert_eq!(parsed.get("filename").unwrap(), "Báo cáo 2026.pdf");
        assert_eq!(parsed.get("parent_id").unwrap(), "42");
    }
}
