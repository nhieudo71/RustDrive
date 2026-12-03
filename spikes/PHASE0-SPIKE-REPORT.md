# Báo cáo Spike Phase 0 (T0.3, T0.4, T0.5)

**Ngày thực hiện**: 2026-12-02  
**Môi trường kiểm thử cục bộ**: Windows 11 (26200), Rust `rustc 1.99.1 (58cf8f9c3 2026-10-13)` / `cargo 1.99.1 (5f94df478 2026-08-27)`, target `x86_64-pc-windows-gnu`.

---

## 1. Tổng quan các crate & script đã tạo

| Thành phần | Đường dẫn | Mục tiêu |
|---|---|---|
| Crate `rustdrive-spike-upload` | `e:\APP\Drive\spikes\stream-upload-range\` | T0.3 & T0.4: tus resumable chunked upload (giới hạn 50 MiB/chunk, stream buffer 64 KiB, `flush` + `sync_all` + move/copy streaming SSD→HDD, SHA-256) & HTTP `Range` (`206`/`416`) |
| Script benchmark laptop Ubuntu | `e:\APP\Drive\spikes\stream-upload-range\bench-laptop.sh` | T0.3: test 5 GiB (chunk 32 MiB) trên phần cứng thật + đo `VmRSS` / `VmHWM` |
| Script Cloudflare Quick Tunnel | `e:\APP\Drive\spikes\stream-upload-range\test-quick-tunnel.sh` | T0.4: upload 120 MiB (chunk 32 MiB) qua `*.trycloudflare.com`, kiểm tra resume `HEAD` & SHA-256 |
| Crate `rustdrive-spike-sysmon` | `e:\APP\Drive\spikes\sysmon-probe\` | T0.5: thu thập `sysinfo` + parser `hwmon`/`thermal_zone`, `power_supply`, `smartctl -j`, fallback an toàn `"N/A"`/`None` |

---

## 2. Kết quả kiểm chứng cục bộ (đã chạy thực tế)

### 2.1. Phiên bản crate đã lock (`Cargo.lock`)

- **`rustdrive-spike-upload`** (`e:\APP\Drive\spikes\stream-upload-range\Cargo.lock`):
  - `axum 0.8.9`
  - `tokio 1.54.1`
  - `tokio-util 0.7.20`
  - `futures-util 0.3.34`
  - `bytes 1.12.2`
  - `sha2 0.10.9`
  - `uuid 1.29.3`
  - `[dev-dependencies]`: `hyper 1.13.0`, `hyper-util 0.1.21`, `http-body-util 0.1.5`, `tower 0.5.3`
- **`rustdrive-spike-sysmon`** (`e:\APP\Drive\spikes\sysmon-probe\Cargo.lock`):
  - `sysinfo 0.33.1`
  - `serde 1.0.229`
  - `serde_json 1.0.154`

### 2.2. Spike 1 — `stream-upload-range` (`cargo test --offline`)

- **Lưu ý môi trường build/test trên Windows sandbox**:
  - Linker `ld.bfd` mặc định đi kèm WinLibs GCC 16.2.0 trên máy dev gây lỗi `0xc0000005` tại `__gcc_register_frame` khi chạy binary; dùng linker `ld.lld` đi kèm Rustup (`-C link-arg=-BC:/.../gcc-ld -C link-arg=-fuse-ld=lld`) giúp biên dịch và chạy sạch không lỗi.
  - Môi trường sandbox chặn bind socket OS (`Os error 10013`), do đó `tests/integration.rs` dùng `tokio::io::duplex(64 * 1024)` nối trực tiếp `hyper::client::conn::http1` với `hyper::server::conn::http1` + Axum `Router` để kiểm tra đầy đủ HTTP/1.1 framing, streaming body 64 KiB, ngắt kết nối giữa chừng và HTTP `Range` mà không cần mở cổng TCP.
- **Kết quả quan sát thực tế** (`cargo test --offline`):
  - Unit tests (`src/lib.rs`, `src/main.rs`): `0 passed; 0 failed`
  - Integration tests (`tests/integration.rs`): **5 passed; 0 failed; 0 ignored** (0.12s):
    1. `test_health_endpoint ... ok` — `GET /health` trả `200 OK` (`ok`).
    2. `test_resumable_upload_3_chunks_and_cleanup ... ok` — `POST /uploads` → 3 `PATCH` chunk (kèm `HEAD` kiểm tra `Upload-Offset` giữa chừng) → đối chiếu SHA-256 trong `blobs/` và xác nhận file `.part` trong `tmp/` đã được dọn sạch.
    3. `test_mid_patch_disconnect_preserves_offset_and_resumes ... ok` — ngắt kết nối đột ngột giữa `PATCH` sau 70.000/100.000 bytes, kiểm tra `HEAD` trả đúng `Upload-Offset: 70000`, nối tiếp phần còn lại và khớp SHA-256.
    4. `test_reject_oversized_chunk_413_and_offset_conflict_409 ... ok` — từ chối chunk `> 50 MiB` (`52428801` bytes) với `413 Payload Too Large` và sai `Upload-Offset` với `409 Conflict`.
    5. `test_range_download_slices_and_416 ... ok` — kiểm tra `bytes=0-1023`, `bytes=1024-2047`, `bytes=500-`, `bytes=-256` (`206 Partial Content`, `Accept-Ranges: bytes`, `Content-Range`, `Content-Length`) và các range không hợp lệ (`416 Range Not Satisfiable`).

### 2.3. Spike 2 — `sysmon-probe` (`cargo test --offline` & `cargo run --offline`)

- **Kết quả quan sát thực tế** (`cargo test --offline`):
  - `tests/sensors.rs`: **3 passed; 0 failed; 0 ignored** (0.03s):
    1. `test_mock_i7_620m_hwmon_and_power_supply ... ok` — giả lập `coretemp` (`Package id 0`: 54.0°C, `Core 0`: 52.0°C, `Core 2`: 51.5°C), `thermal_zone0` (`acpitz`: 48.0°C) và `power_supply` (`AC/online=1`, `BAT0/capacity=87`, `status=Charging`).
    2. `test_mock_smartctl_sata_ssd_hdd_and_nvme ... ok` — parse JSON `smartctl -j` cho SATA SSD 128 GB (`wear_percent=6`, `reallocated_sectors=0`, `36°C`), SATA HDD 320 GB (`reallocated_sectors=2`, `power_on_hours=18500`, `41°C`) và NVMe SSD (`percentage_used=3`, `44°C`).
    3. `test_vm_fallback_missing_and_empty_dirs_serialize_cleanly ... ok` — thư mục sensor rỗng/không tồn tại trả về `None` / mảng rỗng / `"N/A"` không panic, serialize JSON sạch.
- **Kết quả chạy thực tế `cargo run --offline` trên máy dev Windows 11**:
  - `hostname`: `"DESKTOP-BCQF0DL"`, `os`: `"Windows 11 (26200)"`
  - `cpu_brand`: `"12th Gen Intel(R) Core(TM) i5-12450H"`, `cpu_cores`: `12`
  - `total_memory_bytes`: `16870006784`, `used_memory_bytes`: `12193026048`
  - `disks`: 2 phân vùng NTFS (`C:\`, `E:\`)
  - `temperatures`: `[]`, `temperature_summary`: `"N/A"`
  - `power`: `null`, `power_summary`: `"N/A"`
  - `smart_disks`: `[]`, `smart_summary`: `"N/A"`

---

## 3. Phần còn lại cần chạy trên laptop Ubuntu thật (Intel Core i7-620M)

Các hạng mục dưới đây **chỉ có thể kiểm chứng trên phần cứng đích Ubuntu Linux** (với SSD làm `TMP_DIR`, HDD làm `BLOBS_DIR`, driver `coretemp` / `power_supply` thật và `cloudflared` kết nối Internet):

1. **T0.3 — Benchmark 5 GiB SSD → HDD & đo RAM (`VmRSS` / `VmHWM`)**:
   ```bash
   cd spikes/stream-upload-range
   chmod +x bench-laptop.sh
   TMP_DIR=/var/tmp/rustdrive-tmp BLOBS_DIR=/mnt/hdd/rustdrive-blobs ./bench-laptop.sh
   ```
   - Mục tiêu xác nhận: `VmRSS` & `VmHWM` < 50 MB, tốc độ ghi đạt ≥ 90% băng thông HDD, chạy nhị phân release bình thường trên Core i7-620M (không AVX).
2. **T0.4 — Upload tus 32 MiB chunk qua Cloudflare Quick Tunnel**:
   ```bash
   cd spikes/stream-upload-range
   chmod +x test-quick-tunnel.sh
   ./test-quick-tunnel.sh
   ```
   - Lưu ý: script này kiểm tra 120 MiB (4 chunk) để xác nhận thông luồng & resume `HEAD` qua `*.trycloudflare.com`; trên laptop đích có thể tăng `TOTAL_BYTES` lên 2 GiB nếu muốn đo ngưỡng chịu tải dài qua Quick Tunnel và Tailscale.
3. **T0.5 — Kiểm chứng sensor thật trên Ubuntu i7-620M**:
   - Chạy `cargo run --release` trong `spikes/sysmon-probe` để kiểm tra đọc thực tế `/sys/class/hwmon` (`coretemp`), `/sys/class/power_supply` (`AC`, `BAT0`), và thử `sudo smartctl -j -a /dev/sda` / `/dev/sdb` với `parse_smartctl_json` trên cặp SSD 128 GB + HDD 320 GB thật.
