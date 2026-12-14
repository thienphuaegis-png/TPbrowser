use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

use crate::screenshot;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Video,
}

impl MediaKind {
    pub fn from_str(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("video") {
            Self::Video
        } else {
            Self::Image
        }
    }
}

pub fn classify_download_category(path: &str, uri: &str) -> String {
    let ext = {
        let pe = extract_clean_ext(path);
        if pe.is_empty() {
            extract_clean_ext(uri)
        } else {
            pe
        }
    };
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "ico" | "svg" | "avif" | "bmp" => "image",
        "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" => "video",
        "mp3" | "m4a" | "wav" | "ogg" | "flac" | "aac" | "opus" => "audio",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "csv" | "txt" | "md" | "ppt" | "pptx" => "doc",
        "zip" | "rar" | "7z" | "tar" | "gz" | "crx" => "archive",
        "exe" | "msi" | "msix" | "bat" => "app",
        _ => "other",
    }
    .to_string()
}

pub fn retry_download_to_path(
    uri: &str,
    page_url: &str,
    dest_path: &Path,
    jpg_quality: u8,
    tools: &MediaToolsStatus,
) -> Result<(), String> {
    let dest_str = dest_path.to_string_lossy();
    let cat = classify_download_category(&dest_str, uri);
    let ext = extract_clean_ext(&dest_str);
    if cat == "image" {
        return convert_and_save_image(
            uri,
            page_url,
            None,
            dest_path,
            if ext.is_empty() { "original" } else { &ext },
            jpg_quality,
            tools,
        );
    }
    if cat == "video" || cat == "audio" || is_streaming_video_source(uri, page_url) {
        return convert_and_save_video(
            uri,
            page_url,
            dest_path,
            if ext.is_empty() { "original" } else { &ext },
            tools,
        );
    }
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục đích: {}", e))?;
    }
    download_url_via_curl(uri, page_url, dest_path, 180)
}

#[derive(Clone, Debug, Default)]
pub struct MediaToolsStatus {
    pub ffmpeg_path: Option<String>,
    pub ytdlp_path: Option<String>,
}

struct TempPathGuard(Vec<PathBuf>);

impl Drop for TempPathGuard {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = fs::remove_file(p);
        }
    }
}

fn spawn_hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(Stdio::null())
}

fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn candidate_tool_paths(exe_name: &str, custom_path: &str, exe_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let trimmed = custom_path.trim().trim_matches('"');
    if !trimmed.is_empty() {
        out.push(PathBuf::from(trimmed));
    }
    out.push(exe_dir.join("tools").join(exe_name));
    out.push(exe_dir.join(exe_name));
    if let Some(in_path) = find_in_path(exe_name) {
        out.push(in_path);
    }
    if exe_name.eq_ignore_ascii_case("ffmpeg.exe") {
        out.push(PathBuf::from(r"C:\Program Files\File Converter\ffmpeg.exe"));
        out.push(PathBuf::from(r"C:\Program Files\VoiceStudio\ffmpeg.exe"));
        out.push(PathBuf::from(r"C:\ffmpeg\bin\ffmpeg.exe"));
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            out.push(
                PathBuf::from(local)
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links")
                    .join("ffmpeg.exe"),
            );
        }
    } else if exe_name.eq_ignore_ascii_case("yt-dlp.exe") {
        out.push(PathBuf::from(r"C:\yt-dlp\yt-dlp.exe"));
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            out.push(
                PathBuf::from(local)
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links")
                    .join("yt-dlp.exe"),
            );
        }
    }
    out
}

pub fn discover_media_tools(
    exe_dir: &Path,
    custom_ffmpeg: &str,
    custom_ytdlp: &str,
) -> MediaToolsStatus {
    let ffmpeg_path = candidate_tool_paths("ffmpeg.exe", custom_ffmpeg, exe_dir)
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string());
    let ytdlp_path = candidate_tool_paths("yt-dlp.exe", custom_ytdlp, exe_dir)
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string());
    MediaToolsStatus {
        ffmpeg_path,
        ytdlp_path,
    }
}

pub fn validate_http_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL rỗng".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("Chỉ hỗ trợ liên kết HTTP/HTTPS".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("Liên kết chứa ký tự không hợp lệ".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn is_streaming_video_source(video_url: &str, page_url: &str) -> bool {
    let v_lower = video_url.trim().to_ascii_lowercase();
    let p_lower = page_url.trim().to_ascii_lowercase();
    if v_lower.starts_with("blob:")
        || v_lower.contains(".m3u8")
        || v_lower.contains(".mpd")
        || v_lower.is_empty()
    {
        return true;
    }
    const STREAM_HOSTS: &[&str] = &[
        "youtube.com/",
        "youtu.be/",
        "tiktok.com/",
        "facebook.com/",
        "fb.watch/",
        "instagram.com/",
        "vimeo.com/",
        "twitch.tv/",
        "bilibili.com/",
    ];
    STREAM_HOSTS.iter().any(|h| p_lower.contains(h))
}

pub fn sanitize_media_filename(raw: &str, fallback: &str) -> String {
    let without_query = raw
        .split('?')
        .next()
        .unwrap_or(raw)
        .split('#')
        .next()
        .unwrap_or(raw);
    let tail = without_query
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(without_query)
        .trim();
    let stem = tail
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(tail)
        .trim();
    let mut clean: String = stem
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    clean = clean.trim_matches(|c| c == '.' || c == ' ').to_string();
    if clean.is_empty() {
        clean = fallback.to_string();
    }
    if clean.chars().count() > 80 {
        clean = clean.chars().take(80).collect();
    }
    clean
}

pub fn extract_clean_ext(raw_url_or_name: &str) -> String {
    let no_q = raw_url_or_name
        .split('?')
        .next()
        .unwrap_or(raw_url_or_name)
        .split('#')
        .next()
        .unwrap_or(raw_url_or_name);
    let tail = no_q.rsplit(['/', '\\']).next().unwrap_or("");
    let ext = tail
        .rsplit_once('.')
        .map(|(_, e)| e)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if ext.len() >= 2
        && ext.len() <= 5
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
    {
        ext
    } else {
        String::new()
    }
}

pub fn normalize_target_ext(kind: MediaKind, requested_ext: &str, orig_ext: &str) -> String {
    let req = requested_ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match kind {
        MediaKind::Image => match req.as_str() {
            "png" => "png".to_string(),
            "jpg" | "jpeg" => "jpg".to_string(),
            "webp" => "webp".to_string(),
            "ico" => "ico".to_string(),
            "original" => {
                let oe = extract_clean_ext(&format!("a.{}", orig_ext));
                if oe.is_empty() {
                    "png".to_string()
                } else {
                    oe
                }
            }
            _ => "png".to_string(),
        },
        MediaKind::Video => match req.as_str() {
            "mp4" => "mp4".to_string(),
            "webm" => "webm".to_string(),
            "gif" => "gif".to_string(),
            "mp3" => "mp3".to_string(),
            "m4a" => "m4a".to_string(),
            "original" => {
                let oe = extract_clean_ext(&format!("a.{}", orig_ext));
                if matches!(oe.as_str(), "mp4" | "webm" | "mkv" | "mov") {
                    oe
                } else {
                    "mp4".to_string()
                }
            }
            _ => "mp4".to_string(),
        },
    }
}

pub fn default_downloads_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloads")
}

pub fn pick_media_save_dialog(
    suggested_stem: &str,
    target_ext: &str,
    kind: MediaKind,
    initial_dir: Option<&Path>,
) -> Option<PathBuf> {
    let dir = initial_dir
        .filter(|p| p.is_dir())
        .map(PathBuf::from)
        .unwrap_or_else(default_downloads_dir);
    let _ = fs::create_dir_all(&dir);
    let ext = target_ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let safe_stem = sanitize_media_filename(
        suggested_stem,
        if kind == MediaKind::Image {
            "tp_image"
        } else {
            "tp_video"
        },
    );
    let default_filename = if ext.is_empty() {
        safe_stem
    } else {
        format!("{}.{}", safe_stem, ext)
    };

    let (filter, filter_idx) = match kind {
        MediaKind::Image => {
            let idx = match ext.as_str() {
                "png" => 1,
                "jpg" | "jpeg" => 2,
                "webp" => 3,
                "ico" => 4,
                _ => 5,
            };
            (
                "PNG Image (*.png)|*.png|JPEG Image (*.jpg)|*.jpg|WebP Image (*.webp)|*.webp|Windows Icon (*.ico)|*.ico|All Files (*.*)|*.*",
                idx,
            )
        }
        MediaKind::Video => {
            let idx = match ext.as_str() {
                "mp4" => 1,
                "webm" => 2,
                "gif" => 3,
                "mp3" => 4,
                "m4a" => 5,
                _ => 6,
            };
            (
                "MP4 Video (*.mp4)|*.mp4|WebM Video (*.webm)|*.webm|Animated GIF (*.gif)|*.gif|MP3 Audio (*.mp3)|*.mp3|M4A Audio (*.m4a)|*.m4a|All Files (*.*)|*.*",
                idx,
            )
        }
    };

    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.SaveFileDialog
$dlg.Title = 'Lưu tệp đã chuyển đổi — TPbrowser'
$dlg.InitialDirectory = $env:TP_SAVE_DIR
$dlg.FileName = $env:TP_SAVE_FILE
$dlg.Filter = $env:TP_SAVE_FILTER
$dlg.FilterIndex = [int]$env:TP_SAVE_FIDX
$dlg.AddExtension = $true
$dlg.OverwritePrompt = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
  Write-Output $dlg.FileName
}
"#;
    let mut cmd = Command::new("powershell.exe");
    spawn_hidden(&mut cmd)
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("TP_SAVE_DIR", dir.to_string_lossy().as_ref())
        .env("TP_SAVE_FILE", &default_filename)
        .env("TP_SAVE_FILTER", filter)
        .env("TP_SAVE_FIDX", filter_idx.to_string());
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if chosen.is_empty() {
        None
    } else {
        Some(PathBuf::from(chosen))
    }
}

fn pick_open_file_dialog(title: &str, filter: &str) -> Option<PathBuf> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = $env:TP_TOOL_TITLE
$dlg.Filter = $env:TP_TOOL_FILTER
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
  Write-Output $dlg.FileName
}
"#;
    let mut cmd = Command::new("powershell.exe");
    spawn_hidden(&mut cmd)
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("TP_TOOL_TITLE", title)
        .env("TP_TOOL_FILTER", filter);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if chosen.is_empty() {
        None
    } else {
        Some(PathBuf::from(chosen))
    }
}

pub fn pick_media_tool_dialog(tool_label: &str) -> Option<PathBuf> {
    let title = format!("Chọn tệp thực thi {} (.exe)", tool_label);
    pick_open_file_dialog(&title, "Executable (*.exe)|*.exe|All Files (*.*)|*.*")
}

pub fn pick_image_file_dialog() -> Option<PathBuf> {
    pick_open_file_dialog(
        "Chọn ảnh nền / logo AURELIA — TPbrowser",
        "Hình ảnh (*.png;*.jpg;*.jpeg;*.webp;*.avif;*.gif)|*.png;*.jpg;*.jpeg;*.webp;*.avif;*.gif|All Files (*.*)|*.*",
    )
}

pub fn pick_json_backup_open_dialog() -> Option<PathBuf> {
    pick_open_file_dialog(
        "Chọn tệp sao lưu cấu hình TPbrowser (.json)",
        "TPbrowser Backup (*.json)|*.json|All Files (*.*)|*.*",
    )
}

pub fn pick_bookmarks_html_open_dialog() -> Option<PathBuf> {
    pick_open_file_dialog(
        "Nhập Dấu trang từ Chrome / Edge / Firefox / Zen (bookmarks.html)",
        "HTML Bookmarks (*.html;*.htm)|*.html;*.htm|All Files (*.*)|*.*",
    )
}

fn pick_save_file_dialog(
    title: &str,
    filter: &str,
    initial_dir: &Path,
    default_filename: &str,
) -> Option<PathBuf> {
    let dir = if initial_dir.is_dir() {
        initial_dir.to_path_buf()
    } else {
        PathBuf::from(".")
    };
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.SaveFileDialog
$dlg.Title = $env:TP_SAVE_TITLE
$dlg.InitialDirectory = $env:TP_BK_DIR
$dlg.FileName = $env:TP_BK_FILE
$dlg.Filter = $env:TP_SAVE_FILTER
$dlg.FilterIndex = 1
$dlg.AddExtension = $true
$dlg.OverwritePrompt = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
  Write-Output $dlg.FileName
}
"#;
    let mut cmd = Command::new("powershell.exe");
    spawn_hidden(&mut cmd)
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("TP_SAVE_TITLE", title)
        .env("TP_SAVE_FILTER", filter)
        .env("TP_BK_DIR", dir.to_string_lossy().as_ref())
        .env("TP_BK_FILE", default_filename);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if chosen.is_empty() {
        None
    } else {
        Some(PathBuf::from(chosen))
    }
}

pub fn pick_json_backup_save_dialog(initial_dir: &Path, default_filename: &str) -> Option<PathBuf> {
    pick_save_file_dialog(
        "Xuất sao lưu cấu hình TPbrowser (Sạch API Key)",
        "TPbrowser Backup (*.json)|*.json|All Files (*.*)|*.*",
        initial_dir,
        default_filename,
    )
}

pub fn pick_bookmarks_html_save_dialog(initial_dir: &Path, default_filename: &str) -> Option<PathBuf> {
    pick_save_file_dialog(
        "Xuất Dấu trang TPbrowser (.html chuẩn Chrome/Edge/Zen)",
        "HTML Bookmarks (*.html)|*.html|All Files (*.*)|*.*",
        initial_dir,
        default_filename,
    )
}

pub fn copy_wallpaper_to_store(
    src: &Path,
    exe_dir: &Path,
    scope: &str,
    target_id: &str,
) -> Result<String, String> {
    if !src.is_file() {
        return Err("Tệp ảnh không tồn tại.".to_string());
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "avif" | "gif") {
        return Err("Chỉ hỗ trợ ảnh PNG, JPG, WebP, AVIF hoặc GIF.".to_string());
    }
    let meta = fs::metadata(src).map_err(|e| format!("Không đọc được kích thước tệp: {}", e))?;
    if meta.len() > 20 * 1024 * 1024 {
        return Err("Ảnh nền vượt quá giới hạn 20MB.".to_string());
    }
    let dir = exe_dir.join("user_data").join("wallpapers");
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục wallpapers: {}", e))?;

    let scope_clean: String = scope
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(16)
        .collect();
    let target_clean: String = target_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let prefix = if target_clean.is_empty() {
        if scope_clean.is_empty() { "custom".to_string() } else { scope_clean }
    } else {
        format!("{}_{}", scope_clean, target_clean)
    };
    let filename = format!("wp_{}_{}.{}", prefix, ts, ext);
    let dest = dir.join(&filename);
    fs::copy(src, &dest).map_err(|e| format!("Lỗi lưu ảnh nền: {}", e))?;
    Ok(filename)
}

fn unique_temp_path(prefix: &str, ext: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let clean_ext = extract_clean_ext(&format!("a.{}", ext));
    let suffix = if clean_ext.is_empty() {
        "bin".to_string()
    } else {
        clean_ext
    };
    env::temp_dir().join(format!("{}_{}_{}.{}", prefix, std::process::id(), ts, suffix))
}

fn download_url_via_curl(
    url: &str,
    referer: &str,
    dest: &Path,
    timeout_secs: u32,
) -> Result<(), String> {
    let valid_url = validate_http_url(url)?;
    let mut cmd = Command::new("curl.exe");
    spawn_hidden(&mut cmd)
        .arg("-fsSL")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("-A")
        .arg("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0");
    if let Ok(valid_ref) = validate_http_url(referer) {
        cmd.arg("-e").arg(valid_ref);
    }
    cmd.arg("-o").arg(dest).arg(&valid_url);
    let out = cmd
        .output()
        .map_err(|e| format!("Không chạy được curl.exe: {}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Tải thất bại (mã {:?})", out.status.code())
        } else {
            format!("Tải thất bại: {}", stderr)
        });
    }
    let meta = fs::metadata(dest).map_err(|_| "Không đọc được tệp vừa tải".to_string())?;
    if meta.len() == 0 {
        return Err("Tệp tải về rỗng (0 bytes)".to_string());
    }
    Ok(())
}

/// Wraps valid PNG bytes into a single-entry Windows .ico container (PNG-in-ICO, Vista+).
pub fn wrap_png_as_ico(png_bytes: &[u8]) -> Result<Vec<u8>, String> {
    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if png_bytes.len() < 24 || png_bytes[..8] != PNG_SIG || &png_bytes[12..16] != b"IHDR" {
        return Err("Dữ liệu nguồn không phải PNG hợp lệ để đóng gói ICO".to_string());
    }
    let w = u32::from_be_bytes([png_bytes[16], png_bytes[17], png_bytes[18], png_bytes[19]]);
    let h = u32::from_be_bytes([png_bytes[20], png_bytes[21], png_bytes[22], png_bytes[23]]);
    if w == 0 || h == 0 {
        return Err("Kích thước ảnh PNG không hợp lệ".to_string());
    }
    let b_w = if w >= 256 { 0u8 } else { w as u8 };
    let b_h = if h >= 256 { 0u8 } else { h as u8 };
    let size_u32 =
        u32::try_from(png_bytes.len()).map_err(|_| "Ảnh PNG quá lớn cho định dạng ICO".to_string())?;

    let mut ico = Vec::with_capacity(22 + png_bytes.len());
    // ICONDIR: reserved(2)=0, type(2)=1 (icon), count(2)=1
    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    // ICONDIRENTRY (16 bytes)
    ico.push(b_w);
    ico.push(b_h);
    ico.push(0); // color count
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&size_u32.to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes()); // image offset = 6 + 16
    ico.extend_from_slice(png_bytes);
    Ok(ico)
}

pub fn build_ffmpeg_image_args(
    src_path: &Path,
    dest_path: &Path,
    target_ext: &str,
    jpg_quality: u8,
) -> Vec<String> {
    let mut args = vec![
        "-y".to_string(),
        "-i".to_string(),
        src_path.to_string_lossy().to_string(),
    ];
    let q = jpg_quality.clamp(40, 100);
    match target_ext {
        "jpg" | "jpeg" => {
            // Map 40..100 to FFmpeg q:v 14..2
            let qv = (100u16.saturating_sub(q as u16) / 5).clamp(2, 14);
            args.push("-q:v".to_string());
            args.push(qv.to_string());
        }
        "webp" => {
            args.push("-c:v".to_string());
            args.push("libwebp".to_string());
            args.push("-quality".to_string());
            args.push(q.to_string());
        }
        "ico" => {
            args.push("-vf".to_string());
            args.push("scale=256:256:force_original_aspect_ratio=decrease,pad=256:256:(ow-iw)/2:(oh-ih)/2:color=0x00000000".to_string());
        }
        _ => {}
    }
    args.push(dest_path.to_string_lossy().to_string());
    args
}

pub fn build_ffmpeg_video_args(
    src_path: &Path,
    dest_path: &Path,
    target_ext: &str,
) -> Result<Vec<String>, String> {
    let mut args = vec![
        "-y".to_string(),
        "-i".to_string(),
        src_path.to_string_lossy().to_string(),
    ];
    match target_ext {
        "mp4" => {
            args.extend([
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "fast".into(),
                "-crf".into(),
                "22".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "192k".into(),
                "-movflags".into(),
                "+faststart".into(),
            ]);
        }
        "webm" => {
            args.extend([
                "-c:v".into(),
                "libvpx-vp9".into(),
                "-crf".into(),
                "30".into(),
                "-b:v".into(),
                "0".into(),
                "-c:a".into(),
                "libopus".into(),
                "-b:a".into(),
                "128k".into(),
            ]);
        }
        "gif" => {
            args.extend([
                "-vf".into(),
                "fps=15,scale='min(640,iw)':-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse".into(),
            ]);
        }
        "mp3" => {
            args.extend([
                "-vn".into(),
                "-c:a".into(),
                "libmp3lame".into(),
                "-q:a".into(),
                "2".into(),
            ]);
        }
        "m4a" => {
            args.extend([
                "-vn".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "192k".into(),
            ]);
        }
        other => return Err(format!("Định dạng video không hỗ trợ: {}", other)),
    }
    args.push(dest_path.to_string_lossy().to_string());
    Ok(args)
}

fn run_ffmpeg(ffmpeg_path: &str, args: &[String]) -> Result<(), String> {
    let mut cmd = Command::new(ffmpeg_path);
    spawn_hidden(&mut cmd).args(args);
    let out = cmd
        .output()
        .map_err(|e| format!("Không chạy được ffmpeg: {}", e))?;
    if !out.status.success() {
        let err_tail: String = String::from_utf8_lossy(&out.stderr)
            .lines()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(if err_tail.is_empty() {
            "FFmpeg chuyển đổi thất bại".to_string()
        } else {
            format!("FFmpeg lỗi: {}", err_tail)
        });
    }
    Ok(())
}

pub fn data_url_mime_ext(data_url: &str) -> String {
    let lower = data_url.trim().to_ascii_lowercase();
    if lower.starts_with("data:image/png") {
        "png".to_string()
    } else if lower.starts_with("data:image/jpeg") || lower.starts_with("data:image/jpg") {
        "jpg".to_string()
    } else if lower.starts_with("data:image/webp") {
        "webp".to_string()
    } else if lower.starts_with("data:image/gif") {
        "gif".to_string()
    } else if lower.starts_with("data:image/x-icon") || lower.starts_with("data:image/vnd.microsoft.icon") {
        "ico".to_string()
    } else {
        String::new()
    }
}

pub fn convert_and_save_image(
    source_url: &str,
    referer: &str,
    data_url: Option<&str>,
    dest_path: &Path,
    requested_fmt: &str,
    jpg_quality: u8,
    tools: &MediaToolsStatus,
) -> Result<(), String> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục đích: {}", e))?;
    }
    let dest_ext = dest_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if requested_fmt == "original" {
                extract_clean_ext(source_url)
            } else {
                requested_fmt.to_ascii_lowercase()
            }
        });
    let target_ext = if dest_ext == "jpeg" {
        "jpg".to_string()
    } else if dest_ext.is_empty() {
        "png".to_string()
    } else {
        dest_ext
    };

    let mut guards = TempPathGuard(Vec::new());
    let (src_bytes_opt, src_ext_guess) = if let Some(du) = data_url.filter(|s| !s.trim().is_empty()) {
        let bytes = screenshot::decode_data_url_png(du)?;
        let mime_ext = data_url_mime_ext(du);
        (Some(bytes), if mime_ext.is_empty() { "png".to_string() } else { mime_ext })
    } else {
        let orig_ext = extract_clean_ext(source_url);
        let tmp = unique_temp_path("tp_img_src", if orig_ext.is_empty() { "bin" } else { &orig_ext });
        guards.0.push(tmp.clone());
        download_url_via_curl(source_url, referer, &tmp, 45)?;
        let bytes = fs::read(&tmp).map_err(|e| format!("Không đọc được ảnh tạm: {}", e))?;
        (Some(bytes), orig_ext)
    };

    let src_bytes = src_bytes_opt.unwrap_or_default();
    if requested_fmt.eq_ignore_ascii_case("original")
        || (!src_ext_guess.is_empty() && src_ext_guess == target_ext)
    {
        fs::write(dest_path, &src_bytes)
            .map_err(|e| format!("Không ghi được file ảnh: {}", e))?;
        return Ok(());
    }

    if target_ext == "ico" {
        if let Some(ffmpeg) = &tools.ffmpeg_path {
            let tmp_in = unique_temp_path(
                "tp_img_ico_in",
                if src_ext_guess.is_empty() { "png" } else { &src_ext_guess },
            );
            guards.0.push(tmp_in.clone());
            fs::write(&tmp_in, &src_bytes)
                .map_err(|e| format!("Không ghi được file tạm: {}", e))?;
            let args = build_ffmpeg_image_args(&tmp_in, dest_path, "ico", jpg_quality);
            run_ffmpeg(ffmpeg, &args)?;
            return Ok(());
        }
        // Fallback: native PNG-in-ICO wrapper (or GDI+ -> PNG -> ICO)
        let png_bytes = if src_ext_guess == "png" {
            src_bytes
        } else {
            #[cfg(target_os = "windows")]
            {
                screenshot::process_captured_image(src_bytes, "png", None, None, false)?.bytes
            }
            #[cfg(not(target_os = "windows"))]
            {
                return Err("Cần ffmpeg.exe để chuyển định dạng ảnh này sang ICO".to_string());
            }
        };
        let ico = wrap_png_as_ico(&png_bytes)?;
        fs::write(dest_path, ico).map_err(|e| format!("Không ghi được file ICO: {}", e))?;
        return Ok(());
    }

    if let Some(ffmpeg) = &tools.ffmpeg_path {
        let tmp_in = unique_temp_path(
            "tp_img_conv_in",
            if src_ext_guess.is_empty() { "bin" } else { &src_ext_guess },
        );
        guards.0.push(tmp_in.clone());
        fs::write(&tmp_in, &src_bytes).map_err(|e| format!("Không ghi được file tạm: {}", e))?;
        let args = build_ffmpeg_image_args(&tmp_in, dest_path, &target_ext, jpg_quality);
        run_ffmpeg(ffmpeg, &args)?;
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    if matches!(target_ext.as_str(), "png" | "jpg") {
        screenshot::process_captured_image(src_bytes, &target_ext, None, Some(dest_path), false)?;
        return Ok(());
    }

    Err(format!(
        "Cần ffmpeg.exe để chuyển sang định dạng .{} (hoặc chọn PNG/JPG)",
        target_ext
    ))
}

pub fn copy_image_to_clipboard(
    source_url: &str,
    referer: &str,
    data_url: Option<&str>,
    tools: &MediaToolsStatus,
) -> Result<(), String> {
    let mut guards = TempPathGuard(Vec::new());
    let (src_bytes, src_ext_guess) = if let Some(du) = data_url.filter(|s| !s.trim().is_empty()) {
        let bytes = screenshot::decode_data_url_png(du)?;
        let mime_ext = data_url_mime_ext(du);
        (bytes, if mime_ext.is_empty() { "png".to_string() } else { mime_ext })
    } else {
        let orig_ext = extract_clean_ext(source_url);
        let tmp = unique_temp_path("tp_clip_src", if orig_ext.is_empty() { "bin" } else { &orig_ext });
        guards.0.push(tmp.clone());
        download_url_via_curl(source_url, referer, &tmp, 30)?;
        let bytes = fs::read(&tmp).map_err(|e| format!("Không đọc được ảnh tạm: {}", e))?;
        (bytes, orig_ext)
    };

    #[cfg(target_os = "windows")]
    {
        match screenshot::copy_image_bytes_to_clipboard(&src_bytes) {
            Ok(()) => return Ok(()),
            Err(first_err) => {
                if let Some(ffmpeg) = &tools.ffmpeg_path {
                    let tmp_in = unique_temp_path(
                        "tp_clip_in",
                        if src_ext_guess.is_empty() { "bin" } else { &src_ext_guess },
                    );
                    let tmp_png = unique_temp_path("tp_clip_out", "png");
                    guards.0.push(tmp_in.clone());
                    guards.0.push(tmp_png.clone());
                    if fs::write(&tmp_in, &src_bytes).is_ok() {
                        let args = build_ffmpeg_image_args(&tmp_in, &tmp_png, "png", 92);
                        if run_ffmpeg(ffmpeg, &args).is_ok() {
                            if let Ok(png_bytes) = fs::read(&tmp_png) {
                                return screenshot::copy_image_bytes_to_clipboard(&png_bytes);
                            }
                        }
                    }
                }
                return Err(first_err);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (src_bytes, src_ext_guess, tools);
        Err("Copy ảnh vào clipboard chỉ hỗ trợ trên Windows".to_string())
    }
}

pub fn convert_and_save_video(
    video_url: &str,
    page_url: &str,
    dest_path: &Path,
    requested_fmt: &str,
    tools: &MediaToolsStatus,
) -> Result<(), String> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục đích: {}", e))?;
    }
    let dest_ext = dest_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if requested_fmt == "original" {
                "mp4".to_string()
            } else {
                requested_fmt.to_ascii_lowercase()
            }
        });

    let mut guards = TempPathGuard(Vec::new());
    let is_stream = is_streaming_video_source(video_url, page_url);

    // Direct .m3u8 HLS stream can be handled directly by ffmpeg without yt-dlp
    if is_stream && video_url.to_ascii_lowercase().contains(".m3u8") {
        let ffmpeg = tools
            .ffmpeg_path
            .as_deref()
            .ok_or_else(|| "NEEDS_FFMPEG:Cần ffmpeg.exe để tải và chuyển đổi luồng HLS (.m3u8)".to_string())?;
        let valid_m3u8 = validate_http_url(video_url)?;
        if requested_fmt.eq_ignore_ascii_case("original") && dest_ext == "mp4" {
            let mut args = vec!["-y".into(), "-i".into(), valid_m3u8, "-c".into(), "copy".into()];
            args.push(dest_path.to_string_lossy().to_string());
            return run_ffmpeg(ffmpeg, &args);
        }
        let tmp_dl = unique_temp_path("tp_hls_src", "mp4");
        guards.0.push(tmp_dl.clone());
        let fetch_args = vec![
            "-y".into(),
            "-i".into(),
            valid_m3u8,
            "-c".into(),
            "copy".into(),
            tmp_dl.to_string_lossy().to_string(),
        ];
        run_ffmpeg(ffmpeg, &fetch_args)?;
        let conv_args = build_ffmpeg_video_args(&tmp_dl, dest_path, &dest_ext)?;
        return run_ffmpeg(ffmpeg, &conv_args);
    }

    if is_stream {
        let ytdlp = tools.ytdlp_path.as_deref().ok_or_else(|| {
            "NEEDS_YTDLP:Video từ nguồn stream (blob:/YouTube/TikTok/Facebook) cần yt-dlp.exe — mở Cài đặt để tải 1-click.".to_string()
        })?;
        let target_url = if validate_http_url(video_url).is_ok()
            && !video_url.to_ascii_lowercase().starts_with("blob:")
        {
            video_url.trim().to_string()
        } else {
            validate_http_url(page_url)?
        };

        let tmp_stem = unique_temp_path("tp_ytdlp_src", "mp4");
        let tmp_pattern = format!("{}.%(ext)s", tmp_stem.with_extension("").to_string_lossy());
        let mut cmd = Command::new(ytdlp);
        spawn_hidden(&mut cmd)
            .arg("--no-playlist")
            .arg("--no-warnings")
            .arg("-o")
            .arg(&tmp_pattern);
        if let Some(ffmpeg) = &tools.ffmpeg_path {
            if let Some(ff_dir) = Path::new(ffmpeg).parent() {
                cmd.arg("--ffmpeg-location").arg(ff_dir);
            }
        }
        cmd.arg(&target_url);
        let out = cmd
            .output()
            .map_err(|e| format!("Không chạy được yt-dlp.exe: {}", e))?;
        if !out.status.success() {
            let err_tail = String::from_utf8_lossy(&out.stderr)
                .lines()
                .rev()
                .take(3)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" | ");
            return Err(if err_tail.is_empty() {
                "yt-dlp không tải được video từ trang này".to_string()
            } else {
                format!("yt-dlp lỗi: {}", err_tail)
            });
        }
        // Locate downloaded temp file matching stem
        let parent_dir = tmp_stem.parent().unwrap_or_else(|| Path::new("."));
        let stem_prefix = tmp_stem
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("tp_ytdlp_src");
        let downloaded = fs::read_dir(parent_dir)
            .ok()
            .and_then(|entries| {
                entries
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .find(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.starts_with(stem_prefix))
                            .unwrap_or(false)
                    })
            })
            .ok_or_else(|| "Không tìm thấy tệp video tạm sau khi yt-dlp tải xong".to_string())?;
        guards.0.push(downloaded.clone());

        let dl_ext = downloaded
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if requested_fmt.eq_ignore_ascii_case("original") || dl_ext == dest_ext {
            fs::copy(&downloaded, dest_path)
                .map_err(|e| format!("Không lưu được file video: {}", e))?;
            return Ok(());
        }
        let ffmpeg = tools
            .ffmpeg_path
            .as_deref()
            .ok_or_else(|| "NEEDS_FFMPEG:Cần ffmpeg.exe để chuyển đổi định dạng video".to_string())?;
        let conv_args = build_ffmpeg_video_args(&downloaded, dest_path, &dest_ext)?;
        return run_ffmpeg(ffmpeg, &conv_args);
    }

    // Direct HTTP/HTTPS video URL
    let orig_ext = extract_clean_ext(video_url);
    let tmp_dl = unique_temp_path(
        "tp_vid_src",
        if orig_ext.is_empty() { "mp4" } else { &orig_ext },
    );
    guards.0.push(tmp_dl.clone());
    download_url_via_curl(video_url, page_url, &tmp_dl, 180)?;

    if requested_fmt.eq_ignore_ascii_case("original")
        || (!orig_ext.is_empty() && orig_ext == dest_ext)
    {
        fs::copy(&tmp_dl, dest_path)
            .map_err(|e| format!("Không lưu được file video: {}", e))?;
        return Ok(());
    }

    let ffmpeg = tools
        .ffmpeg_path
        .as_deref()
        .ok_or_else(|| "NEEDS_FFMPEG:Cần ffmpeg.exe để chuyển đổi định dạng video".to_string())?;
    let conv_args = build_ffmpeg_video_args(&tmp_dl, dest_path, &dest_ext)?;
    run_ffmpeg(ffmpeg, &conv_args)
}

pub fn install_portable_tool(tool: &str, exe_dir: &Path) -> Result<PathBuf, String> {
    let tools_dir = exe_dir.join("tools");
    fs::create_dir_all(&tools_dir)
        .map_err(|e| format!("Không tạo được thư mục tools: {}", e))?;
    match tool.trim().to_ascii_lowercase().as_str() {
        "ytdlp" | "yt-dlp" => {
            let final_path = tools_dir.join("yt-dlp.exe");
            let tmp_path = tools_dir.join("yt-dlp.exe.tmp");
            let _ = fs::remove_file(&tmp_path);
            let mut cmd = Command::new("curl.exe");
            spawn_hidden(&mut cmd).args([
                "-fL",
                "--retry",
                "2",
                "--max-time",
                "120",
                "-o",
                &tmp_path.to_string_lossy(),
                "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
            ]);
            let out = cmd
                .output()
                .map_err(|e| format!("Không chạy được curl.exe: {}", e))?;
            if !out.status.success() {
                let _ = fs::remove_file(&tmp_path);
                return Err("Không tải được yt-dlp.exe từ GitHub Releases".to_string());
            }
            let head = fs::read(&tmp_path).unwrap_or_default();
            if head.len() < 1_000_000 || &head[..2] != b"MZ" {
                let _ = fs::remove_file(&tmp_path);
                return Err("Tệp yt-dlp.exe tải về không hợp lệ".to_string());
            }
            let _ = fs::remove_file(&final_path);
            fs::rename(&tmp_path, &final_path)
                .map_err(|e| format!("Không lưu được yt-dlp.exe: {}", e))?;
            Ok(final_path)
        }
        "ffmpeg" => {
            let final_path = tools_dir.join("ffmpeg.exe");
            let tmp_zip = tools_dir.join("ffmpeg_portable.zip");
            let extract_dir = tools_dir.join("_ffmpeg_extract");
            let _ = fs::remove_file(&tmp_zip);
            let _ = fs::remove_dir_all(&extract_dir);
            let mut cmd = Command::new("curl.exe");
            spawn_hidden(&mut cmd).args([
                "-fL",
                "--retry",
                "2",
                "--max-time",
                "180",
                "-o",
                &tmp_zip.to_string_lossy(),
                "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
            ]);
            let out = cmd
                .output()
                .map_err(|e| format!("Không chạy được curl.exe: {}", e))?;
            if !out.status.success() {
                let _ = fs::remove_file(&tmp_zip);
                return Err("Không tải được ffmpeg portable".to_string());
            }
            let ps_script = r#"
Expand-Archive -Path $env:TP_FF_ZIP -DestinationPath $env:TP_FF_OUT -Force
$found = Get-ChildItem -Path $env:TP_FF_OUT -Filter 'ffmpeg.exe' -Recurse | Select-Object -First 1
if ($found) { Copy-Item -Force $found.FullName $env:TP_FF_DEST }
"#;
            let mut ps = Command::new("powershell.exe");
            spawn_hidden(&mut ps)
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps_script])
                .env("TP_FF_ZIP", &tmp_zip)
                .env("TP_FF_OUT", &extract_dir)
                .env("TP_FF_DEST", &final_path);
            let ps_out = ps
                .output()
                .map_err(|e| format!("Lỗi giải nén ffmpeg: {}", e))?;
            let _ = fs::remove_file(&tmp_zip);
            let _ = fs::remove_dir_all(&extract_dir);
            if !ps_out.status.success() || !final_path.is_file() {
                return Err("Không tìm thấy ffmpeg.exe trong gói giải nén".to_string());
            }
            Ok(final_path)
        }
        _ => Err("Công cụ không hỗ trợ".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_and_normalize_extensions_work() {
        assert_eq!(
            sanitize_media_filename("https://cdn.example.com/a:b*c/photo?x=1#y", "fallback"),
            "photo"
        );
        assert_eq!(sanitize_media_filename("   ...  ", "tp_image"), "tp_image");
        assert_eq!(
            normalize_target_ext(MediaKind::Image, "jpeg", "webp"),
            "jpg"
        );
        assert_eq!(
            normalize_target_ext(MediaKind::Image, "original", "webp"),
            "webp"
        );
        assert_eq!(
            normalize_target_ext(MediaKind::Video, "mp3", "mp4"),
            "mp3"
        );
        assert_eq!(
            normalize_target_ext(MediaKind::Video, "original", "webm"),
            "webm"
        );
    }

    #[test]
    fn validate_http_url_blocks_non_http_and_control_chars() {
        assert!(validate_http_url("https://example.com/a.mp4").is_ok());
        assert!(validate_http_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("https://example.com/a.mp4\n--flag").is_err());
    }

    #[test]
    fn wrap_png_as_ico_builds_valid_icondir_header() {
        // Minimal 1x1 PNG header + IHDR
        let mut fake_png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        fake_png.extend_from_slice(&13u32.to_be_bytes());
        fake_png.extend_from_slice(b"IHDR");
        fake_png.extend_from_slice(&32u32.to_be_bytes());
        fake_png.extend_from_slice(&32u32.to_be_bytes());
        fake_png.extend_from_slice(&[8, 6, 0, 0, 0]);
        let ico = wrap_png_as_ico(&fake_png).unwrap();
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 32);
        assert_eq!(ico[7], 32);
        assert_eq!(&ico[22..], fake_png.as_slice());
    }

    #[test]
    fn streaming_detection_catches_blob_m3u8_and_video_platforms() {
        assert!(is_streaming_video_source("blob:https://youtube.com/123", "https://youtube.com/watch?v=1"));
        assert!(is_streaming_video_source("https://cdn.site/live/index.m3u8?token=1", "https://site.com"));
        assert!(is_streaming_video_source("", "https://www.tiktok.com/@a/video/1"));
        assert!(!is_streaming_video_source("https://cdn.site/sample.mp4", "https://example.com/post"));
    }

    #[test]
    fn ffmpeg_args_cover_image_and_video_formats() {
        let img_args = build_ffmpeg_image_args(Path::new("a.webp"), Path::new("b.jpg"), "jpg", 90);
        assert!(img_args.contains(&"-q:v".to_string()));
        let vid_args = build_ffmpeg_video_args(Path::new("a.mp4"), Path::new("b.mp3"), "mp3").unwrap();
        assert!(vid_args.contains(&"-vn".to_string()));
        assert!(vid_args.contains(&"libmp3lame".to_string()));
    }

    #[test]
    fn classify_download_category_maps_media_and_docs() {
        assert_eq!(classify_download_category("banner.webp", ""), "image");
        assert_eq!(classify_download_category("clip.mp4", ""), "video");
        assert_eq!(classify_download_category("audio.mp3", ""), "audio");
        assert_eq!(classify_download_category("report.xlsx", ""), "doc");
        assert_eq!(classify_download_category("pack.zip", ""), "archive");
        assert_eq!(classify_download_category("setup.exe", ""), "app");
    }
}
