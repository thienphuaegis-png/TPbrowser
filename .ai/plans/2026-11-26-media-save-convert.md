# Kế hoạch Lưu & Chuyển Đổi Ảnh / Video (`Media Save & Convert`)

**Ngày lập:** 2026-11-26  
**Trạng thái:** Đã hoàn tất (`cargo test` 72/72, `pytest` 74/74, `cargo build --release` 0 warnings).  
**Mockup trực quan:** `.ai/sketches/2026-11-26-media-save-convert-mockup.html`

---

## 1. Mục tiêu & Quyết định đã chốt qua `/brainstorming`
1. **Cách kích hoạt & Giao diện:** Submenu lồng ngay trong menu chuột phải Zen (`openZenWebContextMenu` ở `src/content_agent.js`) gồm `💾 Lưu ảnh thành... ▸` và `🎬 Lưu video thành... ▸`, sau khi chọn định dạng thì mở **Hộp thoại Save As Windows** (nhớ thư mục lưu gần nhất `last_media_save_dir`, mặc định `USERPROFILE\Downloads`).
2. **Định dạng Ảnh hỗ trợ:** `PNG (.png)`, `JPG (.jpg)` (chất lượng chỉnh được trong Settings, mặc định `90%`), `WebP (.webp)`, `ICO (.ico)` (icon Windows/Favicon đa kích thước hoặc qua FFmpeg), và `Giữ nguyên bản gốc`.
3. **Định dạng & Nguồn Video hỗ trợ:**
   - Định dạng: `MP4 (H.264)`, `WebM (VP9)`, `GIF động` (15fps palette tối ưu), `Tách âm thanh MP3`, `Tách âm thanh M4A`, và `Giữ nguyên bản gốc`.
   - Nguồn: Video trực tiếp (`<video src="https://...">` / `<source>`) tải qua `curl.exe` có kèm `Referer` & `User-Agent`; luồng HLS `.m3u8` (bắt từ URL / Performance resource entries) convert bằng `ffmpeg.exe`; luồng `blob:` / YouTube / TikTok / Facebook tự động định tuyến qua `yt-dlp.exe --ffmpeg-location ...`.
4. **Công cụ nền (Portable Ready):** Tự tìm `ffmpeg.exe` và `yt-dlp.exe` theo thứ tự: (1) Đường dẫn custom trong `config.json`, (2) `<exe_dir>\tools\`, (3) `PATH` hệ thống, (4) Đường dẫn cài sẵn phổ biến (`C:\Program Files\File Converter\ffmpeg.exe`, `C:\Program Files\VoiceStudio\ffmpeg.exe`). Trong Settings có nút `Chọn đường dẫn...` và nút **1-click tải bản Portable** (`yt-dlp.exe` từ GitHub Release chính thức / `ffmpeg` portable) vào `tools\`.

---

## 2. Bản đồ ánh xạ dữ liệu (Data Mapping)

| Trường / Thành phần | Nguồn / Cơ chế hiện có | Vị trí | Thiết kế bổ sung |
|---|---|---|---|
| **Bắt đối tượng Ảnh/Video** | `detectContextTargets(e)` hiện chỉ đọc `img.currentSrc/src` và `video` element | `src/content_agent.js:3733-3761` | Bổ sung `<picture>`, `<canvas>`, CSS `background-image: url(...)`, `<video>.currentSrc/src/<source>`, quét `.m3u8` từ `performance.getEntriesByType('resource')` và nhận diện trang `blob:` |
| **Menu chuột phải & Submenu** | `openZenWebContextMenu(e)` dùng `domEl()` thuần (chuẩn Trusted Types) | `src/content_agent.js:3763-3900` | Thêm submenu CSS/DOM thuần `.tp-wctx-subwrap` / `.tp-wctx-submenu` (tự đảo hướng trái/phải khi sát mép màn hình), không dùng `innerHTML` |
| **Chuyển đổi Ảnh nhanh** | `WebView2` giải mã sẵn WebP/AVIF/SVG/PNG/JPG + cookie đăng nhập; `src/screenshot.rs` có `GDI+` | `src/content_agent.js`, `src/screenshot.rs`, `src/media.rs` (mới) | **Path A (trong trang):** `fetch(..., {credentials:'include'})` / `<canvas>` → `toBlob('image/png'|'jpeg'|'webp', q)` gửi base64 về Rust. **Path B (Rust fallback):** Nếu CORS chặn hoặc chọn `ICO`/`Original`, tải bằng `curl.exe` kèm `Referer`, dùng `ffmpeg.exe` / `GDI+` tạo `.ico`/`.png`/`.jpg`/`.webp` |
| **Hộp thoại Save As Windows** | `src/extensions.rs` dùng `powershell.exe -STA` `OpenFileDialog`/`FolderBrowserDialog` | `src/media.rs` (mới) | Thêm `pick_media_save_dialog(default_name, target_ext, initial_dir, kind)` chạy trên `std::thread::spawn` để mở `SaveFileDialog` (Filter đầy đủ các định dạng để đổi tiếp nếu muốn) |
| **Chuyển đổi Video & Tool Discovery** | Đã có `C:\Program Files\File Converter\ffmpeg.exe` trên máy; chưa có `yt-dlp.exe` | `src/media.rs` (mới) | `discover_media_tools()`, `install_portable_ytdlp()` / `install_portable_ffmpeg()`, thực thi chuyển đổi trên thread nền, truyền tiến độ về `self.downloads` |
| **Cấu hình lưu trữ** | `config.json` serialize/deserialize ở `TpBrowserApp` | `src/main.rs` | Thêm `media_jpg_quality: u8` (90), `media_last_save_dir: String`, `media_ffmpeg_path: String`, `media_ytdlp_path: String` |
| **Cài đặt UI** | `pane_privacy` hoặc `pane_tabs` | `src/settings_modal.html` | Thêm nhóm **Lưu & Chuyển Đổi Ảnh / Video**: slider/segmented chất lượng JPG/WebP, trạng thái FFmpeg & yt-dlp, nút Chọn file `.exe` & 1-click Cài Portable |
| **Trạng thái tải xuống** | `self.downloads: Vec<DownloadEntry>` + `AppCmd::DownloadStarted/Completed` | `src/main.rs`, `src/titlebar.html` | Gắn job convert vào `self.downloads` (hiển thị tên file đích, trạng thái `Đang chuyển đổi...` → `Hoàn tất`, bấm mở file / mở thư mục) |

---

## 3. Ma trận tác động sự kiện 5 chiều (Event Impact Matrix)

| Hành động | 1. Trigger (UI/IPC) | 2. Trạng thái xử lý | 3. Dữ liệu / File & Bảo mật | 4. Danh sách Downloads & UI | 5. Hoàn tác / Lỗi / Ngoại lệ |
|---|---|---|---|---|---|
| **Chọn `Lưu ảnh thành...` → Định dạng** | Click submenu item trên `content_agent.js` → cố gắng decode/convert trên canvas (nếu PNG/JPG/WebP) rồi `sendRust({ cmd: "save_media_as", ... })` | Rust nhận `AppCmd::SaveMediaAs`, mở `SaveFileDialog` trên background thread | Kiểm tra path hợp lệ, không ghi file nếu user bấm Cancel; cập nhật `media_last_save_dir` trong `config.json` | Thêm entry `"downloading"` vào `self.downloads` với URI nguồn + path đích → `sync_all_ui()` | Nếu CORS chặn canvas → Rust tự tải qua `curl.exe` + convert bằng `ffmpeg.exe`/`GDI+`. Nếu fail → đánh dấu `"failed"` & toast lỗi tiếng Việt |
| **Chọn `Lưu video thành...` → Định dạng** | Click submenu item trên `content_agent.js` → `sendRust({ cmd: "save_media_as", kind: "video", ... })` | Rust mở `SaveFileDialog` → kiểm tra nguồn (`http` vs `blob:`/`m3u8`) → spawn thread chạy `curl`+`ffmpeg` hoặc `yt-dlp` | File tạm đặt trong `%TEMP%\tpbrowser_media_<ts>`, luôn dọn file tạm sau khi convert xong hoặc khi lỗi | Entry `"downloading"` hiện trong Popover Tải xuống → chuyển `"complete"` khi xong & toast thông báo | Nếu nguồn là `blob:`/YouTube/TikTok mà chưa có `yt-dlp.exe` → mở Settings tới mục Công cụ Media + hiện toast hướng dẫn bấm 1-click cài `yt-dlp` |
| **Cài 1-click `yt-dlp` / `ffmpeg` Portable** | Click nút trong `settings_modal.html` (`install_media_tool`) | Chạy `curl.exe` tải về `<exe_dir>\tools\` trên background thread | Lưu vào `tools\` cạnh `TPbrowser.exe` (không sửa `user_data` private); verify file > 1MB | Cập nhật `media_ytdlp_path` / `media_ffmpeg_path` và `sync_settings_modal()` | Nếu mạng lỗi → xóa file `.tmp` dở, báo lỗi rõ ràng trên UI Settings |

---

## 4. Guardrails tuân thủ kiến trúc dự án
- **`src/main.rs`**: Mọi `AppCmd` mới đặt ở **cuối enum** (sau `CopyActiveHost`) và `match` ở **cuối `execute()`**; IPC mới đặt ở **cuối `handle_ipc()`** (không chen vào vùng `tab_meta..channel_unread` hay `ToggleTabPinned..OpenCommandBar`).
- **`src/content_agent.js`**: Tuyệt đối không dùng `.innerHTML`, `.outerHTML`, `insertAdjacentHTML` (tuân thủ CSP Trusted Types trên YouTube/Google). Submenu dùng 100% `domEl()` / `document.createElement`.
- **Bảo mật đường dẫn & URL**: Chỉ chấp nhận URL `http://`, `https://`, `data:image/`, hoặc trang web hợp lệ cho `yt-dlp`; chặn `file://`, `javascript:`, command injection khi truyền tham số vào `Command::new("ffmpeg" / "yt-dlp")` (truyền từng `arg()` tách biệt, không qua `cmd /c`).
- **Không đóng băng Event Loop**: Cả `SaveFileDialog`, `curl.exe`, `ffmpeg.exe`, và `yt-dlp.exe` đều chạy trong `std::thread::spawn`, gửi kết quả về main thread qua `proxy.send_event(...)`.

---

## 5. Phạm vi file dự kiến chỉnh sửa & Kiểm chứng
1. `src/media.rs` *(mới)* — Tool discovery (`ffmpeg`/`yt-dlp`), `SaveFileDialog`, converter Ảnh (`ICO`/`BMP`/`PNG`/`JPG`/`WebP`) & Video (`MP4`/`WebM`/`GIF`/`MP3`/`M4A`), 1-click portable downloader, unit tests.
2. `src/content_agent.js` — Nâng cấp `detectContextTargets` (hỗ trợ `<picture>`, `<canvas>`, CSS background, `<video>`, `.m3u8`), submenu `Lưu ảnh thành... ▸` & `Lưu video thành... ▸`, helper convert `<canvas>` in-page.
3. `src/main.rs` — Thêm module `mod media;`, `AppCmd` mới ở cuối enum, `config.json` keys mới, handler chạy nền & sync `self.downloads`.
4. `src/settings_modal.html` — Nhóm **Lưu & Chuyển Đổi Ảnh / Video** (chất lượng JPG/WebP, trạng thái & nút chọn/cài portable `ffmpeg` / `yt-dlp`).
5. `tests/test_browser_core_features.py` (hoặc file test contract mới `tests/test_media_save_convert.py`) — Kiểm tra Trusted Types safety, IPC/AppCmd contract, tool discovery & safe arg handling.
6. Cập nhật `.ai/STATE.md`, `.ai/MAP.html`, chạy `cargo test`, `pytest`, `cargo build --release`, và `python scripts/generate_checkpoint.py`.
