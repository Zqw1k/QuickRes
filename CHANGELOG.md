# Changelog

Mọi thay đổi đáng chú ý của QuickRes được ghi ở đây. Định dạng theo
[Keep a Changelog](https://keepachangelog.com/vi/1.1.0/), phiên bản theo
[Semantic Versioning](https://semver.org/lang/vi/).

## [1.0.0] - 2026-11-15

### Thêm mới

- Viết lại toàn bộ bằng Rust: một file `quickres.exe` duy nhất, không cần Node, PowerShell hay
  `nircmd.exe`.
- Giao diện egui: bảng preset, chọn độ phân giải từ danh sách mà driver báo là hỗ trợ, đổi tên, xoá,
  thêm preset cho độ phân giải đang dùng.
- Phím tắt toàn cục cấu hình được (`Ctrl`/`Alt`/`Shift`/`Win` + `A`–`Z`, `0`–`9`, `F1`–`F24`), có
  báo cáo tổ hợp bị chương trình khác chiếm.
- Icon khay với menu: đổi nhanh độ phân giải, bật/tắt màn hình, mở app, bật/tắt tự khởi động, thoát.
- Bật/tắt màn hình Plug and Play qua SetupAPI + cfgmgr32; app tự chạy lại với quyền quản trị (UAC).
- Chỉ một bản chạy (named mutex), lần mở thứ hai sẽ đánh thức cửa sổ đang chạy.
- Cấu hình trong `%APPDATA%\QuickRes\settings.json`, ghi nguyên tử, tự sửa giá trị sai và tự nhập
  preset từ bản PowerShell cũ.
- Tự khởi động cùng Windows qua `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Giao diện sáng/tối, khởi động thu nhỏ, nút ẩn xuống khay.
- Ghi chú lỗi của tiến trình con quyền quản trị vào `%TEMP%\QuickRes-helper.log`.
- GitHub Actions: build, clippy, test và đóng gói artifact trên `windows-latest`.

### Thay đổi

- Đổi độ phân giải ưu tiên giữ tần số quét hiện tại thay vì luôn chọn tần số cao nhất.
- Bản PowerShell cũ được chuyển vào thư mục [`legacy/`](legacy/) để tham khảo.

### Sửa lỗi

- Không còn tình trạng hai bản chạy tranh nhau icon khay như bản script.
- Cửa sổ hiện lại đầy đủ nội dung khi mở app lần thứ hai (trước đây dùng `ShowWindow` trực tiếp).

## [0.x] - bản PowerShell

- Ứng dụng tray viết bằng PowerShell + WinForms, đổi độ phân giải qua `nircmd.exe`, phím tắt đăng ký
  bằng `RegisterHotKey`, preset lưu trong `settings.json` cạnh script.
