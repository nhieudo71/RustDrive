//! Two-tier SSD `tmp/` -> HDD `blobs/` streaming writer & atomic finalization (Task 2.5).

use std::io::SeekFrom;
use std::path::{Path, PathBuf};

use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use sha2::{Digest, Sha256};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufWriter};

use crate::{sharded_blob_path, StorageError};

/// Fixed 64 KiB streaming I/O buffer to keep peak server RAM <= 80 MB.
pub const STREAM_BUFFER_BYTES: usize = 64 * 1024;

/// Manages SSD staging (`tmp/`) and sharded HDD content-addressed blobs (`blobs/`).
#[derive(Debug, Clone)]
pub struct StorageLayout {
    pub tmp_dir: PathBuf,
    pub blobs_dir: PathBuf,
    pub max_chunk_bytes: u64,
}

impl StorageLayout {
    pub fn new(
        tmp_dir: impl Into<PathBuf>,
        blobs_dir: impl Into<PathBuf>,
        max_chunk_bytes: u64,
    ) -> Self {
        Self {
            tmp_dir: tmp_dir.into(),
            blobs_dir: blobs_dir.into(),
            max_chunk_bytes,
        }
    }

    pub async fn ensure_dirs(&self) -> Result<(), StorageError> {
        fs::create_dir_all(&self.tmp_dir).await?;
        fs::create_dir_all(&self.blobs_dir).await?;
        Ok(())
    }

    pub fn part_path(&self, upload_id: &str) -> PathBuf {
        self.tmp_dir.join(format!("{upload_id}.part"))
    }

    pub fn blob_path(&self, uuid: &str) -> PathBuf {
        sharded_blob_path(&self.blobs_dir, uuid)
    }

    pub async fn create_part_file(&self, upload_id: &str) -> Result<PathBuf, StorageError> {
        self.ensure_dirs().await?;
        let path = self.part_path(upload_id);
        File::create(&path).await?;
        Ok(path)
    }

    pub async fn delete_part_file(&self, upload_id: &str) -> Result<(), StorageError> {
        let path = self.part_path(upload_id);
        match fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(StorageError::Io(e)),
        }
    }

    pub async fn delete_blob(&self, uuid: &str) -> Result<bool, StorageError> {
        let path = self.blob_path(uuid);
        match fs::remove_file(&path).await {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(StorageError::Io(e)),
        }
    }

    /// Appends a streamed chunk to `tmp/{upload_id}.part` with a 64 KiB `BufWriter`,
    /// enforcing `max_chunk_bytes` (50 MiB -> 413), `expected_offset` (409), and `total_size`.
    /// On stream interruption, flushes and syncs already-written bytes so `HEAD` resume stays exact.
    #[allow(clippy::too_many_arguments)]
    pub async fn append_chunk_stream<S, E>(
        &self,
        part_path: &Path,
        req_offset: u64,
        expected_offset: u64,
        total_size: u64,
        declared_content_length: Option<u64>,
        mut stream: S,
    ) -> Result<u64, StorageError>
    where
        S: Stream<Item = Result<Bytes, E>> + Unpin,
        E: std::fmt::Display,
    {
        if req_offset != expected_offset {
            return Err(StorageError::OffsetMismatch {
                expected: expected_offset,
                actual: req_offset,
            });
        }
        if let Some(cl) = declared_content_length {
            if cl > self.max_chunk_bytes {
                return Err(StorageError::ChunkTooLarge {
                    limit: self.max_chunk_bytes,
                });
            }
            if expected_offset.saturating_add(cl) > total_size {
                return Err(StorageError::ExceedsTotalSize);
            }
        }

        let mut file = OpenOptions::new().write(true).open(part_path).await?;
        file.seek(SeekFrom::Start(expected_offset)).await?;

        let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, file);
        let mut chunk_written: u64 = 0;

        while let Some(item) = stream.next().await {
            match item {
                Ok(bytes) => {
                    let len = bytes.len() as u64;
                    if chunk_written.saturating_add(len) > self.max_chunk_bytes {
                        let _ = writer.flush().await;
                        let _ = writer.get_ref().sync_all().await;
                        return Err(StorageError::ChunkTooLarge {
                            limit: self.max_chunk_bytes,
                        });
                    }
                    if expected_offset
                        .saturating_add(chunk_written)
                        .saturating_add(len)
                        > total_size
                    {
                        let _ = writer.flush().await;
                        let _ = writer.get_ref().sync_all().await;
                        return Err(StorageError::ExceedsTotalSize);
                    }
                    writer.write_all(&bytes).await?;
                    chunk_written = chunk_written.saturating_add(len);
                }
                Err(err) => {
                    let _ = writer.flush().await;
                    let _ = writer.get_ref().sync_all().await;
                    return Err(StorageError::StreamInterrupted {
                        persisted_offset: expected_offset.saturating_add(chunk_written),
                        reason: err.to_string(),
                    });
                }
            }
        }

        writer.flush().await?;
        writer.get_ref().sync_all().await?;
        Ok(expected_offset.saturating_add(chunk_written))
    }

    /// Finalizes a completed `.part` file on SSD into sharded HDD `blobs/{u0..2}/{u2..4}/{uuid}`
    /// via atomic staging (`{uuid}.staging` -> `flush` -> `sync_all` -> `rename`) and computes SHA-256.
    pub async fn finalize_part_to_blob(
        &self,
        part_path: &Path,
        blob_uuid: &str,
    ) -> Result<(PathBuf, String, u64), StorageError> {
        let dst = self.blob_path(blob_uuid);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).await?;
        }

        let staging = dst.with_extension("staging");
        let mut reader = File::open(part_path).await?;
        let writer_file = File::create(&staging).await?;
        let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, writer_file);
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; STREAM_BUFFER_BYTES];
        let mut total_bytes: u64 = 0;

        loop {
            let n = reader.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            writer.write_all(&buf[..n]).await?;
            total_bytes = total_bytes.saturating_add(n as u64);
        }

        writer.flush().await?;
        writer.get_ref().sync_all().await?;
        drop(writer);
        drop(reader);

        fs::rename(&staging, &dst).await?;
        match fs::remove_file(part_path).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(StorageError::Io(e)),
        }

        let sha256 = hex::encode(hasher.finalize());
        Ok((dst, sha256, total_bytes))
    }
}

/// Computes lowercase hex SHA-256 for an existing file using 64 KiB streaming reads.
pub async fn hash_file_sha256(path: &Path) -> Result<(String, u64), StorageError> {
    let mut file = File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; STREAM_BUFFER_BYTES];
    let mut total: u64 = 0;
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }
    Ok((hex::encode(hasher.finalize()), total))
}
