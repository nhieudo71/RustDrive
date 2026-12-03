//! Storage integrity verification (`fsck`) comparing DB `blobs` vs HDD files (REQ-SEC-003).

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::blobs::{hash_file_sha256, StorageLayout};
use crate::StorageError;

#[derive(Debug, Clone)]
pub struct FsckBlobExpectation {
    pub id: i64,
    pub uuid: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub ref_count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FsckReport {
    pub checked_blobs: usize,
    pub missing_blobs: Vec<String>,
    pub corrupt_blobs: Vec<String>,
    pub stale_staging_files: Vec<String>,
    pub orphan_blob_files: Vec<String>,
    pub stale_tmp_files: Vec<String>,
    pub removed_files: usize,
}

/// Scans `blobs_dir` and `tmp_dir` against `expected_blobs` and `active_upload_ids`.
pub async fn run_storage_fsck(
    layout: &StorageLayout,
    expected_blobs: &[FsckBlobExpectation],
    active_upload_ids: &[String],
    verify_sha256: bool,
    repair: bool,
) -> Result<FsckReport, StorageError> {
    layout.ensure_dirs().await?;
    let mut report = FsckReport::default();

    let mut expected_map: HashSet<&str> = HashSet::with_capacity(expected_blobs.len());
    for blob in expected_blobs {
        expected_map.insert(blob.uuid.as_str());
        report.checked_blobs += 1;

        let path = layout.blob_path(&blob.uuid);
        match fs::metadata(&path).await {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                report.missing_blobs.push(blob.uuid.clone());
            }
            Err(e) => return Err(StorageError::Io(e)),
            Ok(meta) => {
                if meta.len() != blob.size_bytes {
                    report.corrupt_blobs.push(blob.uuid.clone());
                } else if verify_sha256 {
                    let (actual_sha, _) = hash_file_sha256(&path).await?;
                    if !actual_sha.eq_ignore_ascii_case(&blob.sha256) {
                        report.corrupt_blobs.push(blob.uuid.clone());
                    }
                }
            }
        }
    }

    // Walk blobs_dir for orphan files and stale .staging files.
    let mut stack: Vec<PathBuf> = vec![layout.blobs_dir.clone()];
    while let Some(dir) = stack.pop() {
        let mut rd = match fs::read_dir(&dir).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(StorageError::Io(e)),
        };
        while let Some(entry) = rd.next_entry().await? {
            let p = entry.path();
            let ft = entry.file_type().await?;
            if ft.is_dir() {
                stack.push(p);
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.ends_with(".staging") {
                report.stale_staging_files.push(p.display().to_string());
                if repair && fs::remove_file(&p).await.is_ok() {
                    report.removed_files += 1;
                }
            } else if !expected_map.contains(name) {
                report.orphan_blob_files.push(p.display().to_string());
                if repair && fs::remove_file(&p).await.is_ok() {
                    report.removed_files += 1;
                }
            }
        }
    }

    // Scan tmp_dir for stale .part files not linked to an active upload.
    let active_set: HashSet<&str> = active_upload_ids.iter().map(String::as_str).collect();
    let mut tmp_rd = fs::read_dir(&layout.tmp_dir).await?;
    while let Some(entry) = tmp_rd.next_entry().await? {
        let p = entry.path();
        if !entry.file_type().await?.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if let Some(upload_id) = name.strip_suffix(".part") {
            if !active_set.contains(upload_id) {
                report.stale_tmp_files.push(p.display().to_string());
                if repair && fs::remove_file(&p).await.is_ok() {
                    report.removed_files += 1;
                }
            }
        }
    }

    Ok(report)
}
