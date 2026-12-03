# Kiến trúc Kỹ thuật Hệ thống RustDrive (MVP v1.0)

> **Dự án**: RustDrive — NAS cá nhân kiểu Google Drive tối ưu cho phần cứng cũ chạy 24/7  
> **Phiên bản tài liệu**: 1.0 (Phase 1 — Task 1.1)  
> **Tác giả**: ArchitectUX  
> **Tham chiếu đầu vào**: [`rustdrive-setup.md`](file:///e:/APP/Drive/project-specs/rustdrive-setup.md), [`PHASE0-SPIKE-REPORT.md`](file:///e:/APP/Drive/spikes/PHASE0-SPIKE-REPORT.md), [`PLAN.md`](file:///e:/APP/Drive/PLAN.md)  
> **Phần cứng mục tiêu**: Laptop **Intel Core i7-620M** (Arrandale 2 nhân / 4 luồng, SSE4.2 + AES-NI, **không AVX/AVX2**), **4 GB RAM**, **SSD 128 GB** + **HDD 320 GB**, Ubuntu Server 22.04/24.04 LTS (`x86_64`)

---

## 1. Mục tiêu kiến trúc & Ràng buộc cốt lõi

Kiến trúc RustDrive được thiết kế xoay quanh triết lý **Zero-Overhead Single-Binary NAS**: vận hành bền bỉ 24/7 trên phần cứng laptop đời cũ với tổng mức sử dụng tài nguyên cực thấp, không phụ thuộc các dịch vụ trung gian nặng nề (`Redis`, `PostgreSQL`, `Prometheus`, `Elasticsearch`), đồng thời vẫn mang lại trải nghiệm đồng bộ kiểu Google Drive trên Web/PWA và Android Native.

Các ràng buộc bất biến dẫn dắt toàn bộ thiết kế:
- **Tập lệnh CPU (`REQ-HW-002`, `REQ-NFR-006`)**: Binary biên dịch cố định ở baseline `x86-64` (tối đa SSE4.2 + AES-NI), tuyệt đối không phát sinh lệnh AVX/AVX2 gây `SIGILL` trên Core i7-620M.
- **Ngân sách bộ nhớ (`REQ-NFR-001`, `REQ-NFR-002`)**: Tiến trình `rustdrive` giữ `VmRSS <= 30 MB` khi idle và `<= 80 MB` khi phục vụ đồng thời 5 luồng upload/download nhờ cơ chế I/O streaming buffer `64 KiB` (tối đa `256 KiB`), nhường phần lớn trong 4 GB RAM cho OS page cache.
- **Phân tầng 2 ổ đĩa (`REQ-HW-004`, `REQ-HW-005`)**: SSD 128 GB đảm nhiệm toàn bộ hot path (OS, binary, SQLite WAL+FTS5, thumbnail cache WebP, `tmp/` upload chunks); HDD 320 GB (`/mnt/data`) đảm nhiệm lưu trữ lạnh/ấm (`/mnt/data/blobs`, backup DB định kỳ) và tự động spindown qua `hdparm` khi rảnh.
- **Truy cập từ xa không mở port (`REQ-REM-001`..`006`)**: Hoạt động sau CGNAT qua **Tailscale** (đường chính cố định) song song **Cloudflare Quick Tunnel** (`*.trycloudflare.com` có giới hạn `100 MB/request`) và thông báo đẩy **ntfy**.

---

## 2. Sơ đồ Tổng thể Hệ thống & Phân tầng Lưu trữ 2 Ổ đĩa

### 2.1 Sơ đồ kiến trúc tổng thể

```mermaid
flowchart LR
    subgraph CLIENTS["Thiết bị khách (Clients)"]
        WEB["Trình duyệt / PWA (Svelte 5)"]
        WIN["Windows (Trình duyệt + SSH nas / nas-ts)"]
        AND["App Android Native (Kotlin + Compose)"]
    end

    subgraph REMOTE["Lớp Truy cập Từ xa & Thông báo (Không mở port Router)"]
        LAN["Mạng LAN (192.168.x.x)"]
        TS["Tailscale (https://nas.tailnet.ts.net + SSH)"]
        CF["Cloudflare Quick Tunnel (https://*.trycloudflare.com)"]
        NTFY["ntfy (Push cảnh báo & URL Quick Tunnel mới)"]
    end

    subgraph HOST["Ubuntu Server 22.04/24.04 x86_64 — Laptop Core i7-620M (4 GB RAM)"]
        subgraph BIN["Tiến trình rustdrive (Single Binary <= 20 MB)"]
            EMBED["rust-embed (Web Dist + Lazy uPlot)"]
            AXUM["Axum HTTP/1.1 + Tower Middleware"]
            CORE["crates/core (Domain & RBAC)"]
            STORAGE["crates/storage (tus 1.0, Range, async_zip, fsck)"]
            DB["crates/db (sqlx SQLite WAL + FTS5)"]
            THUMBS["crates/thumbs (1 Worker nice 19 -> WebP)"]
            SYSMON["crates/sysmon (Ring Buffer 24h, SSE, Alert Engine)"]
        end

        subgraph OS_SERVICES["Dịch vụ nền OS"]
            SSHD["OpenSSH (ed25519, ufw, fail2ban)"]
            CF_SVC["cloudflared-quick.service -> /run/rustdrive/quick-tunnel-url"]
            SMART_TMR["rustdrive-smart.timer -> /run/rustdrive/smart.json"]
            HW["/sys/class/hwmon (coretemp) & /sys/class/power_supply (AC/BAT)"]
            UPS_SH["Laptop 24/7 Scripts (lid ignore, hdparm -S, pin < 15% shutdown)"]
        end

        SSD[("SSD 128 GB (Hot Path)\nOS, binary, SQLite WAL+FTS5,\nWebP thumbs, tmp/*.part")]
        HDD[("HDD 320 GB (/mnt/data — Cold/Warm)\n/mnt/data/blobs/{uuid},\nSQLite Periodic Backups")]
    end

    WEB --> LAN & TS & CF
    WIN --> LAN & TS
    AND --> LAN & TS & CF

    LAN --> AXUM
    TS --> AXUM
    TS --> SSHD
    CF --> AXUM

    AXUM --> EMBED & CORE
    CORE --> STORAGE & DB & THUMBS
    STORAGE -->|"chunk .part (64 KiB)"| SSD
    STORAGE -->|"atomic staging -> blob"| HDD
    DB -->|"WAL + FTS5"| SSD
    DB -.->|"backup định kỳ"| HDD
    THUMBS -->|"đọc ảnh gốc khi lazy miss"| HDD
    THUMBS -->|"ghi/đọc WebP cache"| SSD

    HW --> SYSMON
    SMART_TMR --> SYSMON
    CF_SVC -.->|"watcher < 30s"| SYSMON
    SYSMON -->|"hourly rollup 30d"| DB
    SYSMON -->|"Alert + URL mới"| NTFY
    NTFY -.->|"Push notification"| AND
```

### 2.2 Luồng dữ liệu phân tầng SSD 128 GB <-> HDD 320 GB

```mermaid
flowchart TB
    REQ["Yêu cầu người dùng"] -->|"Duyệt thư mục, Tìm kiếm FTS5,\nXem thumbnail, Gần đây, Thùng rác"| SSD_HOT["SSD 128 GB (Hot Tier)\n- SQLite DB (WAL + FTS5)\n- Cache WebP Thumbnails\n- tmp/ upload chunks (.part)"]
    REQ -->|"Upload hoàn tất / Download file /\nStream Range / ZIP / Tạo thumb lần đầu"| HDD_COLD["HDD 320 GB (/mnt/data — Storage Tier)\n- /mnt/data/blobs/{uuid}\n- Bản sao lưu SQLite DB định kỳ\n- Spindown khi rảnh (hdparm -S)"]

    SSD_HOT -->|"Đổi tên / Di chuyển / Gắn sao / Xoá mềm:\nChỉ cập nhật bảng NODES (< 50 ms)\nKHÔNG đánh thức HDD"| SSD_HOT
    SSD_HOT -->|"Upload đủ 100%:\nStream 64 KiB + sync_all\n-> {uuid}.staging -> rename atomic"| HDD_COLD
    SSD_HOT -.->|"Backup timer / job"| HDD_COLD
```

Nguyên tắc vận hành hai tầng đĩa (`REQ-HW-004`, `REQ-HW-005`, `REQ-FN-003`):
1. **Tầng SSD 128 GB (Hot Path)**:
   - Chứa OS Ubuntu Server, binary `/usr/local/bin/rustdrive`, cơ sở dữ liệu SQLite (chế độ `WAL` + chỉ mục `FTS5`), cây thư mục cache thumbnail WebP, và thư mục `tmp/` chứa các tệp tạm `{upload_id}.part`.
   - Mọi thao tác **duyệt danh sách file (`GET /nodes/{id}/children`), tìm kiếm (`GET /search`), xem `recent`/`starred`/`trash`, xem thumbnail đã cache (`GET /nodes/{id}/thumb`), đổi tên (`PATCH /nodes/{id}`), di chuyển thư mục, hoặc xoá mềm vào thùng rác** chỉ đọc/ghi trên SSD. Ổ HDD 320 GB giữ nguyên trạng thái spindown (tiết kiệm điện, giảm nhiệt độ khung máy laptop và triệt tiêu tiếng ồn cơ học).
2. **Tầng HDD 320 GB (`/mnt/data` — Capacity Tier)**:
   - Lưu toàn bộ nội dung blob bất biến theo UUID tại `/mnt/data/blobs/{uuid}` (có thể phân cấp tiền tố 2 ký tự hex `aa/bb/{uuid}` nếu số lượng tệp lớn) và các bản sao lưu SQLite định kỳ (`sqlite3 .backup` hoặc `VACUUM INTO`).
   - Cấu hình `hdparm -S` cho phép HDD tự quay chậm/ngừng quay sau thời gian nhàn rỗi. Khi cần đọc blob thật (download/Range/ZIP/sinh thumbnail lần đầu chưa có cache), OS tự đánh thức HDD và phục vụ streaming 64 KiB.
   - Cơ chế dedup cục bộ theo `ref_count` trong bảng `BLOBS`: khi nhiều node trỏ về cùng blob (hoặc khi chưa dọn thùng rác), chỉ xoá tệp vật lý trên HDD khi tác vụ dọn thùng rác 30 ngày / xoá vĩnh viễn giảm `ref_count` về `0`.

---

## 3. Các Luồng Nghiệp vụ Chi tiết

### 3.1 Luồng Upload Resumable tus 1.0 (SSD `tmp/` -> HDD `blobs/`)

Thiết kế đã được kiểm chứng qua Spike Phase 0 (`crates/rustdrive-spike-upload` trong [`PHASE0-SPIKE-REPORT.md`](file:///e:/APP/Drive/spikes/PHASE0-SPIKE-REPORT.md)) với kết quả 5/5 integration tests pass.

```mermaid
sequenceDiagram
    autonumber
    actor C as Client (Web / Android / Tunnel)
    participant A as Axum Router + tus Handler
    participant S as SSD (tmp/{id}.part + SQLite)
    participant H as HDD (/mnt/data/blobs/)

    C->>A: POST /api/v1/uploads (Upload-Length, Upload-Metadata)
    A->>S: Kiểm tra quota (used_bytes + total_length <= quota_bytes)
    alt Vượt quota
        A-->>C: 507 Insufficient Storage
    else Hợp lệ
        A->>S: Tạo record UPLOADS + tệp rỗng tmp/{id}.part
        A-->>C: 201 Created (Location: /api/v1/uploads/{id}, Tus-Resumable: 1.0.0, Upload-Offset: 0)
    end

    loop Mỗi chunk <= 50 MiB (52.428.800 bytes)
        C->>A: PATCH /api/v1/uploads/{id} (Upload-Offset, Content-Length <= 50 MiB, body stream)
        A->>A: Kiểm tra Content-Length <= 50 MiB (nếu > 50 MiB -> 413 Payload Too Large)
        A->>S: Kiểm tra Upload-Offset khớp offset hiện tại (nếu lệch -> 409 Conflict)
        A->>S: Seek(offset), mở BufWriter(64 KiB) ghi stream vào tmp/{id}.part + cập nhật Sha256
        alt Mất mạng giữa chừng khi đang stream
            A->>S: flush() + sync_all() phần byte đã ghi, lưu offset mới
            A-->>C: 400 / ngắt kết nối (dữ liệu chunk dở vẫn an toàn trên SSD)
            C->>A: HEAD /api/v1/uploads/{id}
            A-->>C: 200 OK (Upload-Offset: {đã_lưu}, Upload-Length: {tổng})
        else Ghi chunk thành công
            A->>S: flush() + sync_all(), cập nhật UPLOADS.received
            alt offset < total_length
                A-->>C: 204 No Content (Upload-Offset: {offset})
            else offset == total_length (Hoàn tất 100%)
                A->>A: Finalize SHA-256 hex
                A->>H: move_or_copy_streaming (64 KiB -> {uuid}.staging -> flush + sync_all -> rename atomic sang {uuid})
                A->>S: SQLite Transaction: INSERT BLOBS + INSERT NODES + DELETE/CLOSE UPLOADS + tăng used_bytes
                A->>S: Xoá tmp/{id}.part trên SSD
                A-->>C: 204 No Content (Upload-Offset: {total}, X-Blob-Sha256: {sha256})
            end
        end
    end
```

Các bảo chứng kỹ thuật trong luồng upload:
- **Giới hạn chunk `<= 50 MiB` (`52_428_800` bytes)**: Ngăn Cloudflare Quick Tunnel trả lỗi `413` ở ngưỡng `100 MB/request`, đồng thời giữ thời gian một request `PATCH` ngắn để giảm xác suất timeout trên mạng di động 4G.
- **Buffer 64 KiB (`STREAM_BUFFER_BYTES = 64 * 1024`)**: Toàn bộ luồng từ `axum::body::Body::into_data_stream()` vào `BufWriter` và từ `tmp/` sang `blobs/` đều dùng buffer `64 KiB`, đảm bảo ngay cả khi 5 client upload đồng thời file 5 GB thì tổng footprint buffer cũng chỉ vài trăm KB (`VmRSS <= 80 MB`).
- **Incremental SHA-256 & phục hồi sau crash**: Trong trường hợp tiến trình bị restart giữa chừng trước khi hoàn tất, `UPLOADS` lưu `offset` đã `sync_all()` trên SSD; khi resume, server có thể tiếp tục hasher (hoặc tái tính SHA-256 từ `tmp/{id}.part` trong trường hợp vừa khởi động lại daemon) trước khi chốt sang HDD.
- **Di chuyển an toàn xuyên phân vùng (Cross-filesystem atomic finalization)**: Vì `tmp/` nằm trên SSD và `/mnt/data/blobs/` nằm trên HDD (hai filesystem khác nhau), `fs::rename` trả `EXDEV`. Hàm `move_or_copy_streaming` mở tệp tạm `{uuid}.staging` ngay trong `/mnt/data/blobs/`, stream 64 KiB, gọi `flush()` + `sync_all()`, thực hiện `fs::rename({uuid}.staging, {uuid})` (atomic trên cùng filesystem ext4 của HDD), ghi metadata vào SQLite trong một transaction, rồi mới `unlink` tệp `.part` trên SSD. Không bao giờ xuất hiện blob rỗng/cụt được DB tham chiếu (`REQ-SEC-002`).

### 3.2 Luồng HTTP Range Download (`206`/`416`, `ETag`) & Streaming ZIP (`async_zip`)

```mermaid
sequenceDiagram
    autonumber
    actor C as Client (Browser / ExoPlayer)
    participant A as Axum Download Handler
    participant D as SQLite (SSD)
    participant H as HDD (/mnt/data/blobs/)

    Note over C,H: A. Download / Media Stream (HTTP Range + ETag)
    C->>A: GET /api/v1/nodes/{id}/content (If-None-Match?, Range?)
    A->>D: Truy vấn NODES join BLOBS (kiểm tra quyền / share token)
    A->>A: Tính ETag = "\"{blob.sha256}\""
    alt If-None-Match khớp ETag
        A-->>C: 304 Not Modified (ETag, Accept-Ranges: bytes)
    else Có header Range
        A->>A: parse_byte_range(Range, total_size)
        alt Range sai cú pháp hoặc start >= total_size
            A-->>C: 416 Range Not Satisfiable (Content-Range: bytes */{total_size})
        else Range hợp lệ (start..=end)
            A->>H: File::open -> seek(start) -> take(end - start + 1)
            A-->>C: 206 Partial Content (Content-Range, Content-Length, ETag, Accept-Ranges: bytes) + ReaderStream(64 KiB)
        end
    else Không có Range
        A->>H: File::open
        A-->>C: 200 OK (Content-Length: total_size, ETag, Accept-Ranges: bytes) + ReaderStream(64 KiB)
    end

    Note over C,H: B. Tải nhiều file dạng ZIP Streaming (async_zip)
    C->>A: POST /api/v1/download/zip (danh sách node_ids)
    A->>D: Duyệt đệ quy cây con trên SSD, lọc mục không nằm trong trash & hợp quyền
    A->>A: Khởi tạo kênh duplex / async_zip ZipFileWriter (không ghi đĩa tạm)
    A-->>C: 200 OK (Content-Type: application/zip, Transfer-Encoding: chunked)
    loop Tuần tự từng file đã giải quyết đường dẫn tương đối UTF-8
        A->>H: Đọc stream 64 KiB từ blob trên HDD
        A-->>C: Đẩy khối nén Deflate/Stored trực tiếp vào Body::from_stream
    end
```

Điểm nhấn thiết kế:
- **Hỗ trợ đầy đủ byte-range specs**: `bytes=start-end`, `bytes=start-`, `bytes=-suffix` (256 byte cuối cho header MP4/MKV), xử lý đúng ca biên tệp `0 byte` (chỉ trả `200 OK` với `Content-Length: 0` khi không có Range, hoặc `416` nếu client gửi Range trên tệp 0 byte).
- **Zero-temp-disk `async_zip`**: `POST /api/v1/download/zip` dùng `tokio::io::duplex(256 * 1024)` nối `async_zip::base::write::ZipFileWriter` trực tiếp vào `ReaderStream` trả cho Axum `Body::from_stream`. Tốc độ nén điều tiết tự nhiên theo backpressure mạng của client, không tốn 1 byte dung lượng tạm trên SSD hay HDD.

### 3.3 Luồng `sysmon` Pipeline, Alert Engine (`ntfy`) & Quick Tunnel Watcher

```mermaid
flowchart TD
    subgraph SOURCES["Nguồn thu thập phần cứng & OS"]
        HWMON["/sys/class/hwmon/* (coretemp)\n& /sys/class/thermal/thermal_zone*"]
        SMART["/run/rustdrive/smart.json\n(rustdrive-smart.timer chạy smartctl -j)"]
        PWR["/sys/class/power_supply/AC* & BAT*"]
        PROC["sysinfo + /proc/meminfo, /proc/loadavg,\n/proc/diskstats, /proc/net/dev, systemd status"]
        QT_FILE["/run/rustdrive/quick-tunnel-url\n(cloudflared-quick.service wrapper)"]
    end

    subgraph COLLECTOR["sysmon Collector (Fallback 'N/A' nếu thiếu cảm biến)"]
        SCHED["Adaptive Ticker\nIdle: 60s/lần (< 1% CPU)\nActive SSE: 2s/lần"]
        RING["RAM Ring Buffer 24h\n1.440 mẫu x ~35 B ≈ 50 KB"]
        ROLLUP["Hourly Rollup Job\n-> SQLite METRICS_HOURLY (giữ 30 ngày)"]
        SSE_TX["tokio::sync::broadcast\n-> GET /api/v1/system/stream (SSE)"]
    end

    subgraph WATCH_ALERT["Quick Tunnel Watcher & Alert Engine"]
        QT_WATCH["Watcher kiểm tra mtime/hash\n/run/rustdrive/quick-tunnel-url (< 30s)"]
        EVAL["Threshold Evaluator\n- CPU > 85°C liên tục 2p\n- SSD > 65°C / HDD > 50°C\n- SMART FAILED / bad sector\n- RAM > 90% / Disk > 90%\n- Mất AC / Pin < 20%\n- tailscaled / cloudflared down"]
        COOLDOWN["State Machine per Rule\nCooldown 30 phút chống spam\n+ Gửi thông báo 'Đã hồi phục'"]
        NTFY_CL["ntfy HTTP POST Client\n(topic entropy cao / self-host\n+ webhook JSON dự phòng)"]
    end

    HWMON & SMART & PWR & PROC --> SCHED
    SCHED --> RING
    SCHED --> SSE_TX
    RING -->|"Mỗi giờ"| ROLLUP
    SCHED --> EVAL
    QT_FILE --> QT_WATCH
    QT_WATCH -->|"Cập nhật Connectivity Cache + QR"| SSE_TX
    QT_WATCH -->|"URL mới"| NTFY_CL
    EVAL --> COOLDOWN
    COOLDOWN --> NTFY_CL
```

Chi tiết cơ chế vận hành `sysmon`:
- **Lấy mẫu thích ứng (`REQ-NFR-003`, `REQ-MON-005`)**: Một `AtomicUsize` đếm số subscriber đang kết nối tới `GET /api/v1/system/stream` (SSE). Khi count `== 0`, vòng lặp thu thập ngủ `60s`; ngay khi có admin mở Dashboard (`count > 0`), `tokio::sync::Notify` đánh thức vòng lặp chuyển sang chu kỳ `2s` và phát bản tin SSE; khi tab đóng (`Drop` guard giảm count về `0`), chu kỳ quay về `60s` ngay lập tức.
- **Ngân sách RAM lịch sử (`REQ-MON-004`)**: Mỗi điểm mẫu cô đọng (`ts`, `cpu_temp_max`, `cpu_pct`, `ram_pct`, `net_rx_kbps`, `net_tx_kbps`, `ssd_temp`, `hdd_temp`) chiếm ~36 byte trong cấu trúc `VecDeque` cố định `1.440` phần tử (`24h * 60m`) ≈ **51 KB RAM**, không cấp phát động lặp lại.
- **Fallback an toàn trên VM/CI (`REQ-MON-002`)**: Đã kiểm chứng trong Spike 2 (`crates/rustdrive-spike-sysmon`): thiếu `/sys/class/hwmon`, thiếu `AC*`/`BAT*`, hoặc không có `/run/rustdrive/smart.json` đều trả về `Option::None` / `"N/A"`, không bao giờ `panic!`.
- **Alert Engine & Cooldown 30 phút (`REQ-MON-006`, `REQ-MON-007`)**: Mỗi rule duy trì trạng thái `Normal | Pending(since) | Firing(last_notified_at)`. Rule nhiệt độ CPU (`> 85°C`) phải giữ trạng thái vượt ngưỡng đủ `120s` mới chuyển sang `Firing` (tránh false-positive khi CPU turbo ngắn hạn). Sau khi gửi push `ntfy`, cùng rule đó bị khoá gửi lặp trong `1800s` (30 phút). Khi chỉ số hạ dưới ngưỡng (có hysteresis nhỏ, ví dụ `-2°C`), trạng thái chuyển về `Normal` và gửi đúng 1 thông báo **"Đã hồi phục"**.
- **Quick Tunnel Watcher (`REQ-REM-004`)**: Theo dõi `/run/rustdrive/quick-tunnel-url` mỗi `2s` (đọc metadata hoặc `inotify`/poll nhẹ) — phát hiện URL mới trong `< 3s` (vượt chuẩn `< 30s`), cập nhật trạng thái nội bộ cho `GET /api/v1/system/connectivity` và `GET /.well-known/rustdrive`, đồng thời kích hoạt đẩy `ntfy` kèm link mới (tuyệt đối không đính kèm device token hay mật khẩu vào nội dung push — `REQ-SEC-007`).

---

## 4. Ranh giới Thành phần (Component Boundaries)

### 4.1 Ranh giới 6 Rust Crates (`crates/*`)

Workspace Cargo tổ chức theo đồ thị phụ thuộc có hướng không chu trình (DAG) nghiêm ngặt:

```mermaid
flowchart BT
    DB["crates/db\n(SQLite WAL, FTS5, sqlx migrations)"]
    STORAGE["crates/storage\n(SSD tmp, HDD blobs, SHA-256, fsck)"]
    THUMBS["crates/thumbs\n(1 worker nice 19, image + fast_image_resize -> WebP)"]
    SYSMON["crates/sysmon\n(sensors, SMART, ring buffer, alert -> ntfy)"]
    CORE["crates/core\n(Domain models, RBAC, Auth/Argon2id, Tus/Node/Share logic)"]
    SERVER["crates/server\n(Binary entrypoint, Axum router, CLI, rust-embed, SSE)"]

    CORE --> DB & STORAGE & THUMBS
    SERVER --> CORE & DB & STORAGE & THUMBS & SYSMON
```

| Crate | Trách nhiệm cốt lõi | Phụ thuộc nội bộ cho phép | Ranh giới / Quy tắc cấm |
|---|---|---|---|
| **`crates/db`** | Quản lý pool SQLite (4 kết nối, `WAL`, `synchronous=NORMAL`), `sqlx` migrations, repository CRUD cho `USERS`, `NODES`, `BLOBS`, `SHARES`, `UPLOADS`, `SESSIONS`, `DEVICES`, `BACKUP_ITEMS`, `METRICS_HOURLY`, `ALERT_RULES`, trigger FTS5 & phân trang con trỏ. | Không phụ thuộc crate nội bộ khác. | Không chứa logic HTTP, không chạm filesystem blob trên HDD. |
| **`crates/storage`** | Quản lý phân tầng đường dẫn SSD `tmp/` và HDD `/mnt/data/blobs/`; stream chunk `64 KiB` + `flush` + `sync_all` + `move_or_copy_streaming`; tính SHA-256 gia tăng; kiểm tra chống Path Traversal; thực thi logic `fsck` đối soát blob & dọn file mồ côi. | Không phụ thuộc `core` hay `server`. | Chỉ thao tác I/O bytes và đường dẫn an toàn; không tự truy vấn SQLite trực tiếp (nhận stream/callback hoặc trả kết quả cho `core`/`server`). |
| **`crates/thumbs`** | Hàng đợi bounded MPSC, **1 background worker** thiết lập ưu tiên CPU thấp (`nice 19` trên Linux), đọc ảnh gốc từ HDD khi cache miss, resize bằng `fast_image_resize` + encode WebP lưu trên SSD cache. | Không phụ thuộc `core` hay `server`. | Không xử lý video (chỉ ảnh trong MVP); không chạy song song nhiều thread gây quá nhiệt CPU i7-620M. |
| **`crates/sysmon`** | Thu thập `sysinfo`, `coretemp`, `power_supply`, `smartctl -j` JSON; duy trì RAM ring buffer 24h (`~50 KB`); adaptive sampling (`60s` / `2s`); Alert Engine (cooldown 30m, recovery) + `ntfy` HTTP client; Quick Tunnel URL file watcher. | Phụ thuộc nhẹ hoặc trait lưu `METRICS_HOURLY` / `ALERT_RULES` (do `server` nối vào `db`). | Không crash khi thiếu cảm biến VM (`"N/A"`); không biết chi tiết HTTP routing Axum. |
| **`crates/core`** | Toàn bộ domain logic & quy tắc nghiệp vụ: Argon2id password hashing, RBAC (`admin` vs `user`), quản lý session/device token hash & QR single-use 5 phút, nghiệp vụ thư mục/file/thùng rác 30 ngày, tus 1.0 state machine, share link (mật khẩu + TTL), backup dedup check. | `db`, `storage`, `thumbs`. | Độc lập với framework HTTP (`axum`) để unit test thuần Rust đạt coverage `>= 80%` (`REQ-NFR-011`). |
| **`crates/server`** | Binary chính `rustdrive`: parse config/CLI (`serve`, `fsck`, `user add`), khởi tạo Tokio runtime phù hợp 2C/4T, dựng Axum Router (`/api/v1/*`, `/.well-known/rustdrive`, `/health`), rate-limiter, streaming `async_zip`, SSE `/system/stream`, nhúng `web/dist` qua `rust-embed` kèm SPA fallback. | `core`, `db`, `storage`, `thumbs`, `sysmon`. | Lớp mỏng chuyển đổi HTTP <-> Domain; không nhét business logic phức tạp vào handler. |

> *Ghi chú phạm vi*: `crates/webdav` được chừa vị trí trong cấu trúc workspace cho giai đoạn v1.x, không biên dịch vào binary MVP v1.0.

### 4.2 Ranh giới 6 Android Modules (`android/*`)

Ứng dụng Android tuân theo kiến trúc **Multi-module Clean Architecture + MVVM + Hilt DI**, `minSdk = 26` (Android 8.0), bật R8 shrink để APK release `<= 15 MB`:

```mermaid
flowchart TB
    APP["app\n(MainActivity, BottomNav 5 tab,\nShare-intent, BiometricPrompt, Hilt Root)"]
    F_FILES["feature-files\n(Drive, Ảnh, Đã chia sẻ, Xem trước\nCoil / ExoPlayer / PdfRenderer)"]
    F_BACKUP["feature-backup\n(WorkManager auto-backup MediaStore,\nSHA-256 /backup/check, Foreground Notif)"]
    F_MON["feature-monitor\n(Tab Server: nhiệt độ, SMART, pin/AC,\nbiểu đồ 24h, kết nối, màn SSH/Termius + ntfy)"]
    C_DATA["core-data\n(Repositories, Room offline DB,\nDataStore + Android Keystore)"]
    C_NET["core-network\n(ConnectionManager LAN->TS->CF,\nRetrofit/OkHttp, tus-android-client, mDNS)"]

    APP --> F_FILES & F_BACKUP & F_MON & C_DATA & C_NET
    F_FILES --> C_DATA & C_NET
    F_BACKUP --> C_DATA & C_NET
    F_MON --> C_DATA & C_NET
    C_DATA --> C_NET
```

| Module Android | Trách nhiệm & Thành phần chính | Ràng buộc ranh giới |
|---|---|---|
| **`app`** | Điểm vào ứng dụng, điều hướng 5 tab dưới (`Drive`, `Ảnh`, `Đã chia sẻ`, `Server`, `Tài khoản`), màn hình Onboarding (quét QR / nhập tay / mDNS), `BiometricPrompt` khoá ứng dụng, nhận Android Share-intent (`ACTION_SEND`/`ACTION_SEND_MULTIPLE`). | Chỉ lắp ráp navigation & DI graph; không chứa logic gọi API hay SQLite trực tiếp. |
| **`core-network`** | `ConnectionManager` tự kiểm tra sức khoẻ theo thứ tự `LAN -> Tailscale -> Quick Tunnel` với timeout mỗi bước `< 1.5s` + phát hiện VPN xung đột Tailscale; cấu hình OkHttp + Retrofit + `kotlinx.serialization`; `tus-android-client` (chunk `<= 50 MiB`); khám phá LAN qua `NsdManager` (mDNS); cập nhật URL Quick Tunnel từ deeplink `ntfy`. | Không phụ thuộc UI Compose hay Room; token đọc qua interface provider do `core-data` cung cấp. |
| **`core-data`** | `Room` DB lưu cache danh sách file & bản ghi tệp đánh dấu Offline; `DataStore` lưu cấu hình hồ sơ server/ràng buộc Wi-Fi/sạc; **Android Keystore** mã hoá device token; Repositories thống nhất nguồn dữ liệu cho các feature. | Không chứa Composable UI; không để lộ token dạng plaintext ra SharedPreferences. |
| **`feature-files`** | Màn hình `Drive` (`LazyVerticalGrid`/List 60 fps, phân trang, chọn nhiều, FAB `+`), `Ảnh`, `Đã chia sẻ`, và trình xem trước tích hợp: **Coil** (ảnh zoom/vuốt), **Media3 / ExoPlayer** (stream HTTP Range), **`PdfRenderer`** (PDF), Text viewer. | Không biết chi tiết `WorkManager` của backup; gọi repository trong `core-data` / `core-network`. |
| **`feature-backup`** | Đọc `MediaStore`, nhóm dòng thời gian theo ngày, `WorkManager` chạy nền với ràng buộc Wi-Fi / đang sạc / sống sót qua reboot; gọi `POST /backup/check` lọc SHA-256 chống upload trùng; Foreground Service notification khi upload hàng loạt 1.000 ảnh không gây ANR. | Không chứa màn hình giám sát server hay logic trình phát media. |
| **`feature-monitor`** | Màn hình `Server` hiển thị đầy đủ chỉ số phần cứng, biểu đồ 24h, trạng thái đường kết nối đang dùng (`LAN`/`Tailscale`/`Quick Tunnel`), màn hình `SSH` (copy lệnh `nas`/`nas-ts`, deeplink Termius/Termux), cấu hình topic `ntfy` + `WorkManager` poll dự phòng mỗi 15 phút. | Không truy cập bảng file offline của `feature-files`. |

### 4.3 Kiến trúc Frontend Web Svelte 5 (`web/`)

Frontend được xây dựng bằng **Svelte 5 (Runes)** + **Vite** + **TypeScript** + **Tailwind CSS** + **Material Symbols** + hệ thống biến **`tokens.css`**, biên dịch tĩnh vào `web/dist/` và nhúng trực tiếp vào binary Rust qua `rust-embed` (kèm SPA fallback phục vụ mọi route phía client).

Chiến lược tối ưu bundle đáp ứng `REQ-NFR-007` (**bundle JS chính <= 150 KB gzip**, Lighthouse >= 90, WCAG AA):
1. **Tách code-splitting bắt buộc cho `uPlot` (~45 KB)**:
   - Màn hình chính (File Browser, Preview, Search, Upload Manager, Shares) **không** import tĩnh `uPlot`.
   - Component biểu đồ trong Dashboard `Hệ thống` sử dụng dynamic import `const uPlot = (await import('uplot')).default;` kết hợp `{#await}` của Svelte 5 để Vite tách `uPlot` thành một lazy chunk riêng biệt. Người dùng bình thường duyệt Drive không phải tải byte nào của thư viện biểu đồ.
2. **Icon & Font tiết kiệm dung lượng**: Sử dụng subset SVG/Material Symbols cần thiết thay vì nhúng toàn bộ icon font hàng MB; khai báo font hệ thống ưu tiên hiển thị đầy đủ dấu tiếng Việt tức thì (`font-display: swap`).
3. **Virtual Scroll & Cursor Pagination**: Danh sách tệp trong Drive dùng kỹ thuật cửa sổ trượt (virtual list/grid) chỉ render số node nhìn thấy trên viewport kết hợp tải trang con trỏ (`cursor`), đảm bảo DOM nhẹ và cuộn mượt ở thư mục **50.000 mục**.
4. **PWA Offline Shell**: `manifest.json` + Service Worker tối giản cache shell tĩnh (HTML/CSS/JS core) để khởi động nhanh trên di động mà không cache nhầm luồng API động (`/api/v1/*`, `/system/stream`).

---

## 5. Các Quyết định Kiến trúc (Architecture Decision Records — ADRs)

### ADR-01: Phân tầng SQLite WAL+FTS5 trên SSD 128 GB & UUID Blobs trên HDD 320 GB (Ghi atomic + `rustdrive fsck`)

- **Bối cảnh**: Laptop mục tiêu chỉ có 4 GB RAM và kết hợp SSD 128 GB (tốc độ ngẫu nhiên cao, không tiếng ồn) với HDD 320 GB cơ học (dung lượng lưu trữ chính nhưng chậm khi seek, phát nhiệt và tiếng ồn khi quay liên tục). Nếu đặt cả SQLite và file người dùng trên HDD, thao tác duyệt thư mục/tìm kiếm sẽ chậm và đánh thức HDD liên tục; ngược lại SSD 128 GB quá nhỏ để chứa dữ liệu NAS lâu dài.
- **Quyết định**: Tách cứng hai tầng lưu trữ: đặt SQLite (`journal_mode=WAL`, `synchronous=NORMAL`, pool 4 kết nối, chỉ mục `FTS5`), cache thumbnail WebP và `tmp/` nhận chunk upload trên **SSD 128 GB**; đặt toàn bộ blob dữ liệu bất biến theo UUID tại `/mnt/data/blobs` và bản backup DB định kỳ trên **HDD 320 GB** (bật `hdparm -S` spindown). Đổi tên/di chuyển/xoá mềm chỉ sửa DB SSD. Khi hoàn tất upload, thực hiện ghi staging + `flush` + `sync_all` + `rename` atomic trên HDD trước khi commit transaction SQLite. Cung cấp lệnh CLI `rustdrive fsck` đối soát toàn vẹn DB <-> HDD (`SHA-256`, `ref_count`, dọn blob mồ côi).
- **Hệ quả**:
  - *Tích cực*: Thao tác duyệt thư mục 50.000 mục, tìm kiếm tiếng Việt FTS5 (`< 100 ms`), đổi tên/di chuyển file 1 GB (`< 50 ms`) không hề chạm tới HDD; HDD được phép ngủ khi chỉ duyệt metadata. Ghi atomic kết hợp `fsck` loại bỏ nguy cơ DB trỏ tới blob hỏng khi mất điện đột ngột.
  - *Tiêu cực / Đánh đổi*: Di chuyển tệp từ `tmp/` (SSD) sang `blobs/` (HDD) phải copy streaming xuyên phân vùng thay vì `rename` tức thì; khi máy quá cũ không còn pin vẫn cần cơ chế `fsck` kiểm tra sau sự cố nguồn.
- **Phương án đã loại trừ**:
  1. *PostgreSQL + lưu cây thư mục thật trên HDD*: Tốn thêm RAM chạy daemon DB, thao tác `rename`/`move` thư mục lớn khó đồng bộ atomic với DB và bắt HDD hoạt động liên tục khi tìm kiếm/duyệt cây thư mục.
  2. *Lưu toàn bộ trên SSD hoặc ghép LVM/RAID*: Không khả thi vì SSD chỉ 128 GB và ghép volume làm mất khả năng giữ HDD spindown khi duyệt metadata.

### ADR-02: Giao thức tus 1.0 giới hạn chunk `<= 50 MiB` cho Cloudflare Quick Tunnel

- **Bối cảnh**: Người dùng cần upload video/tài liệu lớn (2–5 GB) từ điện thoại 4G hoặc mạng ngoài qua cả Tailscale lẫn Cloudflare Quick Tunnel (`*.trycloudflare.com`). Gói miễn phí Cloudflare áp giới hạn cứng **100 MB cho mỗi HTTP request**, đồng thời mạng di động thường xuyên rớt hoặc chuyển tiếp Wi-Fi ↔ 4G giữa chừng.
- **Quyết định**: Triển khai chuẩn **tus 1.0** (`POST /uploads`, `HEAD /uploads/{id}`, `PATCH /uploads/{id}`) trên backend Axum với buffer đọc/ghi cố định `64 KiB`, **giới hạn cứng kích thước mỗi `PATCH` chunk `<= 50 MiB` (`52_428_800` bytes)**, trả `413 Payload Too Large` nếu vượt ngưỡng và `409 Conflict` nếu sai `Upload-Offset`. Phía Web (`tus-js-client` hoặc client nhẹ tương thích tus) và Android (`tus-android-client`) đều cắt chunk `<= 50 MiB`.
- **Hệ quả**:
  - *Tích cực*: Upload file 2–5 GB đi qua Cloudflare Quick Tunnel ổn định không chạm giới hạn 100 MB; khi mất mạng hoặc chuyển Wi-Fi ↔ 4G, client hỏi `HEAD` lấy `Upload-Offset` chính xác để nối tiếp ngay phần còn thiếu; giữ peak RAM server `<= 80 MB`.
  - *Tiêu cực / Đánh đổi*: Có thêm chi phí một vòng round-trip `HEAD`/`PATCH` cho mỗi 50 MiB (không đáng kể với file lớn, khoảng ~20–40 request cho file 1–2 GB).
- **Phương án đã loại trừ**:
  1. *`multipart/form-data` một request duy nhất*: Bị Cloudflare chặn ở 100 MB và rớt mạng ở 90% phải tải lại từ đầu.
  2. *Giao thức chunk tự chế không chuẩn*: Mất khả năng dùng lại thư viện chuẩn `tus-android-client` và khó kiểm thử tương tác chuẩn hoá.

### ADR-03: Web Svelte 5 nhúng single binary qua `rust-embed` + `uPlot` lazy chunk (`<= 150 KB` gzip)

- **Bối cảnh**: Mục tiêu sản phẩm là cài đặt siêu gọn (single binary `<= 20 MB`, khởi động `<= 1s`, không cần Node.js/Nginx chạy kèm trên laptop 4 GB RAM) nhưng vẫn phải có giao diện Google Drive mượt mà và biểu đồ giám sát hệ thống 24 giờ cho admin trên mạng chậm/di động (`<= 150 KB` gzip).
- **Quyết định**: Xây dựng Web UI bằng **Svelte 5 + Vite + TypeScript + Tailwind CSS**, biên dịch thành static assets và nhúng thẳng vào binary Rust qua **`rust-embed`** (kèm SPA fallback). Tách thư viện vẽ biểu đồ **`uPlot` (~45 KB)** thành lazy-loaded dynamic chunk chỉ tải khi admin mở Dashboard `Hệ thống`. Bật nén pre-compressed (gzip/br) hoặc nén runtime nhẹ cho static assets.
- **Hệ quả**:
  - *Tích cực*: Triển khai sản phẩm chỉ là copy 1 file thực thi `rustdrive` lên server; bundle JS chính dễ dàng giữ dưới ngưỡng `150 KB` gzip vì Svelte 5 biên dịch không mang virtual DOM runtime nặng và `uPlot` được tách khỏi đường dẫn tải ban đầu.
  - *Tiêu cực / Đánh đổi*: Mọi thay đổi nhỏ trên Web UI đòi hỏi chạy lại `vite build` và link lại binary Rust khi phát hành bản release.
- **Phương án đã loại trừ**:
  1. *React / Next.js + Chart.js / ECharts*: Bundle runtime và thư viện biểu đồ quá nặng, khó đạt ngưỡng `<= 150 KB` gzip và tốn RAM/CPU hơn khi dev/build; Next.js SSR đòi hỏi tiến trình Node.js riêng.
  2. *Tách Nginx/Caddy phục vụ frontend bắt buộc*: Phá vỡ nguyên tắc single-binary zero-external-dependency (`REQ-HW-007`).

### ADR-04: App Android Kotlin + Jetpack Compose Native (thay vì Tauri 2 / Cross-platform)

- **Bối cảnh**: Ứng dụng Android không chỉ là trình duyệt file đơn thuần mà cần các tính năng hệ thống sâu: tự động sao lưu hàng nghìn ảnh/video nền bằng `WorkManager` sống sót qua Doze và reboot, đọc `MediaStore`, tích hợp Android Keystore cho token thiết bị, nhận Share-intent từ app khác, phát video HTTP Range mượt bằng ExoPlayer, mở PDF bằng `PdfRenderer`, và tự chuyển mạch nhanh giữa LAN ↔ Tailscale ↔ Quick Tunnel.
- **Quyết định**: Xây dựng app Android thuần **Kotlin + Jetpack Compose (Material 3 / Material You)** tổ chức thành 6 module (`app`, `core-network`, `core-data`, `feature-files`, `feature-backup`, `feature-monitor`), bật R8 shrink để giữ APK `<= 15 MB` từ `minSdk 26`.
- **Hệ quả**:
  - *Tích cực*: Tận dụng trực tiếp `WorkManager`, `MediaStore`, `Media3/ExoPlayer`, `Room`, `Android Keystore`, `BiometricPrompt` và `PdfRenderer` chuẩn Google; cuộn danh sách ảnh/file đạt `60 fps`, không ANR khi sao lưu 1.000 ảnh, kiểm soát pin tối ưu.
  - *Tiêu cực / Đánh đổi*: Không dùng chung code UI với Web Svelte 5; cần duy trì hợp đồng API chung qua `docs/openapi.yaml` và đồng bộ design tokens 1:1 giữa `tokens.css` và `Theme.kt`.
- **Phương án đã loại trừ**:
  1. *Tauri 2 Mobile / WebView Wrapper (Capacitor)*: Yếu ở xử lý nền `WorkManager` qua Doze/reboot, truy cập `MediaStore` số lượng lớn chậm, khó tích hợp `ExoPlayer` HTTP Range và kích thước WebView/runtime khó kiểm soát ổn định như Compose native.
  2. *Flutter / React Native*: Đưa thêm engine Skia/Impeller hoặc JS bridge làm phình kích thước APK (khó giữ `<= 15 MB`) và vẫn phải viết native Kotlin bridge cho `WorkManager` + `MediaStore` + `Android Keystore`.

### ADR-05: SSE (2s active / 60s idle) + RAM Ring Buffer 24h (~50 KB) cho `sysmon`

- **Bối cảnh**: Laptop Core i7-620M chạy 24/7 cần theo dõi nhiệt độ `coretemp` (TjMax 105°C), SMART SSD/HDD, RAM và pin/AC, nhưng nếu poll phần cứng liên tục mỗi giây hoặc ghi SQLite từng giây sẽ làm tăng CPU overhead, gây nóng máy, hao mòn SSD và đội RAM vượt ngưỡng `30 MB` idle.
- **Quyết định**: Dùng cơ chế **lấy mẫu thích ứng** (`60s/lần` khi không ai xem dashboard để giữ CPU `< 1%`, tự động tăng lên `2s/lần` khi có admin mở stream). Giao thức đẩy dữ liệu realtime dùng **Server-Sent Events (`GET /api/v1/system/stream`)** thay vì WebSocket. Lịch sử 24 giờ gần nhất giữ hoàn toàn trong **RAM Ring Buffer 1.440 điểm (~50 KB)**; mỗi giờ mới rollup 1 bản ghi xuống SQLite `METRICS_HOURLY` (xoay vòng 30 ngày).
- **Hệ quả**:
  - *Tích cực*: Tiết kiệm tối đa ghi SSD (chỉ 24 dòng SQLite/ngày cho metrics thay vì 86.400 dòng/ngày); bộ nhớ cố định ~50 KB; SSE chạy trên HTTP thuần tương thích mượt qua cả `tailscale serve` và Cloudflare Quick Tunnel mà không cần nâng cấp kết nối phức tạp.
  - *Tiêu cực / Đánh đổi*: Dữ liệu chi tiết từng phút trong vòng 24h gần nhất sẽ mất nếu tiến trình `rustdrive` restart (chỉ giữ lại các mốc rollup theo giờ trong SQLite 30 ngày) — hoàn toàn chấp nhận được cho nhu cầu theo dõi NAS cá nhân.
- **Phương án đã loại trừ**:
  1. *Prometheus + Grafana / InfluxDB*: Tiêu tốn hàng trăm MB RAM trên máy 4 GB, vi phạm `REQ-HW-007` và `REQ-NFR-001`.
  2. *WebSocket hai chiều*: Dư thừa vì luồng telemetry chỉ truyền một chiều Server -> Client và dễ gặp vấn đề cấu hình proxy timeout hơn SSE.

### ADR-06: Truy cập từ xa song song Tailscale (chính) + Cloudflare Quick Tunnel + tự đẩy URL qua `ntfy`

- **Bối cảnh**: NAS đặt trong mạng gia đình sau CGNAT, người dùng không muốn (hoặc không thể) mở port router và ở giai đoạn MVP chưa bắt buộc mua tên miền riêng. Ngoài ra, trên Android chỉ chạy được tối đa một VPN tại một thời điểm (nếu bật VPN khác thì Tailscale bị tắt).
- **Quyết định**: Vận hành **song song** hai kênh: (1) **Tailscale** (`tailscale up --ssh` + `tailscale serve`) làm đường chính cố định (`https://nas.<tailnet>.ts.net`) cho Web, app Android, SSH và stream video P2P tốc độ cao; (2) **Cloudflare Quick Tunnel** (`cloudflared-quick.service`) làm đường dự phòng/chia sẻ công khai miễn phí không cần domain (`https://*.trycloudflare.com`). Tiến trình `rustdrive` theo dõi tệp `/run/rustdrive/quick-tunnel-url`; ngay khi có URL mới (`< 30s`), tự động cập nhật UI Kết nối/QR và đẩy link qua **`ntfy`**. App Android tích hợp `ConnectionManager` tự kiểm tra `LAN -> Tailscale -> Quick Tunnel` (timeout `< 1.5s/bước`).
- **Hệ quả**:
  - *Tích cực*: Zero port forwarding, hoạt động ngay lập tức sau CGNAT không tốn phí mua domain; khắc phục nhược điểm "đổi URL ngẫu nhiên khi reboot" của Quick Tunnel bằng `ntfy` + auto-sync `< 30s`; khắc phục nhược điểm "xung đột VPN trên Android" bằng fallback sang Quick Tunnel.
  - *Tiêu cực / Đánh đổi*: Quick Tunnel giới hạn `100 MB/request` (đã giải quyết bởi ADR-02) và không hỗ trợ SSH qua tunnel miễn phí (được chuyển sang giai đoạn v1.x Named Tunnel + Cloudflare Access).
- **Phương án đã loại trừ**:
  1. *Dynamic DNS + Port Forwarding*: Không hoạt động sau CGNAT của nhà mạng và phơi bề mặt tấn công trực tiếp ra Internet.
  2. *Chỉ dùng Tailscale*: Khách bên ngoài (người nhận link chia sẻ công khai) không có app Tailscale sẽ không truy cập được, và người dùng Android bật VPN khác sẽ mất kết nối tới NAS.

### ADR-07: Khóa biên dịch `x86-64` không AVX/AVX2 cho Core i7-620M

- **Bối cảnh**: CPU mục tiêu là **Intel Core i7-620M** (Arrandale thế hệ 1, năm 2010), chỉ hỗ trợ tới tập lệnh **SSE4.2 và AES-NI**, hoàn toàn **không có AVX hay AVX2**. Trong khi đó, các máy dev hiện đại và một số cấu hình build tối ưu (`-C target-cpu=native` hoặc `x86-64-v3`) tự động phát sinh lệnh AVX/AVX2, khiến binary chạy trên máy dev bình thường nhưng chết tức thì với lỗi `SIGILL (Illegal Instruction)` khi triển khai lên laptop mục tiêu.
- **Quyết định**: Khoá cứng cấu hình biên dịch Rust trong `.cargo/config.toml` và CI pipeline ở target `x86_64-unknown-linux-gnu` mức baseline `x86-64` (tối đa bật `+sse4.2,+aes` nếu cần, tuyệt đối cấm `+avx`/`+avx2`). Bật cấu hình release tối giản kích thước: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Thiết lập Tokio multi-thread runtime giới hạn worker threads tương thích CPU 2C/4T.
- **Hệ quả**:
  - *Tích cực*: Đảm bảo 100% tính tương thích nhị phân trên Core i7-620M và mọi CPU `x86_64` cổ hơn/tương đương; binary nhúng sẵn Svelte dist vẫn giữ kích thước `<= 20 MB`.
  - *Tiêu cực / Đánh đổi*: Không tận dụng được tập lệnh SIMD AVX2 trên các CPU đời mới cho thư viện `fast_image_resize`/`sha2`; thời gian biên dịch release với `lto = "fat"` và `codegen-units = 1` lâu hơn (tối ưu bằng cache CI).
- **Phương án đã loại trừ**:
  1. *Biên dịch với `target-cpu=native` trên máy CI/dev hoặc `x86-64-v3`*: Gây lỗi `SIGILL` ngay khi khởi động hoặc khi tính SHA-256 / resize ảnh trên Core i7-620M.

---

## 6. Bảng Ánh xạ Ngân sách Tài nguyên & Phi chức năng (`REQ-NFR-001` .. `REQ-NFR-010`)

| Mã yêu cầu | Chỉ tiêu ngân sách / Ràng buộc | Cơ chế bảo vệ kiến trúc (Architectural Safeguards) | Phương pháp kiểm chứng |
|---|---|---|---|
| **`REQ-NFR-001`** | RAM server lúc idle **`<= 30 MB`** (`VmRSS`) | Single binary không chạy DB/cache server ngoài; `sysmon` dùng RAM Ring Buffer cố định 1.440 mẫu (~50 KB); `sqlx` giới hạn pool **4 kết nối** SQLite; Tokio runtime số worker bằng số luồng 2C/4T (không sinh hàng chục thread dư). | Đo `VmRSS` từ `/proc/{pid}/status` trên laptop Ubuntu sau 5 phút khởi động ở trạng thái idle. |
| **`REQ-NFR-002`** | RAM server khi tải 5 luồng **`<= 80 MB`** (`VmRSS`) | Toàn bộ upload (`PATCH /uploads/{id}`), download (`Range`), `move_or_copy_streaming` và `async_zip` đều dùng streaming buffer cố định **`64 KiB` – `256 KiB`**, không đọc toàn bộ file vào `Vec<u8>`; thumbnail giới hạn hàng đợi **1 worker**. | Chạy benchmark 5 luồng upload + Range download đồng thời (`oha` / script tải) đo peak `VmHWM` / `VmRSS`. |
| **`REQ-NFR-003`** | CPU của `sysmon` **`< 1%`** trên Core i7-620M | Adaptive polling: **60s/lần** khi không có SSE subscriber, chỉ chuyển **2s/lần** khi có admin mở Dashboard; `smartctl -j` tách thành systemd timer OS độc lập ghi JSON tĩnh vào `/run/rustdrive/smart.json`. | Đo CPU time của task `sysmon` trong 10 phút liên tục ở trạng thái idle trên Core i7-620M. |
| **`REQ-NFR-004`** | Kích thước binary server **`<= 20 MB`** | Profile `[profile.release]` đặt `opt-level = "z"` hoặc `"s"`/`3` kèm **`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`**; tách `uPlot` gọn nhẹ, không nhúng `ffmpeg`. | Kiểm tra `ls -lh target/release/rustdrive` trên artifact CI release. |
| **`REQ-NFR-005`** | Thời gian khởi động **`<= 1 giây`** | Binary và SQLite đặt trên **SSD 128 GB**; không chờ kết nối dịch vụ mạng ngoài (`Redis`/`Postgres`) khi boot; `rustdrive` khởi động HTTP listener ngay sau `sqlx` migrate nhẹ và khởi tạo thread `sysmon` bất đồng bộ. | Đo thời gian từ lúc spawn binary tới khi `GET /health` trả `200 OK` trên SSD 128 GB. |
| **`REQ-NFR-006`** | Tương thích tập lệnh `x86_64` (không AVX/AVX2) | Khoá target `x86-64` (tối đa SSE4.2 + AES-NI, cấm AVX/AVX2) trong `.cargo/config.toml` & GitHub Actions CI; kiểm tra disasm không có lệnh `v*` AVX nếu cần. | Chạy đầy đủ luồng nghiệp vụ (upload SHA-256, Argon2id, resize WebP) trên Core i7-620M thật, 0 lỗi `SIGILL`. |
| **`REQ-NFR-007`** | Web bundle JS chính **`<= 150 KB` gzip**, Lighthouse **`>= 90`**, WCAG AA | Dùng **Svelte 5** (compiled, không virtual DOM runtime lớn); tách **`uPlot` (~45 KB)** sang dynamic `import()` lazy chunk; chuẩn hoá màu tương phản WCAG AA trong `tokens.css`. | Kiểm tra output `vite build` (gzip size của entry chunk) và chạy báo cáo Lighthouse Accessibility/Performance. |
| **`REQ-NFR-008`** | APK Android **`<= 15 MB`**, `minSdk 26`, **`60 fps`**, **`0 ANR`** | Bật R8 code shrinking + resource shrinking trên release build; danh sách dùng `LazyVerticalGrid` với key ổn định + Coil cache thumbnail; I/O và hash SHA-256 sao lưu chạy hoàn toàn trên `Dispatchers.IO` / `WorkManager`. | Kiểm tra kích thước APK CI release, chạy Android Macrobenchmark (60 fps) và stress test 1.000 ảnh (0 ANR). |
| **`REQ-NFR-009`** | Tiết kiệm pin Android khi sao lưu nền | Tác vụ sao lưu ảnh/video chạy qua **`WorkManager`** với `Constraints` cấu hình được (chỉ Wi-Fi, chỉ khi sạc) và tự khôi phục hàng đợi sau reboot; lọc trước bằng `POST /backup/check` tránh upload trùng. | Kiểm tra Battery Profiler trên thiết bị/emulator và thử reboot giữa hàng đợi sao lưu. |
| **`REQ-NFR-010`** | Thông lượng **`>= 90%`** băng thông HDD, SQLite & ca biên | `BufWriter`/`ReaderStream` `64 KiB`; SQLite `WAL` + `synchronous=NORMAL` + pool 4 kết nối; phân trang con trỏ + virtual scroll cho **50.000 file**; dùng `u64`/`i64` toàn bộ offset/size cho file **`> 4 GB`**; xử lý chuẩn file **`0 byte`** và tên **UTF-8 tiếng Việt có dấu**. | Chạy `bench-laptop.sh` (file 5 GiB đo băng thông HDD) và bộ test ca biên 50.000 node, 0 byte, UTF-8 có dấu. |

---

## 7. Tài liệu tham chiếu liên quan

- Đặc tả yêu cầu hệ thống: [`project-specs/rustdrive-setup.md`](file:///e:/APP/Drive/project-specs/rustdrive-setup.md)
- Báo cáo kiểm chứng Phase 0 Spike: [`spikes/PHASE0-SPIKE-REPORT.md`](file:///e:/APP/Drive/spikes/PHASE0-SPIKE-REPORT.md)
- Hệ thống Design Tokens Web: [`web/src/styles/tokens.css`](file:///e:/APP/Drive/web/src/styles/tokens.css)
- Hệ thống Design Tokens Android: [`Color.kt`](file:///e:/APP/Drive/android/app/src/main/java/com/rustdrive/ui/theme/Color.kt) & [`Theme.kt`](file:///e:/APP/Drive/android/app/src/main/java/com/rustdrive/ui/theme/Theme.kt)
