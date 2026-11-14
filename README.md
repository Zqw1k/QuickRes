# QuickRes

**Đổi độ phân giải màn hình bằng phím tắt toàn cục — viết bằng Rust, có giao diện và icon khay hệ thống.**

[Tiếng Việt](#tiếng-việt) · [English](#english)

![Giao diện QuickRes](docs/screenshot.png)

---

## Tiếng Việt

QuickRes là một tiện ích nhỏ chạy dưới khay hệ thống (system tray) của Windows. Mỗi độ phân giải
bạn hay dùng được lưu thành một *preset* kèm phím tắt riêng, bấm phím là màn hình đổi ngay — không
cần mở Settings của Windows.

Bản này là viết lại hoàn toàn bằng Rust của [bản PowerShell cũ](legacy/): cùng tính năng, nhưng có
giao diện thật, không cần `nircmd.exe`, và mọi thao tác đổi độ phân giải đều gọi thẳng Win32 API.

### Tính năng

- Đổi độ phân giải tức thì bằng phím tắt toàn cục (mặc định `Ctrl+Alt+A`, `Ctrl+Alt+S`).
- Danh sách preset tự do: thêm, sửa tên, xoá, chọn từ đúng những độ phân giải mà màn hình hỗ trợ.
- Menu chuột phải trên icon khay: đổi nhanh độ phân giải, bật/tắt màn hình, mở app, thoát.
- Bật/tắt một màn hình Plug and Play (ví dụ màn hình tích hợp của laptop) — tự xin quyền quản trị.
- Tự khởi động cùng Windows, tự thu nhỏ khi khởi động, giao diện sáng/tối.
- Chỉ chạy một bản duy nhất: mở lần thứ hai sẽ hiện lại cửa sổ đang chạy.
- Cấu hình lưu trong `%APPDATA%\QuickRes\settings.json`, tự nhập preset từ bản PowerShell cũ.

### Cài đặt

Cách 1 — tải bản build sẵn:

1. Vào tab **Actions**, mở lần chạy mới nhất, tải artifact `quickres-windows-x64`.
2. Giải nén và chạy `quickres.exe` (bản portable, không cần cài đặt).

Cách 2 — tự build (cần [Rust](https://rustup.rs)):

```powershell
git clone https://github.com/your-username/quickres.git
cd quickres
cargo build --release
# file chạy: target\release\quickres.exe
```

Khi build, `build.rs` sẽ nhúng icon và thông tin phiên bản vào file exe. Nếu máy không có
`rc.exe` (MSVC) hoặc `windres` (GNU), bước này chỉ in cảnh báo và bỏ qua — app vẫn chạy bình thường.

### Sử dụng

| Thao tác | Kết quả |
| --- | --- |
| `Ctrl+Alt+A` | Chuyển sang preset đầu tiên (mặc định 1920 x 1080) |
| `Ctrl+Alt+S` | Chuyển sang preset thứ hai (mặc định 1440 x 1080) |
| Nhấn trái icon khay | Mở lại cửa sổ QuickRes |
| Nhấn phải icon khay | Menu chọn nhanh độ phân giải / bật tắt màn hình / thoát |
| Nút `Hide to tray` | Ẩn cửa sổ, app vẫn chạy và phím tắt vẫn hoạt động |
| Nút `X` trên cửa sổ | Cũng chỉ ẩn xuống khay — muốn thoát hẳn thì dùng `Exit` |

Trong cửa sổ chính:

- **Resolutions** — bảng preset. Cột `Status` màu xanh là phím tắt đã đăng ký thành công, màu vàng
  là tổ hợp đang bị chương trình khác chiếm.
- **+ Add current resolution** — tạo preset cho đúng độ phân giải đang dùng.
- **Apply** — áp dụng preset ngay bằng chuột.
- **Monitor device** — nhập tên thiết bị (mặc định `Integrated Monitor`), xem trạng thái và bật/tắt.
  Windows sẽ hiện hộp thoại UAC; từ chối UAC thì không có gì thay đổi.
- **Startup and appearance** — khởi động cùng Windows, khởi động thu nhỏ, giao diện tối.

### Cấu hình

File `%APPDATA%\QuickRes\settings.json` (bấm `Open folder` trong app để mở nhanh):

```json
{
  "version": 1,
  "presets": [
    {
      "id": 1,
      "name": "1920 x 1080 (Full HD)",
      "width": 1920,
      "height": 1080,
      "bits": 32,
      "modifier": "Ctrl+Alt",
      "key": "A"
    }
  ],
  "monitor_device": "Integrated Monitor",
  "start_with_windows": false,
  "start_minimized": true,
  "dark_mode": true
}
```

`modifier` nhận `None`, `Ctrl`, `Alt`, `Shift`, `Ctrl+Alt`, `Ctrl+Shift`, `Alt+Shift`,
`Ctrl+Alt+Shift`, `Win`, `Ctrl+Win`, `Alt+Win`. `key` nhận `None`, `A`–`Z`, `0`–`9`, `F1`–`F24`.
File bị sai định dạng sẽ được thay bằng cấu hình mặc định thay vì làm app không khởi động được.

### Dòng lệnh

```
quickres.exe [--minimized]
quickres.exe --set-monitor <enable|disable> [--device <tên>]
quickres.exe --help
quickres.exe --version
```

`--set-monitor` là lệnh nội bộ: app dùng nó để tự chạy lại với quyền quản trị, bạn hiếm khi cần
gọi tay.

### Cấu trúc repo

```
src/
  main.rs      điểm vào, phân tích tham số, chặn chạy trùng
  app.rs       trạng thái ứng dụng, phím tắt, tray, hành động
  ui.rs        giao diện egui
  config.rs    đọc/ghi settings.json, nhập cấu hình bản cũ
  display.rs   liệt kê và đổi độ phân giải (EnumDisplaySettingsW / ChangeDisplaySettingsExW)
  monitor.rs   bật/tắt thiết bị màn hình qua SetupAPI + cfgmgr32
  hotkey.rs    đăng ký phím tắt toàn cục
  tray.rs      icon khay và menu chuột phải
  autostart.rs khoá HKCU\...\Run
  win.rs       các hàm Win32 dùng chung (mutex, song song, hộp thoại, ghi file)
assets/        icon.ico nhúng vào exe và tray
docs/          ảnh chụp màn hình
legacy/        bản PowerShell/Node cũ, giữ lại để tham khảo
```

### Ghi chú kỹ thuật

- Đổi độ phân giải dùng `ChangeDisplaySettingsExW` với chế độ do driver báo cáo, ưu tiên giữ nguyên
  tần số quét hiện tại; thay đổi được ghi vào registry nên vẫn còn sau khi khởi động lại.
- Bật/tắt màn hình cần quyền quản trị, nên app khởi chạy lại chính nó bằng `runas` rồi tiến trình
  con gọi `CM_Enable_DevNode` / `CM_Disable_DevNode`.
- Chỉ một bản chạy nhờ named mutex `Local\QuickResTray`; bản thứ hai báo hiệu qua event
  `Local\QuickResShow` để cửa sổ đang chạy tự hiện lên.
- Giao diện dùng font mặc định của egui nên chỉ có ký tự ASCII; README này để tiếng Việt, còn app
  hiển thị tiếng Anh.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
| --- | --- |
| Phím tắt hiện màu vàng `in use` | Tổ hợp đang bị app khác chiếm — đổi sang phím khác trong bảng preset |
| `Monitor device` báo `Not found` | Nhập đúng tên trong Device Manager (mục Monitors) rồi bấm `Refresh` |
| Bấm bật/tắt màn hình mà không thấy gì xảy ra | Kiểm tra hộp thoại UAC; nếu đã đồng ý, xem `%TEMP%\QuickRes-helper.log` |
| Không thấy icon khay | Mở `Taskbar settings` → `Other system tray icons` và bật QuickRes |
| Mở app không thấy cửa sổ | Có thể đang bật "khởi động thu nhỏ" — nhấn trái icon khay, hoặc chạy lại `quickres.exe` |

Nếu màn hình bị đổi sang chế độ không mong muốn, chờ 15 giây hoặc vào `Settings → System → Display`
để chọn lại; preset chỉ là các chế độ mà driver báo là hỗ trợ.

---

## English

QuickRes is a small Windows tray utility that switches the display resolution with global hotkeys.
Every resolution you use is stored as a *preset* with its own shortcut, so `Ctrl+Alt+A` takes you to
1920 x 1080 without opening Windows Settings.

This repository is a full Rust rewrite of the [original PowerShell build](legacy/): same behaviour,
but with a real GUI, no bundled `nircmd.exe`, and direct Win32 calls.

### Features

- Instant resolution switching through global hotkeys (default `Ctrl+Alt+A`, `Ctrl+Alt+S`).
- Editable preset table: add, rename, delete, and pick only from modes the display really supports.
- Tray menu with quick switching, monitor toggling, "Open QuickRes" and "Exit".
- Enable/disable a Plug and Play monitor (for example an internal laptop panel); the app asks for
  administrator rights by relaunching itself with `runas`.
- Start with Windows, start minimised, light/dark theme.
- Single instance: launching it again brings the running window back instead of starting a second app.
- Settings in `%APPDATA%\QuickRes\settings.json`, with a one-time import of the old PowerShell file.

### Install

Download a build from the **Actions** tab (`quickres-windows-x64` artifact) and run `quickres.exe`, or
build it yourself:

```powershell
git clone https://github.com/your-username/quickres.git
cd quickres
cargo build --release   # target\release\quickres.exe
```

The crate builds with either toolchain: MSVC or `x86_64-pc-windows-gnu`.

### Usage

- Left-click the tray icon to show the window, right-click for the menu.
- `X` and `Hide to tray` only hide the window; use `Exit` (window or tray menu) to quit.
- `Apply` switches immediately, `+ Add current resolution` creates a preset from the active mode.
- The `Status` column shows the shortcut in green when Windows accepted the registration and in
  amber when another program already owns it.

### Command line

```
quickres.exe [--minimized]
quickres.exe --set-monitor <enable|disable> [--device <name>]
quickres.exe --help
quickres.exe --version
```

`--set-monitor` is internal: the GUI uses it to re-launch itself elevated.

### Layout

See the tree in the Vietnamese section above; the code is organised the same way:
`main.rs` (entry point), `app.rs` (state and actions), `ui.rs` (egui layout), `config.rs`
(settings), `display.rs` (modes), `monitor.rs` (device toggling), `hotkey.rs`, `tray.rs`,
`autostart.rs` and `win.rs` (shared Win32 helpers).

### Tests

```powershell
cargo test
```

The suites cover settings round-trips and repair, dotted legacy imports, shortcut parsing and the
autostart command line.

### License

MIT — see [LICENSE](LICENSE).
