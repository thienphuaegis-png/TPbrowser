# STATE.md — TPbrowser (`D:\Projects_Hermes\TPbrowser`)

**Checkpoint:** `v0.9.58-2026-11-26-extension-popup-pin-and-fit` (2026-11-26)
**Dự án:** `TPbrowser` — Trình duyệt cá nhân Rust (`tao` + `wry` / WebView2), giao diện **AURELIA**.

## 1. Phiên Hiện Tại (2026-11-26)
- **Tối ưu Popup Extension + Công tắc Ghim (`v0.9.58`)**:
  - **Tự khớp kích thước & neo theo vị trí bấm ([extensions.rs](file:///D:/Projects_Hermes/TPbrowser/src/extensions.rs), [layout.rs](file:///D:/Projects_Hermes/TPbrowser/src/layout.rs))**: `detect_popup_dimensions()` đọc CSS `--popup-width` / `--popup-height` từ `popup.html` (Proton Pass tự mở **`600×430`**, uBlock giữ gọn **`384×500`**); ở Tab Dọc (`VerticalLeft`) neo góc **dưới trái** sát Sidebar (`sidebar_w + 12`), ở Tab Ngang neo góc trên phải.
  - **Công tắc `📌 Ghim` & Đổi cỡ `↔` ([glance_header.html](file:///D:/Projects_Hermes/TPbrowser/src/glance_header.html), [main.rs](file:///D:/Projects_Hermes/TPbrowser/src/main.rs))**: Bật `📌 Ghim` (`ToggleGlancePin`) sẽ ẩn `glance_backdrop_shell` để click gõ trực tiếp vào form web bên dưới mà không tắt popup; `Esc` vẫn đóng khi cần. Nút `↔` (`ToggleGlancePopupSize`) đổi qua lại giữa kích thước Rộng/Gọn.
  - **Header gọn cho Extension Popup**: Ẩn Back/Forward/Split và dòng `ESC để đóng` khi `is_popup = true`, giữ `[📌 Ghim] [↔] [↻] [Copy] [Mở Tab] [✕]`.
  - **Single-Instance `/wake` & Store Pill Sync (`v0.9.57+`)**: Sửa format HTTP `\r\n`, `AllowSetForegroundWindow`, topmost pulse trong `wake_and_show_window()`, và đẩy `window.__tpInstalledExtensions` qua `UpdateTabMeta`.
- **Kiểm chứng (`v0.9.58`)**:
  - `cargo test -- --skip mcp_server::tests` -> **67/67** pass.
  - `pytest -q tests/` -> **70/70** pass.
  - `cargo build --release` -> **0 warnings**, binary [TPbrowser.exe](file:///D:/Projects_Hermes/TPbrowser/TPbrowser.exe) SHA256 `C574794D0BB34AE109A1CBF5A86DF8B9F16749E9E73F49AAC72ECF77EE1FBED4`.

## 2. Việc Tiếp Theo
- [ ] Anh mở trực tiếp `TPbrowser.exe`, test Proton Pass Popup (đủ 3 cột ở góc dưới trái cạnh Sidebar) và công tắc `📌 Ghim` khi đăng nhập web.
- [ ] Chạy `git commit` khóa mốc khi anh xác nhận ổn định.

## 3. Rủi Ro & Thận Trọng
- Không chạy `TPbrowser.exe` từ terminal sandbox (`exebox`) để tránh giữ `TPbrowser_SingleInstance_Mutex` chặn desktop thật của anh.
- Tuyệt đối tuân thủ Trusted Types trong `src/content_agent.js`; giữ nguyên cấu trúc section `src/tab_shell.html` và không dùng `<input type="checkbox">`.
- Không sửa/in/commit `config.json`, `user_data/`, `window_recovery.json` hoặc `.env*`.
