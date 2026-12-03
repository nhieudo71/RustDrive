# Hướng dẫn Thương hiệu & Hệ thống Thị giác RustDrive

> **Phiên bản**: 1.0 (MVP)  
> **Phạm vi áp dụng**: Web UI (Svelte 5 + Material 3), Ứng dụng Android (Kotlin + Jetpack Compose / Material 3), Tài liệu & Phát hành  
> **Tham chiếu thiết kế**: Phong cách Google Drive (Material Design 3) kết hợp bản sắc kỹ thuật Rust  

---

## 1. Định vị Thương hiệu & Giọng điệu (Brand Positioning & Voice)

### 1.1 Định vị cốt lõi
**RustDrive** là hệ thống NAS cá nhân tự host tối ưu cho phần cứng cũ chạy 24/7 (mục tiêu chuẩn: laptop Intel Core i7-620M, RAM 4 GB, SSD 128 GB + HDD 320 GB). Thương hiệu dung hòa hai giá trị tưởng chừng đối lập:
- **Sự quen thuộc, nhẹ nhàng của Google Drive**: Bố cục trực quan, thao tác kéo-thả mượt mà, bảng màu xanh dương tin cậy và khoảng trắng thoáng đạt.
- **Độ tin cậy kỹ thuật của Rust**: Vận hành bền bỉ, tiết kiệm tài nguyên (RAM idle ≤ 30 MB), bảo toàn dữ liệu atomic và minh bạch sức khỏe phần cứng (nhiệt độ `coretemp`, SMART, pin/AC, kết nối Tailscale/Quick Tunnel).

### 1.2 Nguyên tắc Giọng điệu (Tone & Voice — Tiếng Việt)
1. **Rõ ràng, trực tiếp, không thuật ngữ thừa**: Ưu tiên động từ hành động ngắn gọn (`Tải lên`, `Khôi phục`, `Gửi lại ntfy`, `Sao chép lệnh SSH`).
2. **Minh bạch trạng thái hệ thống**: Không giấu thông số kỹ thuật sau thông báo mơ hồ. Luôn nêu rõ nguyên nhân và tuyến kết nối (`Đang dùng: Tailscale · P2P`, `Pin 18% — mất nguồn AC`, `Cảnh báo HDD: 51°C > ngưỡng 50°C`).
3. **An toàn khi thao tác nhạy cảm**: Hành động phá hủy (`Xóa vĩnh viễn`, `Thu hồi thiết bị`) luôn yêu cầu xác nhận rõ ràng hoặc cung cấp nút `Hoàn tác` trên toast đối với xóa mềm.
4. **Hỗ trợ tiếng Việt có dấu đầy đủ**: Mọi tên tệp UTF-8, kết quả tìm kiếm FTS5, ngày giờ (`dd/MM/yyyy HH:mm`) và đơn vị (`KB`, `MB`, `GB`, `°C`) tuân theo quy ước dễ đọc.

---

## 2. Hệ thống Logo & Biểu tượng Ứng dụng

### 2.1 Bộ tài sản Logo
| Tài sản | Đường dẫn | Quy cách & Mục đích sử dụng |
|---|---|---|
| **Logo Mark** | `docs/design/logo-mark.svg` | Biểu tượng vuông (`64×64`), kết hợp 3 dải băng tam giác kiểu Drive (Primary Blue `#1A73E8`, Sky Blue `#4C8DF6`, Deep Cobalt `#1557B0`) ôm lấy lõi bánh răng lục giác Rust Copper (`#C85A32`, lõi rỗng `evenodd`). Dùng cho Favicon, PWA Icon, Splash, Auth Card. |
| **Horizontal Logo** | `docs/design/logo.svg` | Biểu tượng chuẩn + wordmark `"RustDrive"` (`240×64`), trong đó `"Rust"` mang màu Rust Copper (`#C85A32` Light / `#F29B79` Dark) và `"Drive"` mang màu văn bản chính (`#1F1F1F` Light / `#E3E3E3` Dark). Dùng cho Top Bar Web và trang Giới thiệu. |
| **Android Adaptive Icon** | `android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` | Kết hợp `ic_launcher_background.xml` (nền `#F8FAFD` + vòng sáng `#EEF3FC`) và `ic_launcher_foreground.xml` (mark căn giữa tuyệt đối trong vùng an toàn `66dp × 66dp` trên canvas `108dp × 108dp`), tương thích mọi launcher (tròn, squircle, giọt nước) từ Android 8.0 (API 26). |

### 2.2 Quy tắc sử dụng Logo
- **Vùng an toàn (Clear space)**: Tối thiểu bằng `25%` chiều cao biểu tượng xung quanh logo ở mọi hướng.
- **Kích thước tối thiểu**: Web favicon `16×16 px`; UI header icon `24×24 px`; logo ngang tối thiểu chiều cao `28 px`.
- **Không biến dạng**: Không xoay, kéo giãn tỷ lệ, thêm bóng đổ nặng, hoặc đổi màu lõi bánh răng sang xanh lá/vàng gây nhầm với màu trạng thái hệ thống.

### 2.3 Bộ biểu tượng giao diện (Iconography)
- **Web**: **Material Symbols Outlined** (`weight 400`, `opsz 24`), kích thước chuẩn `20px` (trong nút/menu) và `24px` (thanh điều hướng/header).
- **Android**: **Material Icons Extended** (Outlined mặc định, Filled cho tab đang chọn trên `NavigationBar`).
- **Quy ước màu loại tệp (File Type Badges)**:
  - Thư mục: `#5F6368` (Light) / `#C4C7C5` (Dark), có tùy chọn gắn sao `#F9AB00` / `#FDD663`.
  - Ảnh / Media: `#1A73E8` / `#8AB4F8` hoặc thumbnail WebP thực tế.
  - Tài liệu / PDF: `#C5221F` / `#F28B82`.
  - Mã nguồn / Text / Archive: `#C85A32` / `#F29B79` (Rust Copper).

---

## 3. Hệ thống Kiểu chữ (Typography)

### 3.1 Font Stack
- **Chính (UI & Nội dung)**: `'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif` (trên Android dùng `FontFamily.SansSerif` / Google Fonts `Inter` tùy chọn để giữ APK ≤ 15 MB).
- **Đơn cách (Technical / Monospace)**: `'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, Consolas, monospace` — dành riêng cho lệnh SSH (`ssh user@nas-ts`), URL Cloudflare Quick Tunnel (`*.trycloudflare.com`), mã SHA-256 và token thiết bị.

### 3.2 Quy tắc Số học (`tabular-nums`)
Mọi chỉ số thay đổi theo thời gian thực hoặc cần gióng thẳng cột **bắt buộc** dùng `font-variant-numeric: tabular-nums` (Web CSS) / `fontFeatureSettings = "tnum"` (JetBrains Compose):
- Dung lượng tệp & quota (`21,4 GB / 50,0 GB`, `1.180 / 4.096 MB`)
- Chỉ số giám sát SSE 2 giây/lần (`58°C`, `14,2%`, `42,8 MB/s`)
- Thời gian & tiến trình upload (`02:14 còn lại · 68%`)

### 3.3 Thang đo Kiểu chữ (Material 3 Type Scale)
| Vai trò | Cỡ chữ / Line-height | Weight | Ứng dụng điển hình |
|---|---|---|---|
| **Headline Medium** | `24px / 32px` | `600` | Tiêu đề trang Setup Admin, Đăng nhập, Trang chia sẻ công khai |
| **Title Large** | `20px / 28px` | `500` | Tên thư mục hiện tại, tiêu đề Dashboard Hệ thống, TopAppBar Android |
| **Title Medium** | `16px / 24px` | `500` | Tên thẻ thiết bị, tiêu đề card giám sát, tên file trong Modal Preview |
| **Body Medium** | `14px / 20px` | `400` | Tên file trong Grid/List, nhãn Sidebar, nội dung hộp thoại |
| **Body Small** | `12px / 16px` | `400` | Kích thước tệp, ngày sửa đổi, phụ đề trạng thái kết nối |
| **Label Large** | `14px / 20px` | `500` | Nút hành động chính (`+ Mới`, `Tải lên`, `Lưu ngưỡng`) |
| **Label Small** | `11px / 16px` | `500` | Badge trạng thái (`PASSED`, `AC`, `LAN`), nhãn Bottom Navigation Android |

---

## 4. Hệ thống Màu sắc Thống nhất (Light & Dark Mode)

Ngôn ngữ màu sắc kế thừa bảng màu **Google Drive Material 3** làm nền tảng trung tính và kết hợp điểm nhấn **Rust Copper** cho các thành phần bản sắc RustDrive (thông số phần cứng, tiến trình upload, nút khởi tạo thiết bị, phần `"Rust"` trong logo).

### 4.1 Bảng Token Màu Light Mode
| Nhóm | Token logic | Mã Hex | Vai trò |
|---|---|---|---|
| **Primary** | `primary` | `#1A73E8` | Nút chính, liên kết lớn, thanh tiến trình, đường biểu đồ chính |
| **Primary Text** | `primary-text` | `#1557B0` | Chữ liên kết nhỏ trên nền `#F8FAFD` / `#F0F4F9` và trạng thái hover |
| **On Primary** | `on-primary` | `#FFFFFF` | Chữ/icon trên nền `#1A73E8` |
| **Primary Container** | `primary-container` | `#D3E3FD` | Nền pill mục đang chọn trên Sidebar/BottomBar, nút `+ Mới` (tonal) |
| **On Primary Container** | `on-primary-container` | `#041E49` | Chữ/icon trên nền `#D3E3FD` |
| **Surface Base** | `surface` | `#FFFFFF` | Vùng làm việc chính (danh sách tệp, modal, card nổi) |
| **Surface Shell** | `surface-container-low` | `#F8FAFD` | Nền tổng thể App Shell (vùng bên ngoài workspace kiểu Drive) |
| **Surface Container** | `surface-container` | `#F0F4F9` | Thanh tìm kiếm, card phụ, vùng chứa nhóm thông số |
| **Text Primary** | `on-surface` | `#1F1F1F` | Tiêu đề, tên tệp, giá trị thông số chính |
| **Text Secondary** | `on-surface-variant` | `#444746` | Metadata tệp, mô tả phụ, icon điều hướng chưa chọn |
| **Rust Copper** | `accent-rust` | `#C85A32` | Logo gear, tiêu đề lớn, progress bar nhiệt/upload, viền focus phụ |
| **Rust Copper Text** | `accent-rust-text` | `#A3421E` | Chữ nhỏ / badge nhấn Rust trên nền sáng (đạt AA ≥ 4.5:1) |
| **Rust Container** | `accent-rust-container` | `#FCEEE8` | Nền badge nhấn Rust (như badge cảnh báo nhiệt trung tính/phiên bản) |
| **On Rust Container** | `on-accent-rust-container` | `#8C3616` | Chữ trên nền `#FCEEE8` |
| **Outline** | `outline` | `#747775` | Viền ô nhập liệu, checkbox, radio (đạt ≥ 3.0:1 non-text) |
| **Outline Variant** | `outline-variant` | `#C4C7C5` | Đường kẻ chia hairline trang trí (`1px`), không dùng cho control tương tác |

### 4.2 Bảng Token Màu Dark Mode
| Nhóm | Token logic | Mã Hex | Vai trò |
|---|---|---|---|
| **Primary** | `primary` | `#8AB4F8` | Nút chính, liên kết, icon kích hoạt, đường biểu đồ chính |
| **On Primary** | `on-primary` | `#062E6F` | Chữ/icon trên nền `#8AB4F8` |
| **Primary Container** | `primary-container` | `#0842A0` | Nền pill mục đang chọn trên Sidebar/BottomBar |
| **On Primary Container** | `on-primary-container` | `#D3E3FD` | Chữ/icon trên nền `#0842A0` |
| **Surface Base** | `surface` | `#131314` | Nền tối chuẩn OLED-friendly của App Shell |
| **Surface Elevated 1** | `surface-container-low` | `#1E1F20` | Vùng chứa nội dung tệp, card Dashboard Hệ thống |
| **Surface Elevated 2** | `surface-container` | `#282A2C` | Thanh tìm kiếm, menu ngữ cảnh, modal, bottom sheet |
| **Text Primary** | `on-surface` | `#E3E3E3` | Tiêu đề, tên tệp, giá trị thông số chính |
| **Text Secondary** | `on-surface-variant` | `#C4C7C5` | Metadata tệp, nhãn phụ, icon chưa chọn |
| **Rust Copper** | `accent-rust` | `#F29B79` | Chữ nhấn, icon gear, đường biểu đồ phụ, giá trị đồng bộ |
| **On Rust** | `on-accent-rust` | `#4A1806` | Chữ/icon trên nền `#F29B79` |
| **Rust Container** | `accent-rust-container` | `#5C2410` | Nền badge nhấn Rust |
| **On Rust Container** | `on-accent-rust-container` | `#FFDBCD` | Chữ trên nền `#5C2410` |
| **Outline** | `outline` | `#8E918F` | Viền ô nhập liệu, checkbox (đạt ≥ 3.0:1 non-text) |
| **Outline Variant** | `outline-variant` | `#444746` | Đường kẻ phân tách trang trí (`1px`) |

### 4.3 Màu Trạng thái Hệ thống (Status Colors — OK / Warn / Danger)
Áp dụng nhất quán cho chỉ báo nhiệt độ header (`🌡 58°`), tình trạng SMART (`PASSED`/`FAILED`), dung lượng SSD/HDD, RAM, pin/AC, và trạng thái kết nối (`LAN` / `Tailscale` / `Quick Tunnel`).

| Trạng thái | Light Text/Icon | Light Container + Text | Dark Text/Icon | Dark Container + Text | Ngưỡng áp dụng mẫu |
|---|---|---|---|---|---|
| **OK (An toàn)** | `#137333` | Nền `#E6F4EA` · Chữ `#137333` | `#81C995` | Nền `#0F5223` · Chữ `#C4EED0` | CPU `< 70°C`, HDD `< 45°C`, RAM `< 75%`, SMART `PASSED`, AC online |
| **Warn (Cận ngưỡng)** | `#B06000` | Nền `#FEF7E0` · Chữ `#8A4B00` | `#FDD663` | Nền `#4D3500` · Chữ `#FEEFC3` | CPU `70–85°C`, HDD `45–50°C`, Disk/RAM `75–90%`, đang chạy pin `20–99%` |
| **Danger (Vượt ngưỡng)** | `#C5221F` | Nền `#FCE8E6` · Chữ `#B31412` | `#F28B82` | Nền `#601410` · Chữ `#F9DEDC` | CPU `> 85°C`, HDD `> 50°C`, SSD `> 65°C`, SMART `FAILED`, Pin `< 20%`, Tunnel/TS down |

---

## 5. Kiểm chứng Độ Tương phản WCAG 2.1 AA

Chuẩn bắt buộc theo `REQ-NFR-007`:
- **Văn bản thường (Normal text < 18pt / < 14pt bold)**: Tỷ lệ tương phản tối thiểu **4.5:1**.
- **Văn bản lớn (≥ 18pt hoặc ≥ 14pt bold) & Thành phần UI/Icon/Viền control (WCAG 1.4.11)**: Tỷ lệ tương phản tối thiểu **3.0:1**.

### 5.1 Bảng kiểm chứng Light Mode
| Cặp màu (Foreground trên Background) | Foreground | Background | Tỷ lệ thực tế | Chuẩn đạt | Ghi chú sử dụng |
|---|---|---|---|---|---|
| Văn bản chính trên nền Workspace | `#1F1F1F` | `#FFFFFF` | **16.48 : 1** | AA / AAA | Tên file, tiêu đề, số liệu |
| Văn bản chính trên nền Shell | `#1F1F1F` | `#F8FAFD` | **15.76 : 1** | AA / AAA | Sidebar, Header |
| Văn bản chính trên nền Container | `#1F1F1F` | `#F0F4F9` | **14.92 : 1** | AA / AAA | Search bar, card phụ |
| Văn bản phụ trên nền Workspace | `#444746` | `#FFFFFF` | **9.39 : 1** | AA / AAA | Kích thước file, timestamp |
| Văn bản phụ trên nền Shell | `#444746` | `#F8FAFD` | **8.98 : 1** | AA / AAA | Nhãn điều hướng chưa chọn |
| Văn bản phụ trên nền Container | `#444746` | `#F0F4F9` | **8.51 : 1** | AA / AAA | Placeholder search, chú thích |
| Primary Blue trên nền trắng | `#1A73E8` | `#FFFFFF` | **4.51 : 1** | **AA (Normal + UI)** | Liên kết, nút outline, icon active |
| Chữ trắng trên nút Primary Blue | `#FFFFFF` | `#1A73E8` | **4.51 : 1** | **AA (Normal + UI)** | Nút CTA chính (`Đăng nhập`, `Lưu`) |
| Primary Text Variant trên `#F0F4F9` | `#1557B0` | `#F0F4F9` | **6.29 : 1** | **AA (Normal)** | Link nhỏ trên nền container `#F0F4F9` |
| On-Primary Container trên Container | `#041E49` | `#D3E3FD` | **12.57 : 1** | AA / AAA | Sidebar active pill, nút `+ Mới` |
| Rust Copper trên nền trắng | `#C85A32` | `#FFFFFF` | **4.23 : 1** | **AA (Large + UI)** | Logo mark, icon, progress bar, tiêu đề ≥ 18pt |
| Rust Copper Text trên nền trắng | `#A3421E` | `#FFFFFF` | **6.26 : 1** | **AA (Normal)** | Chữ body/nhãn nhỏ màu Rust |
| Rust Copper Text trên `#F0F4F9` | `#A3421E` | `#F0F4F9` | **5.67 : 1** | **AA (Normal)** | Chữ nhỏ màu Rust trong card phụ |
| On-Rust Container trên `#FCEEE8` | `#8C3616` | `#FCEEE8` | **6.98 : 1** | **AA (Normal)** | Badge phiên bản / nhãn Rust |
| Trạng thái OK trên nền trắng | `#137333` | `#FFFFFF` | **5.95 : 1** | **AA (Normal)** | Chữ/icon `PASSED`, `Online` |
| Trạng thái OK trong badge | `#137333` | `#E6F4EA` | **5.24 : 1** | **AA (Normal)** | Chip trạng thái an toàn |
| Trạng thái Warn trên nền trắng | `#B06000` | `#FFFFFF` | **4.65 : 1** | **AA (Normal)** | Chữ/icon cảnh báo cận ngưỡng |
| Trạng thái Warn trong badge | `#8A4B00` | `#FEF7E0` | **6.35 : 1** | **AA (Normal)** | Chip cảnh báo vàng |
| Trạng thái Danger trên nền trắng | `#C5221F` | `#FFFFFF` | **5.80 : 1** | **AA (Normal)** | Chữ/icon lỗi, vượt ngưỡng nhiệt |
| Trạng thái Danger trong badge | `#B31412` | `#FCE8E6` | **5.89 : 1** | **AA (Normal)** | Chip cảnh báo đỏ |
| Viền control tương tác (`outline`) | `#747775` | `#FFFFFF` | **4.53 : 1** | **AA (UI + Normal)** | Viền Input, Checkbox, Switch off |

> [!IMPORTANT]
> **Quy tắc kiểm soát tương phản Light Mode**:
> 1. `#1A73E8` trên `#F8FAFD` đạt `4.31:1` và trên `#F0F4F9` đạt `4.08:1` — đạt chuẩn UI/Large text (`≥ 3.0:1`), nhưng **không dùng làm chữ nhỏ `< 14pt`** trên nền `#F8FAFD` hoặc `#F0F4F9`; hãy dùng token `primary-text` (`#1557B0`, đạt `6.29:1`).
> 2. `#C85A32` (Rust Copper) đạt `4.23:1` trên `#FFFFFF` — dùng cho **icon, đồ họa, thanh tiến trình và tiêu đề lớn**, còn chữ thường nhỏ phải dùng `#A3421E` (`6.26:1`) hoặc đặt trong badge `#FCEEE8` / `#8C3616` (`6.98:1`).
> 3. `outline-variant` (`#C4C7C5`, `1.70:1`) chỉ dùng làm đường kẻ phân tách trang trí; mọi viền ô nhập liệu/nút bấm bắt buộc dùng `outline` (`#747775`, `4.53:1`).

### 5.2 Bảng kiểm chứng Dark Mode
| Cặp màu (Foreground trên Background) | Foreground | Background | Tỷ lệ thực tế | Chuẩn đạt | Ghi chú sử dụng |
|---|---|---|---|---|---|
| Văn bản chính trên nền `#131314` | `#E3E3E3` | `#131314` | **14.47 : 1** | AA / AAA | Shell, header |
| Văn bản chính trên nền `#1E1F20` | `#E3E3E3` | `#1E1F20` | **12.86 : 1** | AA / AAA | Workspace, card giám sát |
| Văn bản chính trên nền `#282A2C` | `#E3E3E3` | `#282A2C` | **11.22 : 1** | AA / AAA | Modal, search bar, bottom sheet |
| Văn bản phụ trên nền `#131314` | `#C4C7C5` | `#131314` | **10.90 : 1** | AA / AAA | Nhãn sidebar, mô tả phụ |
| Văn bản phụ trên nền `#1E1F20` | `#C4C7C5` | `#1E1F20` | **9.69 : 1** | AA / AAA | Metadata tệp, trục biểu đồ |
| Văn bản phụ trên nền `#282A2C` | `#C4C7C5` | `#282A2C` | **8.45 : 1** | AA / AAA | Phụ đề trong menu/dialog |
| Primary `#8AB4F8` trên `#131314` | `#8AB4F8` | `#131314` | **8.81 : 1** | AA / AAA | Link, icon active trên Shell |
| Primary `#8AB4F8` trên `#1E1F20` | `#8AB4F8` | `#1E1F20` | **7.83 : 1** | AA / AAA | Link, giá trị nổi bật trong card |
| Primary `#8AB4F8` trên `#282A2C` | `#8AB4F8` | `#282A2C` | **6.84 : 1** | **AA (Normal)** | Nút text trong dialog/menu |
| On-Primary trên Primary `#8AB4F8` | `#062E6F` | `#8AB4F8` | **6.12 : 1** | **AA (Normal)** | Nút CTA đặc nền xanh sáng |
| On-Primary Container trên `#0842A0` | `#D3E3FD` | `#0842A0` | **7.04 : 1** | **AA (Normal)** | Sidebar active pill, nút `+ Mới` |
| Rust Copper `#F29B79` trên `#131314` | `#F29B79` | `#131314` | **8.61 : 1** | AA / AAA | Wordmark `"Rust"`, điểm nhấn |
| Rust Copper `#F29B79` trên `#1E1F20` | `#F29B79` | `#1E1F20` | **7.66 : 1** | AA / AAA | Chỉ số/progress nhấn Rust |
| On-Rust Container trên `#5C2410` | `#FFDBCD` | `#5C2410` | **9.49 : 1** | AA / AAA | Badge nhấn Rust trong Dark Mode |
| Trạng thái OK trên `#1E1F20` | `#81C995` | `#1E1F20` | **8.43 : 1** | AA / AAA | `PASSED`, `Online` |
| Trạng thái OK trong badge tối | `#C4EED0` | `#0F5223` | **7.32 : 1** | AA / AAA | Chip trạng thái an toàn |
| Trạng thái Warn trên `#1E1F20` | `#FDD663` | `#1E1F20` | **11.77 : 1** | AA / AAA | Chữ/icon cận ngưỡng |
| Trạng thái Warn trong badge tối | `#FEEFC3` | `#4D3500` | **10.06 : 1** | AA / AAA | Chip cảnh báo vàng |
| Trạng thái Danger trên `#1E1F20` | `#F28B82` | `#1E1F20` | **6.91 : 1** | **AA (Normal)** | Chữ/icon vượt ngưỡng |
| Trạng thái Danger trong badge tối | `#F9DEDC` | `#601410` | **10.29 : 1** | AA / AAA | Chip cảnh báo đỏ |
| Viền control tương tác (`outline`) | `#8E918F` | `#131314` | **5.83 : 1** | **AA (UI + Normal)** | Viền Input, Checkbox, Switch off |

---

## 6. Nguyên tắc Tương tác & Trạng thái Chung

- **Focus Ring (A11y Bàn phím)**: Mọi thành phần tương tác hiển thị vòng focus `2px solid` màu `primary` (`#1A73E8` Light / `#8AB4F8` Dark) với `outline-offset: 2px`.
- **Mục tiêu chạm (Touch Target)**: Tối thiểu `48×48 dp` trên Android và `40×40 px` (desktop) / `44×44 px` (mobile web) trên Web.
- **Tối ưu phần cứng cũ & tiết kiệm tài nguyên**: Không dùng hiệu ứng `backdrop-filter: blur()` nặng trên danh sách cuộn 50.000 mục; dùng chuyển màu bề mặt phẳng Material 3 và virtual scroll mượt ở 60 fps.
- **Tách chunk biểu đồ**: Trên Web, thư viện biểu đồ **uPlot (~45 KB)** chỉ được tải khi người dùng mở màn hình **Dashboard Hệ thống**, giữ bundle JS chính `≤ 150 KB` gzip.
