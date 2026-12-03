# Hướng dẫn Thiết lập SSH trên Windows 10/11 & VS Code Remote-SSH

> **Mục tiêu**: Kết nối nhanh từ máy Windows tới RustDrive Ubuntu Server bằng khóa `ed25519` (không cần nhập mật khẩu) qua cả mạng LAN (`ssh nas`) lẫn ngoài nhà qua Tailscale (`ssh nas-ts`), tích hợp sẵn vào **Windows Terminal** và **VS Code Remote-SSH**.

---

## 1. Yêu cầu trước khi bắt đầu

- Máy Windows 10 (1809+) hoặc Windows 11.
- Đã cài Ubuntu Server trên laptop NAS và biết **tên user** (ví dụ `ubuntu`) cùng **địa chỉ IP LAN** (ví dụ `192.168.1.50`).
- (Tuỳ chọn ngoài nhà) Đã cài Tailscale trên server và Windows, biết tên MagicDNS (ví dụ `nas.tailnet.ts.net`).

---

## 2. Chạy script một chạm `setup-ssh.ps1`

Mở **PowerShell** (chạy quyền Administrator nếu máy chưa bật sẵn Windows OpenSSH Client) tại thư mục dự án:

```powershell
cd E:\APP\Drive\tools\windows
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
.\setup-ssh.ps1 -ServerUser ubuntu -LanHost 192.168.1.50 -TailscaleHost nas.tailnet.ts.net
```

> Bạn cũng có thể chạy `.\setup-ssh.ps1` không tham số để script hỏi tương tác từng mục.

Script sẽ tự động thực hiện 5 việc một cách an toàn (chạy lại nhiều lần không ghi đè mất host khác của bạn):
1. Kiểm tra/cài đặt **OpenSSH Client** của Windows.
2. Tạo cặp khóa `ed25519` tại `%USERPROFILE%\.ssh\id_ed25519_rustdrive` (nếu chưa có).
3. Đẩy khóa công khai (`.pub`) vào `~/.ssh/authorized_keys` trên Ubuntu Server.
4. Ghi khối cấu hình vào `%USERPROFILE%\.ssh\config`:
   - `Host nas` → kết nối nhanh qua LAN.
   - `Host nas-ts` → kết nối qua Tailscale khi ra ngoài.
   - `# Host nas-cf` → mẫu comment sẵn sàng cho Cloudflare Access SSH ở giai đoạn `v1.x`.
5. Thêm profile **"RustDrive NAS"** (`ssh.exe nas`) vào **Windows Terminal** (nếu đã cài).

### Kiểm tra kết nối ngay

```powershell
ssh nas
```

Khi đã ở ngoài nhà (bật Tailscale trên Windows):

```powershell
ssh nas-ts
```

> **Quan trọng**: Sau khi xác nhận `ssh nas` đăng nhập được bằng khóa mà không hỏi mật khẩu tài khoản Ubuntu, hãy chạy `sudo ./deploy/ssh/apply-ssh-hardening.sh` trên server để khóa đăng nhập bằng mật khẩu.

---

## 3. Thêm thủ công profile Windows Terminal (nếu cần)

Nếu bạn cài Windows Terminal sau khi chạy script, mở **Windows Terminal → Settings → Open JSON file** và dán nội dung từ tệp [wt-profile.json](file:///e:/APP/Drive/tools/windows/wt-profile.json) vào mảng `profiles.list`.

---

## 4. Kết nối bằng VS Code Remote-SSH

VS Code Remote-SSH dùng chung tệp `%USERPROFILE%\.ssh\config`, nên bạn không cần cấu hình lại khóa hay địa chỉ.

1. Mở **Visual Studio Code** trên Windows.
2. Cài extension **Remote - SSH** (ID: `ms-vscode-remote.remote-ssh` của Microsoft).
3. Bấm biểu tượng **`><`** màu xanh ở góc dưới bên trái (hoặc nhấn `Ctrl + Shift + P` → gõ `Remote-SSH: Connect to Host...`).
4. Chọn **`nas`** (nếu đang ở nhà) hoặc **`nas-ts`** (nếu đang ở quán cà phê qua Tailscale).
5. Khi VS Code hỏi hệ điều hành của máy chủ từ xa, chọn **`Linux`**.
6. Sau khi kết nối xong, bạn có thể mở trực tiếp thư mục cấu hình hoặc mã nguồn trên server (ví dụ `/etc/rustdrive` hoặc thư mục clone repo) và dùng Terminal tích hợp ngay trong VS Code.

> **Mẹo cho server 4 GB RAM**: Nếu chỉ sửa file config/log, hạn chế mở quá nhiều extension nặng chạy phía remote (`Remote - SSH`) để giữ RAM trống cho OS page cache.

---

## 5. Khắc phục sự cố thường gặp

- **Lỗi `Permission denied (publickey)`**:
  - Kiểm tra khóa công khai đã nằm trong `~/.ssh/authorized_keys` trên Ubuntu chưa và quyền phải là `chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys`.
  - Chạy `ssh -v nas` trên PowerShell để xem client có đang gửi đúng `~/.ssh/id_ed25519_rustdrive` hay không.
- **Lỗi `WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED`**:
  - Xảy ra nếu bạn cài lại Ubuntu Server nhưng giữ nguyên IP LAN. Xóa dòng cũ bằng:
    ```powershell
    ssh-keygen -R 192.168.1.50
    ```
- **Lỗi `Permissions for 'id_ed25519_rustdrive' are too open` trên Windows**:
  - Mở PowerShell và đặt lại quyền NTFS chỉ cho user hiện tại:
    ```powershell
    icacls "$env:USERPROFILE\.ssh\id_ed25519_rustdrive" /inheritance:r /grant:r "$($env:USERNAME):(R)"
    ```
