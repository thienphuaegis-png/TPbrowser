#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::json_mini::{parse_json, JsonVal};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnpackedExtensionEntry {
    pub path: String,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct ExtensionManifestInfo {
    pub dir_name: String,
    pub folder_path: String,
    pub name: String,
    pub version: String,
    pub desc: String,
    pub popup_path: String,
    pub options_path: String,
    pub popup_width: u32,
    pub popup_height: u32,
    pub icon_data_url: String,
    pub source: String,
    pub store_id: String,
    pub manifest_version: u64,
    pub permissions: Vec<String>,
    pub compat_warnings: Vec<String>,
}

pub fn is_valid_chromium_ext_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'a'..=b'p'))
}

/// Parse a Chrome Web Store URL, Microsoft Edge Add-ons URL, `chrome:<id>`, `edge:<id>`,
/// or a raw 32-character Chromium extension ID (`a`..`p`).
pub fn parse_store_extension_input(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();

    if let Some(rest) = lower.strip_prefix("edge:") {
        let id = rest.trim();
        if is_valid_chromium_ext_id(id) {
            return Some(("edge".to_string(), id.to_string()));
        }
    }
    if let Some(rest) = lower.strip_prefix("chrome:") {
        let id = rest.trim();
        if is_valid_chromium_ext_id(id) {
            return Some(("chrome".to_string(), id.to_string()));
        }
    }

    if is_valid_chromium_ext_id(&lower) {
        return Some(("chrome".to_string(), lower));
    }

    let store = if lower.contains("microsoftedge.microsoft.com") {
        "edge"
    } else if lower.contains("chromewebstore.google.com") || lower.contains("chrome.google.com/webstore") {
        "chrome"
    } else {
        return None;
    };

    let without_query = lower.split(&['?', '#'][..]).next().unwrap_or("");
    for seg in without_query.split('/').rev() {
        let clean = seg.trim();
        if is_valid_chromium_ext_id(clean) {
            return Some((store.to_string(), clean.to_string()));
        }
    }
    None
}

pub fn build_store_crx_url(store: &str, ext_id: &str) -> String {
    if store == "edge" {
        format!(
            "https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&prod=chromiumcrx&prodchannel=&x=id%3D{}%26installsource%3Dondemand%26uc",
            ext_id
        )
    } else {
        format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=131.0.6778.204&acceptformat=crx2,crx3&x=id%3D{}%26installsource%3Dondemand%26uc",
            ext_id
        )
    }
}

/// Strip CRX2/CRX3 header (or pass through plain ZIP) so the returned slice starts with `PK\x03\x04`.
pub fn extract_zip_slice_from_crx(bytes: &[u8]) -> Result<&[u8], String> {
    if bytes.len() < 4 {
        return Err("Tệp mở rộng quá nhỏ hoặc bị hỏng.".to_string());
    }
    if &bytes[0..4] == b"PK\x03\x04" {
        return Ok(bytes);
    }
    if &bytes[0..4] == b"Cr24" {
        if bytes.len() < 12 {
            return Err("Header CRX không hợp lệ.".to_string());
        }
        let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let offset = match version {
            2 => {
                if bytes.len() < 16 {
                    return Err("Header CRX2 bị thiếu độ dài.".to_string());
                }
                let pk_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
                let sig_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
                16usize.saturating_add(pk_len).saturating_add(sig_len)
            }
            3 => {
                let hdr_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
                12usize.saturating_add(hdr_len)
            }
            _ => {
                return Err(format!("Phiên bản CRX {} chưa được hỗ trợ.", version));
            }
        };
        if offset + 4 <= bytes.len() && &bytes[offset..offset + 4] == b"PK\x03\x04" {
            return Ok(&bytes[offset..]);
        }
        if let Some(pos) = bytes.windows(4).position(|w| w == b"PK\x03\x04") {
            return Ok(&bytes[pos..]);
        }
        return Err("Không tìm thấy dữ liệu ZIP bên trong file CRX.".to_string());
    }
    Err("Định dạng tệp không phải .crx hoặc .zip hợp lệ.".to_string())
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn resolve_i18n_msg(root: &Path, default_locale: &str, raw: &str) -> String {
    let trimmed = raw.trim();
    if !(trimmed.starts_with("__MSG_") && trimmed.ends_with("__") && trimmed.len() > 8) {
        return trimmed.to_string();
    }
    let key = &trimmed[6..trimmed.len() - 2];
    let mut candidates = vec!["vi", "en", "en_US", "en_GB"];
    if !default_locale.is_empty() && !candidates.contains(&default_locale) {
        candidates.insert(0, default_locale);
    }
    for loc in candidates {
        let msg_path = root.join("_locales").join(loc).join("messages.json");
        let Ok(raw_msg) = fs::read_to_string(msg_path) else {
            continue;
        };
        let Ok(JsonVal::Obj(entries)) = parse_json(&raw_msg) else {
            continue;
        };
        for (k, v) in entries {
            if k.eq_ignore_ascii_case(key) {
                if let Some(m) = v.get("message").and_then(JsonVal::as_str) {
                    if !m.trim().is_empty() {
                        return m.trim().to_string();
                    }
                }
            }
        }
    }
    trimmed.to_string()
}

fn pick_best_icon_data_url(root: &Path, manifest: &JsonVal) -> String {
    let icons_obj = manifest
        .get("icons")
        .or_else(|| manifest.get("action").and_then(|a| a.get("default_icon")))
        .or_else(|| manifest.get("browser_action").and_then(|a| a.get("default_icon")));

    let rel_path = match icons_obj {
        Some(JsonVal::Str(s)) => Some(s.trim().to_string()),
        Some(JsonVal::Obj(map)) => {
            let preferred = ["48", "32", "64", "128", "16"];
            let mut found = None;
            for size in preferred {
                if let Some((_, val)) = map.iter().find(|(k, _)| k == size) {
                    if let Some(s) = val.as_str() {
                        found = Some(s.trim().to_string());
                        break;
                    }
                }
            }
            if found.is_none() {
                found = map.iter().find_map(|(_, v)| v.as_str().map(|s| s.trim().to_string()));
            }
            found
        }
        _ => None,
    };

    let Some(rel) = rel_path else {
        return String::new();
    };
    let clean_rel = rel.trim_start_matches('/').replace('/', std::path::MAIN_SEPARATOR_STR);
    let icon_path = root.join(clean_rel);
    let Ok(bytes) = fs::read(&icon_path) else {
        return String::new();
    };
    if bytes.is_empty() || bytes.len() > 160 * 1024 {
        return String::new();
    }
    let ext = icon_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "image/png",
    };
    format!("data:{};base64,{}", mime, encode_base64(&bytes))
}

fn extract_css_px_value(raw: &str, key: &str) -> Option<u32> {
    let idx = raw.find(key)?;
    let after = &raw[idx + key.len()..];
    let colon_pos = after.find(':')?;
    let val_part = after[colon_pos + 1..].trim_start();
    let digits: String = val_part.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let after_digits = &val_part[digits.len()..];
    if !after_digits.trim_start().to_ascii_lowercase().starts_with("px") {
        return None;
    }
    digits.parse::<u32>().ok()
}

fn detect_popup_dimensions(dir: &Path, popup_path: &str) -> (u32, u32) {
    if popup_path.trim().is_empty() {
        return (0, 0);
    }
    let clean_rel = popup_path.trim().trim_start_matches('/');
    let full = dir.join(clean_rel);
    let Ok(html) = fs::read_to_string(&full) else {
        return (0, 0);
    };
    let lower = html.to_ascii_lowercase();
    let w = extract_css_px_value(&lower, "--popup-width")
        .or_else(|| extract_css_px_value(&lower, "width"))
        .filter(|&v| (280..=800).contains(&v))
        .unwrap_or(0);
    let h = extract_css_px_value(&lower, "--popup-height")
        .or_else(|| extract_css_px_value(&lower, "height"))
        .filter(|&v| (200..=720).contains(&v))
        .unwrap_or(0);
    (w, h)
}

pub fn read_extension_manifest(dir: &Path, source_override: Option<&str>) -> Option<ExtensionManifestInfo> {
    let manifest_path = dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path).ok()?;
    let parsed = parse_json(&raw).ok()?;
    let dir_name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "extension".to_string());

    let default_locale = parsed
        .get("default_locale")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .trim();

    let raw_name = parsed.get("name").and_then(JsonVal::as_str).unwrap_or("").trim();
    let resolved_name = resolve_i18n_msg(dir, default_locale, raw_name);
    let friendly_name = if resolved_name.is_empty() || resolved_name.starts_with("__MSG_") {
        if dir_name.to_ascii_lowercase().contains("ubo") {
            "uBlock Origin Lite + ABPVN".to_string()
        } else {
            dir_name.clone()
        }
    } else if dir_name.to_ascii_lowercase().contains("ubo") {
        "uBlock Origin Lite + ABPVN".to_string()
    } else {
        resolved_name
    };

    let raw_desc = parsed
        .get("description")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .trim();
    let resolved_desc = resolve_i18n_msg(dir, default_locale, raw_desc);
    let desc = if dir_name.to_ascii_lowercase().contains("ubo") {
        "Khiên chặn quảng cáo 3 lớp".to_string()
    } else if resolved_desc.starts_with("__MSG_") {
        String::new()
    } else {
        resolved_desc
    };

    let version = parsed
        .get("version")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let manifest_version = parsed
        .get("manifest_version")
        .and_then(JsonVal::as_u64)
        .unwrap_or(3);

    let mut popup_path = parsed
        .get("action")
        .or_else(|| parsed.get("browser_action"))
        .and_then(|a| a.get("default_popup"))
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if popup_path.is_empty() && dir.join("popup.html").exists() {
        popup_path = "popup.html".to_string();
    }

    let mut options_path = parsed
        .get("options_ui")
        .and_then(|o| o.get("page"))
        .or_else(|| parsed.get("options_page"))
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if options_path.is_empty() && dir.join("dashboard.html").exists() {
        options_path = "dashboard.html".to_string();
    }

    let meta_raw = fs::read_to_string(dir.join(".tp_ext_meta.json")).ok();
    let meta_val = meta_raw.as_deref().and_then(|s| parse_json(s).ok());
    let mut source = source_override
        .map(|s| s.to_string())
        .or_else(|| {
            meta_val
                .as_ref()
                .and_then(|v| v.get("source").and_then(JsonVal::as_str).map(|s| s.to_string()))
        })
        .unwrap_or_else(|| {
            if dir_name.to_ascii_lowercase().contains("ubo") {
                "builtin".to_string()
            } else {
                "archive".to_string()
            }
        });
    if dir_name.to_ascii_lowercase().contains("ubo") && source == "archive" {
        source = "builtin".to_string();
    }
    let store_id = meta_val
        .as_ref()
        .and_then(|v| v.get("store_id").and_then(JsonVal::as_str).map(|s| s.to_string()))
        .unwrap_or_default();

    let (popup_width, popup_height) = detect_popup_dimensions(dir, &popup_path);
    let icon_data_url = pick_best_icon_data_url(dir, &parsed);
    let mut permissions: Vec<String> = Vec::new();
    if let Some(arr) = parsed.get("permissions").and_then(JsonVal::as_arr) {
        for item in arr {
            if let Some(s) = item.as_str() {
                let p = s.trim();
                if !p.is_empty() && !permissions.iter().any(|x| x == p) {
                    permissions.push(p.to_string());
                }
            }
        }
    }
    if let Some(host_arr) = parsed.get("host_permissions").and_then(JsonVal::as_arr) {
        if !host_arr.is_empty() {
            permissions.push(format!("hosts ({})", host_arr.len()));
        }
    }

    let mut compat_warnings: Vec<String> = Vec::new();
    if parsed.get("commands").is_some() {
        compat_warnings.push("Phím tắt extension (commands) không tự kích hoạt trong WebView2 — hãy mở qua Sidebar/Ctrl+K.".to_string());
    }
    if parsed.get("side_panel").is_some() || permissions.iter().any(|p| p == "sidePanel") {
        compat_warnings.push("sidePanel API không có sẵn trên WebView2 (hãy dùng Popup hoặc Mở thành Tab).".to_string());
    }
    if permissions.iter().any(|p| p == "offscreen") {
        compat_warnings.push("offscreen API có thể bị hạn chế một phần trên WebView2.".to_string());
    }
    if permissions.iter().any(|p| p == "identity" || p == "tabGroups") {
        compat_warnings.push("API identity/tabGroups của Chrome không hoạt động đầy đủ trên WebView2.".to_string());
    }

    Some(ExtensionManifestInfo {
        dir_name,
        folder_path: dir.to_string_lossy().to_string(),
        name: friendly_name,
        version,
        desc,
        popup_path,
        options_path,
        popup_width,
        popup_height,
        icon_data_url,
        source,
        store_id,
        manifest_version,
        permissions,
        compat_warnings,
    })
}

pub fn scan_extension_dir(ext_dir: &Path) -> Vec<ExtensionManifestInfo> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(ext_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let dir_name = entry.file_name().to_string_lossy().to_string();
        if dir_name.starts_with('.') {
            continue;
        }
        if let Some(info) = read_extension_manifest(&path, None) {
            out.push(info);
        }
    }
    out
}

fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn sanitize_folder_slug(raw: &str) -> String {
    let mut slug: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    while slug.contains("__") {
        slug = slug.replace("__", "_");
    }
    slug.trim_matches('_').chars().take(48).collect()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn find_manifest_root(unpack_dir: &Path) -> Option<PathBuf> {
    if unpack_dir.join("manifest.json").exists() {
        return Some(unpack_dir.to_path_buf());
    }
    let entries: Vec<PathBuf> = fs::read_dir(unpack_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    if entries.len() == 1 && entries[0].join("manifest.json").exists() {
        return Some(entries[0].clone());
    }
    for sub in entries {
        if sub.join("manifest.json").exists() {
            return Some(sub);
        }
    }
    None
}

fn extract_zip_file_to_dir(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let _ = fs::create_dir_all(dest_dir);
    let tar_res = Command::new("tar.exe")
        .arg("-xf")
        .arg(zip_path)
        .arg("-C")
        .arg(dest_dir)
        .output();
    if let Ok(out) = tar_res {
        if out.status.success() {
            return Ok(());
        }
    }
    let ps_cmd = format!(
        "Expand-Archive -LiteralPath {} -DestinationPath {} -Force",
        ps_single_quote(&zip_path.to_string_lossy()),
        ps_single_quote(&dest_dir.to_string_lossy())
    );
    let ps_out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &ps_cmd])
        .output()
        .map_err(|e| format!("Không chạy được bộ giải nén: {}", e))?;
    if !ps_out.status.success() {
        let err = String::from_utf8_lossy(&ps_out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Giải nén gói extension thất bại.".to_string()
        } else {
            err
        });
    }
    Ok(())
}

pub fn install_extension_from_archive(
    archive_path: &Path,
    extensions_dir: &Path,
    source: &str,
    store_id: &str,
) -> Result<ExtensionManifestInfo, String> {
    let bytes = fs::read(archive_path)
        .map_err(|e| format!("Không đọc được tệp {}: {}", archive_path.display(), e))?;
    let zip_slice = extract_zip_slice_from_crx(&bytes)?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let work_dir = std::env::temp_dir().join(format!("tpbrowser_ext_{}_{}", std::process::id(), stamp));
    let unpack_dir = work_dir.join("unpacked");
    let zip_tmp = work_dir.join("payload.zip");
    fs::create_dir_all(&unpack_dir).map_err(|e| e.to_string())?;
    fs::write(&zip_tmp, zip_slice).map_err(|e| {
        let _ = fs::remove_dir_all(&work_dir);
        e.to_string()
    })?;

    if let Err(err) = extract_zip_file_to_dir(&zip_tmp, &unpack_dir) {
        let _ = fs::remove_dir_all(&work_dir);
        return Err(err);
    }

    let Some(ext_root) = find_manifest_root(&unpack_dir) else {
        let _ = fs::remove_dir_all(&work_dir);
        return Err("Gói extension không chứa manifest.json hợp lệ.".to_string());
    };

    let Some(preview) = read_extension_manifest(&ext_root, Some(source)) else {
        let _ = fs::remove_dir_all(&work_dir);
        return Err("Không đọc được manifest.json trong gói extension.".to_string());
    };

    let raw_slug = if !store_id.is_empty() {
        store_id.to_string()
    } else {
        let stem = archive_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&preview.name);
        let cleaned = sanitize_folder_slug(stem);
        if cleaned.is_empty() {
            format!("ext_{}", stamp)
        } else {
            cleaned
        }
    };

    let _ = fs::create_dir_all(extensions_dir);
    let target_dir = extensions_dir.join(&raw_slug);
    let backup_dir = extensions_dir.join(format!(".bak_{}_{}", raw_slug, stamp));
    let had_existing = target_dir.exists();
    if had_existing {
        if let Err(err) = fs::rename(&target_dir, &backup_dir) {
            let _ = fs::remove_dir_all(&work_dir);
            return Err(format!(
                "Thư mục extension đang được WebView2 giữ khóa ({}). Hãy bấm Tắt/Gỡ rồi thử cài lại: {}",
                target_dir.display(),
                err
            ));
        }
    }
    if let Err(err) = copy_dir_recursive(&ext_root, &target_dir) {
        let _ = fs::remove_dir_all(&target_dir);
        if had_existing && backup_dir.exists() {
            let _ = fs::rename(&backup_dir, &target_dir);
        }
        let _ = fs::remove_dir_all(&work_dir);
        return Err(format!("Không thể chép extension vào thư mục cài đặt: {}", err));
    }
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }

    let meta_json = JsonVal::obj(vec![
        ("source", JsonVal::Str(source.to_string())),
        ("store_id", JsonVal::Str(store_id.to_string())),
        ("installed_at", JsonVal::Num(stamp as f64)),
    ])
    .to_json();
    let _ = fs::write(target_dir.join(".tp_ext_meta.json"), meta_json);
    let _ = fs::remove_dir_all(&work_dir);

    read_extension_manifest(&target_dir, Some(source))
        .ok_or_else(|| "Cài đặt xong nhưng không đọc lại được manifest.json.".to_string())
}

fn download_store_crx_temp(store: &str, ext_id: &str) -> Result<PathBuf, String> {
    if !is_valid_chromium_ext_id(ext_id) {
        return Err("Extension ID không hợp lệ (cần đúng 32 ký tự a-p).".to_string());
    }
    let crx_url = build_store_crx_url(store, ext_id);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp_crx = std::env::temp_dir().join(format!("tp_store_{}_{}.crx", ext_id, stamp));

    let out = Command::new("curl.exe")
        .args([
            "-fsSL",
            "--max-time",
            "45",
            "-A",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            "-o",
        ])
        .arg(&tmp_crx)
        .arg(&crx_url)
        .output()
        .map_err(|e| format!("Không chạy được curl.exe: {}", e))?;

    if !out.status.success() {
        let _ = fs::remove_file(&tmp_crx);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Không tải được gói CRX từ Store (extension có thể bị giới hạn vùng hoặc không hỗ trợ CRX).".to_string()
        } else {
            format!("Lỗi tải từ Store: {}", stderr)
        });
    }
    Ok(tmp_crx)
}

pub fn compare_ext_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<u64> = a
        .split('.')
        .map(|s| s.trim().parse::<u64>().unwrap_or(0))
        .collect();
    let pb: Vec<u64> = b
        .split('.')
        .map(|s| s.trim().parse::<u64>().unwrap_or(0))
        .collect();
    let max_len = pa.len().max(pb.len());
    for idx in 0..max_len {
        let va = *pa.get(idx).unwrap_or(&0);
        let vb = *pb.get(idx).unwrap_or(&0);
        match va.cmp(&vb) {
            std::cmp::Ordering::Equal => continue,
            non_eq => return non_eq,
        }
    }
    std::cmp::Ordering::Equal
}

/// Kiểm tra phiên bản mới nhất trên Chrome Web Store / Edge Add-ons.
/// Trả về `Ok(Some(remote_version))` nếu bản Store mới hơn `current_version`.
pub fn check_store_extension_update(
    store: &str,
    ext_id: &str,
    current_version: &str,
) -> Result<Option<String>, String> {
    let tmp_crx = download_store_crx_temp(store, ext_id)?;
    let bytes = match fs::read(&tmp_crx) {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_file(&tmp_crx);
            return Err(e.to_string());
        }
    };
    let _ = fs::remove_file(&tmp_crx);
    let zip_slice = extract_zip_slice_from_crx(&bytes)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let work_dir = std::env::temp_dir().join(format!("tp_verchk_{}_{}", ext_id, stamp));
    let zip_tmp = work_dir.join("payload.zip");
    let unpack_dir = work_dir.join("out");
    fs::create_dir_all(&unpack_dir).map_err(|e| e.to_string())?;
    fs::write(&zip_tmp, zip_slice).map_err(|e| {
        let _ = fs::remove_dir_all(&work_dir);
        e.to_string()
    })?;
    let res = extract_zip_file_to_dir(&zip_tmp, &unpack_dir);
    if let Err(err) = res {
        let _ = fs::remove_dir_all(&work_dir);
        return Err(err);
    }
    let remote_ver = find_manifest_root(&unpack_dir)
        .and_then(|root| fs::read_to_string(root.join("manifest.json")).ok())
        .and_then(|raw| parse_json(&raw).ok())
        .and_then(|v| v.get("version").and_then(JsonVal::as_str).map(|s| s.trim().to_string()))
        .unwrap_or_default();
    let _ = fs::remove_dir_all(&work_dir);
    if !remote_ver.is_empty()
        && compare_ext_versions(&remote_ver, current_version) == std::cmp::Ordering::Greater
    {
        Ok(Some(remote_ver))
    } else {
        Ok(None)
    }
}

pub fn download_and_install_store_extension(
    store: &str,
    ext_id: &str,
    extensions_dir: &Path,
) -> Result<ExtensionManifestInfo, String> {
    let tmp_crx = download_store_crx_temp(store, ext_id)?;

    let source_label = if store == "edge" {
        "store_edge"
    } else {
        "store_chrome"
    };
    let res = install_extension_from_archive(&tmp_crx, extensions_dir, source_label, ext_id);
    let _ = fs::remove_file(&tmp_crx);
    res
}

pub fn pick_extension_folder_dialog() -> Option<PathBuf> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.FolderBrowserDialog
$dlg.Description = 'Chọn thư mục chứa manifest.json của Extension tự tạo'
$dlg.ShowNewFolderButton = $false
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
  Write-Output $dlg.SelectedPath
}
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}

pub fn pick_extension_archive_dialog() -> Option<PathBuf> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = 'Chọn tệp Extension (.crx hoặc .zip)'
$dlg.Filter = 'Extension Packages (*.crx;*.zip)|*.crx;*.zip|All Files (*.*)|*.*'
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
  Write-Output $dlg.FileName
}
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chrome_and_edge_store_urls_and_raw_ids() {
        assert_eq!(
            parse_store_extension_input(
                "https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh?hl=vi"
            ),
            Some(("chrome".to_string(), "ddkjiahejlhfcafbddmgiahcphecmpfh".to_string()))
        );
        assert_eq!(
            parse_store_extension_input(
                "https://microsoftedge.microsoft.com/addons/detail/immersive-translate/amkbmndfnliijdhojkpoglbnaaahippg"
            ),
            Some(("edge".to_string(), "amkbmndfnliijdhojkpoglbnaaahippg".to_string()))
        );
        assert_eq!(
            parse_store_extension_input("edge:amkbmndfnliijdhojkpoglbnaaahippg"),
            Some(("edge".to_string(), "amkbmndfnliijdhojkpoglbnaaahippg".to_string()))
        );
        assert_eq!(
            parse_store_extension_input("cjpalhdlnbpafiamejdnhcphjbkeiagm"),
            Some(("chrome".to_string(), "cjpalhdlnbpafiamejdnhcphjbkeiagm".to_string()))
        );
        assert_eq!(parse_store_extension_input("https://example.com/not-an-ext"), None);
    }

    #[test]
    fn extracts_zip_payload_from_crx2_crx3_and_plain_zip() {
        let plain = b"PK\x03\x04hello_zip";
        assert_eq!(extract_zip_slice_from_crx(plain).unwrap(), plain);

        let mut crx3 = Vec::new();
        crx3.extend_from_slice(b"Cr24");
        crx3.extend_from_slice(&3u32.to_le_bytes());
        crx3.extend_from_slice(&4u32.to_le_bytes());
        crx3.extend_from_slice(b"ABCD");
        crx3.extend_from_slice(b"PK\x03\x04zip_body");
        assert_eq!(extract_zip_slice_from_crx(&crx3).unwrap(), b"PK\x03\x04zip_body");

        let mut crx2 = Vec::new();
        crx2.extend_from_slice(b"Cr24");
        crx2.extend_from_slice(&2u32.to_le_bytes());
        crx2.extend_from_slice(&2u32.to_le_bytes());
        crx2.extend_from_slice(&3u32.to_le_bytes());
        crx2.extend_from_slice(b"PK");
        crx2.extend_from_slice(b"SIG");
        crx2.extend_from_slice(b"PK\x03\x04crx2_body");
        assert_eq!(extract_zip_slice_from_crx(&crx2).unwrap(), b"PK\x03\x04crx2_body");

        assert!(extract_zip_slice_from_crx(b"not_a_crx_file").is_err());
    }

    #[test]
    fn reads_manifest_with_i18n_and_base64_icon() {
        let dir = std::env::temp_dir().join(format!("tp_ext_manifest_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("_locales/en")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "manifest_version": 3,
                "name": "__MSG_extName__",
                "description": "__MSG_extDesc__",
                "version": "1.2.3",
                "default_locale": "en",
                "icons": { "32": "icon.png" },
                "action": { "default_popup": "popup.html" }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("_locales/en/messages.json"),
            r#"{"extName":{"message":"My Test Ext"},"extDesc":{"message":"Fast helper"}}"#,
        )
        .unwrap();
        fs::write(dir.join("icon.png"), b"\x89PNG\r\n\x1a\n1234").unwrap();

        let info = read_extension_manifest(&dir, Some("unpacked")).unwrap();
        assert_eq!(info.name, "My Test Ext");
        assert_eq!(info.desc, "Fast helper");
        assert_eq!(info.version, "1.2.3");
        assert_eq!(info.popup_path, "popup.html");
        assert_eq!(info.source, "unpacked");
        assert!(info.icon_data_url.starts_with("data:image/png;base64,"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compares_versions_and_detects_compat_warnings() {
        assert_eq!(compare_ext_versions("1.44.0", "1.43.9"), std::cmp::Ordering::Greater);
        assert_eq!(compare_ext_versions("2.0", "2.0.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare_ext_versions("1.9.10", "1.10.0"), std::cmp::Ordering::Less);

        let dir = std::env::temp_dir().join(format!("tp_ext_compat_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{
                "manifest_version": 3,
                "name": "Compat Ext",
                "version": "1.0.0",
                "permissions": ["storage", "offscreen"],
                "host_permissions": ["<all_urls>"],
                "commands": { "_execute_action": {} }
            }"#,
        )
        .unwrap();
        let info = read_extension_manifest(&dir, Some("store_chrome")).unwrap();
        assert!(info.permissions.contains(&"storage".to_string()));
        assert!(info.permissions.contains(&"hosts (1)".to_string()));
        assert!(info.compat_warnings.len() >= 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_css_popup_dimensions_from_popup_html() {
        let dir = std::env::temp_dir().join(format!("tp_ext_dim_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{"manifest_version":3,"name":"Wide Ext","version":"1.0","action":{"default_popup":"popup.html"}}"#,
        ).unwrap();
        fs::write(
            dir.join("popup.html"),
            "<!doctype html><html><head><style>:root{--popup-width:600px;--popup-height:430px;}</style></head><body></body></html>",
        ).unwrap();
        let info = read_extension_manifest(&dir, Some("store_chrome")).unwrap();
        assert_eq!(info.popup_width, 600);
        assert_eq!(info.popup_height, 430);
        let _ = fs::remove_dir_all(&dir);
    }
}
