# STATE.md — TPbrowser (`D:\Projects_Hermes\TPbrowser`)

**Checkpoint:** `v0.9.59-2026-11-26-autofill-bridge` (2026-11-26)
**Dự án:** `TPbrowser` — Trình duyệt cá nhân Rust (`tao` + `wry` / WebView2), giao diện **AURELIA**.

## 1. Phiên Hiện Tại (2026-11-26)
- **Autofill / Proton Pass Bridge (`v0.9.59`)**:
  - **Đa Container Popup Vault ([main.rs](file:///D:/Projects_Hermes/TPbrowser/src/main.rs), [glance_header.html](file:///D:/Projects_Hermes/TPbrowser/src/glance_header.html))**: `glance_body_shells: HashMap<String, WebView>` theo `profile_name`; Extension Popup ưu tiên `"default"` kèm nút `Vault: Default / <Container>` (`toggle_glance_profile`) khi tab đang ở Container khác, cùng domain badge `#gl_domain_pill` click copy nhanh tên miền.
  - **SPA Autofill Scanner & Nudge ([content_agent.js](file:///D:/Projects_Hermes/TPbrowser/src/content_agent.js), [tab_shell.html](file:///D:/Projects_Hermes/TPbrowser/src/tab_shell.html), [titlebar.html](file:///D:/Projects_Hermes/TPbrowser/src/titlebar.html))**: `nudgeAutofillForms` (hỗ trợ Shadow DOM) + `MutationObserver` tự đánh thức ô mật khẩu render động, kèm nút `⚡ Quét form` trên Popup header, mục `⚡ Quét ô mật khẩu (Autofill)` ở menu chuột phải và Command Bar (`Ctrl+K`).
- **Tối ưu Popup Extension + Công tắc Ghim (`v0.9.58`)**: `detect_popup_dimensions()` tự khớp CSS `popup.html` (Proton Pass `600×430`), neo góc dưới trái ở Tab Dọc, công tắc `📌 Ghim` ẩn backdrop để click gõ trực tiếp bên dưới.
- **Kiểm chứng (`v0.9.59`)**: `cargo test -- --skip mcp_server::tests` **67/67** pass; `pytest -q tests/` **70/70** pass; `cargo build --release` **0 warnings**, SHA256 `53154C14477C8016CC2BB9AEF4FDCA3C6933FABA0D25D4425C7C38B83491F67E`.

## 2. Việc Tiếp Theo
- [ ] Gợi ý tiếp theo: Auto-Route Space theo domain + `@keyword` Command Bar, Little Zen (`Ctrl+Alt+Space`), hoặc Zen Reader Mode v2.

## 3. Rủi Ro & Thận Trọng
- Không chạy `TPbrowser.exe` từ terminal sandbox (`exebox`) để tránh giữ `TPbrowser_SingleInstance_Mutex` chặn desktop thật của anh.
- Tuyệt đối tuân thủ Trusted Types trong `src/content_agent.js`; giữ nguyên cấu trúc section `src/tab_shell.html` và không dùng `<input type="checkbox">`.
- Không sửa/in/commit `config.json`, `user_data/`, `window_recovery.json` hoặc `.env*`.

## 4. Quyết Định Kiến Trúc
- **Per-Profile Popup WebViews (`HashMap<profile, WebView>`)**: Tách WebView2 profile sạch theo Container khi mở Popup thay vì symlink LevelDB để bảo vệ 100% vault Proton Pass không bị hỏng khi ghi đồng thời.
- **Zero-Secret Autofill Nudge**: Chỉ kích sự kiện DOM chuẩn (`pointerenter`/`focusin`/`focus`/`resize`) và cung cấp copy domain chủ động — không đọc hay lưu mật khẩu người dùng.
