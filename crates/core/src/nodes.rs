//! Virtual node name/path validation (anti-traversal + Vietnamese UTF-8),
//! cursor encoding, and MIME helpers (Task 2.4).

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, DomainError};
use crate::models::{NodeCursor, NodeKind, NodeSortField, SortOrder};

/// Validates a file or folder name against filesystem, SQLite, and path traversal constraints.
///
/// Rejects:
/// - Empty or whitespace-only names
/// - Names exceeding 255 UTF-8 bytes
/// - Reserved `.` and `..`
/// - Path separators `/` and `\`
/// - Null bytes (`\0`) and any Unicode/ASCII control characters (`\r`, `\n`, `\t`, etc.)
/// - Literal `..` combined with traversal markers or URL-encoded `%2e%2e`? (note `/` and `\` are already rejected,
///   and `.` / `..` are rejected; normal filenames like `report..v2.pdf` are allowed unless strictly `..`)
///
/// Preserves valid Vietnamese UTF-8 diacritics (e.g. `"Báo cáo tài chính 2026.pdf"`).
pub fn validate_node_name(name: &str) -> Result<(), DomainError> {
    if name.is_empty()
        || name.trim().is_empty()
        || name.len() > 255
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.chars().any(char::is_control)
    {
        return Err(DomainError::InvalidNodeName(name.to_string()));
    }
    Ok(())
}

/// Validates a multi-segment relative path (e.g. inside ZIP entries or client subpaths).
/// Rejects absolute paths, empty segments, `.` / `..`, backslashes, null bytes, and control chars.
pub fn validate_relative_path(path: &str) -> Result<Vec<String>, DomainError> {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') || path.contains('\0') {
        return Err(DomainError::InvalidPath(path.to_string()));
    }
    let mut segments = Vec::new();
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(DomainError::InvalidPath(path.to_string()));
        }
        validate_node_name(seg).map_err(|_| DomainError::InvalidPath(path.to_string()))?;
        segments.push(seg.to_string());
    }
    if segments.is_empty() {
        return Err(DomainError::InvalidPath(path.to_string()));
    }
    Ok(segments)
}

/// Returns whether a MIME type supports lazy WebP thumbnail generation in MVP v1.0.
pub fn is_image_thumb_mime(mime: &str) -> bool {
    let base = mime.split(';').next().unwrap_or(mime).trim();
    matches!(
        base.to_ascii_lowercase().as_str(),
        "image/jpeg" | "image/jpg" | "image/png" | "image/webp" | "image/gif"
    )
}

/// Opaque cursor supporting keyset pagination across different sort modes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageCursor {
    pub sort: NodeSortField,
    pub order: SortOrder,
    pub kind: NodeKind,
    pub name: String,
    pub updated_at: String,
    pub size_bytes: i64,
    pub id: i64,
}

impl PageCursor {
    pub fn encode(&self) -> Result<String, AppError> {
        let json = serde_json::to_vec(self)
            .map_err(|e| AppError::Internal(format!("encode cursor: {e}")))?;
        Ok(URL_SAFE_NO_PAD.encode(json))
    }

    pub fn decode(raw: &str) -> Result<Self, AppError> {
        let bytes = URL_SAFE_NO_PAD
            .decode(raw)
            .map_err(|_| AppError::bad_request("INVALID_CURSOR", "Malformed pagination cursor"))?;
        serde_json::from_slice(&bytes)
            .map_err(|_| AppError::bad_request("INVALID_CURSOR", "Malformed pagination cursor"))
    }
}

/// Encodes legacy `NodeCursor` into URL-safe base64.
pub fn encode_node_cursor(cursor: &NodeCursor) -> Result<String, AppError> {
    let json = serde_json::to_vec(cursor)
        .map_err(|e| AppError::Internal(format!("encode cursor: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(json))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn accepts_vietnamese_unicode_and_rejects_traversal() {
        assert!(validate_node_name("Báo cáo tài chính 2026.pdf").is_ok());
        assert!(validate_node_name("Ảnh đẹp Đà Lạt — Tháng 12.jpg").is_ok());
        assert!(validate_node_name("Dự án tiếng Việt (bản cuối).docx").is_ok());

        for bad in [
            "",
            "   ",
            ".",
            "..",
            "../etc/passwd",
            "..\\windows\\system32",
            "a/b",
            "a\\b",
            "bad\0name.txt",
            "bad\nname.txt",
            "bad\rname.txt",
            &"a".repeat(256),
        ] {
            assert!(validate_node_name(bad).is_err(), "should reject {bad:?}");
        }

        assert!(validate_relative_path("Tài liệu/Năm 2026/Báo cáo.pdf").is_ok());
        assert!(validate_relative_path("/etc/passwd").is_err());
        assert!(validate_relative_path("a/../b").is_err());
        assert!(validate_relative_path("a/./b").is_err());
        assert!(validate_relative_path("a\\b").is_err());
    }

    proptest! {
        #[test]
        fn prop_rejects_any_name_with_separator_or_null_or_control(
            prefix in "[a-zA-Z0-9 _-]{0,20}",
            bad_char in prop_oneof![Just('/'), Just('\\'), Just('\0'), Just('\n'), Just('\r'), Just('\t')],
            suffix in "[a-zA-Z0-9 _-]{0,20}",
        ) {
            let candidate = format!("{prefix}{bad_char}{suffix}");
            prop_assert!(validate_node_name(&candidate).is_err());
        }

        #[test]
        fn prop_rejects_traversal_relative_paths(
            a in "[a-zA-Z0-9_-]{1,12}",
            b in "[a-zA-Z0-9_-]{1,12}",
        ) {
            let p1 = format!("../{a}");
            let p2 = format!("{a}/../{b}");
            let p3 = format!("{a}/..\\{b}");
            let p4 = format!("/{a}/{b}");
            let p5 = format!("{a}/{b}\0.txt");
            prop_assert!(validate_relative_path(&p1).is_err());
            prop_assert!(validate_relative_path(&p2).is_err());
            prop_assert!(validate_relative_path(&p3).is_err());
            prop_assert!(validate_relative_path(&p4).is_err());
            prop_assert!(validate_relative_path(&p5).is_err());
        }

        #[test]
        fn prop_accepts_safe_unicode_names(
            base in "[\\p{L}0-9 _()-]{1,40}",
            ext in "(pdf|jpg|txt|docx)",
        ) {
            let trimmed = base.trim();
            prop_assume!(!trimmed.is_empty());
            let name = format!("{trimmed}.{ext}");
            if name.len() <= 255 {
                prop_assert!(validate_node_name(&name).is_ok());
            }
        }
    }
}
