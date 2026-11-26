# Kế hoạch tối ưu hệ thống Extension (`v0.9.57`)

**Trạng thái:** Đang triển khai (đã được anh duyệt toàn bộ 4 hạng mục + UI Tab Dọc + Popup gọn).

## Mục tiêu & Phạm vi
1. **UI Extension cho Tab Dọc (`src/tab_shell.html`)**:
   - Thêm cụm Extension cuối `.space-section` gồm dải icon extension đã ghim (`#v_ext_pinned`) + nút 🧩 (`#v_ext_toggle`) mở `#v_ext_popover` hướng lên trên (không vỡ contract `test_titlebar_split_contract.py`, không dùng `<input type="checkbox">`).
   - Hỗ trợ bật/tắt, ghim/bỏ ghim, mở Popup/Tùy chọn, mở nhanh Settings Tiện ích.
2. **Popup Extension kích thước gọn (`src/layout.rs`, `src/main.rs`)**:
   - Thêm `compute_extension_popup_rects()` (~400×560px neo góc trên phải, tự kẹp theo kích thước cửa sổ) và cờ `glance_is_popup` trên `AppState` khi mở `popup_path` qua `AppCmd::OpenExtensionPopup`.
   - Giữ thanh tiêu đề `glance_header.html` với nút mở rộng thành Tab riêng (`glance_open_in_tab`), reload và đóng (`Esc`).
3. **Store Pill thông minh + Update Checker + Gỡ an toàn (`src/extensions.rs`, `src/content_agent.js`, `src/main.rs`)**:
   - Reset trạng thái `#__tp_store_install_pill` khi chuyển trang SPA trên Chrome Web Store / Edge Add-ons; đối chiếu `window.__tpInstalledExtensions` để hiện `✓ Đã cài vX • Mở` hoặc `↻ Cập nhật vY`.
   - Thêm `check_store_extension_update` + `AppCmd::CheckExtensionUpdates` / `AppCmd::UpdateBrowserExtension`.
   - Gỡ COM `Remove()` trên các WebView2 profiles trước rồi mới xóa thư mục cũ qua `FinalizeExtensionFolderRemoval` + staging an toàn khi ghi đè để tránh lỗi khóa file trên Windows.
4. **Command Bar (`Ctrl+K`) động + Settings Drag & Drop + Quyền & Tương thích (`src/tab_shell.html`, `src/titlebar.html`, `src/settings_modal.html`)**:
   - Tự sinh lệnh `Ctrl+K` cho mọi extension đang bật (Popup, Tùy chọn, Reload) thay vì hardcode riêng `ublock`.
   - Vùng kéo-thả `.crx` / `.zip` trong Settings (đọc bytes gửi qua IPC `install_extension_archive_bytes` tương thích WebView2), hiển thị badges `permissions` và cảnh báo API hạn chế (`commands`, `offscreen`, `sidePanel`, ...).

## Kiểm thử bắt buộc
- `cargo test -- --skip mcp_server::tests`
- `cargo build --release`
- `pytest -q tests/`
- Stop `TPbrowser.exe` -> copy `target\release\tp-ecom-center.exe` / `TPbrowser.exe` -> relaunch và verify live trên cả Tab Dọc, Store Pill (Proton Pass), `Ctrl+K`, Popup gọn & Settings.
