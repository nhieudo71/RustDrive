# Kế hoạch Sprint & Ưu tiên Phát triển RustDrive (MVP v1.0)

> **Dự án**: RustDrive — NAS cá nhân kiểu Google Drive tối ưu cho laptop cũ chạy 24/7  
> **Nguồn tham chiếu**: [`rustdrive-setup.md`](file:///e:/APP/Drive/project-specs/rustdrive-setup.md) (v1.0) · [`rustdrive-tasklist.md`](file:///e:/APP/Drive/project-tasks/rustdrive-tasklist.md) (72 tasks, Phase 0–8)  
> **Ngày lập**: 02/12/2026  
> **Người lập**: ProductSprintPrioritizer (`product-sprint-prioritizer`)  
> **Trạng thái**: Chờ duyệt Gate 0  

---

## 1. Tổng quan lộ trình 12 tuần (6 Sprint, 2 tuần/sprint)

Kế hoạch triển khai **MVP v1.0** của RustDrive được chia thành **6 Sprint cố định (2 tuần/sprint = 12 tuần)**, bao phủ trọn vẹn **72 task (`Task 0.1` → `Task 8.2`)** và **98,0 ngày công (person-days)** trải trên **4 luồng kỹ thuật song song**:
1. **Backend Rust & `sysmon`** (`Backend Architect`, hỗ trợ từ `Rapid Prototyper` sau Phase 0)
2. **Web Svelte 5** (`Frontend Developer`, dùng mock OpenAPI từ `Task 1.3` để chạy song song với Backend)
3. **Infra / Remote / SSH / Laptop 24/7** (`Infrastructure Maintainer`, `Cloudflare specialist`, `DevOps Automator`, `security-audit`)
4. **App Android Kotlin + Jetpack Compose** (`Mobile App Builder`, chạy nối tiếp sau khi các API lõi + QR pairing + tus + `/backup/check` + `/system/*` sẵn sàng ở cuối Sprint 3)

### 1.1 Bảng tổng hợp 6 Sprint & Phân bổ 72 Task

| Sprint | Thời gian | Phạm vi Phase | Danh sách Task ID | Số Task | Tổng nỗ lực (ngày công) | Luồng chạy song song | Quality Gate đóng tại Sprint |
|---|---|---|---|---:|---:|---|---|
| **Sprint 1** | Tuần 1–2 | Phase 0 + Phase 1 | `Task 0.1`–`Task 0.5`, `Task 1.1`–`Task 1.5` | 10 | 12,5 | Spec/Spike (`P0`) → Kiến trúc/Design/CI (`P1`) | **Gate 0** (cuối Tuần 1), **Gate 1** (cuối Tuần 2) |
| **Sprint 2** | Tuần 3–4 | Phase 2 (P1) + Phase 3 (P1) + Phase 6 | `Task 2.1`–`Task 2.6`, `Task 3.1`–`Task 3.6`, `Task 6.1`–`Task 6.8` | 20 | 26,0 | Backend Core (`T2.1`–`T2.6`) ‖ Web Core (`T3.1`–`T3.6`) ‖ Infra/Remote/SSH/24x7 (`T6.1`–`T6.8`) | **Gate 6 (Infra & Security Sign-off)** |
| **Sprint 3** | Tuần 5–6 | Phase 2 (P2) + Phase 3 (P2) + Phase 4 (`T4.1`) + Phase 5 (P1) | `Task 2.7`–`Task 2.16`, `Task 3.7`–`Task 3.12`, `Task 4.1`, `Task 5.1`–`Task 5.3` | 20 | 27,5 | Backend + `sysmon` (`T2.7`–`T2.16`) ‖ Web Dashboard (`T3.7`–`T3.12`) → Nhúng `T4.1` ‖ Android Core (`T5.1`–`T5.3`) | **Gate 2**, **Gate 3** |
| **Sprint 4** | Tuần 7–8 | Phase 4 (P2) + Phase 5 (P2) | `Task 4.2`–`Task 4.4`, `Task 5.4`–`Task 5.8` | 8 | 14,5 | Tích hợp Web + Cảnh báo (`T4.2`–`T4.4`) ‖ Android Features (`T5.4`–`T5.8`) | **Gate 4**, **Gate 6 (Live E2E Verify)** |
| **Sprint 5** | Tuần 9–10 | Phase 5 (P3) + Phase 7 (P1) | `Task 5.9`–`Task 5.13`, `Task 7.1`–`Task 7.4` | 9 | 11,5 | Android Monitor/SSH/Release (`T5.9`–`T5.13`) → Benchmark + Audit + Release Build (`T7.1`–`T7.4`) | **Gate 5** |
| **Sprint 6** | Tuần 11–12 | Phase 7 (P2) + Phase 8 | `Task 7.5`–`Task 7.7`, `Task 8.1`–`Task 8.2` | 5 | 6,0 | Ops/Docs (`T7.5`–`T7.7`) → Nghiệm thu & Tag `v1.0.0` (`T8.1`–`T8.2`) + **40% buffer sửa lỗi** | **Gate 7**, **Gate 8 (`READY` Release)** |
| **Tổng** | **12 tuần** | **Phase 0 → Phase 8** | **`Task 0.1` → `Task 8.2`** | **72** | **98,0** | **Tối đa 3–4 luồng song song** | **9 Quality Gates (`Gate 0`..`Gate 8`)** |

---

## 2. Chấm điểm ưu tiên RICE & Phân loại MoSCoW

### 2.1 Quy ước chấm điểm RICE
- **Reach (`R`, thang 1–10)**: Tần suất tác động đến người dùng/hệ thống (`10` = mọi phiên/mọi client, `8` = hầu hết phiên làm việc, `6` = dùng định kỳ hàng ngày, `4` = tác vụ quản trị/cài đặt).
- **Impact (`I`, thang 0,25–3,0)**: Mức đóng góp vào giá trị cốt lõi NAS 24/7 trên laptop cũ (`3,0` = sống còn cho MVP, `2,0` = cao, `1,0` = trung bình, `0,5` = thấp).
- **Confidence (`C`, `0,5`–`1,0`)**: Độ chắc chắn về ước lượng & khả thi (`1,0` = đã chứng minh/rõ ràng, `0,8` = cao, `0,6` = có biến số phần cứng/mạng).
- **Effort (`E`)**: Công sức theo **tuần-người (person-week = số ngày công / 5)**, tối thiểu `0,2`.
- **RICE Score** = `(R × I × C) / E`.

### 2.2 Bảng RICE & MoSCoW theo Epic & Tính năng trọng yếu

| Mã Epic / Hạng mục | Task liên quan | Reach (R) | Impact (I) | Confidence (C) | Effort (E, tuần) | RICE Score | MoSCoW (MVP) | Lý do & Ghi chú triển khai |
|---|---|---:|---:|---:|---:|---:|---|---|
| **E0: Spike phần cứng i7-620M & Tunnel** | `Task 0.3`–`0.5` | 10 | 3,0 | 0,90 | 0,80 | **33,75** | **Must Have** | Chốt rủi ro `SIGILL` (không AVX/AVX2), streaming ≤ 50 MB RAM, tus ≤ 50 MB qua Quick Tunnel, `coretemp`/SMART. |
| **E1: Kiến trúc, SQLite WAL + FTS5 & OpenAPI** | `Task 1.1`–`1.5` | 10 | 3,0 | 0,95 | 1,50 | **19,00** | **Must Have** | Hợp đồng OpenAPI cho phép Web Svelte & Android phát triển song song với Backend mà không nghẽn cổ chai. |
| **E2.1: Lõi Storage phân tầng SSD/HDD & tus 1.0** | `Task 2.4`–`2.6` | 10 | 3,0 | 0,85 | 1,20 | **21,25** | **Must Have** | Trái tim của NAS: SSD cho metadata/tmp, HDD cho blobs, streaming Range/ZIP, ghi atomic + `fsck`. |
| **E2.2: Auth Argon2id, QR Pairing & RBAC** | `Task 2.2`–`2.3`, `2.16` | 10 | 3,0 | 0,95 | 0,80 | **35,63** | **Must Have** | Bảo mật nền tảng: Argon2id cho 4 GB RAM, QR single-use 5 phút, cô lập `/system/*` HTTP 403. |
| **E2.3: Giám sát `sysmon`, SMART & Alert `ntfy`** | `Task 2.12`–`2.15` | 8 | 3,0 | 0,80 | 1,20 | **16,00** | **Must Have** | Bảo vệ laptop cũ chạy 24/7: cảnh báo nhiệt CPU > 85°C, HDD > 50°C, mất AC/pin < 20%, đổi URL tunnel. |
| **E2.4: Thumbnail WebP (`nice 19`), Search FTS5, Trash 30d** | `Task 2.7`–`2.9` | 9 | 2,0 | 0,90 | 0,70 | **23,14** | **Must Have** | Trải nghiệm Google Drive mượt mà không đánh thức HDD và không làm nóng CPU i7-620M. |
| **E2.5: Chia sẻ công khai & `/backup/check`** | `Task 2.10`–`2.11` | 8 | 2,0 | 0,95 | 0,40 | **38,00** | **Must Have** | Chia sẻ file cho người ngoài và chống upload trùng khi Android sao lưu ảnh/video. |
| **E3.1: Web Google Drive UI, tus Uploader & Preview** | `Task 3.1`–`3.8` | 10 | 3,0 | 0,90 | 2,20 | **12,27** | **Must Have** | Giao diện chính trên desktop/mobile browser, virtual scroll 50.000 file, dark/light mode. |
| **E3.2: Web Dashboard Hệ thống (uPlot) & Trang Kết nối** | `Task 3.9`–`3.12` | 7 | 2,5 | 0,85 | 1,20 | **12,40** | **Must Have** | Theo dõi nhiệt độ/SMART/pin realtime qua SSE, tách chunk uPlot giữ bundle chính ≤ 150 KB gzip. |
| **E4: Nhúng Binary (`rust-embed`), Playwright & `stress-ng`** | `Task 4.1`–`4.4` | 9 | 2,5 | 0,90 | 0,90 | **22,50** | **Must Have** | Đóng gói single binary ≤ 20 MB (`T4.1`–`T4.3` Must; `T4.4` PWA manifest/SW là **Should Have** trong MVP). |
| **E6.1: Tailscale, Quick Tunnel → `ntfy` & Laptop 24/7** | `Task 6.2`–`6.3`, `6.6` | 9 | 3,0 | 0,85 | 0,60 | **38,25** | **Must Have** | Truy cập từ xa không mở port router + vận hành laptop đóng nắp, spindown HDD, shutdown < 15% pin. |
| **E6.2: Hardening SSH, `setup-ssh.ps1` & Hướng dẫn** | `Task 6.1`, `6.4`–`6.5`, `6.7`–`6.8` | 7 | 2,5 | 0,90 | 0,80 | **19,69** | **Must Have / Should** | `T6.1`, `T6.5`, `T6.8` = **Must Have**; `T6.4` (docs v1.x) & `T6.7` (docs Termius/Termux) = **Should Have**. |
| **E5.1: Android Core, Onboarding QR & Connection Manager** | `Task 5.1`–`5.3` | 9 | 3,0 | 0,85 | 1,20 | **19,13** | **Must Have** | Tự chuyển mạch `LAN → Tailscale → Quick Tunnel` (< 1,5s) và lưu token trong Android Keystore. |
| **E5.2: Android Drive, WorkManager tus & Auto Backup Ảnh** | `Task 5.4`–`5.8` | 9 | 3,0 | 0,75 | 2,20 | **9,20** | **Must Have** | Đáp ứng kịch bản chuyển Wi-Fi ↔ 4G, sao lưu 1.000 ảnh không ANR, ExoPlayer Range, Share-intent + Room offline (`T5.8` có thể coi **Should Have** cho phần offline cache sâu nếu cần giảm tải, nhưng nằm trọn trong Sprint 4). |
| **E5.3: Android Tab Server, `ntfy` Poll, SSH, Biometric & APK CI** | `Task 5.9`–`5.13` | 7 | 2,0 | 0,85 | 1,10 | **10,82** | **Must Have / Should** | `T5.9`, `T5.10`, `T5.13` (APK ≤ 15 MB) = **Must Have**; `T5.11` (SSH deeplink) & `T5.12` (BiometricPrompt) = **Should Have** (ưu tiên giữ trọn trong Sprint 5). |
| **E7–E8: Benchmark i7-620M, Security Audit, `.deb`/`install.sh` & Release** | `Task 7.1`–`7.7`, `Task 8.1`–`8.2` | 10 | 3,0 | 0,85 | 2,40 | **10,63** | **Must Have** | Bắt buộc chứng minh trên phần cứng thật Core i7-620M, 0 lỗi High/Critical, `READY` từ `testing-reality-checker`. |

### 2.3 Bảng phân loại MoSCoW đầy đủ (bao gồm hạng mục hoãn v1.x & Ngoài phạm vi)

| Phân nhóm MoSCoW | Hạng mục / Tính năng | Tham chiếu Spec / Task | Trạng thái trong Roadmap |
|---|---|---|---|
| **MUST HAVE** *(Bắt buộc cho MVP v1.0)* | - Phân tầng SSD 128 GB (OS, SQLite WAL+FTS5, thumbs, `tmp/`) & HDD 320 GB (`/mnt/data/blobs`, backup DB)<br>- Single binary Rust `x86-64` (SSE4.2 + AES-NI, **không AVX/AVX2**), RAM idle ≤ 30 MB, 5-stream ≤ 80 MB, ≤ 20 MB binary<br>- Upload tus 1.0 (chunk ≤ 50 MB), Download Range/ETag, ZIP stream, Trash 30 ngày, `fsck`, Argon2id, RBAC<br>- Web Svelte 5 kiểu Google Drive (≤ 150 KB gzip, uPlot lazy, Dashboard Hệ thống, Trang Kết nối + QR ghép)<br>- `sysmon` (`coretemp`, SMART SSD/HDD, pin/AC, SSE 2s/60s, Alert Engine → `ntfy` cooldown 30p)<br>- Tailscale (`up --ssh`, `serve`) + Cloudflare Quick Tunnel (`*.trycloudflare.com` → `ntfy` < 30s)<br>- OpenSSH hardening (`ed25519`, `ufw`, `fail2ban`), `setup-ssh.ps1`, cấu hình Laptop 24/7 (`HandleLidSwitch=ignore`, `hdparm`, shutdown < 15% pin)<br>- App Android Kotlin/Compose (APK ≤ 15 MB, minSdk 26): QR Onboarding, Connection Manager, duyệt/upload nền WorkManager + tus, Auto Backup Ảnh/Video (`/backup/check`), ExoPlayer/PdfRenderer, Tab Server + poll `ntfy` 15p | `REQ-HW-001`..`007`, `REQ-NFR-001`..`011`, `REQ-FN-001`..`014`, `REQ-AND-001`..`006`, `008`..`009`, `012`, `REQ-REM-001`..`005`, `REQ-SSH-001`..`004`, `REQ-MON-001`..`007`, `REQ-SEC-001`..`008` | **Sprint 1 → Sprint 6** (MVP v1.0) |
| **SHOULD HAVE** *(Nên có trong MVP, không phá vỡ nếu linh hoạt phạm vi phụ)* | - PWA (`manifest.webmanifest` + Service Worker, `Task 4.4`)<br>- Share-intent & File Offline lưu Room (`Task 5.8`, `REQ-AND-007`)<br>- Màn hình SSH copy lệnh + deeplink Termius (`Task 5.11`, `REQ-AND-010`)<br>- Khoá sinh trắc học `BiometricPrompt` (`Task 5.12`, `REQ-AND-011`)<br>- Tài liệu nâng cấp Named Tunnel (`Task 6.4`) & Hướng dẫn Termius/Termux (`Task 6.7`) | `Task 4.4`, `Task 5.8`, `Task 5.11`, `Task 5.12`, `Task 6.4`, `Task 6.7` | **Sprint 2 → Sprint 5** (Cam kết trong MVP nếu không vượt trần tải) |
| **COULD HAVE** *(Tối ưu phụ nếu dư thời gian ở Sprint 6)* | - Build bổ sung ARM64/ARMv7 ngoài `x86_64` musl (`Task 7.4` tuỳ chọn phụ)<br>- Tùy biến `Caddyfile.example` nâng cao & thông số `hdparm` theo từng dòng HDD cũ | `REQ-HW-001` (ARM tuỳ chọn), `Task 7.4` | **Sprint 5–6** (Chỉ làm sau khi `x86_64` musl xanh) |
| **WON'T HAVE (IN MVP)** *(Hoãn sang v1.x theo Mục 10.1 Spec)* | 1. **WebDAV** (`crates/webdav/`) & script `tools/windows/map-drive.ps1` gắn ổ mạng Windows<br>2. **Terminal SSH tích hợp trong app Android** (`sshj` + terminal emulator view, lưu key trong Keystore)<br>3. **Đồng bộ thư mục 2 chiều trên Android & SAF `DocumentsProvider`**<br>4. **Cloudflare Named Tunnel + Cloudflare Access** (tên miền riêng, `nas-cf` qua `cloudflared access ssh`)<br>5. **Thumbnail video qua `ffmpeg`** (MVP chỉ sinh thumbnail WebP cho ảnh)<br>6. **Lịch sử phiên bản tệp (File version history)**<br>7. **Chia sẻ nội bộ giữa các user** (MVP chỉ có link công khai bằng token)<br>8. **Xác thực 2 lớp (2FA TOTP)**<br>9. **Deduplication toàn cục theo hash giữa các user** (MVP chỉ có `/backup/check` theo thiết bị)<br>10. **Widget Android** hiển thị dung lượng/nhiệt độ trên màn hình chính | `rustdrive-setup.md` Mục 10.1 (`REQ-REM-006`) | **Hoãn sang v1.x** (Không triển khai trong 12 tuần MVP) |
| **OUT OF SCOPE** *(Loại khỏi dự án theo Mục 10.2 Spec)* | 1. Chỉnh sửa tài liệu trực tuyến cộng tác (kiểu Google Docs/Office online)<br>2. AI tagging / nhận diện khuôn mặt & vật thể trong ảnh<br>3. Transcoding video thời gian thực (quá tải CPU Core i7-620M)<br>4. Ứng dụng iOS native (dùng Web/PWA thay thế) | `rustdrive-setup.md` Mục 10.2 | **Ngoài phạm vi dự án** |

---

## 3. Sơ đồ phụ thuộc, Đường găng (Critical Path) & Quality Gates

### 3.1 Sơ đồ phụ thuộc liên luồng & vị trí Gate 0..Gate 8

```mermaid
flowchart LR
    subgraph S1["Sprint 1 (Tuần 1-2)"]
        P0["Phase 0: Spec & Spike T0.1-T0.5"] --> G0{{"Gate 0: Spike & Spec"}}
        G0 --> P1["Phase 1: Kiến trúc, DB, OpenAPI, Design, CI T1.1-T1.5"]
        P1 --> G1{{"Gate 1: Arch & Contract"}}
    end

    subgraph S2_3["Sprint 2-3 (Tuần 3-6)"]
        G1 --> P2A["Track Backend P2 Core: T2.1-T2.6"]
        P2A --> P2B["Track Backend P2 Sysmon/Views: T2.7-T2.16"]
        P2B --> G2{{"Gate 2: Rust Cov >=80% & Idle<=30MB"}}

        G1 --> P3A["Track Web P3 Core: T3.1-T3.6 (Mock OpenAPI)"]
        P3A --> P3B["Track Web P3 Sysmon/Admin: T3.7-T3.12"]
        P3B --> G3{{"Gate 3: Bundle<=150KB & Lighthouse>=90"}}

        G1 --> P6["Track Infra P6: SSH, Tailscale, QuickTunnel, Laptop 24/7 T6.1-T6.8"]
        P6 --> G6A{{"Gate 6a: Infra & Security Sign-off"}}
    end

    subgraph S3_5["Sprint 3-5 (Tuần 6-10)"]
        G2 --> T41["T4.1: rust-embed & SPA fallback"]
        G3 --> T41
        T41 --> P4["Phase 4: Playwright, stress-ng ntfy, PWA T4.2-T4.4"]
        P4 --> G4{{"Gate 4: Web+Alert E2E"}}
        G6A --> G6B{{"Gate 6b: Live 4G + QuickTunnel->ntfy"}}
        P4 --> G6B

        G2 --> P5A["Track Android P5 Core: T5.1-T5.3"]
        P5A --> P5B["Track Android P5 Features: T5.4-T5.8"]
        P5B --> P5C["Track Android P5 Monitor/SSH/Release: T5.9-T5.13"]
        P5C --> G5{{"Gate 5: Android 8/11/14 & APK<=15MB"}}
    end

    subgraph S5_6["Sprint 5-6 (Tuần 10-12)"]
        G4 --> P7A["Phase 7 Benchmarks & Audit: T7.1-T7.4"]
        G5 --> P7A
        G6B --> P7A
        P7A --> P7B["Phase 7 Ops & Docs: T7.5-T7.7"]
        P7B --> G7{{"Gate 7: 0 High/Crit & Install<10m"}}
        G7 --> P8["Phase 8: T8.1 Reality Check & T8.2 Release v1.0.0"]
        P8 --> G8{{"Gate 8: READY Certification"}}
    end
```

### 3.2 Phân tích Đường găng (Critical Path) & Quỹ dự phòng (Float/Slack)

1. **Đường găng chính (Critical Path — 0 tuần dự phòng, tổng 12 tuần)**:
   - Chuỗi: `T0.1/T0.3/T0.4 (Tuần 1)` → **Gate 0** → `T1.1/T1.2/T1.3/T1.5 (Tuần 2)` → **Gate 1** → `T2.1 → T2.2 → T2.3 → T2.5 → T2.14/T2.15 (Tuần 3–5)` → **Gate 2** → `T5.1 → T5.2 → T5.3 → T5.5 → T5.7 → T5.9 → T5.13 (Tuần 6–9)` → **Gate 5** → `T7.2/T7.3/T7.4 (Tuần 10)` → `T7.5 (Tuần 11)` → **Gate 7** → `T8.1 → T8.2 (Tuần 12)` → **Gate 8**.
   - **Ý nghĩa quản trị**: Bất kỳ chậm trễ nào ở `OpenAPI (T1.3)`, `QR/tus Backend (T2.3, T2.5)`, hoặc `Android Connection Manager / WorkManager tus / MediaStore Backup (T5.3, T5.5, T5.7)` sẽ đẩy lùi trực tiếp mốc phát hành `v1.0.0`. Vì vậy `Backend Architect` phải bàn giao sớm API auth/QR/tus ở cuối Sprint 2 (`T2.1`–`T2.6`) để giảm rủi ro cho Android.

2. **Đường cận găng (Near-Critical Path — ~1,5 tuần float)**:
   - Chuỗi: `P0 → P1 → P3 (Tuần 3–5) → Gate 3 → P4 (Tuần 6–7) → Gate 4 → T7.1/T7.3 → P8`.
   - Nhờ hợp đồng OpenAPI (`T1.3`) dùng mock server, Web Svelte 5 chạy hoàn toàn song song với Backend và hoàn tất tích hợp trước Android khoảng 2 tuần.

3. **Đường có quỹ dự phòng cao (Slack Path — ~4 tuần float trước Phase 7)**:
   - Chuỗi: `P6 (Tuần 3–4)` (`T6.1`–`T6.8`), tổng 7,0 ngày công. Tuy có slack lớn trước `T7.5` (`install.sh`), nhưng **`T6.3` (`cloudflared-quick.service` ghi `/run/rustdrive/quick-tunnel-url`)** là đầu vào trực tiếp cho **`T2.14`**, **`T4.3`** và **`T5.3`**, nên bắt buộc phải chốt dứt điểm trong Sprint 2.

### 3.3 Bảng tiêu chí 9 Quality Gates (`Gate 0`..`Gate 8`)

| Gate | Mốc thời gian | Điều kiện vượt Gate (Exit Criteria) | Người phê duyệt (QA / Gatekeeper) |
|---|---|---|---|
| **Gate 0** | Cuối Tuần 1 (Sprint 1) | `rustdrive-setup.md` & `rustdrive-tasklist.md` + `sprint-plan.md` hoàn tất; 3 spike (`T0.3`–`T0.5`) đạt RAM < 50 MB, tốc độ ≥ 90% HDD, không AVX/AVX2 (`SIGILL`-free), tus 2 GB qua Quick Tunnel/Tailscale, đọc đúng `coretemp`/SMART/pin và VM fallback `"N/A"`. | `AgentsOrchestrator` (cùng `Performance Benchmarker`, `API Tester`, `EvidenceQA`) |
| **Gate 1** | Cuối Tuần 2 (Sprint 1) | Có `rustdrive-architecture.md` (≥ 6 ADR), `sqlx migrate run` WAL+FTS5 pass, `docs/openapi.yaml` sinh thử client TS + Kotlin OK, design tokens/mockup 10 Web + 9 Android đạt WCAG AA, GitHub Actions CI xanh cho Rust (`x86-64` không AVX) + Web + Android. | `AgentsOrchestrator` |
| **Gate 2** | Cuối Tuần 5 / Đầu Tuần 6 (Sprint 3) | Toàn bộ `T2.1`–`T2.16` pass API & security test; coverage `core`/`storage`/`sysmon` ≥ 80%; idle RAM ≤ 30 MB; 5-stream RAM ≤ 80 MB; `sysmon` CPU < 1%; `/system/*` trả 403 cho user thường; `proptest` path traversal pass. | `API Tester`, `Performance Benchmarker`, `security-audit`, `AgentsOrchestrator` |
| **Gate 3** | Cuối Tuần 5 / Đầu Tuần 6 (Sprint 3) | Toàn bộ `T3.1`–`T3.12` hoàn tất trên mock/real API; JS bundle chính (gzip) ≤ 150 KB; uPlot tách lazy chunk; Lighthouse Performance & Accessibility ≥ 90; có screenshot desktop + mobile Light/Dark mode. | `EvidenceQA` (+ `web-design-guidelines`) |
| **Gate 4** | Cuối Tuần 7 (Sprint 4) | Single binary `rustdrive` (`rust-embed`) ≤ 20 MB khởi động ≤ 1s; E2E Playwright pass 100%; test thật `stress-ng` + đầy ổ test đẩy cảnh báo `ntfy` ≤ 3 phút (cooldown 30p + hồi phục); PWA đạt tiêu chí cài đặt. | `EvidenceQA`, `Performance Benchmarker` |
| **Gate 5** | Cuối Tuần 9 (Sprint 5) | Test trên Android 8 (API 26), 11, 14 (emulator + tối thiểu 1 máy thật); 60 fps, 0 ANR khi sao lưu 1.000 ảnh; chuyển Wi-Fi ↔ 4G giữa upload tus không mất byte; APK release ký CI ≤ 15 MB. | `EvidenceQA`, `Performance Benchmarker`, `API Tester` |
| **Gate 6** | Cuối Tuần 4 (`6a`) & Cuối Tuần 7 (`6b`) | **`6a`**: Hardening SSH (`ed25519`, `ufw`, `fail2ban`), script Windows `setup-ssh.ps1`, cấu hình laptop 24/7 (đóng nắp, `hdparm`, shutdown < 15% pin), security review 0 lỗi High/Critical.<br>**`6b`**: Kịch bản "đi ra ngoài" bằng 4G + laptop ngoài mạng vào được Web & SSH qua Tailscale, mở được Web qua Quick Tunnel + nhận URL mới từ `ntfy` < 30s. | `security-audit`, `AgentsOrchestrator`, `API Tester` |
| **Gate 7** | Cuối Tuần 11 (Sprint 6) | Benchmark trên **laptop Core i7-620M thật** đạt 100% `REQ-NFR-001`..`010`; `cargo audit`/`cargo deny`/OWASP/MobSF 0 lỗ hổng High/Critical; binary musl (không AVX) + `.deb` + Docker hoàn chỉnh; `install.sh` chạy máy sạch < 10 phút; Backup/Restore + `fsck` pass. | `AgentsOrchestrator`, `security-audit`, `Infrastructure Maintainer` |
| **Gate 8** | Cuối Tuần 12 (Sprint 6) | `testing-reality-checker` nghiệm thu độc lập toàn hệ thống, mọi ca biên PASS và ký trạng thái **READY** trong `docs/release-certification.md`; tag `v1.0.0` phát hành đầy đủ artifact + SHA-256 trên GitHub Releases. | `testing-reality-checker`, `AgentsOrchestrator` |

---

## 4. Chi tiết kế hoạch từng Sprint (Sprint 1 → Sprint 6)

> **Quy tắc chung cho mọi Sprint (Vòng lặp Dev ↔ QA)**:  
> Mọi task sau khi hoàn tất mã nguồn/tài liệu phải đi qua QA Agent kiểm chứng kèm bằng chứng lưu tại `qa/evidence/task-XX/`. Nếu `FAIL`, trả về Dev kèm feedback chi tiết — **tối đa 3 lần retry**. Vượt quá 3 lần retry sẽ chuyển trạng thái **`BLOCKED`** và escalate ngay lên `AgentsOrchestrator` để xử lý điểm nghẽn.

---

### Sprint 1 (Tuần 1–2): Đặc tả, Spike khả thi & Kiến trúc nền tảng

- **Mục tiêu Sprint (Sprint Goal)**: Hoàn tất bộ đặc tả & kế hoạch chuẩn, chứng minh tính khả thi kỹ thuật trên phần cứng mục tiêu không AVX/AVX2 + Quick Tunnel/Tailscale + cảm biến laptop (vượt **Gate 0**), sau đó khóa kiến trúc, lược đồ SQLite WAL+FTS5, hợp đồng OpenAPI, hệ thống thiết kế và pipeline CI cho cả 3 nền tảng (vượt **Gate 1**).
- **Quality Gate**: **Gate 0** (cuối Tuần 1) và **Gate 1** (cuối Tuần 2).

#### Danh sách Task Sprint 1

| Task ID | Tên Task (khớp `rustdrive-tasklist.md`) | Phase | `REQ-*` chính | Owner Agent | QA Agent | Effort (ngày) |
|---|---|---|---|---|---|---:|
| `Task 0.1` | Viết tài liệu đặc tả hệ thống `rustdrive-setup.md` | Phase 0 | Toàn bộ `REQ-*` | `project-manager-senior` | `AgentsOrchestrator` | 0,5 |
| `Task 0.2` | Lập danh sách task chi tiết và kế hoạch chia sprint | Phase 0 | Toàn bộ `REQ-*` | `project-manager-senior`, `product-sprint-prioritizer` | `AgentsOrchestrator` | 0,5 |
| `Task 0.3` | Spike stream upload 5 GB (SSD chunk → HDD blob) + Range trên `x86_64` không AVX | Phase 0 | `REQ-HW-002`, `004`–`005`, `REQ-NFR-002`, `006`, `010`, `REQ-SEC-002` | `Rapid Prototyper` | `Performance Benchmarker` | 1,5 |
| `Task 0.4` | Spike upload tus chunk ≤ 50 MB qua Cloudflare Quick Tunnel và Tailscale | Phase 0 | `REQ-FN-004`, `REQ-REM-002`, `003`, `005` | `Rapid Prototyper` | `API Tester` | 1,5 |
| `Task 0.5` | Spike đọc `coretemp`, SMART (SSD + HDD), pin/AC và fallback VM không cảm biến | Phase 0 | `REQ-MON-001`–`003` | `Rapid Prototyper` | `EvidenceQA` | 1,0 |
| `Task 1.1` | Tài liệu kiến trúc hệ thống và ADR (`rustdrive-architecture.md`) | Phase 1 | `REQ-HW-004`–`005`, `007`, `REQ-NFR-001`, `006`, `REQ-REM-001`, `REQ-MON-004` | `ArchitectUX`, `Backend Architect` | `AgentsOrchestrator` | 1,5 |
| `Task 1.2` | Thiết kế lược đồ DB SQLite và viết migrations (`sqlx`) | Phase 1 | `REQ-HW-004`, `REQ-NFR-010`, `REQ-FN-001`–`002`, `010`, `REQ-MON-004` | `Backend Architect` | `API Tester` | 1,0 |
| `Task 1.3` | Đặc tả hợp đồng OpenAPI (`docs/openapi.yaml`) cho Web & Android | Phase 1 | `REQ-FN-001`–`014`, `REQ-AND-002`, `006`, `REQ-MON-005` | `Backend Architect` | `API Tester` | 1,5 |
| `Task 1.4` | Design tokens, logo/icon và mockup Web (10 màn hình) + Android (9 màn hình) | Phase 1 | `REQ-NFR-007`, `REQ-FN-002`, `012`–`013`, `REQ-AND-001`, `009` | `ArchitectUX`, `UI Designer / Brand Guardian` | `EvidenceQA` | 2,0 |
| `Task 1.5` | Khởi tạo khung workspace Cargo + Svelte + Gradle Android + GitHub Actions CI | Phase 1 | `REQ-HW-002`, `REQ-NFR-004`, `006`, `REQ-AND-001` | `DevOps Automator` | `AgentsOrchestrator` | 1,5 |

- **Dung lượng & Tải công việc**: **10 task — 12,5 ngày công** phân bổ đều: Tuần 1 tập trung `Rapid Prototyper` (4,0d) + PM (`1,0d`); Tuần 2 tập trung `Backend Architect` (3,0–3,5d), `ArchitectUX` + `UI Designer` (3,0d), `DevOps Automator` (1,5d). Tải từng cá nhân ≤ 4,0d/tuần, hoàn toàn khả thi.
- **Rủi ro chính & Giảm thiểu**:
  - *Rủi ro*: Thư viện Rust (như `argon2`, `fast_image_resize` hoặc SQLite C binding) ngầm bật SIMD AVX2 khi build mặc định. *Giảm thiểu*: Khóa cờ `target-cpu=x86-64` (tối đa `+sse4.2,+aes`) trong `.cargo/config.toml` ngay tại `Task 0.3` & `Task 1.5`, kiểm tra bằng `objdump` và chạy thử trên phần cứng/QEMU không AVX.
  - *Rủi ro*: Cloudflare Quick Tunnel giới hạn kích thước request hoặc ngắt kết nối khi upload chunk. *Giảm thiểu*: Kiểm chứng ngay ở `Task 0.4` với chunk ≤ 50 MB.
- **Definition of Done (DoD) — Sprint 1**:
  - [ ] Tất cả 10 task đạt trạng thái PASS từ QA Agent với bằng chứng tại `qa/evidence/task-01..15/`.
  - [ ] Spike `T0.3`–`T0.5` xác nhận không phát sinh `SIGILL` (không AVX/AVX2), RAM stream < 50 MB, tus resume qua Quick Tunnel thành công, fallback `"N/A"` trên VM sạch không panic.
  - [ ] `docs/openapi.yaml` validate sạch và sinh thử thành công DTO TypeScript + Kotlin; `sqlx migrate run` tạo đủ 10 bảng + FTS5 + WAL.
  - [ ] GitHub Actions CI xanh cho cả 3 workspace (`cargo check`, `npm run build`, `./gradlew assembleDebug`).
  - [ ] Tuân thủ vòng lặp Dev ↔ QA (tối đa 3 lần retry, quá 3 lần `BLOCKED` → escalate `AgentsOrchestrator`).

---

### Sprint 2 (Tuần 3–4): Lõi Storage/Auth Backend, Khung Web Google Drive & Hạ tầng Remote/SSH/Laptop 24/7

- **Mục tiêu Sprint (Sprint Goal)**: Xây dựng xong lõi Backend quan trọng nhất (xác thực, QR ghép thiết bị, CRUD node chống path traversal, tus upload SSD→HDD ghi atomic + `fsck`, download Range/ZIP), dựng khung Web Google Drive đến bước preview & upload tus trên mock OpenAPI, và hoàn thành toàn bộ lớp Hạ tầng Remote (Tailscale, Quick Tunnel → `/run/rustdrive/quick-tunnel-url`), SSH hardening, script Windows và cấu hình Laptop 24/7.
- **Quality Gate**: **Gate 6a (Infra & Security Sign-off)** vào cuối Tuần 4.

#### Danh sách Task Sprint 2

| Task ID | Tên Task (khớp `rustdrive-tasklist.md`) | Phase | `REQ-*` chính | Owner Agent | QA Agent | Effort (ngày) |
|---|---|---|---|---|---|---:|
| `Task 2.1` | Cấu hình hệ thống, logging, health check và discovery `/.well-known/rustdrive` | Phase 2 | `REQ-HW-004`–`005`, `REQ-NFR-005`, `REQ-FN-014` | `Backend Architect` | `API Tester` | 1,0 |
| `Task 2.2` | Xác thực Web: setup admin lần đầu, login/logout, session cookie, Argon2id và rate-limit | Phase 2 | `REQ-FN-001`, `REQ-SEC-004` | `Backend Architect` | `API Tester`, `security-audit` | 1,5 |
| `Task 2.3` | Quản lý thiết bị Android: tạo QR ghép (single-use 5 phút), đăng ký và thu hồi token | Phase 2 | `REQ-FN-013`, `REQ-AND-002`, `REQ-SEC-006` | `Backend Architect` | `security-audit` | 1,5 |
| `Task 2.4` | CRUD Node (file/folder), phân trang con trỏ và chặn Path Traversal | Phase 2 | `REQ-NFR-010`, `REQ-FN-002`–`003`, `REQ-SEC-001` | `Backend Architect` | `API Tester` | 2,0 |
| `Task 2.5` | Blob storage (HDD) + Upload tus 1.0 (SSD `tmp/` ≤ 50 MB), quota và ghi atomic | Phase 2 | `REQ-HW-004`–`005`, `REQ-NFR-002`, `010`, `REQ-FN-001`, `004`, `REQ-REM-005`, `REQ-SEC-002`–`003` | `Backend Architect` | `API Tester` | 2,5 |
| `Task 2.6` | Download hỗ trợ HTTP Range, ETag và ZIP stream (`async_zip`) | Phase 2 | `REQ-NFR-002`, `REQ-FN-005`–`006` | `Backend Architect` | `API Tester` | 1,5 |
| `Task 3.1` | App shell Svelte 5, router, Dark/Light theme, design tokens và API client OpenAPI | Phase 3 | `REQ-NFR-007`, `REQ-FN-012` | `Frontend Developer` | `EvidenceQA` | 1,5 |
| `Task 3.2` | Giao diện đăng nhập và thiết lập admin lần đầu | Phase 3 | `REQ-FN-001`, `REQ-FN-012`, `REQ-SEC-004` | `Frontend Developer` | `EvidenceQA` | 1,0 |
| `Task 3.3` | Trình duyệt file (Lưới/Danh sách), virtual scroll và chọn nhiều mục | Phase 3 | `REQ-NFR-010`, `REQ-FN-002`, `008` | `Frontend Developer` | `EvidenceQA` | 2,0 |
| `Task 3.4` | Menu chuột phải, phím tắt, kéo-thả và toast Hoàn tác | Phase 3 | `REQ-FN-002`–`004` | `Frontend Developer` | `EvidenceQA` | 1,5 |
| `Task 3.5` | Uploader tus resumable (chunk ≤ 50 MB) và panel tiến trình | Phase 3 | `REQ-FN-004`, `REQ-REM-005` | `Frontend Developer` | `EvidenceQA` | 1,5 |
| `Task 3.6` | Trình xem trước toàn màn hình (ảnh, video, audio, PDF, text) | Phase 3 | `REQ-FN-005`, `REQ-FN-009` | `Frontend Developer` | `EvidenceQA` | 1,5 |
| `Task 6.1` | Hardening OpenSSH (`ed25519` key-only), `ufw` (LAN + `tailscale0`) và `fail2ban` | Phase 6 | `REQ-SSH-001`–`003` | `Infrastructure Maintainer` | `security-audit` | 1,0 |
| `Task 6.2` | Script cài Tailscale (`tailscale-setup.sh`, `up --ssh`, `serve` HTTPS) & hướng dẫn | Phase 6 | `REQ-REM-001`–`002` | `Infrastructure Maintainer` | `API Tester` | 1,0 |
| `Task 6.3` | Service `cloudflared-quick.service` + wrapper bắt URL ghi `/run/rustdrive/quick-tunnel-url` | Phase 6 | `REQ-REM-001`, `003`–`004` | `Infrastructure Maintainer`, `Cloudflare specialist` | `API Tester` | 1,0 |
| `Task 6.4` | Tài liệu nâng cấp Named Tunnel + Cloudflare Access cho v1.x (`docs/cloudflare-tunnel.md`) | Phase 6 | `REQ-REM-006`, `REQ-SSH-004` | `Cloudflare specialist` | `Infrastructure Maintainer` | 0,5 |
| `Task 6.5` | Script Windows `setup-ssh.ps1`, profile Windows Terminal & hướng dẫn VS Code Remote-SSH | Phase 6 | `REQ-SSH-004` | `Infrastructure Maintainer` | `EvidenceQA` | 1,0 |
| `Task 6.6` | Cấu hình Laptop 24/7 (`deploy/laptop/`: không sleep khi đóng nắp, tắt màn hình, `hdparm`, shutdown < 15% pin) | Phase 6 | `REQ-HW-006`, `REQ-MON-006` | `Infrastructure Maintainer` | `EvidenceQA` | 1,0 |
| `Task 6.7` | Hướng dẫn SSH từ Android bằng Termius & Termux (`docs/ssh-android.md`) | Phase 6 | `REQ-SSH-005` | `marketing-content-creator` | `EvidenceQA` | 0,5 |
| `Task 6.8` | Review bảo mật lớp truy cập từ xa, SSH, firewall và topic `ntfy` | Phase 6 | `REQ-REM-001`, `REQ-SSH-001`–`003`, `REQ-SEC-007`–`008` | `security-audit` | `AgentsOrchestrator` | 1,0 |

- **Dung lượng & Tải công việc**: **20 task — 26,0 ngày công** trên 3 luồng độc lập:
  - Luồng Backend (`T2.1`–`T2.6`): **10,0 ngày** (`Backend Architect` = 10 ngày làm việc chuẩn trong 2 tuần; `Rapid Prototyper` hỗ trợ review/port code từ spike `T0.3`).
  - Luồng Web (`T3.1`–`T3.6`): **9,0 ngày** (`Frontend Developer`, có 1,0 ngày buffer cho chỉnh UI).
  - Luồng Infra/Remote/Security (`T6.1`–`T6.8`): **7,0 ngày** chia cho `Infrastructure Maintainer` (4,5d), `Cloudflare specialist` (1,0d), `marketing-content-creator` (0,5d), `security-audit` (1,0d).
- **Rủi ro chính & Giảm thiểu**:
  - *Rủi ro*: Tải `Backend Architect` kín 10/10 ngày ở `T2.5` (tus + atomic SSD→HDD + `fsck`). *Giảm thiểu*: Tái sử dụng trực tiếp logic từ spike `T0.3` (`spikes/stream-upload-range/`), tách `rustdrive fsck` thành module độc lập gọn nhẹ.
  - *Rủi ro*: Lockout SSH khi bật `ufw` + `PasswordAuthentication no` từ xa. *Giảm thiểu*: Test toàn bộ `deploy/ssh/` trên VM/máy test có console dự phòng trước khi áp dụng lên laptop thật.
- **Definition of Done (DoD) — Sprint 2**:
  - [ ] Unit test & API integration test (`axum-test`) pass cho Auth, QR single-use 5 phút, CRUD 50.000 node, tiếng Việt có dấu, file 0 byte & > 4 GB, tus resume tại 50%, Range 206/304/416, ZIP stream 500 MB (RAM ≤ 80 MB, không tăng `tmp/`).
  - [ ] `proptest` chứng minh chặn `../`, `%2e%2e%2f`, null byte; `cargo test` build target `x86-64` không AVX/AVX2.
  - [ ] Web UI chạy mượt trên mock OpenAPI với screenshot desktop + mobile Light/Dark mode trong `qa/evidence/`.
  - [ ] `T6.8` ký duyệt bảo mật không lỗi High/Critical cho SSH/ufw/Tailscale/Quick Tunnel wrapper; kiểm chứng đóng nắp laptop vẫn SSH/ping được, rút sạc pin < 15% tự shutdown sạch.
  - [ ] Tuân thủ vòng lặp Dev ↔ QA (tối đa 3 lần retry, quá 3 lần `BLOCKED` → escalate `AgentsOrchestrator`).

---

### Sprint 3 (Tuần 5–6): Hoàn thiện Backend + `sysmon`/Alert, Hoàn thiện Web Dashboard & Khởi động App Android

- **Mục tiêu Sprint (Sprint Goal)**: Hoàn thiện toàn bộ phần còn lại của Backend Rust (Thùng rác 30 ngày, Thumbnail WebP `nice 19`, FTS5 Search, Chia sẻ công khai, `/backup/check`, `sysmon`, SMART timer, `/system/*` SSE & Alert Engine → `ntfy`, Admin API) để đóng **Gate 2**; hoàn thiện Web Svelte (Views, Share, Dashboard Hệ thống dùng uPlot lazy chunk, Trang Kết nối, Admin, Responsive + WCAG AA) để đóng **Gate 3**; nhúng `web/dist` vào binary (`Task 4.1`) và khởi động luồng Android Kotlin (`Task 5.1`–`Task 5.3`).
- **Quality Gate**: **Gate 2** & **Gate 3** (cuối Tuần 5 / đầu Tuần 6).

#### Danh sách Task Sprint 3

| Task ID | Tên Task (khớp `rustdrive-tasklist.md`) | Phase | `REQ-*` chính | Owner Agent | QA Agent | Effort (ngày) |
|---|---|---|---|---|---|---:|
| `Task 2.7` | Thùng rác và background job dọn dẹp tự động sau 30 ngày | Phase 2 | `REQ-FN-001`, `REQ-FN-007` | `Backend Architect` | `API Tester` | 1,0 |
| `Task 2.8` | Thumbnail worker WebP (1 luồng `nice 19`, sinh lazy, cache SSD) | Phase 2 | `REQ-HW-004`, `REQ-FN-008` | `Backend Architect` | `Performance Benchmarker` | 1,5 |
| `Task 2.9` | Tìm kiếm toàn văn FTS5, danh sách Gần đây (Recent) và Có sao (Starred) | Phase 2 | `REQ-HW-004`, `REQ-NFR-010`, `REQ-FN-010` | `Backend Architect` | `API Tester` | 1,0 |
| `Task 2.10` | Liên kết chia sẻ công khai (tạo/xoá, tuỳ chọn mật khẩu và hết hạn) | Phase 2 | `REQ-FN-011`, `REQ-SEC-004`–`005` | `Backend Architect` | `security-audit` | 1,5 |
| `Task 2.11` | Endpoint `POST /backup/check` chống upload trùng cho Android | Phase 2 | `REQ-AND-006` | `Backend Architect` | `API Tester` | 0,5 |
| `Task 2.12` | Crate `sysmon`: thu thập `coretemp`, RAM, CPU, SSD/HDD, mạng, pin/AC và lịch sử 24h | Phase 2 | `REQ-NFR-001`, `003`, `011`, `REQ-MON-001`–`002`, `004`–`005` | `Backend Architect` | `Performance Benchmarker` | 2,0 |
| `Task 2.13` | Đọc SMART JSON (SSD + HDD) và tạo `rustdrive-smart.timer` | Phase 2 | `REQ-HW-004`–`005`, `REQ-MON-002`–`003` | `Backend Architect`, `Infrastructure Maintainer` | `API Tester` | 1,0 |
| `Task 2.14` | API `/system/*`, SSE stream (2s/60s) và theo dõi `/run/rustdrive/quick-tunnel-url` | Phase 2 | `REQ-NFR-003`, `REQ-FN-013`, `REQ-REM-003`–`004`, `REQ-MON-005`, `REQ-SEC-005` | `Backend Architect` | `API Tester`, `security-audit` | 1,5 |
| `Task 2.15` | Alert Engine → `ntfy` (ngưỡng nhiệt độ, ổ đĩa, pin/AC, service, đổi URL Quick Tunnel) | Phase 2 | `REQ-REM-004`, `REQ-MON-006`–`007`, `REQ-SEC-007` | `Backend Architect` | `API Tester` | 1,5 |
| `Task 2.16` | Admin API quản lý người dùng/quota và `GET /me/storage` | Phase 2 | `REQ-FN-001`, `REQ-SEC-005` | `Backend Architect` | `API Tester` | 1,0 |
| `Task 3.7` | Giao diện Tìm kiếm, Gần đây, Có sao và Thùng rác | Phase 3 | `REQ-FN-007`, `REQ-FN-010` | `Frontend Developer` | `EvidenceQA` | 1,0 |
| `Task 3.8` | Quản lý liên kết chia sẻ và trang chia sẻ công khai | Phase 3 | `REQ-FN-011`, `REQ-FN-012` | `Frontend Developer` | `EvidenceQA` | 1,0 |
| `Task 3.9` | Dashboard Hệ thống (uPlot lazy chunk, SSE, cảm biến laptop, cài đặt `ntfy`) | Phase 3 | `REQ-NFR-007`, `REQ-MON-001`–`007` | `Frontend Developer` | `EvidenceQA` | 2,0 |
| `Task 3.10` | Trang Kết nối (Tailscale, Quick Tunnel, SSH, QR ghép Android, quản lý thiết bị) | Phase 3 | `REQ-FN-013`, `REQ-REM-004`, `REQ-SEC-006` | `Frontend Developer` | `EvidenceQA` | 1,5 |
| `Task 3.11` | Quản trị User/Quota, đồng hồ dung lượng sidebar và chỉ báo nhiệt độ header | Phase 3 | `REQ-FN-001`, `REQ-SEC-005` | `Frontend Developer` | `EvidenceQA` | 1,0 |
| `Task 3.12` | Tối ưu Mobile Responsive, Accessibility (WCAG AA) và đo kích thước bundle | Phase 3 | `REQ-NFR-007`, `REQ-FN-012` | `Frontend Developer` | `EvidenceQA` (+ `web-design-guidelines`) | 1,5 |
| `Task 4.1` | Nhúng `web/dist` vào binary Rust (`rust-embed`) và SPA fallback | Phase 4 | `REQ-NFR-004`, `REQ-FN-012` | `Backend Architect` | `EvidenceQA` | 1,0 |
| `Task 5.1` | Khung app Android Kotlin/Compose (multi-module, Hilt DI, Material 3/You, 5 tab) | Phase 5 | `REQ-NFR-008`, `REQ-AND-001` | `Mobile App Builder` | `EvidenceQA` | 2,0 |
| `Task 5.2` | Onboarding Android: quét QR ghép thiết bị, nhập URL, mDNS LAN và Android Keystore | Phase 5 | `REQ-AND-002`, `REQ-SEC-006` | `Mobile App Builder` | `EvidenceQA`, `security-audit` | 2,0 |
| `Task 5.3` | Connection Manager tự chuyển mạch `LAN → Tailscale → Quick Tunnel` | Phase 5 | `REQ-AND-003`, `REQ-REM-004` | `Mobile App Builder` | `API Tester` | 2,0 |

- **Dung lượng & Tải công việc**: **20 task — 27,5 ngày công** trên 3 luồng:
  - Luồng Backend (`T2.7`–`T2.16` + `T4.1` = 13,5d): Để giữ tải hợp lý trong 10 ngày/2 tuần của `Backend Architect`, **`Infrastructure Maintainer`** (vừa hoàn tất Phase 6 ở Sprint 2) nhận phần `rustdrive-smart.timer` trong `T2.13` (1,0d) và **`Rapid Prototyper`** (tác giả `spikes/sysmon-probe/`) phối hợp đồng triển khai `T2.12` (2,0d). Nhờ vậy tải ròng của `Backend Architect` còn ~10,5 ngày trong Sprint 3 (vừa khít Tuần 5–6).
  - Luồng Web (`T3.7`–`T3.12`): **8,0 ngày** (`Frontend Developer`, có 2,0 ngày hỗ trợ chuyển sang nối API thật cho `T4.1`).
  - Luồng Android (`T5.1`–`T5.3`): **6,0 ngày** (`Mobile App Builder`, chạy từ Tuần 6 ngay khi Gate 2 mở khóa các endpoint QR/Discovery/Auth từ Sprint 2).
- **Rủi ro chính & Giảm thiểu**:
  - *Rủi ro*: Bundle Web vượt 150 KB gzip khi thêm Dashboard uPlot & thư viện QR code. *Giảm thiểu*: Ép uPlot (~45 KB) và trình render QR thành dynamic `import()` lazy chunk chỉ tải ở route `/system` và modal ghép thiết bị (`T3.9`, `T3.10`, `T3.12`).
  - *Rủi ro*: `sysmon` tốn > 1% CPU hoặc crash khi chạy trên CI runner thiếu `coretemp`/`BAT*`. *Giảm thiểu*: Chu kỳ mặc định 60s, chỉ chuyển 2s khi có client SSE; test mock filesystem và VM ngay trong `T2.12`.
- **Definition of Done (DoD) — Sprint 3**:
  - [ ] **Gate 2 PASS**: Coverage crate `core`, `storage`, `sysmon` đạt **≥ 80%** (`cargo-llvm-cov`/`cargo-tarpaulin`); idle RAM ≤ 30 MB; `sysmon` CPU < 1%; user thường gọi `/system/*` & `/admin/*` trả `403`; mock `ntfy` xác nhận cooldown 30 phút + thông báo hồi phục.
  - [ ] **Gate 3 PASS**: Bundle JS chính (gzip) **≤ 150 KB**; Lighthouse Performance & Accessibility **≥ 90**; WCAG AA; đủ screenshot desktop & mobile cho cả Light/Dark mode.
  - [ ] `T4.1`: Single binary `rustdrive` release (đã nhúng `web/dist`, không AVX/AVX2) **≤ 20 MB**, khởi động ≤ 1 giây, reload deep link SPA hoạt động.
  - [ ] Android `T5.1`–`T5.3`: Build sạch trên API 26/30/34, ghép QR qua server thật 1 bước lưu Android Keystore, chuyển Wi-Fi ↔ 4G tự đổi tuyến trong < 3 giây.
  - [ ] Tuân thủ vòng lặp Dev ↔ QA (tối đa 3 lần retry, quá 3 lần `BLOCKED` → escalate `AgentsOrchestrator`).

---

### Sprint 4 (Tuần 7–8): Tích hợp Web + Cảnh báo thật & Tính năng cốt lõi App Android

- **Mục tiêu Sprint (Sprint Goal)**: Hoàn tất kiểm thử tích hợp end-to-end Web + binary thật (Playwright, `stress-ng` kích hoạt `ntfy`, PWA) để đóng **Gate 4** và xác nhận **Gate 6b** (truy cập thực tế từ 4G qua Tailscale & Quick Tunnel); đồng thời triển khai toàn bộ tính năng sử dụng hàng ngày trên Android (duyệt file 60 fps, upload/download nền `WorkManager` + `tus` resume khi chuyển Wi-Fi ↔ 4G, xem trước ExoPlayer/PdfRenderer, tự động sao lưu ảnh/video chống trùng `/backup/check`, Share-intent & file offline Room).
- **Quality Gate**: **Gate 4** và **Gate 6b (Live E2E Remote Verification)** trong Tuần 7.

#### Danh sách Task Sprint 4

| Task ID | Tên Task (khớp `rustdrive-tasklist.md`) | Phase | `REQ-*` chính | Owner Agent | QA Agent | Effort (ngày) |
|---|---|---|---|---|---|---:|
| `Task 4.2` | Kiểm thử E2E Playwright toàn luồng (Web, Upload, Share, Dashboard, Cảnh báo) | Phase 4 | `REQ-FN-001`–`013`, `REQ-MON-005` | `API Tester`, `EvidenceQA` | `EvidenceQA` | 2,0 |
| `Task 4.3` | Kiểm thử cảnh báo thật (`stress-ng` tăng nhiệt CPU, đầy ổ test → push `ntfy`) | Phase 4 | `REQ-MON-006`–`007` | `Performance Benchmarker` | `EvidenceQA` | 1,0 |
| `Task 4.4` | Cấu hình PWA manifest và Service Worker cho Web | Phase 4 | `REQ-FN-012` | `Frontend Developer` | `EvidenceQA` | 0,5 |
| `Task 5.4` | Duyệt file trên Android (Lưới/Danh sách, phân trang, Coil thumbnail, thao tác file) | Phase 5 | `REQ-NFR-008`, `010`, `REQ-AND-004` | `Mobile App Builder` | `EvidenceQA` | 2,5 |
| `Task 5.5` | Upload/Download nền với WorkManager + tus và resume khi đổi mạng | Phase 5 | `REQ-NFR-009`, `REQ-FN-004`, `REQ-AND-005` | `Mobile App Builder` | `EvidenceQA` | 2,5 |
| `Task 5.6` | Trình xem trước trên Android (Ảnh, ExoPlayer Range, PdfRenderer, Text) | Phase 5 | `REQ-FN-005`, `REQ-AND-008` | `Mobile App Builder` | `EvidenceQA` | 2,0 |
| `Task 5.7` | Tự động sao lưu ảnh/video (`MediaStore`, ràng buộc Wi-Fi/sạc, `/backup/check`, tab `Ảnh`) | Phase 5 | `REQ-NFR-008`–`009`, `REQ-AND-006` | `Mobile App Builder` | `Performance Benchmarker` | 2,5 |
| `Task 5.8` | Share-intent `"Chia sẻ tới RustDrive"` và File Offline (Room) | Phase 5 | `REQ-AND-007` | `Mobile App Builder` | `EvidenceQA` | 1,5 |

- **Dung lượng & Tải công việc**: **8 task — 14,5 ngày công**:
  - Luồng Tích hợp Web/Alerts (`T4.2`–`T4.4`): **3,5 ngày** (`API Tester`, `EvidenceQA`, `Performance Benchmarker`, `Frontend Developer` — các agent này hỗ trợ kiểm tra sớm lỗi tích hợp backend/web nếu phát sinh).
  - Luồng Android (`T5.4`–`T5.8`): **11,0 ngày** (`Mobile App Builder` — hơi căng 1 ngày so với 10 ngày chuẩn; ưu tiên chốt `T5.4`–`T5.7` [Must Have] trong Tuần 7–8, phần Room offline nâng cao của `T5.8` có thể hoàn tất sang ngày đầu Tuần 9 nếu cần).
- **Rủi ro chính & Giảm thiểu**:
  - *Rủi ro*: Android Doze mode hoặc trình tiết kiệm pin OEM (Xiaomi/Samsung) giết tiến trình `WorkManager` khi upload file lớn hoặc sao lưu 1.000 ảnh. *Giảm thiểu*: Gắn `ForegroundInfo` notification cho worker dung lượng lớn (`T5.5`), xử lý batch SHA-256 phân trang tránh OOM/ANR (`T5.7`).
  - *Rủi ro*: `Backend Architect` cần hotfix nhanh nếu Playwright (`T4.2`) phát hiện lệch hợp đồng OpenAPI. *Giảm thiểu*: `Backend Architect` ở chế độ sẵn sàng hỗ trợ tích hợp trong Tuần 7.
- **Definition of Done (DoD) — Sprint 4**:
  - [ ] **Gate 4 PASS**: Playwright pass 100% các luồng Web/Dashboard/QR; `stress-ng` đẩy nhiệt độ & test đầy ổ kích hoạt push `ntfy` ≤ 3 phút + thông báo hồi phục; PWA cài được và không cache nhầm `/api/*` hay SSE.
  - [ ] **Gate 6b PASS**: Restart `cloudflared` → nhận URL mới qua `ntfy` và thấy trên Web/Android trong < 30s; upload file 2 GB qua Quick Tunnel (chunk ≤ 50 MB) và qua Tailscale trên 4G thành công.
  - [ ] Android: cuộn `LazyVerticalGrid` 60 fps; chuyển Wi-Fi ↔ 4G giữa lúc upload > 500 MB tự resume khớp SHA-256; ExoPlayer tua video qua HTTP Range mượt trên API 26; sao lưu 1.000 ảnh không ANR và không upload trùng.
  - [ ] Lưu đầy đủ screenshot/video evidence tại `qa/evidence/`; tuân thủ quy tắc Dev ↔ QA tối đa 3 lần retry.

---

### Sprint 5 (Tuần 9–10): Hoàn thiện Android (`Server`, `ntfy`, `SSH`, Release APK) & Benchmark/Audit/Đóng gói

- **Mục tiêu Sprint (Sprint Goal)**: Hoàn thiện các màn hình giám sát/tiện ích & build release ký số của Android (`T5.9`–`T5.13`) để đóng **Gate 5** trên cả máy thật và emulator Android 8/11/14; ngay sau đó tiến hành đo benchmark toàn diện trên **laptop Core i7-620M** (`T7.1`), benchmark pin/FPS Android (`T7.2`), audit bảo mật toàn hệ thống (`T7.3`) và hoàn thiện pipeline build release `x86_64` musl không AVX + `.deb` + Docker (`T7.4`).
- **Quality Gate**: **Gate 5** (cuối Tuần 9).

#### Danh sách Task Sprint 5

| Task ID | Tên Task (khớp `rustdrive-tasklist.md`) | Phase | `REQ-*` chính | Owner Agent | QA Agent | Effort (ngày) |
|---|---|---|---|---|---|---:|
| `Task 5.9` | Màn hình `Server` (`feature-monitor`): nhiệt độ, RAM, CPU, SMART, pin/AC, biểu đồ, đường kết nối | Phase 5 | `REQ-AND-009`, `REQ-MON-001`–`002` | `Mobile App Builder` | `EvidenceQA` | 1,5 |
| `Task 5.10` | Tích hợp thông báo `ntfy` (deeplink đăng ký topic) và WorkManager poll dự phòng 15 phút | Phase 5 | `REQ-AND-010`, `REQ-MON-006`, `REQ-SEC-007` | `Mobile App Builder` | `API Tester` | 1,0 |
| `Task 5.11` | Màn hình `SSH` trên Android: copy lệnh `nas`/`nas-ts`, export key, deeplink Termius | Phase 5 | `REQ-SSH-005`, `REQ-AND-010` | `Mobile App Builder` | `EvidenceQA` | 1,0 |
| `Task 5.12` | Khoá sinh trắc học (`BiometricPrompt`) và màn hình `Tài khoản` / Cài đặt | Phase 5 | `REQ-AND-011` | `Mobile App Builder` | `EvidenceQA` | 1,0 |
| `Task 5.13` | Đóng gói release Android (R8 shrink, ký APK/AAB trong CI, GitHub Releases) | Phase 5 | `REQ-NFR-008`, `REQ-AND-012` | `DevOps Automator` | `EvidenceQA` | 1,0 |
| `Task 7.1` | Benchmark server trên Laptop Core i7-620M (4 GB RAM, SSD 128 GB + HDD 320 GB) | Phase 7 | `REQ-HW-001`–`005`, `REQ-NFR-001`–`006`, `010` | `Performance Benchmarker` | `AgentsOrchestrator` | 1,5 |
| `Task 7.2` | Benchmark app Android (RAM, pin khi sao lưu 1.000 ảnh, Macrobenchmark 60 fps) | Phase 7 | `REQ-NFR-008`–`009` | `Performance Benchmarker` | `EvidenceQA` | 1,5 |
| `Task 7.3` | Audit bảo mật toàn hệ thống (`cargo audit`, `cargo deny`, OWASP, QR/token, `/system/*`, MobSF) | Phase 7 | `REQ-SEC-001`–`008` | `security-audit` | `AgentsOrchestrator` | 1,5 |
| `Task 7.4` | Build release `x86_64` musl (SSE4.2/AES-NI, không AVX) + ARM tuỳ chọn, gói `.deb` và `Dockerfile` | Phase 7 | `REQ-HW-001`–`002`, `REQ-NFR-004`, `006` | `DevOps Automator` | `Infrastructure Maintainer` | 1,5 |

- **Dung lượng & Tải công việc**: **9 task — 11,5 ngày công**:
  - Tuần 9 (`Mobile App Builder` 4,5d + `DevOps Automator` 1,0d): Đóng gọn Phase 5 & chạy test Gate 5.
  - Tuần 10 (`Performance Benchmarker` 3,0d + `security-audit` 1,5d + `DevOps Automator` 1,5d): Chạy song song đo đạc, audit và build đóng gói. Thời gian dư của Dev được dùng để xử lý ngay bất kỳ issue hiệu năng/bảo mật nào phát hiện từ `T7.1`–`T7.3`.
- **Rủi ro chính & Giảm thiểu**:
  - *Rủi ro*: R8 shrink/obfuscation ở `T5.13` làm mất class phản chiếu của `kotlinx.serialization`, `Retrofit` hoặc `tus-android-client`. *Giảm thiểu*: Viết đầy đủ `proguard-rules.pro` và chạy lại smoke test trên chính APK release đã ký (không chỉ APK debug).
  - *Rủi ro*: APK vượt 15 MB do nhúng nhiều kiến trúc ABI hoặc ExoPlayer/Room. *Giảm thiểu*: Bật `isMinifyEnabled = true`, `isShrinkResources = true`, tách ABI hoặc tối ưu dependency trong `T5.13`.
  - *Rủi ro*: Phát hiện `SIGILL` hoặc RAM 5-stream > 80 MB khi benchmark trên i7-620M thật (`T7.1`). *Giảm thiểu*: Kiểm tra cờ musl build ở `T7.4`, tinh chỉnh số worker Tokio (4 threads) và buffer streaming 64–128 KB.
- **Definition of Done (DoD) — Sprint 5**:
  - [ ] **Gate 5 PASS**: APK release đã ký kích thước **≤ 15 MB**, test đạt trên Android 8, 11, 14 (emulator + tối thiểu 1 máy thật), xoay màn hình, tiết kiệm pin, Macrobenchmark 60 fps, 0 ANR khi sao lưu 1.000 ảnh.
  - [ ] `docs/benchmarks.md` ghi đủ kết quả thật trên Core i7-620M: idle RAM ≤ 30 MB, 5-stream RAM ≤ 80 MB, `sysmon` CPU < 1%, khởi động ≤ 1s, tốc độ ≥ 90% HDD, **0 lỗi `SIGILL` (không AVX/AVX2)**.
  - [ ] `docs/security-review.md` từ `cargo audit`, `cargo deny`, OWASP & MobSF đạt **0 lỗ hổng High/Critical**.
  - [ ] Binary `x86_64-unknown-linux-musl` ≤ 20 MB, gói `.deb` cài đặt và chạy `rustdrive.service` sạch trên Ubuntu Server 22.04/24.04.
  - [ ] Tuân thủ vòng lặp Dev ↔ QA (tối đa 3 lần retry, quá 3 lần `BLOCKED` → escalate `AgentsOrchestrator`).

---

### Sprint 6 (Tuần 11–12): Vận hành, Tài liệu hoàn chỉnh, Nghiệm thu cuối & Phát hành `v1.0.0`

- **Mục tiêu Sprint (Sprint Goal)**: Hoàn thiện trải nghiệm cài đặt một dòng `deploy/install.sh` (< 10 phút trên máy sạch), kịch bản Backup/Restore DB + blobs + `fsck` và bộ tài liệu người dùng cuối (đóng **Gate 7**); sau đó tiến hành kiểm định độc lập toàn hệ thống bởi `testing-reality-checker` theo nguyên tắc khắt khe mặc định `"NEEDS WORK"` cho tới khi đạt chứng nhận **`READY`** và phát hành chính thức **`v1.0.0`** (đóng **Gate 8**).
- **Quality Gate**: **Gate 7** (cuối Tuần 11) và **Gate 8** (cuối Tuần 12).

#### Danh sách Task Sprint 6

| Task ID | Tên Task (khớp `rustdrive-tasklist.md`) | Phase | `REQ-*` chính | Owner Agent | QA Agent | Effort (ngày) |
|---|---|---|---|---|---|---:|
| `Task 7.5` | Script cài đặt một dòng `deploy/install.sh` (phân tầng SSD/HDD + tuỳ chọn dịch vụ) | Phase 7 | `REQ-HW-001`, `004`–`006`, `REQ-REM-002`–`003`, `REQ-SSH-001` | `Infrastructure Maintainer` | `EvidenceQA` | 1,5 |
| `Task 7.6` | Kịch bản & script Backup/Restore (SQLite `.backup` SSD → HDD + `rsync` blobs) | Phase 7 | `REQ-HW-004`–`005`, `REQ-SEC-003` | `Infrastructure Maintainer` | `EvidenceQA` | 1,0 |
| `Task 7.7` | Bộ tài liệu hướng dẫn người dùng cuối (`README.md`, cài server, Android, SSH, Remote, `ntfy`, FAQ) | Phase 7 | `REQ-REM-006`, `REQ-SSH-004`–`005` | `marketing-content-creator` | `EvidenceQA` | 1,5 |
| `Task 8.1` | Nghiệm thu tích hợp cuối cùng theo toàn bộ đặc tả (`docs/release-certification.md`) | Phase 8 | Toàn bộ `REQ-*` (`REQ-HW`..`REQ-SEC`) | `testing-reality-checker` | `AgentsOrchestrator` | 1,5 |
| `Task 8.2` | Đánh tag `v1.0.0`, phát hành binary + `.deb` + APK và Release Notes | Phase 8 | `REQ-NFR-004`, `008`, `REQ-AND-012` | `DevOps Automator`, `AgentsOrchestrator` | `testing-reality-checker` | 0,5 |

- **Dung lượng & Tải công việc**: **5 task — 6,0 ngày công** trong 2 tuần (giữ ~40% dung lượng dự phòng làm Stabilization Buffer để sửa mọi lỗi phát hiện bởi `T7.5`, `T7.6` và vòng nghiệm thu khắt khe `T8.1`).
- **Rủi ro chính & Giảm thiểu**:
  - *Rủi ro*: `testing-reality-checker` đánh `"NEEDS WORK"` tại `T8.1` do thiếu bằng chứng ca biên (ví dụ mất mạng 50%, 50.000 file, rút sạc pin < 15%, Android 8 thật). *Giảm thiểu*: Kiểm tra chéo danh mục `qa/evidence/` ngay khi đóng Gate 7 ở cuối Tuần 11 trước khi chuyển sang Tuần 12.
  - *Rủi ro*: `install.sh` thất bại trên Ubuntu 22.04/24.04 sạch do thiếu gói OS (`smartmontools`, `hdparm`, `sqlite3`, `ufw`, `fail2ban`). *Giảm thiểu*: Test cài đặt sạch từ đầu trên VM Ubuntu 22.04 và 24.04 trong `T7.5`.
- **Definition of Done (DoD) — Sprint 6**:
  - [ ] **Gate 7 PASS**: `install.sh` cài hoàn chỉnh từ máy Ubuntu sạch trong **< 10 phút**; test xoá DB SSD → restore từ HDD + `rustdrive fsck` phục hồi toàn vẹn 100%; `README.md` & `docs/*.md` đầy đủ hình ảnh hướng dẫn.
  - [ ] **Gate 8 PASS (`READY`)**: `docs/release-certification.md` xác nhận 100% ca biên bắt buộc PASS (tiếng Việt có dấu, `../`, 0 byte, > 4 GB, 50.000 file, resume 50%, Wi-Fi ↔ 4G, Quick Tunnel 2–3 GB & đổi URL < 30s, rút sạc/pin < 15%/đóng nắp, VM `"N/A"`, CPU > 85°C cooldown 30p + hồi phục, `/system/*` 403, QR single-use 5p), không AVX/AVX2 (`SIGILL`-free).
  - [ ] GitHub Releases `v1.0.0` phát hành đủ: binary `x86_64` musl (≤ 20 MB), gói `.deb`, APK Android đã ký (≤ 15 MB), tệp SHA-256 checksum và Release Notes (`CHANGELOG.md`).
  - [ ] Tuân thủ vòng lặp Dev ↔ QA (tối đa 3 lần retry, quá 3 lần `BLOCKED` → escalate `AgentsOrchestrator`).
