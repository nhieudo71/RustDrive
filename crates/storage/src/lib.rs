//! Content-addressed HDD blob storage, SSD upload staging, Range/ZIP streaming, and `fsck`.

pub mod blobs;
pub mod fsck;
pub mod stream;

use std::path::PathBuf;

use rustdrive_core::AppError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use blobs::{hash_file_sha256, StorageLayout, STREAM_BUFFER_BYTES};
pub use fsck::{run_storage_fsck, FsckBlobExpectation, FsckReport};
pub use stream::{open_blob_stream, parse_byte_range, stream_zip_entries, ZipEntrySource};

/// Metadata describing an immutable stored blob on the HDD pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobRef {
    pub uuid: String,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Storage-layer error variants for staging, streaming, and content-addressed blobs.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O failure: {0}")]
    Io(#[from] std::io::Error),

    #[error("blob not found: {0}")]
    BlobNotFound(String),

    #[error("chunk exceeds maximum allowed size ({limit} bytes)")]
    ChunkTooLarge { limit: u64 },

    #[error("upload offset mismatch: expected {expected}, got {actual}")]
    OffsetMismatch { expected: u64, actual: u64 },

    #[error("upload exceeds declared total length")]
    ExceedsTotalSize,

    #[error("upload stream interrupted at offset {persisted_offset}: {reason}")]
    StreamInterrupted {
        persisted_offset: u64,
        reason: String,
    },

    #[error("checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
}

impl From<StorageError> for AppError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::BlobNotFound(msg) => AppError::not_found("BLOB_NOT_FOUND", msg),
            StorageError::ChunkTooLarge { limit } => AppError::payload_too_large(
                "CHUNK_TOO_LARGE",
                format!("Chunk exceeds {limit} byte limit"),
            ),
            StorageError::OffsetMismatch { expected, actual } => AppError::conflict(
                "OFFSET_MISMATCH",
                format!("Upload-Offset mismatch: expected {expected}, got {actual}"),
            ),
            StorageError::ExceedsTotalSize => {
                AppError::conflict("EXCEEDS_TOTAL_SIZE", "Chunk exceeds Upload-Length")
            }
            StorageError::StreamInterrupted {
                persisted_offset,
                reason,
            } => AppError::bad_request(
                "STREAM_INTERRUPTED",
                format!("Upload stream interrupted at offset {persisted_offset}: {reason}"),
            ),
            StorageError::ChecksumMismatch { expected, actual } => AppError::Internal(format!(
                "blob checksum mismatch: expected {expected}, got {actual}"
            )),
            StorageError::Io(e) => AppError::Internal(format!("storage I/O error: {e}")),
        }
    }
}

/// Resolves the sharded two-level relative path (`aa/bb/<uuid>`) for a blob UUID.
pub fn sharded_blob_path(root: &std::path::Path, uuid: &str) -> PathBuf {
    let prefix_a = uuid.get(0..2).unwrap_or("00");
    let prefix_b = uuid.get(2..4).unwrap_or("00");
    root.join(prefix_a).join(prefix_b).join(uuid)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn builds_two_level_sharded_blob_path() {
        let p = sharded_blob_path(
            Path::new("/mnt/hdd/blobs"),
            "550e8400-e29b-41d4-a716-446655440000",
        );
        assert_eq!(
            p,
            Path::new("/mnt/hdd/blobs/55/0e/550e8400-e29b-41d4-a716-446655440000")
        );
    }
}
