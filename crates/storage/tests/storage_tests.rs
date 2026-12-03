use bytes::Bytes;
use futures_util::stream;
use rustdrive_storage::{
    hash_file_sha256, open_blob_stream, run_storage_fsck, stream_zip_entries, FsckBlobExpectation,
    StorageError, StorageLayout, ZipEntrySource,
};
use tempfile::TempDir;
use tokio::io::AsyncReadExt;
use tokio_util::io::StreamReader;

#[tokio::test]
async fn tus_chunk_streaming_zero_byte_50mb_limit_and_fsck() {
    let dir = TempDir::new().expect("temp dir");
    let layout = StorageLayout::new(
        dir.path().join("tmp"),
        dir.path().join("blobs"),
        1024, // 1 KiB test limit
    );
    layout.ensure_dirs().await.expect("ensure dirs");

    // 1. 0-byte upload finalizes cleanly
    let zero_part = layout
        .create_part_file("zero-up")
        .await
        .expect("create zero");
    let (dst, sha, sz) = layout
        .finalize_part_to_blob(&zero_part, "00000000-0000-0000-0000-000000000000")
        .await
        .expect("finalize zero");
    assert_eq!(sz, 0);
    assert_eq!(
        sha,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert!(dst.exists());

    // 2. Oversized chunk rejected (ChunkTooLarge)
    let p2 = layout.create_part_file("big-up").await.expect("create p2");
    let big_stream = stream::iter(vec![Ok::<Bytes, std::io::Error>(Bytes::from(vec![
        b'x';
        1025
    ]))]);
    let err = layout
        .append_chunk_stream(&p2, 0, 0, 2000, Some(1025), big_stream)
        .await
        .expect_err("chunk > max_chunk_bytes");
    assert!(matches!(err, StorageError::ChunkTooLarge { .. }));

    // 3. Offset mismatch rejected (OffsetMismatch)
    let ok_stream = stream::iter(vec![Ok::<Bytes, std::io::Error>(Bytes::from_static(
        b"hello",
    ))]);
    let err_off = layout
        .append_chunk_stream(&p2, 5, 0, 10, Some(5), ok_stream)
        .await
        .expect_err("offset mismatch");
    assert!(matches!(err_off, StorageError::OffsetMismatch { .. }));

    // 4. Mid-stream disconnect persists partial bytes & allows resume
    let broken = stream::iter(vec![
        Ok::<Bytes, std::io::Error>(Bytes::from_static(b"hello ")),
        Err(std::io::Error::new(
            std::io::ErrorKind::ConnectionReset,
            "dropped",
        )),
    ]);
    let err_int = layout
        .append_chunk_stream(&p2, 0, 0, 11, None, broken)
        .await
        .expect_err("stream interrupted");
    assert!(matches!(
        err_int,
        StorageError::StreamInterrupted {
            persisted_offset: 6,
            ..
        }
    ));

    let rest = stream::iter(vec![Ok::<Bytes, std::io::Error>(Bytes::from_static(
        b"world",
    ))]);
    let new_off = layout
        .append_chunk_stream(&p2, 6, 6, 11, Some(5), rest)
        .await
        .expect("resume chunk");
    assert_eq!(new_off, 11);

    let blob_uuid = "11223344-5566-7788-99aa-bbccddeeff00";
    let (blob_path, blob_sha, blob_sz) = layout
        .finalize_part_to_blob(&p2, blob_uuid)
        .await
        .expect("finalize resumed");
    assert_eq!(blob_sz, 11);
    let (disk_sha, _) = hash_file_sha256(&blob_path).await.expect("hash");
    assert_eq!(blob_sha, disk_sha);
    assert!(!p2.exists(), ".part should be deleted after finalize");

    // 5. fsck detects orphan blob + stale tmp and cleans up with repair=true
    let orphan = layout.blob_path("ffffffff-0000-0000-0000-000000000000");
    tokio::fs::create_dir_all(orphan.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&orphan, b"orphan").await.unwrap();
    let stale_tmp = layout.part_path("stale-upload");
    tokio::fs::write(&stale_tmp, b"stale").await.unwrap();

    let report = run_storage_fsck(
        &layout,
        &[FsckBlobExpectation {
            id: 1,
            uuid: blob_uuid.to_string(),
            sha256: blob_sha.clone(),
            size_bytes: 11,
            ref_count: 1,
        }],
        &[],
        true,
        true,
    )
    .await
    .expect("fsck");

    assert_eq!(report.checked_blobs, 1);
    assert!(report.missing_blobs.is_empty());
    assert!(report.corrupt_blobs.is_empty());
    assert_eq!(report.orphan_blob_files.len(), 2); // zero-up + ffffffff
    assert_eq!(report.stale_tmp_files.len(), 1);
    assert_eq!(report.removed_files, 3);
    assert!(!orphan.exists());
    assert!(!stale_tmp.exists());
}

#[tokio::test]
async fn range_read_and_async_zip_streaming() {
    let dir = TempDir::new().expect("temp dir");
    let f1 = dir.path().join("a.txt");
    let f2 = dir.path().join("b.txt");
    tokio::fs::write(&f1, b"0123456789ABCDEF").await.unwrap();
    tokio::fs::write(&f2, b"Tieng Viet UTF-8").await.unwrap();

    let (total, stream) = open_blob_stream(&f1, Some((4, 9))).await.expect("range");
    assert_eq!(total, 16);
    let mut reader = StreamReader::new(stream);
    let mut out = Vec::new();
    reader.read_to_end(&mut out).await.unwrap();
    assert_eq!(&out, b"456789");

    // Stream ZIP without temp files
    let zip_stream = stream_zip_entries(vec![
        ZipEntrySource {
            archive_path: "folder/a.txt".to_string(),
            disk_path: f1,
            size_bytes: 16,
        },
        ZipEntrySource {
            archive_path: "b.txt".to_string(),
            disk_path: f2,
            size_bytes: 16,
        },
    ]);
    let mut zip_reader = StreamReader::new(zip_stream);
    let mut zip_bytes = Vec::new();
    zip_reader.read_to_end(&mut zip_bytes).await.unwrap();
    assert!(zip_bytes.starts_with(b"PK\x03\x04"), "valid ZIP header");
}
