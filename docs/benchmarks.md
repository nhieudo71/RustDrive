# Báo cáo Hiệu năng & Runbook Kiểm thử Phần cứng RustDrive

> **Tài liệu liên quan**: [PLAN.md](../PLAN.md) · [project-specs/rustdrive-setup.md](../project-specs/rustdrive-setup.md) · [spikes/PHASE0-SPIKE-REPORT.md](../spikes/PHASE0-SPIKE-REPORT.md) · [docs/ops-guide.md](ops-guide.md)  
> **Nguyên tắc minh bạch số liệu**: Tài liệu này tách biệt hoàn toàn **(A) Số liệu đã đo thực tế trên môi trường phát triển cục bộ** và **(B) Runbook + Bảng chờ đo trên phần cứng đích** (`Laptop Intel Core i7-620M` và thiết bị `Android 8/11/14`). Tuyệt đối không suy đoán hay điền sẵn số đo runtime của phần cứng chưa chạy thực tế.

---

## A. Số liệu đã đo thực tế trên môi trường phát triển cục bộ

Môi trường đo cục bộ tại thời điểm đóng gói `v1.0.0`:
- **Hệ điều hành**: Windows 11 (build `26200`)
- **Toolchain Rust**: `rustc 1.99.1` / `cargo 1.99.1` (target `x86_64-pc-windows-gnu`, linker `ld.lld`, profile release: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`)
- **Frontend**: Svelte `5.25.0`, Vite `6.2.0`, TypeScript `5.8.0`, Tailwind CSS `4.1.0`, uPlot `1.6.31`

### A.1 Kích thước Binary Server Release (`REQ-NFR-004`)

Binary server đã nhúng toàn bộ thư mục `web/dist` vào bên trong qua `rust-embed` (single binary):

| Tạo tác | Đường dẫn đo thực tế | Kích thước thực tế | Mục tiêu (`REQ-NFR-004`) | Đánh giá |
|---|---|---|---|---|
| `rustdrive-server.exe` (Windows release) | `target/release/rustdrive-server.exe` | **12,629,504 bytes (12.04 MiB)** | ≤ 20 MB (`20,971,520 bytes`) | **Đạt** (dư ~7.96 MiB) |
| `rustdrive-linux-amd64` (`x86_64-unknown-linux-musl`) | Built trong CI `.github/workflows/release.yml` | Chờ log CI tag `v1.0.0` | ≤ 20 MB (`20,971,520 bytes`) | Có step assert bắt buộc trong CI |

### A.2 Kích thước Web Bundle (`web/dist/assets`, `REQ-NFR-007`)

Đo trực tiếp toàn bộ tệp đầu ra trong `web/dist/assets/` bằng Python `gzip.compress(..., compresslevel=9)`:

| Tệp asset | Vai trò | Raw (bytes) | Gzip level 9 (bytes) | Gzip (KiB) |
|---|---|---:|---:|---:|
| `index-BTCtVaP8.js` | Entry bundle chính | 183,096 | 58,655 | 57.28 KiB |
| `uPlot.esm-CluHQUMV.js` | Lazy chunk biểu đồ Dashboard | 52,279 | 23,099 | 22.56 KiB |
| `browser-CqDbEFy1.js` | Lazy chunk File Browser | 25,836 | 10,011 | 9.78 KiB |
| `SystemDashboard-7pIEN5TM.js` | Lazy chunk Dashboard Hệ thống | 20,113 | 6,612 | 6.46 KiB |
| `Connectivity-WlKrBArt.js` | Lazy chunk trang Kết nối | 16,364 | 5,062 | 4.94 KiB |
| `AdminUsers-a1tUoVm3.js` | Lazy chunk quản trị User/Quota | 11,759 | 3,416 | 3.34 KiB |
| `Views-BGtgstCv.js` | Lazy chunk Recent/Starred | 8,572 | 3,263 | 3.19 KiB |
| `Trash-DgY3aWjm.js` | Lazy chunk Thùng rác | 8,419 | 2,952 | 2.88 KiB |
| `PublicShare-BV7gQjxM.js` | Lazy chunk chia sẻ công khai | 7,366 | 2,899 | 2.83 KiB |
| `Setup-y_ABlNcp.js` | Lazy chunk thiết lập Admin đầu | 6,635 | 2,586 | 2.53 KiB |
| `Search-COv1dOYj.js` | Lazy chunk tìm kiếm FTS5 | 5,381 | 2,439 | 2.38 KiB |
| `Login-B7782uZS.js` | Lazy chunk đăng nhập | 5,469 | 2,255 | 2.20 KiB |
| **Tổng toàn bộ 12 tệp JS** | **Cộng gộp cả entry + mọi lazy chunk** | **351,289** | **123,249** | **120.36 KiB** |
| `index-ImV9rNLT.css` | CSS chính | 37,651 | 7,521 | 7.34 KiB |
| `uPlot-Saz_VHki.css` | CSS lazy của uPlot | 1,627 | 694 | 0.68 KiB |

**Nhận xét đối chiếu `REQ-NFR-007` (ngưỡng ≤ 150 KB = `153,600 bytes`):**
- Ngay cả khi cộng toàn bộ 12 chunk `.js` (bao gồm `uPlot.esm` và `SystemDashboard` vốn chỉ tải theo nhu cầu), tổng dung lượng gzip vẫn chỉ là **123,249 bytes (120.36 KiB)**, đạt ngưỡng ≤ 150 KB với biên độ an toàn **30,351 bytes**.
- Lần tải đầu ở màn hình chính chỉ cần `index-BTCtVaP8.js` (**57.28 KiB gzip**), giúp mở nhanh trên mạng 4G.

### A.3 Kết quả & Thời gian chạy Kiểm thử Tự động Cục bộ

#### 1) Rust Workspace (`cargo test --workspace --offline` với linker `ld.lld`)

| Crate / Suite | Số test | Kết quả | Thời gian đo |
|---|---:|---|---:|
| `rustdrive_core` (unit + `proptest` path traversal + Argon2id + tus UTF-8) | 11 | 11 passed, 0 failed | 1.48s |
| `rustdrive_db` (unit in-memory migrations) | 1 | 1 passed, 0 failed | 0.01s |
| `rustdrive_db` (`tests/migrations.rs`: WAL, FTS5 tiếng Việt, 7 alert rules) | 4 | 4 passed, 0 failed | 0.06s |
| `rustdrive_db` (`tests/repositories.rs`: cursor, trash 30d, QR pairing, backup check) | 3 | 3 passed, 0 failed | 0.53s |
| `rustdrive_server` (`tests/api_e2e.rs`: embedded UI SPA fallback, luồng Drive + alert) | 2 | 2 passed, 0 failed | 8.07s |
| `rustdrive_server` (`tests/api_tests.rs`: CLI `create-admin`/`reset-password`/`fsck`, tus, Range, ZIP, SSE, RBAC, QR) | 4 | 4 passed, 0 failed | 6.36s |
| `rustdrive_storage` (unit) | 2 | 2 passed, 0 failed | 0.00s |
| `rustdrive_storage` (`tests/storage_tests.rs`: tus 50 MiB limit, 0-byte, Range, `async_zip`, `fsck`) | 2 | 2 passed, 0 failed | 0.05s |
| `rustdrive_sysmon` (unit) | 2 | 2 passed, 0 failed | 0.00s |
| `rustdrive_sysmon` (`tests/sysmon_tests.rs`: mock `hwmon`/`power`/`smartctl`, fallback `"N/A"`, ring 1440, cooldown/recovery, quick-tunnel watcher) | 4 | 4 passed, 0 failed | 0.07s |
| `rustdrive_thumbs` (unit: WebP lazy + đọc cache SSD không chạm HDD) | 2 | 2 passed, 0 failed | 0.30s |
| **Tổng workspace Rust** | **37** | **37 passed, 0 failed, 0 ignored** | **16.93s** |

#### 2) Web Frontend (`web/`: `npm run check` & `npm test`)
- `svelte-check --tsconfig ./tsconfig.json`: **0 errors, 0 warnings**
- `vitest run`: **3 test files passed, 11 tests passed** (`virtual.test.ts`: 3, `format.test.ts`: 5, `uploader.test.ts`: 3), tổng thời gian **3.30s** (`tests 444ms`).

#### 3) Spike Phase 0 (`spikes/PHASE0-SPIKE-REPORT.md`)
- `rustdrive-spike-upload` (`cargo test --offline`): **5 passed, 0 failed** (`0.12s`).
- `rustdrive-spike-sysmon` (`cargo test --offline`): **3 passed, 0 failed** (`0.03s`).

---

## B. Runbook & Bảng chờ đo trên Phần cứng Đích

Phần này dùng để nghiệm thu **Task 7.1** (Server Ubuntu trên laptop cũ) và **Task 7.2** (App Android + CI Release).

### B.1 Runbook Benchmark Server — Laptop Intel Core i7-620M (`Task 7.1`)

**Cấu hình phần cứng & OS mục tiêu:**
- **CPU**: Intel Core i7-620M (Arrandale đời 1, 2 nhân / 4 luồng, có SSE4.2 & AES-NI, **không có AVX / AVX2**, `TjMax = 105°C`)
- **RAM**: 4 GB DDR3
- **Lưu trữ phân tầng**: SSD 128 GB (`/`, `/var/lib/rustdrive`, `/var/cache/rustdrive`) + HDD 320 GB (`/mnt/data/blobs`, `/mnt/data/backups`)
- **Hệ điều hành**: Ubuntu Server 22.04 / 24.04 LTS (`x86_64`)

#### Bước 1: Kiểm tra tương thích CPU không AVX (`REQ-NFR-006`) & Thời gian khởi động (`REQ-NFR-005`)

```bash
# Xác nhận CPU không có AVX/AVX2
lscpu | grep -E 'Model name|Flags'

# Xác nhận binary release tải về chạy sạch không bị SIGILL
/usr/local/bin/rustdrive --version
ls -lh /usr/local/bin/rustdrive

# Đo thời gian khởi động tới khi /health trả HTTP 200
sudo systemctl stop rustdrive.service
python3 - <<'PY'
import subprocess, time, urllib.request
t0 = time.monotonic()
subprocess.run(["sudo", "systemctl", "start", "rustdrive.service"], check=True)
while True:
    try:
        with urllib.request.urlopen("http://127.0.0.1:8080/health", timeout=1) as r:
            if r.status == 200:
                print(f"Ready in {time.monotonic() - t0:.3f}s")
                break
    except Exception:
        time.sleep(0.05)
PY
```

#### Bước 2: Đo RAM lúc idle (`REQ-NFR-001`) & CPU overhead của `sysmon` (`REQ-NFR-003`)

```bash
PID=$(pgrep -x rustdrive)

# Đợi 5 phút ở trạng thái idle (không mở tab dashboard SSE)
sleep 300
grep -E '^(VmRSS|VmHWM):' /proc/"$PID"/status

# Đo CPU % của tiến trình rustdrive trong 10 phút (lấy mẫu mỗi 5s, 120 lần)
# Cần cài gói sysstat: sudo apt-get install -y sysstat
pidstat -p "$PID" -u 5 120 | tee /tmp/rustdrive-idle-cpu.log

# Mở Dashboard Hệ thống trên trình duyệt (SSE 2s/lần) và đo lại trong 2 phút:
pidstat -p "$PID" -u 2 60 | tee /tmp/rustdrive-sse-cpu.log
```

#### Bước 3: Benchmark HTTP đồng thời (`oha`) & 5 luồng Upload/Download (`REQ-NFR-002`)

```bash
# Cài oha (https://github.com/hatoo/oha) hoặc chạy từ máy LAN khác để không ăn CPU server
# 1. Benchmark API đọc danh sách/health với 5 kết nối đồng thời
oha -n 1000 -c 5 http://<IP_LAPTOP>:8080/health

# 2. Tải 5 luồng Range download song song trên file >= 1 GiB (chạy 5 tiến trình curl song song)
for i in 1 2 3 4 5; do
  curl -fsS -o /dev/null -H "Cookie: rustdrive_session=<SESSION>" \
    "http://127.0.0.1:8080/api/v1/nodes/<NODE_ID>/content" &
done
# Theo dõi peak VmRSS trong khi 5 luồng đang chạy:
watch -n 0.5 "grep -E '^(VmRSS|VmHWM):' /proc/$(pgrep -x rustdrive)/status"
wait
```

#### Bước 4: Benchmark luồng 5 GiB SSD (`tmp/`) → HDD (`/mnt/data/blobs`) & Spindown (`REQ-NFR-010`, `REQ-HW-004`)

```bash
# 1. Đo băng thông ghi thuần của HDD 320 GB để làm mốc 100%
sudo dd if=/dev/zero of=/mnt/data/hdd-baseline.bin bs=1M count=2048 conv=fdatasync status=progress
sudo rm -f /mnt/data/hdd-baseline.bin

# 2. Chạy script spike 5 GiB (chunk 32 MiB) từ SSD tmp/ sang HDD blobs/
cd spikes/stream-upload-range
chmod +x bench-laptop.sh
TMP_DIR=/var/lib/rustdrive/tmp BLOBS_DIR=/mnt/data/blobs ./bench-laptop.sh

# 3. Kiểm tra HDD có giữ trạng thái standby khi duyệt thư mục/thumbnail trên Web không:
sudo hdparm -y /dev/disk/by-id/<ID_HDD_320GB>
# Duyệt vài thư mục ảnh, tìm kiếm FTS5 trên Web, sau đó kiểm tra lại:
sudo hdparm -C /dev/disk/by-id/<ID_HDD_320GB>
```

#### Bước 5: Benchmark Quick Tunnel & Kiểm thử Cảnh báo Nhiệt / Nguồn điện (`stress-ng` → `ntfy`, `T4.3`)

```bash
# 1. Kiểm tra Quick Tunnel upload tus chunk <= 50 MB & tự báo URL mới qua ntfy (< 30s)
sudo systemctl restart cloudflared-quick.service
time bash -c 'until [ -s /run/rustdrive/quick-tunnel-url ]; do sleep 0.5; done; cat /run/rustdrive/quick-tunnel-url'

# 2. Kiểm tra cảnh báo nhiệt độ CPU > 85°C (2 phút) bằng stress-ng
sudo apt-get install -y stress-ng
stress-ng --cpu 4 --timeout 5m &
watch -n 2 "sensors | grep -E 'Package|Core'"
# Quan sát điện thoại nhận push từ ntfy trong <= 3 phút; sau khi dừng stress-ng, xác nhận nhận thêm thông báo "đã hồi phục".

# 3. Kiểm tra cảnh báo mất AC (rút dây sạc laptop -> kiểm tra ntfy) và tự tắt máy khi pin < 15% (dry-run trước):
sudo DRY_RUN=1 /usr/local/bin/battery-guard.sh
```

#### Bảng ghi nhận kết quả chờ đo — Server Laptop Core i7-620M

| Hạng mục đo | Mã REQ | Mục tiêu bắt buộc | Lệnh / Công cụ | Kết quả đo thực tế | Trạng thái |
|---|---|---|---|---|---|
| Kích thước binary `rustdrive-linux-amd64` | `REQ-NFR-004` | ≤ 20 MB | `ls -lh` trong CI release | *Chờ tag `v1.0.0`* | `PENDING` |
| Tương thích Core i7-620M (không AVX) | `REQ-NFR-006` | Không `SIGILL` | Chạy binary trên i7-620M | *Chờ đo trên laptop* | `PENDING` |
| Thời gian khởi động trên SSD 128 GB | `REQ-NFR-005` | ≤ 1.0 giây | Đo tới HTTP 200 `/health` | *Chờ đo trên laptop* | `PENDING` |
| RAM server lúc idle (`VmRSS`) | `REQ-NFR-001` | ≤ 30 MB | `/proc/<pid>/status` sau 5 phút | *Chờ đo trên laptop* | `PENDING` |
| RAM server khi 5 luồng tải đồng thời | `REQ-NFR-002` | ≤ 80 MB | `VmRSS` / `VmHWM` khi tải 5 luồng | *Chờ đo trên laptop* | `PENDING` |
| CPU overhead của `sysmon` (idle 60s / SSE 2s) | `REQ-NFR-003` | < 1% CPU | `pidstat` trong 10 phút | *Chờ đo trên laptop* | `PENDING` |
| Thông lượng API đọc (`oha -n 1000 -c 5`) | `REQ-NFR-002` | Ghi nhận p50/p95/RPS | `oha` từ máy LAN | *Chờ đo trên laptop* | `PENDING` |
| Ghi 5 GiB SSD → HDD (tus 32 MiB) | `REQ-NFR-010` | ≥ 90% băng thông HDD | `bench-laptop.sh` vs `dd` | *Chờ đo trên laptop* | `PENDING` |
| HDD giữ `standby` khi duyệt/tìm kiếm SSD | `REQ-HW-004` | Không spin-up HDD | `hdparm -C` | *Chờ đo trên laptop* | `PENDING` |
| Quick Tunnel tus upload & đẩy URL qua `ntfy` | `REQ-REM-004/005` | < 30s nhận URL; upload ≥ 2 GB OK | `test-quick-tunnel.sh` | *Chờ đo trên laptop* | `PENDING` |
| Cảnh báo `stress-ng` CPU > 85°C → `ntfy` | `REQ-MON-006/007` | Push ≤ 3 phút, cooldown 30p, có hồi phục | `stress-ng --cpu 4` | *Chờ đo trên laptop* | `PENDING` |

---

### B.2 Runbook Benchmark App Android & CI Release (`Task 7.2`)

**Mục tiêu kiểm chứng (`REQ-NFR-008`, `REQ-NFR-009`, `Gate 5`):**
1. **Kích thước APK Release**: Workflow `.github/workflows/android-release.yml` bật `isMinifyEnabled = true`, `isShrinkResources = true` (R8) và tự động assert APK release **≤ 15 MB (`15,728,640 bytes`)**.
2. **Độ mượt UI 60 fps & Khởi động (Android Macrobenchmark)**:
   - Thiết bị kiểm thử tối thiểu theo Gate 5: Android 8.0 (`minSdk 26`), Android 11, Android 14 (ít nhất 1 máy vật lý).
   - Chạy `Macrobenchmark` đo `StartupTimingMetric` và `FrameTimingMetric` khi cuộn danh sách 1.000+ tệp trong `LazyVerticalGrid` (mục tiêu `P95 frame duration ≤ 16.6 ms` tương đương 60 fps).
3. **Sao lưu 1.000 ảnh & Tiết kiệm pin (`WorkManager`)**:
   - Nạp bộ 1.000 ảnh mẫu lên thư mục DCIM của thiết bị Android, bật điều kiện *Chỉ Wi-Fi* và *Chỉ khi sạc*.
   - Đo thời gian hoàn tất, kiểm tra `POST /api/v1/backup/check` lần chạy thứ 2 bỏ qua 100% ảnh đã sao lưu (0 upload trùng).
   - Kiểm tra **0 ANR** (`adb shell dumpsys activity anr` / logcat) và mức tiêu thụ pin qua `adb shell dumpsys batterystats --reset` trước khi sao lưu và xuất báo cáo sau khi xong.
4. **Chuyển mạng giữa chừng (Wi-Fi LAN ↔ 4G Tailscale ↔ Quick Tunnel)**:
   - Bắt đầu upload tệp ≥ 500 MB qua Wi-Fi LAN, tắt Wi-Fi để máy chuyển sang 4G (bật Tailscale, và test thêm kịch bản tắt Tailscale để rơi về Quick Tunnel) → xác nhận `WorkManager` + `tus` nối lại đúng offset và khớp SHA-256 trên server.

#### Bảng ghi nhận kết quả chờ đo — Android (API 26 / 30 / 34)

| Hạng mục đo | Mã REQ | Mục tiêu bắt buộc | Thiết bị / Công cụ | Kết quả đo thực tế | Trạng thái |
|---|---|---|---|---|---|
| Kích thước APK Release (R8 shrink) | `REQ-NFR-008` | ≤ 15 MB (`15,728,640 B`) | CI `android-release.yml` | *Chờ log CI tag `v1.0.0`* | `PENDING` |
| Thời gian khởi động nguội (Cold Start) | `REQ-NFR-008` | Ghi nhận P50/P95 ms | Macrobenchmark | *Chờ đo trên máy Android* | `PENDING` |
| Độ mượt cuộn `LazyVerticalGrid` | `REQ-NFR-008` | 60 fps (P95 ≤ 16.6 ms) | Macrobenchmark `FrameTimingMetric` | *Chờ đo trên máy Android* | `PENDING` |
| Sao lưu 1.000 ảnh nền (`WorkManager`) | `REQ-NFR-008/009` | 0 ANR, chống trùng 100% | Android 8/11/14 + `batterystats` | *Chờ đo trên máy Android* | `PENDING` |
| Chuyển mạch Wi-Fi ↔ 4G khi đang upload | `REQ-AND-003/005` | Chuyển tuyến < 3s, 0 mất byte | Máy thật chuyển mạng | *Chờ đo trên máy Android* | `PENDING` |
