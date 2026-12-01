# Plan: Skill Tự Động Đăng Bài Facebook Từ Google Sheet (Không Cần AI)

**Ngày:** 2026-11-29  
**Trạng thái:** HOÀN THÀNH (`v0.9.81`)

## 1. Mục tiêu
Cho phép bất kỳ người dùng nào tạo 1 Google Sheet (bật chia sẻ *"Bất kỳ ai có đường liên kết đều xem được"*), dán link vào **TPbrowser** để xem danh sách bài viết và tự động đăng lên Facebook (kèm **Ảnh**, **Video**, **Đăng ngay** hoặc **Lên lịch theo ngày giờ**) **hoàn toàn không cần AI / API Key**, gọi nhanh được từ cả **Sổ tay Skill (`AI Cowork -> Skills`)** lẫn **Command Bar (`Ctrl+K`)**.

---

## 2. Bản đồ ánh xạ dữ liệu (Data Mapping)

| Cột Google Sheet / Trường | Kiểu & Định dạng hỗ trợ | Ánh xạ trong TPbrowser | File / Vị trí |
|---|---|---|---|
| `Số thứ tự` (`stt`) | Số / mã dòng (vd `1`, `2`) | Khóa định danh dòng để theo dõi đã đăng cục bộ (`sheet_id + stt`) | `src/main.rs` (`fb_sheet_history.json`) |
| `Thời gian tạo` | Chuỗi ngày giờ bất kỳ | Hiển thị tham khảo trong bảng hàng đợi | `src/tab_shell.html` / `src/ai_panel.html` |
| `Text` | Nội dung bài viết | Dán chuẩn 1 lần vào Lexical textbox (`ClipboardEvent('paste')` sau khi dọn sạch nháp) | `src/content_agent.js` |
| `Ảnh` | URL trực tiếp (`https://...`), link Google Drive (`/file/d/...`), hoặc đường dẫn file trên máy (`D:\...\a.jpg`) — hỗ trợ nhiều ảnh phân cách dấu `,` hoặc xuống dòng | Rust tải URL/Drive về `user_data/tmp_media/` hoặc đọc file local → chuyển Base64 → `DataTransfer` vào `input[type="file"]` | `src/media.rs`, `src/main.rs`, `src/content_agent.js` |
| `Video` | URL trực tiếp, link Google Drive, hoặc đường dẫn file `.mp4/.mov/...` trên máy | Đọc/tải file tạm → `DataTransfer` vào `input[type="file"]` (hỗ trợ cả chế độ chunked nếu file lớn) | `src/media.rs`, `src/main.rs`, `src/content_agent.js` |
| `Thời gian đăng` | `Đăng ngay` / trống → đăng ngay; hoặc `DD/MM/YYYY HH:MM` / `YYYY-MM-DD HH:MM` → đặt lịch | Nếu có ngày giờ hợp lệ (trong tương lai): bấm `Lên lịch`, chọn `SCHEDULE_FOR_LATER`, điền ngày + giờ vào 2 combobox, bấm `Xong` → `Đăng` | `src/content_agent.js` |
| `Trạng thái` | Trên Sheet (`Chờ đăng` / trống / `Đã đăng` / `Đã lên lịch`) + cục bộ TPbrowser | Tự lọc bỏ qua dòng đã xong; cập nhật nhật ký cục bộ ngay khi đăng/lên lịch xong (+ tùy chọn gọi Google Apps Script Web App nếu user dán URL ghi ngược) | `src/main.rs`, `src/tab_shell.html` |

---

## 3. Ma trận tác động sự kiện (Event Impact)
1. **Trigger**: Anh bấm `▶ Chạy Skill` ở mục `"Đăng bài viết lên Facebook"` trong **Sổ tay Skill** (`ai_panel.html`) HOẶC gõ `Đăng bài Facebook` / `>Skill` trong **Command Bar (`Ctrl+K`)** (`tab_shell.html`).
2. **Mở bảng điều khiển Google Sheet (`#fb_sheet_modal` trong `tab_shell.html`)**:
   - Ô dán link Google Sheet (tự nhớ link gần nhất trong `config.json` / `skills.json`) + nút **📥 Nạp bảng**.
   - Tùy chọn **Chế độ mặc định** (`Công khai` / `Bạn bè` / `Chỉ mình tôi`) + **Chế độ chạy** (`Chạy từng dòng chọn` hoặc `Chạy tất cả dòng Chờ đăng`, giãn cách an toàn).
   - Bảng xem trước các dòng từ Google Sheet (hiện `STT`, `Thời gian tạo`, `Text`, `Ảnh/Video`, `Thời gian đăng`, `Trạng thái`, nút `▶ Đăng dòng này`).
   - (Tùy chọn) Ô dán link **Google Apps Script Web App** để tự cập nhật cột `Trạng thái` trên Sheet thật.
3. **Thực thi trên Tab Facebook (`src/main.rs` + `src/content_agent.js`)**:
   - Tìm tab `facebook.com` đang mở (hoặc mở tab mới tới `https://www.facebook.com/`), chờ trang sẵn sàng.
   - Mở hộp thoại `Tạo bài viết` (`wait_for` dialog).
   - Dán `Text` (1 lần, không nhân đôi).
   - Tải & gắn `Ảnh` / `Video` vào `input[type="file"]` (chờ preview ảnh/video tải xong).
   - Kiểm tra & đặt đối tượng (`Công khai` / `Bạn bè` / `Chỉ mình tôi`).
   - Nếu `Thời gian đăng` có ngày giờ → bật `Lên lịch` (`SCHEDULE_FOR_LATER`), điền ngày/giờ, bấm `Xong`.
   - Bấm `Đăng` và chờ hộp thoại đóng → ghi nhận trạng thái `Đã đăng` / `Đã lên lịch`.

---

## 4. Các file dự kiến sửa
- `skills/skills.json` — cập nhật Skill `"Đăng bài viết lên Facebook"` gắn loại `fb_sheet_poster` (chạy 0 cần AI).
- `src/media.rs` — helper tải ảnh/video từ URL / Google Drive link / đường dẫn local an toàn sang bytes/Base64.
- `src/main.rs` — parser CSV Google Sheet thuần Rust (hỗ trợ ô xuống dòng, dấu phẩy trong ngoặc kép), lưu/đồng bộ link Sheet & lịch sử dòng đã đăng, AppCmd `FetchFbSheetCsv`, `RunFbSheetPost`, đồng bộ `skills` xuống `tab_shell.html`.
- `src/content_agent.js` — hàm `window.__tpRunFbPostAutomation(payload)` chạy tuần tự `wait_for`, dọn/dán Lexical, upload file `DataTransfer`, chọn quyền riêng tư, đặt lịch `Lên lịch`, bấm `Đăng`, báo tiến độ về Rust.
- `src/tab_shell.html` — tích hợp Skill vào `Ctrl+K` Command Bar + modal **Đăng bài Facebook từ Google Sheet** (phong cách AURELIA).
- `src/ai_panel.html` — bấm `▶ Chạy Skill` mở thẳng modal Google Sheet Poster thay vì đòi AI.
- `.ai/STATE.md` & `.ai/MAP.html` + `tests/` — thêm unit/contract test và cập nhật checkpoint.
