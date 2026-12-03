# Hướng dẫn Truy cập Từ xa RustDrive (Tailscale + Cloudflare Quick Tunnel + ntfy)

> **Mục tiêu**: Truy cập RustDrive Web, App Android và SSH từ bên ngoài (mạng 4G, quán cà phê) **không cần mở port router**, hoạt động mượt phía sau CGNAT của nhà mạng Việt Nam, chưa cần mua tên miền riêng.

---

## 1. Kiến trúc song song 2 kênh truy cập

RustDrive vận hành song song hai kênh bổ trợ nhau:

| Tiêu chí | Tailscale (Đường chính cố định) | Cloudflare Quick Tunnel (Dự phòng / Chia sẻ) |
|---|---|---|
| **Địa chỉ** | Cố định: `https://nas.<tailnet>.ts.net` | Ngẫu nhiên mỗi lần khởi động lại: `https://*.trycloudflare.com` |
| **Tên miền riêng** | Không cần (dùng MagicDNS miễn phí) | Không cần (miễn phí `trycloudflare.com`) |
| **Hỗ trợ SSH** | Có (`ssh nas-ts` hoặc Tailscale SSH) | Không (chỉ HTTP/HTTPS ở bản MVP) |
| **Upload file lớn (> 100 MB)** | Không giới hạn request (P2P trực tiếp) | Giới hạn `100 MB/HTTP request` → RustDrive tự cắt tus chunk `≤ 50 MB` |
| **Chia sẻ cho người ngoài** | Không (người nhận phải vào tailnet) | Có (bất kỳ ai có link đều mở được) |
| **Xung đột VPN Android** | Bị tắt nếu bật VPN khác | Hoạt động bình thường ngay cả khi bật VPN khác |

Luồng tự động cập nhật Quick Tunnel:
1. `cloudflared-quick.service` chạy `cloudflared-quick-wrapper.sh`, bắt URL `https://*.trycloudflare.com` từ `stderr` và ghi nguyên tử vào `/run/rustdrive/tunnel/quick-tunnel-url`.
2. Tiến trình `rustdrive` theo dõi tệp `/run/rustdrive/tunnel/quick-tunnel-url` (< 30 giây), tự cập nhật trang **Kết nối**, mã QR và đẩy URL mới tới điện thoại qua **`ntfy`**.

---

## 2. Thiết lập trên Ubuntu Server

### 2.1 Cài đặt và bật Tailscale (`tailscale-setup.sh`)

```bash
cd /path/to/rustdrive/deploy/remote
sudo chmod +x tailscale-setup.sh
sudo ./tailscale-setup.sh --hostname nas --ssh --port 8080
```

Trong quá trình chạy:
1. Script cài Tailscale từ kho APT chính thức, chạy `tailscale up --hostname=nas --ssh` và in ra đường dẫn đăng nhập OAuth (Google/GitHub/Microsoft). Mở link đó trên trình duyệt để xác thực thiết bị `nas`.
2. Vào **Tailscale Admin Console → DNS**:
   - Bật **MagicDNS**.
   - Bật **HTTPS Certificates** (để `tailscale serve` cấp chứng chỉ Let's Encrypt hợp lệ cho `https://nas.<tailnet>.ts.net`).
3. Kiểm tra lại trên server:

```bash
tailscale status
tailscale serve status
```

Kết quả mong đợi của `tailscale serve status` hiển thị proxy `https://nas.<tailnet>.ts.net` trỏ về `http://127.0.0.1:8080`.

### 2.2 Cài đặt Cloudflare Quick Tunnel (`cloudflared-quick.service`)

1. Cài `cloudflared` (phiên bản `amd64` cho Ubuntu `x86_64`):

```bash
curl -fsSL https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64.deb -o /tmp/cloudflared.deb
sudo dpkg -i /tmp/cloudflared.deb
rm -f /tmp/cloudflared.deb
cloudflared --version
```

2. Cài wrapper script và systemd service:

```bash
sudo install -m 0644 deploy/rustdrive-tmpfiles.conf /etc/tmpfiles.d/rustdrive.conf
sudo systemd-tmpfiles --create /etc/tmpfiles.d/rustdrive.conf
sudo install -m 0755 deploy/remote/cloudflared-quick-wrapper.sh /usr/local/bin/cloudflared-quick-wrapper.sh
sudo install -m 0644 deploy/remote/cloudflared-quick.service /etc/systemd/system/cloudflared-quick.service
sudo systemctl daemon-reload
sudo systemctl enable --now cloudflared-quick.service
```

3. Kiểm tra URL Quick Tunnel đã được xuất ra `/run/rustdrive/tunnel/quick-tunnel-url` chưa:

```bash
sudo systemctl status cloudflared-quick.service
sudo cat /run/rustdrive/tunnel/quick-tunnel-url
```

> **Lưu ý**: Thư mục `/run/rustdrive` có quyền `0750` (`root:rustdrive`), `/run/rustdrive/tunnel` có quyền `0750` (`rustdrive:rustdrive`), và tệp `/run/rustdrive/tunnel/quick-tunnel-url` có quyền `0640` (`rustdrive:rustdrive`) để hạn chế người dùng cục bộ khác đọc được URL tunnel. Mỗi lần `cloudflared-quick.service` khởi động lại, wrapper tự xóa URL cũ trước khi ghi URL mới.

---

## 3. Thiết lập máy khách (Windows & Android)

### 3.1 Trên Windows 10 / 11

1. Tải và cài **Tailscale for Windows** tại `https://tailscale.com/download/windows`.
2. Đăng nhập cùng tài khoản Tailscale với server `nas`.
3. Mở trình duyệt vào `https://nas.<tailnet>.ts.net` (có ổ khóa HTTPS xanh, không báo lỗi chứng chỉ).
4. Để dùng SSH từ ngoài nhà, chạy `tools/windows/setup-ssh.ps1` (xem chi tiết tại [ssh-windows.md](file:///e:/APP/Drive/docs/ssh-windows.md)), sau đó gõ `ssh nas-ts`.

### 3.2 Trên Android (4G / Wi-Fi ngoài nhà)

1. Cài ứng dụng **Tailscale** từ Google Play và đăng nhập cùng tài khoản.
2. Cài ứng dụng **ntfy** (F-Droid hoặc Google Play) để nhận thông báo đẩy miễn phí không cần Google Firebase:
   - Mở RustDrive Web bằng admin → vào mục **Hệ thống / Kết nối** để lấy tên topic `ntfy` bí mật (hoặc xem trong `/etc/rustdrive/rustdrive.toml`).
   - Trong app **ntfy**, bấm `+` → nhập đúng tên topic đó (ví dụ `rustdrive-9f3a...`) và server (`https://ntfy.sh` hoặc server tự host).
   - Hoặc bấm nút mở deeplink `ntfy` ngay trong màn hình **Server** của app RustDrive Android.
3. Ghép app **RustDrive Android**:
   - Lần đầu ở nhà (cùng Wi-Fi LAN), mở Web admin → **Kết nối** → bấm **Hiện mã QR ghép điện thoại** và quét trên app Android.
   - App tự lưu danh sách địa chỉ `LAN`, `Tailscale` và `Quick Tunnel`.

---

## 4. Quy trình sử dụng hằng ngày ngoài đường (4G)

1. **Khi Tailscale đang bật**: App Android và trình duyệt tự động ưu tiên kết nối qua `https://nas.<tailnet>.ts.net` (tốc độ P2P cao nhất, tua video ExoPlayer/Range mượt, upload không giới hạn chunk).
2. **Khi mất điện hoặc server reboot khiến Quick Tunnel đổi URL**:
   - Trong vòng **< 30 giây** sau khi `cloudflared-quick.service` lên lại, server ghi URL mới vào `/run/rustdrive/tunnel/quick-tunnel-url` và gửi thông báo đẩy qua `ntfy` kèm link `https://xxxx.trycloudflare.com`.
   - Khi đang dùng VPN khác (khiến Tailscale trên Android tạm tắt) hoặc cần gửi link chia sẻ cho bạn bè không có Tailscale, chỉ cần mở thông báo `ntfy` trên điện thoại để app RustDrive cập nhật URL Quick Tunnel mới nhất và tiếp tục làm việc bình thường.
3. **Upload file 2–3 GB qua Quick Tunnel**:
   - Vì Cloudflare miễn phí chặn request đơn lẻ > 100 MB, cả Web và App Android đều chia nhỏ upload qua giao thức **tus 1.0** với mỗi chunk `≤ 50 MB`. Nếu rớt sóng 4G giữa chừng, quá trình upload tự resume từ offset đã lưu trên SSD `tmp/`.

---

## 5. Kiểm tra & xử lý sự cố nhanh

```bash
# Kiểm tra URL Quick Tunnel hiện tại
sudo cat /run/rustdrive/tunnel/quick-tunnel-url

# Xem log cloudflared khi không sinh được URL
sudo journalctl -u cloudflared-quick.service -n 50 --no-pager

# Thử restart Quick Tunnel và kiểm tra ntfy có nhận URL mới trong < 30s không
sudo systemctl restart cloudflared-quick.service

# Kiểm tra kết nối Tailscale và chứng chỉ HTTPS
tailscale ping nas
tailscale serve status
```

- **App Android báo không vào được bằng Tailscale khi đang bật app VPN chặn quảng cáo/1.1.1.1**: Android chỉ cho phép 1 VPN chạy đồng thời. Tạm tắt VPN kia hoặc chuyển sang dùng link Quick Tunnel mới nhất từ `ntfy`.
- **Quá 30 giây sau khi restart vẫn chưa thấy file `/run/rustdrive/tunnel/quick-tunnel-url`**: Kiểm tra mạng Internet ra ngoài (DNS / outbound UDP/TCP port 7844 của Cloudflare) bằng `journalctl -u cloudflared-quick.service`.
