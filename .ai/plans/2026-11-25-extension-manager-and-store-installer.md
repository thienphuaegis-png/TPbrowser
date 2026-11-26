# Plan: Hệ Thống Quản Lý & Cài Đặt Extension Toàn Diện (`TPbrowser`)

**Ngày lập:** 2026-11-25  
**Dự án:** `D:\Projects_Hermes\TPbrowser`  
**Trạng thái:** ĐÃ TRIỂN KHAI & KIỂM THỬ (Phase 1–4)

---

## 1. Các quyết định thiết kế đã chốt

| Hạng mục | Lựa chọn đã chốt | Chi tiết thực thi |
|---|---|---|
| **Vị trí UI quản lý** | Popover `🧩` trên Titlebar + Tab `Tiện ích (Extensions)` trong `⚙️ Cài đặt` | Popover dùng thao tác nhanh (mở Popup, Bật/Tắt, Ghim, `+ Cài mới`, `Quản lý tất cả`); Tab Cài đặt chứa đầy đủ công cụ cài 3 nguồn, Reload, Gỡ, Tùy chọn Riêng tư |
| **Cài từ Chrome / Edge Store** | Nút nổi `"Cài vào TPbrowser"` trên trang Store + Ô dán Link/ID | `content_agent.js` nhận diện `chromewebstore.google.com` & `microsoftedge.microsoft.com/addons` (DOM API thuần, an toàn Trusted Types) để hiện nút nổi; kết hợp ô dán URL/ID trong tab Cài đặt |
| **Xử lý Extension tự tạo (Unpacked)** | Giữ nguyên đường dẫn gốc | Lưu danh sách đường dẫn `unpacked_extension_paths` trong `config.json`, nạp qua `AddBrowserExtension`, hiển thị nút **Reload** nhanh khi dev sửa code; `.crx` / `.zip` / Store giải nén vào `TPbrowser/extensions/<ext_id>/` |
| **Phạm vi theo Space / Profile** | Tất cả Space thường & Tab cô lập (mặc định tắt ở Tab Riêng tư) | Nạp cho `"default"`, `"container_*"` (trừ `"private_*"`), `"acc_*"`; thêm công tắc `allow_extensions_in_private` (mặc định `false`) |

---

## 2. Bản đồ ánh xạ dữ liệu (Data Mapping)

| Trường / Thành phần | Nguồn dữ liệu / API thật | File & Vị trí hiện tại | Ghi chú triển khai |
|---|---|---|---|
| Danh sách extension đang nạp | `ICoreWebView2Profile7::GetBrowserExtensions` (`ProfileGetBrowserExtensionsCompletedHandler`) | `src/main.rs:12589-12638` | Dùng lại để đồng bộ `id`, `name`, `isEnabled` trên mọi profile đang sống |
| Thư mục chứa extension gói | `self.exe_dir.join("extensions")` | `src/main.rs:3317, 12410` | Nơi giải nén extension từ Chrome Store, Edge Add-ons, `.crx`, `.zip` |
| Metadata manifest | `scan_extension_manifests()` đọc `manifest.json` | `src/main.rs:12408-12474` | Mở rộng đọc thêm `version`, `description` (resolve `__MSG_*` từ `_locales/en|vi/messages.json`), `icons` (base64 data URI 32/48px), `manifest_version` |
| Danh sách Unpacked & Quyền Private | *(Chưa có)* → thêm vào `TpBrowserApp` + `config.json` | `src/main.rs:2571, 6062, 6132` | Thêm `unpacked_extensions: Vec<UnpackedExtensionEntry>` (`path`, `enabled`, `source`), `allow_extensions_in_private: bool` |
| Nạp nóng / Bật-Tắt / Gỡ COM | `ICoreWebView2Profile7::AddBrowserExtension`, `ICoreWebView2BrowserExtension::Enable`, `Remove` | `webview2-com 0.39.1` (`callback.rs:558-590`) | Đã có sẵn trong crate `webview2-com` hiện tại, không cần thêm dependency ngoài |
| Tải `.crx` từ Store (background) | `std::process::Command::new("curl.exe")` pattern + background `thread::spawn` | `src/main.rs:6750` (`curl.exe`) | Tải CRX từ Google Update (`clients2.google.com/service/update2/crx`) / Edge Update (`edge.microsoft.com/extensionwebstorebase/v1/crx`), tách header CRX tới magic `PK\x03\x04`, giải nén bằng PowerShell `Expand-Archive` / Win32 zip |
| Chọn thư mục / file `.crx` `.zip` | *(Chưa có)* → PowerShell `FolderBrowserDialog` / `OpenFileDialog` STA hoặc Win32 COM dialog trên worker thread | `src/main.rs` | Trả đường dẫn về Event Loop qua `AppCmd::ExtensionSourcePicked` |
| Khởi tạo cho Space / Tab cô lập | `build_tab_webview()` (`with_extensions_path`) | `src/main.rs:4172, 4314-4316` | Hiện mới gọi `with_extensions_path` khi `isolated == true`; cần mở rộng cho mọi `profile_name` (trừ `private_*` khi `allow_extensions_in_private == false`) + gọi `AddBrowserExtension` cho `unpacked_extensions` |
| Glance Popup cho Extension | `ensure_glance_shells()` | `src/main.rs:3882-3913` | Bổ sung `.with_browser_extensions_enabled(true)` để `popup.html` trong Glance hoạt động đầy đủ `chrome.*` API |
| Popover Titlebar | `#tb_ext_popover`, `renderExtensionMenu()`, `renderPinnedExtensions()` | `src/titlebar.html:1003-1014, 1127-1150, 1339-1396` | Giữ nguyên nút Ghim, thêm toggle Bật/Tắt nhanh, nút `+ Cài Extension`, nút `Quản lý` |
| Tab Cài đặt | `.zs-nav` + `.zs-body` + `__tpSyncSettingsModal` | `src/settings_modal.html:760-790`, `src/main.rs:5458` | Thêm tab `extensions` trong `.zs-nav` + đẩy `extensions`, `allow_extensions_in_private`, `ext_install_status` vào `build_config_payload_json` |
| Nút nổi trên trang Store | `content_agent.js` (DOM API thuần, zero `innerHTML`) | `src/content_agent.js` | Kiểm tra `chromewebstore.google.com/detail/...` và `microsoftedge.microsoft.com/addons/detail/...`, gắn pill `"Cài vào TPbrowser"` + `MutationObserver` |

---

## 3. Ma trận tác động sự kiện 5 chiều (Event Impact Matrix)

| Hành động | 1. Trigger (UI / IPC) | 2. Trạng thái đối tượng (`State`) | 3. Filesystem / WebView2 Profile | 4. Đồng bộ UI & Các Tab khác | 5. Hoàn tác / Xử lý lỗi (`Reversal & Edge cases`) |
|---|---|---|---|---|---|
| **Cài Unpacked Folder** | Bấm `+ Chọn thư mục` → chọn folder chứa `manifest.json` (`install_unpacked_extension`) | Kiểm tra hợp lệ `manifest.json` (`name`, `manifest_version` 2/3); lưu vào `unpacked_extensions` | Không copy file; gọi `AddBrowserExtension(path)` trên tất cả profile hợp lệ (`default`, `container_*` đã mở) | `BrowserExtensionsLoaded` → cập nhật `titlebar.html` + `settings_modal.html` + badge toast | Thiếu `manifest.json` hoặc JSON lỗi → báo lỗi rõ ràng trên UI; gỡ sẽ xóa khỏi `unpacked_extensions` (không xóa thư mục gốc của người dùng) |
| **Cài `.crx` / `.zip`** | Chọn file `.crx`/`.zip` hoặc kéo thả (`install_extension_archive`) | Worker thread đọc file, tìm magic `PK\x03\x04` (bỏ header CRX2/CRX3), giải nén vào thư mục tạm | Validate `manifest.json`, di chuyển sang `extensions/<slug_or_id>/`, gọi `AddBrowserExtension` | Làm mới danh sách `loaded_extensions`, tự động bật `enabled = true` | File hỏng / không có `manifest.json` → xóa thư mục tạm, báo lỗi không làm sập App; gỡ sẽ xóa cả thư mục trong `extensions/` |
| **Cài từ Chrome / Edge Store** | Bấm nút nổi `"Cài vào TPbrowser"` trên Store hoặc dán Link/ID (`install_store_extension`) | Tách `ext_id` (32 ký tự `a-p`) + nguồn (`chrome` / `edge`); hiện trạng thái `"Đang tải..."` | Background thread gọi `curl.exe` tải CRX chính thức, tách `PK\x03\x04`, giải nén vào `extensions/<ext_id>/`, nạp nóng vào WebView2 | Cập nhật nút Store thành `"Đã cài (Mở)"` + cập nhật Titlebar & Settings | Mạng lỗi / Store trả 204 / extension cần Chrome-only API → báo rõ mã lỗi, dọn thư mục tạm |
| **Bật / Tắt Extension** | Gạt switch trong Popover hoặc Settings (`toggle_browser_extension`) | Cập nhật `enabled` trong `loaded_extensions` & `extensions_meta.json` / `config.json` | Gọi `ICoreWebView2BrowserExtension::Enable(bool)` trên từng profile đang hoạt động | Cập nhật nút ghim Titlebar (`.on`), switch Settings; với `ublock` đồng bộ luôn `adblock_enabled` | Không tắt/xóa nhầm extension hệ thống Edge; nếu COM lỗi → giữ nguyên UI cũ + thông báo |
| **Reload Extension (Dev)** | Bấm `🔄 Reload` trên extension Unpacked (`reload_browser_extension`) | Đọc lại `manifest.json` từ thư mục gốc | Gọi `Remove()` rồi `AddBrowserExtension(path)` trên profile hiện tại | Refresh danh sách & badge `"Đã nạp lại"` | Giữ nguyên trạng thái ghim (`pinned_extensions`) theo tên/path khi `ext_id` không đổi |
| **Gỡ cài đặt (Remove)** | Bấm `Gỡ` + xác nhận (`remove_browser_extension`) | Xóa khỏi `loaded_extensions`, `pinned_extensions`, `unpacked_extensions` | Gọi `ICoreWebView2BrowserExtension::Remove()` trên mọi profile; nếu nằm trong `extensions/` thì xóa thư mục | Biến mất khỏi Titlebar + Popover + Settings ngay lập tức | Không xóa thư mục gốc nếu là `unpacked` (chỉ ngắt liên kết khỏi TPbrowser) |
| **Đổi Space / Mở Tab Riêng tư** | Tạo/mở tab ở `container_*` hoặc `private_*` | Kiểm tra `is_private` & `allow_extensions_in_private` | Nếu hợp lệ → bật `with_extensions_path` + `AddBrowserExtension` các `unpacked_extensions` cho profile đó; nếu Private bị tắt → không nạp | Extension chạy nhất quán giữa các Space thường | Tab `tiktok.com` vẫn tuân thủ không tiêm script lạ gây SecSDK nếu cần |

---

## 4. Lưu ý kỹ thuật & Giới hạn WebView2

1. **WebView2 Extension Compatibility**: WebView2 hỗ trợ tốt các extension MV3/MV2 phổ biến (content scripts, `storage`, `declarativeNetRequest`, `action.default_popup`, `options_ui`, `alarms`, `contextMenus` cơ bản), nhưng một số API đặc thù của Chrome đầy đủ (`chrome.commands`, `chrome.sidePanel`, `chrome.identity` sync) có thể không hoạt động. Nên hiển thị ghi chú ngắn ở cuối tab Tiện ích và bắt lỗi thân thiện nếu extension báo thiếu API.
2. **Định dạng CRX3**: File `.crx` tải từ Chrome Web Store / Edge Add-ons là header `Cr24` + protobuf signature + payload ZIP chuẩn bắt đầu bằng 4 byte `50 4B 03 04` (`PK\x03\x04`). Cắt từ vị trí `PK\x03\x04` đầu tiên (hoặc đọc header length CRX3 `bytes[8..12]` LE u32 + `12`) sẽ ra file `.zip` chuẩn 100%, giải nén được ngay bằng `tar.exe -xf` hoặc PowerShell `Expand-Archive` không cần thêm crate Rust ngoài.
3. **Contract Tests hiện có**: Bảo toàn toàn bộ assertion trong `tests/test_titlebar_split_contract.py` (`test_extension_popup_and_dashboard_integration_contract` dòng 876–889) và bổ sung test contract mới cho cài đặt/quản lý extension.

---

## 5. Thứ tự triển khai đề xuất (sau khi anh duyệt)

- **Phase 1 (Rust Core & Profile Sync):** Mở rộng `LoadedExtensionMeta`, `UnpackedExtensionEntry`, đọc icon/version/i18n từ `manifest.json`, bổ sung `AddBrowserExtension` / `Enable` / `Remove` COM helpers, đồng bộ cho mọi Space/Container & Glance.
- **Phase 2 (Installer Backend):** Hỗ trợ giải nén `.crx`/`.zip` (tách header CRX3), tải từ URL/ID Chrome Web Store & Edge Add-ons qua background thread `curl.exe`, hộp thoại chọn thư mục/tệp Windows.
- **Phase 3 (UI & Store Button):** Thêm tab `Tiện ích (Extensions)` trong `src/settings_modal.html`, nâng cấp `#tb_ext_popover` trong `src/titlebar.html`, và gắn pill `"Cài vào TPbrowser"` (DOM API thuần) trong `src/content_agent.js`.
- **Phase 4 (Verify & Release):** Viết unit/contract test (`cargo test`, `pytest -q tests/`, `node --check`), test cài thật 1 extension Unpacked + 1 extension từ Store trên `TPbrowser.exe` live.
