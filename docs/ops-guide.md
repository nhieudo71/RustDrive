# Sổ tay Vận hành & Khắc phục Sự cố RustDrive (Ops Guide)

> **Phần cứng chuẩn**: Laptop Intel Core i7-620M (2C/4T, không AVX/AVX2), RAM 4 GB, **SSD 128 GB** (OS + DB + Cache + `tmp/`) + **HDD 320 GB** (`/mnt/data/blobs` + `/mnt/data/backups`), Ubuntu Server 22.04/24.04 LTS.

---

## 1. Phân vùng & Gắn kết 2 ổ đĩa (SSD 128 GB + HDD 320 GB)

### 1.1 Nguyên tắc phân tầng (`REQ-HW-004`, `REQ-HW-005`)
- **SSD 128 GB** (`/`):
  - `/usr/local/bin/rustdrive`
  - `/var/lib/rustdrive/rustdrive.db` (SQLite WAL + FTS5)
  - `/var/lib/rustdrive/tmp` (chunk tus 1.0 trước khi chuyển sang HDD)
  - `/var/cache/rustdrive/thumbs` (cache thumbnail WebP)
- **HDD 320 GB** (`/mnt/data`):
  - `/mnt/data/blobs` (blob dữ liệu bất biến theo UUID)
  - `/mnt/data/backups` (bản sao lưu SQLite định kỳ)

### 1.2 Format và mount HDD 320 GB vào `/mnt/data`
> **Cảnh báo**: Lệnh `mkfs.ext4` xóa sạch dữ liệu trên phân vùng được chọn. Kiểm tra kỹ tên ổ bằng `lsblk` trước khi chạy!

```bash
# 1. Xác định tên thiết bị HDD (ví dụ /dev/sdb)
lsblk -o NAME,SIZE,MODEL,TYPE,MOUNTPOINT

# 2. Tạo bảng phân vùng GPT và 1 phân vùng ext4 trên /dev/sdb (thay đúng ổ HDD)
sudo parted -s /dev/sdb mklabel gpt
sudo parted -s /dev/sdb mkpart primary ext4 0% 100%
sudo mkfs.ext4 -L rustdrive-data /dev/sdb1

# 3. Lấy UUID của /dev/sdb1
sudo blkid /dev/sdb1

# 4. Tạo mountpoint và thêm vào /etc/fstab (noatime giảm ghi metadata, nofail tránh treo boot)
sudo mkdir -p /mnt/data
echo 'UUID=<UUID_CUA_SDB1> /mnt/data ext4 defaults,noatime,nofail 0 2' | sudo tee -a /etc/fstab
sudo mount -a
df -h / /mnt/data
```

---

## 2. Quản lý dịch vụ `systemd`

| Service / Timer | Vai trò | Lệnh kiểm tra nhanh |
|---|---|---|
| `rustdrive.service` | Server RustDrive chính (port `8080`) | `sudo systemctl status rustdrive` |
| `rustdrive-smart.timer` | Thu thập SMART SSD + HDD mỗi 5 phút → `/run/rustdrive/smart.json` | `sudo systemctl list-timers rustdrive-smart.timer` |
| `cloudflared-quick.service` | Quick Tunnel → `/run/rustdrive/tunnel/quick-tunnel-url` | `sudo cat /run/rustdrive/tunnel/quick-tunnel-url` |
| `tailscaled.service` | Tailscale VPN + `tailscale serve` HTTPS | `tailscale status && tailscale serve status` |
| `rustdrive-battery-guard.timer` | Tự tắt máy sạch khi mất AC & pin < 15% | `sudo systemctl list-timers rustdrive-battery-guard.timer` |

Xem log trực tiếp:

```bash
sudo journalctl -u rustdrive -f
sudo journalctl -u cloudflared-quick -n 50 --no-pager
sudo journalctl -u rustdrive-smart -n 20 --no-pager
```

---

## 3. Quy trình Sao lưu & Diễn tập Khôi phục (Backup / Restore Drill)

### 3.1 Sao lưu SQLite an toàn khi WAL đang chạy
Script `deploy/backup-db.sh` dùng `sqlite3 .backup` (an toàn tuyệt đối khi ứng dụng đang ghi chế độ WAL, không copy thô file `.db` gây hỏng dữ liệu), sau đó chạy `PRAGMA integrity_check` trước khi lưu sang HDD `/mnt/data/backups/`.

```bash
# Chạy sao lưu thủ công ngay lập tức
sudo /usr/local/bin/rustdrive-backup-db.sh

# Kèm đồng bộ thêm sang ổ cứng gắn ngoài (đã mount tại /mnt/usb-backup)
sudo /usr/local/bin/rustdrive-backup-db.sh --usb-dest /mnt/usb-backup
```

### 3.2 Diễn tập khôi phục (Restore Drill)
Nên diễn tập ít nhất 1 lần sau khi cài đặt để chắc chắn bản backup hoạt động:

```bash
# 1. Xem danh sách backup trên HDD
ls -lh /mnt/data/backups/

# 2. Chạy khôi phục tự động (dừng service, backup bản lỗi, phục hồi, chạy fsck, bật lại service)
sudo /usr/local/bin/rustdrive-backup-db.sh --restore /mnt/data/backups/rustdrive-YYYYmmdd-HHMMSS.db.gz

# 3. Kiểm tra lại trạng thái service và API health
sudo systemctl status rustdrive --no-pager
curl -fsS http://127.0.0.1:8080/health
```

### 3.3 Đối soát toàn vẹn DB ↔ Blobs (`rustdrive fsck`)
Khi nghi ngờ lệch dữ liệu giữa SQLite (SSD) và `/mnt/data/blobs` (HDD) sau sự cố mất điện đột ngột:

```bash
sudo -u rustdrive /usr/local/bin/rustdrive fsck --config /etc/rustdrive/rustdrive.toml
```

---

## 4. Bảo trì phần cứng Laptop Core i7-620M chạy 24/7

1. **Nhiệt độ CPU (`TjMax 105°C`)**:
   - Trước khi vận hành 24/7, vệ sinh bụi quạt tản nhiệt và thay keo tản nhiệt cho CPU i7-620M.
   - Ngưỡng cảnh báo mặc định là **85°C liên tục 2 phút** (`ntfy` sẽ đẩy thông báo).
   - Kiểm tra nhanh qua CLI: `sensors` (gói `lm-sensors`).
2. **Kiểm tra trạng thái ngủ (spindown) của HDD 320 GB**:
   ```bash
   sudo hdparm -C /dev/disk/by-id/<ID_HDD_CUA_BAN>
   ```
   - `standby`: HDD đang nghỉ, không phát tiếng ồn/nhiệt.
   - `active/idle`: HDD đang quay (có người tải file hoặc vừa chạy `smartctl`).
3. **Kiểm tra pin mini-UPS**:
   - Xem thông số pin/AC: `grep . /sys/class/power_supply/AC*/online /sys/class/power_supply/BAT*/capacity`.
   - Thử nghiệm rút sạc kiểm tra `ntfy` báo mất AC; khi pin xuống `< 15%`, `rustdrive-battery-guard.timer` tự dừng `rustdrive`, chạy `sync` và `systemctl poweroff`.

---

## 5. Xử lý sự cố thường gặp (Troubleshooting)

- **Crash `SIGILL (Illegal Instruction)` khi chạy binary**:
  - Nguyên nhân: Binary bị biên dịch có AVX/AVX2 mà CPU Core i7-620M không hỗ trợ.
  - Khắc phục: Kiểm tra `.cargo/config.toml` phải có `target-cpu=x86-64` và `target-feature=-avx,-avx2`; dùng binary release chính thức (`x86_64-unknown-linux-musl`).
- **Tệp `/run/rustdrive/smart.json` trống hoặc thiếu ổ đĩa**:
  - Kiểm tra gói `smartmontools` đã cài chưa (`which smartctl`).
  - Chạy thủ công `sudo /usr/local/bin/collect-smart.sh && cat /run/rustdrive/smart.json`.
  - Lưu ý trong máy ảo VM (VirtualBox/QEMU/CI), ổ đĩa ảo thường không có SMART nên `devices` sẽ là `[]` và hệ thống trả `"N/A"` an toàn.
- **Không thấy URL trong `/run/rustdrive/tunnel/quick-tunnel-url`**:
  - Kiểm tra log `sudo journalctl -u cloudflared-quick -n 50 --no-pager`.
  - Thử khởi động lại: `sudo systemctl restart cloudflared-quick`.
- **Lỡ bị khóa SSH (không đăng nhập được)**:
  - Cắm bàn phím/màn hình trực tiếp vào laptop (vì laptop không sleep khi đóng nắp, chỉ cần nhấn phím để bật lại màn hình `consoleblank=60`), kiểm tra `~/.ssh/authorized_keys` và `sudo sshd -T`.
