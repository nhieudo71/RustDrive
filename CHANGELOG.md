# Changelog / Nhật ký Phát hành RustDrive

Tài liệu ghi nhận các thay đổi chính của **RustDrive** theo chuẩn [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) và [Semantic Versioning](https://semver.org/).

---

## [1.0.0] — 2026-12-03

### 🇻🇳 Tiếng Việt — Phát hành MVP v1.0.0

Phiên bản đầu tiên hoàn thiện đầy đủ hệ thống NAS cá nhân tối ưu cho phần cứng cũ chạy 24/7 (mục tiêu **Laptop Intel Core i7-620M, 4 GB RAM, SSD 128 GB + HDD 320 GB** trên Ubuntu Server 22.04/24.04).

#### Tính năng đã hoàn thiện (MVP)
- **Lõi Server Rust (`crates/server`, `core`, `storage`, `db`, `thumbs`)**:
  - Single binary `rustdrive-server` nhúng sẵn frontend qua `rust-embed` (`SPA fallback`), biên dịch `x86_64-unknown-linux-musl` với `-C target-cpu=x86-64 -C target-feature=-avx,-avx2` (tương thích SSE4.2/AES-NI, không dùng AVX/AVX2).
  - Phân tầng lưu trữ 2 ổ đĩa: SSD (`/var/lib/rustdrive` + `/var/cache/rustdrive/thumbs`) cho SQLite WAL/FTS5, cache thumbnail WebP (`nice 19`, 1 worker) và `tmp/` chunk upload; HDD (`/mnt/data/blobs` + `/mnt/data/backups`) cho blob UUID bất biến và sao lưu DB.
  - Upload resumable chuẩn **tus 1.0** (giới hạn chunk `≤ 50 MB`, ghi atomic + SHA-256 + `fsync`), tải về hỗ trợ **HTTP Range (`206`/`416`) + `ETag`**, nén tải nhiều tệp trực tiếp không tạo tệp tạm qua **ZIP stream** (`async_zip`).
  - Đa người dùng + hạn mức dung lượng (`quota_bytes`), Argon2id, session cookie `HttpOnly`/`SameSite`, rate-limit, phân quyền RBAC (`/admin/*` và `/system/*` chỉ dành cho `admin`).
  - Tìm kiếm toàn văn **SQLite FTS5** hỗ trợ tiếng Việt có dấu, gắn sao, gần đây, thùng rác tự động dọn sau 30 ngày, liên kết chia sẻ công khai (tùy chọn mật khẩu & ngày hết hạn).
  - Công cụ CLI: `serve`, `create-admin`, `reset-password`, và `fsck` (`--verify-sha256`, `--repair`) đối soát toàn vẹn SQLite ↔ HDD blobs.
- **Giám sát hệ thống & Cảnh báo (`crates/sysmon`)**:
  - Thu thập nhiệt độ CPU (`coretemp`/`hwmon`), RAM/swap, CPU, dung lượng & I/O SSD/HDD, mạng, trạng thái nguồn AC/pin laptop (`/sys/class/power_supply`) và SMART JSON (`/run/rustdrive/smart.json` từ `rustdrive-smart.timer`). Fallback `"N/A"` an toàn trên VM/CI không có cảm biến.
  - Lấy mẫu thích ứng (60 giây lúc idle, 2 giây qua SSE khi có admin mở Dashboard), ring buffer 24h trong RAM (1.440 điểm) + tổng hợp theo giờ lưu SQLite 30 ngày.
  - Alert Engine đẩy qua **`ntfy`** (topic ngẫu nhiên bí mật sinh khi cài đặt hoặc tự host, có webhook dự phòng), cooldown 30 phút & thông báo hồi phục.
- **Giao diện Web (Svelte 5 + Vite + Tailwind + uPlot)**:
  - Phong cách Google Drive với virtual scroll, menu chuột phải, phím tắt, kéo-thả upload, modal xem trước (ảnh, video, audio, PDF, text), Dark/Light mode, PWA, Dashboard Hệ thống (uPlot lazy-loaded) và trang Kết nối + tạo mã QR ghép thiết bị (dùng 1 lần, hết hạn 5 phút).
- **Ứng dụng Android Native (`android/`, Kotlin + Jetpack Compose)**:
  - Multi-module (`app`, `core-network`, `core-data`, `feature-files`, `feature-backup`, `feature-monitor`), Hilt DI, Material 3 / Material You, `minSdk 26` (Android 8.0+), bật R8 shrink.
  - Onboarding bằng quét QR / mDNS / nhập URL, lưu token thiết bị trong **Android Keystore**, tự chuyển mạch `LAN → Tailscale → Cloudflare Quick Tunnel`.
  - Sao lưu ảnh/video nền bằng `WorkManager` + chống trùng lặp `POST /api/v1/backup/check`, upload/download tus nền tự resume khi chuyển Wi-Fi ↔ 4G, phát media ExoPlayer (`Range`), đọc PDF, Share-intent, file offline (`Room`), màn hình Server & SSH (Termius/Termux), khóa sinh trắc học.
- **Triển khai, Truy cập từ xa, SSH & Laptop 24/7 (`deploy/`, `tools/`, `docs/`, `.github/workflows/`)**:
  - Bộ cài 1 dòng `deploy/install.sh`, đóng gói `.deb` (`deploy/debian/build-deb.sh`), `deploy/Dockerfile`, `systemd` hardening (`deploy/rustdrive.service`).
  - Truy cập từ xa không mở port router: `deploy/remote/tailscale-setup.sh` + `cloudflared-quick.service` (tự phát hiện đổi URL và gửi `ntfy` < 30s).
  - Hardening OpenSSH (`ed25519` only, UFW chỉ LAN + `tailscale0`, `fail2ban`), script Windows 1 chạm `tools/windows/setup-ssh.ps1`, cấu hình laptop 24/7 `deploy/laptop/apply-laptop-24x7.sh` (`HandleLidSwitch=ignore`, `consoleblank=60`, `hdparm` spindown, tự tắt máy khi pin < 15%), sao lưu/khôi phục `deploy/backup-db.sh`.
  - CI/CD workflows: `.github/workflows/ci.yml`, `android-release.yml`, `release.yml`.

#### Dự kiến cho giai đoạn v1.x (Sau MVP)
- **WebDAV** (`crates/webdav/`) và script Windows `tools/windows/map-drive.ps1` gắn RustDrive thành ổ mạng.
- **Terminal SSH tích hợp** trực tiếp trong app Android (`sshj` + terminal view, lưu khóa trong Android Keystore).
- **Đồng bộ thư mục 2 chiều trên Android** & tích hợp Storage Access Framework (`DocumentsProvider`).
- **Cloudflare Named Tunnel + Cloudflare Access** cho người dùng có tên miền riêng (đã có hướng dẫn chuẩn bị tại [docs/cloudflare-tunnel.md](docs/cloudflare-tunnel.md)).
- **Thumbnail video** (`ffmpeg`), **lịch sử phiên bản tệp**, **chia sẻ nội bộ giữa các user**, **xác thực 2 lớp (2FA TOTP)**, **deduplication toàn cục theo hash** và **widget Android**.

---

### 🇬🇧 English Summary — MVP v1.0.0 Release

**RustDrive v1.0.0** is the initial production-ready MVP of a lightweight, single-binary self-hosted personal cloud NAS inspired by Google Drive, engineered specifically to run 24/7 on legacy x86_64 laptops (reference target: **Intel Core i7-620M without AVX/AVX2, 4 GB RAM, 128 GB SSD + 320 GB HDD**, Ubuntu Server 22.04/24.04).

#### Included in v1.0.0 (MVP)
- **Rust Backend & Tiered SSD/HDD Storage**: Embedded Svelte 5 Web UI (`rust-embed`), SQLite WAL + FTS5 + WebP lazy thumbnail cache + tus staging on SSD, immutable UUID blobs + WAL-safe backups on HDD, `tus 1.0` resumable uploads (`≤ 50 MB` chunks), HTTP `Range` (`206`/`416`) + `ETag`, streaming ZIP downloads (`async_zip`), multi-user quotas, Argon2id auth, RBAC, single-use 5-minute QR device pairing, and `rustdrive fsck`.
- **Hardware Telemetry & `ntfy` Alerts (`sysmon`)**: Reads Intel `coretemp`, `smartctl -j` (via systemd timer), laptop AC/battery status (`/sys/class/power_supply`), RAM/swap/disk/network, adaptive 60s/2s SSE sampling, 24h in-RAM ring buffer + 30-day hourly SQLite rollups, and `ntfy` alerts with 30-minute cooldown + recovery notifications (clean `"N/A"` fallback in VMs/CI).
- **Native Android App (Kotlin + Jetpack Compose)**: Multi-module architecture (`minSdk 26`, R8 shrink), QR/mDNS onboarding with Android Keystore token storage, automatic `LAN → Tailscale → Cloudflare Quick Tunnel` failover, `WorkManager` background photo/video backup with `/api/v1/backup/check` deduplication, tus resumable transfers across Wi-Fi/4G transitions, ExoPlayer streaming, offline Room cache, Server monitor, and Termius/Termux SSH integration.
- **Zero-Port-Forwarding Remote Access, Hardening & Packaging**: One-line `deploy/install.sh`, `.deb` packaging, `Dockerfile`, Tailscale Serve + SSH, Cloudflare Quick Tunnel URL watcher + `ntfy` push, OpenSSH `ed25519`-only hardening + UFW + fail2ban, 24/7 laptop guard (`HandleLidSwitch=ignore`, `hdparm` spindown, clean poweroff at battery `< 15%`), Windows `setup-ssh.ps1`, and GitHub Release automation (`x86_64-unknown-linux-musl` without AVX/AVX2, optional `aarch64-unknown-linux-musl`, `.deb`, Docker, `SHA256SUMS.txt`).

#### Planned for v1.x
- WebDAV server & Windows drive-mapping script (`map-drive.ps1`).
- Built-in Android SSH terminal emulator & two-way folder sync / SAF `DocumentsProvider`.
- Cloudflare Named Tunnel + Cloudflare Access (`nas-cf`) migration workflow.
- Video thumbnails (`ffmpeg`), file version history, intra-instance user sharing, TOTP 2FA, global blob deduplication, and Android home-screen widgets.
