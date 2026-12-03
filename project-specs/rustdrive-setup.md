# Đặc tả kỹ thuật hệ thống RustDrive (MVP v1.0)

> **Dự án**: RustDrive — NAS cá nhân kiểu Google Drive tối ưu cho phần cứng cũ chạy 24/7  
> **Phiên bản đặc tả**: 1.0 (chuyển thể chính thức từ `PLAN.md` v3)  
> **Ngày lập**: 02/12/2026  
> **Người lập**: SeniorProjectManager (`project-manager-senior`)  
> **Trạng thái**: Chờ duyệt Gate 0  

---

## 1. Tổng quan & Mục tiêu dự án

RustDrive là hệ thống lưu trữ đám mây tự host (self-hosted NAS) viết bằng **Rust**, giao diện web phong cách **Google Drive** (Svelte 5 nhúng trực tiếp vào single binary) kết hợp ứng dụng **Android native (Kotlin + Jetpack Compose)**. Hệ thống được thiết kế chuyên biệt để vận hành ổn định 24/7 trên **laptop cũ Intel Core i7-620M (2 nhân 4 luồng, 4 GB RAM, SSD 128 GB + HDD 320 GB)** chạy Ubuntu Server, hỗ trợ truy cập từ xa an toàn qua **Tailscale** và **Cloudflare Quick Tunnel** (không cần tên miền riêng, không mở port router), quản trị dễ dàng qua **SSH**, và giám sát sức khoẻ phần cứng (nhiệt độ CPU/ổ đĩa, RAM, SSD/HDD SMART, pin/AC laptop) kèm cảnh báo đẩy qua **ntfy**.

### Quy ước đánh số yêu cầu

| Tiền tố | Nhóm yêu cầu |
|---|---|
| `REQ-HW-xxx` | Phần cứng mục tiêu, hệ điều hành & cấu hình laptop 24/7 |
| `REQ-NFR-xxx` | Yêu cầu phi chức năng: hiệu năng, tài nguyên, tương thích & kiểm thử |
| `REQ-FN-xxx` | Tính năng cốt lõi Web & Backend NAS |
| `REQ-AND-xxx` | Ứng dụng Android (Kotlin + Jetpack Compose) |
| `REQ-REM-xxx` | Truy cập từ xa (Tailscale + Cloudflare Quick Tunnel + ntfy) |
| `REQ-SSH-xxx` | Hardening & thiết lập SSH (Server, Windows, Android) |
| `REQ-MON-xxx` | Giám sát hệ thống (`sysmon`, SMART, pin/AC) & cảnh báo (`ntfy`) |
| `REQ-SEC-xxx` | Bảo mật, phân quyền & toàn vẹn dữ liệu |

---

## 2. Yêu cầu phần cứng, hệ điều hành & vận hành 24/7 (`REQ-HW`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-HW-001** | **Hệ điều hành server**: Hỗ trợ Ubuntu Server 22.04 LTS và 24.04 LTS kiến trúc `x86_64` làm nền tảng mục tiêu chính (ARM64/ARMv7 là tuỳ chọn phụ). | Cài đặt và chạy đầy đủ dịch vụ trên Ubuntu Server 22.04/24.04 `x86_64`. |
| **REQ-HW-002** | **CPU mục tiêu & tối thiểu**: Tối ưu cho laptop **Intel Core i7-620M** (kiến trúc Arrandale đời 1, 2 nhân / 4 luồng), chỉ hỗ trợ tập lệnh tới **SSE4.2 và AES-NI**, **không có AVX / AVX2**. Hỗ trợ phần cứng tối thiểu chung từ 1 nhân CPU, 512 MB RAM. | Binary thực thi hoàn chỉnh các luồng nghiệp vụ trên Core i7-620M không phát sinh lỗi `SIGILL`. |
| **REQ-HW-003** | **Bộ nhớ RAM mục tiêu**: Tối ưu cho máy **4 GB RAM**; RustDrive chỉ chiếm tối đa theo ngân sách `REQ-NFR-001`/`REQ-NFR-002`, phần RAM còn lại nhường cho OS page cache. | Kiểm tra `VmRSS` và `free -h` khi chạy tải thực tế trên máy 4 GB RAM. |
| **REQ-HW-004** | **Phân tầng lưu trữ — Ổ SSD 128 GB**: Chứa hệ điều hành Ubuntu Server, binary `rustdrive`, cơ sở dữ liệu SQLite (chế độ WAL + chỉ mục FTS5), cache thumbnail WebP và thư mục `tmp/` ghép chunk upload. Thao tác duyệt thư mục, tìm kiếm và xem thumbnail không được đánh thức HDD. | Toàn bộ DB, cache thumbnail và `tmp/` nằm trên phân vùng SSD; HDD không spin-up khi chỉ duyệt metadata/thumbnail. |
| **REQ-HW-005** | **Phân tầng lưu trữ — Ổ HDD 320 GB**: Mount tại `/mnt/data`, lưu toàn bộ blob dữ liệu người dùng tại `/mnt/data/blobs` và bản sao lưu định kỳ SQLite DB. | File hoàn chỉnh sau upload nằm ở `/mnt/data/blobs`; backup DB ghi sang phân vùng HDD. |
| **REQ-HW-006** | **Cấu hình vận hành laptop 24/7 (`deploy/laptop/`)**: (a) Đóng nắp laptop không sleep (`HandleLidSwitch=ignore` trong `systemd-logind`); (b) Tự tắt màn hình console khi rảnh (`consoleblank=60`); (c) Cấu hình `hdparm -S` cho phép HDD 320 GB spindown khi nhàn rỗi để giảm nhiệt và tiếng ồn; (d) Tận dụng pin laptop như UPS mini: tự động shutdown sạch khi mất nguồn AC và dung lượng pin **< 15%**. | Đóng nắp laptop vẫn ping/SSH bình thường; màn hình tắt sau 60s; rút sạc để pin < 15% máy tự shutdown sạch. |
| **REQ-HW-007** | **Không phụ thuộc dịch vụ ngoài bắt buộc**: Hệ thống hoạt động độc lập chỉ với single binary `rustdrive` + SQLite tích hợp, không yêu cầu Redis, PostgreSQL, Prometheus hay Elasticsearch. | Máy sạch sau cài đặt chỉ chạy `rustdrive` (cùng các công cụ OS tuỳ chọn: `sshd`, `tailscaled`, `cloudflared`, `smartd`). |

---

## 3. Yêu cầu phi chức năng: Hiệu năng & tài nguyên (`REQ-NFR`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-NFR-001** | **RAM server lúc idle**: Tổng mức tiêu thụ RAM (`VmRSS`) của tiến trình `rustdrive` khi nhàn rỗi phải **≤ 30 MB** (đã bao gồm module `sysmon` và ring buffer lịch sử 24 giờ). | Đo `VmRSS` trên laptop mục tiêu ở trạng thái idle sau khởi động 5 phút: giá trị ≤ 30 MB. |
| **REQ-NFR-002** | **RAM server khi tải 5 luồng**: Khi upload/download 5 luồng đồng thời, RAM của `rustdrive` phải **≤ 80 MB** nhờ đọc/ghi streaming với buffer 64–256 KB (không nạp toàn bộ file vào RAM). | Benchmark `oha` / 5 luồng tus upload+Range download đồng thời ghi nhận peak `VmRSS` ≤ 80 MB. |
| **REQ-NFR-003** | **CPU của module giám sát**: Overhead CPU trung bình của `sysmon` phải **< 1%** trên Intel Core i7-620M (lấy mẫu mặc định 60 giây/lần khi không có người xem dashboard; 2 giây/lần khi có client SSE kết nối). | Đo CPU time của task/thread `sysmon` trong 10 phút trên Core i7-620M < 1%. |
| **REQ-NFR-004** | **Kích thước binary server**: Single binary `rustdrive` (đã nhúng sẵn frontend qua `rust-embed`) phải **≤ 20 MB**; profile release cấu hình `lto="fat"`, `codegen-units=1`, `panic="abort"`, `strip=true`. | Kiểm tra kích thước tệp binary release `ls -lh rustdrive` ≤ 20 MB. |
| **REQ-NFR-005** | **Thời gian khởi động**: Tiến trình `rustdrive` khởi động và sẵn sàng phục vụ health check trên SSD 128 GB trong **≤ 1 giây**. | Đo thời gian từ lúc chạy binary đến khi endpoint health check trả HTTP 200 ≤ 1,0s. |
| **REQ-NFR-006** | **Tương thích tập lệnh `x86_64`**: Biên dịch target `x86-64` (tối đa SSE4.2 + AES-NI, tuyệt đối **không bật AVX/AVX2**); runtime Tokio thiết lập số worker thread bằng số nhân/luồng hợp lý cho máy 2C/4T. | Kiểm tra cờ biên dịch trong `.cargo/config.toml`/CI và chạy kiểm thử thành công trên Core i7-620M (hoặc CPU không AVX). |
| **REQ-NFR-007** | **Hiệu năng Web frontend**: Bundle JS chính (gzip) phải **≤ 150 KB**; thư viện biểu đồ **uPlot** (~45 KB) phải tách thành lazy chunk riêng chỉ tải khi mở Dashboard Hệ thống; Lighthouse score **≥ 90**; đạt chuẩn truy cập **WCAG AA**. | Kết quả `vite build` đo gzip bundle chính ≤ 150 KB; báo cáo Lighthouse ≥ 90. |
| **REQ-NFR-008** | **Hiệu năng & kích thước App Android**: APK release (bật R8 shrink) phải **≤ 15 MB**, hỗ trợ từ **minSdk 26 (Android 8.0)**; danh sách file cuộn mượt **60 fps** và không bị ANR khi sao lưu 1.000 ảnh. | Kiểm tra kích thước APK CI release ≤ 15 MB; Android Macrobenchmark đạt 60 fps, 0 ANR. |
| **REQ-NFR-009** | **Tiết kiệm pin Android**: Tác vụ sao lưu ảnh/video nền dùng **WorkManager** với các ràng buộc cấu hình được (chỉ Wi-Fi, chỉ khi sạc) và tự khôi phục sau khi thiết bị reboot. | Kiểm tra battery profiler khi sao lưu 1.000 ảnh và test reboot thiết bị giữa hàng đợi sao lưu. |
| **REQ-NFR-010** | **Thông lượng, SQLite & ca biên dữ liệu**: Tốc độ stream đạt **≥ 90% băng thông HDD**; SQLite chạy WAL + `synchronous=NORMAL` + pool 4 kết nối; xử lý được thư mục **50.000 file** (phân trang con trỏ + virtual scroll), file **> 4 GB**, file **0 byte**, và tên file **tiếng Việt có dấu**. | Chạy test tải thư mục 50.000 file, file 5 GB, file 0 byte, tên tiếng Việt có dấu đều pass. |
| **REQ-NFR-011** | **Độ bao phủ kiểm thử Rust**: Unit test coverage của các crate `core`, `storage` và `sysmon` phải đạt **≥ 80%**. | Báo cáo coverage (`cargo-tarpaulin` / `cargo-llvm-cov`) đạt ≥ 80% trên 3 crate. |

---

## 4. Yêu cầu chức năng lõi Web & Backend NAS (`REQ-FN`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-FN-001** | **Đa người dùng & Quota**: Hỗ trợ tạo tài khoản `admin` lần đầu khi hệ thống chưa có user; hỗ trợ đăng nhập/đăng xuất (`POST /auth/login`, `/auth/logout`), quản trị nhiều user và hạn mức dung lượng (`GET/POST/PATCH/DELETE /admin/users`), xem dung lượng cá nhân (`GET /me/storage`) và hiển thị thanh đồng hồ dung lượng. | User vượt `quota_bytes` bị từ chối upload (HTTP 507/400 rõ ràng); admin tạo/sửa/khoá user hoạt động đúng. |
| **REQ-FN-002** | **Duyệt thư mục & giao diện Google Drive**: Hiển thị dạng lưới (grid) và danh sách (list) với breadcrumb điều hướng; phân trang con trỏ (`GET /nodes/{id}/children`) kết hợp virtual scroll; hỗ trợ chọn nhiều mục, menu chuột phải, phím tắt thông dụng và toast thông báo kèm nút Hoàn tác. | Duyệt thư mục 50.000 mục mượt mà; đổi chế độ lưới/danh sách, chọn nhiều và phím tắt hoạt động đúng. |
| **REQ-FN-003** | **Thao tác CRUD Node**: Tạo thư mục, đổi tên, di chuyển, gắn/bỏ sao, xoá vào thùng rác (`POST/PATCH/DELETE /nodes...`). Đổi tên và di chuyển chỉ cập nhật bảng `NODES` trên SSD, không đọc/ghi lại blob trên HDD. | Kiểm tra đổi tên/di chuyển file 1 GB hoàn tất tức thì (< 50 ms) và không chạm blob HDD. |
| **REQ-FN-004** | **Upload kéo-thả & tus 1.0 resumable**: Hỗ trợ kéo-thả file/nhiều file trên web; triển khai giao thức **tus 1.0** (`POST/PATCH/HEAD /uploads`, `/uploads/{id}`) với kích thước chunk tối đa **≤ 50 MB**; chunk tạm lưu tại `tmp/` trên SSD, cho phép pause/resume sau khi rớt mạng (ví dụ mất mạng tại 50%); panel tiến trình hiển thị nhiều upload cùng lúc. | Ngắt mạng ở 50% khi upload file > 2 GB rồi kết nối lại: upload tiếp tục từ offset đã nhận và khớp SHA-256. |
| **REQ-FN-005** | **Download & Stream HTTP Range**: Endpoint `GET /nodes/{id}/content` hỗ trợ đầy đủ header `Range` (`206 Partial Content`, `Content-Range`, `Accept-Ranges: bytes`) và `ETag` (`304 Not Modified`) để tua video và tải tiếp khi đứt kết nối. | Request `Range: bytes=1048576-2097151` trả đúng mã 206 và đúng byte range; tua video HTML5/ExoPlayer mượt. |
| **REQ-FN-006** | **Tải nhiều file bằng ZIP stream**: Endpoint `POST /download/zip` dùng `async_zip` để nén và stream trực tiếp danh sách file/thư mục về client mà không tạo file ZIP tạm trên SSD hoặc HDD. | Tải ZIP chứa 500 MB file: dung lượng đĩa tạm không tăng và RAM server giữ ≤ 80 MB. |
| **REQ-FN-007** | **Thùng rác & tự động dọn dẹp 30 ngày**: Xoá mềm đánh dấu `trashed_at`; view `GET /trash` cho phép khôi phục hoặc xoá vĩnh viễn; background job tự động xoá vĩnh viễn các mục quá **30 ngày**, giảm `ref_count`, xoá blob mồ côi trên HDD và hoàn trả `used_bytes`. | Mục trong thùng rác quá 30 ngày tự bị dọn sạch, blob trên HDD biến mất và quota user được cộng lại. |
| **REQ-FN-008** | **Thumbnail WebP sinh lazy**: Endpoint `GET /nodes/{id}/thumb` dùng thuần Rust (`image` + `fast_image_resize`) chuyển ảnh sang định dạng WebP lưu cache trên SSD; xử lý qua hàng đợi **1 worker chạy ở mức ưu tiên `nice 19`** để giữ mát CPU Core i7-620M. | Xem thư mục ảnh lần đầu sinh cache WebP trên SSD, lần sau trả ngay từ cache; không quá tải CPU. |
| **REQ-FN-009** | **Xem trước đa định dạng trên Web**: Modal xem trước toàn màn hình hỗ trợ ảnh, video, audio, PDF và file text/mã nguồn. | Mở preview cho từng loại file ảnh/MP4/MP3/PDF/TXT hiển thị đúng nội dung trên trình duyệt. |
| **REQ-FN-010** | **Tìm kiếm FTS5, Gần đây & Có sao**: Tìm kiếm toàn văn siêu tốc không cần Elasticsearch bằng SQLite **FTS5** (`GET /search`), cùng các view `GET /recent` và `GET /starred`. | Tìm kiếm từ khoá tiếng Việt có dấu trên 50.000 node trả kết quả trong < 100 ms. |
| **REQ-FN-011** | **Liên kết chia sẻ công khai**: `POST/DELETE /shares` tạo link chia sẻ công khai theo `token`; hỗ trợ tuỳ chọn **đặt mật khẩu** và **ngày hết hạn (`expires_at`)**; trang công khai cho phép xem trước/tải xuống không cần đăng nhập tài khoản NAS. | Link hết hạn hoặc nhập sai mật khẩu bị từ chối; link hợp lệ cho tải/xem đúng file được chia sẻ. |
| **REQ-FN-012** | **UI Web Svelte 5, Dark/Light mode, Responsive & PWA**: Giao diện Material 3 (Svelte 5 + Vite + TS + Tailwind + Material Symbols), hỗ trợ Dark/Light mode, mobile responsive, nhúng vào binary qua `rust-embed` kèm SPA fallback, và hỗ trợ PWA (`manifest.json` + service worker). | Mở trực tiếp từ binary Rust trên desktop và mobile; chuyển đổi dark/light mode và cài đặt PWA được. |
| **REQ-FN-013** | **Trang Kết nối & quản lý thiết bị trên Web**: Trang `Kết nối` hiển thị trạng thái Tailscale, URL Cloudflare Quick Tunnel hiện tại kèm nút `[ Gửi lại ntfy ]`, tóm tắt SSH, nút `[ Hiện mã QR ghép điện thoại ]` và bảng liệt kê/thu hồi thiết bị (`GET/POST/DELETE /devices`). | Admin xem được trạng thái kết nối, tạo QR ghép máy Android và thu hồi thiết bị ngay trên web. |
| **REQ-FN-014** | **Discovery endpoint `GET /.well-known/rustdrive`**: Trả về JSON gồm phiên bản server và danh sách các địa chỉ kết nối hiện có (LAN, Tailscale, Quick Tunnel) để app Android tự đồng bộ cấu hình. | Gọi `GET /.well-known/rustdrive` trả về JSON hợp lệ theo schema OpenAPI. |

---

## 5. Yêu cầu ứng dụng Android Kotlin + Jetpack Compose (`REQ-AND`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-AND-001** | **Kiến trúc & UI chuẩn Native**: Xây dựng bằng **Kotlin + Jetpack Compose (Material 3 / Material You dynamic color)**, hỗ trợ dark mode; tổ chức multi-module (`app`, `core-network`, `core-data`, `feature-files`, `feature-backup`, `feature-monitor`) với Hilt DI; thanh điều hướng dưới gồm 5 tab: `Drive`, `Ảnh`, `Đã chia sẻ`, `Server`, `Tài khoản`. | Build thành công các module; điều hướng mượt giữa 5 tab trên Android 8, 11, 14. |
| **REQ-AND-002** | **Onboarding & ghép thiết bị**: Hỗ trợ quét **mã QR** từ web admin (`POST /devices/pair`), nhập URL thủ công, hoặc tự tìm server trong LAN qua **mDNS**; token thiết bị nhận về phải lưu an toàn trong **Android Keystore** (kèm DataStore cho cấu hình kết nối). | Quét QR trên màn hình web ghép nối thành công trong 1 bước; token không lưu plaintext ở SharedPreferences. |
| **REQ-AND-003** | **Connection Manager tự chuyển mạch**: Tự động kiểm tra sức khoẻ theo thứ tự ưu tiên `LAN (192.168.x.x) → Tailscale (nas.tailnet.ts.net) → Cloudflare Quick Tunnel (*.trycloudflare.com)` với timeout mỗi bước **< 1,5 giây**; hiển thị rõ đường kết nối đang dùng trên UI; hỗ trợ bấm link Quick Tunnel từ thông báo `ntfy` để cập nhật nhanh URL mới; hiển thị cảnh báo thân thiện khi phát hiện VPN khác làm tắt Tailscale. | Test tắt Wi-Fi chuyển 4G, bật/tắt Tailscale: app tự chuyển tuyến trong < 3s và giữ phiên làm việc bình thường. |
| **REQ-AND-004** | **Duyệt & thao tác tệp**: Hỗ trợ xem lưới/danh sách (`LazyVerticalGrid`), phân trang, tải thumbnail bằng **Coil**, kéo để làm mới (pull-to-refresh), chọn nhiều, FAB `+` (upload, tạo thư mục, chụp ảnh trực tiếp), đổi tên, di chuyển, gắn sao, xoá vào thùng rác, chia sẻ. | Mọi thao tác CRUD tệp hoạt động đồng bộ với web; cuộn danh sách dài giữ 60 fps. |
| **REQ-AND-005** | **Upload/Download nền WorkManager + tus**: Dùng `WorkManager` kết hợp `tus-android-client` (và foreground service notification khi chuyển file lớn) hiển thị tiến trình trên thanh trạng thái; hỗ trợ tạm dừng/tiếp tục và tự động resume khi rớt mạng hoặc chuyển giữa Wi-Fi và 4G giữa chừng (kể cả trên máy có Doze/tiết kiệm pin). | Chuyển Wi-Fi ↔ 4G khi đang upload file lớn: tiến trình tự nối lại và hoàn tất không mất byte nào. |
| **REQ-AND-006** | **Tự động sao lưu ảnh & video (`feature-backup`)**: Đọc `MediaStore`, hiển thị dòng thời gian tab `Ảnh` theo ngày; cho phép chọn album cần sao lưu, ràng buộc chỉ chạy khi có Wi-Fi / đang sạc, tuỳ chọn giữ hay xoá bản gốc; gọi `POST /backup/check` gửi danh sách SHA-256 lên server để lọc bỏ ảnh/video đã tồn tại trước khi upload. | Chụp ảnh mới khi đủ điều kiện Wi-Fi/sạc: tự động sao lưu lên NAS; chạy lại không upload trùng file đã có. |
| **REQ-AND-007** | **Share-intent & File Offline**: Đăng ký intent `"Chia sẻ tới RustDrive"` để nhận file từ app khác; lưu cache metadata và các tệp đánh dấu offline vào cơ sở dữ liệu **Room** để mở xem khi không có mạng. | Chia sẻ ảnh/PDF từ app khác vào RustDrive upload thành công; tắt mạng vẫn mở được file offline. |
| **REQ-AND-008** | **Xem trước Media tích hợp**: Xem ảnh (zoom, vuốt chuyển ảnh), phát video & audio bằng **Media3 / ExoPlayer** stream trực tiếp qua HTTP Range, đọc PDF bằng **`PdfRenderer`**, xem file text. | Phát video dài tua tức thì qua ExoPlayer; mở PDF nhiều trang mượt bằng `PdfRenderer`. |
| **REQ-AND-009** | **Màn hình Server (`feature-monitor`)**: Hiển thị đầy đủ nhiệt độ CPU/SSD/HDD, % CPU, RAM, dung lượng SSD/HDD, tình trạng SMART, trạng thái pin/AC laptop, biểu đồ 24h, đường kết nối hiện tại (LAN/Tailscale/Quick Tunnel) và nút chuyển sang màn hình **SSH**. | Số liệu trên màn hình Server khớp với Dashboard Hệ thống trên Web. |
| **REQ-AND-010** | **Màn hình SSH & tích hợp `ntfy`**: Màn hình `SSH` hiển thị và copy nhanh lệnh `ssh user@nas` & `ssh user@nas-ts`, hướng dẫn/export key và deeplink mở app **Termius** (hỗ trợ cả Termux); hướng dẫn đăng ký topic `ntfy` (mở deeplink sang app ntfy) kết hợp **WorkManager poll dự phòng mỗi 15 phút** phòng trường hợp máy không cài app ntfy. | Bấm copy lệnh SSH và deeplink Termius hoạt động; poll dự phòng 15 phút nhận được cảnh báo mới nhất. |
| **REQ-AND-011** | **Khoá sinh trắc học & Cài đặt**: Hỗ trợ bật/tắt khoá ứng dụng bằng vân tay/sinh trắc học (`BiometricPrompt`); màn hình Cài đặt quản lý hồ sơ server, thứ tự đường kết nối, topic `ntfy` và dọn cache offline. | Bật khoá sinh trắc học: mở lại app yêu cầu xác thực vân tay thành công mới vào dữ liệu. |
| **REQ-AND-012** | **Build Release & ký số CI**: Bật R8 shrink/obfuscation, cấu hình ký APK/AAB trong GitHub Actions và tự động đính kèm lên GitHub Releases. | Workflow CI tạo ra APK release đã ký kích thước ≤ 15 MB. |

---

## 6. Yêu cầu truy cập từ xa (`REQ-REM`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-REM-001** | **Không cần mở port router**: Toàn bộ truy cập từ xa hoạt động phía sau CGNAT mà không cần NAT/port forwarding trên router gia đình; chạy song song cả Tailscale và Cloudflare Quick Tunnel. | Kiểm tra `ufw status` và mạng 4G bên ngoài vẫn vào được NAS khi router không mở bất kỳ port nào. |
| **REQ-REM-002** | **Tailscale (đường chính cố định)**: Cung cấp `deploy/remote/tailscale-setup.sh` cài đặt Tailscale, chạy `tailscale up --ssh` và cấu hình `tailscale serve` để cấp HTTPS tự động tại địa chỉ cố định `https://nas.<tailnet>.ts.net`, phục vụ Web, app Android, SSH và stream file lớn/video P2P. | Từ điện thoại 4G hoặc laptop ở quán cà phê cài Tailscale truy cập HTTPS và SSH vào `nas-ts` thành công. |
| **REQ-REM-003** | **Cloudflare Quick Tunnel (`*.trycloudflare.com`)**: Cung cấp `deploy/remote/cloudflared-quick.service` chạy `cloudflared tunnel --url http://localhost:8080` miễn phí không cần mua tên miền riêng, kèm wrapper script lọc URL `https://*.trycloudflare.com` từ `stderr` và ghi nguyên tử vào `/run/rustdrive/quick-tunnel-url`. | Khởi động/restart service: tệp `/run/rustdrive/quick-tunnel-url` chứa đúng URL `https://*.trycloudflare.com` đang hoạt động. |
| **REQ-REM-004** | **Tự động đồng bộ & đẩy URL Quick Tunnel mới**: Tiến trình `rustdrive` theo dõi sự thay đổi của `/run/rustdrive/quick-tunnel-url`; mỗi khi service restart/reboot tạo URL mới, trong vòng **< 30 giây** phải cập nhật trang Kết nối + mã QR trên web và tự động gửi push notification kèm URL mới tới điện thoại qua **ntfy**. | Restart `cloudflared-quick.service`: nhận được URL mới qua `ntfy` và thấy trên web trong < 30 giây. |
| **REQ-REM-005** | **Xử lý giới hạn 100 MB của Cloudflare Free**: Vì Quick Tunnel giới hạn 100 MB/HTTP request, mọi luồng upload qua giao thức tus phải giữ chunk **≤ 50 MB** để đảm bảo upload file 2–3 GB thành công qua Quick Tunnel. | Upload thành công file ≥ 2 GB qua URL `*.trycloudflare.com` với tus chunk ≤ 50 MB. |
| **REQ-REM-006** | **Tài liệu lộ trình nâng cấp (`docs/cloudflare-tunnel.md`)**: Hướng dẫn chi tiết cách chuyển từ Quick Tunnel sang Named Tunnel + Cloudflare Access khi người dùng mua tên miền riêng ở giai đoạn v1.x. | Tài liệu đầy đủ cấu hình DNS, tunnel token và Access policy cho v1.x. |

---

## 7. Yêu cầu SSH hardening & thiết lập máy khách (`REQ-SSH`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-SSH-001** | **Hardening OpenSSH (`deploy/ssh/`)**: Cấu hình `sshd` với `PasswordAuthentication no`, `PermitRootLogin no`, chỉ chấp nhận khoá `ed25519`, giới hạn danh sách người dùng qua `AllowUsers`. | Thử đăng nhập SSH bằng mật khẩu hoặc user `root` đều bị từ chối; key `ed25519` đăng nhập thành công. |
| **REQ-SSH-002** | **Tường lửa `ufw`**: Chỉ cho phép kết nối tới cổng SSH từ dải mạng LAN nội bộ và interface `tailscale0`; chặn toàn bộ kết nối SSH từ nguồn khác/Internet. | Kiểm tra `ufw status` chỉ có rule allow cho LAN + `tailscale0` trên cổng 22. |
| **REQ-SSH-003** | **Chống brute-force `fail2ban` & Tailscale SSH**: Kích hoạt jail `fail2ban` bảo vệ `sshd`; hỗ trợ tuỳ chọn Tailscale SSH (`tailscale up --ssh`) cho kết nối qua tailnet. | Thử kết nối sai liên tiếp từ IP thử nghiệm bị `fail2ban` ban đúng cấu hình. |
| **REQ-SSH-004** | **Thiết lập một chạm trên Windows (`tools/windows/setup-ssh.ps1`)**: Script PowerShell trên máy Windows 10/11 tự kiểm tra/bật OpenSSH Client, tạo key `ed25519`, đẩy public key lên server, ghi `~/.ssh/config` với 2 host `nas` (LAN) và `nas-ts` (Tailscale) kèm mẫu comment `nas-cf` cho v1.x, thêm profile `"RustDrive NAS"` vào Windows Terminal và đi kèm tài liệu hướng dẫn **VS Code Remote-SSH** (`docs/ssh-windows.md`). | Chạy `setup-ssh.ps1` trên máy Windows sạch xong có thể chạy ngay `ssh nas` và `ssh nas-ts`. |
| **REQ-SSH-005** | **Hướng dẫn SSH trên Android (`docs/ssh-android.md`)**: Tài liệu hướng dẫn kèm ảnh chụp màn hình từng bước thiết lập **Termius** và **Termux** kết nối tới `nas` (LAN) và `nas-ts` (Tailscale). | Làm theo hướng dẫn kết nối được từ điện thoại Android tới server qua cả LAN và Tailscale. |

---

## 8. Yêu cầu giám sát hệ thống & cảnh báo (`REQ-MON`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-MON-001** | **Thu thập chỉ số hệ thống (crate `sysmon`)**: Đọc (a) nhiệt độ từng nhân CPU Core i7-620M (TjMax 105°C) từ `/sys/class/hwmon/*` (`coretemp`) và `/sys/class/thermal/thermal_zone*/temp`; (b) % CPU theo 4 luồng, load average 1/5/15, xung nhịp; (c) RAM đã dùng, available, page cache, swap; (d) dung lượng SSD (`/`) & HDD (`/mnt/data`), inode, I/O đọc/ghi; (e) tốc độ mạng up/down & tổng lưu lượng; (f) trạng thái pin & nguồn sạc laptop (`/sys/class/power_supply/AC*`, `BAT*`: đang AC hay chạy pin, % pin, dung lượng còn lại); (g) uptime, kernel/OS, trạng thái service `rustdrive`/`tailscaled`/`cloudflared`, RAM của `rustdrive`, số upload đang chạy và dung lượng theo user. | Trên laptop Core i7-620M mọi chỉ số đọc khớp với công cụ chuẩn Linux (`sensors`, `free`, `df`, `upower`). |
| **REQ-MON-002** | **Fallback trên môi trường không có cảm biến**: Nếu chạy trong VM/CI không có `coretemp`, `BAT*`, `AC*` hoặc thiếu `smart.json`, hệ thống trả về giá trị đại diện `"N/A"` (null/none theo schema) và **không bao giờ crash**. | Chạy test trong GitHub Actions runner / VM không cảm biến: API `/system/stats` trả HTTP 200 hợp lệ với trường cảm biến `"N/A"`. |
| **REQ-MON-003** | **Thu thập SMART ổ đĩa (`deploy/rustdrive-smart.timer`)**: Systemd timer chạy `smartctl -j` với quyền root định kỳ cho cả **SSD 128 GB** và **HDD 320 GB**, ghi kết quả JSON vào `/run/rustdrive/smart.json` để `sysmon` đọc nhiệt độ, trạng thái `PASSED/FAILED`, số bad sector và giờ hoạt động (`GET /system/disks`). | Cả SSD và HDD đều hiển thị đúng nhiệt độ và trạng thái SMART trên dashboard và API. |
| **REQ-MON-004** | **Lưu trữ lịch sử tiết kiệm tài nguyên**: Duy trì **ring buffer 24 giờ trong RAM** (1.440 điểm mẫu mỗi 1 phút, dung lượng ~50 KB); mỗi giờ tổng hợp 1 bản ghi vào bảng `METRICS_HOURLY` trong SQLite và giữ tối đa **30 ngày**. | API `GET /system/history?range=24h` trả đủ chuỗi dữ liệu biểu đồ; bảng `METRICS_HOURLY` tự xoay vòng 30 ngày. |
| **REQ-MON-005** | **Cơ chế lấy mẫu thích ứng & SSE**: Mặc định lấy mẫu **60 giây/lần** khi không có client xem dashboard; tự chuyển sang **2 giây/lần** đẩy qua SSE (`GET /system/stream`) khi có admin mở dashboard, và quay về 60 giây/lần ngay khi đóng. | Mở dashboard thấy cập nhật mỗi 2s; đóng tab sau 1 phút kiểm tra log/CPU xác nhận chu kỳ quay về 60s. |
| **REQ-MON-006** | **Alert Engine & kênh `ntfy` (`GET/PUT /system/alerts`)**: Cấu hình và kích hoạt cảnh báo đẩy qua HTTP POST tới topic **ntfy** (hoặc webhook JSON dự phòng) theo các ngưỡng mặc định: (a) CPU > **85°C** liên tục **2 phút**; (b) SSD > **65°C** hoặc HDD > **50°C**; (c) SMART `FAILED` hoặc tăng bad sector; (d) RAM > **90%**, dung lượng SSD hoặc HDD > **90%**; (e) **mất nguồn AC** (chuyển sang pin) và cảnh báo khẩn khi **pin < 20%** (phối hợp script tắt máy ở < 15%); (f) service `tailscaled` hoặc `cloudflared` ngừng chạy; (g) URL Quick Tunnel mới thay đổi. | Giả lập vượt từng ngưỡng (và test thật bằng `stress-ng`, rút sạc, ghi đầy ổ test): nhận push qua `ntfy` trong ≤ 3 phút. |
| **REQ-MON-007** | **Chống spam & thông báo hồi phục**: Mỗi loại cảnh báo có thời gian **cooldown 30 phút** (không gửi lặp liên tục khi chỉ số giữ nguyên trên ngưỡng) và tự động gửi thêm một thông báo **"đã hồi phục"** khi chỉ số trở về bình thường. | Duy trì CPU > 85°C trong 10 phút chỉ nhận 1 cảnh báo; hạ nhiệt dưới ngưỡng nhận thông báo hồi phục. |

---

## 9. Yêu cầu bảo mật & toàn vẹn dữ liệu (`REQ-SEC`)

| Mã yêu cầu | Mô tả chi tiết | Tiêu chí kiểm chứng |
|---|---|---|
| **REQ-SEC-001** | **Chống Path Traversal**: Kiểm tra và từ chối mọi tên file/đường dẫn chứa `../`, ký tự null (`\0`), hoặc đường dẫn tuyệt đối thoát khỏi thư mục hợp lệ; bảo toàn tên file UTF-8 tiếng Việt có dấu. | Chạy `proptest` và integration test với payload `../../etc/passwd`, `%2e%2e%2f`, null byte đều bị từ chối 400/403. |
| **REQ-SEC-002** | **Ghi file atomic & toàn vẹn blob**: Chunk upload ghi vào `tmp/` (SSD), khi ghép đủ chunk thì tính SHA-256, gọi `fsync` rồi thực hiện move/rename atomic sang `/mnt/data/blobs` (HDD) trước khi commit metadata trong SQLite. | Rút nguồn/kill tiến trình giữa lúc đang ghi chunk không tạo ra blob hỏng được tham chiếu trong DB. |
| **REQ-SEC-003** | **Công cụ kiểm tra & sửa chữa `rustdrive fsck`**: Lệnh CLI `rustdrive fsck` đối soát toàn bộ bảng `NODES`/`BLOBS` trên SSD với tệp thực tế trong `/mnt/data/blobs` trên HDD, báo lỗi blob thiếu/sai SHA-256 và dọn dẹp blob mồ côi an toàn. | Tạo giả blob mồ côi và metadata lỗi, chạy `rustdrive fsck` phát hiện và xử lý chính xác. |
| **REQ-SEC-004** | **Băm mật khẩu Argon2id & chống brute-force**: Dùng **Argon2id** (`argon2`) với memory cost tinh chỉnh phù hợp máy 4 GB RAM; cookie session đặt `HttpOnly`, `SameSite`, có `expires_at`; áp dụng **rate-limit** trên endpoint đăng nhập và kiểm tra mật khẩu link chia sẻ. | Kiểm tra hash trong DB chuẩn `$argon2id$`; gửi request login sai liên tiếp bị HTTP 429 rate-limit. |
| **REQ-SEC-005** | **Phân quyền RBAC chặt chẽ**: Toàn bộ endpoint `/system/*` và `/admin/*` bắt buộc quyền `admin`; tài khoản `user` thường gọi vào phải bị từ chối với HTTP **403 Forbidden**. | Test API dùng session/token của user thường gọi `/system/stats`, `/system/alerts`, `/admin/users` đều trả 403. |
| **REQ-SEC-006** | **An toàn ghép thiết bị QR & Token thiết bị**: Token ghép nối qua mã QR (`POST /devices/pair`) chỉ dùng **một lần duy nhất (single-use)** và **hết hạn sau 5 phút**; token thiết bị dài hạn chỉ lưu dạng hash (`token_hash`) trong DB và có thể thu hồi tức thì qua `DELETE /devices/{id}`. | Dùng lại mã QR lần thứ 2 hoặc sau 5 phút bị từ chối; thiết bị bị thu hồi bị 401 ngay lập tức. |
| **REQ-SEC-007** | **Bảo mật topic `ntfy`**: Topic mặc định trên `ntfy.sh` phải được sinh ngẫu nhiên có độ entropy cao (bí mật), hoặc cho phép cấu hình trỏ sang server `ntfy` tự host; không phát tán bí mật xác thực (mật khẩu, device token) qua nội dung push `ntfy`. | Kiểm tra topic sinh mặc định đủ dài/ngẫu nhiên và payload thông báo không lộ credential. |
| **REQ-SEC-008** | **Kiểm toán bảo mật trước phát hành**: Thực hiện rà soát OWASP, `cargo audit`, `cargo deny`, kiểm tra cấu hình `sshd` và quét APK Android (MobSF/checklist) đảm bảo 0 lỗ hổng mức High/Critical. | Báo cáo `docs/security-review.md` xác nhận không còn lỗ hổng High hoặc Critical. |

---

## 10. Ngoài phạm vi MVP (chuyển sang v1.x & ngoài phạm vi)

Để đảm bảo tiến độ 12 tuần và giữ binary gọn nhẹ đúng mục tiêu MVP v1.0, các hạng mục sau **không triển khai trong MVP** và được tách rõ như sau:

### 10.1 Chuyển sang giai đoạn v1.x (sau MVP)
1. **WebDAV**: Giao thức WebDAV (`crates/webdav/`) và script Windows `tools/windows/map-drive.ps1` gắn RustDrive thành ổ mạng Windows hoặc kết nối từ app bên thứ 3.
2. **Terminal SSH tích hợp trong app Android**: Tích hợp `sshj` + terminal emulator view và lưu khoá SSH trực tiếp trong Android Keystore (MVP chỉ hỗ trợ copy lệnh + deeplink sang Termius/Termux).
3. **Đồng bộ thư mục 2 chiều trên Android & SAF `DocumentsProvider`**: Đồng bộ hai chiều thư mục tuỳ chọn và Storage Access Framework `DocumentsProvider` (MVP chỉ hỗ trợ sao lưu ảnh/video 1 chiều và offline cache đọc tệp).
4. **Cloudflare Named Tunnel + Cloudflare Access**: Chuyển sang tên miền riêng có URL cố định và SSH qua `cloudflared access ssh` (`nas-cf`) khi người dùng mua domain riêng.
5. **Thumbnail video qua `ffmpeg`**: Sinh ảnh thu nhỏ cho tệp video (MVP chỉ sinh thumbnail WebP cho tệp ảnh để tránh phụ thuộc `ffmpeg` và giữ nhẹ CPU Core i7-620M).
6. **Lịch sử phiên bản tệp (File version history)**: Lưu nhiều phiên bản lịch sử cho cùng một tệp.
7. **Chia sẻ nội bộ giữa các user**: Chia sẻ trực tiếp file/folder cho một tài khoản user khác trong cùng hệ thống (MVP chỉ hỗ trợ link chia sẻ công khai bằng token).
8. **Xác thực 2 lớp (2FA TOTP)**: Bảo vệ đăng nhập bằng mã TOTP.
9. **Deduplication toàn cục theo hash**: Chống trùng lặp blob giữa các user khác nhau trên cùng server (lưu ý: MVP chỉ có `/backup/check` chống upload trùng trong phạm vi sao lưu thiết bị).
10. **Widget Android**: Widget hiển thị dung lượng hoặc nhiệt độ server trên màn hình chính Android.

### 10.2 Ngoài phạm vi dự án
1. **Chỉnh sửa tài liệu trực tuyến** (soạn thảo cộng tác kiểu Google Docs/Office online).
2. **AI tagging / nhận diện nội dung ảnh** (phân loại khuôn mặt, vật thể bằng AI).
3. **Transcoding video thời gian thực** (chuyển mã video on-the-fly — không phù hợp với CPU Core i7-620M).
4. **Ứng dụng iOS native** (người dùng iOS có thể dùng tạm giao diện Web/PWA).

---

## 11. Tham chiếu kiến trúc & giao diện API hợp đồng

Chi tiết sơ đồ kiến trúc, lược đồ dữ liệu (`USERS`, `NODES`, `BLOBS`, `SHARES`, `UPLOADS`, `SESSIONS`, `DEVICES`, `BACKUP_ITEMS`, `METRICS_HOURLY`, `ALERT_RULES`) và danh sách đầy đủ REST API `/api/v1/*` được kế thừa trực tiếp từ Mục 2.1–2.5 của `PLAN.md` v3 và sẽ được cụ thể hoá thành hợp đồng chính thức tại Phase 1 (`project-docs/rustdrive-architecture.md` và `docs/openapi.yaml`).
