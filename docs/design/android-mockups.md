# Wireframe & Đặc tả Giao diện Android RustDrive (9 Màn hình)

> **Ngăn xếp UI**: Kotlin + Jetpack Compose + Material 3 (hỗ trợ Material You Dynamic Color & Light/Dark Mode)  
> **Kiến trúc**: Multi-module (`app`, `core-network`, `core-data`, `feature-files`, `feature-backup`, `feature-monitor`) + Hilt DI  
> **Ngân sách**: APK Release (R8) `≤ 15 MB` · `minSdk 26` (Android 8.0) · Cuộn danh sách `60 fps` · `0 ANR`  
> **Điều hướng dưới (`NavigationBar`)**: `Drive` · `Ảnh` · `Đã chia sẻ` · `Server` · `Tài khoản` (`REQ-AND-001`)  

---

## Quy ước Chung trên Android

- **Kích thước khung tham chiếu**: `390 × 844 dp` (màn hình dọc chuẩn, hỗ trợ xoay ngang & Tablet bằng `WindowSizeClass`).
- **Chỉ báo Đường kết nối (Connection Pill)**: Luôn hiển thị gọn ở TopAppBar hoặc trạng thái mạng theo thứ tự tự chuyển mạch `< 1,5s` (`REQ-AND-003`):
  - `● LAN` (OK `#137333` / `#81C995`)
  - `● Tailscale` (Primary `#1A73E8` / `#8AB4F8`)
  - `● Quick Tunnel` (Rust `#A3421E` / `#F29B79`)
  - `⚠ Ngoại tuyến` (Warn/Danger)
- **Mục tiêu chạm**: Mọi nút/biểu tượng tương tác tối thiểu `48 × 48 dp`; số liệu dung lượng/nhiệt độ/tốc độ dùng `fontFeatureSettings = "tnum"`.

---

## Màn hình 1: Onboarding & Ghép Thiết bị (`REQ-AND-002`, `REQ-SEC-006`)

Hiển thị khi ứng dụng chưa có hồ sơ server hợp lệ hoặc device token trong **Android Keystore**.

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│  9:41                         📶 🔋   │
├───────────────────────────────────────┤
│                                       │
│          [Logo Mark RustDrive]        │
│         Kết nối tới RustDrive         │
│   Truy cập NAS cá nhân mọi lúc mọi nơi│
│                                       │
│  ┌─────────────────────────────────┐  │
│  │  [ 📷 Quét mã QR từ Web Admin ] │  │  <-- Primary FilledButton (#1A73E8)
│  └─────────────────────────────────┘  │      Mở CameraX quét QR 1 lần (TTL 5p)
│                                       │
│  ── Hoặc tìm tự động trong mạng nhà ─ │
│  ┌─────────────────────────────────┐  │
│  │ 📡 Đang quét mDNS (LAN)...       │  │  <-- NsdManager tìm _rustdrive._tcp
│  │  • rustdrive-laptop.local       │  │
│  │    192.168.1.10:8080  [ Kết nối]│  │
│  └─────────────────────────────────┘  │
│                                       │
│  ── Hoặc nhập địa chỉ thủ công ─────  │
│  ┌─────────────────────────────────┐  │
│  │ URL (LAN / Tailscale / Tunnel)  │  │  <-- OutlinedTextField
│  │ https://nas.tailnet.ts.net      │  │
│  └─────────────────────────────────┘  │
│  ┌─────────────────────────────────┐  │
│  │ Tên thiết bị (vd: Pixel 7 Pro)  │  │
│  └─────────────────────────────────┘  │
│  [        Tiếp tục đăng nhập        ]  │  <-- OutlinedButton / TonalButton
└───────────────────────────────────────┘
```

### Thành phần Material 3 & Tương tác
- **Quét QR (`POST /devices/pair`)**: Parse JSON `{ lan_url, tailscale_url, tunnel_url, pair_token }`. Sau khi đổi thành công lấy device token dài hạn, lưu token vào **Android Keystore** (`EncryptedSharedPreferences`/Keystore AEAD) và lưu 3 URL vào **DataStore**.
- **Xử lý lỗi QR**: Nếu mã QR đã dùng hoặc quá 5 phút, hiển thị `AlertDialog` rõ ràng: `"Mã QR đã hết hạn hoặc đã được sử dụng. Vui lòng tạo mã mới trên trang Kết nối Web."`
- **Nhập thủ công**: Gọi `GET /.well-known/rustdrive` để tự điền thêm các endpoint còn lại (LAN/Tailscale/Quick Tunnel), sau đó mở màn hình đăng nhập username/password.

---

## Màn hình 2: Tab Drive (`feature-files`, `REQ-AND-004`)

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│  9:41                         📶 🔋   │
├───────────────────────────────────────┤
│ [🔍 Tìm trong RustDrive...] [● LAN]   │  <-- SearchBar + Endpoint Chip
├───────────────────────────────────────┤
│ Drive của tôi › Ảnh 2026     [▦] [⇅]  │  <-- Breadcrumb cuộn ngang + View/Sort
├───────────────────────────────────────┤
│ (Thanh chọn nhiều khi nhấn giữ 1 mục) │
│ [✕] 2 đã chọn        [⬇] [🔗] [⭐] [🗑]│
├───────────────────────────────────────┤
│ ┌───────────────┐  ┌───────────────┐  │
│ │ 📁 RAW      ⋮ │  │ 📁 Video 4K ⋮ │  │  <-- LazyVerticalGrid (60 fps)
│ └───────────────┘  └───────────────┘  │      Kéo xuống để làm mới (PullToRefresh)
│ ┌───────────────┐  ┌───────────────┐  │
│ │ ┌───────────┐ │  │ ┌───────────┐ │  │
│ │ │ Thumb Coil│ │  │ │  [PDF]    │ │  │
│ │ └───────────┘ │  │ └───────────┘ │  │
│ │ IMG_2041.jpg  │  │ Hợp_đồng.pdf  │  │
│ │ 4,2 MB      ⋮ │  │ 1,8 MB      ⋮ │  │
│ └───────────────┘  └───────────────┘  │
│                              ┌─────┐  │
│                              │  +  │  │  <-- FloatingActionButton (Rust/Primary)
│                              └─────┘  │
├───────────────────────────────────────┤
│ [📁Drive] [🖼Ảnh] [🔗Chia] [🖥Srv] [👤]│  <-- NavigationBar (5 tab)
└───────────────────────────────────────┘
```

### Thành phần Material 3 & Tương tác
- **`PullToRefreshBox`**: Kéo xuống làm mới danh sách từ server; nếu mất mạng, tự hiển thị dữ liệu cache từ **Room** kèm banner mỏng `"Đang xem dữ liệu lưu đệm — Không có kết nối"`.
- **FAB `+`**: Mở `ModalBottomSheet` với 3 hành động chạm lớn (`56dp`): `Tải tệp lên`, `Tạo thư mục mới`, `Chụp ảnh & tải lên ngay`.
- **Menu `⋮` / Nhấn giữ**: Bottom Sheet hành động (`Xem trước`, `Lưu Offline (Room)`, `Chia sẻ liên kết`, `Gắn sao`, `Đổi tên`, `Di chuyển`, `Xóa vào thùng rác`).

---

## Màn hình 3: Tab Ảnh (MediaStore Timeline) & Cài đặt Auto-Backup (`feature-backup`, `REQ-AND-006`)

### Wireframe ASCII (3A: Dòng thời gian Ảnh & Video)
```text
┌───────────────────────────────────────┐
│ Ảnh & Sao lưu       [☁ Đã bật]  [⚙]   │  <-- TopAppBar + Nút mở Cài đặt Backup
├───────────────────────────────────────┤
│ ┌───────────────────────────────────┐ │
│ │ ☁ Đang sao lưu 12/48 ảnh (Wi-Fi)  │ │  <-- Card trạng thái WorkManager
│ │ ▓▓▓▓░░░░░░░░░ 25%   [Tạm dừng]   │ │      Đã lọc trùng 36 ảnh (/backup/check)
│ └───────────────────────────────────┘ │
│                                       │
│ Hôm nay · 03/12/2026             (4)  │
│ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐   │
│ │Img ✓ │ │Img ✓ │ │Vid ↻ │ │Img ☁ │   │  <-- Badge góc: ✓ Đã lên NAS
│ └──────┘ └──────┘ └──────┘ └──────┘   │      ↻ Đang tải · ☁ Chờ Wi-Fi/Sạc
│                                       │
│ Tháng 11/2026                   (126) │
│ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐   │
│ │Img ✓ │ │Img ✓ │ │Img ✓ │ │Img ✓ │   │
│ └──────┘ └──────┘ └──────┘ └──────┘   │
│ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐   │
│ │Img ✓ │ │Img ✓ │ │Img ✓ │ │Img ✓ │   │
│ └──────┘ └──────┘ └──────┘ └──────┘   │
├───────────────────────────────────────┤
│ [📁Drive] [🖼Ảnh] [🔗Chia] [🖥Srv] [👤]│
└───────────────────────────────────────┘
```

### Wireframe ASCII (3B: Cài đặt Auto-Backup — mở từ nút `⚙`)
```text
┌───────────────────────────────────────┐
│ [←] Cài đặt Tự động Sao lưu           │
├───────────────────────────────────────┤
│ Tự động sao lưu ảnh & video    [ ●── ]│  <-- Material 3 Switch
│                                       │
│ Thư mục nguồn (MediaStore)            │
│ [✓] Camera (DCIM/Camera)     · 1.240  │
│ [✓] Ảnh chụp màn hình        ·   184  │
│ [ ] Zalo / Messenger         ·   512  │
│                                       │
│ Điều kiện chạy nền (WorkManager)      │
│ [✓] Chỉ tải lên qua Wi-Fi             │
│ [ ] Chỉ sao lưu khi đang cắm sạc      │
│                                       │
│ Quản lý bản gốc trên điện thoại       │
│ (•) Giữ lại bản gốc trên máy          │
│ ( ) Xóa bản gốc sau khi khớp SHA-256  │
│                                       │
│ Thư mục đích trên NAS: /Ảnh sao lưu   │
│ [     Quét & Sao lưu ngay bây giờ    ]│
└───────────────────────────────────────┘
```

### Logic Tương tác
- **Chống trùng thông minh**: Trước khi đẩy hàng loạt 1.000 ảnh, worker tính SHA-256 theo luồng và gọi `POST /backup/check`; ảnh đã tồn tại trên NAS được đánh dấu `✓` ngay lập tức mà không tốn băng thông upload.

---

## Màn hình 4: Xem trước Media (`REQ-AND-008`)

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│ [←]  Flycam_2026.mp4     [⬇] [🔗] [⋮] │  <-- Overlay TopBar (chạm để ẩn/hiện)
├───────────────────────────────────────┤
│                                       │
│                                       │
│   ┌───────────────────────────────┐   │
│   │                               │   │
│   │   • Ảnh: Pinch-zoom, double-  │   │
│   │     tap zoom, vuốt chuyển ảnh │   │
│   │   • Video/Audio: Media3       │   │
│   │     ExoPlayer (HTTP Range 206)│   │
│   │   • PDF: PdfRenderer mượt     │   │
│   │     từng trang                │   │
│   │   • Text/Code: Font monospace │   │
│   │                               │   │
│   └───────────────────────────────┘   │
│                                       │
│  (Với Video/Audio — PlayerControls)   │
│   ▶ ━━━━●───────────────── 01:14/04:32│
│   [1.0x]  [💾 Lưu Offline]     [⛶]    │
│                                       │
│  (Với PDF — Thanh trang)              │
│   Trang 3 / 18   [ ‹ Trước ] [ Sau › ]│
└───────────────────────────────────────┘
```

### Xử lý Trạng thái Biên
- **Phát video khi đang dùng Quick Tunnel**: Hiển thị chip gợi ý nhẹ nếu kết nối hiện tại là Quick Tunnel: `"Đang phát qua Quick Tunnel — khuyến nghị bật Tailscale để tua mượt hơn"`.
- **Mở tệp Offline**: Khi đã lưu vào **Room** (`REQ-AND-007`), đọc trực tiếp từ bộ nhớ nội bộ ứng dụng ngay cả khi bật chế độ máy bay.

---

## Màn hình 5: Tab Đã chia sẻ & Tệp Offline (`REQ-FN-011`, `REQ-AND-007`)

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│ Đã chia sẻ & Offline         [● LAN]  │
├───────────────────────────────────────┤
│ ┌─────────────────┬─────────────────┐ │
│ │   Đã chia sẻ    │ ● Tệp Offline   │ │  <-- SingleChoiceSegmentedButtonRow
│ └─────────────────┴─────────────────┘ │
├───────────────────────────────────────┤
│ (Chế độ Tệp Offline — Room Cache)     │
│ Đang lưu ngoại tuyến: 3 tệp (24,6 MB) │
│ ┌───────────────────────────────────┐ │
│ │ 📄 Hợp_đồng_thuê_nhà.pdf          │ │
│ │ 1,8 MB · Đồng bộ lúc 08:15   [✓]  │ │  <-- Mở ngay không cần mạng
│ │                        [Xóa cache]│ │
│ ├───────────────────────────────────┤ │
│ │ 🖼 Ban_do_Da_Lat.png              │ │
│ │ 6,4 MB · Đồng bộ hôm qua     [✓]  │ │
│ └───────────────────────────────────┘ │
│                                       │
│ (Chế độ Đã chia sẻ — Active Links)    │
│ ┌───────────────────────────────────┐ │
│ │ 🔗 Lịch trình Đà Lạt.pdf          │ │
│ │ 🔒 Có mật khẩu · Hết hạn 09/12    │ │
│ │              [📋 Sao chép] [Thu hồi]│ │
│ └───────────────────────────────────┘ │
├───────────────────────────────────────┤
│ [📁Drive] [🖼Ảnh] [🔗Chia] [🖥Srv] [👤]│
└───────────────────────────────────────┘
```

---

## Màn hình 6: Tab Server (`feature-monitor`, `REQ-AND-009`, `REQ-MON-001`..`003`)

Đồng bộ số liệu 1:1 với Dashboard Hệ thống trên Web.

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│ Server NAS               [ ⌨ SSH ]    │  <-- Nút mở Màn hình 7 (SSH)
├───────────────────────────────────────┤
│ Tuyến kết nối: [● Tailscale (P2P)]    │  <-- Hoặc cảnh báo nếu VPN khác chặn TS:
│ (⚠ VPN khác đang bật — đã chuyển sang │      tự fallback sang Quick Tunnel
│  Cloudflare Quick Tunnel)             │
├───────────────────────────────────────┤
│ ┌───────────────┐  ┌───────────────┐  │
│ │ 🌡 CPU Temp   │  │ 🧠 RAM (4 GB) │  │  <-- 2x2 Summary Cards
│ │ 58°C (Tốt)    │  │ 1.180/4.096MB │  │      (hoặc "N/A" nếu VM thiếu sensor)
│ │ i7-620M · 14% │  │ Swap 0%       │  │
│ └───────────────┘  └───────────────┘  │
│ ┌───────────────┐  ┌───────────────┐  │
│ │ 🔌 Nguồn & Pin│  │ ⏱ Uptime      │  │
│ │ AC · Pin 100% │  │ 14 ngày 06 giờ│  │
│ └───────────────┘  └───────────────┘  │
├───────────────────────────────────────┤
│ Ổ đĩa & SMART                         │
│ • SSD 128 GB (/)      38% · 39°C [OK] │
│ • HDD 320 GB (/data)  74% · 37°C [OK] │
├───────────────────────────────────────┤
│ Biểu đồ 24 giờ      [ 1g | 6g | ●24g ]│
│  85°C - - - - - - - - - - - - - - -   │
│  58°C ───╭─╮───╭──╮─────────          │
│       00:00    12:00      Hiện tại    │
├───────────────────────────────────────┤
│ [📁Drive] [🖼Ảnh] [🔗Chia] [🖥Srv] [👤]│
└───────────────────────────────────────┘
```

### Phân quyền & Trạng thái Biên
- **Tài khoản `user` thường (`REQ-SEC-005`)**: Endpoint `/system/*` trả `403`, màn hình hiển thị gọn gàng card trạng thái đường kết nối (`LAN / Tailscale / Quick Tunnel`) và thông báo `"Chỉ tài khoản Quản trị viên mới xem được chỉ số phần cứng server"`.
- **Cảnh báo mất nguồn AC**: Banner đầu màn hình đổi sang màu `Warn`/`Danger` (`"⚡ Mất nguồn AC — Laptop đang chạy bằng pin (72%)"`).

---

## Màn hình 7: Màn hình SSH (`REQ-SSH-004`, `REQ-SSH-005`, `REQ-AND-010`)

Mở từ nút `[ ⌨ SSH ]` trên Tab Server (hoặc từ Tab Tài khoản).

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│ [←] Truy cập SSH tới Server           │
├───────────────────────────────────────┤
│ 🔒 Bảo mật: Chỉ dùng khóa ed25519     │
│ Mạng cho phép: LAN & Tailscale (ufw)  │
├───────────────────────────────────────┤
│ 1. Khi ở nhà (Mạng LAN)               │
│ ┌─────────────────────────┬─────────┐ │
│ │ ssh user@nas            │[📋 Copy]│ │  <-- Font monospace
│ └─────────────────────────┴─────────┘ │
│ (192.168.1.10 · cổng 22)              │
│                                       │
│ 2. Khi ở ngoài (Qua Tailscale)        │
│ ┌─────────────────────────┬─────────┐ │
│ │ ssh user@nas-ts         │[📋 Copy]│ │
│ └─────────────────────────┴─────────┘ │
│ (nas.tailnet.ts.net · Tailscale SSH)  │
├───────────────────────────────────────┤
│ Mở nhanh ứng dụng SSH                 │
│ [ 🚀 Mở Termius (Deeplink) ]          │  <-- Intent URI sang Termius
│ [ 🐧 Hướng dẫn cho Termux  ]          │  <-- Sheet hướng dẫn + copy pubkey
├───────────────────────────────────────┤
│ Quản lý khóa SSH                      │
│ [ 🔑 Xem hướng dẫn / Export Key ]     │
│ ℹ Terminal SSH tích hợp sẽ có ở v1.x  │
└───────────────────────────────────────┘
```

---

## Màn hình 8: Tab Tài khoản & Cài đặt (`REQ-AND-003`, `REQ-AND-010`, `REQ-AND-011`)

### Wireframe ASCII
```text
┌───────────────────────────────────────┐
│ Tài khoản & Cài đặt                   │
├───────────────────────────────────────┤
│ ┌───────────────────────────────────┐ │
│ │ (MQ) minhquan · Quản trị viên     │ │
│ │ Bộ nhớ: 21,4 / 50,0 GB (42,8%)    │ │
│ │ ▓▓▓▓▓▓░░░░░░░░░                   │ │
│ └───────────────────────────────────┘ │
│                                       │
│ Kết nối Server                        │
│ • Hồ sơ: RustDrive Laptop (i7-620M)   │
│ • Thứ tự ưu tiên: LAN › TS › Tunnel   │
│ • Quick Tunnel hiện tại:              │
│   ocean-pine-92.trycloudflare.com     │
│   [ Cập nhật URL từ liên kết ntfy ]   │  <-- Xử lý nhanh khi tunnel đổi URL
│                                       │
│ Cảnh báo & Thông báo (ntfy)           │
│ • Topic: rd-9f3a8c...       [Mở ntfy] │  <-- Deeplink app ntfy
│ • Poll dự phòng mỗi 15 phút   [ ●── ] │  <-- WorkManager fallback
│                                       │
│ Bảo mật & Giao diện                   │
│ • Khóa app bằng vân tay       [ ●── ] │  <-- BiometricPrompt
│ • Giao diện: Hệ thống / Sáng / Tối    │
│ • Dọn cache ảnh & offline (148 MB)    │
│                                       │
│ [     Đăng xuất & Hủy ghép thiết bị ] │  <-- Danger TextButton
├───────────────────────────────────────┤
│ [📁Drive] [🖼Ảnh] [🔗Chia] [🖥Srv] [👤]│
└───────────────────────────────────────┘
```

---

## Màn hình 9: Upload Notification Tiến trình & Share-Intent Bottom Sheet (`REQ-AND-005`, `REQ-AND-007`)

### Wireframe ASCII (9A: Thông báo Tiến trình trên Thanh trạng thái Android)
```text
┌───────────────────────────────────────┐
│ [Logo] RustDrive · Đang tải lên (2/3) │
│ Backup_Video_4K.mkv · 68% (1,36/2 GB) │
│ ▓▓▓▓▓▓▓▓▓▓▓░░░░░░  Qua Tailscale · 8MB/s│
│ [ Tạm dừng ]            [ Hủy bỏ ]    │
└───────────────────────────────────────┘
(Khi mất mạng hoặc chuyển Wi-Fi -> 4G giữa chừng):
┌───────────────────────────────────────┐
│ [Logo] RustDrive · Đang chờ nối lại   │
│ Đang chuyển tuyến kết nối (tus 50 MB) │
│ Tự động tiếp tục từ 68% khi có mạng.  │
└───────────────────────────────────────┘
```

### Wireframe ASCII (9B: Share-Intent Bottom Sheet — `"Chia sẻ tới RustDrive"`)
```text
┌───────────────────────────────────────┐
│  ──  (Handle kéo)                     │
│  Tải lên RustDrive                    │
├───────────────────────────────────────┤
│  Tệp đã nhận từ ứng dụng khác (2)     │
│  ┌─────────────────────────────────┐  │
│  │ 📄 Vé_máy_bay.pdf     · 1,2 MB  │  │
│  │ 🖼 Ảnh_check_in.jpg   · 3,8 MB  │  │
│  └─────────────────────────────────┘  │
│                                       │
│  Lưu vào thư mục:                     │
│  [ 📁 Drive của tôi › Du lịch 2026 › ]│  <-- Chạm để đổi thư mục đích
│                                       │
│  Kết nối: ● LAN (192.168.1.10)        │
│                                       │
│  [   Hủy   ]   [   Tải lên ngay (2) ] │  <-- Đẩy vào WorkManager + tus
└───────────────────────────────────────┘
```
