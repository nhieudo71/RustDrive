# Báo cáo Kiểm toán Bảo mật Toàn diện — RustDrive (Tasks 6.8 & 7.3)

**Ngày kiểm toán ban đầu:** 2026-12-03  
**Ngày tái kiểm toán (Re-Audit):** 2026-12-03  
**Phạm vi kiểm tra:** Rust backend (`crates/core`, `crates/db`, `crates/server`, `crates/storage`, `crates/sysmon`, `crates/thumbs`), Web frontend (`web/src`, `web/public/sw.js`), Android app (`android/*`), Hạ tầng & Triển khai (`deploy/*`, `tools/windows/setup-ssh.ps1`).  
**Phương pháp:** Kiểm tra tĩnh trực tiếp trên mã nguồn (`source-first`), đối chiếu biên tin cậy (*trust boundary*), không chỉnh sửa mã nguồn ứng dụng, không thử nghiệm trên hệ thống production.

---

## 1. Tóm tắt Điều hành & Quyết định Phát hành

### Kết luận Chứng nhận Phát hành (Sau Tái kiểm toán): **ĐẠT ĐIỀU KIỆN PHÁT HÀNH (READY FOR RELEASE — PENDING CI/HOST CHECKS)**

Sau khi 4 luồng kỹ thuật (`backend-architect`, `mobile-app-builder`, `frontend-developer`, `infra-maintainer`) triển khai bản vá, cuộc tái kiểm toán trực tiếp trên mã nguồn xác nhận **toàn bộ 03 lỗ hổng mức High, 07 mức Medium, 06 mức Low và 03/04 mục Info đã được khắc phục đúng bản chất**.

- **Số lượng lỗ hổng mở hiện tại:** **Critical = 0**, **High = 0**, **Medium = 0**, **Low = 0**.
- **Điều kiện vận hành/CI còn lại (`INFO-04`):** Cần chạy `cargo audit` (không có sẵn trong môi trường sandbox cục bộ), `npm audit` có kết nối mạng, kiểm thử Gradle trên Android (`QuickTunnelUrlValidatorTest`), và kiểm tra cú pháp/chạy thử `bash -n` + systemd units trên máy chủ Ubuntu mục tiêu trong quy trình CI/CD trước khi đóng gói phát hành cuối cùng.

| Mức độ | Ban đầu | Hiện tại (Sau Re-Audit) | Danh sách tóm tắt & Trạng thái |
|---|---:|---:|---|
| **Critical** | 0 | **0** | Không có |
| **High** | 3 | **0** | `HIGH-01` **Đã khắc phục**; `HIGH-02` **Đã khắc phục**; `HIGH-03` **Đã khắc phục** |
| **Medium** | 7 | **0** | `MEDIUM-01`..`MEDIUM-07` **Đã khắc phục** |
| **Low** | 6 | **0** | `LOW-01`..`LOW-06` **Đã khắc phục** |
| **Info** | 4 | **1 (CI/Ops)** | `INFO-01`..`INFO-03` **Đã khắc phục**; `INFO-04` (Kiểm toán phụ thuộc & kiểm thử CI/host) + lưu ý vận hành Tailscale `--ssh` & LAN HTTP IP trên Android 9+ |

---

## 2. Bảng Đánh giá Tuân thủ Các Yêu cầu Bảo mật Cốt lõi

| Hạng mục kiểm tra | Trạng thái sau tái kiểm toán | Tham chiếu mã nguồn đã xác minh |
|---|---|---|
| **Path traversal / Symlink escape (`REQ-SEC-001`, `REQ-SEC-002`)** | **Đạt** (Rust, Android Download & `collect-smart.sh` `O_EXCL` + `/run/rustdrive` `0750 root:rustdrive`) | `crates/core/src/nodes.rs`, `crates/storage/src/lib.rs`, `android/.../FileDownloadWorker.kt:55`, `deploy/collect-smart.sh:14-138`, `deploy/rustdrive-tmpfiles.conf` |
| **Argon2id & Constant-time** | **Đạt** (`m=19456, t=2, p=1`, `OsRng`, `subtle::ConstantTimeEq`, dummy Argon2id timing guard) | `crates/core/src/auth.rs:14-88`, `crates/server/src/routes/auth.rs:24-33,140-157` |
| **Cookie flags (`HttpOnly`, `SameSite`, `Secure`)** | **Đạt** (`HttpOnly; SameSite=Lax`, tự động gắn `; Secure` khi qua trusted HTTPS proxy hoặc `cookie_secure=true`) | `crates/server/src/routes/auth.rs:35-76,105-201` |
| **Session storage & revocation** | **Đạt** (`sessions.token` lưu SHA-256 hash; đổi mật khẩu / vô hiệu hóa tài khoản xóa toàn bộ sessions) | `crates/db/src/sessions.rs:16-66`, `crates/db/src/users.rs:146-152` |
| **Rate limiting (`429`)** | **Đạt** (chỉ tin cậy `CF-Connecting-IP`/`X-Forwarded-For` từ loopback/trusted proxies, dùng `ConnectInfo<SocketAddr>`, thêm giới hạn theo username) | `crates/server/src/main.rs:40-44`, `crates/server/src/middleware.rs:25-75`, `crates/server/src/routes/auth.rs:125-138` |
| **Thu hồi thiết bị (`401` tức thì)** | **Đạt** (kiểm tra `d.revoked_at IS NULL AND u.disabled = 0` trên mọi request) | `crates/db/src/devices.rs:167-180`, `crates/server/src/middleware.rs:105-120` |
| **QR Pairing 5 phút dùng 1 lần (`REQ-SEC-006`)** | **Đạt** (24 byte `OsRng`, SHA-256 hash, TTL 300s, `UPDATE ... WHERE used_at IS NULL` atomic trong transaction) | `crates/core/src/devices.rs:13-73`, `crates/db/src/devices.rs:47-125` |
| **RBAC `/system/*`, `/admin/*`, SSE (`403`)** | **Đạt** (`AdminUser` bắt buộc trên mọi route `/system/*` kể cả SSE `/system/stream` và `/admin/users*`) | `crates/server/src/lib.rs:83-106`, `crates/server/src/middleware.rs:141-162` |
| **tus quota, khóa đồng thời & ghi nguyên tử** | **Đạt** (tính `pending_bytes`, giới hạn 32 open uploads/user, purge expired uploads, per-upload `Mutex` và `DefaultBodyLimit` cô lập) | `crates/db/src/uploads.rs:27-82,186-203`, `crates/server/src/tasks.rs:46-58`, `crates/server/src/state.rs:36,103-113`, `crates/server/src/lib.rs:27-36` |
| **Share links công khai** | **Đạt** (128-bit token, Argon2id, mật khẩu 6..=128 ký tự, header `X-Share-Password`, `attachment` + `CSP: sandbox`) | `crates/core/src/shares.rs:8-33`, `crates/server/src/routes/shares.rs:50-62,91-222` |
| **Web XSS / CSP / CORS / Service Worker** | **Đạt** (`CSP`, `X-Frame-Options: SAMEORIGIN`, CORS tắt mặc định trừ `allowed_origins`, không `{@html}`, `iframe` sandbox, SW không cache `/api/*`) | `crates/server/src/lib.rs:23,113-160`, `web/src/components/PairQrModal.svelte:36-43,126-132`, `web/src/components/PreviewModal.svelte:265-270`, `web/public/sw.js:32-39` |
| **Android Keystore / Backup / Intent / Cleartext / R8** | **Đạt** (Keystore AES-256-GCM, `allowBackup="false"`, `QuickTunnelUrlValidator` + dialog xác nhận, `network_security_config`, `BearerDeviceInterceptor` RFC1918 guard, logging chỉ bật khi `DEBUG`) | `SecureTokenStore.kt`, `MainActivity.kt:127-157,201-210`, `QuickTunnelUrlValidator.kt`, `network_security_config.xml`, `BearerDeviceInterceptor.kt`, `NetworkModule.kt:62-69` |
| **SSH / UFW / Fail2ban / Systemd / TOML** | **Đạt** (`AppConfig` parse đúng schema TOML lồng nhau + `deny_unknown_fields`, phân quyền `/run/rustdrive` `0750 root:rustdrive`, `install.sh` kiểm tra SHA-256) | `crates/server/src/config.rs:61-352`, `deploy/rustdrive.toml.example`, `deploy/install.sh`, `deploy/ssh/*`, `deploy/rustdrive.service` |

---

## 3. Chi tiết Các Phát hiện Bảo mật Ban đầu (Kèm Trạng thái Khắc phục)

### Các lỗ hổng mức HIGH

#### [HIGH-01] Chiếm đoạt Deep Link (`ACTION_VIEW`) trên Android cho phép cướp Endpoint Quick Tunnel & đánh cắp Device Bearer Token — **ĐÃ KHẮC PHỤC**
- **Vị trí ban đầu:** `android/app/src/main/AndroidManifest.xml:82-96`, `MainActivity.kt`, `ConnectionManager.kt`, `BearerDeviceInterceptor.kt`.
- **Mô tả vấn đề gốc:** `MainActivity` xử lý `ACTION_VIEW` (`rustdrive://tunnel?url=...` và `https://*.trycloudflare.com`) và tự động ghi đè `quickTunnelUrl` không cần xác thực domain/scheme hay xác nhận người dùng, dẫn tới lộ `Authorization: Bearer <device_token>` nếu bị chuyển hướng sang URL giả mạo.
- **Xác minh khắc phục:**
  - `QuickTunnelUrlValidator.isValid` (`QuickTunnelUrlValidator.kt:22-41`) bắt buộc scheme `https://`, cấm `userInfo`/`@`/`query`/`fragment`, cấm port tùy chỉnh (chỉ `-1` hoặc `443`), cấm path khác `/`, và ép host khớp chính xác `^[a-z0-9-]+\.trycloudflare\.com$`.
  - `MainActivity.handleIncomingIntent` (`MainActivity.kt:201-210`) lọc qua `QuickTunnelUrlValidator.isValid(...)` và chỉ gán `pendingQuickTunnelUpdate = validatedUrl`, buộc hiển thị `AlertDialog` xác nhận tường minh (`MainActivity.kt:127-157`) trước khi ghi vào `ServerProfileStore` / `ConnectionManager`.
  - `AccountSettingsViewModel.updateQuickTunnelUrl` (`AccountSettingsViewModel.kt:108-120`) cũng kiểm tra qua `QuickTunnelUrlValidator.isValid`.

#### [HIGH-02] Vượt cơ chế giới hạn tốc độ (`RateLimiter`) qua giả mạo header `CF-Connecting-IP` / `X-Forwarded-For` và dùng chung bucket `"local"` — **ĐÃ KHẮC PHỤC**
- **Vị trí ban đầu:** `crates/server/src/middleware.rs`, `crates/server/src/main.rs`, `routes/{auth,devices,shares}.rs`.
- **Mô tả vấn đề gốc:** `client_ip_key` tin cậy `cf-connecting-ip`/`x-forwarded-for` từ mọi peer và gộp các kết nối trực tiếp vào `"local"`.
- **Xác minh khắc phục:**
  - `crates/server/src/main.rs:40-44` bật `build_router(state).into_make_service_with_connect_info::<SocketAddr>()`.
  - `crates/server/src/middleware.rs:26-75` bổ sung `OptionalPeerIp` và `is_trusted_proxy_ip`: chỉ đọc `CF-Connecting-IP`/`X-Forwarded-For` (phải parse hợp lệ thành `IpAddr`) khi `peer_ip` là loopback hoặc nằm trong `trusted_proxies`; các peer không tin cậy dùng thẳng `peer_ip.to_string()`.
  - `crates/server/src/routes/auth.rs:130-138` bổ sung thêm bucket giới hạn theo `("auth_login_user", normalized_user)` (20 lần / 15 phút) để chống brute-force phân tán qua proxy.

#### [HIGH-03] Lệch schema giữa `deploy/rustdrive.toml.example` và `AppConfig` khiến cấu hình `ntfy_topic`, đường dẫn lưu trữ và bảo mật bị âm thầm bỏ qua — **ĐÃ KHẮC PHỤC**
- **Vị trí ban đầu:** `crates/server/src/config.rs`, `deploy/rustdrive.toml.example`, `deploy/install.sh`, `deploy/debian/postinst`, `deploy/rustdrive.service`.
- **Mô tả vấn đề gốc:** `AppConfig` phẳng bỏ qua các bảng `[server]`, `[storage]`, `[alerts]`, `[sysmon]`, `[auth]` trong `rustdrive.toml.example`.
- **Xác minh khắc phục:**
  - `crates/server/src/config.rs:61-352` bổ sung `RawTomlConfig` với `#[serde(deny_unknown_fields, default)]` và các struct section (`ServerSection`, `StorageSection`, `DatabaseSection`, `ThumbsSection`, `SysmonSection`, `AlertsSection`, `AuthSection`) cùng alias (`thumb_cache_dir`, `ntfy_server`), đọc đầy đủ cả schema lồng nhau lẫn phẳng và báo lỗi rõ nếu có khóa lạ.
  - `deploy/rustdrive.toml.example:6-87` đồng bộ khóa chuẩn (`thumbs_dir`, `ntfy_url`, `quick_tunnel_url_path = "/run/rustdrive/tunnel/quick-tunnel-url"`, `allowed_origins`, `trusted_proxies`, `cookie_secure`).
  - `crates/server/src/config.rs:480-551` có unit test dùng `include_str!("../../../deploy/rustdrive.toml.example")` kiểm chứng parse thành công mọi trường trọng yếu và kiểm tra `rejects_unknown_toml_keys_loudly`.

---

### Các lỗ hổng mức MEDIUM

#### [MEDIUM-01] `DefaultBodyLimit::disable()` áp dụng toàn cục — **ĐÃ KHẮC PHỤC**
- **Xác minh:** `crates/server/src/lib.rs:27-36` tách riêng `tus_chunk_route` (`/uploads/{id}`) để gắn `.layer(DefaultBodyLimit::disable())`, giữ nguyên giới hạn mặc định 2 MiB của Axum cho toàn bộ endpoint JSON khác. Được kiểm chứng qua test trong `security_remediations.rs:211-224` (3 MiB login trả `413`).

#### [MEDIUM-02] Thiếu `Content-Security-Policy` / `X-Frame-Options`, phục vụ inline HTML/SVG & `<iframe>` PDF không `sandbox` — **ĐÃ KHẮC PHỤC**
- **Xác minh:**
  - `crates/server/src/lib.rs:23,113-124` áp dụng `Content-Security-Policy` (`DEFAULT_SPA_CSP`), `X-Frame-Options: SAMEORIGIN`, và `X-Content-Type-Options: nosniff`.
  - `crates/server/src/routes/transfers.rs:368-387,417-426,441-444,467-470` ép `Content-Disposition: attachment` cho mọi MIME có khả năng chứa script/sniffable (`text/html`, `application/xhtml+xml`, `image/svg+xml`, `application/xml`, `text/xml`, `application/javascript`, `text/javascript`, `application/ecmascript`, `application/octet-stream`, `""`) và gắn `Content-Security-Policy: sandbox` trên mọi phản hồi tải/xem nội dung file.
  - `web/src/lib/format.ts:115-142` chặn `BLOCKED_ACTIVE_MIMES` khỏi xem trước trực tiếp; `web/src/components/PreviewModal.svelte:268` thêm `sandbox="allow-same-origin"` cho `<iframe>` xem PDF.

#### [MEDIUM-03] `CorsLayer::permissive()` quá rộng — **ĐÃ KHẮC PHỤC**
- **Xác minh:** `crates/server/src/lib.rs:127-160` gỡ bỏ `CorsLayer::permissive()`. Mặc định không phát header `Access-Control-Allow-Origin` (same-origin); chỉ bật `CorsLayer` với `AllowOrigin::list(...)` và danh sách method/header cho phép khi `config.allowed_origins` (hoặc `RUSTDRIVE_ALLOWED_ORIGINS`) được cấu hình tường minh.

#### [MEDIUM-04] Thiếu cờ `Secure` trên cookie `rustdrive_session` khi qua HTTPS proxy — **ĐÃ KHẮC PHỤC**
- **Xác minh:** `crates/server/src/routes/auth.rs:35-66,105-111,172-178,195-201` hàm `is_https_request` tự động gắn `; Secure` khi `cookie_secure == true` hoặc khi nhận được `X-Forwarded-Proto: https` / `CF-Visitor: {"scheme":"https"}` từ trusted proxy (`is_trusted_proxy_ip`), vẫn giữ tương thích HTTP trên LAN trực tiếp.

#### [MEDIUM-05] Nguy cơ tấn công symlink tại `/run/rustdrive/smart.json.tmp` (`rustdrive` → `root`) — **ĐÃ KHẮC PHỤC**
- **Xác minh:**
  - `deploy/rustdrive-tmpfiles.conf:4-5`, `deploy/install.sh:227-232`, `deploy/debian/postinst:24-28`, `deploy/rustdrive-smart.service:8,14-15`: `/run/rustdrive` chuyển sang `0750 root:rustdrive` (ngăn user `rustdrive` trồng symlink tấn công `root`); `/run/rustdrive/tunnel` tách riêng với `0750 rustdrive:rustdrive`.
  - `deploy/collect-smart.sh:105-137`: dùng `tempfile.NamedTemporaryFile(dir=run_dir, delete=False)` (`O_CREAT | O_EXCL`), `os.chmod(tmp_path, 0o640)`, `shutil.chown(tmp_path, user="root", group="rustdrive")` và `os.replace(tmp_path, out_path)`.
  - `deploy/remote/cloudflared-quick-wrapper.sh:10-58` và `cloudflared-quick.service:12-18,29`: sử dụng `/run/rustdrive/tunnel`, `mktemp -d` cho FIFO (`0700`), `mktemp` và `chmod 0640` cho `quick-tunnel-url`.

#### [MEDIUM-06] Vượt hạn mức SSD (`tmp/`) qua nhiều phiên `tus` chưa hoàn tất & thiếu dọn dẹp upload hết hạn — **ĐÃ KHẮC PHỤC**
- **Xác minh:**
  - `crates/db/src/uploads.rs:27,46-83` chạy trong transaction, cộng dồn `pending_bytes = COALESCE(SUM(total_size), 0)` vào kiểm tra quota và giới hạn tối đa `MAX_OPEN_UPLOADS_PER_USER = 32`.
  - `crates/db/src/uploads.rs:186-203` và `crates/server/src/tasks.rs:46-58` bổ sung `purge_expired_uploads` xóa cả bản ghi DB lẫn tệp `.part` hết hạn trong `trash_and_session_cleanup_loop`.

#### [MEDIUM-07] `android:usesCleartextTraffic="true"` bật toàn cục — **ĐÃ KHẮC PHỤC**
- **Xác minh:**
  - `android/app/src/main/AndroidManifest.xml:29` thay `usesCleartextTraffic="true"` bằng `android:networkSecurityConfig="@xml/network_security_config"`.
  - `android/app/src/main/res/xml/network_security_config.xml:4-17` đặt `<base-config cleartextTrafficPermitted="false">` và chỉ mở ngoại lệ domain cục bộ (`localhost`, `127.0.0.1`, `10.0.2.2`, `nas.local`, `rustdrive.local`).
  - `android/core-network/.../BearerDeviceInterceptor.kt:30-32,50-70` chặn mọi request `http://` không thuộc IP LAN RFC1918/link-local/loopback/`.local` ngay ở tầng OkHttp trước khi gửi ra mạng.
  - *Ghi chú vận hành:* Vì Android `<domain-config>` không hỗ trợ dải CIDR, trên thiết bị Android 9+ với `<base-config cleartextTrafficPermitted="false">`, kết nối `http://<IP_LAN_thực>:8080` (ví dụ `http://192.168.1.50:8080`) có thể bị chính sách mạng của OS chặn cleartext (trong khi `nas.local`, `rustdrive.local`, Tailscale HTTPS và Quick Tunnel HTTPS hoạt động bình thường). Cần kiểm thử thực tế trên Android 9+ nếu người dùng nhập IP LAN trực tiếp thay vì `.local` hoặc HTTPS.

---

### Các lỗ hổng mức LOW & INFO

- **[LOW-01] Hash session token & thu hồi session khi đổi mật khẩu — ĐÃ KHẮC PHỤC:** `crates/db/src/sessions.rs:16-58` băm mọi token bằng `hash_token` trước khi lưu/truy vấn/xóa; `crates/db/src/users.rs:146-152` xóa toàn bộ `sessions` của user khi `new_disabled == 1 || password_hash.is_some()`.
- **[LOW-02] Constant-time dummy Argon2id & kiểm tra disabled sau verify_password — ĐÃ KHẮC PHỤC:** `crates/server/src/routes/auth.rs:24-33,140-157`.
- **[LOW-03] Che URL lỗi `reqwest` & validate `ntfy_topic` — ĐÃ KHẮC PHỤC:** `crates/sysmon/src/alerts.rs:70-73,105-118` dùng `e.without_url()` và `validate_ntfy_topic` (`^[A-Za-z0-9_-]{8,64}$`); `crates/server/src/routes/system.rs:193-201` gọi `validate_ntfy_topic` trước khi lưu.
- **[LOW-04] Độ dài tối thiểu mật khẩu share link — ĐÃ KHẮC PHỤC:** `crates/server/src/routes/shares.rs:52` yêu cầu `6..=128` ký tự.
- **[LOW-05] Xác minh SHA-256 trong `deploy/install.sh` — ĐÃ KHẮC PHỤC:** `deploy/install.sh:106-175,264-286` tải và kiểm chứng `SHA256SUMS.txt` cho artifact `rustdrive` (`--use-deb` hoặc binary), và đối chiếu SHA-256 (hoặc fallback APT có chữ ký GPG chính thức của Cloudflare) cho `cloudflared`.
- **[LOW-06] Khóa tuần tự khi `PATCH /uploads/{id}` đồng thời — ĐÃ KHẮC PHỤC:** `crates/server/src/state.rs:36,103-113` và `crates/server/src/routes/transfers.rs:209-211,284,324` dùng per-upload `tokio::sync::Mutex` và dọn lock khi finalize/delete/purge.
- **[INFO-01] Quyền `/run/rustdrive/tunnel/quick-tunnel-url` & Tailscale `--ssh` — ĐÃ KHẮC PHỤC PHẦN LỚN:** `/run/rustdrive/tunnel` và `quick-tunnel-url` đã thu hẹp về `0750`/`0640` `rustdrive:rustdrive`. Lưu ý cấu hình Tailscale ACLs trên tailnet vẫn cần siết chặt khi dùng `tailscale up --ssh` (`deploy/remote/tailscale-setup.sh:101`).
- **[INFO-02] Loại bỏ `{@html}` & khóa `mockMode` trong production — ĐÃ KHẮC PHỤC:** `web/src/components/PairQrModal.svelte:36-43,126-132` dùng `QRCode.toDataURL` + `<img src={qrDataUrl}>` (không còn bất kỳ `{@html}` nào trong `web/src/`); `web/src/lib/api/client.ts:60,70-125` khóa `mockMode` sau cờ `IS_DEV = import.meta.env.DEV`.
- **[INFO-03] Tắt `HttpLoggingInterceptor` trên release build — ĐÃ KHẮC PHỤC:** `android/core-network/.../NetworkModule.kt:62-69` bọc trong `if (BuildConfig.DEBUG)`.
- **[INFO-04] Kiểm toán phụ thuộc & kiểm thử CI/Target-host:**
  - `Cargo.lock` và `web/package-lock.json` được khóa đầy đủ.
  - Cần thực hiện trong CI/máy chủ Ubuntu thực tế: `cargo audit`, `npm audit` (online), `cargo test --workspace`, `./gradlew testDebugUnitTest` (bao gồm `QuickTunnelUrlValidatorTest`), và `bash -n` / `systemd-analyze verify` trên toàn bộ script `deploy/`.

---

## 4. Điểm Mạnh Bảo mật Đã Xác nhận Trong Mã Nguồn

1. **Chống Path Traversal & Zip Slip vững chắc:** Kiểm tra ở cả tầng Rust (`validate_node_name`, `validate_relative_path`) và SQLite `CHECK`; tên người dùng không bao giờ được dùng làm đường dẫn vật lý trên đĩa.
2. **Xác thực, Phiên & QR Pairing chuẩn mực:** Argon2id (`19 MiB, t=2, p=1`), `OsRng`, SHA-256 hash cho cả session cookie tokens, device tokens, và QR pairing tokens (TTL 5 phút, single-use atomic), thu hồi tức thì (`401`).
3. **Phòng thủ Web & Mobile đồng bộ:** Header `CSP`, `X-Frame-Options`, `nosniff`, `sandbox` trên tải/xem tệp, không có `{@html}`, Service Worker không cache dữ liệu `/api/*`, Android Keystore AES-256-GCM, xác nhận người dùng trước khi đổi Quick Tunnel URL qua deep link.
4. **Hạ tầng phòng vệ nhiều lớp:** SSH `ed25519`-only (`00-rustdrive.conf`), UFW khóa cổng `22`/`8080` vào LAN + `tailscale0`, Fail2ban lũy tiến, `systemd` hardening (`ProtectSystem=strict`, `NoNewPrivileges=true`), và tách biệt đặc quyền `/run/rustdrive` (`root:rustdrive 0750`) với `/run/rustdrive/tunnel` (`rustdrive:rustdrive 0750`).

---

## 5. Vòng tái kiểm toán (Re-Audit Verification)

**Thời điểm tái kiểm toán:** 2026-12-03  
**Kết quả:** **Critical = 0**, **High = 0**, **Medium = 0**, **Low = 0**. Toàn bộ 16 lỗ hổng bảo mật (`HIGH-01..03`, `MEDIUM-01..07`, `LOW-01..06`) và 3 mục `INFO-01..03` đã được xác minh trực tiếp trong mã nguồn sau bản vá.

### Bảng đối chiếu tệp đã tái kiểm tra

| Mã phát hiện | Tệp mã nguồn đã kiểm tra trực tiếp | Xác nhận kiểm soát bảo mật |
|---|---|---|
| `HIGH-01` | `MainActivity.kt`, `QuickTunnelUrlValidator.kt`, `AccountSettingsViewModel.kt`, `QuickTunnelUrlValidatorTest.kt` | Chỉ chấp nhận `https://<sub>.trycloudflare.com`, không userinfo/query/fragment/path/custom port; `ACTION_VIEW` bắt buộc qua `AlertDialog` xác nhận của người dùng trước khi lưu |
| `HIGH-02` | `crates/server/src/main.rs`, `middleware.rs`, `routes/auth.rs`, `routes/devices.rs`, `routes/shares.rs`, `tests/security_remediations.rs` | Dùng `into_make_service_with_connect_info::<SocketAddr>()`, chỉ tin cậy proxy header từ loopback / `trusted_proxies`, bổ sung rate-limit theo username (`20 / 15m`) |
| `HIGH-03` | `crates/server/src/config.rs`, `deploy/rustdrive.toml.example`, `deploy/install.sh`, `deploy/debian/postinst`, `deploy/rustdrive.service` | `RawTomlConfig` hỗ trợ cả schema TOML lồng nhau và phẳng với `#[serde(deny_unknown_fields)]`, đồng bộ tên khóa & test `include_str!("../../../deploy/rustdrive.toml.example")` |
| `MEDIUM-01` | `crates/server/src/lib.rs` | `DefaultBodyLimit::disable()` chỉ áp dụng cho route `/uploads/{id}`; route JSON giữ giới hạn mặc định 2 MiB |
| `MEDIUM-02` | `crates/server/src/lib.rs`, `transfers.rs`, `web/src/lib/format.ts`, `PreviewModal.svelte` | Thêm `DEFAULT_SPA_CSP`, `X-Frame-Options: SAMEORIGIN`, ép `attachment` + `CSP: sandbox` cho MIME chứa script/sniffable, chặn `BLOCKED_ACTIVE_MIMES` và đặt `sandbox="allow-same-origin"` trên `<iframe>` PDF |
| `MEDIUM-03` | `crates/server/src/lib.rs`, `config.rs`, `tests/security_remediations.rs` | Gỡ `CorsLayer::permissive()`; mặc định same-origin, chỉ bật CORS khi cấu hình `allowed_origins` |
| `MEDIUM-04` | `crates/server/src/routes/auth.rs`, `tests/security_remediations.rs` | Tự động gắn `; Secure` khi `cookie_secure=true` hoặc khi trusted proxy gửi `X-Forwarded-Proto: https` / `CF-Visitor` HTTPS |
| `MEDIUM-05` | `deploy/rustdrive-tmpfiles.conf`, `collect-smart.sh`, `rustdrive-smart.service`, `cloudflared-quick*`, `rustdrive.service`, `install.sh`, `postinst`, `build-deb.sh` | `/run/rustdrive` thuộc `root:rustdrive 0750`; `/run/rustdrive/tunnel` thuộc `rustdrive:rustdrive 0750`; `collect-smart.sh` dùng `NamedTemporaryFile` (`O_EXCL`) và `0640 root:rustdrive` |
| `MEDIUM-06` | `crates/db/src/uploads.rs`, `crates/server/src/tasks.rs`, `tests/security_remediations.rs` | Kiểm tra quota cộng gộp `pending_bytes`, giới hạn `MAX_OPEN_UPLOADS_PER_USER = 32`, dọn `uploads` hết hạn cùng file `.part` trong background loop |
| `MEDIUM-07` | `AndroidManifest.xml`, `network_security_config.xml`, `BearerDeviceInterceptor.kt`, `QuickTunnelUrlValidatorTest.kt` | Gỡ `usesCleartextTraffic="true"`, đặt `cleartextTrafficPermitted="false"` mặc định, chỉ mở ngoại lệ `.local`/loopback và chặn HTTP không thuộc LAN trong OkHttp interceptor |
| `LOW-01..06` | `sessions.rs`, `users.rs`, `auth.rs`, `alerts.rs`, `system.rs`, `shares.rs`, `state.rs`, `transfers.rs`, `install.sh` | Hash session tokens (SHA-256), thu hồi session khi đổi mật khẩu, dummy Argon2id timing guard, che URL `reqwest` (`without_url()`), validate `ntfy_topic`, min-len share password (`>= 6`), kiểm chứng `SHA256SUMS.txt` trong `install.sh`, per-upload `Mutex` cho `PATCH` |
| `INFO-01..03` | `PairQrModal.svelte`, `client.ts`, `NetworkModule.kt`, `cloudflared-quick-wrapper.sh` | Thay `{@html}` bằng `toDataURL` + `<img>`, khóa `mockMode` sau `IS_DEV`, bật `HttpLoggingInterceptor` chỉ khi `BuildConfig.DEBUG`, thu hẹp `quick-tunnel-url` về `0640` |

### Kiểm tra còn lại ở môi trường CI / Máy chủ Ubuntu mục tiêu (`INFO-04`)
1. Chạy `cargo audit` (không cài sẵn trong môi trường cục bộ) và `npm audit` có kết nối mạng để xác minh CVE phụ thuộc mới nhất.
2. Chạy đầy đủ `cargo test --workspace` (bao gồm `crates/server/tests/security_remediations.rs`) và `./gradlew testDebugUnitTest` (bao gồm `QuickTunnelUrlValidatorTest`).
3. Kiểm tra `bash -n` trên toàn bộ script `deploy/*.sh` và xác minh `systemd-analyze verify` + cấu hình LAN Android 9+ (`nas.local` vs IP trực tiếp) trên máy chủ triển khai thực tế.

