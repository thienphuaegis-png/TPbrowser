#![allow(dead_code)]

use std::{
    env, fs,
    path::{Component, Path, PathBuf},
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug)]
pub struct ProcessedScreenshot {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    pub saved_path: Option<String>,
    pub copied_to_clipboard: bool,
}

pub fn screenshots_dir() -> PathBuf {
    if let Some(profile) = env::var_os("USERPROFILE") {
        let base = PathBuf::from(profile);
        let pictures = base.join("Pictures");
        if pictures.exists() {
            return pictures.join("TPbrowser Screenshots");
        }
        return base.join("Downloads").join("TPbrowser Screenshots");
    }
    env::temp_dir().join("TPbrowser Screenshots")
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct SystemTimeWin {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> isize;
    fn GlobalLock(h_mem: isize) -> *mut std::ffi::c_void;
    fn GlobalUnlock(h_mem: isize) -> i32;
    fn GlobalFree(h_mem: isize) -> isize;
}

pub fn next_screenshot_filename(ext: &str) -> String {
    let clean_ext = if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        "jpg"
    } else {
        "png"
    };
    #[cfg(target_os = "windows")]
    {
        let mut st = SystemTimeWin {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        format!(
            "TPbrowser-{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}.{}",
            st.year, st.month, st.day, st.hour, st.minute, st.second, st.milliseconds, clean_ext
        )
    }
    #[cfg(not(target_os = "windows"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        format!("TPbrowser-{}.{}", ms, clean_ext)
    }
}

pub fn resolve_safe_save_path(
    raw: Option<&str>,
    default_dir: &Path,
    ext: &str,
) -> Result<PathBuf, String> {
    let clean_ext = if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        "jpg"
    } else {
        "png"
    };
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(default_dir.join(next_screenshot_filename(clean_ext)));
    };
    let candidate = PathBuf::from(raw);
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("Invalid save_path: parent traversal ('..') is not allowed".to_string());
    }
    let resolved = if candidate.is_absolute() {
        candidate
    } else {
        default_dir.join(candidate)
    };
    let with_ext = match resolved.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg") => {
            resolved
        }
        _ => resolved.with_extension(clean_ext),
    };
    Ok(with_ext)
}

pub fn clamp_capture_area(
    area: CaptureArea,
    img_width: u32,
    img_height: u32,
) -> Result<CaptureArea, String> {
    if img_width < 2 || img_height < 2 {
        return Err("Image dimensions too small".to_string());
    }
    let max_w = img_width as i32;
    let max_h = img_height as i32;
    let x0 = area.x.clamp(0, max_w - 1);
    let y0 = area.y.clamp(0, max_h - 1);
    let x1 = area.x.saturating_add(area.width).clamp(x0, max_w);
    let y1 = area.y.saturating_add(area.height).clamp(y0, max_h);
    let w = x1 - x0;
    let h = y1 - y0;
    if w < 2 || h < 2 {
        return Err("Selected capture area is too small".to_string());
    }
    Ok(CaptureArea {
        x: x0,
        y: y0,
        width: w,
        height: h,
    })
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return Err("Invalid base64 length".to_string());
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let mut vals = [0u8; 4];
        let mut pad = 0usize;
        for (i, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                if i < 2 {
                    return Err("Invalid base64 padding".to_string());
                }
                pad += 1;
                vals[i] = 0;
            } else {
                if pad > 0 {
                    return Err("Unexpected data after base64 padding".to_string());
                }
                vals[i] = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return Err("Invalid base64 character".to_string()),
                };
            }
        }
        out.push((vals[0] << 2) | (vals[1] >> 4));
        if pad < 2 {
            out.push((vals[1] << 4) | (vals[2] >> 2));
        }
        if pad == 0 {
            out.push((vals[2] << 6) | vals[3]);
        }
    }
    Ok(out)
}

pub fn decode_data_url_png(data_url: &str) -> Result<Vec<u8>, String> {
    let trimmed = data_url.trim();
    let payload = trimmed
        .split_once(",")
        .map(|(_, b64)| b64)
        .unwrap_or(trimmed);
    decode_base64(payload)
}

pub fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use std::ffi::c_void;
    use windows::Win32::System::Com::{IStream, STREAM_SEEK_SET};
    use windows_core::Interface;

    #[repr(C)]
    struct GdiplusStartupInput {
        gdiplus_version: u32,
        debug_event_callback: usize,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_PNG: Guid = Guid {
        data1: 0x557CF406,
        data2: 0x1A04,
        data3: 0x11D3,
        data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E],
    };

    const CLSID_JPEG: Guid = Guid {
        data1: 0x557CF401,
        data2: 0x1A04,
        data3: 0x11D3,
        data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E],
    };

    const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;

    #[link(name = "ole32")]
    extern "system" {
        fn CreateStreamOnHGlobal(
            hglobal: isize,
            f_delete_on_release: i32,
            ppstm: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "shlwapi")]
    extern "system" {
        fn SHCreateMemStream(p_init: *const u8, cb_init: u32) -> *mut c_void;
    }

    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdipCreateBitmapFromStream(stream: *mut c_void, bitmap: *mut *mut c_void) -> i32;
        fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
        fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
        fn GdipCloneBitmapAreaI(
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            format: i32,
            src_bitmap: *mut c_void,
            dst_bitmap: *mut *mut c_void,
        ) -> i32;
        fn GdipSaveImageToStream(
            image: *mut c_void,
            stream: *mut c_void,
            clsid_encoder: *const Guid,
            encoder_params: *const c_void,
        ) -> i32;
        fn GdipCreateHBITMAPFromBitmap(
            bitmap: *mut c_void,
            hbm_return: *mut isize,
            background: u32,
        ) -> i32;
        fn GdipDisposeImage(image: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn DeleteObject(ho: isize) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(u_format: u32, h_mem: isize) -> isize;
        fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
    }

    static GDIPLUS_INIT: OnceLock<Result<usize, String>> = OnceLock::new();

    fn ensure_gdiplus() -> Result<(), String> {
        let res = GDIPLUS_INIT.get_or_init(|| unsafe {
            let input = GdiplusStartupInput {
                gdiplus_version: 1,
                debug_event_callback: 0,
                suppress_background_thread: 0,
                suppress_external_codecs: 0,
            };
            let mut token: usize = 0;
            let status = GdiplusStartup(&mut token, &input, std::ptr::null_mut());
            if status == 0 {
                Ok(token)
            } else {
                Err(format!("GdiplusStartup failed with status {}", status))
            }
        });
        res.as_ref().map(|_| ()).map_err(Clone::clone)
    }

    pub fn create_memory_stream() -> Result<IStream, String> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { CreateStreamOnHGlobal(0, 1, &mut raw) };
        if hr != 0 || raw.is_null() {
            return Err(format!("CreateStreamOnHGlobal failed (0x{:08x})", hr));
        }
        Ok(unsafe { IStream::from_raw(raw) })
    }

    fn create_stream_from_bytes(bytes: &[u8]) -> Result<IStream, String> {
        let len = u32::try_from(bytes.len()).map_err(|_| "Screenshot buffer too large".to_string())?;
        let raw = unsafe { SHCreateMemStream(bytes.as_ptr(), len) };
        if raw.is_null() {
            return Err("SHCreateMemStream returned null".to_string());
        }
        Ok(unsafe { IStream::from_raw(raw) })
    }

    pub fn read_stream_bytes(stream: &IStream) -> Result<Vec<u8>, String> {
        unsafe {
            stream
                .Seek(0, STREAM_SEEK_SET, None)
                .map_err(|e| format!("IStream::Seek failed: {}", e))?;
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 65536];
        loop {
            let mut read_len = 0u32;
            let hr = unsafe {
                stream.Read(
                    buf.as_mut_ptr() as *mut c_void,
                    buf.len() as u32,
                    Some(&mut read_len),
                )
            };
            if hr.is_err() {
                return Err(format!("IStream::Read failed (0x{:08x})", hr.0));
            }
            if read_len == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read_len as usize]);
            if (read_len as usize) < buf.len() {
                break;
            }
        }
        Ok(out)
    }

    struct BitmapGuard(*mut c_void);
    impl Drop for BitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = GdipDisposeImage(self.0);
                }
            }
        }
    }

    fn copy_hbitmap_and_png_to_clipboard(hbitmap: isize, png_bytes: &[u8]) -> bool {
        const CF_BITMAP: u32 = 2;
        const GMEM_MOVEABLE: u32 = 0x0002;

        unsafe {
            if OpenClipboard(0) == 0 {
                return false;
            }
            EmptyClipboard();
            let set_bmp = SetClipboardData(CF_BITMAP, hbitmap);
            if set_bmp == 0 {
                CloseClipboard();
                return false;
            }
            // Also expose native "PNG" clipboard format for web apps/editors that prefer PNG alpha/bytes.
            if !png_bytes.is_empty() {
                let fmt_name: Vec<u16> = "PNG\0".encode_utf16().collect();
                let cf_png = RegisterClipboardFormatW(fmt_name.as_ptr());
                if cf_png != 0 {
                    let h_mem = GlobalAlloc(GMEM_MOVEABLE, png_bytes.len());
                    if h_mem != 0 {
                        let ptr = GlobalLock(h_mem);
                        if !ptr.is_null() {
                            std::ptr::copy_nonoverlapping(
                                png_bytes.as_ptr() as *const c_void,
                                ptr,
                                png_bytes.len(),
                            );
                            GlobalUnlock(h_mem);
                            if SetClipboardData(cf_png, h_mem) == 0 {
                                GlobalFree(h_mem);
                            }
                        } else {
                            GlobalFree(h_mem);
                        }
                    }
                }
            }
            CloseClipboard();
            true
        }
    }

    pub fn process_captured_image(
        raw_bytes: Vec<u8>,
        format: &str,
        area: Option<CaptureArea>,
        save_path: Option<&Path>,
        copy_clipboard: bool,
    ) -> Result<ProcessedScreenshot, String> {
        ensure_gdiplus()?;
        let src_stream = create_stream_from_bytes(&raw_bytes)?;
        let mut src_ptr: *mut c_void = std::ptr::null_mut();
        let st = unsafe { GdipCreateBitmapFromStream(src_stream.as_raw(), &mut src_ptr) };
        if st != 0 || src_ptr.is_null() {
            return Err(format!("GdipCreateBitmapFromStream failed ({})", st));
        }
        let src_guard = BitmapGuard(src_ptr);

        let mut width = 0u32;
        let mut height = 0u32;
        unsafe {
            let w_st = GdipGetImageWidth(src_guard.0, &mut width);
            let h_st = GdipGetImageHeight(src_guard.0, &mut height);
            if w_st != 0 || h_st != 0 {
                return Err("Failed to query captured image dimensions".to_string());
            }
        }

        let mut cropped_guard: Option<BitmapGuard> = None;
        let active_ptr = if let Some(raw_area) = area {
            let clamped = clamp_capture_area(raw_area, width, height)?;
            let mut dst_ptr: *mut c_void = std::ptr::null_mut();
            let c_st = unsafe {
                GdipCloneBitmapAreaI(
                    clamped.x,
                    clamped.y,
                    clamped.width,
                    clamped.height,
                    PIXEL_FORMAT_32BPP_ARGB,
                    src_guard.0,
                    &mut dst_ptr,
                )
            };
            if c_st != 0 || dst_ptr.is_null() {
                return Err(format!("GdipCloneBitmapAreaI failed ({})", c_st));
            }
            width = clamped.width as u32;
            height = clamped.height as u32;
            cropped_guard = Some(BitmapGuard(dst_ptr));
            dst_ptr
        } else {
            src_guard.0
        };

        let is_jpeg = format.eq_ignore_ascii_case("jpg") || format.eq_ignore_ascii_case("jpeg");
        let final_bytes = if cropped_guard.is_some() {
            let out_stream = create_memory_stream()?;
            let clsid = if is_jpeg { &CLSID_JPEG } else { &CLSID_PNG };
            let s_st = unsafe {
                GdipSaveImageToStream(active_ptr, out_stream.as_raw(), clsid, std::ptr::null())
            };
            if s_st != 0 {
                return Err(format!("GdipSaveImageToStream failed ({})", s_st));
            }
            read_stream_bytes(&out_stream)?
        } else {
            raw_bytes
        };

        let mut saved_path_out = None;
        if let Some(target) = save_path {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create screenshot directory: {}", e))?;
            }
            fs::write(target, &final_bytes)
                .map_err(|e| format!("Failed to write screenshot file: {}", e))?;
            saved_path_out = Some(target.to_string_lossy().to_string());
        }

        let mut copied = false;
        if copy_clipboard {
            let png_for_clip: Vec<u8> = if is_jpeg {
                let png_stream = create_memory_stream()?;
                let p_st = unsafe {
                    GdipSaveImageToStream(
                        active_ptr,
                        png_stream.as_raw(),
                        &CLSID_PNG,
                        std::ptr::null(),
                    )
                };
                if p_st == 0 {
                    read_stream_bytes(&png_stream).unwrap_or_default()
                } else {
                    Vec::new()
                }
            } else {
                final_bytes.clone()
            };

            let mut hbitmap: isize = 0;
            let hb_st = unsafe { GdipCreateHBITMAPFromBitmap(active_ptr, &mut hbitmap, 0xFF00_0000) };
            if hb_st == 0 && hbitmap != 0 {
                copied = copy_hbitmap_and_png_to_clipboard(hbitmap, &png_for_clip);
                if !copied {
                    unsafe {
                        let _ = DeleteObject(hbitmap);
                    }
                }
            }
        }

        let _keep_alive = &cropped_guard;
        Ok(ProcessedScreenshot {
            width,
            height,
            bytes: final_bytes,
            saved_path: saved_path_out,
            copied_to_clipboard: copied,
        })
    }

    pub fn copy_image_bytes_to_clipboard(raw_bytes: &[u8]) -> Result<(), String> {
        if raw_bytes.is_empty() {
            return Err("Dữ liệu ảnh trống".to_string());
        }
        ensure_gdiplus()?;
        let src_stream = create_stream_from_bytes(raw_bytes)?;
        let mut src_ptr: *mut c_void = std::ptr::null_mut();
        let st = unsafe { GdipCreateBitmapFromStream(src_stream.as_raw(), &mut src_ptr) };
        if st != 0 || src_ptr.is_null() {
            return Err(format!("GdipCreateBitmapFromStream failed ({})", st));
        }
        let src_guard = BitmapGuard(src_ptr);

        let png_for_clip: Vec<u8> = if raw_bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
            raw_bytes.to_vec()
        } else {
            let png_stream = create_memory_stream()?;
            let p_st = unsafe {
                GdipSaveImageToStream(
                    src_guard.0,
                    png_stream.as_raw(),
                    &CLSID_PNG,
                    std::ptr::null(),
                )
            };
            if p_st == 0 {
                read_stream_bytes(&png_stream).unwrap_or_default()
            } else {
                Vec::new()
            }
        };

        let mut hbitmap: isize = 0;
        let hb_st = unsafe { GdipCreateHBITMAPFromBitmap(src_guard.0, &mut hbitmap, 0xFF00_0000) };
        if hb_st != 0 || hbitmap == 0 {
            return Err(format!("GdipCreateHBITMAPFromBitmap failed ({})", hb_st));
        }
        let copied = copy_hbitmap_and_png_to_clipboard(hbitmap, &png_for_clip);
        if !copied {
            unsafe {
                let _ = DeleteObject(hbitmap);
            }
            return Err("Không mở được Windows Clipboard".to_string());
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win::{copy_image_bytes_to_clipboard, create_memory_stream, process_captured_image, read_stream_bytes};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_safe_save_path_rejects_traversal_and_adds_extension() {
        let base = Path::new(r"C:\Users\test\Pictures\TPbrowser Screenshots");
        assert!(resolve_safe_save_path(Some("../escape.png"), base, "png").is_err());

        let default_p = resolve_safe_save_path(None, base, "png").unwrap();
        assert!(default_p.starts_with(base));
        assert_eq!(default_p.extension().and_then(|e| e.to_str()), Some("png"));

        let custom = resolve_safe_save_path(Some("capture_demo"), base, "jpg").unwrap();
        assert_eq!(custom, base.join("capture_demo.jpg"));
    }

    #[test]
    fn clamp_capture_area_bounds_and_rejects_tiny_regions() {
        let clamped = clamp_capture_area(
            CaptureArea {
                x: -10,
                y: 20,
                width: 500,
                height: 300,
            },
            400,
            250,
        )
        .unwrap();
        assert_eq!(
            clamped,
            CaptureArea {
                x: 0,
                y: 20,
                width: 400,
                height: 230,
            }
        );
        assert!(clamp_capture_area(
            CaptureArea {
                x: 10,
                y: 10,
                width: 1,
                height: 20,
            },
            400,
            250,
        )
        .is_err());
    }

    #[test]
    fn encode_and_decode_base64_roundtrip() {
        assert_eq!(encode_base64(b"TP"), "VFA=");
        assert_eq!(encode_base64(b"TPb"), "VFBi");
        assert_eq!(decode_base64("VFA=").unwrap(), b"TP");
        assert_eq!(decode_base64("VFBi").unwrap(), b"TPb");
        assert_eq!(
            decode_data_url_png("data:image/png;base64,VFBi").unwrap(),
            b"TPb"
        );
        assert!(decode_base64("bad!").is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn gdiplus_decodes_and_crops_png_bytes() {
        // Minimal valid 4x4 RGBA PNG
        let png_4x4: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x08, 0x06, 0x00, 0x00,
            0x00, 0xA9, 0xF1, 0x9E, 0x7E, 0x00, 0x00, 0x00, 0x13, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x84, 0x18, 0x54, 0x18, 0x00, 0x00, 0x2F,
            0x67, 0x03, 0xFC, 0x39, 0x09, 0x33, 0xC6, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
            0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        let res = process_captured_image(
            png_4x4.to_vec(),
            "png",
            Some(CaptureArea {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            }),
            None,
            false,
        )
        .unwrap();
        assert_eq!((res.width, res.height), (2, 2));
        assert!(res.bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]));
    }
}
