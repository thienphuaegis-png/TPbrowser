# Plan: Screenshot `CapturePreview` (UI + Win32 Clipboard + MCP `tp_screenshot`)

**Ngày lập:** 2026-11-26  
**Dự án:** `D:\Projects_Hermes\TPbrowser`  
**Trạng thái:** ĐÃ TRIỂN KHAI & KIỂM THỬ

---

## 1. Bản đồ ánh xạ dữ liệu (Data Mapping)

| Trường / Thành phần | Nguồn dữ liệu / API thật | File & Vị trí hiện tại | Ghi chú triển khai |
|---|---|---|---|
| **WebView2 Capture API** | `ICoreWebView2::CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG/JPEG, stream, handler)` + `CapturePreviewCompletedHandler` | `webview2-com 0.39.1` (`bindings.rs:173-177, 1376`, `callback.rs:302`) | Đã có sẵn trong crate `webview2-com`, không cần thêm dependency Cargo |
| **COM Memory Stream (`IStream`)** | `SHCreateMemStream` (`shlwapi.dll`) hoặc `CreateStreamOnHGlobal` (`ole32.dll`) + `IStream::Read` / `Seek` | *(Chưa khai báo FFI)* → thêm vào khối Win32 FFI trong `src/main.rs:200-310` | Đọc trọn gói byte PNG/JPEG từ bộ nhớ mà không cần ghi file tạm trung gian |
| **Win32 Clipboard Ảnh** | `OpenClipboard`, `EmptyClipboard`, `SetClipboardData`, `CloseClipboard`, `GlobalAlloc` | `src/main.rs:235-238, 296, 5390-5414` | Hiện chỉ có `copy_text_to_clipboard` (`CF_UNICODETEXT`); mở rộng thêm helper copy ảnh PNG/DIB (`RegisterClipboardFormatW("PNG")` / `CF_DIB` qua WIC hoặc GDI+) để dán trực tiếp vào Zalo, Messenger, Docs |
| **Thư mục lưu ảnh mặc định** | `downloads_dir()` (`%USERPROFILE%\Downloads`) | `src/main.rs:5365-5370` | Tạo sub-folder `TPbrowser Screenshots` (hoặc `Pictures\TPbrowser`), đặt tên file an toàn `TPbrowser-YYYYMMDD-HHMMSS.png` |
| **Custom Shortcut** | `CUSTOM_SHORTCUT_DEFAULTS`, `CustomShortcutCommand` | `src/main.rs:2350-2362`, `src/settings_modal.html:1842-1869` | Bổ sung mục `"screenshot"` (mặc định `Ctrl+Shift+S`, không đụng `Ctrl+S` của web hay `Alt+S` thu gọn Sidebar) |
| **Nút Titlebar** | `.tb-right-tools` cạnh nút `print_active`, `reader_mode`, `open_devtools` | `src/titlebar.html:1026-1035` | Gắn icon máy ảnh gọn + tooltip phím tắt |
| **Menu chuột phải Web** | `openZenWebContextMenu()` (`addBtn` thuần DOM API) | `src/content_agent.js:2797-2920` | Thêm mục `"Chụp ảnh trang"` an toàn Trusted Types (zero `innerHTML`) |
| **Command Bar (`Ctrl+K`)** | `renderCommandBar()` / `activateCommandBar()` | `src/tab_shell.html:2645-2732`, `src/titlebar.html:1790-1865` | Thêm lệnh `"Chụp ảnh màn hình"` trong danh sách `cs` |
| **MCP Tool `tp_screenshot`** | `tool_def(...)`, `resolve_mcp_webview()`, `handle_mcp_msg()` | `src/mcp_server.rs:573-700`, `src/main.rs:13280-13332, 13427-13570` | Hỗ trợ `target` (`active`, `zalo`, `fb`, `titlebar`, `tab_shell`, `tab_id`), `format` (`png`/`jpeg`), `save_path`, trả về `path` + `width`/`height` + `base64` (tùy chọn) |
| **Thông báo & Lịch sử tải/chụp** | `window.__tpShowToast(...)` + `OpenDownloadFolder` | `src/main.rs:2244-2245, 11933-11935` | Tái sử dụng toast trong trang và helper mở thư mục Explorer hiện có |

---

## 2. Ma trận tác động sự kiện 5 chiều (Event Impact Matrix)

| Hành động | 1. Trigger (UI / IPC / MCP) | 2. Trạng thái đối tượng (`State`) | 3. Filesystem / Clipboard / COM | 4. Đồng bộ UI & Các Tab khác | 5. Hoàn tác / Xử lý lỗi (`Reversal & Edge cases`) |
|---|---|---|---|---|---|
| **Chụp Viewport (Nút / Phím tắt / Command Bar)** | `AppCmd::CaptureScreenshot { mode, target }` gửi từ Titlebar, Web Context Menu, Command Bar, hoặc Shortcut | Không đổi tab active hay navigation state; lấy `ICoreWebView2` của `tabs[active_idx]` (hoặc target được chỉ định) | Gọi `CapturePreview(PNG)` bất đồng bộ qua `CapturePreviewCompletedHandler` → đọc byte PNG từ `IStream` → ghi file PNG và/hoặc đẩy ảnh vào Win32 Clipboard | Hiện toast trên tab active (kèm tên file nếu lưu); giữ nguyên focus trang web | Tab chưa sẵn sàng (`with_webview` fail hoặc `HRESULT` lỗi) → báo toast lỗi nhẹ, không treo Event Loop, giải phóng `IStream`/`HGLOBAL` sạch sẽ |
| **Chụp vùng chọn (Area Select)** *(nếu chọn)* | `start_area_screenshot` → `content_agent.js` bật lớp phủ kéo chọn vùng (thuần DOM API) | Lưu tọa độ `(x, y, w, h)` theo CSS px × `window.devicePixelRatio`; bấm `Esc` hủy ngay | Ẩn lớp phủ DOM trước khi gọi `CapturePreview` để ảnh không dính viền overlay → crop đúng vùng PNG → lưu/copy | Xóa lớp phủ DOM sau khi chụp; trả focus về trang | Người dùng bấm `Esc` hoặc kéo vùng `< 4x4px` → hủy sạch, không lưu file rác |
| **MCP `tp_screenshot`** | Client AI gọi JSON-RPC `tools/call` tên `tp_screenshot` → `McpBridgeMsg::ToolCall` | `resolve_mcp_webview(target)` (hỗ trợ cả `active`, `zalo`, `fb`, `titlebar`, `tab_shell`, `tab_id`) | `CapturePreview` ghi ra `save_path` (nếu có, validate an toàn không path traversal) và/hoặc encode base64 trả về qua `mpsc::Sender` | Không làm mất focus người dùng, không mở popup | Timeout hoặc WebView unavailable → trả JSON-RPC error rõ ràng qua `reply.send(Err(...))` |

---

## 3. Đáp án đã chốt

| # | Câu hỏi | Đáp án đã chốt |
|---|---|---|
| 1 | Phạm vi chế độ chụp trên UI người dùng | **(a)** Chụp Viewport tức thì + Chụp vùng chọn (kéo chọn khung trên trang, tự ẩn overlay rồi crop) + MCP `tp_screenshot`. |
| 2 | Hành động mặc định khi bấm nút Chụp / `Ctrl+Shift+S` | **(a)** Vừa Copy ảnh vào Clipboard VỪA lưu file PNG vào `Pictures\TPbrowser Screenshots` kèm toast. |

---

## 4. Ràng buộc kỹ thuật & Bảo toàn kiến trúc
- `src/main.rs`: Mọi `AppCmd` mới đặt **cuối enum** và **cuối `execute()`**; không chen vào khoảng giữa của `handle_ipc()`.
- `src/content_agent.js`: Tuyệt đối không dùng `.innerHTML` / `.outerHTML` / `insertAdjacentHTML` (tuân thủ Trusted Types).
- `src/settings_modal.html`: Không dùng `<input type="checkbox">`, dùng widget `.pill-switch` nếu thêm tùy chọn.
- Giữ nguyên MCP auth token & toàn bộ test hiện có (`tests/` + `cargo test`).
