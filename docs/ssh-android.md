# Hướng dẫn SSH từ Android tới RustDrive NAS (Termius & Termux)

> **Mục tiêu**: Kết nối SSH an toàn từ điện thoại Android tới Ubuntu Server bằng khóa **`ed25519`** (không dùng mật khẩu) qua **mạng LAN (`nas`)** khi ở nhà và qua **Tailscale (`nas-ts`)** khi dùng 4G bên ngoài.

---

## 1. Chuẩn bị trước khi cấu hình

1. Server Ubuntu đã chạy `sshd` và bật `PubkeyAuthentication yes` (trước khi khóa hẳn mật khẩu bằng `apply-ssh-hardening.sh`, bạn cần nạp khóa công khai của điện thoại vào `~/.ssh/authorized_keys`, hoặc dùng máy Windows đã SSH được vào server để dán khóa của điện thoại vào).
2. Biết các thông tin sau của server:
   - **Username Ubuntu**: ví dụ `ubuntu`
   - **IP LAN**: ví dụ `192.168.1.50`
   - **Địa chỉ Tailscale**: ví dụ `nas.tailnet.ts.net` (hoặc IP `100.x.y.z`)
3. Nếu dùng từ ngoài nhà qua `nas-ts`, điện thoại Android cần cài app **Tailscale** và đang bật kết nối tới cùng tailnet.

---

## 2. Cách 1 — Dùng **Termius** (Giao diện trực quan, hỗ trợ deeplink từ app RustDrive)

> **Khuyên dùng** nếu bạn muốn bấm nút **Mở Termius** trực tiếp từ tab **Server → SSH** trong app RustDrive Android.

### Bước 1: Tạo khóa `ed25519` trong Termius
1. Cài **Termius** từ Google Play và mở ứng dụng.
2. Ở thanh điều hướng dưới (hoặc menu trái), chọn **Keychain** (`Keys`).
3. Bấm dấu **`+`** → chọn **Generate Key** (hoặc **New Key**).
4. Điền thông tin:
   - **Label**: `RustDrive Android`
   - **Type / Algorithm**: chọn **`Ed25519`** (bắt buộc — server chỉ chấp nhận `ssh-ed25519`).
   - **Passphrase**: (tuỳ chọn, nên đặt hoặc dùng khóa vân tay của Termius).
5. Bấm **Save** (biểu tượng dấu tích).

### Bước 2: Lấy Public Key và nạp lên Ubuntu Server
1. Trong **Keychain**, chạm giữ hoặc bấm biểu tượng `⋮` trên khóa `RustDrive Android` → chọn **Export / Copy Public Key**.
2. Nội dung sao chép sẽ có dạng:
   ```text
   ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... Termius-Android
   ```
3. Thêm dòng đó vào `~/.ssh/authorized_keys` trên server Ubuntu (qua SSH từ máy Windows `ssh nas` hoặc trực tiếp trên server):
   ```bash
   mkdir -p ~/.ssh && chmod 700 ~/.ssh
   echo 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... Termius-Android' >> ~/.ssh/authorized_keys
   chmod 600 ~/.ssh/authorized_keys
   ```

### Bước 3: Tạo 2 Host `nas` (LAN) và `nas-ts` (Tailscale)
1. Quay lại tab **Hosts** → bấm **`+`** → **New Host**.
2. Tạo Host 1 (dùng ở nhà):
   - **Alias / Label**: `nas`
   - **Hostname / IP**: `192.168.1.50`
   - **Port**: `22`
   - **Username**: `ubuntu`
   - **Key**: chọn **`RustDrive Android`** (mục SSH Key)
   - Bấm **Save**.
3. Tạo Host 2 (dùng ngoài đường qua 4G):
   - **Alias / Label**: `nas-ts`
   - **Hostname / IP**: `nas.tailnet.ts.net` (hoặc IP Tailscale `100.x.y.z`)
   - **Port**: `22`
   - **Username**: `ubuntu`
   - **Key**: chọn **`RustDrive Android`**
   - Bấm **Save**.
4. Chạm vào `nas` (khi cùng Wi-Fi) hoặc `nas-ts` (khi bật Tailscale trên 4G) → xác nhận **Accept** fingerprint máy chủ lần đầu → vào shell Ubuntu thành công.

---

## 3. Cách 2 — Dùng **Termux** (Terminal Linux đầy đủ trên Android)

> **Khuyên dùng** nếu bạn quen dòng lệnh `ssh nas`, `scp`, `rsync` hoặc thích môi trường GNU/Linux trên điện thoại. Nên cài **Termux từ F-Droid** hoặc GitHub Releases chính thức (bản trên Google Play cũ thường không còn cập nhật).

### Bước 1: Cài OpenSSH trong Termux
Mở Termux và chạy lần lượt:

```bash
pkg update && pkg upgrade -y
pkg install -y openssh
```

### Bước 2: Sinh cặp khóa `ed25519`
```bash
mkdir -p ~/.ssh && chmod 700 ~/.ssh
ssh-keygen -t ed25519 -a 64 -f ~/.ssh/id_ed25519_rustdrive -C "rustdrive-termux"
cat ~/.ssh/id_ed25519_rustdrive.pub
```

Sao chép toàn bộ dòng `ssh-ed25519 AAAA...` hiện ra.

### Bước 3: Đẩy khóa lên server
- Nếu server **chưa tắt** đăng nhập mật khẩu và bạn đang ở cùng mạng LAN:
  ```bash
  ssh-copy-id -i ~/.ssh/id_ed25519_rustdrive.pub ubuntu@192.168.1.50
  ```
- Nếu server **đã tắt** đăng nhập mật khẩu: sao chép nội dung `.pub` ở Bước 2 rồi dán vào `~/.ssh/authorized_keys` trên server thông qua máy Windows (`ssh nas`).

### Bước 4: Tạo `~/.ssh/config` cho `nas` và `nas-ts`
```bash
cat > ~/.ssh/config <<'EOF'
Host nas
    HostName 192.168.1.50
    Port 22
    User ubuntu
    IdentityFile ~/.ssh/id_ed25519_rustdrive
    IdentitiesOnly yes
    ServerAliveInterval 60
    ServerAliveCountMax 3

Host nas-ts
    HostName nas.tailnet.ts.net
    Port 22
    User ubuntu
    IdentityFile ~/.ssh/id_ed25519_rustdrive
    IdentitiesOnly yes
    ServerAliveInterval 60
    ServerAliveCountMax 3
EOF
chmod 600 ~/.ssh/config
```

### Bước 5: Kiểm tra kết nối
```bash
# Khi ở nhà (Wi-Fi LAN)
ssh nas

# Khi ra ngoài (4G + bật app Tailscale)
ssh nas-ts
```

---

## 4. Tích hợp với App RustDrive Android

Trong app **RustDrive Android**:
1. Mở tab **Server** (màn hình giám sát phần cứng).
2. Bấm nút **SSH** để mở màn hình SSH nhanh:
   - Chạm **Sao chép** để lấy nhanh lệnh `ssh ubuntu@192.168.1.50` hoặc `ssh ubuntu@nas.tailnet.ts.net` dán vào Termux.
   - Bấm **Mở Termius** để nhảy thẳng sang Termius.

---

## 5. Xử lý sự cố thường gặp

- **`Permission denied (publickey)`**:
  - Kiểm tra loại khóa phải là **`ed25519`** (RSA bị `sshd-rustdrive.conf` từ chối theo `PubkeyAcceptedAlgorithms ssh-ed25519`).
  - Kiểm tra đúng username Ubuntu và khóa đã có trong `~/.ssh/authorized_keys` trên server.
- **Không kết nối được `nas-ts` trên mạng 4G**:
  - Mở app **Tailscale** trên Android xem công tắc VPN có đang bật không và node `nas` có báo trạng thái xanh (`Connected`) không.
  - Nếu bạn đang bật một VPN khác (như AdGuard / 1.1.1.1 / VPN công ty), Android sẽ tự ngắt Tailscale — hãy tắt VPN kia khi cần SSH qua `nas-ts`.
- **Bị `fail2ban` khóa tạm thời do thử sai quá 3 lần**:
  - Đợi hết thời gian ban (mặc định 1 giờ) hoặc vào trực tiếp máy server / từ thiết bị khác đã kết nối chạy:
    ```bash
    sudo fail2ban-client set sshd unbanip <IP_DIEN_THOAI>
    ```
