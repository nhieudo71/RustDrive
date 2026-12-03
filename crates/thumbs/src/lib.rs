//! Lazy WebP thumbnail generation (single `nice 19` worker + bounded `mpsc`) and SSD cache.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};

/// Bounded thumbnail job queue depth to protect 4 GB RAM laptops under burst loads.
pub const THUMB_QUEUE_CAPACITY: usize = 64;

/// Supported thumbnail dimensions for grid cards and preview headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThumbnailSize {
    Small256,
    Medium512,
}

impl ThumbnailSize {
    /// Maximum edge length in pixels.
    pub const fn max_edge_px(self) -> u32 {
        match self {
            Self::Small256 => 256,
            Self::Medium512 => 512,
        }
    }

    pub fn from_edge_px(px: u32) -> Option<Self> {
        match px {
            256 => Some(Self::Small256),
            512 => Some(Self::Medium512),
            _ => None,
        }
    }
}

/// Errors produced during thumbnail decoding or WebP encoding.
#[derive(Debug, Error)]
pub enum ThumbError {
    #[error("unsupported media type: {0}")]
    UnsupportedMime(String),

    #[error("thumbnail generation failed: {0}")]
    EncodeFailed(String),

    #[error("thumbnail queue full or unavailable")]
    QueueBusy,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Returns whether a MIME type can produce a lazy WebP thumbnail in MVP v1.0 (images only).
pub fn is_thumbnailable_mime(mime: &str) -> bool {
    let base = mime.split(';').next().unwrap_or(mime).trim();
    matches!(
        base.to_ascii_lowercase().as_str(),
        "image/jpeg" | "image/jpg" | "image/png" | "image/webp" | "image/gif"
    )
}

/// Resolves the SSD cache path `thumbs_dir/{blob_uuid}_{size}.webp`.
pub fn thumb_cache_path(thumbs_dir: &Path, blob_uuid: &str, size: ThumbnailSize) -> PathBuf {
    thumbs_dir.join(format!("{blob_uuid}_{}.webp", size.max_edge_px()))
}

struct ThumbJob {
    blob_uuid: String,
    blob_path: PathBuf,
    size: ThumbnailSize,
    reply: oneshot::Sender<Result<Vec<u8>, ThumbError>>,
}

/// Single-worker bounded thumbnail generator backed by SSD WebP cache.
#[derive(Clone)]
pub struct ThumbnailService {
    thumbs_dir: Arc<PathBuf>,
    tx: mpsc::Sender<ThumbJob>,
}

impl ThumbnailService {
    /// Spawns the single dedicated thumbnail worker thread (`nice 19` on Unix).
    pub fn new(thumbs_dir: impl Into<PathBuf>) -> Self {
        let thumbs_dir = Arc::new(thumbs_dir.into());
        let _ = std::fs::create_dir_all(&*thumbs_dir);

        let (tx, mut rx) = mpsc::channel::<ThumbJob>(THUMB_QUEUE_CAPACITY);
        let worker_dir = Arc::clone(&thumbs_dir);

        std::thread::Builder::new()
            .name("rustdrive-thumb-worker".to_string())
            .spawn(move || {
                #[cfg(unix)]
                unsafe {
                    libc::nice(19);
                }

                let mut resizer = Resizer::new();
                while let Some(job) = rx.blocking_recv() {
                    let result = process_job(&worker_dir, &mut resizer, &job);
                    let _ = job.reply.send(result);
                }
            })
            .expect("spawn thumbnail worker thread");

        Self { thumbs_dir, tx }
    }

    pub fn cache_path(&self, blob_uuid: &str, size: ThumbnailSize) -> PathBuf {
        thumb_cache_path(&self.thumbs_dir, blob_uuid, size)
    }

    /// Serves thumbnail bytes from SSD cache immediately on hit, or enqueues generation
    /// on the single `nice 19` worker on miss. Never touches HDD `blob_path` on cache hit.
    pub async fn get_or_generate(
        &self,
        blob_uuid: &str,
        blob_path: PathBuf,
        mime: &str,
        size: ThumbnailSize,
    ) -> Result<Vec<u8>, ThumbError> {
        if !is_thumbnailable_mime(mime) {
            return Err(ThumbError::UnsupportedMime(mime.to_string()));
        }

        let cache = self.cache_path(blob_uuid, size);
        if let Ok(bytes) = tokio::fs::read(&cache).await {
            return Ok(bytes);
        }

        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(ThumbJob {
                blob_uuid: blob_uuid.to_string(),
                blob_path,
                size,
                reply: reply_tx,
            })
            .await
            .map_err(|_| ThumbError::QueueBusy)?;

        reply_rx.await.map_err(|_| ThumbError::QueueBusy)?
    }
}

fn process_job(
    thumbs_dir: &Path,
    resizer: &mut Resizer,
    job: &ThumbJob,
) -> Result<Vec<u8>, ThumbError> {
    let cache = thumb_cache_path(thumbs_dir, &job.blob_uuid, job.size);
    if let Ok(existing) = std::fs::read(&cache) {
        return Ok(existing);
    }

    std::fs::create_dir_all(thumbs_dir)?;
    let webp_bytes = generate_webp_thumbnail(&job.blob_path, job.size, resizer)?;

    let tmp_path = thumbs_dir.join(format!(
        ".{}_{}.{}.tmp",
        job.blob_uuid,
        job.size.max_edge_px(),
        std::process::id()
    ));
    std::fs::write(&tmp_path, &webp_bytes)?;
    std::fs::rename(&tmp_path, &cache)?;

    Ok(webp_bytes)
}

fn fit_dimensions(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (1, 1);
    }
    if width <= max_edge && height <= max_edge {
        return (width, height);
    }
    if width >= height {
        let new_h = ((height as u64 * max_edge as u64) / width as u64).max(1) as u32;
        (max_edge, new_h)
    } else {
        let new_w = ((width as u64 * max_edge as u64) / height as u64).max(1) as u32;
        (new_w, max_edge)
    }
}

fn generate_webp_thumbnail(
    src_path: &Path,
    size: ThumbnailSize,
    resizer: &mut Resizer,
) -> Result<Vec<u8>, ThumbError> {
    let reader = ImageReader::open(src_path)?
        .with_guessed_format()
        .map_err(|e| ThumbError::EncodeFailed(format!("guess image format: {e}")))?;
    let decoded = reader
        .decode()
        .map_err(|e| ThumbError::EncodeFailed(format!("decode image: {e}")))?;

    let src_w = decoded.width();
    let src_h = decoded.height();
    let (dst_w, dst_h) = fit_dimensions(src_w, src_h, size.max_edge_px());

    let out_img: DynamicImage = if dst_w == src_w && dst_h == src_h {
        DynamicImage::ImageRgba8(decoded.to_rgba8())
    } else {
        let rgba = decoded.to_rgba8();
        let src_image = Image::from_vec_u8(src_w, src_h, rgba.into_raw(), PixelType::U8x4)
            .map_err(|e| ThumbError::EncodeFailed(format!("wrap src pixels: {e}")))?;
        let mut dst_image = Image::new(dst_w, dst_h, PixelType::U8x4);
        let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
        resizer
            .resize(&src_image, &mut dst_image, &options)
            .map_err(|e| ThumbError::EncodeFailed(format!("resize image: {e}")))?;

        let out_rgba = RgbaImage::from_raw(dst_w, dst_h, dst_image.into_vec())
            .ok_or_else(|| ThumbError::EncodeFailed("invalid resized buffer".to_string()))?;
        DynamicImage::ImageRgba8(out_rgba)
    };

    let mut webp_buf = Vec::new();
    out_img
        .write_to(&mut Cursor::new(&mut webp_buf), ImageFormat::WebP)
        .map_err(|e| ThumbError::EncodeFailed(format!("encode webp: {e}")))?;

    Ok(webp_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use tempfile::TempDir;

    #[test]
    fn checks_thumbnailable_mimes_and_sizes() {
        assert!(is_thumbnailable_mime("image/jpeg"));
        assert!(is_thumbnailable_mime("image/png"));
        assert!(is_thumbnailable_mime("image/webp"));
        assert!(is_thumbnailable_mime("image/gif"));
        assert!(!is_thumbnailable_mime("video/mp4"));
        assert!(!is_thumbnailable_mime("application/pdf"));
        assert_eq!(ThumbnailSize::Small256.max_edge_px(), 256);
        assert_eq!(ThumbnailSize::Medium512.max_edge_px(), 512);
    }

    #[tokio::test]
    async fn generates_webp_and_serves_from_ssd_cache_without_hdd_read() {
        let dir = TempDir::new().expect("temp dir");
        let thumbs_dir = dir.path().join("thumbs");
        let blob_path = dir.path().join("source.png");

        // Create a 800x400 PNG image
        let img = RgbaImage::from_pixel(800, 400, Rgba([20, 120, 220, 255]));
        DynamicImage::ImageRgba8(img)
            .save_with_format(&blob_path, ImageFormat::Png)
            .expect("save test png");

        let svc = ThumbnailService::new(&thumbs_dir);
        let blob_uuid = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

        // Cache miss: reads source PNG, encodes WebP, caches on SSD
        let bytes1 = svc
            .get_or_generate(
                blob_uuid,
                blob_path.clone(),
                "image/png",
                ThumbnailSize::Small256,
            )
            .await
            .expect("generate thumb");
        assert!(bytes1.starts_with(b"RIFF") && &bytes1[8..12] == b"WEBP");

        // Verify resized dimensions (800x400 -> 256x128)
        let decoded = image::load_from_memory(&bytes1).expect("decode webp");
        assert_eq!(decoded.width(), 256);
        assert_eq!(decoded.height(), 128);

        // Delete HDD source blob to prove cache hit reads directly from SSD!
        std::fs::remove_file(&blob_path).expect("remove source");
        let bytes2 = svc
            .get_or_generate(blob_uuid, blob_path, "image/png", ThumbnailSize::Small256)
            .await
            .expect("cache hit from ssd");
        assert_eq!(bytes1, bytes2);
    }
}
