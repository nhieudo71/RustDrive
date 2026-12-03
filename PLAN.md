# 📦 RustDrive: Kế hoạch phát triển NAS cá nhân kiểu Google Drive

> **Orchestrator**: AgentsOrchestrator
> **Ngày lập**: 02/12/2026 · **Cập nhật**: v3 (chốt phần cứng laptop i7-620M, Kotlin native, ntfy, Tailscale + Cloudflare Quick Tunnel)
> **Nền tảng server**: Ubuntu Server 22.04/24.04 (ưu tiên x86_64 cho laptop Core i7-620M, RAM 4 GB, SSD 128 GB + HDD 320 GB; ARM64/ARMv7 tuỳ chọn)
> **Client**: Web (desktop/mobile), **App Android (Kotlin native)**, Windows (trình duyệt/PWA + SSH + ổ mạng)
> **Ngôn ngữ lõi**: Rust
> **Trạng thái**: 📝 Đã lập kế hoạch v3, chờ xác nhận để khởi chạy Phase 0

---

## 1. Tầm nhìn & mục tiêu

Xây một ứng dụng **lưu trữ đám mây tự host** (self-hosted) tối ưu cho máy cũ cấu hình khiêm tốn — cụ thể là **laptop Intel Core i7-620M (2 nhân 4 luồng, 4 GB RAM, SSD 128 GB + HDD 320 GB)** chạy Ubuntu Server 24/7. Giao diện **đẹp, quen thuộc như Google Drive**. Dùng được qua web, **app Android (Kotlin)** và Windows, **kể cả khi ở ngoài nhà** qua **Tailscale** hoặc **Cloudflare Quick Tunnel** (chưa cần tên miền riêng). Quản trị server dễ dàng qua **SSH** và có **bảng giám sát nhiệt độ / RAM / ổ cứng / pin laptop** kèm cảnh báo qua **ntfy**.

### 1.1 Mục tiêu hiệu năng (yêu cầu bắt buộc)

| Chỉ số | Mục tiêu | Ghi chú |
|---|---|---|
| RAM server lúc idle | **≤ 30 MB** | Đã bao gồm module giám sát; phần RAM 4 GB còn lại dành cho OS page cache giúp truy xuất nhanh |
| RAM server khi upload/download 5 luồng | **≤ 80 MB** | Đọc/ghi stream, không load cả file vào RAM |
| CPU của module giám sát | **< 1%** trên Core i7-620M | Lấy mẫu 1 phút/lần, 2 giây/lần khi có người xem dashboard; giữ laptop mát và quạt êm |
| Kích thước binary server | **≤ 20 MB** | Nhúng sẵn frontend (single binary) |
| Tương thích CPU `x86_64` | Không dùng AVX/AVX2 | Core i7-620M (Arrandale đời 1) chỉ hỗ trợ tới SSE4.2 + AES-NI |
| Thời gian khởi động | **≤ 1 giây** | Trên SSD 128 GB |
| Phần cứng tối thiểu (chung) | 1 nhân, **512 MB RAM** | Chạy mượt trên mục tiêu Core i7-620M 4 GB RAM |
| JS bundle web (gzip) | **≤ 150 KB** | Tải nhanh trên điện thoại |
| APK Android | **≤ 15 MB**, minSdk 26 (Android 8.0) | Bật R8 shrink |
| Pin Android (sao lưu ảnh nền) | Chỉ chạy khi có Wi-Fi/sạc (tuỳ chọn) | WorkManager constraints |

### 1.2 Phạm vi tính năng

**MVP (v1.0)**
- *Lưu trữ*: đăng nhập, nhiều user + quota; duyệt thư mục lưới/danh sách; upload kéo-thả, **chia chunk + resume**; download hỗ trợ **Range**; ZIP nhiều file; thùng rác; thumbnail; xem trước ảnh/video/audio/PDF/text; tìm kiếm; gắn sao, gần đây; link chia sẻ; dark mode; responsive
- *Phân tầng 2 ổ đĩa*: SSD 128 GB cho OS, SQLite DB, thumbnail cache và `tmp/` ghép chunk; HDD 320 GB (`/mnt/data/blobs`) cho file dữ liệu và backup DB
- *App Android (Kotlin)*: duyệt/upload/download, **tự động sao lưu ảnh & video**, "Chia sẻ tới RustDrive" từ app khác, xem media, file offline, dashboard server, **tự chuyển kết nối LAN ↔ Tailscale ↔ Cloudflare Quick Tunnel**
- *Truy cập từ xa*: script cài **Tailscale** (đường chính cố định) và **Cloudflare Quick Tunnel** (`*.trycloudflare.com` ngẫu nhiên miễn phí, tự gửi link mới qua `ntfy` mỗi khi tunnel đổi URL), không cần mở port router
- *SSH*: hardening OpenSSH (chỉ dùng key), script thiết lập SSH một chạm cho Windows (`nas` trong LAN và `nas-ts` qua Tailscale), hướng dẫn SSH từ Android
- *Giám sát hệ thống*: **nhiệt độ CPU (`coretemp`) & ổ đĩa (SMART), RAM/swap, CPU, dung lượng SSD/HDD, tình trạng pin & nguồn sạc laptop**, uptime, mạng; biểu đồ 24 giờ; **cảnh báo qua `ntfy`** khi vượt ngưỡng hoặc mất điện

**v1.x (sau MVP)**
- WebDAV (mount ổ mạng trên Windows / app Android khác)
- Terminal SSH tích hợp trong app Android, đồng bộ thư mục 2 chiều trên Android
- Nâng cấp lên Cloudflare Named Tunnel + Cloudflare Access nếu sau này mua tên miền riêng
- Thumbnail video (ffmpeg), lịch sử phiên bản, chia sẻ nội bộ giữa user, 2FA TOTP, dedup, widget Android

**Ngoài phạm vi**: chỉnh sửa tài liệu online, AI tagging, transcoding video thời gian thực, app iOS (có thể dùng PWA tạm).

---

## 2. Kiến trúc kỹ thuật

### 2.1 Sơ đồ tổng thể

```mermaid
flowchart LR
    subgraph CLIENTS["Thiết bị người dùng"]
        AND["App Android (Kotlin + Compose)"]
        WIN["Windows: Trình duyệt/PWA, SSH, ổ mạng"]
        WEBM["Trình duyệt điện thoại / khách"]
    end
    subgraph REMOTE["Lớp truy cập từ xa"]
        TS["Tailscale (đường chính cố định, Web + Android + SSH)"]
        CF["Cloudflare Quick Tunnel (*.trycloudflare.com ngẫu nhiên)"]
        NTFY["ntfy (cảnh báo & gửi URL Quick Tunnel mới)"]
    end
    subgraph SERVER["Ubuntu Server (Laptop Core i7-620M, 4 GB RAM)"]
        subgraph APP["rustdrive (single binary)"]
            WEB["Static UI nhúng"]
            API["REST API - Axum"]
            UPDL["Upload/Download engine"]
            TH["Thumbnail worker"]
            MON["System monitor (sysinfo, coretemp, power)"]
            ALERT["Alert engine (ngưỡng → ntfy)"]
        end
        SSD[("SSD 128 GB: OS, SQLite WAL, thumbs, tmp/")]
        HDD[("HDD 320 GB: /mnt/data/blobs, backup DB")]
        SSHD["OpenSSH (chỉ key, LAN + Tailscale)"]
        SMART["smartd/timer: SMART JSON"]
        PWR["Pin/AC laptop (/sys/class/power_supply)"]
    end
    AND -->|LAN| API
    WIN -->|LAN| API
    AND --> TS
    WIN --> TS
    WEBM --> CF
    AND --> CF
    TS --> API
    TS --> SSHD
    CF --> API
    API --> SSD
    TH --> SSD
    UPDL -->|chunk tạm| SSD
    UPDL -->|blob hoàn chỉnh| HDD
    SMART --> MON
    PWR --> MON
    CF -.->|URL mới| MON
    MON --> ALERT
    ALERT --> NTFY
    NTFY -.->|push| AND
```

### 2.2 Lựa chọn công nghệ

| Lớp | Công nghệ | Lý do |
|---|---|---|
| Runtime | **Tokio** (worker threads = số nhân) | Async I/O, ít thread |
| Web framework | **Axum** + tower-http | Nhẹ, nhanh |
| Database | **SQLite** (WAL) qua `sqlx` trên SSD | Không cần DB server, truy vấn cực nhanh |
| Tìm kiếm | SQLite **FTS5** | Không cần Elasticsearch |
| Lưu file | Blob theo UUID trên HDD + metadata trên SSD | Rename/move chỉ sửa DB, không chạm HDD |
| Mật khẩu | `argon2` | An toàn, chỉnh được memory cost |
| Auth | Cookie session (web) + **token thiết bị** có thu hồi (Android) | Mỗi điện thoại một token riêng |
| Thumbnail | `image` + `fast_image_resize` → WebP | Thuần Rust, sinh lazy lưu trên SSD |
| ZIP stream | `async_zip` | Không tạo file tạm |
| **Giám sát** | `sysinfo` (CPU/RAM/disk/net), đọc `coretemp` (`/sys/class/hwmon/*`), `/sys/class/power_supply/BAT*/AC*` (pin/AC) | Nhẹ, hỗ trợ đầy đủ laptop Intel + pin |
| **SMART ổ đĩa** | `smartctl -j` chạy bằng systemd timer (root) → ghi JSON vào `/run/rustdrive/` | Theo dõi cả SSD 128 GB và HDD 320 GB |
| **Realtime** | Server-Sent Events (SSE) | Nhẹ hơn WebSocket, tương thích tốt qua tunnel |
| **Thông báo** | **ntfy** (mặc định `ntfy.sh` với topic ngẫu nhiên bí mật, hoặc tự host) | Push tới Android không cần Firebase; báo cả cảnh báo lẫn URL Quick Tunnel mới |
| Nhúng UI | `rust-embed` | Một binary duy nhất |
| Frontend web | **Svelte 5 + Vite + TS**, Tailwind, Material Symbols | Bundle nhỏ |
| Upload resumable | Giao thức **tus 1.0** | Có thư viện cho JS và Android, resume khi mất mạng |
| **App Android** | **Kotlin + Jetpack Compose (Material 3)** (đã chốt) | Native, chạy nền ổn định, pin tốt, tích hợp hệ thống sâu |
| Android mạng | OkHttp + Retrofit + kotlinx.serialization, `tus-android-client` | |
| Android nền | **WorkManager** (sao lưu ảnh, upload/download nền) | Đúng chuẩn Android, sống sót qua reboot |
| Android media | **Media3 / ExoPlayer** (stream video có Range), Coil (ảnh) | |
| Android lưu trữ | Room (cache metadata/offline), DataStore + **Android Keystore** (token) | |
| Truy cập từ xa | **Tailscale** (đường chính cố định) + **Cloudflare Quick Tunnel** (`*.trycloudflare.com` miễn phí không cần domain) | Không mở port router |
| SSH | OpenSSH + ed25519 key, fail2ban, ufw; Tailscale SSH (tuỳ chọn) | Chỉ mở cho LAN và Tailscale |

### 2.3 Cấu trúc thư mục dự án

```
rustdrive/
├── Cargo.toml                    # workspace
├── crates/
│   ├── server/                   # binary chính: main, router, config, CLI (fsck, user add...)
│   ├── core/                     # domain: files, folders, users, shares, trash
│   ├── storage/                  # blob store (HDD), chunk assembler (SSD tmp/), quota
│   ├── db/                       # migrations, repositories (SSD)
│   ├── thumbs/                   # thumbnail worker (SSD cache)
│   ├── sysmon/                   # ⭐ giám sát: coretemp, RAM, CPU, SSD/HDD SMART, pin/AC, alert ntfy
│   └── webdav/                   # (v1.x)
├── web/                          # Svelte app → web/dist (nhúng vào binary)
├── android/                      # ⭐ App Android (Gradle, Kotlin, Compose)
│   ├── app/
│   └── core-network/ core-data/ feature-files/ feature-backup/ feature-monitor/
├── deploy/
│   ├── rustdrive.service         # systemd
│   ├── rustdrive-smart.timer     # ⭐ thu thập SMART SSD + HDD định kỳ
│   ├── laptop/                   # ⭐ cấu hình laptop 24/7: logind-lid.conf, hdparm spindown, pin yếu tự tắt
│   ├── remote/                   # ⭐ tailscale-setup.sh, cloudflared-quick.service + script bắt URL ghi /run/rustdrive/quick-tunnel-url
│   ├── ssh/                      # ⭐ sshd hardening, fail2ban jail
│   ├── install.sh                # cài 1 dòng
│   ├── Caddyfile.example
│   ├── Dockerfile
│   └── debian/
├── tools/
│   └── windows/                  # ⭐ setup-ssh.ps1, map-drive.ps1, Windows Terminal profile
├── docs/
└── .github/workflows/            # CI: Rust (x86_64-sse4.2), web, Android APK, release
```

### 2.4 Lược đồ dữ liệu (rút gọn)

```mermaid
erDiagram
    USERS ||--o{ NODES : owns
    USERS ||--o{ SESSIONS : has
    USERS ||--o{ DEVICES : registers
    NODES ||--o{ NODES : "parent_of"
    NODES ||--o{ SHARES : shared_by
    NODES ||--o| BLOBS : "points_to"
    USERS ||--o{ UPLOADS : starts
    DEVICES ||--o{ BACKUP_ITEMS : backs_up
    USERS {
        int id PK
        text username
        text password_hash
        text role
        int quota_bytes
        int used_bytes
    }
    NODES {
        int id PK
        int owner_id FK
        int parent_id FK
        text name
        text kind "file|folder"
        int blob_id FK
        int size
        text mime
        bool starred
        datetime trashed_at
    }
    BLOBS {
        int id PK
        text uuid
        text sha256
        int size
        int ref_count
    }
    SHARES {
        int id PK
        int node_id FK
        text token
        datetime expires_at
    }
    UPLOADS {
        text id PK
        int user_id FK
        int total_size
        int received
    }
    SESSIONS {
        text token PK
        int user_id FK
        datetime expires_at
    }
    DEVICES {
        int id PK
        int user_id FK
        text name
        text token_hash
        datetime last_seen
    }
    BACKUP_ITEMS {
        int id PK
        int device_id FK
        text media_id
        text sha256
        int node_id
    }
    METRICS_HOURLY {
        datetime ts PK
        real cpu_temp_max
        real ram_used_pct
        real disk_used_pct
    }
    ALERT_RULES {
        int id PK
        text metric
        real threshold
        int duration_sec
        text ntfy_topic
    }
```

### 2.5 API chính (REST, prefix `/api/v1`)

| Method | Endpoint | Mô tả |
|---|---|---|
| POST | `/auth/login`, `/auth/logout` | Đăng nhập web |
| POST/GET/DELETE | `/devices` | ⭐ Đăng ký / liệt kê / thu hồi thiết bị Android (token riêng) |
| POST | `/devices/pair` | ⭐ Ghép thiết bị bằng **mã QR** hiển thị trên web |
| GET | `/nodes/{id}/children` | Liệt kê thư mục (phân trang con trỏ) |
| POST/PATCH/DELETE | `/nodes...` | Tạo, đổi tên, di chuyển, gắn sao, xoá vào thùng rác |
| POST/PATCH/HEAD | `/uploads`, `/uploads/{id}` | Upload chunk/resume (tus) |
| GET | `/nodes/{id}/content` | Download / stream (Range) |
| POST | `/download/zip` | ZIP stream |
| GET | `/nodes/{id}/thumb` | Thumbnail |
| GET | `/search`, `/recent`, `/starred`, `/trash` | Các view |
| POST/DELETE | `/shares` | Link chia sẻ |
| POST | `/backup/check` | ⭐ Android gửi danh sách hash, server trả về file nào chưa có (tránh upload trùng) |
| GET | `/system/stats` | ⭐ Ảnh chụp hiện tại: nhiệt độ CPU/ổ, CPU, RAM, swap, disk, net, pin/AC, uptime (admin) |
| GET | `/system/stream` | ⭐ SSE cập nhật 2 giây/lần khi đang mở dashboard |
| GET | `/system/history?range=24h` | ⭐ Lịch sử cho biểu đồ |
| GET | `/system/disks` | ⭐ Danh sách ổ (SSD + HDD), dung lượng, nhiệt độ, SMART |
| GET/PUT | `/system/alerts` | ⭐ Cấu hình ngưỡng cảnh báo + topic ntfy |
| GET | `/system/connectivity` | ⭐ Trạng thái Tailscale / Quick Tunnel (kèm URL hiện tại) / SSH |
| GET | `/admin/users`, `/me/storage` | Quản trị, quota |
| GET | `/.well-known/rustdrive` | ⭐ Thông tin server (phiên bản, danh sách URL hiện có) để app Android tự cấu hình |

### 2.6 Nguyên tắc thiết kế cho máy yếu & laptop 2 ổ đĩa

1. **Streaming mọi nơi**: buffer 64–256 KB, không giữ cả file trong RAM.
2. **Phân tầng SSD + HDD**:
   - **SSD 128 GB**: chứa OS, binary `rustdrive`, SQLite DB (WAL + FTS5), cache thumbnail WebP và thư mục `tmp/` ghép chunk → duyệt thư mục, tìm kiếm, xem thumbnail phản hồi tức thì mà không làm HDD thức giấc.
   - **HDD 320 GB (`/mnt/data/blobs`)**: lưu toàn bộ blob dữ liệu của người dùng + bản backup DB định kỳ; hỗ trợ `hdparm -S` spindown sau một khoảng rảnh để giảm tiếng ồn và nhiệt.
3. **Ghi file atomic**: chunk ghi vào `tmp/` (SSD), ghép xong tính hash rồi `fsync` + `move` sang `blobs/` (HDD).
4. **Thumbnail lazy**, hàng đợi 1 worker với `nice 19` để không làm nóng CPU laptop.
5. **SQLite**: WAL, `synchronous=NORMAL`, pool 4 kết nối.
6. **Phân trang + virtual scroll** cho thư mục lớn (cả web và Android `LazyVerticalGrid`).
7. **Build release**: `lto="fat"`, `codegen-units=1`, `panic="abort"`, `strip=true`; nhắm target `x86-64` (chỉ SSE4.2 + AES-NI, **không bật AVX/AVX2** để chạy chuẩn trên Core i7-620M).
8. **Vận hành laptop 24/7**: `HandleLidSwitch=ignore` (đóng nắp không ngủ), tắt màn hình console (`consoleblank=60`), tận dụng pin laptop như bộ lưu điện UPS mini (tự báo mất điện và tắt máy an toàn khi pin yếu).
9. **Giám sát tiết kiệm**: mặc định lấy mẫu 60 giây/lần; chỉ lấy 2 giây/lần khi có client SSE đang kết nối. Lịch sử 24 giờ giữ trong **ring buffer trong RAM** (1440 điểm, ~50 KB), mỗi giờ gộp một bản ghi vào SQLite giữ 30 ngày.
10. **Không có dịch vụ ngoài bắt buộc**: không Redis, Postgres hay Prometheus.

### 2.7 ⭐ Truy cập từ xa: Tailscale & Cloudflare Quick Tunnel

Cả hai cách đều **không cần mở port router**, hoạt động tốt sau CGNAT và chạy **song song**.

| Tiêu chí | **Tailscale** (đường chính cố định) | **Cloudflare Quick Tunnel** (không cần domain) |
|---|---|---|
| Kiểu truy cập | Mạng riêng: thiết bị có cài Tailscale mới vào được | URL công khai ngẫu nhiên `https://<random>.trycloudflare.com` |
| Cần tên miền riêng | Không (`nas.<tailnet>.ts.net` cố định) | **Không** (Cloudflare cấp miễn phí ngẫu nhiên) |
| Cần cài app trên máy khách | Có (app Tailscale) | Không: mở trình duyệt là dùng, tiện gửi link cho người khác |
| Đổi URL khi khởi động lại | Không, URL cố định | **Có**, mỗi lần restart service `cloudflared` sẽ cấp URL mới |
| Upload file lớn | Không giới hạn kích thước request | **Gói Free giới hạn 100 MB mỗi request** (tus chunk ≤ 50 MB đã xử lý được) |
| Stream video / file lớn | P2P trực tiếp, nhanh và thoải mái | Hạn chế stream video/lưu lượng lớn để tránh bị giới hạn dịch vụ |
| SSH từ xa | **Có**: `ssh user@nas-ts` hoặc Tailscale SSH | **Không** qua Quick Tunnel (cần domain + Cloudflare Access mới dùng được) |
| Chi phí | Miễn phí (gói Personal) | Miễn phí |

**Thiết kế trong RustDrive:**
- `deploy/remote/tailscale-setup.sh`: cài Tailscale, `tailscale up --ssh`, bật `tailscale serve` để có HTTPS tự động.
- `deploy/remote/cloudflared-quick.service`: chạy `cloudflared tunnel --url http://localhost:8080`, kèm wrapper script lọc URL `https://*.trycloudflare.com` từ log stderr và ghi vào `/run/rustdrive/quick-tunnel-url`.
- **Tự đồng bộ URL Quick Tunnel mới**: `rustdrive` theo dõi file `/run/rustdrive/quick-tunnel-url`. Ngay khi phát hiện URL mới (sau khi reboot hoặc restart tunnel):
  1. Cập nhật trang **Kết nối** và **mã QR** trên web.
  2. Gửi thông báo **ntfy** tới điện thoại của bạn kèm link mới để mở trình duyệt hoặc dán vào app khi cần.
- **Nhiều địa chỉ kết nối trong app Android**: `LAN (192.168.x.x)` → `Tailscale (nas.tailnet.ts.net)` → `Cloudflare Quick Tunnel`. App tự thử theo thứ tự (timeout < 1,5 giây) và hiển thị biểu tượng đường đang dùng.
- **Nâng cấp về sau (v1.x)**: nếu sau này bạn mua tên miền trỏ về Cloudflare, chỉ cần chuyển từ Quick Tunnel sang **Named Tunnel + Cloudflare Access** để có URL cố định và SSH qua Cloudflare.

> [!WARNING]
> Android chỉ cho phép **một VPN hoạt động cùng lúc**. Nếu điện thoại đang bật VPN khác thì Tailscale sẽ tắt; khi đó app tự chuyển sang URL Quick Tunnel (lấy từ `ntfy` hoặc nhập từ trang Kết nối).

### 2.8 ⭐ SSH từ Windows và điện thoại

**Phía server** (`deploy/ssh/`, do Infrastructure Maintainer phụ trách):
- `PasswordAuthentication no`, `PermitRootLogin no`, chỉ dùng key `ed25519`, giới hạn `AllowUsers`
- `ufw`: chỉ cho phép SSH từ LAN và giao diện `tailscale0` (không mở port 22 ra Internet)
- `fail2ban` jail cho sshd; tuỳ chọn dùng Tailscale SSH để khỏi phải quản lý key thủ công

**Windows** (`tools/windows/setup-ssh.ps1`, chạy một lần):
1. Kiểm tra / bật OpenSSH Client có sẵn trong Windows 10/11
2. Tạo key `ed25519`, đẩy public key lên server (lần đầu nhập mật khẩu một lần)
3. Ghi `~/.ssh/config` với 2 host ổn định (và mẫu `nas-cf` ghi chú dành cho khi có domain riêng):
   ```
   Host nas        # trong LAN
     HostName 192.168.1.10
   Host nas-ts     # khi đi ra ngoài (qua Tailscale)
     HostName nas.tailnet.ts.net
   # Tuỳ chọn v1.x nếu sau này có domain riêng + Cloudflare Access:
   # Host nas-cf
   #   HostName ssh.domain.com
   #   ProxyCommand cloudflared access ssh --hostname %h
   ```
4. Thêm profile vào **Windows Terminal** ("RustDrive NAS") và hướng dẫn dùng **VS Code Remote-SSH**
5. `map-drive.ps1` (v1.x, sau khi có WebDAV): gắn RustDrive thành ổ mạng; hoặc dùng `rclone mount`

**Điện thoại Android:**
- MVP: dùng **Termius** hoặc **Termux** kết nối tới `nas` (khi ở nhà) hoặc `nas-ts` (qua Tailscale khi ra ngoài). App RustDrive có màn hình **"SSH"** để hiển thị/copy lệnh kết nối, hướng dẫn key và deeplink mở Termius.
- v1.x: **terminal SSH tích hợp** trong app (`sshj` + terminal emulator view), key lưu trong Android Keystore.

### 2.9 ⭐ Giám sát hệ thống server

| Nhóm | Chỉ số | Nguồn dữ liệu |
|---|---|---|
| Nhiệt độ CPU | Từng nhân của Core i7-620M (TjMax 105°C) | `/sys/class/hwmon/*` (`coretemp`), `/sys/class/thermal/thermal_zone*/temp` |
| Nhiệt độ & sức khoẻ ổ | Nhiệt độ, PASSED/FAILED, bad sector, giờ chạy cho **SSD 128 GB + HDD 320 GB** | `smartctl -j` qua timer → `/run/rustdrive/smart.json` |
| Pin & nguồn điện laptop | Đang cắm sạc (AC) hay chạy pin, % pin, dung lượng còn lại | `/sys/class/power_supply/AC*`, `/sys/class/power_supply/BAT*` |
| RAM | Đã dùng, available, page cache, **swap** | `/proc/meminfo` (qua `sysinfo`) |
| CPU | % theo nhân (4 luồng), load average 1/5/15, xung nhịp | `sysinfo`, `/proc/loadavg` |
| Ổ đĩa | Dung lượng SSD (`/`) & HDD (`/mnt/data`), inode, tốc độ đọc/ghi | `statvfs`, `/proc/diskstats` |
| Mạng | Tốc độ up/down, tổng lưu lượng | `/proc/net/dev` |
| Hệ thống | Uptime, kernel/OS, trạng thái service `rustdrive` / `tailscaled` / `cloudflared` | `sysinfo`, systemd |
| Ứng dụng | RAM của `rustdrive`, số upload đang chạy, dung lượng theo user | Nội bộ |

**Cảnh báo (Alert engine → `ntfy`):**
- Ngưỡng mặc định cho **Core i7-620M**:
  - CPU > **85°C** liên tục 2 phút (cảnh báo sớm trước TjMax 105°C)
  - HDD > **50°C**, SSD > **65°C**
  - RAM > **90%**; dung lượng SSD hoặc HDD > **90%**; SMART FAILED / tăng bad sector
  - **Mất nguồn AC** (đang chạy pin) và cảnh báo khẩn khi **pin < 20%**; script laptop tự tắt máy an toàn khi **pin < 15%**
  - Service `tailscaled` hoặc `cloudflared` ngừng chạy
- Kênh thông báo: **ntfy** (gửi HTTP POST tới topic bí mật trên `ntfy.sh` hoặc instance `ntfy` tự host). Có webhook JSON dự phòng.
- Chống spam: cooldown 30 phút cho mỗi loại cảnh báo, gửi thêm thông báo "đã hồi phục" khi chỉ số trở lại bình thường.

---

## 3. Thiết kế UI/UX

### 3.1 Web (phong cách Google Drive)

```
┌──────────────────────────────────────────────────────────────┐
│ ☰  RustDrive     [ 🔍 Tìm trong Drive              ]  🌡58° 👤│
├────────────┬─────────────────────────────────────────────────┤
│ [+ Mới]    │ Drive của tôi > Ảnh > 2026          ▦ ☰  ⓘ     │
│ 🏠 Drive    │ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐            │
│ 🕘 Gần đây  │ │ 📁   │ │ 🖼   │ │ 🎬   │ │ 📄   │            │
│ ⭐ Có sao   │ └──────┘ └──────┘ └──────┘ └──────┘            │
│ 🔗 Đã chia  │                                                 │
│ 🗑 Thùng rác│                                                 │
│ ── Admin ── │                         ┌ Đang tải lên (3) ─┐  │
│ 📊 Hệ thống │                         │ a.zip ▓▓▓▓░ 70%   │  │
│ 🌐 Kết nối  │                         └───────────────────┘  │
│ ▓▓▓░ 21/50GB│                                                 │
└────────────┴─────────────────────────────────────────────────┘
```

**Dashboard "Hệ thống"** (admin):
```
┌ Nhiệt độ CPU ┐ ┌ RAM ──────────┐ ┌ CPU (i7-620M) ┐ ┌ Nguồn & Uptime ┐
│   🌡 58°C     │ │ ◔ 1180/4096MB │ │ ▁▂▃▂▁ 14%     │ │ 🔌 AC · Pin 100%│
│ ▁▂▂▃▅▃▂ 24h  │ │ Swap 0%       │ │ Load 0.4      │ │ ⏱ 14 ngày       │
└──────────────┘ └───────────────┘ └───────────────┘ └─────────────────┘
┌ Ổ đĩa ───────────────────────────────────────────────────────────────┐
│ /          SSD 128GB   ▓▓▓░░░░░ 38%   39°C   ✅ SMART PASSED         │
│ /mnt/data  HDD 320GB   ▓▓▓▓▓▓░░ 74%   37°C   ✅ SMART PASSED         │
└──────────────────────────────────────────────────────────────────────┘
┌ Kết nối ─────────────────────────────────────────────────────────────┐
│ ✅ Tailscale: nas.tailnet.ts.net                                     │
│ ✅ Quick Tunnel: https://abc-xyz.trycloudflare.com  [ Gửi lại ntfy ] │
│ ✅ SSH (key-only, LAN + Tailscale)   [ Hiện mã QR ghép điện thoại ]   │
└──────────────────────────────────────────────────────────────────────┘
```

- Biểu đồ dùng **uPlot** (~45 KB), chỉ tải khi mở dashboard (lazy chunk)
- Màu theo trạng thái: xanh / vàng (gần ngưỡng) / đỏ (vượt ngưỡng)
- Material 3, phím tắt, menu chuột phải, kéo-thả, preview toàn màn hình, toast + Hoàn tác, mobile responsive, WCAG AA

### 3.2 ⭐ App Android (Kotlin + Jetpack Compose)

**Điều hướng dưới (Bottom navigation):** `Drive` · `Ảnh` · `Đã chia sẻ` · `Server` · `Tài khoản`

| Màn hình | Nội dung |
|---|---|
| Onboarding | Quét **QR** từ web admin, hoặc nhập URL thủ công; tự phát hiện server trong LAN (mDNS) |
| Drive | Lưới/danh sách, FAB "+" (upload, tạo thư mục, chụp ảnh), kéo xuống để làm mới, chọn nhiều |
| Ảnh | Dòng thời gian ảnh/video đã sao lưu, theo ngày |
| Xem trước | Ảnh (zoom, vuốt), video/audio qua ExoPlayer, PDF (`PdfRenderer`), text |
| Upload/Download | Thông báo tiến trình trên thanh trạng thái, tạm dừng/tiếp tục, tự resume khi đổi mạng |
| Sao lưu | Chọn album, chỉ qua Wi-Fi, chỉ khi sạc, giữ hay xoá bản gốc |
| **Server** | Nhiệt độ CPU/ổ, RAM, CPU, SSD/HDD, SMART, trạng thái pin/AC, biểu đồ, đường kết nối đang dùng (LAN/Tailscale/Quick Tunnel), nút **SSH** |
| Cài đặt | Hồ sơ server, thứ tự đường kết nối, topic **ntfy** nhận cảnh báo, khoá app bằng vân tay, cache offline |

**Tích hợp hệ thống:** Share-intent ("Chia sẻ tới RustDrive"), **Storage Access Framework DocumentsProvider** (v1.x), Material You (dynamic color), dark mode.

---

## 4. 👥 Đội agent & phân công vai trò

| Agent | Vai trò trong dự án | Sản phẩm bàn giao |
|---|---|---|
| 🎯 **AgentsOrchestrator** | Điều phối pipeline, quality gate, retry/escalate | Báo cáo trạng thái |
| 📋 **project-manager-senior** | Spec thành task list, giữ đúng phạm vi | `project-tasks/rustdrive-tasklist.md` |
| 🏃 **product-sprint-prioritizer** | Chia sprint, ưu tiên | `project-docs/sprint-plan.md` |
| 🏗 **ArchitectUX** | Kiến trúc, design tokens web + Android (chung bảng màu) | `rustdrive-architecture.md`, `tokens.css`, `Theme.kt` |
| 🎨 **UI Designer / Brand Guardian** | Logo, icon app Android (adaptive icon), mockup web + mobile | `docs/design/` |
| 🦀 **Backend Architect** | Lõi Rust: API, storage phân tầng SSD/HDD, auth, thiết bị, thumbnail, share, **crate `sysmon` + alert `ntfy`** | `crates/*` |
| 🖥 **Frontend Developer** | Web Svelte: file browser, uploader, **dashboard hệ thống, trang Kết nối, QR ghép** | `web/*` |
| 📱 **Mobile App Builder** | App Android **Kotlin/Compose**: duyệt file, sao lưu ảnh, ExoPlayer, chuyển kết nối, màn hình Server, SSH | `android/*` |
| ⚡ **Rapid Prototyper** | Spike: upload/Range trên `x86_64` (không AVX); spike tus chunk 50 MB qua Quick Tunnel + Tailscale; spike đọc `coretemp`, SMART và pin/AC laptop | `spikes/` |
| 🚀 **DevOps Automator** | CI/CD Rust (`x86_64` SSE4.2 + ARM tuỳ chọn) + web + **APK ký số**, `.deb`, Docker, systemd | `.github/workflows/`, `deploy/` |
| 🛡 **Infrastructure Maintainer** | **Tailscale, Quick Tunnel + đẩy URL qua ntfy, hardening SSH, ufw, fail2ban, SMART timer, cấu hình laptop 24/7**, script Windows, backup | `deploy/remote/`, `deploy/ssh/`, `deploy/laptop/`, `tools/windows/`, `docs/ops-guide.md` |
| ☁️ **Cloudflare specialist** | Cấu hình `cloudflared` Quick Tunnel, wrapper bắt URL ngẫu nhiên và tài liệu hướng dẫn nâng cấp lên Named Tunnel + Access khi có domain | `deploy/remote/`, `docs/cloudflare-tunnel.md` |
| 🔐 **security-audit** | Review: path traversal, auth, token thiết bị, QR ghép, SSH, quyền endpoint `/system/*`, topic `ntfy` bí mật | `docs/security-review.md` |
| 🧪 **EvidenceQA** | QA từng task, có screenshot web + Android emulator | `qa/evidence/` |
| 🔌 **API Tester** | Test API, tus qua Quick Tunnel/Tailscale, Range, SSE, webhook `ntfy` | `tests/api/` |
| 📊 **Performance Benchmarker** | Đo RAM/CPU/nhiệt độ trên **laptop Core i7-620M (4 GB RAM, SSD 128 GB + HDD 320 GB)**; pin/RAM app Android | `docs/benchmarks.md` |
| ✅ **testing-reality-checker** | Nghiệm thu cuối, mặc định "NEEDS WORK" | `docs/release-certification.md` |
| 📝 **marketing-content-creator** | README, hướng dẫn cài server, app Android, Windows SSH, Tailscale, Quick Tunnel, `ntfy` (có ảnh) | `README.md`, `docs/*.md` |

---

## 5. 🔄 Pipeline & lộ trình

```mermaid
flowchart LR
    P0["P0: Spec & Spike - 1 tuần"] --> P1["P1: Kiến trúc & Design - 1 tuần"]
    P1 --> P2["P2: Lõi backend + sysmon - 3 tuần"]
    P1 --> P3["P3: Frontend web - 3 tuần"]
    P2 --> P4["P4: Tích hợp web + giám sát - 1.5 tuần"]
    P3 --> P4
    P2 --> P5["P5: App Android Kotlin - 4 tuần"]
    P1 --> P6["P6: Remote, SSH & Laptop 24/7 - 1.5 tuần"]
    P4 --> P7["P7: Tối ưu, bảo mật, đóng gói - 1.5 tuần"]
    P5 --> P7
    P6 --> P7
    P7 --> P8["P8: Nghiệm thu & phát hành - 0.5 tuần"]
```

| Tuần | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P0 Spec & Spike | ██ | | | | | | | | | | | |
| P1 Kiến trúc | | ██ | | | | | | | | | | |
| P2 Backend | | | ██ | ██ | ██ | | | | | | | |
| P3 Web | | | ██ | ██ | ██ | | | | | | | |
| P6 Remote, SSH & Laptop | | | ██ | ▓ | | | | | | | | |
| P4 Tích hợp | | | | | | ██ | ▓ | | | | | |
| P5 Android (Kotlin) | | | | | | ██ | ██ | ██ | ██ | | | |
| P7 Tối ưu & đóng gói | | | | | | | | | | ██ | ██ | |
| P8 Phát hành | | | | | | | | | | | | ██ |

**Tổng ước tính: khoảng 12 tuần.** Mỗi task đi qua vòng **Dev ↔ QA**, tối đa 3 lần retry, quá số lần đó thì escalate.

---

### Phase 0: Spec & kiểm chứng khả thi (Tuần 1)

| ID | Task | Agent | Tiêu chí hoàn thành |
|---|---|---|---|
| T0.1 | Viết spec `project-specs/rustdrive-setup.md` | project-manager-senior | Spec được duyệt, mọi yêu cầu đánh số |
| T0.2 | Task list + chia sprint | project-manager-senior, product-sprint-prioritizer | Có ước lượng |
| T0.3 | Spike: stream upload 5 GB (chunk SSD → blob HDD) + Range trên laptop Core i7-620M / `x86_64` | Rapid Prototyper | RAM < 50 MB, tốc độ ≥ 90% băng thông HDD, chạy tốt không cần AVX |
| T0.4 | Spike: upload tus chunk 50 MB **qua Cloudflare Quick Tunnel** (`*.trycloudflare.com`) và **qua Tailscale** | Rapid Prototyper | Upload 2 GB thành công, resume được |
| T0.5 | Spike: đọc `coretemp`, SMART (SSD + HDD), pin/AC (`/sys/class/power_supply`) và fallback VM không có cảm biến | Rapid Prototyper | Đọc đúng nhiệt độ + pin laptop; VM trả "N/A" không bị crash |

**🚦 Gate 0**: Spike đạt chỉ tiêu → sang Phase 1.

### Phase 1: Kiến trúc & thiết kế (Tuần 2)

| ID | Task | Agent | Tiêu chí hoàn thành |
|---|---|---|---|
| T1.1 | Tài liệu kiến trúc + ADR (SQLite SSD, blob HDD, tus, Kotlin native, SSE, Tailscale + Quick Tunnel, ntfy) | ArchitectUX + Backend Architect | `rustdrive-architecture.md` |
| T1.2 | Lược đồ DB + migration | Backend Architect | `sqlx migrate run` OK |
| T1.3 | **OpenAPI** (hợp đồng chung cho web và Android Kotlin) | Backend Architect | `docs/openapi.yaml` hợp lệ, sinh được client TS + Kotlin |
| T1.4 | Design tokens + mockup web (10 màn hình) + **Android (9 màn hình)** | ArchitectUX + UI Designer | Có dashboard Hệ thống và màn Server trên Android |
| T1.5 | Khung workspace Cargo + Svelte + **Gradle Android (Kotlin)** + CI | DevOps Automator | CI xanh cho cả 3 phần |

**🚦 Gate 1**: Đủ deliverable kiến trúc + design + OpenAPI.

### Phase 2: Lõi backend Rust (Tuần 3–5)

| ID | Task | Agent | QA |
|---|---|---|---|
| T2.1 | Config (đường dẫn DB trên SSD, blobs trên HDD, topic ntfy), logging, health check | Backend Architect | API Tester |
| T2.2 | Auth: admin lần đầu, login, session, Argon2, rate-limit | Backend Architect | API Tester + security-audit |
| T2.3 | ⭐ Thiết bị: đăng ký, **ghép bằng QR (mã một lần, hết hạn 5 phút)**, thu hồi token | Backend Architect | security-audit |
| T2.4 | CRUD node, chặn path traversal | Backend Architect | API Tester |
| T2.5 | Blob storage (HDD) + tus upload/resume (chunk ≤ 50 MB vào SSD `tmp/`), quota, ghi atomic | Backend Architect | API Tester |
| T2.6 | Download Range, ETag, ZIP stream | Backend Architect | API Tester |
| T2.7 | Thùng rác + job dọn dẹp | Backend Architect | API Tester |
| T2.8 | Thumbnail worker (1 luồng, cache trên SSD) | Backend Architect | Performance Benchmarker |
| T2.9 | Tìm kiếm FTS5, Recent, Starred | Backend Architect | API Tester |
| T2.10 | Link chia sẻ | Backend Architect | security-audit |
| T2.11 | ⭐ `/backup/check`: đối chiếu hash để Android không upload trùng | Backend Architect | API Tester |
| T2.12 | ⭐ Crate `sysmon`: thu thập `coretemp`, RAM, CPU, SSD/HDD, mạng, **pin/AC**, ring buffer, gộp theo giờ | Backend Architect | Performance Benchmarker (overhead < 1% CPU) |
| T2.13 | ⭐ Đọc SMART JSON (SSD + HDD) + `rustdrive-smart.timer` | Backend Architect + Infrastructure Maintainer | API Tester |
| T2.14 | ⭐ API `/system/*` + SSE stream + đọc `/run/rustdrive/quick-tunnel-url` (chỉ admin) | Backend Architect | API Tester + security-audit |
| T2.15 | ⭐ Alert engine → **ntfy**: ngưỡng CPU 85°C / HDD 50°C / mất nguồn AC / pin < 20% / đổi URL Quick Tunnel, cooldown 30 phút | Backend Architect | API Tester (giả lập sensor + mock ntfy) |
| T2.16 | Admin API: user, quota | Backend Architect | API Tester |

**🚦 Gate 2**: Coverage `core`/`storage`/`sysmon` ≥ 80%, toàn bộ test API pass, RAM idle ≤ 30 MB.

### Phase 3: Frontend web (Tuần 3–5, song song, dùng mock API từ OpenAPI)

| ID | Task | Agent | QA |
|---|---|---|---|
| T3.1 | App shell, router, theme, API client sinh từ OpenAPI | Frontend Developer | EvidenceQA |
| T3.2 | Đăng nhập + thiết lập lần đầu | Frontend Developer | EvidenceQA |
| T3.3 | File browser, virtual scroll, chọn nhiều | Frontend Developer | EvidenceQA |
| T3.4 | Menu chuột phải, phím tắt, kéo-thả | Frontend Developer | EvidenceQA |
| T3.5 | Uploader resumable + panel tiến trình | Frontend Developer | EvidenceQA |
| T3.6 | Trình xem trước | Frontend Developer | EvidenceQA |
| T3.7 | Tìm kiếm, Gần đây, Có sao, Thùng rác | Frontend Developer | EvidenceQA |
| T3.8 | Chia sẻ + trang công khai | Frontend Developer | EvidenceQA |
| T3.9 | ⭐ **Dashboard Hệ thống** (nhiệt độ CPU/SSD/HDD, RAM 4 GB, pin/AC, biểu đồ uPlot, SSE, cài đặt ngưỡng & topic ntfy) | Frontend Developer | EvidenceQA |
| T3.10 | ⭐ **Trang Kết nối** (trạng thái Tailscale, URL Quick Tunnel hiện tại, SSH, QR ghép thiết bị, quản lý thiết bị) | Frontend Developer | EvidenceQA |
| T3.11 | Admin user/quota + đồng hồ dung lượng + chỉ báo nhiệt độ trên header | Frontend Developer | EvidenceQA |
| T3.12 | Responsive mobile + a11y | Frontend Developer | EvidenceQA + web-design-guidelines |

**🚦 Gate 3**: Có screenshot desktop + mobile, Lighthouse ≥ 90, bundle chính ≤ 150 KB (dashboard tách lazy chunk riêng).

### Phase 4: Tích hợp web + giám sát (Tuần 6–7)

| ID | Task | Agent | QA |
|---|---|---|---|
| T4.1 | Nhúng `web/dist` vào binary, SPA fallback | Backend Architect | EvidenceQA |
| T4.2 | E2E Playwright cho các luồng chính, gồm cả dashboard và cảnh báo | API Tester + EvidenceQA | — |
| T4.3 | Kiểm thử cảnh báo thật: chạy `stress-ng` tăng nhiệt CPU, ghi đầy ổ test → nhận push qua `ntfy` | Performance Benchmarker | Nhận thông báo trong ≤ 3 phút |
| T4.4 | PWA manifest + service worker | Frontend Developer | EvidenceQA |

### Phase 5: ⭐ App Android Kotlin (Tuần 6–9)

| ID | Task | Agent | QA |
|---|---|---|---|
| T5.1 | Khung app Kotlin: kiến trúc module, Hilt DI, theme Material 3/You, điều hướng | Mobile App Builder | EvidenceQA (emulator screenshot) |
| T5.2 | Onboarding: quét QR, nhập URL, phát hiện mDNS trong LAN, lưu token vào Android Keystore | Mobile App Builder | EvidenceQA + security-audit |
| T5.3 | **Connection manager**: tự thử `LAN → Tailscale → Quick Tunnel`, health check < 1,5s, cập nhật URL Quick Tunnel mới khi người dùng bấm link từ `ntfy` | Mobile App Builder | API Tester (tắt Wi-Fi, chuyển 4G, bật/tắt Tailscale) |
| T5.4 | Duyệt file: lưới/danh sách, phân trang, thumbnail (Coil), thao tác file | Mobile App Builder | EvidenceQA |
| T5.5 | Upload/download nền bằng WorkManager + tus, thông báo tiến trình, resume khi đổi mạng | Mobile App Builder | EvidenceQA |
| T5.6 | Xem trước: ảnh, video/audio (ExoPlayer, stream có Range), PDF | Mobile App Builder | EvidenceQA |
| T5.7 | **Tự động sao lưu ảnh/video** (MediaStore, Wi-Fi/sạc, chống trùng bằng `/backup/check`) | Mobile App Builder | Performance Benchmarker (pin) |
| T5.8 | Share-intent "Chia sẻ tới RustDrive", file offline (Room) | Mobile App Builder | EvidenceQA |
| T5.9 | **Màn hình Server**: nhiệt độ CPU/ổ, RAM, CPU, SSD/HDD, SMART, trạng thái pin/AC, biểu đồ, đường kết nối đang dùng | Mobile App Builder | EvidenceQA |
| T5.10 | Thông báo cảnh báo: hướng dẫn đăng ký topic trên app **ntfy** (mở deeplink) + WorkManager poll dự phòng 15 phút | Mobile App Builder | API Tester |
| T5.11 | Màn hình **SSH**: hiển thị/copy lệnh `ssh user@nas` & `nas-ts`, export key, deeplink Termius | Mobile App Builder | EvidenceQA |
| T5.12 | Khoá app bằng sinh trắc học, cài đặt | Mobile App Builder | EvidenceQA |
| T5.13 | Build release: R8, ký APK/AAB trong CI, đăng lên GitHub Releases | DevOps Automator | APK ≤ 15 MB |

**🚦 Gate 5**: Test trên Android 8, 11, 14 (emulator + ít nhất một máy thật), xoay màn hình, chế độ tiết kiệm pin, chuyển Wi-Fi ↔ 4G giữa lúc upload không mất dữ liệu.

### Phase 6: ⭐ Truy cập từ xa, SSH & Laptop 24/7 (Tuần 3–4, song song)

| ID | Task | Agent | Tiêu chí hoàn thành |
|---|---|---|---|
| T6.1 | Hardening SSH: key-only, ufw (chỉ LAN + `tailscale0`), fail2ban, `deploy/ssh/` | Infrastructure Maintainer | Đăng nhập bằng mật khẩu bị từ chối; brute-force bị chặn |
| T6.2 | `tailscale-setup.sh`: cài, `up --ssh`, `serve` HTTPS, hướng dẫn cài trên Windows/Android | Infrastructure Maintainer | Từ 4G truy cập được web + SSH qua Tailscale |
| T6.3 | `cloudflared-quick.service`: chạy Quick Tunnel (`*.trycloudflare.com`), script bắt URL ghi vào `/run/rustdrive/quick-tunnel-url` | Infrastructure Maintainer + Cloudflare specialist | Restart service thấy URL mới xuất hiện ở `/run/rustdrive/quick-tunnel-url` và gửi về `ntfy` trong < 30 giây |
| T6.4 | Tài liệu nâng cấp sang Named Tunnel + Cloudflare Access khi có domain riêng | Cloudflare specialist | `docs/cloudflare-tunnel.md` rõ ràng, sẵn sàng cho v1.x |
| T6.5 | `tools/windows/setup-ssh.ps1` + profile Windows Terminal + hướng dẫn VS Code Remote-SSH | Infrastructure Maintainer | Máy Windows sạch: chạy script xong `ssh nas` và `ssh nas-ts` đều chạy ngay |
| T6.6 | ⭐ Cấu hình **laptop 24/7** (`deploy/laptop/`): đóng nắp không ngủ (`logind`), tắt màn hình, `hdparm` spindown HDD 320 GB, tự tắt máy an toàn khi mất điện pin < 15% | Infrastructure Maintainer | Gập nắp laptop vẫn ping/SSH bình thường; rút sạc pin < 15% tự shutdown sạch |
| T6.7 | Hướng dẫn SSH trên Android (Termius/Termux qua LAN + Tailscale) | marketing-content-creator | Có ảnh chụp từng bước |
| T6.8 | Review bảo mật lớp truy cập từ xa & topic `ntfy` | security-audit | Không còn lỗi High/Critical |

**🚦 Gate 6**: Kịch bản "đi ra ngoài": điện thoại dùng 4G và laptop Windows ở quán cà phê đều vào được web và SSH qua Tailscale, đồng thời mở được web qua Quick Tunnel `*.trycloudflare.com` (nhận link từ `ntfy`).

### Phase 7: Tối ưu, bảo mật, đóng gói (Tuần 10–11)

| ID | Task | Agent | Tiêu chí hoàn thành |
|---|---|---|---|
| T7.1 | Benchmark server trên **laptop Core i7-620M (4 GB RAM, SSD 128 GB + HDD 320 GB)** | Performance Benchmarker | Đạt các chỉ số ở mục 1.1; kiểm tra không dính lỗi `SIGILL` (không AVX) |
| T7.2 | Benchmark Android: RAM, pin khi sao lưu 1.000 ảnh, độ mượt (Macrobenchmark) | Performance Benchmarker | Không bị ANR, scroll 60 fps |
| T7.3 | Audit bảo mật toàn hệ thống (OWASP, token, QR, `/system/*`, tunnel, `ntfy`) | security-audit | Không còn lỗi High/Critical |
| T7.4 | Build release ưu tiên **`x86_64` musl (tương thích SSE4.2/AES-NI)** + ARM tuỳ chọn, `.deb`, Docker | DevOps Automator | Artifact trên GitHub Releases |
| T7.5 | `install.sh` một dòng: cài RustDrive (chia SSD/HDD) + hỏi bật Tailscale / Quick Tunnel / hardening SSH / cấu hình laptop 24/7 | Infrastructure Maintainer | Máy Ubuntu sạch → chạy đủ trong < 10 phút |
| T7.6 | Backup/restore (SQLite `.backup` từ SSD sang HDD + rsync blobs) | Infrastructure Maintainer | Khôi phục thành công |
| T7.7 | Tài liệu: cài server trên laptop, app Android, Windows SSH, Tailscale, Quick Tunnel, `ntfy`, FAQ | marketing-content-creator | Người mới làm theo được |

### Phase 8: Nghiệm thu & phát hành (Tuần 12)

| ID | Task | Agent | Tiêu chí hoàn thành |
|---|---|---|---|
| T8.1 | Nghiệm thu tích hợp cuối theo spec (web + Android + remote + SSH + giám sát laptop) | testing-reality-checker | Kết luận READY |
| T8.2 | Tag `v1.0.0`, phát hành binary + `.deb` + APK, release notes | DevOps Automator + Orchestrator | Đã công bố |

---

## 6. 🧪 Chiến lược kiểm thử & quality gate

| Tầng | Công cụ | Người chịu trách nhiệm |
|---|---|---|
| Unit Rust | `cargo test`, `proptest` (đường dẫn), mock sensor cho `sysmon` | Backend Architect |
| Integration API | `axum-test`, `reqwest` | API Tester |
| Web | Vitest + Playwright (screenshot) | Frontend Developer + EvidenceQA |
| Android | JUnit, Compose UI test, Espresso, Macrobenchmark | Mobile App Builder + EvidenceQA |
| Mạng/Remote | Script kiểm tra qua Tailscale + Quick Tunnel; mô phỏng mạng chập chờn (`tc netem`) | API Tester + Infrastructure Maintainer |
| Hiệu năng | `oha`, VmRSS, `heaptrack`, Android Profiler trên Core i7-620M | Performance Benchmarker |
| Bảo mật | `cargo audit`, `cargo deny`, MobSF (APK), review sshd | security-audit |

**Các ca biên bắt buộc phải test:**
- Tên file tiếng Việt có dấu, tên chứa `../`, file 0 byte, file > 4 GB
- Mất mạng ở 50% khi upload, ổ đĩa đầy, mất điện khi đang ghi, thư mục 50.000 file
- ⭐ Điện thoại chuyển Wi-Fi nhà → 4G giữa lúc upload (tự chuyển sang Tailscale/Quick Tunnel rồi resume)
- ⭐ Upload file 3 GB qua Quick Tunnel (chunk ≤ 50 MB)
- ⭐ Restart `cloudflared` → nhận URL `*.trycloudflare.com` mới qua `ntfy` trong < 30 giây
- ⭐ Rút sạc laptop → nhận cảnh báo mất nguồn AC qua `ntfy`; đóng nắp laptop → server vẫn chạy bình thường
- ⭐ Máy không có cảm biến nhiệt (VM trong CI): hiển thị "N/A", không lỗi
- ⭐ Nhiệt độ vượt ngưỡng (85°C): nhận đúng một thông báo (cooldown), sau đó có thông báo "đã hồi phục"
- ⭐ User thường gọi `/system/*` → 403
- ⭐ Mã QR ghép dùng lại lần hai hoặc dùng sau khi hết hạn → bị từ chối

**Vòng Dev ↔ QA:**
```
Dev làm task → QA kiểm tra (có bằng chứng)
  ├─ PASS → sang task tiếp theo
  └─ FAIL → quay lại Dev kèm feedback (tối đa 3 lần) → quá 3 lần: BLOCKED, escalate
```

---

## 7. ⚠️ Rủi ro & cách giảm thiểu

| Rủi ro | Mức độ | Giảm thiểu |
|---|---|---|
| **HDD 320 GB cũ / có nguy cơ bad sector** | Cao | Theo dõi SMART hàng ngày, cảnh báo sớm qua `ntfy`, sao lưu SQLite DB trên cả SSD lẫn HDD |
| **Nhiệt độ laptop đời cũ (Core i7-620M)** | Cao | Vệ sinh/thay keo tản nhiệt trước khi chạy 24/7; thumbnail chạy 1 worker `nice 19`; cảnh báo ở 85°C |
| **Quick Tunnel đổi URL khi reboot / rớt mạng** | Trung bình | Tự bắt URL mới và gửi ngay qua `ntfy`; khuyến nghị dùng Tailscale làm đường chính cố định |
| Cloudflare giới hạn 100 MB/request, điều khoản về video | Trung bình | Chunk ≤ 50 MB; stream video ưu tiên qua Tailscale |
| Laptop mất điện đột ngột | Trung bình | Tận dụng pin laptop như UPS mini; cảnh báo qua `ntfy` và tự `shutdown` sạch khi pin < 15% |
| Android dừng tác vụ nền (Doze, tiết kiệm pin hãng) | Cao | WorkManager + foreground service khi upload; hướng dẫn tắt tối ưu pin cho app |
| Xung đột VPN trên Android (chỉ một VPN) | Trung bình | Tự fallback sang Quick Tunnel; báo rõ trong app |
| Lộ SSH ra Internet | Cao | Không mở port 22; chỉ cho LAN + Tailscale; key-only + fail2ban |
| Lệch giữa DB (SSD) và blob (HDD) | Cao | Ghi atomic, lệnh `rustdrive fsck` đối soát và dọn blob mồ côi |
| Binary dùng nhầm lệnh AVX gây crash trên i7-620M | Trung bình | Khoá target CPU `x86-64` (baseline/SSE4.2) trong CI và test trực tiếp trên máy |
| Phạm vi phình to | Cao | PM giữ đúng MVP; WebDAV, terminal SSH tích hợp và Named Tunnel để sang v1.x |

---

## 8. 📁 Cấu trúc tài liệu pipeline

```
project-specs/rustdrive-setup.md        ← T0.1
project-tasks/rustdrive-tasklist.md     ← T0.2
project-docs/rustdrive-architecture.md  ← T1.1
docs/openapi.yaml                       ← T1.3 (hợp đồng chung web + Android Kotlin)
docs/remote-access.md                   ← T6.2, T6.3
docs/cloudflare-tunnel.md               ← T6.4
docs/ssh-windows.md, ssh-android.md     ← T6.5, T6.7
docs/benchmarks.md                      ← T7.1, T7.2
docs/security-review.md                 ← T7.3
docs/release-certification.md           ← T8.1
qa/evidence/task-XX/                    ← EvidenceQA
```

---

## 9. 🚀 Lệnh khởi chạy pipeline (sau khi bạn duyệt)

```
Spawn agents-orchestrator chạy pipeline cho project-specs/rustdrive-setup.md:
project-manager-senior → ArchitectUX →
  song song [Backend Architect | Frontend Developer | Infrastructure Maintainer] ↔ EvidenceQA / API Tester →
  Mobile App Builder ↔ EvidenceQA →
Performance Benchmarker → security-audit → testing-reality-checker.
Mỗi task phải PASS QA mới được chuyển sang task tiếp theo.
```

---

## 10. ✅ Tóm tắt quyết định

### Đã chốt
- **Truy cập từ xa**: dùng cả **Tailscale** (đường chính cố định cho web, app, SSH, file lớn) và **Cloudflare Quick Tunnel** (`*.trycloudflare.com` ngẫu nhiên miễn phí, tự gửi link mới qua `ntfy`).
- **App Android**: **Kotlin + Jetpack Compose** (native).
- **Thông báo cảnh báo**: **ntfy**.
- **Phần cứng server**: **Laptop Intel Core i7-620M, RAM 4 GB, SSD 128 GB + HDD 320 GB** (phân tầng SSD cho OS/DB/thumbs/tmp và HDD cho blobs).

### Mặc định đề xuất (xác nhận nếu đồng ý để bắt đầu Phase 0)
- **Frontend web**: Svelte 5 (nhẹ, ≤ 150 KB gzip).
- **Số người dùng**: hỗ trợ đa người dùng + quota (tạo sẵn 1 admin, có thể thêm thành viên gia đình sau).
- **WebDAV & terminal SSH tích hợp trong app**: để v1.x để giữ MVP gọn và đúng tiến độ.
- **Tên dự án**: `RustDrive`.
