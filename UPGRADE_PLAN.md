# 🚀 Kế hoạch Nâng cấp RustDrive (v1.1 & v1.2)

> **Orchestrator**: AgentsOrchestrator  
> **Ngày lập**: 04/12/2026  
> **Cơ sở hiện tại**: RustDrive MVP v1.0 (chạy ổn định trên Ubuntu Server Core i7-620M, port `8181`)  
> **Trạng thái**: 📝 Bản kế hoạch đề xuất — chờ bạn duyệt để phân công agent thực hiện

---

## 1. Phân tích hiện trạng & Điểm cần nâng cấp ngay

Qua kiểm tra trực tiếp mã nguồn hiện tại (`web/src/App.svelte`, `web/src/routes/AdminUsers.svelte`, `crates/server/src/routes/{auth,admin}.rs`):
1. **Trang Quản trị tài khoản cá nhân (`/account`) chưa có**: người dùng chưa có nơi tự đổi mật khẩu (xác nhận mật khẩu cũ), xem & thu hồi các phiên trình duyệt đang đăng nhập (`SESSIONS`), hay xem thiết bị Android gắn với tài khoản mình.
2. **Menu Avatar góc trên phải (`App.svelte`) còn quá tối giản**: mới chỉ hiện tên + role + nút `Đăng xuất`, chưa giống Google Drive Account Switcher (thiếu nút **Quản lý tài khoản**, thiếu lối tắt **Quản trị người dùng** cho Admin, thiếu **Chuyển đổi tài khoản / Thêm tài khoản khác**, thiếu **Đăng xuất khỏi tất cả phiên**).
3. **Trang Quản trị User (`/admin/users`)** đã có CRUD cơ bản nhưng chưa hiển thị tổng quota đã cấp phát so với dung lượng HDD `/mnt/data` thực tế, chưa có tìm kiếm/lọc user và chưa có nút ép đăng xuất tất cả phiên của một user.

---

## 2. Gói Nâng cấp 1 (Ưu tiên cao — v1.1a): Hệ thống Tài khoản, Đăng xuất & Chuyển đổi tài khoản

Mục tiêu: Hoàn thiện trải nghiệm tài khoản giống Google Drive 100%, giữ nguyên sự gọn nhẹ (`≤ 150 KB` gzip bundle chính).

### 2.1 Backend Rust (`crates/core`, `crates/db`, `crates/server`)

| Hạng mục | Chi tiết kỹ thuật | API mới / cập nhật |
|---|---|---|
| **Hồ sơ & Đổi mật khẩu cá nhân** | Xác minh mật khẩu cũ bằng Argon2id trước khi đặt mật khẩu mới; tự động thu hồi các session cũ khác (giữ hoặc cấp lại session hiện tại). | `POST /api/v1/account/password` |
| **Quản lý phiên đăng nhập (`SESSIONS`)** | Lưu thêm `user_agent` / `ip_hint` / `last_seen_at` khi login; cho phép user xem danh sách trình duyệt đang đăng nhập và thu hồi từng phiên hoặc **đăng xuất tất cả phiên khác**. | `GET /api/v1/account/sessions`<br>`DELETE /api/v1/account/sessions/{id}`<br>`POST /api/v1/auth/logout-all` |
| **Chuyển đổi nhiều tài khoản trên cùng trình duyệt** | Bổ sung cơ chế đa phiên nhẹ (hoặc lưu danh sách tài khoản chuyển đổi nhanh phía client kết hợp endpoint chuyển phiên an toàn / đăng nhập lại nhanh không mất trạng thái). | `POST /api/v1/auth/switch` (hoặc multi-account token store an toàn `HttpOnly` multi-slot cookie) |
| **Nâng cấp Admin Users** | Bổ sung nút "Đăng xuất tất cả phiên của user" và tổng hợp `allocated_quota_bytes` vs `hdd_total_bytes`. | `POST /api/v1/admin/users/{id}/revoke-sessions` |

### 2.2 Web Frontend (`web/src/`)

1. **Menu Avatar kiểu Google Account Switcher (`App.svelte` / `AccountMenu.svelte`)**:
   - Thẻ thông tin tài khoản hiện tại (Avatar, Username, Role, thanh dung lượng `used / quota`).
   - Nút **"Quản lý tài khoản RustDrive"** → mở trang `/account`.
   - Nút **"Quản trị người dùng & Quota"** (chỉ hiện với `admin`) → mở `/admin/users` nhanh từ mọi màn hình (kể cả mobile).
   - Khu vực **"Chuyển đổi tài khoản"** (mở rộng/thu gọn): liệt kê các tài khoản đã đăng nhập trên trình duyệt này + nút **"+ Thêm tài khoản khác"** (chuyển nhanh 1 bấm giữa tài khoản `admin` và `user` gia đình).
   - Nút **"Đăng xuất"** (tài khoản hiện tại) và **"Đăng xuất tất cả phiên"**.
2. **Trang Quản lý Tài khoản Cá nhân (`/account` — `Account.svelte`)**:
   - **Tab Bảo mật**: Đổi mật khẩu (nhập mật khẩu hiện tại → mật khẩu mới → kiểm tra độ mạnh), nút `Đăng xuất khỏi mọi thiết bị khác`.
   - **Tab Phiên & Thiết bị**: Danh sách trình duyệt đang đăng nhập (trình duyệt, IP, thời gian hết hạn, đánh dấu `"Phiên hiện tại"`) + danh sách điện thoại Android đã ghép (cho phép user tự thu hồi máy bị mất).
   - **Tab Dung lượng**: Chi tiết dung lượng đã dùng theo loại file (Ảnh, Video, Tài liệu, Thùng rác).
3. **Nâng cấp `AdminUsers.svelte`**:
   - Thanh tổng quan trên đầu trang: *Tổng dung lượng HDD 320 GB* vs *Tổng quota đã cấp cho các user*.
   - Ô tìm kiếm nhanh user, nút **"Ép đăng xuất"** bên cạnh Sửa / Khóa / Xóa.

---

## 3. Gói Nâng cấp 2 (Đề xuất cho v1.1b — Tính năng NAS & Google Drive nâng cao)

Các tính năng dưới đây được chọn lọc kỹ để **chạy mượt trên laptop Core i7-620M (4 GB RAM)** mà không gây quá tải CPU:

| STT | Tính năng | Giá trị mang lại | Tác động phần cứng |
|---|---|---|---|
| **1** | **Global Hash Deduplication (Khử trùng lặp thông minh)** | 2 thành viên gia đình upload cùng bộ ảnh/video/ISO → chỉ lưu **1 bản blob duy nhất** trên HDD 320 GB (tận dụng cột `sha256` & `ref_count` đã có sẵn trong SQLite!). | Rất nhẹ, **tiết kiệm 20–40% dung lượng HDD 320 GB** |
| **2** | **Chia sẻ nội bộ giữa các user (`Được chia sẻ với tôi`)** | Chia sẻ thư mục/file trực tiếp cho tài khoản khác trong gia đình (quyền `Chỉ xem` hoặc `Chỉnh sửa`) thay vì phải tạo link công khai. | Gần như 0% CPU/RAM thêm |
| **3** | **WebDAV Server (`crates/webdav`) + `map-drive.ps1`** | Gắn RustDrive thành **ổ đĩa mạng trên Windows** (`Z:\`) hoặc trong app quản lý file Android/iOS (Solid Explorer, Mixplorer) để mở/lưu file trực tiếp như ổ cứng gắn trong. | Rất nhẹ (stream trực tiếp) |
| **4** | **Lịch sử phiên bản tệp (File Versioning)** | Khi upload file trùng tên, giữ lại tối đa `N` phiên bản cũ (mặc định 3 bản) để khôi phục khi lỡ ghi đè nhầm. | Chỉ tốn dung lượng lưu thêm khi ghi đè |
| **5** | **Xác thực 2 lớp (2FA TOTP)** | Quét QR vào Google Authenticator / Aegis cho tài khoản Admin (bắt buộc khi đăng nhập từ ngoài Internet qua Quick Tunnel). | Không đáng kể |

---

## 4. Gói Nâng cấp 3 (Đề xuất cho v1.2 — Media, Android & Mở rộng)

| STT | Tính năng | Ghi chú tối ưu cho Core i7-620M |
|---|---|---|
| **1** | **Thumbnail Video (`ffmpeg`)** | Chạy qua cùng hàng đợi **1 worker `nice 19`**, chỉ trích xuất 1 khung hình tại giây thứ 2 (không transcode video). Bật tùy chọn nếu máy cài `ffmpeg`. |
| **2** | **Tải nhiều file / đồng bộ thư mục thông minh** | Cho phép kéo-thả cả cây thư mục lớn trên Web giữ nguyên cấu trúc thư mục con; trên Android thêm **Storage Access Framework (`DocumentsProvider`)** để app khác mở/lưu file trực tiếp vào RustDrive. |
| **3** | **Widget & Terminal SSH trong App Android** | Widget màn hình chính Android hiển thị nhiệt độ CPU/HDD + % dung lượng trống; màn hình SSH tích hợp sẵn terminal (`sshj`) không cần thoát sang Termius. |
| **4** | **Cloudflare Named Tunnel + Access** | Khi bạn có tên miền riêng (~100–250k/năm), chuyển từ Quick Tunnel ngẫu nhiên sang domain cố định (ví dụ `drive.tenban.com`) + bảo vệ 2 lớp Cloudflare Access. |

---

## 5. 👥 Phân công Agent thực hiện (theo `/agency-agents-orchestrator`)

Nếu bạn duyệt triển khai **Gói 1 + Gói 2**, pipeline sẽ chạy theo vòng **Dev ↔ QA** như sau:

| Bước | Agent thực hiện | Nhiệm vụ cụ thể | Agent QA kiểm tra |
|---|---|---|---|
| **U1** | `ArchitectUX` & `Backend Architect` | Cập nhật [openapi.yaml](file:///e:/APP/Drive/docs/openapi.yaml) + migration `0002_upgrade_accounts_dedup.sql` (thêm metadata phiên, bảng `node_shares`, bảng `file_versions`). | `API Tester` |
| **U2** | `Backend Architect` | Cài đặt API `/account/*`, `logout-all`, `auth/switch`, `admin/users/{id}/revoke-sessions`, Global Deduplication, Shared-with-me, 2FA TOTP, File Versioning, `crates/webdav`. | `API Tester` + `security-audit` |
| **U3** | `Frontend Developer` | Xây dựng **Account Switcher Menu**, trang **`/account`**, nâng cấp **`/admin/users`**, tab **Được chia sẻ với tôi**, hộp thoại **Lịch sử phiên bản** & **Cài đặt 2FA**. | `EvidenceQA` |
| **U4** | `Mobile App Builder` | Cập nhật app Android: hỗ trợ chuyển tài khoản, tab `Được chia sẻ` nội bộ, cài đặt 2FA khi login, `DocumentsProvider`. | `EvidenceQA` |
| **U5** | `Infrastructure Maintainer` | Tạo `tools/windows/map-drive.ps1` (WebDAV/rclone mount ổ `Z:\` trên Windows) & cập nhật `docs/ops-guide.md`. | `security-audit` |
| **U6** | `testing-reality-checker` | Chạy toàn bộ unit/integration/E2E tests, kiểm tra bundle Web `<= 150 KB` gzip và xuất hướng dẫn cập nhật `git pull && cargo build` trên Ubuntu. | `AgentsOrchestrator` |

---

## 6. ❓ Bạn muốn làm gói nào trước?

1. **Làm ngay Gói 1** (Trang quản trị tài khoản `/account`, Menu Avatar kiểu Google Drive, Đăng xuất tất cả phiên, Chuyển đổi tài khoản, Nâng cấp `/admin/users`) — *nhanh, gọn, giải quyết đúng điểm bạn vừa góp ý*.
2. **Làm Gói 1 + chọn thêm từ Gói 2** (ví dụ: thêm **Khử trùng lặp HDD**, **Chia sẻ nội bộ**, **WebDAV ổ đĩa mạng Windows**, hoặc **2FA TOTP**).
3. **Làm trọn bộ Gói 1 + Gói 2**.

Bạn chọn phương án nào (hoặc muốn thêm/bớt tính năng nào), tôi sẽ phân công agent bắt tay làm ngay!
