# Kế hoạch Autofill / Proton Pass Bridge (`v0.9.59`)

**Trạng thái:** Đã hoàn tất (`cargo test` 67/67, `pytest` 70/70, `cargo build --release` 0 warnings).

## Tóm tắt thiết kế
1. **Đa Container Popup Vault (`src/main.rs`, `src/glance_header.html`)**:
   - Đổi `glance_body_shell: Option<WebView>` thành `glance_body_shells: HashMap<String, WebView>` + `glance_profile: String` (mặc định `"default"` để ưu tiên vault chính khi mở Proton Pass).
   - Khi tab đang đứng thuộc Container khác (`container_shop1`, ...), header popup hiển thị nút `Vault: Default` (`toggle_glance_profile`) cho phép chuyển nhanh qua lại giữa vault `Default` và Container của tab đó.
   - Hiển thị domain badge tab hiện tại (`#gl_domain_pill`, bấm để copy tìm nhanh trong Proton Pass) và tự đồng bộ lại `sync_glance_view()` khi chuyển tab lúc đang ghim popup.
2. **SPA Autofill Scanner & Nudge (`src/content_agent.js`, `src/tab_shell.html`, `src/titlebar.html`, `src/main.rs`)**:
   - Thêm `nudgeAutofillForms(source)` (duyệt cả Shadow DOM, kích `pointerenter`/`mouseover`/`focusin`/`focus`/`resize` nhẹ trên các ô mật khẩu/OTP mới render động, không đọc/sửa giá trị input).
   - Tự theo dõi ô `<input type="password">` mới xuất hiện trên trang SPA bằng `MutationObserver` (debounce 650ms).
   - Thêm nút `⚡ Quét form` trên `glance_header.html`, mục `⚡ Quét ô mật khẩu (Autofill)` trong menu chuột phải Zen (`openZenWebContextMenu`) và Command Bar (`Ctrl+K`) trên cả Tab Dọc & Titlebar.
