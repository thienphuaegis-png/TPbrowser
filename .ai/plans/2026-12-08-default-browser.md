# Đăng ký TPbrowser làm trình duyệt mặc định

## Phạm vi
- Thêm mục **Trình duyệt** trong Cài đặt với nút mở trang Ứng dụng mặc định của Windows.
- Khi anh bấm, đăng ký TPbrowser (HKCU, không cần quyền admin) làm ứng dụng hỗ trợ HTTP/HTTPS và HTML; không âm thầm đổi lựa chọn mặc định. Windows giữ quyền xác nhận cuối cùng.
- Đảm bảo URL do Windows truyền vào được mở trong TPbrowser: URL lúc khởi chạy mới và URL gửi đến instance đang chạy (dùng MCP local hiện có).
- Giới hạn URL mở từ association ở `http://` và `https://`; không mở protocol tùy ý.

## Kiểm chứng
- Contract test registry capability / UI / IPC / argument forwarding và unit test kiểm tra scheme URL.
- Chạy pytest tập trung + đầy đủ, cargo test, cargo build --release, checkpoint-integrity.
- Không tự thay đổi Windows association; chỉ mở trang Settings để người dùng chọn TPbrowser.
