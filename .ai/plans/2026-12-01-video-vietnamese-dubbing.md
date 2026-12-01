# Kế hoạch Chẩn Đoán & Sửa Lỗi Lồng Tiếng Việt Video (`v0.9.103`)

**Trạng thái:** `[x] FIXED` — ĐÃ HOÀN TẤT & KIỂM CHỨNG THỰC TẾ (`v0.9.103`, Rust 111/111, pytest 107/107, live `NamMinhNeural` + `GPU CUDA (float16)` pass, `TPbrowser.exe` release 0 warnings)

---

## 1. Bảng Lỗi Gốc Đã Xác Thực Bằng Thực Nghiệm (`Root Causes`)

| # | Lỗi gốc phát hiện | Hậu quả thực tế khi bấm "🎙 Lồng tiếng" | Bằng chứng `file:line` & Số đo thật |
|---|---|---|---|
| **1** | **YouTube chặn IP / Bot (`HTTP 429` & `Sign in to confirm you're not a bot`) + `yt-dlp` thiếu `--cookies` và `--js-runtimes node`** | Cả Tầng 1B (`youtube_transcript_api` + `yt-dlp --write-auto-subs`) lẫn Tầng 2 (`yt-dlp -f bestaudio`) đều thất bại 100% trên YouTube, trả về lỗi *"Không trích xuất được nguồn âm thanh video này"*. | `scripts/video_dub_worker.py:175-209, 217-241, 283-305`, `src/main.rs:6049-6058` (chưa xuất cookie từ `tab.webview.cookies()` và chưa truyền `node.exe`). |
| **2** | **Tầng 1A DOM YouTube làm rơi gói phụ đề do lỗi `XHR.responseText`, sửa tham số `fmt=json3` làm hỏng chữ ký URL & dùng nhầm `ytInitialPlayerResponse` cũ khi chuyển bài SPA** | Hook `/api/timedtext` ném `InvalidStateError` ngầm khi `xhr.responseType` là `"json"`/`"arraybuffer"`; fetch `captionTracks.baseUrl` thiếu `pot` (PO-Token) bị trả rỗng 0 byte; YouTube Shorts (`#shorts-player`) không có nút `.ytp-subtitles-button`. | `src/content_agent.js:61-67` (`xhr.responseText`), `7067-7078` (`searchParams.set("fmt","json3")`), `6988-6995` (`ytInitialPlayerResponse` cũ), `7121` (`.ytp-subtitles-button`). |
| **3** | **Đứt dây chuyền thời gian (`Playhead Runaway`): Video vẫn chạy khi chờ nạp model (`20–26s`) & synth CPU (`3.1–3.7s/câu`, `RTF ≈ 0.90`)** | Khi câu 0 tạo xong (`~4.6s` lúc nóng hoặc `~30s` lúc lạnh), video đã trôi qua `cue[0].end`; tiếp đó câu 1, 2, 3... lần lượt xong chậm hơn vị trí phát hiện tại nên `tickVideoDubSync` bỏ qua sạch mọi câu → **0 tiếng phát ra dù báo "Sẵn sàng X/Y câu"**. | Đo thật trên máy anh (`i5-12500H`): `VieNeu fp32` load `19.6–26.0s`, infer `3.08–3.72s/câu`; `src/content_agent.js:6835, 7158-7204`, `src/main.rs:5847, 5939`. |
| **4** | **`AudioContext` trên `tts_host_shell` bị WebView2 khóa Autoplay (`suspended`) + Race `loadCue`/`playCue` + Không có fallback khi TTS Offline lỗi** | Người dùng click trong Tab web (không click vào `tab_shell`/`titlebar_shell`) nên `ctx.state` ở `tts_host_shell` là `"suspended"`, `ctx.resume()` bất đồng bộ chưa kịp `"running"` làm rơi xuống `new Audio().play()` bị nuốt lỗi `NotAllowedError`; ngoài ra `synthesize_dub_cues_ordered` bỏ qua luôn khi daemon trả lỗi thay vì fallback `NamMinhNeural` như Đọc văn bản. | `src/main.rs:1848-1928` (`__tpDubHost`), `21292-21306` (`loadCue` bất đồng bộ song song `__tpOnDubAudioReady`), `5836-5881` (thiếu fallback `fetch_tts_mp3_data_url("namminh")`). |
| **5** | **Bão thread khi `seeked` + Cắt cụt chữ cuối câu + Chặn cứng `tiktok.com`** | Mỗi lần tua (hoặc Auto-Skip quảng cáo 16x nhảy `currentTime`) đẻ thêm 1 thread `synthesize_dub_cues_ordered` chạy chồng lên `infer_lock`; câu mới đến sớm gọi `stopDubActiveSrc()` cắt ngang chữ đang đọc; Tab `tiktok.com` bị `if !is_tiktok` chặn không tiêm `CONTENT_AGENT_JS` làm liệt nút Lồng tiếng. | `src/main.rs:21210` (`VideoDubSeek`), `src/content_agent.js:6835-6849`, `src/main.rs:8487` (`if !is_tiktok`). |

---

## 2. Bản Đồ Ánh Xạ Dữ Liệu (`Data Mapping`)

| Trường / Tài nguyên | Nguồn lấy hiện có trong dự án | File / Vị trí | Ghi chú tái sử dụng |
|---|---|---|---|
| Cookie phiên đăng nhập của Tab video | `tab.webview.cookies()` (`wry::WebView`) | `src/main.rs:24409` | Có sẵn từ `v0.9.97` — xuất tạm Netscape `cookies.txt` trong `%TEMP%` theo domain và xóa ngay bằng RAII `Drop` (không ghi vào repo hay `user_data/`). |
| JS Runtime giải mã chữ ký YouTube (`EJS`) | `C:\Program Files\nodejs\node.exe` (`find_in_path("node.exe")`) | `src/media.rs:114` | Có sẵn trên máy — truyền `--js-runtimes node:<path>` cho `tools/yt-dlp.exe`. |
| Công cụ `yt-dlp.exe` & `ffmpeg.exe` | `crate::media::discover_media_tools()` | `src/media.rs:164-181` | Có sẵn (`tools/yt-dlp.exe` v2026.11.23). |
| Giọng Nam Minh siêu tốc (Cloud Neural) | `TpBrowserApp::fetch_tts_mp3_data_url("namminh", "vi", text)` | `src/main.rs:6181, 6437` | Có sẵn (`vi-VN-NamMinhNeural` qua WinHTTP WebSocket ~0.25s/câu, 0% CPU). |
| Giọng Nam Minh Offline (`VieNeu-TTS`) | `POST /synthesize_cues` + `namminh_voice.json` | `scripts/tts_local_server.py:273` | Có sẵn (`D:\Projects_Hermes\vieneu_work\.venv\Scripts\python.exe`). |
| Giải mã & phát âm thanh miễn nhiễm CSP | `atob(b64)` → `ArrayBuffer` → `AudioContext.decodeAudioData` | `src/content_agent.js` + `src/main.rs:1642` | Chuyển phát chính về Web Audio API trực tiếp trong Tab video (có sẵn user-gesture, không tạo request mạng nên không vướng CSP `media-src`), giữ `__tpDubHost` dự phòng. |
| Phần cứng GPU cho Faster-Whisper | `RTX 3060 Laptop GPU (6GB VRAM)` / CPU `int8` | `scripts/video_dub_worker.py:330` | Tự dò CUDA DLLs trước, lỗi tự hạ về CPU `int8` an toàn. |

---

## 3. Ma Trận Tác Động Sự Kiện 5 Chiều (`Event Impact Matrix`)

1. **Trigger (UI / Payload)**:
   - Bấm `#__tp_vid_dub_pill`, chuột phải Video (`🎙 Lồng tiếng Việt video`), `#v_media_dub_btn` (Sidebar), `#v_url_info_dub` (Ổ khóa URL), `#tb_more_dub_btn` (Titlebar `⋯`), hoặc `Ctrl+K` (`toggle_active_video_dub`).
   - Payload `video_dub_start` gửi kèm `{ tab_id, url, video_src, current_time, dom_cues }`; định kỳ hoặc khi đổi vị trí gửi `video_dub_seek` cập nhật `playhead_sec` nguyên tử cho Rust.
2. **Entity State**:
   - Tab video chuyển trạng thái `__tpDub.active = true`, khởi tạo `AudioContext` ngay trong gesture click của người dùng, nếu đang chờ đệm câu đầu có thể tạm giữ nhịp phát (`bufferingPause`), hiển thị tiến độ rõ từng bước trên `#__tp_dub_bar` & `#__tp_dub_sub`.
3. **Audio / Resource Pipeline (Luồng âm thanh & CPU/RAM)**:
   - Ducking hạ `video.volume` xuống `15%` đúng lúc câu tiếng Việt phát trên `AudioContext` và trả lại `origVolume` ngay khi câu kết thúc (`onended` thật của `AudioBufferSourceNode`, không chỉ đoán bằng `setTimeout`).
   - Hủy các câu đã trôi qua `playhead_sec` trong hàng đợi TTS để CPU/mạng chỉ tổng hợp các câu sắp phát phía trước.
4. **External Side-Effects (Cookie tạm & Tiến trình con)**:
   - File cookie tạm `%TEMP%\tp_dub_cookies_<pid>_<dub_id>.txt` chỉ chứa cookie của domain liên quan (vd `.youtube.com` / `.google.com` hoặc domain trang hiện tại) và bị xóa tức khắc ngay khi `video_dub_worker.py` đọc xong hoặc dừng.
5. **Reversal & Siblings (Hoàn tác & Đóng tab / Đổi bài / Thoát app)**:
   - Khi bấm `✕ Tắt`, chuyển video SPA, đóng Tab (`CloseIndex`), hoặc thoát `TPbrowser.exe`: tăng `VIDEO_DUB_SEQ` + `DUB_SYNTH_EPOCH`, ngắt `AudioBufferSourceNode` ngay lập tức, khôi phục 100% `video.volume = origVolume`, gỡ bỏ listener + UI nổi, kill `video_dub_worker.py` và xóa sạch file tạm.
   - Đồng bộ hỗ trợ cả cửa sổ chính (`TpBrowserApp`), chế độ Tab Dọc & Tab Ngang, Fullscreen và trang `tiktok.com`.

---

## 4. Các Phase Triển Khai (Sau Khi Anh Duyệt)

- **Phase 1 — Mở khóa lấy phụ đề & âm thanh mọi trang (In-page DOM + Cookie `yt-dlp` + TikTok)**:
  - Sửa hook `/api/timedtext` trong `src/content_agent.js` đọc an toàn mọi `xhr.responseType` (`""`, `"text"`, `"json"`, `"arraybuffer"`), giữ nguyên URL có chữ ký khi fetch trước khi thử fallback, kiểm tra khớp `videoDetails.videoId === vidId` chống lấy nhầm sub bài cũ khi nhảy SPA, hỗ trợ `#shorts-player` và gọi API nội bộ `/youtubei/v1/get_transcript` ngay trong trang YouTube (tốc độ `< 0.5s`, dùng trực tiếp phiên trình duyệt).
  - Bổ sung xuất cookie tạm an toàn từ `tab.webview.cookies()` + truyền `--cookies` & `--js-runtimes node:<path>` cho `video_dub_worker.py` / `yt-dlp.exe`.
  - Gỡ chặn `if !is_tiktok` ở `src/main.rs:8487` (vì `content_agent.js` đã có chốt `IS_TIKTOK_HOST` bảo vệ hiệu năng sẵn).
- **Phase 2 — Sửa dứt điểm mất tiếng & trễ nhịp phát (In-Tab Web Audio + Sync thông minh)**:
  - Đưa bộ phát `AudioContext.decodeAudioData(ArrayBuffer)` trực tiếp vào `src/content_agent.js` (kích hoạt ngay lúc bấm nút nên không bao giờ bị khóa Autoplay, không bị CSP chặn, báo `onended` chính xác từng mili-giây để bật/tắt ducking 15% và nối câu không cắt chữ cuối).
  - Thêm `synth_epoch` + `playhead_ms` nguyên tử trong Rust: khi video trôi hoặc người dùng tua (`seeked`), hủy ngay vòng lặp cũ thay vì đẻ thread trùng, tự bỏ qua các câu đã quá hạn để luôn tổng hợp câu sát trước mặt người xem.
  - Cấu hình Engine giọng Nam Minh & cơ chế Auto-Buffer theo lựa chọn anh chốt bên dưới.
- **Phase 3 — Kiểm chứng thực tế & Cập nhật Checkpoint**:
  - Test tự động `py_compile`, Node `vm.Script`, test thật trích phụ đề + lồng tiếng YouTube, pytest suite (`tests/test_video_dubbing_contracts.py` + `test_checkpoint_integrity.py`), `cargo test -- --skip mcp_server::tests`, build `cargo build --release` cập nhật `TPbrowser.exe`, đồng bộ `.ai/STATE.md` + `.ai/MAP.html` + `PROJECT_STATE.json`.

---

## 5. Các Quyết Định Thiết Kế Đã Chốt Với Anh Phú

| # | Câu hỏi thiết kế | Đáp án đã chốt |
|---|---|---|
| **1** | Chế độ giọng đọc Nam Minh cho Lồng tiếng Video | **Kết hợp thông minh (Hybrid Nam Minh)**: Mặc định dùng **`NamMinhNeural` siêu tốc (`~0.25s/câu`, 0% CPU)** khi có mạng để phát tức thì khớp hình, tự chuyển sang **Nam Minh Offline (`VieNeu-TTS`)** khi mất mạng/lỗi kết nối; có nút đổi nhanh **`⚡ Nhanh` ↔ `🔒 Offline`** ngay trên thanh `#__tp_dub_bar`. |
| **2** | Nhịp phát Video khi mới bấm Lồng tiếng hoặc khi vừa tua | **Tự tạm dừng video ngắn (`Auto-Buffer ~0.5–3s`)** kèm trạng thái `"⏳ Đang đệm câu đầu..."` cho đến khi câu ngay tại vị trí đang xem có âm thanh sẵn sàng rồi tự phát tiếp khớp 100%. |
| **3** | Phần cứng chạy Faster-Whisper cho video không có phụ đề | **Tự ưu tiên GPU `RTX 3060` (`cuda` / `float16`)** nếu môi trường có đủ thư viện CUDA, thiếu thì **tự hạ về CPU `int8`**, kết hợp tách/stream âm thanh từng đoạn ngắn ngay từ vị trí `currentTime` đang xem để có tiếng nhanh. |
