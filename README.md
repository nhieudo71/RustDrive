# RustDrive — NAS Cá nhân Kiểu Google Drive cho Laptop Cũ (24/7)

**RustDrive** là hệ thống lưu trữ đám mây tự host (self-hosted NAS) viết bằng **Rust**, giao diện Web phong cách **Google Drive** (Svelte 5 nhúng trực tiếp thành một single binary) kết hợp ứng dụng **Android native (Kotlin + Jetpack Compose)**.

Dự án được tối ưu chuyên biệt để chạy ổn định **24/7** trên máy cấu hình khiêm tốn — tiêu biểu là **laptop Intel Core i7-620M (2 nhân 4 luồng, không AVX/AVX2, 4 GB RAM, SSD 128 GB + HDD 320 GB)** cài Ubuntu Server 22.04/24.04 LTS — không cần mở port router, không cần mua tên miền riêng, và không cần cài thêm Redis/PostgreSQL/Prometheus.

---

## Tính năng nổi bật (MVP v1.0.0)

- **Giao diện Web giống Google Drive**: Duyệt lưới/danh sách, virtual scroll (thư mục tới 50.000 mục), kéo-thả upload resumable **tus 1.0** (chunk ≤ 50 MB), tải về hỗ trợ **HTTP Range** & **ZIP stream**, xem trước ảnh/video/audio/PDF/text, tìm kiếm **SQLite FTS5** tiếng Việt có dấu, Thùng rác tự dọn sau 30 ngày, chia sẻ link công khai (có mật khẩu & ngày hết hạn), Dark/Light mode & PWA.
- **Phân tầng lưu trữ 2 ổ đĩa (SSD + HDD)**: Toàn bộ DB, cache thumbnail WebP và thư mục ghép chunk nằm trên **SSD**; chỉ các file dữ liệu hoàn chỉnh (blob UUID) và backup DB nằm trên **HDD**, giúp duyệt file cực nhanh mà vẫn cho phép HDD ngủ (`standby`) để mát và êm.
- **App Android Kotlin Native**: Tự động sao lưu ảnh/video nền theo điều kiện Wi-Fi/sạc (chống trùng qua hash), xem media qua ExoPlayer, chia sẻ file từ app khác, lưu file offline, màn hình giám sát Server và **tự chuyển kết nối `LAN → Tailscale → Cloudflare Quick Tunnel`**.
- **Truy cập từ xa không mở port router**: Chạy song song **Tailscale** (URL HTTPS cố định + SSH) và **Cloudflare Quick Tunnel** (`*.trycloudflare.com` miễn phí, tự báo URL mới qua **`ntfy`** trong < 30 giây).
- **Giám sát Laptop 24/7 & Cảnh báo `ntfy`**: Đọc nhiệt độ từng nhân CPU (`coretemp`), SMART của cả SSD & HDD, RAM/swap, nguồn AC/pin laptop; tự tắt máy sạch khi mất điện và pin < 15%.

---

## Kiến trúc phân tầng SSD / HDD cho Laptop Core i7-620M

```text
┌─────────────────────────────────────────────────────────────────────────┐
│                    Ubuntu Server 22.04 / 24.04 (x86_64)                 │
│          Laptop Core i7-620M (SSE4.2 + AES-NI, không AVX/AVX2)          │
├─────────────────────────────────┬───────────────────────────────────────┤
│   SSD 128 GB (Tầng nóng /)      │   HDD 320 GB (Tầng lạnh /mnt/data)    │
│ • /usr/local/bin/rustdrive      │ • /mnt/data/blobs/    (blob theo UUID)│
│ • /var/lib/rustdrive/rustdrive.db│ • /mnt/data/backups/  (backup SQLite) │
│   (SQLite WAL + FTS5)           │                                       │
│ • /var/lib/rustdrive/tmp/       │ • Hỗ trợ hdparm -S 120 (spindown khi  │
│   (chunk tus tạm trước fsync)   │   nhàn rỗi để giảm nhiệt & tiếng ồn)  │
│ • /var/cache/rustdrive/thumbs/  │                                       │
│   (thumbnail WebP sinh lazy)    │                                       │
└─────────────────────────────────┴───────────────────────────────────────┘
```

- Đổi tên/di chuyển file chỉ cập nhật SQLite trên SSD, không đụng vào blob trên HDD.
- Ghi file theo chuẩn atomic: nhận các chunk vào `/var/lib/rustdrive/tmp` → kiểm tra SHA-256 → `fsync` → chuyển sang `/mnt/data/blobs` → commit DB.
- Binary release (`x86_64-unknown-linux-musl`) luôn được biên dịch với cờ `-C target-cpu=x86-64 -C target-feature=-avx,-avx2` để không gặp lỗi `SIGILL` trên CPU Arrandale đời 1.

---

## Cài đặt nhanh (< 10 phút)

### Bước 1: Gắn kết HDD 320 GB vào `/mnt/data`

Nếu laptop có 2 ổ đĩa (SSD cài Ubuntu ở `/`, HDD 320 GB làm kho dữ liệu), hãy format và mount HDD vào `/mnt/data` trước khi cài:

```bash
lsblk -o NAME,SIZE,MODEL,TYPE,MOUNTPOINT   # Kiểm tra đúng tên ổ HDD (ví dụ /dev/sdb)
# Hướng dẫn chi tiết parted / mkfs.ext4 / fstab: xem docs/ops-guide.md
```

> Nếu máy chỉ có 1 ổ đĩa để thử nghiệm, bộ cài vẫn tiếp tục tạo `/mnt/data/blobs` trên phân vùng gốc sau khi bạn xác nhận.

### Bước 2: Cài đặt 1 dòng bằng `deploy/install.sh`

Clone mã nguồn (hoặc chạy trực tiếp trên server Ubuntu 22.04/24.04):

```bash
git clone https://github.com/rustdrive/rustdrive.git
cd rustdrive
sudo bash deploy/install.sh
```

> Hoặc cài nhanh bằng gói `.deb` từ trang GitHub Releases:
> ```bash
> curl -fsSLO https://github.com/rustdrive/rustdrive/releases/download/v1.0.0/rustdrive_1.0.0_amd64.deb
> sudo dpkg -i rustdrive_1.0.0_amd64.deb
> ```

Script `deploy/install.sh` tự động hoàn tất trong vài phút:
1. Cài các gói hệ thống cần thiết (`sqlite3`, `smartmontools`, `ca-certificates`, `curl`, `python3`, `rsync`).
2. Tạo user hệ thống `rustdrive` và các thư mục phân tầng SSD/HDD (`/var/lib/rustdrive`, `/var/cache/rustdrive/thumbs`, `/mnt/data/blobs`, `/mnt/data/backups`).
3. Tải binary `rustdrive-linux-amd64` (tương thích Core i7-620M không AVX) vào `/usr/local/bin/rustdrive`, sinh cấu hình `/etc/rustdrive/rustdrive.toml` kèm **topic `ntfy` ngẫu nhiên bí mật**, bật `rustdrive.service` (cổng `8080`) và `rustdrive-smart.timer`.
4. Hỏi tương tác (hoặc truyền cờ tự động) để bật **Tailscale**, **Cloudflare Quick Tunnel**, **Cấu hình Laptop 24/7**, **Cron Backup 03:30** và **SSH Hardening**.

Cài tự động không cần bấm hỏi (ví dụ):
```bash
sudo bash deploy/install.sh --with-tailscale --with-quick-tunnel --with-laptop-24x7 --with-backup-cron --yes
```

### Bước 3: Tạo tài khoản Admin lần đầu

Mở trình duyệt tới `http://<IP_LAN_SERVER>:8080` → màn hình thiết lập ban đầu sẽ cho phép tạo tài khoản **Admin** đầu tiên.  
Hoặc tạo qua CLI:

```bash
sudo -u rustdrive /usr/local/bin/rustdrive create-admin \
  --config /etc/rustdrive/rustdrive.toml \
  --username admin \
  --password 'MatKhauManhCuaBan'
```

---

## Cấu hình Truy cập từ xa & Cảnh báo `ntfy`

RustDrive chạy song song **Tailscale** (đường chính cố định, P2P nhanh, hỗ trợ SSH) và **Cloudflare Quick Tunnel** (miễn phí, không cần tên miền, dùng khi chia sẻ cho người ngoài hoặc khi Android bật VPN khác):

1. **Đăng ký nhận thông báo `ntfy` trên điện thoại**:
   - Cài app **ntfy** (Google Play / F-Droid).
   - Xem tên topic bí mật do bộ cài sinh sẵn ở cuối log cài đặt hoặc trong file cấu hình:
     ```bash
     sudo grep ntfy_topic /etc/rustdrive/rustdrive.toml
     ```
   - Thêm topic đó vào app `ntfy` (server mặc định `https://ntfy.sh`). Từ đây bạn sẽ nhận cả **cảnh báo phần cứng** lẫn **URL Quick Tunnel mới** mỗi khi server khởi động lại (< 30 giây).
2. **Tailscale**:
   - Khi chạy `tailscale-setup.sh`, mở link xác thực trên trình duyệt.
   - Vào **Tailscale Admin Console → DNS** bật **MagicDNS** và **HTTPS Certificates** để có địa chỉ cố định `https://nas.<tailnet>.ts.net`.
3. **Cloudflare Quick Tunnel**:
   - Chạy tự động qua `cloudflared-quick.service`, xuất URL hiện tại vào `/run/rustdrive/quick-tunnel-url` và hiển thị ngay trong Web Admin → **Kết nối**.

Chi tiết từng bước và cách nâng cấp lên Named Tunnel khi có tên miền riêng xem tại [docs/remote-access.md](docs/remote-access.md) và [docs/cloudflare-tunnel.md](docs/cloudflare-tunnel.md).

---

## Cài App Android & Quét QR Ghép Thiết bị

1. Tải tệp `*.apk` bản release (≤ 15 MB, hỗ trợ từ **Android 8.0 / minSdk 26** trở lên) tại mục **GitHub Releases** (hoặc build từ thư mục `android/`).
2. Khi ở cùng mạng Wi-Fi LAN với server, mở trình duyệt Web Admin → vào mục **Kết nối** → bấm **Hiện mã QR ghép điện thoại** (mã chỉ dùng **1 lần** và **hết hạn sau 5 phút**).
3. Mở app **RustDrive** trên Android → chọn **Quét mã QR** (hoặc nhập URL / tự tìm qua mDNS).
4. Token thiết bị được lưu an toàn trong **Android Keystore**; app tự lưu danh sách `LAN`, `Tailscale`, `Quick Tunnel` và tự chuyển mạch với timeout < 1,5 giây mỗi đường.
5. Vào tab **Cài đặt / Sao lưu** để bật tự động sao lưu ảnh & video nền (khuyên chọn *Chỉ khi có Wi-Fi* và *Chỉ khi đang sạc*, và tắt tối ưu hóa pin cho app RustDrive nếu hãng điện thoại chặn WorkManager).

---

## Thiết lập SSH từ Windows & Android

> **Quy tắc an toàn**: Luôn nạp khóa `ed25519` và kiểm tra đăng nhập thành công **trước khi** chạy hardening khóa mật khẩu!

### Trên Windows 10 / 11 (1 chạm với PowerShell)

```powershell
cd tools\windows
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
.\setup-ssh.ps1 -ServerUser <USER_UBUNTU> -LanHost 192.168.1.50 -TailscaleHost nas.tailnet.ts.net
```

Script tự bật OpenSSH Client, tạo khóa `~/.ssh/id_ed25519_rustdrive`, chép khóa lên server, cấu hình `ssh nas` (LAN) và `ssh nas-ts` (Tailscale), đồng thời thêm profile **"RustDrive NAS"** vào Windows Terminal. Xem thêm hướng dẫn **VS Code Remote-SSH** tại [docs/ssh-windows.md](docs/ssh-windows.md).

Sau khi `ssh nas` đăng nhập không cần mật khẩu, chạy hardening trên Ubuntu Server (chặn password, chặn root, bật UFW chỉ cho LAN + `tailscale0`, bật `fail2ban`):

```bash
sudo bash deploy/ssh/apply-ssh-hardening.sh --user <USER_UBUNTU>
```

### Trên Android (Termius / Termux)

Xem hướng dẫn từng bước tạo khóa `ed25519` và kết nối từ tab **Server → SSH** của app Android tại [docs/ssh-android.md](docs/ssh-android.md).

---

## Vận hành Laptop 24/7, Giám sát & Bảo trì

Nếu bỏ qua bước laptop khi cài đặt, bạn có thể áp dụng cấu hình vận hành 24/7 bất cứ lúc nào:

```bash
sudo bash deploy/laptop/apply-laptop-24x7.sh --hdd-mount /mnt/data
```

Script sẽ cấu hình:
- **`HandleLidSwitch=ignore`** (`/etc/systemd/logind.conf.d/rustdrive-lid.conf`): gập nắp laptop máy vẫn chạy bình thường.
- **`consoleblank=60`** (GRUB): tự tắt đèn màn hình console sau 60 giây.
- **`hdparm -S 120 -B 127`**: cho HDD 320 GB ngủ khi nhàn rỗi ~10 phút.
- **`rustdrive-battery-guard.timer`**: khi mất nguồn AC và pin **< 15%**, tự dừng `rustdrive.service`, `sync` ổ đĩa và `systemctl poweroff` an toàn để bảo vệ SQLite WAL và đầu từ HDD.

Ngưỡng cảnh báo mặc định trong `/etc/rustdrive/rustdrive.toml` (có cooldown 30 phút & báo khi hồi phục):
- CPU Core i7-620M > **85°C** liên tục 2 phút (`TjMax = 105°C`)
- HDD > **50°C** | SSD > **65°C** | RAM > **90%** | Dung lượng SSD/HDD > **90%**
- Mất nguồn AC (chuyển sang pin) | Pin < **20%** | `tailscaled` hoặc `cloudflared-quick` ngừng chạy

---

## Backup, Restore & Kiểm tra toàn vẹn (`rustdrive fsck`)

- **Sao lưu thủ công (WAL-safe, kiểm tra `PRAGMA integrity_check`, lưu sang HDD)**:
  ```bash
  sudo /usr/local/bin/rustdrive-backup-db.sh
  # Đồng bộ thêm cả blobs + backups sang ổ USB gắn ngoài:
  sudo /usr/local/bin/rustdrive-backup-db.sh --usb-dest /mnt/usb-backup
  ```
- **Khôi phục từ bản backup (tự dừng service, phục hồi DB, chạy `fsck`, bật lại service)**:
  ```bash
  sudo /usr/local/bin/rustdrive-backup-db.sh --restore /mnt/data/backups/rustdrive-YYYYmmdd-HHMMSS.db.gz
  ```
- **Đối soát toàn vẹn DB (SSD) ↔ Blobs (HDD)**:
  ```bash
  sudo -u rustdrive /usr/local/bin/rustdrive fsck --config /etc/rustdrive/rustdrive.toml --verify-sha256
  # Thêm --repair nếu muốn dọn blob mồ côi trên HDD và dòng blob không còn tham chiếu
  ```

---

## FAQ Xử lý sự cố nhanh

<details>
<summary><strong>1. Chạy binary báo lỗi <code>Illegal instruction (SIGILL)</code> trên laptop cũ?</strong></summary>

CPU Intel Core i7-620M không có tập lệnh AVX/AVX2. Hãy dùng đúng gói release `rustdrive-linux-amd64` / `.deb` chính thức của RustDrive (đã khóa `-C target-cpu=x86-64 -C target-feature=-avx,-avx2` trong `.cargo/config.toml`).
</details>

<details>
<summary><strong>2. Dashboard hiển thị nhiệt độ hoặc pin là <code>N/A</code>?</strong></summary>

Nếu bạn đang chạy thử trong máy ảo (VM/Docker/CI) không có cảm biến `coretemp` hay `BAT0`, RustDrive trả về `"N/A"` để không bị crash. Trên laptop thật, hãy kiểm tra `sensors` và xem `/run/rustdrive/smart.json` (`sudo systemctl status rustdrive-smart.timer`).
</details>

<details>
<summary><strong>3. App Android tự mất Tailscale khi bật VPN khác (1.1.1.1 / AdGuard)?</strong></summary>

Android chỉ cho phép **1 VPN hoạt động cùng lúc**. Khi đó Connection Manager của app sẽ tự động chuyển sang địa chỉ **LAN** (nếu ở nhà) hoặc **Cloudflare Quick Tunnel** (`*.trycloudflare.com`). Bạn có thể lấy link Quick Tunnel mới nhất ngay trong thông báo `ntfy`.
</details>

<details>
<summary><strong>4. Quick Tunnel báo trống hoặc đổi URL mà không thấy thông báo?</strong></summary>

Kiểm tra `sudo journalctl -u cloudflared-quick -n 50 --no-pager` và `cat /run/rustdrive/quick-tunnel-url`. Đảm bảo `ntfy_topic` trong `/etc/rustdrive/rustdrive.toml` khớp với topic bạn đăng ký trên app `ntfy`.
</details>

---

## Danh mục tài liệu chi tiết

- [docs/ops-guide.md](docs/ops-guide.md) — Phân vùng HDD `/mnt/data`, quản lý systemd, diễn tập backup/restore, bảo trì laptop 24/7 & troubleshooting.
- [docs/remote-access.md](docs/remote-access.md) — Thiết lập Tailscale, Cloudflare Quick Tunnel & `ntfy` không mở port router.
- [docs/cloudflare-tunnel.md](docs/cloudflare-tunnel.md) — Lộ trình nâng cấp lên Cloudflare Named Tunnel + Zero Trust Access (`v1.x`).
- [docs/ssh-windows.md](docs/ssh-windows.md) — Thiết lập SSH 1 chạm trên Windows 10/11, Windows Terminal & VS Code Remote-SSH.
- [docs/ssh-android.md](docs/ssh-android.md) — Thiết lập SSH từ Android bằng Termius & Termux.
- [docs/benchmarks.md](docs/benchmarks.md) — Số liệu đo kiểm thực tế cục bộ & runbook benchmark phần cứng Core i7-620M / Android.
- [docs/openapi.yaml](docs/openapi.yaml) — Hợp đồng REST API OpenAPI 3.1 dùng chung cho Web và Android.
- [CHANGELOG.md](CHANGELOG.md) — Nhật ký phát hành phiên bản `v1.0.0` và lộ trình `v1.x`.
