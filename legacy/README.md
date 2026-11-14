# QuickRes — bản cũ (PowerShell / Node)

Thư mục này giữ lại bản gốc của QuickRes trước khi viết lại bằng Rust. Mã nguồn vẫn chạy được trên
Windows và hữu ích khi cần đối chiếu hành vi, nhưng **bản Rust ở thư mục gốc là bản chính thức**.

## Thành phần

| File | Vai trò |
| --- | --- |
| `_tray_temp.ps1` | Toàn bộ ứng dụng: icon khay, menu, phím tắt toàn cục, đổi độ phân giải |
| `toggle-monitor.ps1` | Bật/tắt màn hình Plug and Play, chạy với quyền quản trị |
| `index.js` | Khởi chạy `_tray_temp.ps1` ẩn cửa sổ bằng Node |
| `_launcher.vbs` | Khởi chạy ẩn bằng Windows Script Host (không cần Node) |
| `run.bat` | Nhấp đúp để chạy qua `_launcher.vbs` |
| `settings.json` | Preset + phím tắt, dạng `"<rộng> <cao> <bit>"` |

Bản cũ cần `nircmd.exe` (NirSoft) đặt cạnh `_tray_temp.ps1`. File này không được đưa vào repo;
tải tại <https://www.nirsoft.net/utils/nircmd.html> rồi giải nén `nircmd.exe` vào thư mục này.
Icon dùng chung với bản mới: [`../assets/icon.ico`](../assets/icon.ico).

## Chạy bản cũ

```powershell
# cách 1: nhấp đúp run.bat
# cách 2: chạy trực tiếp
powershell -STA -ExecutionPolicy Bypass -NoProfile -WindowStyle Hidden -File .\_tray_temp.ps1
```

## Chuyển sang bản Rust

Bản Rust tự đọc `settings.json` cũ **một lần** khi `%APPDATA%\QuickRes\settings.json` chưa tồn tại,
nên bạn chỉ cần chép `settings.json` này cạnh `quickres.exe` (hoặc vào thư mục chứa exe) rồi chạy
lần đầu. Sau đó mọi thứ được quản lý trong giao diện mới.

## Vì sao viết lại

- Không còn phụ thuộc `nircmd.exe` (binary bên thứ ba) — đổi độ phân giải gọi thẳng
  `ChangeDisplaySettingsExW`.
- Không cần Node, không cần script ẩn cửa sổ.
- Giao diện thật thay vì menu tray dựng bằng WinForms.
- Cùng một file exe cho cả GUI và tiến trình con chạy với quyền quản trị.
