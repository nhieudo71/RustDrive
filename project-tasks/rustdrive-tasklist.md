# Danh sách Task phát triển RustDrive (MVP v1.0)

> **Dự án**: RustDrive — NAS cá nhân kiểu Google Drive  
> **Nguồn đặc tả**: `project-specs/rustdrive-setup.md` (chuyển thể từ `PLAN.md` v3)  
> **Ngày lập**: 02/12/2026  
> **Người lập**: SeniorProjectManager (`project-manager-senior`)  

---

## Tóm tắt đặc tả (Specification Summary)

- **Yêu cầu gốc (Original Requirements)**: Xây dựng NAS tự host tối ưu cho **laptop Intel Core i7-620M (2C/4T, chỉ SSE4.2 + AES-NI, không AVX/AVX2, 4 GB RAM, SSD 128 GB + HDD 320 GB)** chạy Ubuntu Server 22.04/24.04 24/7; phân tầng SSD (OS, SQLite WAL + FTS5, thumbnail cache, `tmp/` ghép chunk) và HDD (`/mnt/data/blobs`, backup DB); giao diện Web kiểu Google Drive (Svelte 5 nhúng single binary ≤ 20 MB); App Android native (Kotlin + Jetpack Compose, APK ≤ 15 MB, minSdk 26); truy cập từ xa qua **Tailscale** + **Cloudflare Quick Tunnel** (`*.trycloudflare.com` tự đẩy URL qua **ntfy**); hardening SSH + script Windows `setup-ssh.ps1`; giám sát nhiệt độ `coretemp`, SMART SSD/HDD, RAM, pin/AC laptop và cảnh báo `ntfy`.
- **Ngăn xếp công nghệ (Technical Stack)**:
  - *Backend*: Rust (`tokio`, `axum`, `tower-http`, `sqlx` SQLite WAL + FTS5, `argon2`, `image` + `fast_image_resize` WebP, `async_zip`, `sysinfo`, `rust-embed`, tus 1.0).
  - *Frontend Web*: Svelte 5 + Vite + TypeScript + Tailwind CSS + Material Symbols + uPlot (lazy chunk ~45 KB).
  - *Android*: Kotlin + Jetpack Compose (Material 3 / Material You) + Hilt + OkHttp/Retrofit + `tus-android-client` + WorkManager + Media3/ExoPlayer + Coil + Room + DataStore/Android Keystore + `PdfRenderer`.
  - *Hạ tầng & Remote*: OpenSSH (`ed25519`), `ufw`, `fail2ban`, Tailscale (`up --ssh`, `serve`), `cloudflared` Quick Tunnel, `smartctl -j` systemd timer, `hdparm`, `systemd-logind`, `ntfy`.
- **Lộ trình mục tiêu (Target Timeline)**: ~12 tuần (Phase 0 đến Phase 8), đi qua các Quality Gate bắt buộc (`Gate 0`..`Gate 8`).
- **Phạm vi loại trừ (Non-MVP)**: WebDAV, terminal SSH tích hợp trong app Android, đồng bộ 2 chiều Android, Named Tunnel + Cloudflare Access, thumbnail video `ffmpeg`, version history, chia sẻ nội bộ user-to-user, 2FA TOTP, dedup toàn cục, widget Android, chỉnh sửa tài liệu online, AI tagging, transcoding thời gian thực, app iOS.

---

## Yêu cầu chất lượng & Quy tắc kiểm thử (Quality Requirements)

- [ ] **Vòng lặp Dev ↔ QA**: Mọi task đều phải qua QA kiểm tra có bằng chứng lưu tại `qa/evidence/`; tối đa **3 lần retry**, quá 3 lần chuyển trạng thái `BLOCKED` và escalate lên `AgentsOrchestrator`.
- [ ] **Ngân sách tài nguyên server**: Idle RAM ≤ 30 MB, 5-stream RAM ≤ 80 MB, `sysmon` CPU < 1% trên Core i7-620M, binary ≤ 20 MB, khởi động trên SSD ≤ 1 giây, không dùng lệnh AVX/AVX2 (không `SIGILL`).
- [ ] **Ngân sách Client**: JS bundle chính (gzip) ≤ 150 KB, Lighthouse ≥ 90, WCAG AA; APK Android release ≤ 15 MB (minSdk 26, R8 shrink), 60 fps, 0 ANR.
- [ ] **Độ bao phủ & an toàn**: Coverage crate `core`/`storage`/`sysmon` ≥ 80%; `cargo audit` / `cargo deny` / OWASP / MobSF không còn lỗ hổng High/Critical.
- [ ] **Các ca biên bắt buộc phải PASS**:
  - Tên file tiếng Việt có dấu, tên chứa `../`, file 0 byte, file > 4 GB, thư mục 50.000 file.
  - Mất mạng ở 50% khi upload rồi resume; chuyển Wi-Fi ↔ 4G trên Android giữa lúc upload không mất dữ liệu.
  - Upload file 2–3 GB qua Cloudflare Quick Tunnel (tus chunk ≤ 50 MB).
  - Restart `cloudflared` → nhận URL mới qua `ntfy` và cập nhật web trong < 30 giây.
  - Rút sạc laptop → cảnh báo mất AC; pin < 20% → cảnh báo khẩn; pin < 15% → tự shutdown sạch; đóng nắp laptop vẫn hoạt động bình thường.
  - VM không có cảm biến nhiệt/pin → trả `"N/A"`, không crash.
  - Nhiệt độ CPU > 85°C (2 phút) → nhận đúng 1 thông báo (cooldown 30 phút) + thông báo hồi phục khi hạ nhiệt.
  - User thường gọi `/system/*` → HTTP 403; mã QR ghép dùng lại hoặc quá 5 phút → bị từ chối.

---

## Phase 0: Spec & kiểm chứng khả thi (Tuần 1)

### [x] Task 0.1: Viết tài liệu đặc tả hệ thống `rustdrive-setup.md`
- **Description**: Chuyển thể toàn bộ `PLAN.md` v3 thành tài liệu đặc tả kỹ thuật chính thức bằng tiếng Việt, đánh số đầy đủ mọi yêu cầu (`REQ-HW-xxx`, `REQ-NFR-xxx`, `REQ-FN-xxx`, `REQ-AND-xxx`, `REQ-REM-xxx`, `REQ-SSH-xxx`, `REQ-MON-xxx`, `REQ-SEC-xxx`) và ghi rõ phạm vi ngoài MVP.
- **Acceptance Criteria**:
  - Tệp `project-specs/rustdrive-setup.md` tồn tại, bao phủ 100% nội dung `PLAN.md` v3.
  - Mọi yêu cầu đều có mã định danh duy nhất và tiêu chí kiểm chứng cụ thể.
  - Mục Ngoài phạm vi MVP liệt kê đầy đủ các tính năng hoãn sang v1.x và loại khỏi dự án.
- **Referenced Requirements**: Tất cả `REQ-HW-*`, `REQ-NFR-*`, `REQ-FN-*`, `REQ-AND-*`, `REQ-REM-*`, `REQ-SSH-*`, `REQ-MON-*`, `REQ-SEC-*`
- **Owner Agent**: `project-manager-senior`
- **QA Agent**: `AgentsOrchestrator` (Gate 0 review)
- **Target Files/Dirs**: `project-specs/rustdrive-setup.md`
- **Estimated Effort**: 0.5 ngày

### [x] Task 0.2: Lập danh sách task chi tiết và kế hoạch chia sprint
- **Description**: Phân rã đặc tả `rustdrive-setup.md` thành danh sách task hành động từ Phase 0 đến Phase 8 (`project-tasks/rustdrive-tasklist.md`) kèm kế hoạch ưu tiên theo sprint (`project-docs/sprint-plan.md`).
- **Acceptance Criteria**:
  - `project-tasks/rustdrive-tasklist.md` liệt kê đầy đủ 72 task từ T0.1 tới T8.2 theo chuẩn `### [ ] Task X.Y: <Title>`.
  - Mỗi task có đủ mô tả, tiêu chí nghiệm thu, `REQ-*`, Owner/QA Agent, file mục tiêu và ước lượng thời gian.
  - `project-docs/sprint-plan.md` chia sprint khớp lộ trình 12 tuần và các Gate.
- **Referenced Requirements**: Toàn bộ đặc tả `project-specs/rustdrive-setup.md`
- **Owner Agent**: `project-manager-senior`, `product-sprint-prioritizer`
- **QA Agent**: `AgentsOrchestrator` (Gate 0 review)
- **Target Files/Dirs**: `project-tasks/rustdrive-tasklist.md`, `project-docs/sprint-plan.md`
- **Estimated Effort**: 0.5 ngày

### [x] Task 0.3: Spike stream upload 5 GB (SSD chunk → HDD blob) + Range trên `x86_64` không AVX
- **Description**: Xây dựng prototype nhỏ bằng Rust kiểm chứng cơ chế ghi chunk tạm lên SSD, ghép và chuyển sang HDD (`/mnt/data/blobs`) kết hợp download HTTP Range trên CPU mục tiêu `x86_64` (SSE4.2 + AES-NI, không AVX/AVX2).
- **Acceptance Criteria**:
  - Upload và ghép thành công file 5 GB với peak RAM tiến trình < 50 MB.
  - Tốc độ đọc/ghi đạt ≥ 90% băng thông thực tế của HDD.
  - Binary biên dịch với target baseline/SSE4.2 không chứa AVX/AVX2 và chạy không lỗi `SIGILL` trên Core i7-620M (hoặc môi trường giả lập không AVX).
- **Referenced Requirements**: `REQ-HW-002`, `REQ-HW-004`, `REQ-HW-005`, `REQ-NFR-002`, `REQ-NFR-006`, `REQ-NFR-010`, `REQ-SEC-002`
- **Owner Agent**: `Rapid Prototyper`
- **QA Agent**: `Performance Benchmarker`
- **Target Files/Dirs**: `spikes/stream-upload-range/` (`bench-laptop.sh`)
- **Estimated Effort**: 1.5 ngày

### [x] Task 0.4: Spike upload tus chunk ≤ 50 MB qua Cloudflare Quick Tunnel và Tailscale
- **Description**: Kiểm chứng thực tế việc upload file 2 GB qua giao thức tus 1.0 với kích thước chunk ≤ 50 MB đi qua cả hai đường `*.trycloudflare.com` (Quick Tunnel) và Tailscale (`tailscale serve`), bao gồm ngắt kết nối giữa chừng để resume.
- **Acceptance Criteria**:
  - Upload file 2 GB qua Quick Tunnel hoàn tất không gặp lỗi giới hạn 100 MB/request của Cloudflare.
  - Upload file 2 GB qua Tailscale hoàn tất và cho phép pause/ngắt mạng rồi resume thành công (khớp SHA-256).
- **Referenced Requirements**: `REQ-FN-004`, `REQ-REM-002`, `REQ-REM-003`, `REQ-REM-005`
- **Owner Agent**: `Rapid Prototyper`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `spikes/stream-upload-range/` (`test-quick-tunnel.sh`)
- **Estimated Effort**: 1.5 ngày

### [x] Task 0.5: Spike đọc `coretemp`, SMART (SSD + HDD), pin/AC và fallback VM không cảm biến
- **Description**: Xây dựng spike Rust đọc nhiệt độ từng nhân từ `/sys/class/hwmon/*` (`coretemp`), đọc kết quả `smartctl -j`, đọc `/sys/class/power_supply/AC*` & `BAT*`, đồng thời xử lý graceful fallback khi chạy trên VM CI không có cảm biến phần cứng.
- **Acceptance Criteria**:
  - Trên laptop thực đọc đúng nhiệt độ CPU, thông số pin/AC và SMART JSON của cả SSD lẫn HDD.
  - Khi chạy trong VM/CI thiếu `coretemp`/`BAT*`/`smart.json`, hàm trả `"N/A"` và exit 0, không panic.
- **Referenced Requirements**: `REQ-MON-001`, `REQ-MON-002`, `REQ-MON-003`
- **Owner Agent**: `Rapid Prototyper`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `spikes/sysmon-probe/`
- **Estimated Effort**: 1 ngày

---

## Phase 1: Kiến trúc & thiết kế (Tuần 2)

### [x] Task 1.1: Tài liệu kiến trúc hệ thống và ADR (`rustdrive-architecture.md`)
- **Description**: Soạn tài liệu kiến trúc đầy đủ và các Architecture Decision Records (ADR) chốt các quyết định kỹ thuật: phân tầng SQLite SSD + blob HDD, giao thức tus 1.0, Kotlin native Compose, SSE cho realtime, Tailscale + Quick Tunnel, thông báo `ntfy` và cơ chế atomic write / `fsck`.
- **Acceptance Criteria**:
  - `project-docs/rustdrive-architecture.md` hoàn chỉnh với sơ đồ luồng dữ liệu, luồng upload/download, luồng giám sát/cảnh báo và tối thiểu 6 ADR cốt lõi.
  - Phù hợp 100% với ngân sách RAM/CPU tại `REQ-NFR-001`..`REQ-NFR-005`.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-HW-005`, `REQ-HW-007`, `REQ-NFR-001`, `REQ-NFR-006`, `REQ-REM-001`, `REQ-MON-004`
- **Owner Agent**: `ArchitectUX`, `Backend Architect`
- **QA Agent**: `AgentsOrchestrator` (Gate 1 review)
- **Target Files/Dirs**: `project-docs/rustdrive-architecture.md`
- **Estimated Effort**: 1.5 ngày

### [x] Task 1.2: Thiết kế lược đồ DB SQLite và viết migrations (`sqlx`)
- **Description**: Định nghĩa đầy đủ schema SQLite (`USERS`, `NODES`, `BLOBS`, `SHARES`, `UPLOADS`, `SESSIONS`, `DEVICES`, `BACKUP_ITEMS`, `METRICS_HOURLY`, `ALERT_RULES`, bảng ảo FTS5 và index phục vụ phân trang con trỏ) dưới dạng `sqlx` migrations.
- **Acceptance Criteria**:
  - Chạy `sqlx migrate run` trên DB trống thành công 100%, bật đúng `PRAGMA journal_mode=WAL` và `PRAGMA synchronous=NORMAL`.
  - Schema hỗ trợ đầy đủ khóa ngoại, trigger đồng bộ FTS5 và truy vấn phân trang cho 50.000 node.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-NFR-010`, `REQ-FN-001`, `REQ-FN-002`, `REQ-FN-010`, `REQ-MON-004`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/db/migrations/`
- **Estimated Effort**: 1 ngày

### [x] Task 1.3: Đặc tả hợp đồng OpenAPI (`docs/openapi.yaml`) cho Web & Android
- **Description**: Viết tệp đặc tả OpenAPI 3.1 bao phủ toàn bộ endpoint `/api/v1/*` và `/.well-known/rustdrive` làm hợp đồng duy nhất để sinh client TypeScript (Web) và Kotlin (Android).
- **Acceptance Criteria**:
  - `docs/openapi.yaml` vượt qua validator OpenAPI 3.x không lỗi/cảnh báo nghiêm trọng.
  - Sinh thử thành công client TypeScript và DTO Kotlin từ `docs/openapi.yaml`.
- **Referenced Requirements**: `REQ-FN-001`..`REQ-FN-014`, `REQ-AND-002`, `REQ-AND-006`, `REQ-MON-005`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `docs/openapi.yaml`
- **Estimated Effort**: 1.5 ngày

### [x] Task 1.4: Design tokens, logo/icon và mockup Web (10 màn hình) + Android (9 màn hình)
- **Description**: Thiết kế bảng màu thống nhất Material 3 cho cả Web (`tokens.css`) và Android (`Theme.kt`), bộ logo/adaptive icon, cùng wireframe/mockup chi tiết cho 10 màn hình Web (gồm Dashboard Hệ thống & trang Kết nối) và 9 màn hình Android (gồm màn hình Server & SSH).
- **Acceptance Criteria**:
  - Có đủ `tokens.css`, `Theme.kt`, tài sản thiết kế trong `docs/design/`, mockup 10 màn hình Web và 9 màn hình Android.
  - Tương phản màu sắc đạt chuẩn WCAG AA cho cả Light mode và Dark mode.
- **Referenced Requirements**: `REQ-NFR-007`, `REQ-FN-002`, `REQ-FN-012`, `REQ-FN-013`, `REQ-AND-001`, `REQ-AND-009`
- **Owner Agent**: `ArchitectUX`, `UI Designer / Brand Guardian`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `docs/design/`, `web/src/styles/tokens.css`, `android/app/src/main/java/.../ui/theme/Theme.kt`
- **Estimated Effort**: 2 ngày

### [x] Task 1.5: Khởi tạo khung workspace Cargo + Svelte + Gradle Android + GitHub Actions CI
- **Description**: Dựng cấu trúc thư mục đầy đủ (`Cargo.toml` workspace với các crate `server`, `core`, `storage`, `db`, `thumbs`, `sysmon`; project `web/` Svelte 5 + Vite; project `android/` Gradle multi-module Kotlin/Compose) và workflow CI kiểm tra biên dịch + test cho cả 3 phần (khóa cờ `x86-64` không AVX cho Rust).
- **Acceptance Criteria**:
  - `cargo check --workspace`, `npm run build` trong `web/`, và `./gradlew assembleDebug` trong `android/` đều thành công.
  - GitHub Actions CI chạy xanh trên commit khởi tạo và khóa cấu hình target không dùng AVX/AVX2.
- **Referenced Requirements**: `REQ-HW-002`, `REQ-NFR-004`, `REQ-NFR-006`, `REQ-AND-001`
- **Owner Agent**: `DevOps Automator`
- **QA Agent**: `AgentsOrchestrator` (Gate 1 review)
- **Target Files/Dirs**: `Cargo.toml`, `.cargo/config.toml`, `crates/*`, `web/`, `android/`, `.github/workflows/`
- **Estimated Effort**: 1.5 ngày

---

## Phase 2: Lõi backend Rust (Tuần 3–5)

### [x] Task 2.1: Cấu hình hệ thống, logging, health check và discovery `/.well-known/rustdrive`
- **Description**: Triển khai module cấu hình (đường dẫn SQLite trên SSD, `/mnt/data/blobs` trên HDD, `tmp/` trên SSD, topic `ntfy`, ngưỡng runtime), structured logging gọn nhẹ, endpoint `/health` và `GET /.well-known/rustdrive`.
- **Acceptance Criteria**:
  - Server khởi động trên SSD trong ≤ 1 giây, tự tạo thư mục cần thiết nếu được cấp quyền.
  - `GET /health` trả 200 OK; `GET /.well-known/rustdrive` trả đúng phiên bản và danh sách URL khả dụng.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-HW-005`, `REQ-NFR-005`, `REQ-FN-014`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/server/src/config.rs`, `crates/server/src/routes/health.rs`
- **Estimated Effort**: 1 ngày

### [x] Task 2.2: Xác thực Web: setup admin lần đầu, login/logout, session cookie, Argon2id và rate-limit
- **Description**: Xây dựng luồng khởi tạo tài khoản admin đầu tiên khi DB trống, đăng nhập/đăng xuất (`POST /auth/login`, `POST /auth/logout`), lưu session token vào bảng `SESSIONS` + cookie `HttpOnly`/`SameSite`, băm mật khẩu bằng `argon2` (Argon2id tinh chỉnh cho 4 GB RAM) và middleware rate-limit chống brute-force.
- **Acceptance Criteria**:
  - Mật khẩu lưu chuẩn `$argon2id$`.
  - Đăng nhập sai quá ngưỡng bị chặn bằng HTTP 429; session hết hạn hoặc đã logout bị trả 401.
- **Referenced Requirements**: `REQ-FN-001`, `REQ-SEC-004`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`, `security-audit`
- **Target Files/Dirs**: `crates/core/src/auth.rs`, `crates/server/src/routes/auth.rs`, `crates/db/src/sessions.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.3: Quản lý thiết bị Android: tạo QR ghép (single-use 5 phút), đăng ký và thu hồi token
- **Description**: Triển khai `GET/POST/DELETE /devices` và `POST /devices/pair`: admin sinh token ghép nối qua QR chỉ dùng 1 lần với TTL 5 phút; thiết bị Android đổi QR token lấy device token dài hạn (lưu dạng `token_hash` trong `DEVICES`), ghi nhận `last_seen` và cho phép thu hồi tức thì.
- **Acceptance Criteria**:
  - Dùng mã QR hợp lệ lần 1 trả device token thành công; dùng lại lần 2 hoặc sau 5 phút trả HTTP 400/401/410.
  - Thu hồi thiết bị qua `DELETE /devices/{id}` khiến token thiết bị đó bị 401 ngay lập tức.
- **Referenced Requirements**: `REQ-FN-013`, `REQ-AND-002`, `REQ-SEC-006`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `security-audit`
- **Target Files/Dirs**: `crates/core/src/devices.rs`, `crates/server/src/routes/devices.rs`, `crates/db/src/devices.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.4: CRUD Node (file/folder), phân trang con trỏ và chặn Path Traversal
- **Description**: Triển khai `GET /nodes/{id}/children` (cursor pagination), tạo thư mục, đổi tên, di chuyển, gắn/bỏ sao (`POST/PATCH/DELETE /nodes...`), kiểm tra nghiêm ngặt tên file/đường dẫn chống `../` và null byte, hỗ trợ tên tiếng Việt UTF-8 đầy đủ.
- **Acceptance Criteria**:
  - Đổi tên/di chuyển chỉ cập nhật SQLite trên SSD (< 50 ms), không chạm blob HDD.
  - `proptest` và API test xác nhận mọi payload path traversal bị từ chối; tên tiếng Việt có dấu và 50.000 node phân trang đúng.
- **Referenced Requirements**: `REQ-NFR-010`, `REQ-FN-002`, `REQ-FN-003`, `REQ-SEC-001`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/core/src/nodes.rs`, `crates/server/src/routes/nodes.rs`, `crates/db/src/nodes.rs`
- **Estimated Effort**: 2 ngày

### [x] Task 2.5: Blob storage (HDD) + Upload tus 1.0 (SSD `tmp/` ≤ 50 MB), quota và ghi atomic
- **Description**: Xây dựng `crates/storage` và endpoint `POST/PATCH/HEAD /uploads`, `/uploads/{id}` theo chuẩn tus 1.0: kiểm tra `quota_bytes`, ghi streaming buffer 64–256 KB vào `tmp/` trên SSD với chunk ≤ 50 MB, khi nhận đủ byte thì tính SHA-256, `fsync`, move/ghi atomic sang `/mnt/data/blobs/{uuid}` trên HDD rồi commit DB; hỗ trợ cả file 0 byte và > 4 GB, kèm lệnh CLI `rustdrive fsck`.
- **Acceptance Criteria**:
  - Upload file 5 GB (và file 0 byte) với RAM server ≤ 80 MB khi 5 luồng chạy song song.
  - Ngắt upload ở 50% rồi query `HEAD /uploads/{id}` và `PATCH` tiếp tục hoàn tất khớp SHA-256; `rustdrive fsck` phát hiện/dọn blob mồ côi chính xác.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-HW-005`, `REQ-NFR-002`, `REQ-NFR-010`, `REQ-FN-001`, `REQ-FN-004`, `REQ-REM-005`, `REQ-SEC-002`, `REQ-SEC-003`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/storage/src/`, `crates/server/src/routes/uploads.rs`, `crates/server/src/cli/fsck.rs`
- **Estimated Effort**: 2.5 ngày

### [x] Task 2.6: Download hỗ trợ HTTP Range, ETag và ZIP stream (`async_zip`)
- **Description**: Triển khai `GET /nodes/{id}/content` hỗ trợ đầy đủ `Range` (`206 Partial Content`, `Content-Range`, `Accept-Ranges: bytes`) và `ETag` (`304 Not Modified`), cùng `POST /download/zip` dùng `async_zip` nén nhiều file/thư mục trực tiếp qua stream không tạo tệp tạm.
- **Acceptance Criteria**:
  - Test Range byte đầu/giữa/cuối và range không hợp lệ (`416`) pass; ETag khớp trả `304`.
  - Tải ZIP 500 MB không làm tăng dung lượng `tmp/` và giữ RAM ≤ 80 MB.
- **Referenced Requirements**: `REQ-NFR-002`, `REQ-FN-005`, `REQ-FN-006`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/server/src/routes/download.rs`, `crates/storage/src/stream.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.7: Thùng rác và background job dọn dẹp tự động sau 30 ngày
- **Description**: Triển khai `GET /trash`, khôi phục node, xoá vĩnh viễn thủ công và job định kỳ dọn các mục có `trashed_at` quá 30 ngày: giảm `ref_count` blob, xoá file vật lý trên HDD khi `ref_count == 0`, xoá thumbnail cache trên SSD và hoàn trả `used_bytes`.
- **Acceptance Criteria**:
  - Khôi phục trả node về thư mục gốc (hoặc Root nếu cha đã xoá).
  - Test mô phỏng bản ghi > 30 ngày: job dọn xoá đúng DB record, blob HDD và cập nhật chính xác `used_bytes`.
- **Referenced Requirements**: `REQ-FN-001`, `REQ-FN-007`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/core/src/trash.rs`, `crates/server/src/routes/trash.rs`, `crates/server/src/jobs/trash_cleanup.rs`
- **Estimated Effort**: 1 ngày

### [x] Task 2.8: Thumbnail worker WebP (1 luồng `nice 19`, sinh lazy, cache SSD)
- **Description**: Xây dựng `crates/thumbs` và `GET /nodes/{id}/thumb`: đọc ảnh từ HDD blob, resize bằng `image` + `fast_image_resize` sang WebP lưu vào thư mục cache trên SSD; xử lý qua hàng đợi đơn 1 worker với mức ưu tiên OS `nice 19` để không làm nóng CPU Core i7-620M.
- **Acceptance Criteria**:
  - Request lần 1 sinh file WebP trên SSD và trả về đúng ảnh; request lần 2 đọc trực tiếp từ SSD không chạm HDD.
  - Quá trình tạo hàng loạt thumbnail giữ nhiệt độ/tải CPU ổn định, không nghẽn API chính.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-FN-008`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `Performance Benchmarker`
- **Target Files/Dirs**: `crates/thumbs/src/`, `crates/server/src/routes/thumbs.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.9: Tìm kiếm toàn văn FTS5, danh sách Gần đây (Recent) và Có sao (Starred)
- **Description**: Triển khai `GET /search` sử dụng SQLite FTS5 trên SSD (hỗ trợ chuẩn hoá/tìm từ khoá tiếng Việt có dấu), `GET /recent` và `GET /starred` (loại trừ các mục đang nằm trong thùng rác).
- **Acceptance Criteria**:
  - Tìm kiếm trên tập dữ liệu 50.000 node trả kết quả trong < 100 ms và không trả về file đã vào thùng rác.
  - Recent sắp xếp theo thời gian truy cập/sửa đổi giảm dần; Starred lọc đúng các mục `starred = true`.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-NFR-010`, `REQ-FN-010`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/db/src/search.rs`, `crates/server/src/routes/views.rs`
- **Estimated Effort**: 1 ngày

### [x] Task 2.10: Liên kết chia sẻ công khai (tạo/xoá, tuỳ chọn mật khẩu và hết hạn)
- **Description**: Triển khai `POST/DELETE /shares` và các endpoint công khai cho phép xem metadata/preview và tải file qua token chia sẻ; hỗ trợ tuỳ chọn băm mật khẩu Argon2id và `expires_at`, có rate-limit khi thử mật khẩu sai.
- **Acceptance Criteria**:
  - Chỉ chủ sở hữu/admin tạo hoặc xoá được share của node.
  - Truy cập link hết hạn trả 410/404; nhập sai mật khẩu trả 401/403 và bị rate-limit khi thử nhiều lần.
- **Referenced Requirements**: `REQ-FN-011`, `REQ-SEC-004`, `REQ-SEC-005`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `security-audit`
- **Target Files/Dirs**: `crates/core/src/shares.rs`, `crates/server/src/routes/shares.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.11: Endpoint `POST /backup/check` chống upload trùng cho Android
- **Description**: Triển khai endpoint `POST /backup/check` nhận danh sách SHA-256 (theo batch) từ thiết bị Android, đối chiếu với `BACKUP_ITEMS` / `BLOBS` của user/device và trả về danh sách hash nào chưa tồn tại trên server để client bỏ qua các file đã sao lưu.
- **Acceptance Criteria**:
  - Gửi batch 500 hash trong đó 300 hash đã tồn tại → server trả về chính xác 200 hash cần upload.
  - Thời gian phản hồi batch 500 hash < 100 ms.
- **Referenced Requirements**: `REQ-AND-006`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/server/src/routes/backup.rs`, `crates/db/src/backup.rs`
- **Estimated Effort**: 0.5 ngày

### [x] Task 2.12: Crate `sysmon`: thu thập `coretemp`, RAM, CPU, SSD/HDD, mạng, pin/AC và lịch sử 24h
- **Description**: Xây dựng crate `crates/sysmon`: đọc `coretemp`/`thermal_zone`, CPU theo 4 luồng + loadavg + xung nhịp, RAM/swap, dung lượng & I/O SSD/HDD, mạng, trạng thái pin & AC (`/sys/class/power_supply/*`), trạng thái service systemd, ring buffer 24 giờ trong RAM (1.440 điểm ~50 KB) và rollup mỗi giờ vào `METRICS_HOURLY` giữ 30 ngày; fallback `"N/A"` khi thiếu cảm biến.
- **Acceptance Criteria**:
  - Overhead CPU trung bình của `sysmon` ở chế độ idle (60s/lần) < 1% trên Core i7-620M.
  - Test với mock filesystem và trên VM không cảm biến không panic, trả `"N/A"`; coverage unit test ≥ 80%.
- **Referenced Requirements**: `REQ-NFR-001`, `REQ-NFR-003`, `REQ-NFR-011`, `REQ-MON-001`, `REQ-MON-002`, `REQ-MON-004`, `REQ-MON-005`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `Performance Benchmarker`
- **Target Files/Dirs**: `crates/sysmon/src/`
- **Estimated Effort**: 2 ngày

### [x] Task 2.13: Đọc SMART JSON (SSD + HDD) và tạo `rustdrive-smart.timer`
- **Description**: Tạo systemd service & timer (`deploy/rustdrive-smart.service`, `deploy/rustdrive-smart.timer`) chạy `smartctl -j` quyền root cho SSD 128 GB và HDD 320 GB ghi kết quả vào `/run/rustdrive/smart.json`, đồng thời tích hợp bộ parser trong `sysmon` trích xuất nhiệt độ, `PASSED/FAILED`, bad sector và power-on hours.
- **Acceptance Criteria**:
  - Timer chạy đúng chu kỳ trên Ubuntu Server, tạo `/run/rustdrive/smart.json` đọc được bởi tiến trình `rustdrive`.
  - Khi tệp `smart.json` không tồn tại hoặc không parse được, `sysmon` trả `"N/A"` an toàn.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-HW-005`, `REQ-MON-002`, `REQ-MON-003`
- **Owner Agent**: `Backend Architect`, `Infrastructure Maintainer`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/sysmon/src/smart.rs`, `deploy/rustdrive-smart.service`, `deploy/rustdrive-smart.timer`
- **Estimated Effort**: 1 ngày

### [x] Task 2.14: API `/system/*`, SSE stream (2s/60s) và theo dõi `/run/rustdrive/quick-tunnel-url`
- **Description**: Triển khai các endpoint chỉ dành cho admin: `GET /system/stats`, `GET /system/stream` (SSE kích hoạt chu kỳ lấy mẫu 2s khi có client kết nối, trở về 60s khi đóng hết), `GET /system/history?range=24h`, `GET /system/disks`, `GET /system/connectivity`, kèm watcher theo dõi `/run/rustdrive/quick-tunnel-url` cập nhật trạng thái tức thì.
- **Acceptance Criteria**:
  - User thường gọi bất kỳ `/system/*` nào nhận HTTP `403 Forbidden`.
  - Khi mở kết nối SSE nhận event mỗi 2 giây; thay đổi nội dung `/run/rustdrive/quick-tunnel-url` phản ánh ngay qua `/system/connectivity`.
- **Referenced Requirements**: `REQ-NFR-003`, `REQ-FN-013`, `REQ-REM-003`, `REQ-REM-004`, `REQ-MON-005`, `REQ-SEC-005`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`, `security-audit`
- **Target Files/Dirs**: `crates/server/src/routes/system.rs`, `crates/sysmon/src/watcher.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.15: Alert Engine → `ntfy` (ngưỡng nhiệt độ, ổ đĩa, pin/AC, service, đổi URL Quick Tunnel)
- **Description**: Xây dựng Alert Engine trong `sysmon` + `GET/PUT /system/alerts`: giám sát ngưỡng (CPU > 85°C liên tục 2 phút, SSD > 65°C, HDD > 50°C, SMART FAILED, RAM/disk > 90%, mất nguồn AC, pin < 20%, service `tailscaled`/`cloudflared` ngừng, URL Quick Tunnel thay đổi), đẩy thông báo HTTP POST tới topic `ntfy` (hoặc webhook JSON dự phòng) với cooldown 30 phút và thông báo hồi phục.
- **Acceptance Criteria**:
  - Test với mock sensor + mock `ntfy` server xác nhận kích hoạt đúng ngưỡng, không spam trong 30 phút cooldown và gửi thông báo hồi phục.
  - Khi đổi URL Quick Tunnel, gửi push về `ntfy` trong < 30 giây và không lộ mật khẩu/token trong payload.
- **Referenced Requirements**: `REQ-REM-004`, `REQ-MON-006`, `REQ-MON-007`, `REQ-SEC-007`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/sysmon/src/alerts.rs`, `crates/server/src/routes/alerts.rs`
- **Estimated Effort**: 1.5 ngày

### [x] Task 2.16: Admin API quản lý người dùng/quota và `GET /me/storage`
- **Description**: Triển khai `GET/POST/PATCH/DELETE /admin/users` (chỉ admin) để tạo tài khoản thành viên, đổi vai trò, điều chỉnh `quota_bytes`, khoá/xoá user và `GET /me/storage` trả về dung lượng đã dùng/hạn mức của người dùng hiện tại.
- **Acceptance Criteria**:
  - User thường gọi `/admin/users` nhận HTTP `403`.
  - Tạo user mới, đặt quota và kiểm tra `GET /me/storage` cập nhật chính xác sau upload/xoá vĩnh viễn.
- **Referenced Requirements**: `REQ-FN-001`, `REQ-SEC-005`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `crates/server/src/routes/admin.rs`, `crates/db/src/users.rs`
- **Estimated Effort**: 1 ngày

---

## Phase 3: Frontend Web Svelte 5 (Tuần 3–5, song song với Phase 2 dùng mock API OpenAPI)

### [x] Task 3.1: App shell Svelte 5, router, Dark/Light theme, design tokens và API client OpenAPI
- **Description**: Dựng khung ứng dụng Svelte 5 + Vite + TS + Tailwind với bố cục Google Drive (thanh tìm kiếm trên, sidebar trái, vùng nội dung chính), chuyển đổi Dark/Light mode dùng `tokens.css` từ Phase 1, và sinh/cấu hình API client từ `docs/openapi.yaml`.
- **Acceptance Criteria**:
  - Chuyển đổi Dark/Light mode mượt mà, lưu trạng thái lựa chọn người dùng.
  - API client gọi được mock server từ OpenAPI; bundle shell gọn nhẹ.
- **Referenced Requirements**: `REQ-NFR-007`, `REQ-FN-012`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/App.svelte`, `web/src/lib/api/`, `web/src/styles/`
- **Estimated Effort**: 1.5 ngày

### [x] Task 3.2: Giao diện đăng nhập và thiết lập admin lần đầu
- **Description**: Xây dựng trang đăng nhập và màn hình wizard tạo tài khoản admin đầu tiên khi hệ thống chưa được khởi tạo, xử lý thông báo lỗi rate-limit (429) và điều hướng về Drive sau khi xác thực.
- **Acceptance Criteria**:
  - Form kiểm tra hợp lệ phía client, hiển thị thông báo rõ khi sai mật khẩu hoặc bị HTTP 429.
  - Có screenshot desktop & mobile cho cả Light và Dark mode.
- **Referenced Requirements**: `REQ-FN-001`, `REQ-FN-012`, `REQ-SEC-004`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/routes/Login.svelte`, `web/src/routes/Setup.svelte`
- **Estimated Effort**: 1 ngày

### [x] Task 3.3: Trình duyệt file (Lưới/Danh sách), virtual scroll và chọn nhiều mục
- **Description**: Xây dựng màn hình duyệt thư mục với breadcrumb, nút chuyển chế độ Grid/List, phân trang con trỏ (infinite scroll/load more) kết hợp virtual scroll để hiển thị mượt thư mục 50.000 file, lazy loading thumbnail WebP và checkbox/shift-click chọn nhiều mục.
- **Acceptance Criteria**:
  - Danh sách giả lập 50.000 file cuộn không giật lag; chuyển đổi Grid/List tức thì.
  - Chọn nhiều mục hiển thị thanh hành động hàng loạt (tải ZIP, di chuyển, xoá).
- **Referenced Requirements**: `REQ-NFR-010`, `REQ-FN-002`, `REQ-FN-008`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/components/FileBrowser.svelte`, `web/src/components/VirtualList.svelte`
- **Estimated Effort**: 2 ngày

### [x] Task 3.4: Menu chuột phải, phím tắt, kéo-thả và toast Hoàn tác
- **Description**: Triển khai context menu chuột phải trên từng file/folder, bộ phím tắt chuẩn (tạo mới, đổi tên `F2`, xoá `Del`, chọn tất cả `Ctrl+A`, đóng modal `Esc`), kéo-thả di chuyển file vào thư mục hoặc thả file từ máy tính để upload, và toast thông báo kèm nút Hoàn tác khi xoá vào thùng rác.
- **Acceptance Criteria**:
  - Kéo-thả file từ OS vào trình duyệt kích hoạt uploader; menu chuột phải hoạt động đúng vị trí chuột.
  - Bấm Hoàn tác trên toast sau khi xoá sẽ gọi API khôi phục ngay.
- **Referenced Requirements**: `REQ-FN-002`, `REQ-FN-003`, `REQ-FN-004`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/components/ContextMenu.svelte`, `web/src/lib/shortcuts.ts`
- **Estimated Effort**: 1.5 ngày

### [x] Task 3.5: Uploader tus resumable (chunk ≤ 50 MB) và panel tiến trình
- **Description**: Tích hợp client tus 1.0 (`tus-js-client` hoặc client nhẹ tương đương) với chunk tối đa ≤ 50 MB, hỗ trợ tạm dừng/tiếp tục/huỷ từng tệp, tự động resume khi mất mạng, và panel tiến trình thu gọn ở góc dưới phải màn hình giống Google Drive.
- **Acceptance Criteria**:
  - Upload song song nhiều file hiển thị % tiến trình và tốc độ thực tế.
  - Giả lập rớt mạng giữ offset và resume tiếp tục hoàn tất không upload lại từ đầu.
- **Referenced Requirements**: `REQ-FN-004`, `REQ-REM-005`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/components/UploadPanel.svelte`, `web/src/lib/uploader.ts`
- **Estimated Effort**: 1.5 ngày

### [x] Task 3.6: Trình xem trước toàn màn hình (ảnh, video, audio, PDF, text)
- **Description**: Xây dựng modal xem trước toàn màn hình hỗ trợ chuyển nhanh trái/phải giữa các tệp trong thư mục: ảnh (zoom), video & audio (HTML5 player stream HTTP Range), PDF và văn bản/code nhẹ, kèm nút Tải xuống và Chia sẻ.
- **Acceptance Criteria**:
  - Mở xem trước từng loại ảnh/video/audio/PDF/text hiển thị chuẩn xác trên desktop và mobile.
  - Video hỗ trợ tua thanh tiến trình qua HTTP Range.
- **Referenced Requirements**: `REQ-FN-005`, `REQ-FN-009`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/components/PreviewModal.svelte`
- **Estimated Effort**: 1.5 ngày

### [x] Task 3.7: Giao diện Tìm kiếm, Gần đây, Có sao và Thùng rác
- **Description**: Xây dựng thanh tìm kiếm trên header (debounce gọi `GET /search`) và các trang view `Gần đây` (`/recent`), `Có sao` (`/starred`), `Thùng rác` (`/trash` với nút Khôi phục, Xoá vĩnh viễn và thông báo tự dọn sau 30 ngày).
- **Acceptance Criteria**:
  - Tìm kiếm từ khoá tiếng Việt có dấu hiển thị kết quả và cho phép nhảy tới tệp/xem trước.
  - Từ Thùng rác khôi phục hoặc xoá vĩnh viễn cập nhật UI tức thì.
- **Referenced Requirements**: `REQ-FN-007`, `REQ-FN-010`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/routes/Search.svelte`, `web/src/routes/Trash.svelte`, `web/src/routes/Views.svelte`
- **Estimated Effort**: 1 ngày

### [x] Task 3.8: Quản lý liên kết chia sẻ và trang chia sẻ công khai
- **Description**: Xây dựng hộp thoại tạo/copy/xoá link chia sẻ (tuỳ chọn đặt mật khẩu, ngày hết hạn) và trang công khai (`/s/{token}`) cho người nhận xem trước hoặc tải xuống không cần đăng nhập tài khoản NAS.
- **Acceptance Criteria**:
  - Tạo link có mật khẩu → truy cập link yêu cầu nhập mật khẩu đúng mới hiển thị file.
  - Trang công khai hoạt động độc lập, responsive trên điện thoại.
- **Referenced Requirements**: `REQ-FN-011`, `REQ-FN-012`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/components/ShareDialog.svelte`, `web/src/routes/PublicShare.svelte`
- **Estimated Effort**: 1 ngày

### [x] Task 3.9: Dashboard Hệ thống (uPlot lazy chunk, SSE, cảm biến laptop, cài đặt `ntfy`)
- **Description**: Xây dựng trang `Hệ thống` cho admin: thẻ nhiệt độ CPU (Core i7-620M), RAM 4 GB/swap, CPU %/load, Nguồn AC/pin laptop & uptime, bảng Ổ đĩa SSD 128 GB + HDD 320 GB (dung lượng, nhiệt độ, SMART PASSED/FAILED), biểu đồ 24h dùng **uPlot** tách lazy chunk riêng, cập nhật realtime qua SSE, và form chỉnh ngưỡng cảnh báo + topic `ntfy`.
- **Acceptance Criteria**:
  - Bundle uPlot chỉ tải về trình duyệt khi mở route Hệ thống; bundle chính vẫn ≤ 150 KB gzip.
  - Chỉ số hiển thị đúng màu trạng thái xanh/vàng/đỏ và hiển thị `"N/A"` gọn gàng nếu thiếu cảm biến.
- **Referenced Requirements**: `REQ-NFR-007`, `REQ-MON-001`..`REQ-MON-007`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/routes/SystemDashboard.svelte`, `web/src/components/SystemCharts.svelte`
- **Estimated Effort**: 2 ngày

### [x] Task 3.10: Trang Kết nối (Tailscale, Quick Tunnel, SSH, QR ghép Android, quản lý thiết bị)
- **Description**: Xây dựng trang `Kết nối`: hiển thị trạng thái Tailscale, URL Quick Tunnel hiện tại kèm nút `[ Gửi lại ntfy ]`, trạng thái SSH, nút `[ Hiện mã QR ghép điện thoại ]` gọi `POST /devices/pair` và bảng quản lý/thu hồi thiết bị Android đã ghép.
- **Acceptance Criteria**:
  - Hiển thị mã QR rõ nét kèm đồng hồ đếm ngược 5 phút; hết hạn hoặc ghép xong tự làm mới trạng thái.
  - Bấm `[ Gửi lại ntfy ]` và thu hồi thiết bị hoạt động đúng theo API.
- **Referenced Requirements**: `REQ-FN-013`, `REQ-REM-004`, `REQ-SEC-006`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/routes/Connectivity.svelte`, `web/src/components/PairQrModal.svelte`
- **Estimated Effort**: 1.5 ngày

### [x] Task 3.11: Quản trị User/Quota, đồng hồ dung lượng sidebar và chỉ báo nhiệt độ header
- **Description**: Xây dựng trang quản trị user & hạn mức dung lượng (`/admin/users`), đồng hồ hiển thị `used/quota` ở sidebar trái, và widget hiển thị nhiệt độ CPU nhỏ gọn trên thanh header cho admin (bấm để nhảy nhanh sang Dashboard Hệ thống).
- **Acceptance Criteria**:
  - Admin thêm/sửa/xoá user và chỉnh quota trực quan.
  - Chỉ báo nhiệt độ trên header cập nhật theo trạng thái cảnh báo và ẩn với user thường.
- **Referenced Requirements**: `REQ-FN-001`, `REQ-SEC-005`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/src/routes/AdminUsers.svelte`, `web/src/components/StorageMeter.svelte`, `web/src/components/HeaderTempBadge.svelte`
- **Estimated Effort**: 1 ngày

### [x] Task 3.12: Tối ưu Mobile Responsive, Accessibility (WCAG AA) và đo kích thước bundle
- **Description**: Rà soát toàn bộ giao diện trên màn hình điện thoại (drawer sidebar, thao tác chạm, bảng co giãn), sửa toàn bộ lỗi a11y (ARIA label, focus trap modal, điều hướng bàn phím, độ tương phản WCAG AA) và tối ưu kích thước bundle gzip ≤ 150 KB.
- **Acceptance Criteria**:
  - Bundle JS chính (gzip) đo bằng script build ≤ 150 KB.
  - Điểm Lighthouse Performance & Accessibility đạt ≥ 90; có đầy đủ screenshot desktop + mobile.
- **Referenced Requirements**: `REQ-NFR-007`, `REQ-FN-012`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA` (+ `web-design-guidelines`)
- **Target Files/Dirs**: `web/src/`, `web/vite.config.ts`
- **Estimated Effort**: 1.5 ngày

---

## Phase 4: Tích hợp Web + Giám sát (Tuần 6–7)

### [x] Task 4.1: Nhúng `web/dist` vào binary Rust (`rust-embed`) và SPA fallback
- **Description**: Cấu hình pipeline build đóng gói `web/dist` vào crate `server` qua `rust-embed` kèm MIME type chuẩn, cache header cho static asset có hash, và SPA fallback trả `index.html` cho các route phía client (không nuốt `/api/*`).
- **Acceptance Criteria**:
  - Chạy duy nhất 1 file binary `rustdrive` phục vụ trọn vẹn API + Web UI với kích thước binary release ≤ 20 MB.
  - Truy cập trực tiếp URL sâu (ví dụ `/system`, `/drive/folder/123`) reload trang vẫn hoạt động.
- **Referenced Requirements**: `REQ-NFR-004`, `REQ-FN-012`
- **Owner Agent**: `Backend Architect`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `crates/server/src/static_ui.rs`, `crates/server/build.rs`
- **Estimated Effort**: 1 ngày

### [x] Task 4.2: Kiểm thử E2E Playwright toàn luồng (Web, Upload, Share, Dashboard, Cảnh báo)
- **Description**: Viết và chạy bộ kiểm thử E2E Playwright kết nối trực tiếp vào binary RustDrive thật (login, tạo thư mục, upload tus resume, preview, share có mật khẩu, thùng rác, dashboard Hệ thống, trang Kết nối & QR ghép).
- **Acceptance Criteria**:
  - Toàn bộ kịch bản E2E Playwright pass 100% trên headless Chromium và lưu screenshot bằng chứng vào `qa/evidence/`.
- **Referenced Requirements**: `REQ-FN-001`..`REQ-FN-013`, `REQ-MON-005`
- **Owner Agent**: `API Tester`, `EvidenceQA`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `tests/e2e/`
- **Estimated Effort**: 2 ngày

### [x] Task 4.3: Kiểm thử cảnh báo thật (`stress-ng` tăng nhiệt CPU, đầy ổ test → push `ntfy`)
- **Description**: Thực hiện kiểm thử end-to-end phần cứng/môi trường thật: chạy `stress-ng` đẩy nhiệt độ CPU vượt ngưỡng (hoặc ngưỡng test), ghi đầy phân vùng test vượt 90% và kiểm chứng nhận thông báo đẩy trên kênh `ntfy` kèm thông báo hồi phục khi dừng tải.
- **Acceptance Criteria**:
  - Nhận được thông báo `ntfy` trong vòng ≤ 3 phút kể từ khi vượt ngưỡng.
  - Không gửi lặp trong thời gian cooldown 30 phút và gửi đúng tin hồi phục khi hạ tải.
- **Referenced Requirements**: `REQ-MON-006`, `REQ-MON-007`
- **Owner Agent**: `Performance Benchmarker`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `tests/alerts/`
- **Estimated Effort**: 1 ngày

### [x] Task 4.4: Cấu hình PWA manifest và Service Worker cho Web
- **Description**: Thêm `manifest.webmanifest`, bộ icon PWA và service worker cơ bản cache shell tĩnh giúp người dùng Windows/iOS/Android có thể cài đặt RustDrive Web như PWA (không làm sai lệch API realtime `/api/*` hay SSE).
- **Acceptance Criteria**:
  - Chrome/Edge nhận diện hợp lệ tiêu chí cài đặt PWA; API và SSE luôn đi thẳng mạng không bị cache nhầm.
- **Referenced Requirements**: `REQ-FN-012`
- **Owner Agent**: `Frontend Developer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `web/public/manifest.webmanifest`, `web/src/sw.ts`
- **Estimated Effort**: 0.5 ngày

---

## Phase 5: App Android Kotlin + Jetpack Compose (Tuần 6–9)

### [x] Task 5.1: Khung app Android Kotlin/Compose (multi-module, Hilt DI, Material 3/You, 5 tab)
- **Description**: Thiết lập cấu trúc module (`app`, `core-network`, `core-data`, `feature-files`, `feature-backup`, `feature-monitor`), cấu hình Hilt DI, Material 3 / Material You dynamic color, Dark/Light mode dựa trên `Theme.kt` và thanh điều hướng dưới 5 tab (`Drive`, `Ảnh`, `Đã chia sẻ`, `Server`, `Tài khoản`).
- **Acceptance Criteria**:
  - Build và chạy được trên emulator Android 8 (API 26), 11, 14; chuyển qua lại 5 tab mượt mà.
- **Referenced Requirements**: `REQ-NFR-008`, `REQ-AND-001`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/app/`, `android/core-*`, `android/feature-*`
- **Estimated Effort**: 2 ngày

### [x] Task 5.2: Onboarding Android: quét QR ghép thiết bị, nhập URL, mDNS LAN và Android Keystore
- **Description**: Xây dựng luồng đăng nhập lần đầu: quét mã QR hiển thị trên trang Kết nối của web (`POST /devices/pair`), nhập URL thủ công, tự phát hiện NAS trong LAN bằng NsdManager/mDNS, và lưu trữ token thiết bị an toàn trong **Android Keystore** + DataStore.
- **Acceptance Criteria**:
  - Quét QR ghép nối thành công trong 1 lần; token không lưu plaintext trên đĩa.
  - Tự phát hiện được server RustDrive trong cùng mạng LAN.
- **Referenced Requirements**: `REQ-AND-002`, `REQ-SEC-006`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`, `security-audit`
- **Target Files/Dirs**: `android/feature-files/.../onboarding/`, `android/core-data/.../security/`
- **Estimated Effort**: 2 ngày

### [x] Task 5.3: Connection Manager tự chuyển mạch `LAN → Tailscale → Quick Tunnel`
- **Description**: Triển khai lớp quản lý kết nối tự động thử tuần tự LAN → Tailscale → Cloudflare Quick Tunnel với health check timeout < 1,5 giây; hiển thị biểu tượng đường đang dùng; xử lý deeplink từ `ntfy` để cập nhật nhanh URL Quick Tunnel mới; cảnh báo rõ nếu VPN khác làm tắt Tailscale.
- **Acceptance Criteria**:
  - Tắt Wi-Fi chuyển sang 4G hoặc bật/tắt Tailscale: app tự chuyển tuyến và tiếp tục truy cập không báo lỗi chết.
  - Bấm link Quick Tunnel mới từ thông báo cập nhật ngay cấu hình kết nối.
- **Referenced Requirements**: `REQ-AND-003`, `REQ-REM-004`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `android/core-network/.../ConnectionManager.kt`
- **Estimated Effort**: 2 ngày

### [x] Task 5.4: Duyệt file trên Android (Lưới/Danh sách, phân trang, Coil thumbnail, thao tác file)
- **Description**: Xây dựng tab `Drive` và `Đã chia sẻ`: hiển thị lưới/danh sách (`LazyVerticalGrid`), phân trang con trỏ, tải thumbnail WebP qua Coil (có auth header), kéo để làm mới, chọn nhiều, FAB `+` (upload, tạo thư mục, chụp ảnh), đổi tên, di chuyển, gắn sao, xoá vào thùng rác và tạo link chia sẻ.
- **Acceptance Criteria**:
  - Mọi thao tác CRUD hoạt động đồng bộ với server; cuộn danh sách dài đạt 60 fps trên máy thật/emulator.
- **Referenced Requirements**: `REQ-NFR-008`, `REQ-NFR-010`, `REQ-AND-004`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/feature-files/`
- **Estimated Effort**: 2.5 ngày

### [x] Task 5.5: Upload/Download nền với WorkManager + tus và resume khi đổi mạng
- **Description**: Triển khai Worker nền dùng `WorkManager` + `tus-android-client` (kèm foreground service notification cho tệp lớn) hiển thị tiến trình trên thanh trạng thái, cho phép tạm dừng/tiếp tục và tự động resume khi mất mạng, qua chế độ Doze hoặc khi chuyển giữa Wi-Fi và 4G giữa chừng.
- **Acceptance Criteria**:
  - Chuyển Wi-Fi ↔ 4G giữa lúc upload file > 500 MB không làm hỏng dữ liệu, tự resume và hoàn tất khớp SHA-256.
  - Sống sót qua khởi động lại app hoặc Doze.
- **Referenced Requirements**: `REQ-NFR-009`, `REQ-FN-004`, `REQ-AND-005`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/core-data/.../transfer/`
- **Estimated Effort**: 2.5 ngày

### [x] Task 5.6: Trình xem trước trên Android (Ảnh, ExoPlayer Range, PdfRenderer, Text)
- **Description**: Triển khai màn hình xem trước nội bộ: ảnh (pinch-to-zoom, vuốt), video/audio dùng **Media3 / ExoPlayer** stream trực tiếp qua HTTP Range (gắn token thiết bị vào DataSource), PDF dùng **`PdfRenderer`** của Android và xem file text.
- **Acceptance Criteria**:
  - Phát video 1080p stream mượt và tua nhanh qua HTTP Range trên cả LAN lẫn Tailscale.
  - Mở PDF nhiều trang và zoom ảnh không crash/OOM trên máy Android 8.
- **Referenced Requirements**: `REQ-FN-005`, `REQ-AND-008`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/feature-files/.../preview/`
- **Estimated Effort**: 2 ngày

### [x] Task 5.7: Tự động sao lưu ảnh/video (`MediaStore`, ràng buộc Wi-Fi/sạc, `/backup/check`, tab `Ảnh`)
- **Description**: Xây dựng `feature-backup`: tab `Ảnh` hiển thị dòng thời gian ảnh/video theo ngày; màn hình cấu hình chọn album, ràng buộc chỉ Wi-Fi / chỉ khi sạc, tuỳ chọn giữ hoặc xoá bản gốc; WorkManager worker quét `MediaStore`, tính SHA-256 và gọi `POST /backup/check` để chỉ upload các file chưa có trên NAS.
- **Acceptance Criteria**:
  - Chụp ảnh mới khi thoả điều kiện Wi-Fi/sạc tự động sao lưu lên NAS; chạy quét lại không upload trùng file cũ.
  - Không gây ANR khi xử lý hàng đợi 1.000 ảnh.
- **Referenced Requirements**: `REQ-NFR-008`, `REQ-NFR-009`, `REQ-AND-006`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `Performance Benchmarker`
- **Target Files/Dirs**: `android/feature-backup/`
- **Estimated Effort**: 2.5 ngày

### [x] Task 5.8: Share-intent `"Chia sẻ tới RustDrive"` và File Offline (Room)
- **Description**: Đăng ký `ACTION_SEND` / `ACTION_SEND_MULTIPLE` cho phép gửi ảnh, tài liệu từ app khác thẳng vào RustDrive; cấu hình database **Room** lưu cache metadata và các tệp đánh dấu tải offline để xem được khi mất mạng hoàn toàn.
- **Acceptance Criteria**:
  - Từ Thư viện/Chrome bấm Chia sẻ → RustDrive chọn thư mục đích và upload thành công.
  - Bật chế độ máy bay vẫn mở đọc được tệp đã lưu offline trong Room.
- **Referenced Requirements**: `REQ-AND-007`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/core-data/.../local/`, `android/app/src/main/AndroidManifest.xml`
- **Estimated Effort**: 1.5 ngày

### [x] Task 5.9: Màn hình `Server` (`feature-monitor`): nhiệt độ, RAM, CPU, SMART, pin/AC, biểu đồ, đường kết nối
- **Description**: Xây dựng tab `Server` hiển thị đầy đủ chỉ số thời gian thực từ `/system/stats`, `/system/disks`, `/system/history?range=24h`, `/system/connectivity`: nhiệt độ CPU/SSD/HDD, RAM, CPU, SMART, trạng thái pin/AC laptop, biểu đồ 24h, đường kết nối đang dùng và nút mở màn hình **SSH**.
- **Acceptance Criteria**:
  - Số liệu khớp với Web Dashboard Hệ thống; hiển thị `"N/A"` an toàn nếu thiếu cảm biến.
  - Xoay màn hình và chế độ tối hiển thị rõ ràng, không cắt chữ.
- **Referenced Requirements**: `REQ-AND-009`, `REQ-MON-001`, `REQ-MON-002`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/feature-monitor/`
- **Estimated Effort**: 1.5 ngày

### [x] Task 5.10: Tích hợp thông báo `ntfy` (deeplink đăng ký topic) và WorkManager poll dự phòng 15 phút
- **Description**: Hiển thị hướng dẫn và nút deeplink mở app **ntfy** đăng ký đúng topic bí mật của server; đồng thời cài đặt `PeriodicWorkRequest` 15 phút/lần kiểm tra trạng thái cảnh báo dự phòng từ `/system/stats` (nếu admin bật) để đảm bảo không bỏ sót cảnh báo ngay cả khi máy chưa cài app `ntfy`.
- **Acceptance Criteria**:
  - Bấm nút mở topic chuyển đúng sang app `ntfy` (hoặc trang hướng dẫn nếu chưa cài).
  - Poll dự phòng 15 phút phát hiện cảnh báo mới và bắn local notification Android.
- **Referenced Requirements**: `REQ-AND-010`, `REQ-MON-006`, `REQ-SEC-007`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `android/feature-monitor/.../alerts/`
- **Estimated Effort**: 1 ngày

### [x] Task 5.11: Màn hình `SSH` trên Android: copy lệnh `nas`/`nas-ts`, export key, deeplink Termius
- **Description**: Xây dựng màn hình `SSH` (truy cập từ tab `Server`): hiển thị và nút copy 1 chạm lệnh `ssh user@nas` & `ssh user@nas-ts`, hướng dẫn cấu hình key `ed25519` / export public key, và nút deeplink mở trực tiếp **Termius** (hoặc copy cho Termux).
- **Acceptance Criteria**:
  - Copy lệnh và mở deeplink Termius hoạt động đúng trên máy Android.
- **Referenced Requirements**: `REQ-SSH-005`, `REQ-AND-010`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/feature-monitor/.../ssh/`
- **Estimated Effort**: 1 ngày

### [x] Task 5.12: Khoá sinh trắc học (`BiometricPrompt`) và màn hình `Tài khoản` / Cài đặt
- **Description**: Xây dựng tab `Tài khoản` & Cài đặt: quản lý hồ sơ server, tuỳ chỉnh thứ tự ưu tiên `LAN / Tailscale / Quick Tunnel`, cấu hình topic `ntfy`, quản lý dung lượng cache offline và bật/tắt khoá ứng dụng bằng vân tay/sinh trắc học qua `BiometricPrompt`.
- **Acceptance Criteria**:
  - Khi bật khoá sinh trắc học, thoát ra nền và mở lại app bắt buộc xác thực vân tay/PIN thiết bị mới cho truy cập.
- **Referenced Requirements**: `REQ-AND-011`
- **Owner Agent**: `Mobile App Builder`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/app/.../settings/`, `android/core-data/.../biometric/`
- **Estimated Effort**: 1 ngày

### [x] Task 5.13: Đóng gói release Android (R8 shrink, ký APK/AAB trong CI, GitHub Releases)
- **Description**: Cấu hình ProGuard/R8 rules cho toàn bộ thư viện (`Retrofit`, `kotlinx.serialization`, `Room`, `ExoPlayer`, `tus`), thiết lập keystore signing trong GitHub Actions CI để tự động build APK/AAB release và đính kèm lên GitHub Releases.
- **Acceptance Criteria**:
  - APK release đã ký có kích thước **≤ 15 MB** và chạy đầy đủ tính năng (không mất class do R8).
- **Referenced Requirements**: `REQ-NFR-008`, `REQ-AND-012`
- **Owner Agent**: `DevOps Automator`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `android/app/build.gradle.kts`, `android/app/proguard-rules.pro`, `.github/workflows/android-release.yml`
- **Estimated Effort**: 1 ngày

---

## Phase 6: Truy cập từ xa, SSH & Cấu hình Laptop 24/7 (Tuần 3–4, song song)

### [x] Task 6.1: Hardening OpenSSH (`ed25519` key-only), `ufw` (LAN + `tailscale0`) và `fail2ban`
- **Description**: Viết bộ cấu hình và script áp dụng trong `deploy/ssh/`: cấu hình `sshd_config.d/rustdrive.conf` (`PasswordAuthentication no`, `PermitRootLogin no`, chỉ nhận `ed25519`, `AllowUsers`), luật `ufw` chỉ mở port 22 cho LAN và `tailscale0`, và cấu hình `fail2ban` jail bảo vệ `sshd`.
- **Acceptance Criteria**:
  - Đăng nhập SSH bằng mật khẩu hoặc `root` bị từ chối; đăng nhập từ IP ngoài LAN/Tailscale bị chặn ở firewall.
  - Brute-force thử sai bị `fail2ban` ban đúng chính sách.
- **Referenced Requirements**: `REQ-SSH-001`, `REQ-SSH-002`, `REQ-SSH-003`
- **Owner Agent**: `Infrastructure Maintainer`
- **QA Agent**: `security-audit`
- **Target Files/Dirs**: `deploy/ssh/`
- **Estimated Effort**: 1 ngày

### [x] Task 6.2: Script cài Tailscale (`tailscale-setup.sh`, `up --ssh`, `serve` HTTPS) & hướng dẫn
- **Description**: Tạo script `deploy/remote/tailscale-setup.sh` tự cài Tailscale trên Ubuntu Server, chạy `tailscale up --ssh`, thiết lập `tailscale serve` reverse proxy HTTPS tới `http://localhost:8080`, và viết tài liệu cài client Tailscale trên Windows & Android trong `docs/remote-access.md`.
- **Acceptance Criteria**:
  - Từ điện thoại 4G cài Tailscale truy cập được cả Web HTTPS (`https://nas.<tailnet>.ts.net`) lẫn SSH (`nas-ts`).
- **Referenced Requirements**: `REQ-REM-001`, `REQ-REM-002`
- **Owner Agent**: `Infrastructure Maintainer`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `deploy/remote/tailscale-setup.sh`, `docs/remote-access.md`
- **Estimated Effort**: 1 ngày

### [x] Task 6.3: Service `cloudflared-quick.service` + wrapper bắt URL ghi `/run/rustdrive/quick-tunnel-url`
- **Description**: Tạo `deploy/remote/cloudflared-quick.service` và wrapper script chạy `cloudflared tunnel --url http://localhost:8080`, phân tích `stderr` bắt URL `https://*.trycloudflare.com` mới nhất và ghi nguyên tử vào `/run/rustdrive/quick-tunnel-url` để `rustdrive` phát hiện và đẩy qua `ntfy`.
- **Acceptance Criteria**:
  - Restart `cloudflared-quick.service`: URL mới xuất hiện trong `/run/rustdrive/quick-tunnel-url`, cập nhật trang Kết nối và gửi tin `ntfy` trong **< 30 giây**.
  - Truy cập URL `*.trycloudflare.com` từ mạng 4G mở được Web bình thường.
- **Referenced Requirements**: `REQ-REM-001`, `REQ-REM-003`, `REQ-REM-004`
- **Owner Agent**: `Infrastructure Maintainer`, `Cloudflare specialist`
- **QA Agent**: `API Tester`
- **Target Files/Dirs**: `deploy/remote/cloudflared-quick.service`, `deploy/remote/cloudflared-quick-wrapper.sh`, `docs/remote-access.md`
- **Estimated Effort**: 1 ngày

### [x] Task 6.4: Tài liệu nâng cấp Named Tunnel + Cloudflare Access cho v1.x (`docs/cloudflare-tunnel.md`)
- **Description**: Soạn hướng dẫn chi tiết cách chuyển đổi từ Quick Tunnel sang Cloudflare Named Tunnel + Cloudflare Access (`nas-cf` cho cả Web và SSH qua `cloudflared access ssh`) khi người dùng mua tên miền riêng trong tương lai.
- **Acceptance Criteria**:
  - Tài liệu `docs/cloudflare-tunnel.md` đầy đủ bước cấu hình DNS, tunnel credentials, Access policy và đoạn `~/.ssh/config` mẫu cho `nas-cf`.
- **Referenced Requirements**: `REQ-REM-006`, `REQ-SSH-004`
- **Owner Agent**: `Cloudflare specialist`
- **QA Agent**: `Infrastructure Maintainer`
- **Target Files/Dirs**: `docs/cloudflare-tunnel.md`
- **Estimated Effort**: 0.5 ngày

### [x] Task 6.5: Script Windows `setup-ssh.ps1`, profile Windows Terminal & hướng dẫn VS Code Remote-SSH
- **Description**: Viết `tools/windows/setup-ssh.ps1` (kiểm tra/bật OpenSSH Client trên Windows 10/11, sinh key `ed25519`, đẩy public key lên server, ghi `~/.ssh/config` với `nas` + `nas-ts` + comment mẫu `nas-cf`, thêm profile `"RustDrive NAS"` vào Windows Terminal) và soạn `docs/ssh-windows.md` hướng dẫn dùng VS Code Remote-SSH.
- **Acceptance Criteria**:
  - Chạy `setup-ssh.ps1` trên máy Windows sạch → `ssh nas` và `ssh nas-ts` kết nối không cần nhập lại mật khẩu, Windows Terminal có sẵn profile mới.
- **Referenced Requirements**: `REQ-SSH-004`
- **Owner Agent**: `Infrastructure Maintainer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `tools/windows/setup-ssh.ps1`, `tools/windows/wt-profile.json`, `docs/ssh-windows.md`
- **Estimated Effort**: 1 ngày

### [x] Task 6.6: Cấu hình Laptop 24/7 (`deploy/laptop/`: không sleep khi đóng nắp, tắt màn hình, `hdparm`, shutdown < 15% pin)
- **Description**: Tạo bộ cấu hình và script trong `deploy/laptop/`: cấu hình `systemd-logind` (`HandleLidSwitch=ignore`), kernel/GRUB `consoleblank=60`, quy tắc `hdparm -S` spindown cho HDD 320 GB, và dịch vụ/timer kiểm tra `/sys/class/power_supply/*` tự động `systemctl poweroff` sạch khi mất nguồn AC và pin xuống dưới **15%**.
- **Acceptance Criteria**:
  - Đóng nắp laptop giữ kết nối ping/SSH liên tục không sleep; màn hình tự tắt sau 60s; HDD spindown sau thời gian rảnh.
  - Mô phỏng/test rút sạc để pin < 15% kích hoạt shutdown sạch an toàn cho SQLite WAL và HDD.
- **Referenced Requirements**: `REQ-HW-006`, `REQ-MON-006`
- **Owner Agent**: `Infrastructure Maintainer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `deploy/laptop/`
- **Estimated Effort**: 1 ngày

### [x] Task 6.7: Hướng dẫn SSH từ Android bằng Termius & Termux (`docs/ssh-android.md`)
- **Description**: Soạn hướng dẫn chi tiết có ảnh chụp màn hình từng bước cấu hình **Termius** và **Termux** trên Android sử dụng key `ed25519` để SSH vào `nas` (LAN) và `nas-ts` (Tailscale).
- **Acceptance Criteria**:
  - Tài liệu `docs/ssh-android.md` rõ ràng, có ảnh minh hoạ từng bước cho cả Termius và Termux.
- **Referenced Requirements**: `REQ-SSH-005`
- **Owner Agent**: `marketing-content-creator`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `docs/ssh-android.md`
- **Estimated Effort**: 0.5 ngày

### [x] Task 6.8: Review bảo mật lớp truy cập từ xa, SSH, firewall và topic `ntfy`
- **Description**: Kiểm tra toàn bộ cấu hình Tailscale, Quick Tunnel wrapper, `sshd`, `ufw`, `fail2ban`, quyền file `/run/rustdrive/*` và chính sách topic `ntfy` nhằm loại bỏ mọi nguy cơ lộ SSH ra Internet hay rò rỉ thông tin nhạy cảm.
- **Acceptance Criteria**:
  - Báo cáo rà soát xác nhận không còn lỗ hổng High/Critical; port 22 bị chặn hoàn toàn từ Internet.
- **Referenced Requirements**: `REQ-REM-001`, `REQ-SSH-001`..`REQ-SSH-003`, `REQ-SEC-007`, `REQ-SEC-008`
- **Owner Agent**: `security-audit`
- **QA Agent**: `AgentsOrchestrator` (Gate 6 review)
- **Target Files/Dirs**: `docs/security-review.md` (phần remote/SSH)
- **Estimated Effort**: 1 ngày

---

## Phase 7: Tối ưu, bảo mật & đóng gói (Tuần 10–11)

### [ ] Task 7.1: Benchmark server trên Laptop Core i7-620M (4 GB RAM, SSD 128 GB + HDD 320 GB)
- **Description**: Đo đạc hiệu năng thực tế trên phần cứng mục tiêu Core i7-620M: RAM idle, peak RAM khi tải 5 luồng `oha`, CPU overhead `sysmon`, thời gian khởi động trên SSD, tốc độ stream SSD/HDD và kiểm tra không xảy ra lỗi `SIGILL` (không AVX/AVX2).
- **Acceptance Criteria**:
  - Đạt mọi chỉ số `REQ-NFR-001`..`REQ-NFR-006` và `REQ-NFR-010`; ghi nhận số liệu vào `docs/benchmarks.md`.
- **Referenced Requirements**: `REQ-HW-001`..`REQ-HW-005`, `REQ-NFR-001`..`REQ-NFR-006`, `REQ-NFR-010`
- **Owner Agent**: `Performance Benchmarker`
- **QA Agent**: `AgentsOrchestrator`
- **Target Files/Dirs**: `docs/benchmarks.md`
- **Estimated Effort**: 1.5 ngày

### [ ] Task 7.2: Benchmark app Android (RAM, pin khi sao lưu 1.000 ảnh, Macrobenchmark 60 fps)
- **Description**: Đo hiệu năng ứng dụng Android trên máy thật / Android 8, 11, 14: RAM tiêu thụ, mức hao pin khi sao lưu 1.000 ảnh qua WorkManager, độ mượt cuộn danh sách (Macrobenchmark) và kiểm tra không xảy ra ANR.
- **Acceptance Criteria**:
  - Cuộn danh sách đạt 60 fps, 0 ANR khi sao lưu 1.000 ảnh; kích thước APK ≤ 15 MB; bổ sung kết quả vào `docs/benchmarks.md`.
- **Referenced Requirements**: `REQ-NFR-008`, `REQ-NFR-009`
- **Owner Agent**: `Performance Benchmarker`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `docs/benchmarks.md`, `android/macrobenchmark/`
- **Estimated Effort**: 1.5 ngày

### [x] Task 7.3: Audit bảo mật toàn hệ thống (`cargo audit`, `cargo deny`, OWASP, QR/token, `/system/*`, MobSF)
- **Description**: Thực hiện kiểm toán bảo mật tổng thể trên cả Rust backend, Web frontend và Android APK (chạy `cargo audit`, `cargo deny`, quét APK với MobSF/checklist, kiểm thử lại path traversal, Argon2id, rate-limit, RBAC `/system/*`, QR single-use 5 phút, `ntfy` topic) và xuất báo cáo `docs/security-review.md`.
- **Acceptance Criteria**:
  - 0 lỗ hổng High/Critical tồn đọng; mọi dependency tuân thủ license hợp lệ.
- **Referenced Requirements**: `REQ-SEC-001`..`REQ-SEC-008`
- **Owner Agent**: `security-audit`
- **QA Agent**: `AgentsOrchestrator`
- **Target Files/Dirs**: `docs/security-review.md`
- **Estimated Effort**: 1.5 ngày

### [x] Task 7.4: Build release `x86_64` musl (SSE4.2/AES-NI, không AVX) + ARM tuỳ chọn, gói `.deb` và `Dockerfile`
- **Description**: Hoàn thiện pipeline đóng gói release trong `deploy/debian/`, `deploy/Dockerfile`, `deploy/rustdrive.service`, `deploy/Caddyfile.example` và GitHub Actions để tạo binary tĩnh `x86_64-unknown-linux-musl` (tối ưu `lto="fat"`, không AVX), gói `.deb`, image Docker và bản build ARM tuỳ chọn.
- **Acceptance Criteria**:
  - Binary release ≤ 20 MB, chạy trên Ubuntu Server 22.04/24.04 không phụ thuộc glibc version mới; gói `.deb` cài đặt và bật `rustdrive.service` sạch sẽ.
- **Referenced Requirements**: `REQ-HW-001`, `REQ-HW-002`, `REQ-NFR-004`, `REQ-NFR-006`
- **Owner Agent**: `DevOps Automator`
- **QA Agent**: `Infrastructure Maintainer`
- **Target Files/Dirs**: `deploy/rustdrive.service`, `deploy/Caddyfile.example`, `deploy/Dockerfile`, `deploy/debian/`, `.github/workflows/release.yml`
- **Estimated Effort**: 1.5 ngày

### [x] Task 7.5: Script cài đặt một dòng `deploy/install.sh` (phân tầng SSD/HDD + tuỳ chọn dịch vụ)
- **Description**: Viết `deploy/install.sh` cho Ubuntu Server 22.04/24.04: cài RustDrive, hướng dẫn/cấu hình phân tầng SSD (DB/thumbs/`tmp/`) và HDD (`/mnt/data/blobs`), hỏi tương tác để bật Tailscale, Cloudflare Quick Tunnel, hardening SSH, SMART timer và cấu hình laptop 24/7.
- **Acceptance Criteria**:
  - Test trên máy Ubuntu Server sạch: cài đặt hoàn tất và chạy đầy đủ dịch vụ trong **< 10 phút**.
- **Referenced Requirements**: `REQ-HW-001`, `REQ-HW-004`..`REQ-HW-006`, `REQ-REM-002`, `REQ-REM-003`, `REQ-SSH-001`
- **Owner Agent**: `Infrastructure Maintainer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `deploy/install.sh`
- **Estimated Effort**: 1.5 ngày

### [x] Task 7.6: Kịch bản & script Backup/Restore (SQLite `.backup` SSD → HDD + `rsync` blobs)
- **Description**: Tạo script/timer sao lưu định kỳ SQLite DB từ SSD sang phân vùng HDD bằng lệnh `sqlite3 .backup` an toàn cho WAL, kèm quy trình `rsync` `/mnt/data/blobs` ra ổ dự phòng ngoài và tài liệu hướng dẫn khôi phục trong `docs/ops-guide.md`.
- **Acceptance Criteria**:
  - Test xoá giả lập DB trên SSD rồi chạy restore từ bản backup trên HDD: hệ thống khởi động lại toàn vẹn dữ liệu 100%, `rustdrive fsck` báo sạch.
- **Referenced Requirements**: `REQ-HW-004`, `REQ-HW-005`, `REQ-SEC-003`
- **Owner Agent**: `Infrastructure Maintainer`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `deploy/backup-db.sh`, `docs/ops-guide.md`
- **Estimated Effort**: 1 ngày

### [x] Task 7.7: Bộ tài liệu hướng dẫn người dùng cuối (`README.md`, cài server, Android, SSH, Remote, `ntfy`, FAQ)
- **Description**: Hoàn thiện `README.md` và bộ tài liệu hướng dẫn có ảnh minh hoạ cho người mới: cài đặt server trên laptop cũ, cài và dùng app Android, thiết lập SSH Windows/Android, thiết lập Tailscale & Quick Tunnel, cấu hình `ntfy` và mục hỏi đáp FAQ / xử lý sự cố.
- **Acceptance Criteria**:
  - Người dùng mới có thể làm theo từng bước từ đầu đến khi truy cập được từ ngoài nhà mà không cần hỏi thêm.
- **Referenced Requirements**: `REQ-REM-006`, `REQ-SSH-004`, `REQ-SSH-005`
- **Owner Agent**: `marketing-content-creator`
- **QA Agent**: `EvidenceQA`
- **Target Files/Dirs**: `README.md`, `docs/*.md`
- **Estimated Effort**: 1.5 ngày

---

## Phase 8: Nghiệm thu & phát hành (Tuần 12)

### [x] Task 8.1: Nghiệm thu tích hợp cuối cùng theo toàn bộ đặc tả (`docs/release-certification.md`)
- **Description**: Chạy kiểm định độc lập toàn bộ hệ thống (Web + Android trên Android 8/11/14 + kịch bản "đi ra ngoài" 4G qua Tailscale & Quick Tunnel + SSH Windows/Android + giám sát nhiệt độ/SMART/pin laptop + toàn bộ ca biên mục Chất lượng). Mặc định đánh giá khắt khe `"NEEDS WORK"` cho tới khi có đủ bằng chứng thực tế.
- **Acceptance Criteria**:
  - Báo cáo `docs/release-certification.md` ghi đầy đủ bằng chứng cho từng nhóm `REQ-*` và đạt kết luận **READY**.
- **Referenced Requirements**: Toàn bộ `REQ-HW-*`, `REQ-NFR-*`, `REQ-FN-*`, `REQ-AND-*`, `REQ-REM-*`, `REQ-SSH-*`, `REQ-MON-*`, `REQ-SEC-*`
- **Owner Agent**: `testing-reality-checker`
- **QA Agent**: `AgentsOrchestrator`
- **Target Files/Dirs**: `docs/release-certification.md`
- **Estimated Effort**: 1.5 ngày

### [ ] Task 8.2: Đánh tag `v1.0.0`, phát hành binary + `.deb` + APK và Release Notes
- **Description**: Sau khi `docs/release-certification.md` đạt `READY`, tạo git tag `v1.0.0`, chạy workflow release công bố binary `x86_64` musl (và ARM tuỳ chọn), gói `.deb`, APK Android đã ký lên GitHub Releases kèm Release Notes tiếng Việt/Anh rõ ràng.
- **Acceptance Criteria**:
  - Trang GitHub Releases `v1.0.0` có đủ checksum SHA-256, tệp binary server (≤ 20 MB), gói `.deb`, APK Android (≤ 15 MB) và ghi chú phát hành hoàn chỉnh.
- **Referenced Requirements**: `REQ-NFR-004`, `REQ-NFR-008`, `REQ-AND-012`
- **Owner Agent**: `DevOps Automator`, `AgentsOrchestrator`
- **QA Agent**: `testing-reality-checker`
- **Target Files/Dirs**: `.github/workflows/release.yml`, `CHANGELOG.md`
- **Estimated Effort**: 0.5 ngày
