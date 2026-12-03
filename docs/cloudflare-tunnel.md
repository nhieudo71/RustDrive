# Lộ trình Nâng cấp Cloudflare Named Tunnel & Access (`v1.x`)

> **Phạm vi**: Tài liệu dành cho giai đoạn **v1.x** khi bạn sở hữu **tên miền riêng** (ví dụ `example.com`) và muốn thay thế URL ngẫu nhiên `*.trycloudflare.com` bằng tên miền cố định (ví dụ `drive.example.com`) kèm xác thực Zero Trust và SSH qua Cloudflare (`nas-cf`).

---

## 1. Khi nào nên nâng cấp từ Quick Tunnel lên Named Tunnel?

| Tiêu chí | Quick Tunnel (MVP hiện tại) | Named Tunnel + Access (`v1.x`) |
|---|---|---|
| Chi phí | 0đ, không cần domain | Chỉ tốn phí tên miền (~200k–300k/năm), Cloudflare Tunnel miễn phí |
| URL Web | Đổi mỗi lần restart server | Cố định vĩnh viễn (`https://drive.example.com`) |
| SSH qua Cloudflare | Không | Có (`ssh nas-cf` qua `cloudflared access ssh`) |
| Bảo vệ trước cổng | Đăng nhập của RustDrive | Thêm lớp **Cloudflare Access** (OTP email / Google / Service Token) trước khi chạm tới laptop |

> **Lưu ý giới hạn Cloudflare Free**: Ngay cả khi dùng Named Tunnel, gói Cloudflare miễn phí vẫn giữ giới hạn **100 MB cho mỗi HTTP request**. Nhờ giao thức **tus 1.0** của RustDrive chia chunk `≤ 50 MB`, việc upload file nhiều GB vẫn hoạt động bình thường.

---

## 2. Bước 1 — Chuẩn bị tên miền & tạo Named Tunnel

1. Tạo tài khoản Cloudflare miễn phí và trỏ nameserver tên miền `example.com` về Cloudflare DNS.
2. Đăng nhập `cloudflared` trên Ubuntu Server:

```bash
cloudflared tunnel login
```

Mở URL hiện trên terminal để cấp quyền cho vùng DNS `example.com`. Chứng chỉ `cert.pem` sẽ được lưu vào `~/.cloudflared/cert.pem`.

3. Tạo tunnel cố định tên `rustdrive`:

```bash
cloudflared tunnel create rustdrive
```

Ghi lại **Tunnel UUID** (ví dụ `12345678-aaaa-bbbb-cccc-1234567890ab`) và tệp credentials JSON tại `~/.cloudflared/<TUNNEL_UUID>.json`.

4. Gắn bản ghi DNS CNAME cho Web và SSH:

```bash
cloudflared tunnel route dns rustdrive drive.example.com
cloudflared tunnel route dns rustdrive ssh.example.com
```

---

## 3. Bước 2 — Cấu hình `/etc/cloudflared/config.yml`

Di chuyển tệp credentials vào `/etc/cloudflared/` (quyền `0600`, sở hữu `root:root`):

```bash
sudo mkdir -p /etc/cloudflared
sudo cp ~/.cloudflared/<TUNNEL_UUID>.json /etc/cloudflared/rustdrive.json
sudo chmod 600 /etc/cloudflared/rustdrive.json
```

Tạo `/etc/cloudflared/config.yml`:

```yaml
tunnel: <TUNNEL_UUID>
credentials-file: /etc/cloudflared/rustdrive.json
no-autoupdate: true

ingress:
  # Web UI & API RustDrive
  - hostname: drive.example.com
    service: http://127.0.0.1:8080
    originRequest:
      noHappyEyeballs: true
      keepAliveTimeout: 90s

  # SSH qua Cloudflare Access (v1.x)
  - hostname: ssh.example.com
    service: ssh://127.0.0.1:22

  # Bắt buộc có rule catch-all ở cuối
  - service: http_status:404
```

Kiểm tra cấu hình:

```bash
sudo cloudflared tunnel ingress validate
```

---

## 4. Bước 3 — Tắt Quick Tunnel và bật Named Tunnel service

```bash
# Dừng và tắt Quick Tunnel tạm thời
sudo systemctl disable --now cloudflared-quick.service

# Cài đặt systemd service chính thức cho Named Tunnel
sudo cloudflared --config /etc/cloudflared/config.yml service install
sudo systemctl enable --now cloudflared.service
sudo systemctl status cloudflared.service
```

---

## 5. Bước 4 — Bật Cloudflare Access & Service Token cho Android/API

Vào **Cloudflare Zero Trust Dashboard → Access → Applications → Add an application → Self-hosted**:

### 5.1 Ứng dụng Web (`drive.example.com`)
1. **Application domain**: `drive.example.com`.
2. **Policy 1 (Người dùng trình duyệt)**: Action `Allow`, Include `Emails` (danh sách email gia đình).
3. **Bypass cho link chia sẻ công khai (tùy chọn)**: Nếu muốn người ngoài mở link `/share/*` không cần OTP Cloudflare, thêm application riêng cho đường dẫn `drive.example.com/s/*` và `drive.example.com/api/v1/shares/public/*` với Action `Bypass` (Everybody).
4. **Service Token cho App Android (`CF-Access-Client-Id` / `CF-Access-Client-Secret`)**:
   - Vào **Access → Service Auth → Service Tokens → Create Service Token** (ví dụ `rustdrive-android`).
   - Thêm Policy `Service Auth` vào ứng dụng `drive.example.com` cho token này.
   - Trên app Android (phiên bản `v1.x`), cấu hình cặp header `CF-Access-Client-Id` và `CF-Access-Client-Secret` để app đi qua Cloudflare Access không bị chặn bởi trang đăng nhập HTML.

### 5.2 Ứng dụng SSH (`ssh.example.com`)
1. Tạo Self-hosted Application thứ hai với domain `ssh.example.com`.
2. Policy `Allow` chỉ cho email quản trị viên của bạn.
3. Trong tab **Browser rendering** (tùy chọn), giữ mặc định hoặc bật SSH browser rendering nếu cần.

---

## 6. Bước 5 — Cấu hình `Host nas-cf` trên Windows (`~/.ssh/config`)

Trên máy Windows:
1. Cài `cloudflared` bằng Winget:

```powershell
winget install --id Cloudflare.cloudflared -e
```

2. Mở `%USERPROFILE%\.ssh\config` (đã có sẵn đoạn comment mẫu do `tools/windows/setup-ssh.ps1` tạo) và bỏ comment khối `nas-cf`:

```sshconfig
Host nas-cf
    HostName ssh.example.com
    User YOUR_UBUNTU_USER
    IdentityFile ~/.ssh/id_ed25519_rustdrive
    IdentitiesOnly yes
    ProxyCommand cloudflared.exe access ssh --hostname %h
```

3. Kiểm tra kết nối:

```powershell
ssh nas-cf
```

Lần đầu `cloudflared access ssh` sẽ mở trình duyệt yêu cầu xác thực OTP Cloudflare Access, sau đó phiên SSH đi thẳng vào Ubuntu Server mà không cần mở port 22 ra Internet và không cần bật Tailscale trên máy khách lạ.
