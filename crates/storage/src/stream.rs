//! HTTP Range parser, partial blob stream reader, and zero-temp-disk `async_zip` streamer (Task 2.6).

use std::io::SeekFrom;
use std::path::{Path, PathBuf};

use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use futures_util::io::AsyncWriteExt as FuturesAsyncWriteExt;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt, DuplexStream};
use tokio_util::io::ReaderStream;

use crate::blobs::STREAM_BUFFER_BYTES;
use crate::StorageError;

/// Descriptor for a single file included in a streaming ZIP archive.
#[derive(Debug, Clone)]
pub struct ZipEntrySource {
    pub archive_path: String,
    pub disk_path: PathBuf,
    pub size_bytes: u64,
}

/// Error returned when an HTTP `Range` header is malformed or out of bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidRangeError;

/// Parses an HTTP `Range: bytes=...` header against `total_size`.
/// Supports `bytes=start-end`, `bytes=start-`, and `bytes=-suffix`.
/// Rejects multi-range specs, syntax errors, and 0-byte file ranges (`Err(InvalidRangeError)` -> 416).
pub fn parse_byte_range(header: &str, total_size: u64) -> Result<(u64, u64), InvalidRangeError> {
    let trimmed = header.trim();
    let spec = trimmed.strip_prefix("bytes=").ok_or(InvalidRangeError)?;
    if spec.is_empty() || spec.contains(',') {
        return Err(InvalidRangeError);
    }
    let (start_s, end_s) = spec.split_once('-').ok_or(InvalidRangeError)?;
    if total_size == 0 {
        return Err(InvalidRangeError);
    }

    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().map_err(|_| InvalidRangeError)?;
        if suffix == 0 {
            return Err(InvalidRangeError);
        }
        let start = total_size.saturating_sub(suffix);
        return Ok((start, total_size - 1));
    }

    let start: u64 = start_s.trim().parse().map_err(|_| InvalidRangeError)?;
    if start >= total_size {
        return Err(InvalidRangeError);
    }

    if end_s.is_empty() {
        return Ok((start, total_size - 1));
    }

    let end: u64 = end_s.trim().parse().map_err(|_| InvalidRangeError)?;
    if start > end {
        return Err(InvalidRangeError);
    }
    Ok((start, end.min(total_size - 1)))
}

/// Opens a blob file and returns a `ReaderStream` bounded to the full file or requested `(start, end)` range.
pub async fn open_blob_stream(
    path: &Path,
    range: Option<(u64, u64)>,
) -> Result<(u64, ReaderStream<tokio::io::Take<File>>), StorageError> {
    let mut file = match File::open(path).await {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(StorageError::BlobNotFound(path.display().to_string()));
        }
        Err(e) => return Err(StorageError::Io(e)),
    };
    let total_size = file.metadata().await?.len();

    let (offset, len) = match range {
        Some((start, end)) => (start, end - start + 1),
        None => (0, total_size),
    };
    if offset > 0 {
        file.seek(SeekFrom::Start(offset)).await?;
    }

    let limited = file.take(len);
    let stream = ReaderStream::with_capacity(limited, STREAM_BUFFER_BYTES);
    Ok((total_size, stream))
}

/// Streams multiple files as a ZIP archive directly over an in-memory duplex pipe (zero temp files).
pub fn stream_zip_entries(entries: Vec<ZipEntrySource>) -> ReaderStream<DuplexStream> {
    let (reader, writer) = tokio::io::duplex(256 * 1024);

    tokio::spawn(async move {
        let mut zip = ZipFileWriter::with_tokio(writer);
        let mut buf = vec![0u8; STREAM_BUFFER_BYTES];

        for entry in entries {
            let Ok(mut file) = File::open(&entry.disk_path).await else {
                continue;
            };
            let builder = ZipEntryBuilder::new(entry.archive_path.into(), Compression::Deflate);
            let Ok(mut entry_writer) = zip.write_entry_stream(builder).await else {
                break;
            };

            let mut write_failed = false;
            loop {
                match file.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        if entry_writer.write_all(&buf[..n]).await.is_err() {
                            write_failed = true;
                            break;
                        }
                    }
                    Err(_) => {
                        write_failed = true;
                        break;
                    }
                }
            }
            if write_failed {
                break;
            }
            if entry_writer.close().await.is_err() {
                break;
            }
        }

        let _ = zip.close().await;
    });

    ReaderStream::with_capacity(reader, STREAM_BUFFER_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_invalid_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-1023", 4096), Ok((0, 1023)));
        assert_eq!(parse_byte_range("bytes=1024-", 4096), Ok((1024, 4095)));
        assert_eq!(parse_byte_range("bytes=-256", 4096), Ok((3840, 4095)));
        assert_eq!(parse_byte_range("bytes=0-99999", 500), Ok((0, 499)));
        assert!(parse_byte_range("bytes=0-0", 0).is_err());
        assert!(parse_byte_range("bytes=500-600", 500).is_err());
        assert!(parse_byte_range("bytes=10-5", 500).is_err());
        assert!(parse_byte_range("bytes=0-1,2-3", 500).is_err());
    }
}
