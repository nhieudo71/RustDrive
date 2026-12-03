# Wireframe & Đặc tả Giao diện Web RustDrive (10 Màn hình)

> **Ngăn xếp UI**: Svelte 5 + Vite + TypeScript + Tailwind CSS + Material Symbols Outlined + uPlot (lazy chunk ~45 KB)  
> **Chuẩn thiết kế**: Material Design 3 phong cách Google Drive (chi tiết màu sắc & tương phản WCAG AA xem tại `brand-guide.md`)  
> **Ngân sách**: Bundle chính `≤ 150 KB` gzip · Lighthouse `≥ 90` · Hỗ trợ Light/Dark mode · Desktop + Mobile PWA  

---

## Quy ước Bố cục Tổng thể (App Shell Desktop `≥ 1024px`)

- **Top Header (`64px`)**: Logo `RustDrive` (`240px` vùng trái), thanh tìm kiếm bo tròn `max-w-720px` (`#F0F4F9` Light / `#282A2C` Dark), cụm phải gồm chỉ báo nhiệt độ CPU (`🌡 58°C`, chỉ hiện với `admin`), nút chuyển Light/Dark mode, và Avatar tài khoản.
- **Navigation Rail / Sidebar (`248px`)**: Nút `+ Mới` bo tròn (`16px` radius), danh sách điều hướng pill (`Drive của tôi`, `Gần đây`, `Có sao`, `Đã chia sẻ`, `Thùng rác`), nhóm `Quản trị` (`Hệ thống`, `Kết nối`, `Người dùng` — ẩn hoàn toàn với tài khoản `user`), và đồng hồ dung lượng cá nhân ở đáy.
- **Workspace chính**: Bo tròn góc trên trái (`16px` radius, nền `#FFFFFF` Light / `#1E1F20` Dark) nằm trên nền Shell `#F8FAFD` / `#131314`, hỗ trợ cuộn ảo (virtual scroll) cho thư mục `50.000` tệp.

---

## Màn hình 1: Setup Admin lần đầu (`/setup`)

Hiển thị duy nhất khi cơ sở dữ liệu SQLite trên SSD chưa có bản ghi nào trong bảng `USERS` (`REQ-FN-001`, `REQ-SEC-004`).

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────┐
│                                                      [ ☀/🌙 Chế độ Sáng/Tối ] │
│                                                                              │
│                   ┌──────────────────────────────────────┐                   │
│                   │         [Logo Mark RustDrive]        │                   │
│                   │        Thiết lập RustDrive NAS       │                   │
│                   │  Tạo tài khoản quản trị viên đầu tiên│                   │
│                   ├──────────────────────────────────────┤                   │
│                   │ Tên đăng nhập (Admin)                │                   │
│                   │ ┌──────────────────────────────────┐ │                   │
│                   │ │ admin                            │ │                   │
│                   │ └──────────────────────────────────┘ │                   │
│                   │ Mật khẩu (tối thiểu 10 ký tự)        │                   │
│                   │ ┌──────────────────────────────────┐ │                   │
│                   │ │ ••••••••••••••              [👁] │ │                   │
│                   │ └──────────────────────────────────┘ │                   │
│                   │ Độ mạnh: ▓▓▓▓▓░ Mạnh (Argon2id)      │                   │
│                   │ Xác nhận mật khẩu                    │                   │
│                   │ ┌──────────────────────────────────┐ │                   │
│                   │ │ ••••••••••••••              [👁] │ │                   │
│                   │ └──────────────────────────────────┘ │                   │
│                   │ ┌─ Phân tầng lưu trữ phát hiện ────┐ │                   │
│                   │ │ • SSD (/): DB SQLite, Cache, tmp │ │                   │
│                   │ │ • HDD (/mnt/data): 320 GB Blobs  │ │                   │
│                   │ └──────────────────────────────────┘ │                   │
│                   │                                      │                   │
│                   │ [     Khởi tạo hệ thống NAS      ]   │                   │
│                   └──────────────────────────────────────┘                   │
│              RustDrive v1.0 · Tối ưu cho phần cứng Intel x86_64              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái & Tương tác
- **Validation realtime**: Kiểm tra tên đăng nhập (`a-z0-9_-`, 3–32 ký tự), độ dài mật khẩu ≥ 10 ký tự, và khớp xác nhận mật khẩu trước khi mở nút `Khởi tạo hệ thống NAS`.
- **Trạng thái Loading**: Nút chuyển thành spinner + `"Đang băm khóa Argon2id..."` (tinh chỉnh memory cost phù hợp máy 4 GB RAM).
- **Trạng thái Lỗi / Đã thiết lập**: Nếu tab khác đã hoàn tất setup, server trả `409 Conflict` và UI tự chuyển hướng sang `/login` kèm toast thông báo.
- **Phím tắt & A11y**: `Enter` gửi form; `aria-live="polite"` đọc trạng thái độ mạnh mật khẩu.

---

## Màn hình 2: Đăng nhập (`/login`)

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────┐
│                                                      [ ☀/🌙 Chế độ Sáng/Tối ] │
│                                                                              │
│                   ┌──────────────────────────────────────┐                   │
│                   │        [Logo Ngang RustDrive]        │                   │
│                   │      Đăng nhập vào kho lưu trữ       │                   │
│                   ├──────────────────────────────────────┤                   │
│                   │ ⚠ Quá nhiều lần thử sai. Vui lòng    │  <-- (Hiện khi    │
│                   │   chờ 42 giây trước khi thử lại.     │       HTTP 429)   │
│                   ├──────────────────────────────────────┤                   │
│                   │ Tên đăng nhập                        │                   │
│                   │ ┌──────────────────────────────────┐ │                   │
│                   │ │ minhquan                         │ │                   │
│                   │ └──────────────────────────────────┘ │                   │
│                   │ Mật khẩu                             │                   │
│                   │ ┌──────────────────────────────────┐ │                   │
│                   │ │ ••••••••••••                [👁] │ │                   │
│                   │ └──────────────────────────────────┘ │                   │
│                   │ [✓] Duy trì đăng nhập (30 ngày)      │                   │
│                   │                                      │                   │
│                   │ [           Đăng nhập            ]   │                   │
│                   ├──────────────────────────────────────┤                   │
│                   │ Kết nối qua: Tailscale · Quick Tunnel│                   │
│                   └──────────────────────────────────────┘                   │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái & Tương tác
- **Sai thông tin (`401`)**: Hiển thị thông báo chung `"Tên đăng nhập hoặc mật khẩu không đúng"` (không tiết lộ tài khoản tồn tại hay không), focus lại ô mật khẩu.
- **Rate-limit (`429`)**: Khóa nút đăng nhập và đếm ngược số giây còn lại (`tabular-nums`).
- **Session cookie**: Đặt `HttpOnly`, `SameSite=Lax`, chuyển hướng về URL đích trước khi đăng nhập (mặc định `/drive`).

---

## Màn hình 3: Drive chính (`/drive` và `/drive/folder/{id}`)

Màn hình trung tâm theo phong cách Google Drive (`REQ-FN-002`, `REQ-FN-003`, `REQ-FN-004`, `REQ-FN-006`).

### Wireframe ASCII (Desktop + Multi-select + Context Menu + Floating Upload Panel)
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│ [Logo RustDrive]    [ 🔍 Tìm trong Drive... (Ctrl+K)        ⛭ ]   🌡 58°C   ☀/🌙   (MQ) │
├──────────────────┬───────────────────────────────────────────────────────────────────────┤
│ ┌──────────────┐ │ Drive của tôi  ›  Ảnh gia đình  ›  Đà Lạt 2026        [▦|☰] [↓ Tên] ⓘ│
│ │   +  Mới     │ ├───────────────────────────────────────────────────────────────────────┤
│ └──────────────┘ │ (Thanh ngữ cảnh khi chọn ≥ 1 mục — ẩn khi chưa chọn)                  │
│  [🏠 Drive]      │ [✕] Đã chọn 3 mục  |  [⬇ Tải ZIP] [↪ Di chuyển] [⭐ Sao] [🗑 Xóa]     │
│   🕘 Gần đây     │ ───────────────────────────────────────────────────────────────────── │
│   ⭐ Có sao      │ THƯ MỤC (4)                                                           │
│   🔗 Đã chia sẻ  │ ┌───────────────────┐ ┌───────────────────┐ ┌───────────────────┐     │
│   🗑 Thùng rác   │ │ 📁 Ảnh gốc RAW  ⋮ │ │ 📁 Video 4K     ⋮ │ │ 📁 Vé & Hóa đơn ⋮ │     │
│ ──────────────── │ └───────────────────┘ └───────────────────┘ └───────────────────┘     │
│  Quản trị        │                                                                       │
│   📊 Hệ thống    │ TỆP (128 · cuộn ảo)                                                   │
│   🌐 Kết nối     │ ┌───────────────────┐ ┌───────────────────┐ ┌───────────────────┐     │
│   👥 Người dùng  │ │ [✓] ┌───────────┐ │ │     ┌───────────┐ │ │     ┌───────────┐ │     │
│                  │ │     │ Thumb WebP│ │ │     │ Thumb WebP│ │ │     │  [PDF]    │ │     │
│                  │ │     └───────────┘ │ │     └───────────┘ │ │     └───────────┘ │     │
│                  │ │ 🖼 Hồ Xuân Hương  │ │ │ 🎬 Flycam.mp4   │ │ │ 📄 Lịch trình.pdf │     │
│                  │ │ 4,2 MB · 01/12  ⋮ │ │ │ 842 MB · 01/12⋮ │ │ │ 1,8 MB · 30/11  ⋮ │     │
│                  │ └───────────────────┘ └───────────────────┘ └───────────────────┘     │
│                  │                               ┌─ Menu ngữ cảnh (chuột phải) ─┐        │
│                  │                               │ 👁 Xem trước (Space)         │        │
│                  │                               │ ⬇ Tải xuống                  │        │
│                  │                               │ 🔗 Chia sẻ liên kết          │        │
│                  │                               │ ⭐ Gắn / Bỏ sao (S)          │        │
│                  │                               │ ✏ Đổi tên (F2)               │        │
│                  │                               │ ↪ Di chuyển tới...           │        │
│                  │                               │ ───────────────              │        │
│                  │                               │ 🗑 Chuyển vào thùng rác (Del)│        │
│                  │                               └──────────────────────────────┘        │
│ ──────────────── │                                  ┌─ Đang tải lên (2) ────── [─] [✕] ─┐│
│  Bộ nhớ cá nhân  │                                  │ • Backup_Video.mkv (chunk 50 MB)  ││
│  ▓▓▓▓▓▓░░░░░     │                                  │   ▓▓▓▓▓▓▓░░░ 68% · 1,36/2,00 GB   ││
│  21,4 / 50,0 GB  │                                  │   18,4 MB/s · còn 35s   [⏸] [✕]  ││
│  (42,8% đã dùng) │                                  │ • Báo_cáo_tháng_12.pdf            ││
│                  │                                  │   ✅ Hoàn tất · 4,1 MB            ││
└──────────────────┴──────────────────────────────────┴───────────────────────────────────┴┘
                                      [ ✅ Đã chuyển 1 mục vào Thùng rác  [ Hoàn tác ]  ✕ ]
```

### Chế độ Danh sách (List View) & Panel Chi tiết (`ⓘ`)
- **List View**: Hiển thị dạng bảng với cột `[Checkbox] Tên`, `Sửa đổi lần cuối`, `Kích thước (tabular-nums)`, `Thao tác (⋮)`, chiều cao hàng cố định `48px` cho virtual scroll `50.000` node.
- **Panel Chi tiết (`ⓘ`, rộng `300px` bên phải khi bật)**: Thumbnail lớn, đường dẫn đầy đủ, loại MIME, kích thước byte chính xác, ngày tạo/sửa, mã SHA-256 rút gọn (có nút copy), trạng thái chia sẻ.

### Trạng thái & Phím tắt
- **Drag-and-drop Overlay**: Kéo tệp từ máy tính vào vùng workspace hiện lớp phủ viền nét đứt màu `#1A73E8` (Light) / `#8AB4F8` (Dark): `"Thả tệp để tải lên thư mục 'Đà Lạt 2026' (hỗ trợ resume tus)"`.
- **Trạng thái Rỗng / Vượt Quota**: Thư mục trống hiện minh họa tối giản + nút `[ Tải tệp lên ]`. Khi `used_bytes >= quota_bytes`, server trả `507` và panel upload hiện badge đỏ `"Hết dung lượng lưu trữ"` kèm nút `[ Dọn thùng rác ]`.
- **Nút `+ Mới`**: Menu thả xuống gồm `Thư mục mới`, `Tải tệp lên`, `Tải thư mục lên`.
- **Phím tắt**: `Ctrl/Cmd + K` (Tìm kiếm), `Space` (Xem trước), `F2` (Đổi tên), `Delete` (Xóa vào thùng rác), `Ctrl/Cmd + A` (Chọn tất cả đã tải), `Shift + Click` (Chọn dải), `Esc` (Bỏ chọn / đóng menu).

---

## Màn hình 4: Trình xem trước Đa định dạng (Preview Modal)

Modal toàn màn hình (`z-50`, nền tối `rgba(19, 19, 20, 0.92)` giữ độ tương phản cao cho media theo `REQ-FN-009`).

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│ [← Đóng (Esc)]   🎬 Flycam_Ho_Xuan_Huong.mp4 (842 MB)      [⭐] [🔗 Chia sẻ] [⬇ Tải] [ⓘ] │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│    ┌───┐                                                                        ┌───┐    │
│    │ ‹ │   ┌────────────────────────────────────────────────────────────────┐   │ › │    │
│    └───┘   │                                                                │   └───┘    │
│            │                 [ Khung phát Media / Nội dung ]                │            │
│            │                                                                │            │
│            │   • Ảnh: Zoom (+/- / cuộn), Kéo pan, Đặt lại 100%, Xoay        │            │
│            │   • Video (HTTP Range 206): Tua mượt, tốc độ 1x/1.5x/2x, PiP   │            │
│            │   • Audio: Bìa đĩa tối giản, sóng âm/thanh tua, âm lượng       │            │
│            │   • PDF: Nhúng iframe/PDF viewer gốc trình duyệt + số trang    │            │
│            │   • Code/Text: Monospace, đánh số dòng, [📋 Sao chép nội dung] │            │
│            └────────────────────────────────────────────────────────────────┘            │
│                                                                                          │
│            ▶ ━━━━●───────────────────────────────  01:14 / 04:32    🔊 ━━━●  [⛶]        │
│                                                                                          │
│                                      Tệp 12 / 128                                        │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái & Tương tác
- **Chuyển tệp nhanh**: Phím `←` / `→` hoặc nút nổi hai bên; tải trước (prefetch) metadata tệp kế tiếp mà không nạp trước toàn bộ video vào RAM.
- **Định dạng không hỗ trợ xem trực tiếp** (ví dụ `.zip`, `.iso`, `.exe`): Hiện card trung tâm với icon loại tệp, kích thước, mã SHA-256 và nút `[ ⬇ Tải xuống tệp (1,4 GB) ]`.
- **Lỗi mạng / Range**: Hiển thị thông báo thân thiện + nút `[ Thử phát lại ]`.

---

## Màn hình 5: Hộp thoại Chia sẻ & Trang Chia sẻ Công khai (`/s/{token}`)

Bao gồm **Hộp thoại tạo/quản lý link** trong Drive và **Trang công khai** không cần đăng nhập (`REQ-FN-011`).

### Wireframe ASCII (5A: Hộp thoại Chia sẻ)
```text
┌────────────────────────────────────────────────────────┐
│ 🔗 Chia sẻ "Lịch trình Đà Lạt.pdf"                 [✕] │
├────────────────────────────────────────────────────────┤
│ Trạng thái: [● Bật chia sẻ công khai]                  │
│                                                        │
│ Liên kết chia sẻ                                       │
│ ┌────────────────────────────────────┬───────────────┐ │
│ │ https://nas.tailnet.ts.net/s/k9x2P │ [📋 Sao chép] │ │
│ └────────────────────────────────────┴───────────────┘ │
│                                                        │
│ Tùy chọn bảo vệ                                        │
│ [✓] Đặt mật khẩu truy cập                              │
│ ┌────────────────────────────────────────────────────┐ │
│ │ Nhập mật khẩu mới (để trống nếu giữ nguyên)        │ │
│ └────────────────────────────────────────────────────┘ │
│ [✓] Ngày hết hạn                                       │
│ ┌──────────────────────────┐  (Còn 6 ngày · 09/12/2026)│
│ │ 2026-12-09   23:59       │                           │
│ └──────────────────────────┘                           │
├────────────────────────────────────────────────────────┤
│ [ Thu hồi liên kết ]             [ Hủy ]  [ Lưu cài đặt]│
└────────────────────────────────────────────────────────┘
```

### Wireframe ASCII (5B: Trang Chia sẻ Công khai `/s/{token}`)
```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ [Logo Ngang RustDrive]      Chia sẻ công khai · Không cần đăng nhập    ☀/🌙  │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│     ┌──────────────────────────────────────────────────────────────────┐     │
│     │ 📄 Lịch trình Đà Lạt.pdf · 1,8 MB · Hết hạn: 09/12/2026          │     │
│     │                                            [ ⬇ Tải xuống tệp ]   │     │
│     ├──────────────────────────────────────────────────────────────────┤     │
│     │  (Trạng thái 1: Nếu có mật khẩu — Khóa nội dung)                 │     │
│     │     🔒 Liên kết này được bảo vệ bằng mật khẩu                    │     │
│     │     ┌─────────────────────────┐  [ Mở khóa ]                     │     │
│     │     │ Nhập mật khẩu...        │                                  │     │
│     │     └─────────────────────────┘                                  │     │
│     │                                                                  │     │
│     │  (Trạng thái 2: Đã mở khóa / Không mật khẩu — Xem trước & Tải)   │     │
│     │     [ Khung xem trước ảnh / PDF / video / text ]                 │     │
│     │                                                                  │     │
│     │  (Trạng thái 3: Hết hạn 410 / Không tồn tại 404)                 │     │
│     │     ⏳ Liên kết chia sẻ đã hết hạn hoặc bị chủ sở hữu thu hồi.   │     │
│     └──────────────────────────────────────────────────────────────────┘     │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái & Bảo mật
- **Rate-limit mật khẩu link**: Nhập sai mật khẩu quá giới hạn trả `429`, UI khóa tạm nút `Mở khóa` kèm đếm ngược.
- **Tối giản thông tin**: Trang `/s/{token}` không lộ danh sách thư mục cha, thông tin user hay chỉ số hệ thống server.

---

## Màn hình 6: Tìm kiếm FTS5, Gần đây & Có sao (`/search`, `/recent`, `/starred`)

Dùng chung App Shell với Màn hình 3, tối ưu tốc độ phản hồi `< 100 ms` trên SSD thông qua SQLite FTS5 (`REQ-FN-010`).

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│ [Logo RustDrive]    [ 🔍 báo cáo tài chính              ✕ ]   🌡 58°C   ☀/🌙   (MQ)     │
├──────────────────┬───────────────────────────────────────────────────────────────────────┤
│  ...Sidebar...   │ Kết quả tìm kiếm cho "báo cáo tài chính" (14 kết quả · 12 ms)  [▦|☰]  │
│  (Active theo    ├───────────────────────────────────────────────────────────────────────┤
│   route hiện tại)│ Bộ lọc: [● Tất cả] [📁 Thư mục] [🖼 Ảnh] [🎬 Video] [📄 Tài liệu]     │
│                  │ ───────────────────────────────────────────────────────────────────── │
│                  │ Tên tệp                  │ Vị trí               │ Sửa đổi  │ Kích thước│
│                  │ 📄 Báo_cáo_tài_chính.xlsx │ Drive › Công việc    │ Hôm nay  │   2,4 MB │
│                  │ 📄 Báo cáo tài chính Q3  │ Drive › Lưu trữ 2025 │ 14/11    │   5,1 MB │
│                  │ 📁 Hồ sơ tài chính       │ Drive của tôi        │ 02/10    │        — │
└──────────────────┴───────────────────────────────────────────────────────────────────────┘
```

### Đặc tả 3 chế độ xem
- **`/search?q=...&kind=...`**: Hỗ trợ tìm tiếng Việt có dấu hoặc không dấu (FTS5 trigram/unicode61), highlight từ khóa khớp trong tên tệp, hiển thị breadcrumb rút gọn ở cột `Vị trí` để mở thẳng thư mục chứa tệp.
- **`/recent`**: Sắp xếp theo thời gian cập nhật gần nhất, gom nhóm trực quan theo mốc (`Hôm nay`, `Tuần này`, `Tháng này`).
- **`/starred`**: Lọc `starred = true` (loại trừ mục trong thùng rác), cho phép bấm ngôi sao để bỏ gắn sao tức thì kèm toast `Hoàn tác`.

---

## Màn hình 7: Thùng rác (`/trash`)

Quản lý xóa mềm (`trashed_at`), khôi phục và xóa vĩnh viễn giải phóng blob HDD (`REQ-FN-007`).

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│  ...Header & Sidebar ([🗑 Thùng rác] active)...                                          │
│                  ┌─────────────────────────────────────────────────────────────────────┐ │
│                  │ ℹ Các mục trong thùng rác sẽ tự động bị xóa vĩnh viễn sau 30 ngày   │ │
│                  │   để giải phóng dung lượng HDD.           [ 🗑 Dọn sạch thùng rác ] │ │
│                  └─────────────────────────────────────────────────────────────────────┘ │
│                  (Thanh hành động khi chọn: [↺ Khôi phục (2)] [✕ Xóa vĩnh viễn (2)])    │
│                  ─────────────────────────────────────────────────────────────────────── │
│                  [ ] Tên mục                   │ Vị trí gốc       │ Ngày xóa   │ Còn lại │
│                  [✓] 🎬 Clip_nháp_lỗi.mp4      │ Drive › Video    │ 28/11/2026 │ 25 ngày │
│                  [ ] 📁 Dự án cũ               │ Drive › Công việc│ 10/11/2026 │  7 ngày │
│                  ─────────────────────────────────────────────────────────────────────── │
│                  (Trạng thái rỗng: 🗑 Thùng rác trống — Không có mục nào chờ xóa)        │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái & Xác nhận
- **Xóa vĩnh viễn / Dọn sạch thùng rác**: Luôn mở AlertDialog xác nhận màu Danger (`#C5221F` / `#F28B82`), ghi rõ dung lượng sẽ được hoàn trả vào quota (`+1,8 GB sẽ được giải phóng`).
- **Khôi phục**: Nếu thư mục cha gốc đã bị xóa, khôi phục về `Drive của tôi` và thông báo rõ trên toast.

---

## Màn hình 8: Dashboard Hệ thống — Admin (`/admin/system`)

Chỉ tài khoản `admin` truy cập được (`REQ-SEC-005`). Tải lazy chunk **uPlot (~45 KB)**; nhận stream **SSE mỗi 2 giây** khi mở tab và tự trả chu kỳ lấy mẫu về 60 giây khi đóng tab (`REQ-MON-001`..`REQ-MON-007`).

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│  ...Sidebar ([📊 Hệ thống] active)...                                                    │
│  Dashboard Hệ thống · Intel Core i7-620M (2C/4T)     [● Live SSE 2s]  [⚙ Ngưỡng & ntfy]  │
│  ─────────────────────────────────────────────────────────────────────────────────────── │
│  ┌─ Nhiệt độ CPU ────┐ ┌─ Bộ nhớ RAM (4 GB) ┐ ┌─ Tải CPU ─────────┐ ┌─ Nguồn & Dịch vụ ─┐│
│  │ 🌡 58°C (An toàn) │ │ ◔ 1.180 / 4.096 MB │ │ ▁▂▃▂▁ 14,2%       │ │ 🔌 Nguồn AC       ││
│  │ Nhân 0: 57°C      │ │ Khả dụng: 2.916 MB │ │ Load: 0,42 / 0,38 │ │ 🔋 Pin: 100% (UPS)││
│  │ Nhân 1: 59°C      │ │ Page cache: 1,9 GB │ │ Xung: 2,67 GHz    │ │ ⏱ Uptime: 14n 06g ││
│  │ TjMax: 105°C      │ │ Swap: 0 / 2.048 MB │ │ RustDrive: 24 MB  │ │ ● rustdrive ● ts  ││
│  └───────────────────┘ └────────────────────┘ └───────────────────┘ └───────────────────┘│
│                                                                                          │
│  ┌─ Ổ đĩa & Sức khỏe SMART (/run/rustdrive/smart.json) ─────────────────────────────────┐│
│  │ • /          SSD 128 GB   ▓▓▓▓░░░░░░  38% (48,6 GB)  · 39°C · [✓ SMART PASSED] · 0 BB││
│  │ • /mnt/data  HDD 320 GB   ▓▓▓▓▓▓▓░░░  74% (236,8 GB) · 37°C · [✓ SMART PASSED] · 0 BB││
│  │   (Trạng thái spindown: HDD đang nghỉ | Hoặc đang hoạt động · 18.420 giờ chạy)       ││
│  └──────────────────────────────────────────────────────────────────────────────────────┘│
│                                                                                          │
│  ┌─ Lịch sử 24 giờ (uPlot lazy chunk) ────────────────── [ 1g ] [ 6g ] [● 24g] [ 7n] ───┐│
│  │ 100°C ┤ - - - - - - - - - - - - - - - - - - - - - - - - - - - - - (Ngưỡng CPU 85°C)  ││
│  │  60°C ┤      ╭──╮        ╭───╮                                                       ││
│  │  40°C ┼──────╯  ╰────────╯   ╰───────────────  ── Nhiệt CPU (°C)  ── RAM (%)         ││
│  │       00:00       06:00       12:00       18:00       Hiện tại                       ││
│  └──────────────────────────────────────────────────────────────────────────────────────┘│
│                                                                                          │
│  ┌─ Cấu hình Cảnh báo & Kênh ntfy (GET/PUT /system/alerts) ─────────────────────────────┐│
│  │ Kênh ntfy: [ https://ntfy.sh/rd-9f3a8c... ] [🔔 Gửi thử] · Cooldown: 30 phút         ││
│  │ • CPU > [85]°C (2 phút)  • HDD > [50]°C  • SSD > [65]°C  • RAM/Disk > [90]%          ││
│  │ • [✓] Báo mất nguồn AC & pin < [20]%     • [✓] Báo đổi URL Quick Tunnel              ││
│  │                                                             [ Lưu cấu hình ngưỡng ]  ││
│  └──────────────────────────────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái Biên Bắt buộc
- **VM / Không có cảm biến (`REQ-MON-002`)**: Khi `coretemp`, `BAT*` hoặc `smart.json` trả `null`, thẻ hiển thị giá trị `"N/A"` màu trung tính kèm chú thích nhỏ `"Không phát hiện cảm biến phần cứng"` — không báo đỏ giả và không lỗi layout.
- **Đứt kết nối SSE**: Pill trên đầu chuyển từ `[● Live SSE 2s]` sang `[◌ Đang kết nối lại...]` (Warn) và tự backoff kết nối lại.
- **Ngưỡng màu**: Chuyển màu tự động theo bảng trạng thái `OK` / `Warn` / `Danger` trong `brand-guide.md`.

---

## Màn hình 9: Trang Kết nối & Ghép Thiết bị (`/admin/connectivity`)

Quản lý lớp truy cập từ xa Tailscale, Cloudflare Quick Tunnel, tóm tắt SSH và ghép/thu hồi thiết bị Android (`REQ-FN-013`, `REQ-REM-001`..`005`, `REQ-SEC-006`).

### Wireframe ASCII
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│  ...Sidebar ([🌐 Kết nối] active)...                                                     │
│  Kết nối Từ xa & Thiết bị                                                                │
│  ─────────────────────────────────────────────────────────────────────────────────────── │
│  ┌─ 1. Tailscale (Đường chính cố định) ─────┐ ┌─ 2. Cloudflare Quick Tunnel ────────────┐│
│  │ Trạng thái: [● Đã kết nối · tailscale0]  │ │ Trạng thái: [● Đang chạy · cloudflared] ││
│  │ Địa chỉ HTTPS cố định:                   │ │ URL hiện tại (đổi khi reboot):          ││
│  │ `https://nas.tailnet.ts.net`      [📋]   │ │ `https://ocean-pine-92.trycloudflare.com`││
│  │ Dùng cho: Web, Android, SSH, Stream lớn  │ │ [📋 Sao chép] [↗ Mở] [🔔 Gửi lại ntfy]  ││
│  │ ℹ Tailscale Serve đang bật HTTPS nội bộ  │ │ ℹ Giới hạn Free 100 MB/req · tus ≤ 50 MB││
│  └──────────────────────────────────────────┘ └─────────────────────────────────────────┘│
│                                                                                          │
│  ┌─ 3. SSH Hardening (LAN + Tailscale) ─────────────────────────────────────────────────┐│
│  │ Trạng thái: [● key-only (ed25519)] · PasswordAuth: Tắt · RootLogin: Tắt · fail2ban: Bật│
│  │ LAN: `ssh user@nas`  [📋]    ·    Tailscale: `ssh user@nas-ts`  [📋]                 ││
│  └──────────────────────────────────────────────────────────────────────────────────────┘│
│                                                                                          │
│  ┌─ 4. Thiết bị Android đã ghép & Mã QR ghép mới ───────────────────────────────────────┐│
│  │ [ 📷 Hiện mã QR ghép điện thoại ]                                                    ││
│  │ (Khi bấm nút — mở Panel/Modal QR)                                                    ││
│  │ ┌─────────────┐  Mã ghép một lần · Hết hạn sau: 04:48 (5 phút)                       ││
│  │ │ ▄▄▄▄▄ ▄▄▄▄▄ │  Chứa: LAN URL, Tailscale URL, Quick Tunnel URL, Pair Token          ││
│  │ │ █   █ █   █ │  Mở app RustDrive Android → Quét mã QR này để kết nối 1 chạm.        ││
│  │ │ ▀▀▀▀▀ ▀▀▀▀▀ │                                                                      ││
│  │ └─────────────┘                                                                      ││
│  │                                                                                      ││
│  │ Thiết bị đã kết nối (2)                                                              ││
│  │ Tên thiết bị           │ Nền tảng   │ Lần cuối hoạt động   │ Đường dùng  │ Hành động ││
│  │ Pixel 7 Pro (Quân)     │ Android 14 │ 2 phút trước         │ Tailscale   │ [Thu hồi] ││
│  │ Galaxy Tab S8          │ Android 13 │ 3 ngày trước         │ LAN         │ [Thu hồi] ││
│  └──────────────────────────────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Trạng thái & Tương tác
- **Cập nhật Quick Tunnel Realtime**: Khi `cloudflared` khởi động lại tạo URL mới, trang tự cập nhật URL + QR trong `< 30 giây` (qua SSE hoặc poll) và hiển thị timestamp lần cập nhật gần nhất.
- **QR hết hạn / đã dùng**: Bộ đếm ngược `05:00` về `00:00` (hoặc ngay khi Android quét thành công) tự làm mờ QR và hiện nút `[ Tạo mã QR mới ]`.
- **Thu hồi thiết bị**: Bấm `[Thu hồi]` xác nhận tức thì, gọi `DELETE /devices/{id}` làm vô hiệu device token ngay lập tức (`401`).

---

## Màn hình 10: Quản trị Users/Quota (`/admin/users`) & Giao diện Mobile Responsive (`≤ 768px`)

### Wireframe ASCII (10A: Quản trị Users & Quota — Admin)
```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│  ...Sidebar ([👥 Người dùng] active)...                                                  │
│  Quản trị Người dùng & Hạn mức (Quota)                                [ + Tạo tài khoản ]│
│  ─────────────────────────────────────────────────────────────────────────────────────── │
│  Tên tài khoản  │ Vai trò │ Dung lượng đã dùng / Hạn mức      │ Trạng thái │ Hành động   │
│  admin (Bạn)    │ Admin   │ ▓▓▓▓▓░░░░░  21,4 / 50,0 GB (43%)  │ ● Hoạt động│ [Sửa quota] │
│  lananh         │ User    │ ▓▓▓▓▓▓▓▓▓░  46,2 / 50,0 GB (92%)  │ ● Hoạt động│ [Sửa] [Khóa]│
│  khach_gia_dinh │ User    │ ░░░░░░░░░░   0,0 / 10,0 GB (0%)   │ ○ Đã khóa  │ [Mở]  [Xóa] │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Wireframe ASCII (10B: Giao diện Mobile Web & Navigation Drawer `375×812`)
```text
┌─────────────────────────────┐      ┌────────────────────────┬────┐
│ ☰  🔍 Tìm trong Drive   🌡58│      │ [Logo Ngang RustDrive] │    │
├─────────────────────────────┤      ├────────────────────────┤    │
│ Drive của tôi › Ảnh      [▦]│      │  [🏠 Drive của tôi]    │    │
├─────────────────────────────┤      │   🕘 Gần đây           │    │
│ ┌──────────┐ ┌──────────┐   │      │   ⭐ Có sao            │    │
│ │ 📁 RAW ⋮ │ │ 📁 2026⋮ │   │      │   🔗 Đã chia sẻ        │    │
│ └──────────┘ └──────────┘   │      │   🗑 Thùng rác         │    │
│ ┌──────────┐ ┌──────────┐   │      │  ───────────────────── │    │
│ │ [Thumb]  │ │ [Thumb]  │   │      │   📊 Hệ thống          │    │
│ │ IMG_1.jpg│ │ IMG_2.jpg│   │      │   🌐 Kết nối           │    │
│ │ 3,4 MB ⋮ │ │ 2,8 MB ⋮ │   │      │   👥 Người dùng        │    │
│ └──────────┘ └──────────┘   │      │  ───────────────────── │    │
│                             │      │   Bộ nhớ: 21,4/50 GB   │    │
│                    ┌─────┐  │      │   ▓▓▓▓░░░░░░           │    │
│                    │  +  │  │      │   [ 🌙 Chế độ Tối ]    │    │
│                    └─────┘  │      └────────────────────────┴────┘
└─────────────────────────────┘      (Slide-out Drawer trên Mobile)
```

### Quy tắc Responsive & A11y (`REQ-FN-012`, `REQ-NFR-007`)
- **Breakpoint `< 768px` (Mobile)**: Sidebar chuyển thành Navigation Drawer mở qua nút `☰` (`44×44 px` touch target); nút `+ Mới` chuyển thành FAB góc dưới phải; lưới tệp chuyển về `2 cột`; menu ngữ cảnh chuyển thành **Bottom Sheet** trượt từ dưới lên; các card Dashboard Hệ thống và Trang Kết nối xếp 1 cột dọc.
- **Breakpoint `768px – 1023px` (Tablet)**: Navigation Rail thu gọn `72px` chỉ hiện icon (mở rộng khi hover/tap); lưới tệp `3 cột`.
- **PWA (`manifest.json`)**: Hỗ trợ cài đặt lên màn hình chính điện thoại/Windows với tên `RustDrive`, màu chủ đề `#1A73E8` (Light) / `#131314` (Dark).
