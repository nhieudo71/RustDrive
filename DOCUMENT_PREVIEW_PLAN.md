# 📄 Kế hoạch Nâng cấp RustDrive: Đọc PDF, DOCX, Excel, TXT & Mở file ZIP

> **Orchestrator**: AgentsOrchestrator (`/agency-agents-orchestrator`)  
> **Ngày lập**: 05/12/2026  
> **Phạm vi**: Backend Rust (`crates/server`), Web App (`web/`), Android App (`android/`)  
> **Trạng thái**: ✅ Hoàn tất Giai đoạn 1–5 (Local Build, Unit/Integration Tests & Security Audit PASS — chờ kiểm thử thực địa trên Ubuntu Server `192.168.1.20:8181` & thiết bị Android thật)

---

## 1. Phân tích hiện trạng

Qua kiểm tra mã nguồn hiện tại (`web/src/components/PreviewModal.svelte`, `web/src/lib/format.ts`, `android/feature-files/.../PreviewScreen.kt`, `crates/server/src/routes/nodes.rs`):

| Định dạng | Web (`PreviewModal.svelte`) | Android (`PreviewScreen.kt`) | Đánh giá & Điểm cần nâng cấp |
|---|---|---|---|
| **TXT / Code / Log** | ✅ Đã có (`fetchNodeTextPreview`) | ✅ Đã có (`isText`) | Cần nâng cấp: xử lý encoding UTF-8/UTF-16, giới hạn tải an toàn cho file log lớn (preview đầu tệp + tải full), tìm kiếm trong văn bản, đánh số dòng. |
| **PDF** | ⚠️ Dùng `<iframe>` / embed trình duyệt | ✅ Đã có (`PdfRenderer`) | Trình duyệt điện thoại thường không render PDF trong `<iframe>` mà bắt tải về → Web cần `pdfjs-dist` (lazy-load). Android cần thêm pinch-to-zoom, nhảy trang nhanh. |
| **DOCX (`.docx`)** | ❌ Chưa có (rơi vào `other`) | ❌ Chưa có | Cần đọc được văn bản có định dạng (tiêu đề, đoạn, in đậm/nghiêng, bảng, danh sách) trên cả Web & Android. |
| **Excel (`.xlsx`, `.xls`, `.csv`, `.ods`)** | ❌ Chưa có (trừ `.csv` xem dạng text thô) | ❌ Chưa có | Cần xem dạng bảng tính nhiều Sheet, cuộn ngang/dọc mượt, hỗ trợ cả `.xlsx` và `.xls` cũ. |
| **ZIP (`.zip`)** | ❌ Chưa có | ❌ Chưa có | Cần duyệt cây thư mục bên trong `.zip`, xem trước/tải từng tệp lẻ mà không phải tải cả file nén lớn, và hỗ trợ giải nén vào Drive. |

---

## 2. Kiến trúc kỹ thuật đề xuất (Nhẹ cho NAS, Mượt trên Mobile, An toàn)

Nguyên tắc thiết kế: **Không làm phình bundle Web chính (`≤ 150 KB` gzip) hay APK Android**, không tải toàn bộ file Excel/ZIP nặng hàng trăm MB qua mạng 4G/Tailscale chỉ để xem trước.

### 2.1 Backend Rust (`crates/server` & `crates/storage`)
1. **Excel / Spreadsheet API** (dùng crate `calamine` — thuần Rust, rất nhẹ, đọc được `.xlsx`, `.xls`, `.xlsm`, `.xlsb`, `.ods`):
   - `GET /api/v1/nodes/{id}/preview/sheets?sheet=0&offset=0&limit=200`
   - Trả về: danh sách tên các sheet, tổng số dòng/cột của sheet hiện tại, và tối đa `limit` dòng dữ liệu dạng JSON.
   - *Lợi ích*: Cả Web và Android dùng chung 1 API phân trang, mở file Excel vài chục MB tức thì trên điện thoại.
2. **ZIP Archive API** (dùng crate `zip` — streaming từ file trên `/mnt/data`):
   - `GET /api/v1/nodes/{id}/archive/list` → Liệt kê các entry trong `.zip` (`path`, `name`, `is_dir`, `size_bytes`, `compressed_bytes`, `modified_at`).
   - `GET /api/v1/nodes/{id}/archive/entry?path=...` → Stream 1 tệp bên trong `.zip` về client (hỗ trợ `inline` để xem trước ảnh/TXT/PDF bên trong ZIP hoặc `attachment` để tải riêng lẻ).
   - `POST /api/v1/nodes/{id}/archive/extract` → Giải nén toàn bộ (hoặc danh sách `paths` được chọn) vào một thư mục đích trên RustDrive, **kiểm tra quota người dùng trước và trong khi ghi**.
3. **Bảo mật bắt buộc ở Backend**:
   - Chống **Zip Slip / Path Traversal** (chuẩn hóa & chặn mọi entry chứa `..`, đường dẫn tuyệt đối, symlink).
   - Chống **Zip Bomb** (giới hạn số entry tối đa khi list/extract, kiểm tra tổng dung lượng giải nén thực tế + tỷ lệ nén bất thường, không giải nén vào RAM).
   - Không render raw HTML/XML từ file người dùng (tránh Stored XSS).

### 2.2 Web Frontend (`web/src/`)
1. **Cập nhật `getPreviewCategory` (`web/src/lib/format.ts`)**:
   - Thêm các category mới: `'docx'`, `'spreadsheet'`, `'archive'` (giữ nguyên `BLOCKED_ACTIVE_MIMES` chống XSS).
2. **Nâng cấp `PreviewModal.svelte` (ưu tiên Mobile-first)** với **dynamic `import()`** (chỉ tải thư viện khi người dùng thực sự mở loại file đó):
   - **PDF**: Dùng `pdfjs-dist` render từng trang ra `<canvas>` sắc nét trên mọi trình duyệt mobile/desktop, có nút phóng to/thu nhỏ, chuyển trang, tải file gốc.
   - **DOCX**: Dùng `mammoth` chuyển `.docx` sang HTML sạch + sanitize chặt chẽ (chỉ cho phép thẻ văn bản/bảng/ảnh an toàn, tắt script/event handler), hiển thị khung đọc tài liệu chuẩn A4/Mobile.
   - **Excel / CSV**: Giao diện bảng tính cuộn ngang/dọc, thanh chọn Sheet tab, phân trang "Tải thêm dòng", tìm nhanh trong sheet.
   - **TXT / Code / Log**: Thêm thanh tìm kiếm từ khóa, bật/tắt số dòng, hiển thị cảnh báo nếu file quá lớn (chỉ preview phần đầu + nút tải toàn bộ).
   - **ZIP**: Giao diện duyệt thư mục giống FileBrowser mini (breadcrumb đi vào/ra thư mục con trong `.zip`), bấm vào `.txt`/ảnh/`.pdf` bên trong để xem trước ngay, nút tải từng tệp và nút **"Giải nén vào thư mục..."**.

### 2.3 Android App (`android/feature-files/`)
1. **PDF**: Giữ `PdfRenderer` có sẵn, bổ sung pinch-to-zoom (phóng to/thu nhỏ bằng 2 ngón tay), thanh chọn nhanh số trang.
2. **TXT / Code**: Nâng cấp trình đọc text với đánh số dòng, tìm kiếm từ khóa, giới hạn bộ nhớ an toàn khi file lớn.
3. **DOCX**: Bộ parse OOXML nhẹ thuần Kotlin (`ZipInputStream` + `XmlPullParser` đọc `word/document.xml`) hiển thị trực tiếp bằng Compose (`Heading`, đoạn văn, in đậm/nghiêng, danh sách, bảng) — **không kéo thư viện Apache POI nặng** để giữ APK gọn nhẹ.
4. **Excel (`.xlsx`, `.xls`, `.ods`, `.csv`)**: Gọi API `/api/v1/nodes/{id}/preview/sheets` (khi online) + fallback parser CSV/XLSX cục bộ (khi xem file Offline), hiển thị bảng cuộn 2 chiều + tab chọn Sheet.
5. **ZIP**: Gọi `/api/v1/nodes/{id}/archive/list` & `/archive/entry` khi online, hoặc dùng `java.util.zip.ZipFile` trực tiếp khi file `.zip` đã tải Offline; cho phép mở xem trước file con hoặc giải nén lên Drive.

---

## 3. Phân công Agent thực hiện (Pipeline `/agency-agents-orchestrator`)

Pipeline chạy tuần tự kết hợp song song theo đúng vòng lặp **Dev ↔ QA & Security Gate**:

| Giai đoạn | Agent được phân công | Nhiệm vụ cụ thể | Đầu ra & Tiêu chí nghiệm thu (QA Gate) |
|---|---|---|---|
| **Giai đoạn 1**<br>*(Backend API & Security)* | **`backend-architect`** | 1. Thêm crate `zip` và `calamine` vào `crates/server/Cargo.toml`.<br>2. Implement `GET /nodes/{id}/preview/sheets`, `GET /nodes/{id}/archive/list`, `GET /nodes/{id}/archive/entry`, `POST /nodes/{id}/archive/extract`.<br>3. Áp dụng bảo vệ Zip Slip, Zip Bomb, giới hạn kích thước & kiểm tra User Quota.<br>4. Viết unit/integration tests với file `.xlsx`, `.xls`, `.zip` mẫu (kể cả test case `../evil` path traversal). | `cargo test` pass 100% không warning nghiêm trọng; kiểm tra API hoạt động chuẩn với token/cookie auth. |
| **Giai đoạn 2**<br>*(Web UI — song song với Giai đoạn 3 sau khi API xong)* | **`frontend-developer`** | 1. Cập nhật `PreviewCategory` trong `web/src/lib/format.ts` & `api/client.ts` (thêm hàm gọi `/preview/sheets`, `/archive/*`).<br>2. Cài `pdfjs-dist`, `mammoth` (lazy-load chunk riêng).<br>3. Tách component con gọn gàng: `PdfViewer.svelte`, `DocxViewer.svelte`, `SheetViewer.svelte`, `ZipViewer.svelte`, `TextViewer.svelte` và tích hợp vào `PreviewModal.svelte`.<br>4. Tối ưu responsive trên màn hình điện thoại. | `npm test` & `npm run build` pass; bundle chính không phình to; mở mượt cả 5 loại file trên mobile & desktop. |
| **Giai đoạn 3**<br>*(Android App — song song với Giai đoạn 2)* | **`mobile-app-builder`** | 1. Bổ sung DTO & Retrofit/OkHttp API cho `sheets` và `archive/*` trong `core-network`.<br>2. Viết `DocxParser.kt` (Kotlin OOXML nhẹ) và `ZipExplorer` (online API + offline `ZipFile`).<br>3. Nâng cấp `PreviewScreen.kt` & `PreviewViewModel.kt` hỗ trợ PDF zoom/jump, DOCX, Excel table + sheet tabs, TXT search/line-numbers, ZIP explorer.<br>4. Viết unit test cho `DocxParser` và archive path sanitizer. | `./gradlew testDebugUnitTest assembleDebug` pass; build lại `RustDrive-android.apk` sạch lỗi. |
| **Giai đoạn 4**<br>*(Kiểm toán bảo mật)* | **`security-audit-agent`** | Rà soát toàn bộ code mới ở Backend, Web và Android: Zip Slip, Zip Bomb (tỷ lệ nén/giới hạn byte), XSS khi render DOCX/TXT, lỗi rò rỉ quyền truy cập giữa các user hoặc public share link. | Báo cáo rà soát bảo mật đạt chuẩn (không còn lỗ hổng High/Critical). |
| **Giai đoạn 5**<br>*(Nghiệm thu tổng thể)* | **`testing-reality-checker`** | Chạy kiểm thử end-to-end toàn bộ Workspace: `cargo test --workspace`, `npm run check && npm test && npm run build`, Gradle `testDebugUnitTest assembleDebug`, và xác nhận file APK mới + hướng dẫn triển khai lên Ubuntu Server. | Tất cả test suite xanh 100%, APK & Web build sẵn sàng deploy lên `192.168.1.20:8181`. |

---

## 4. Bước tiếp theo
Bạn xác nhận kế hoạch này (hoặc điều chỉnh thêm yêu cầu nếu muốn, ví dụ có cần **chỉnh sửa file `.txt` trực tiếp trên Web/Android** hoặc **nén thư mục thành `.zip` để tải về** không), tôi sẽ kích hoạt **`backend-architect`** ở Giai đoạn 1 ngay lập tức!
