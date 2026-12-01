#![allow(dead_code)]

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

use crate::json_mini::{parse_json, JsonVal};
use crate::screenshot;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_MEDIA_BYTES: u64 = 40 * 1024 * 1024;
const MAX_CDP_MEDIA_BYTES: u64 = 500 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FbResolvedMedia {
    pub media_paths: Vec<String>,
    pub temp_paths: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FbScheduleSpec {
    PublishNow,
    Schedule {
        year: u32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        fb_date_vi: String,
        fb_time: String,
    },
    Invalid(String),
}

impl FbScheduleSpec {
    pub fn to_json_val(&self) -> JsonVal {
        match self {
            Self::PublishNow => JsonVal::obj(vec![("mode", JsonVal::Str("now".to_string()))]),
            Self::Schedule {
                year,
                month,
                day,
                hour,
                minute,
                fb_date_vi,
                fb_time,
            } => JsonVal::obj(vec![
                ("mode", JsonVal::Str("schedule".to_string())),
                ("year", JsonVal::Num(*year as f64)),
                ("month", JsonVal::Num(*month as f64)),
                ("day", JsonVal::Num(*day as f64)),
                ("hour", JsonVal::Num(*hour as f64)),
                ("minute", JsonVal::Num(*minute as f64)),
                ("fb_date_vi", JsonVal::Str(fb_date_vi.clone())),
                ("fb_time", JsonVal::Str(fb_time.clone())),
            ]),
            Self::Invalid(msg) => JsonVal::obj(vec![
                ("mode", JsonVal::Str("invalid".to_string())),
                ("error", JsonVal::Str(msg.clone())),
            ]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FbSheetRow {
    pub row_index: usize,
    pub stt: String,
    pub created_at: String,
    pub text: String,
    pub image: String,
    pub video: String,
    pub publish_at: String,
    pub status: String,
    pub schedule: FbScheduleSpec,
}

impl FbSheetRow {
    pub fn to_json_val(&self) -> JsonVal {
        JsonVal::obj(vec![
            ("row_index", JsonVal::Num(self.row_index as f64)),
            ("stt", JsonVal::Str(self.stt.clone())),
            ("created_at", JsonVal::Str(self.created_at.clone())),
            ("text", JsonVal::Str(self.text.clone())),
            ("image", JsonVal::Str(self.image.clone())),
            ("video", JsonVal::Str(self.video.clone())),
            ("publish_at", JsonVal::Str(self.publish_at.clone())),
            ("status", JsonVal::Str(self.status.clone())),
            ("approved", JsonVal::Bool(is_fb_row_approved(&self.status))),
            ("terminal", JsonVal::Bool(is_fb_row_terminal(&self.status))),
            ("content_sig", JsonVal::Str(fb_row_content_sig(self))),
            ("schedule", self.schedule.to_json_val()),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FbSheetTable {
    pub sheet_id: String,
    pub gid: String,
    pub csv_url: String,
    pub rows: Vec<FbSheetRow>,
}

#[derive(Clone, Debug)]
pub struct FbMediaPayload {
    pub filename: String,
    pub mime: String,
    pub base64: String,
    pub size_bytes: usize,
}

impl FbMediaPayload {
    pub fn to_json_val(&self) -> JsonVal {
        JsonVal::obj(vec![
            ("filename", JsonVal::Str(self.filename.clone())),
            ("mime", JsonVal::Str(self.mime.clone())),
            ("base64", JsonVal::Str(self.base64.clone())),
            ("size_bytes", JsonVal::Num(self.size_bytes as f64)),
        ])
    }
}

fn spawn_hidden<'a>(cmd: &'a mut Command) -> &'a mut Command {
    cmd.stdin(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn parse_google_sheet_url(raw: &str) -> Result<(String, String, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Chưa nhập link Google Sheet.".to_string());
    }
    let sheet_id = if let Some(pos) = trimmed.find("/spreadsheets/d/") {
        let rest = &trimmed[pos + "/spreadsheets/d/".len()..];
        let id = rest
            .split(&['/', '?', '#'][..])
            .next()
            .unwrap_or("")
            .trim();
        if id.is_empty() || id == "e" {
            return Err("Link Google Sheet cần là link chuẩn (/spreadsheets/d/<ID>/edit).".to_string());
        }
        id.to_string()
    } else if !trimmed.contains("://")
        && trimmed.len() >= 20
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        trimmed.to_string()
    } else {
        return Err("Link Google Sheet không hợp lệ. Hãy dán link dạng https://docs.google.com/spreadsheets/d/...".to_string());
    };

    let mut gid = "0".to_string();
    if let Some(pos) = trimmed.rfind("gid=") {
        let g: String = trimmed[pos + 4..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !g.is_empty() {
            gid = g;
        }
    }

    let csv_url = format!(
        "https://docs.google.com/spreadsheets/d/{}/export?format=csv&gid={}",
        sheet_id, gid
    );
    Ok((sheet_id, gid, csv_url))
}

pub fn parse_csv(raw: &str) -> Vec<Vec<String>> {
    let input = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => {
                    in_quotes = true;
                }
                ',' => {
                    row.push(field.trim().to_string());
                    field.clear();
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(field.trim().to_string());
                    field.clear();
                    if row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(field.trim().to_string());
                    field.clear();
                    if row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(c),
            }
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        if row.iter().any(|cell| !cell.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn fold_vi_ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.trim().to_lowercase().chars() {
        let mapped = match ch {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ'
            | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ'
            | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            '_' | '-' => ' ',
            other => other,
        };
        out.push(mapped);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_col_idx(headers: &[String], aliases: &[&str]) -> Option<usize> {
    let folded: Vec<String> = headers.iter().map(|h| fold_vi_ascii(h)).collect();
    for alias in aliases {
        if let Some(i) = folded.iter().position(|h| h == alias) {
            return Some(i);
        }
    }
    for alias in aliases {
        if let Some(i) = folded.iter().position(|h| h.contains(alias)) {
            return Some(i);
        }
    }
    None
}

pub fn is_fb_row_approved(status: &str) -> bool {
    matches!(
        fold_vi_ascii(status).as_str(),
        "da duyet" | "duyet" | "ok" | "approved"
    )
}

pub fn is_fb_row_terminal(status: &str) -> bool {
    let folded = fold_vi_ascii(status);
    folded == "done"
        || folded == "skip"
        || folded.contains("da dang")
        || folded.contains("da len lich")
        || folded.contains("bo qua")
        || folded.starts_with("loi:")
}

pub fn fb_row_content_sig(row: &FbSheetRow) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [&row.text, &row.image, &row.video, &row.publish_at] {
        for b in part.trim().as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    format!("v1:{:016x}", hash)
}

pub fn parse_schedule_time(raw: &str) -> FbScheduleSpec {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return FbScheduleSpec::PublishNow;
    }
    let folded = fold_vi_ascii(trimmed);
    if matches!(
        folded.as_str(),
        "dang ngay" | "ngay" | "now" | "publish now" | "immediately"
    ) {
        return FbScheduleSpec::PublishNow;
    }

    let nums: Vec<u32> = trimmed
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();

    if nums.len() < 5 {
        return FbScheduleSpec::Invalid(format!(
            "Định dạng thời gian đăng '{}' chưa đúng (dùng DD/MM/YYYY HH:MM hoặc 'Đăng ngay')",
            trimmed
        ));
    }

    let (day, month, year, hour, minute) = if nums[0] > 1900 {
        // YYYY-MM-DD HH:MM
        (nums[2], nums[1], nums[0], nums[3], nums[4])
    } else if nums[2] > 1900 {
        // DD/MM/YYYY HH:MM
        (nums[0], nums[1], nums[2], nums[3], nums[4])
    } else if nums.len() >= 5 && nums[4] > 1900 {
        // HH:MM DD/MM/YYYY
        (nums[2], nums[3], nums[4], nums[0], nums[1])
    } else {
        return FbScheduleSpec::Invalid(format!(
            "Không nhận diện được năm trong '{}'",
            trimmed
        ));
    };

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return FbScheduleSpec::Invalid(format!(
            "Ngày/giờ không hợp lệ: {}",
            trimmed
        ));
    }

    FbScheduleSpec::Schedule {
        year,
        month,
        day,
        hour,
        minute,
        fb_date_vi: format!("{} Tháng {}, {}", day, month, year),
        fb_time: format!("{:02}:{:02}", hour, minute),
    }
}

pub fn parse_sheet_rows(
    sheet_id: &str,
    gid: &str,
    csv_url: &str,
    csv: &str,
) -> Result<FbSheetTable, String> {
    let lower_head = csv.trim_start().to_ascii_lowercase();
    if lower_head.starts_with("<!doctype html") || lower_head.starts_with("<html") {
        return Err(
            "Google Sheet đang để riêng tư hoặc yêu cầu đăng nhập. Hãy bật Chia sẻ -> 'Bất kỳ ai có đường liên kết đều xem được'.".to_string(),
        );
    }

    let table = parse_csv(csv);
    if table.is_empty() {
        return Err("Google Sheet trống, không có dữ liệu.".to_string());
    }

    let headers = &table[0];
    let col_stt = find_col_idx(headers, &["so thu tu", "stt", "no", "id"]);
    let col_created = find_col_idx(headers, &["thoi gian tao", "ngay tao", "created at", "created"]);
    let col_text = find_col_idx(headers, &["text", "noi dung", "caption", "content", "bai viet"]);
    let col_image = find_col_idx(headers, &["anh", "hinh anh", "image", "images", "img", "photo"]);
    let col_video = find_col_idx(headers, &["video", "clip"]);
    let col_publish = find_col_idx(headers, &["thoi gian dang", "lich dang", "schedule", "publish at"]);
    let col_status = find_col_idx(headers, &["trang thai", "status", "tinh trang"]);

    if col_text.is_none() && col_image.is_none() && col_video.is_none() {
        return Err(
            "Không tìm thấy các cột chuẩn trong dòng tiêu đề (cần có cột: Số thứ tự, Thời gian tạo, Text, Ảnh, Video, Thời gian đăng, Trạng thái).".to_string(),
        );
    }

    let get_cell = |row: &[String], col: Option<usize>| -> String {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut rows = Vec::new();
    for (idx, raw_row) in table.iter().enumerate().skip(1) {
        let stt = get_cell(raw_row, col_stt);
        let created_at = get_cell(raw_row, col_created);
        let text = get_cell(raw_row, col_text);
        let image = get_cell(raw_row, col_image);
        let video = get_cell(raw_row, col_video);
        let publish_at = get_cell(raw_row, col_publish);
        let status = get_cell(raw_row, col_status);

        if text.is_empty() && image.is_empty() && video.is_empty() {
            continue;
        }

        let schedule = parse_schedule_time(&publish_at);
        rows.push(FbSheetRow {
            row_index: idx + 1,
            stt: if stt.is_empty() {
                idx.to_string()
            } else {
                stt
            },
            created_at,
            text,
            image,
            video,
            publish_at,
            status,
            schedule,
        });
    }

    Ok(FbSheetTable {
        sheet_id: sheet_id.to_string(),
        gid: gid.to_string(),
        csv_url: csv_url.to_string(),
        rows,
    })
}

fn decode_html_entities(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&#x2F;", "/")
        .replace("&#47;", "/")
}

fn percent_decode_str(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn unwrap_google_redirect_url(raw_href: &str) -> String {
    let decoded = decode_html_entities(raw_href.trim());
    let lower = decoded.to_ascii_lowercase();
    let target = if lower.starts_with("https://www.google.com/url?")
        || lower.starts_with("https://google.com/url?")
        || lower.starts_with("http://www.google.com/url?")
    {
        let query = decoded.split_once('?').map(|x| x.1).unwrap_or("");
        let mut found = None;
        for param in query.split('&') {
            if let Some(val) = param.strip_prefix("q=").or_else(|| param.strip_prefix("url=")) {
                let clean = val.split('#').next().unwrap_or(val);
                let unescaped = percent_decode_str(clean);
                if unescaped.starts_with("http://") || unescaped.starts_with("https://") {
                    found = Some(unescaped);
                    break;
                }
            }
        }
        found.unwrap_or(decoded)
    } else {
        decoded
    };
    normalize_google_drive_download_url(&target)
}

fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_html_entities(&out).trim().to_string()
}

pub fn extract_html_anchor_links(html: &str) -> Vec<(String, String)> {
    let lower = html.to_ascii_lowercase();
    let mut links = Vec::new();
    let mut pos = 0usize;
    while let Some(rel_start) = lower[pos..].find("<a") {
        let a_start = pos + rel_start;
        let next_ch = lower.as_bytes().get(a_start + 2).copied().unwrap_or(b' ');
        if !next_ch.is_ascii_whitespace() && next_ch != b'>' {
            pos = a_start + 2;
            continue;
        }
        let Some(rel_tag_end) = lower[a_start..].find('>') else {
            break;
        };
        let tag_end = a_start + rel_tag_end;
        let Some(rel_close) = lower[tag_end + 1..].find("</a>") else {
            break;
        };
        let close_pos = tag_end + 1 + rel_close;
        let open_tag = &html[a_start..=tag_end];
        let open_tag_lower = &lower[a_start..=tag_end];
        let inner_text = strip_html_tags(&html[tag_end + 1..close_pos]);
        if !inner_text.is_empty() {
            if let Some(href_pos) = open_tag_lower.find("href=") {
                let after = open_tag[href_pos + 5..].trim_start();
                let quote = after.chars().next();
                let href_raw = if quote == Some('"') || quote == Some('\'') {
                    let q = quote.unwrap();
                    after[1..].split(q).next().unwrap_or("")
                } else {
                    after.split(&[' ', '\t', '\r', '\n', '>'][..]).next().unwrap_or("")
                };
                let resolved = unwrap_google_redirect_url(href_raw);
                if resolved.starts_with("http://") || resolved.starts_with("https://") {
                    links.push((inner_text.to_ascii_lowercase(), resolved));
                }
            }
        }
        pos = close_pos + 4;
    }
    links
}

fn is_bare_media_token(token: &str) -> bool {
    let t = token.trim();
    !t.is_empty()
        && !t.starts_with("http://")
        && !t.starts_with("https://")
        && !t.starts_with("file://")
        && !t.contains('/')
        && !t.contains('\\')
        && !t.contains(':')
}

fn row_needs_hyperlink_recovery(row: &FbSheetRow) -> bool {
    normalize_media_sources(&row.image)
        .into_iter()
        .chain(normalize_media_sources(&row.video))
        .any(|s| is_bare_media_token(&s))
}

pub fn apply_link_map_to_media_field(raw: &str, links: &[(String, String)]) -> String {
    if raw.trim().is_empty() || links.is_empty() {
        return raw.to_string();
    }
    let tokens = normalize_media_sources(raw);
    if tokens.is_empty() {
        return raw.to_string();
    }
    let mut changed = false;
    let mapped: Vec<String> = tokens
        .into_iter()
        .map(|tok| {
            if is_bare_media_token(&tok) {
                let key = tok.trim().to_ascii_lowercase();
                if let Some((_, url)) = links.iter().find(|(label, _)| *label == key) {
                    changed = true;
                    return url.clone();
                }
            }
            tok
        })
        .collect();
    if changed {
        mapped.join("\n")
    } else {
        raw.to_string()
    }
}

fn fetch_sheet_html_link_map(sheet_id: &str, gid: &str) -> Vec<(String, String)> {
    let candidates = [
        format!(
            "https://docs.google.com/spreadsheets/d/{}/htmlview?gid={}",
            sheet_id, gid
        ),
        format!(
            "https://docs.google.com/spreadsheets/d/{}/gviz/tq?tqx=out:html&gid={}",
            sheet_id, gid
        ),
    ];
    for url in candidates {
        let mut cmd = Command::new("curl.exe");
        spawn_hidden(&mut cmd)
            .arg("-fsSL")
            .arg("--max-time")
            .arg("10")
            .arg("-A")
            .arg("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TPbrowser/1.0")
            .arg(&url);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let html = String::from_utf8_lossy(&out.stdout);
                let links = extract_html_anchor_links(&html);
                if !links.is_empty() {
                    return links;
                }
            }
        }
    }
    Vec::new()
}

pub fn fetch_google_sheet_table(sheet_url: &str) -> Result<FbSheetTable, String> {
    let (sheet_id, gid, csv_url) = parse_google_sheet_url(sheet_url)?;
    let mut cmd = Command::new("curl.exe");
    spawn_hidden(&mut cmd)
        .arg("-fsSL")
        .arg("--max-time")
        .arg("15")
        .arg("-A")
        .arg("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TPbrowser/1.0")
        .arg(&csv_url);
    let out = cmd
        .output()
        .map_err(|e| format!("Không chạy được curl.exe: {}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Không tải được Google Sheet (kiểm tra link và quyền Chia sẻ công khai).".to_string()
        } else {
            format!("Lỗi tải Google Sheet: {}", stderr)
        });
    }
    let csv = String::from_utf8_lossy(&out.stdout).to_string();
    let mut table = parse_sheet_rows(&sheet_id, &gid, &csv_url, &csv)?;
    if table.rows.iter().any(row_needs_hyperlink_recovery) {
        let links = fetch_sheet_html_link_map(&sheet_id, &gid);
        if !links.is_empty() {
            for row in &mut table.rows {
                row.image = apply_link_map_to_media_field(&row.image, &links);
                row.video = apply_link_map_to_media_field(&row.video, &links);
            }
        }
    }
    Ok(table)
}

pub fn extract_google_drive_file_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains("drive.google.com") && !lower.contains("drive.usercontent.google.com") {
        return None;
    }
    if let Some(pos) = trimmed.find("/file/d/") {
        let id = trimmed[pos + "/file/d/".len()..]
            .split(&['/', '?', '#'][..])
            .next()
            .unwrap_or("")
            .trim();
        if !id.is_empty() {
            return Some(id.to_string());
        }
    }
    for key in ["?id=", "&id="] {
        if let Some(pos) = trimmed.find(key) {
            let id: String = trimmed[pos + key.len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !id.is_empty() {
                return Some(id);
            }
        }
    }
    None
}

pub fn normalize_google_drive_download_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(id) = extract_google_drive_file_id(trimmed) {
        return format!("https://drive.google.com/uc?export=download&id={}", id);
    }
    trimmed.to_string()
}

pub fn normalize_media_sources(raw: &str) -> Vec<String> {
    let mut items = Vec::new();
    for line in raw.split(&['\n', '\r', ';', '|'][..]) {
        let trimmed_line = line.trim();
        if trimmed_line.is_empty() {
            continue;
        }
        // Only split on commas that separate distinct URLs/paths, preserving commas inside CDN URLs.
        let mut start = 0usize;
        for (idx, ch) in trimmed_line.char_indices() {
            if ch == ',' {
                let before = trimmed_line[start..idx].trim();
                let after = trimmed_line[idx + 1..].trim_start();
                let next_looks_like_source = after.starts_with("http://")
                    || after.starts_with("https://")
                    || after.starts_with('/')
                    || after.starts_with("\\\\")
                    || (after.len() >= 3
                        && after.as_bytes()[0].is_ascii_alphabetic()
                        && after.as_bytes()[1] == b':'
                        && (after.as_bytes()[2] == b'\\' || after.as_bytes()[2] == b'/'));
                let prev_not_url = !before.contains("://");
                if !before.is_empty() && (next_looks_like_source || prev_not_url) {
                    let clean = before.trim_matches('"').trim_matches('\'').trim();
                    if !clean.is_empty() {
                        items.push(normalize_google_drive_download_url(clean));
                    }
                    start = idx + 1;
                }
            }
        }
        let tail = trimmed_line[start..]
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim();
        if !tail.is_empty() {
            items.push(normalize_google_drive_download_url(tail));
        }
    }
    items
}

fn infer_mime_and_ext(bytes: &[u8], fallback_name: &str, is_video: bool) -> (&'static str, &'static str) {
    if bytes.len() >= 8 && bytes[..8] == [137, 80, 78, 71, 13, 10, 26, 10] {
        return ("image/png", "png");
    }
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return ("image/jpeg", "jpg");
    }
    if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return ("image/gif", "gif");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return ("image/webp", "webp");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return ("video/mp4", "mp4");
    }
    if bytes.len() >= 4 && bytes[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return ("video/webm", "webm");
    }
    let lower = fallback_name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        ("image/png", "png")
    } else if lower.ends_with(".webp") {
        ("image/webp", "webp")
    } else if lower.ends_with(".gif") {
        ("image/gif", "gif")
    } else if lower.ends_with(".mov") {
        ("video/quicktime", "mov")
    } else if lower.ends_with(".webm") {
        ("video/webm", "webm")
    } else if is_video || lower.ends_with(".mp4") {
        ("video/mp4", "mp4")
    } else {
        ("image/jpeg", "jpg")
    }
}

fn unique_temp_media_path(idx: usize) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    env::temp_dir().join(format!("tp_fb_media_{}_{}_{}.bin", std::process::id(), ts, idx))
}

fn curl_download_to_path(url: &str, out_path: &Path, max_time_secs: &str) -> Result<(), String> {
    let mut cmd = Command::new("curl.exe");
    spawn_hidden(&mut cmd)
        .arg("-fsSL")
        .arg("--max-time")
        .arg(max_time_secs)
        .arg("-A")
        .arg("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
        .arg("-o")
        .arg(out_path)
        .arg(url);
    let out = cmd
        .output()
        .map_err(|e| format!("Không chạy được curl.exe: {}", e))?;
    if !out.status.success() {
        return Err(format!("Không tải được tệp media từ URL: {}", url));
    }
    Ok(())
}

fn looks_like_html_prefix(head_bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&head_bytes[..head_bytes.len().min(256)]).to_ascii_lowercase();
    head.contains("<!doctype html") || head.contains("<html")
}

fn download_media_with_drive_fallback(source: &str, out_path: &Path, max_time_secs: &str) -> Result<(), String> {
    curl_download_to_path(source, out_path, max_time_secs)?;
    let mut head_buf = [0u8; 256];
    let head_len = fs::File::open(out_path)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head_buf))
        .unwrap_or(0);
    if looks_like_html_prefix(&head_buf[..head_len]) {
        if let Some(drive_id) = extract_google_drive_file_id(source) {
            let confirm_url = format!(
                "https://drive.usercontent.google.com/download?id={}&export=download&confirm=t",
                drive_id
            );
            if curl_download_to_path(&confirm_url, out_path, max_time_secs).is_ok() {
                let len2 = fs::File::open(out_path)
                    .and_then(|mut f| std::io::Read::read(&mut f, &mut head_buf))
                    .unwrap_or(0);
                if !looks_like_html_prefix(&head_buf[..len2]) {
                    return Ok(());
                }
            }
        }
        return Err(format!(
            "Link '{}' trả về trang HTML thay vì tệp ảnh/video (hãy kiểm tra quyền chia sẻ Google Drive: Bất kỳ ai có đường liên kết).",
            source
        ));
    }
    Ok(())
}

fn resolve_existing_local_media_file(source: &str, extra_dir: Option<&Path>) -> Result<PathBuf, String> {
    let trimmed = source.trim().trim_matches('"').trim_matches('\'').trim();
    if trimmed.is_empty() {
        return Err("Đường dẫn tệp media trống.".to_string());
    }

    let file_uri_path = trimmed
        .strip_prefix("file:///")
        .or_else(|| trimmed.strip_prefix("file://"))
        .map(|rest| percent_decode_str(rest).replace('/', "\\"));
    if let Some(ref uri_candidate) = file_uri_path {
        let p = Path::new(uri_candidate);
        if p.is_file() {
            return Ok(p.to_path_buf());
        }
    }

    let direct = Path::new(trimmed);
    if direct.is_file() {
        return Ok(direct.to_path_buf());
    }

    if is_bare_media_token(trimmed) {
        let mut search_dirs: Vec<PathBuf> = Vec::new();
        if let Some(dir) = extra_dir {
            search_dirs.push(dir.to_path_buf());
            if let Some(parent) = dir.parent() {
                search_dirs.push(parent.to_path_buf());
                if let Some(grand) = parent.parent() {
                    search_dirs.push(grand.to_path_buf());
                }
            }
        }
        if let Ok(exe) = env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                search_dirs.push(exe_dir.to_path_buf());
            }
        }
        for home_var in ["USERPROFILE", "HOME"] {
            if let Ok(home) = env::var(home_var) {
                let h = PathBuf::from(home);
                for sub in ["Downloads", "Pictures", "Desktop", "Documents", "Videos"] {
                    search_dirs.push(h.join(sub));
                }
                for sub in ["Downloads", "Pictures", "Desktop", "Documents"] {
                    search_dirs.push(h.join("OneDrive").join(sub));
                }
            }
        }
        for od_var in ["OneDrive", "OneDriveConsumer"] {
            if let Ok(od) = env::var(od_var) {
                let o = PathBuf::from(od);
                for sub in ["Downloads", "Pictures", "Desktop", "Documents"] {
                    search_dirs.push(o.join(sub));
                }
            }
        }
        for dir in search_dirs {
            let candidate = dir.join(trimmed);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        return Err(format!(
            "Không tìm thấy tệp media '{}' trên máy (đã kiểm tra thư mục hiện tại và Downloads/Pictures/Desktop/Documents). Nếu ô trên Google Sheet đang dùng Drive Smart Chip hoặc chữ gắn link nên CSV chỉ còn tên file, hãy dán link Google Drive dạng văn bản thuần (https://drive.google.com/...) hoặc ghi đường dẫn đầy đủ trên máy.",
            trimmed
        ));
    }

    Err(format!("Không tìm thấy tệp media trên máy: {}", source))
}

fn read_single_media_item(source: &str, idx: usize, is_video: bool) -> Result<FbMediaPayload, String> {
    let bytes = if source.starts_with("http://") || source.starts_with("https://") {
        let tmp = unique_temp_media_path(idx);
        if let Err(err) = download_media_with_drive_fallback(source, &tmp, "45") {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        let data = fs::read(&tmp).map_err(|e| format!("Lỗi đọc tệp tải về: {}", e));
        let _ = fs::remove_file(&tmp);
        let buf = data?;
        if buf.len() as u64 > MAX_MEDIA_BYTES {
            return Err(format!("Tệp media quá lớn (> 40MB): {}", source));
        }
        buf
    } else {
        let p = resolve_existing_local_media_file(source, None)?;
        let meta = fs::metadata(&p).map_err(|e| format!("Không đọc được tệp '{}': {}", source, e))?;
        if meta.len() > MAX_MEDIA_BYTES {
            return Err(format!("Tệp media vượt quá 40MB: {}", source));
        }
        fs::read(&p).map_err(|e| format!("Lỗi đọc tệp '{}': {}", source, e))?
    };

    if bytes.is_empty() {
        return Err(format!("Tệp media rỗng: {}", source));
    }

    let (mime, ext) = infer_mime_and_ext(&bytes, source, is_video);
    let base_name = Path::new(source)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(if is_video { "fb_video" } else { "fb_image" });
    let filename = format!("{}_{}.{}", base_name, idx + 1, ext);
    let size_bytes = bytes.len();
    let base64 = screenshot::encode_base64(&bytes);

    Ok(FbMediaPayload {
        filename,
        mime: mime.to_string(),
        base64,
        size_bytes,
    })
}

pub fn load_media_payloads(image_raw: &str, video_raw: &str) -> Result<Vec<FbMediaPayload>, String> {
    let mut payloads = Vec::new();
    for (idx, src) in normalize_media_sources(image_raw).into_iter().enumerate() {
        payloads.push(read_single_media_item(&src, idx, false)?);
    }
    let offset = payloads.len();
    for (idx, src) in normalize_media_sources(video_raw).into_iter().enumerate() {
        payloads.push(read_single_media_item(&src, offset + idx, true)?);
    }
    Ok(payloads)
}

fn strip_verbatim_prefix(path: &Path) -> String {
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy().to_string();
    s.strip_prefix("\\\\?\\").unwrap_or(&s).to_string()
}

fn resolve_single_media_path(
    source: &str,
    idx: usize,
    is_video: bool,
    temp_dir: &Path,
) -> Result<(String, Option<PathBuf>), String> {
    if source.starts_with("http://") || source.starts_with("https://") {
        let _ = fs::create_dir_all(temp_dir);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let raw_tmp = temp_dir.join(format!("tp_fb_dl_{}_{}_{}.tmp", std::process::id(), ts, idx));
        if let Err(err) = download_media_with_drive_fallback(source, &raw_tmp, "180") {
            let _ = fs::remove_file(&raw_tmp);
            return Err(err);
        }
        let meta = match fs::metadata(&raw_tmp) {
            Ok(m) => m,
            Err(e) => {
                let _ = fs::remove_file(&raw_tmp);
                return Err(format!("Lỗi kiểm tra tệp tải về: {}", e));
            }
        };
        if meta.len() == 0 {
            let _ = fs::remove_file(&raw_tmp);
            return Err(format!("Tệp media rỗng: {}", source));
        }
        if meta.len() > MAX_CDP_MEDIA_BYTES {
            let _ = fs::remove_file(&raw_tmp);
            return Err(format!("Tệp media quá lớn (> 500MB): {}", source));
        }
        let mut head_buf = [0u8; 256];
        let head_len = fs::File::open(&raw_tmp)
            .and_then(|mut f| std::io::Read::read(&mut f, &mut head_buf))
            .unwrap_or(0);
        let (_, ext) = infer_mime_and_ext(&head_buf[..head_len], source, is_video);
        let final_path = temp_dir.join(format!("tp_fb_media_{}_{}_{}.{}", std::process::id(), ts, idx, ext));
        let stored_path = if fs::rename(&raw_tmp, &final_path).is_ok() {
            final_path
        } else {
            raw_tmp
        };
        let cdp_path = strip_verbatim_prefix(&stored_path);
        Ok((cdp_path, Some(stored_path)))
    } else {
        let p = resolve_existing_local_media_file(source, Some(temp_dir))?;
        let meta = fs::metadata(&p).map_err(|e| format!("Không đọc được tệp '{}': {}", source, e))?;
        if meta.len() == 0 {
            return Err(format!("Tệp media rỗng: {}", source));
        }
        if meta.len() > MAX_CDP_MEDIA_BYTES {
            return Err(format!("Tệp media vượt quá 500MB: {}", source));
        }
        Ok((strip_verbatim_prefix(&p), None))
    }
}

pub fn resolve_media_local_files(
    image_raw: &str,
    video_raw: &str,
    temp_dir: &Path,
) -> Result<FbResolvedMedia, String> {
    let mut media_paths = Vec::new();
    let mut temp_paths = Vec::new();
    for (idx, src) in normalize_media_sources(image_raw).into_iter().enumerate() {
        let (path_str, tmp_opt) = resolve_single_media_path(&src, idx, false, temp_dir)?;
        media_paths.push(path_str);
        if let Some(t) = tmp_opt {
            temp_paths.push(t);
        }
    }
    let offset = media_paths.len();
    for (idx, src) in normalize_media_sources(video_raw).into_iter().enumerate() {
        let (path_str, tmp_opt) = resolve_single_media_path(&src, offset + idx, true, temp_dir)?;
        media_paths.push(path_str);
        if let Some(t) = tmp_opt {
            temp_paths.push(t);
        }
    }
    Ok(FbResolvedMedia {
        media_paths,
        temp_paths,
    })
}

pub fn cleanup_temp_media_files(paths: &[PathBuf]) {
    for p in paths {
        let _ = fs::remove_file(p);
    }
}

pub fn validate_apps_script_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Chưa nhập URL Google Apps Script Web App.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://script.google.com/")
        && !lower.starts_with("https://script.googleusercontent.com/")
    {
        return Err(
            "URL Apps Script phải bắt đầu bằng https://script.google.com/...".to_string(),
        );
    }
    Ok(trimmed.to_string())
}

fn post_apps_script_json(apps_script_url: &str, payload: &JsonVal) -> Result<String, String> {
    let valid_url = validate_apps_script_url(apps_script_url)?;
    let tmp = unique_temp_media_path(999);
    fs::write(&tmp, payload.to_json().as_bytes())
        .map_err(|e| format!("Không ghi được payload tạm: {}", e))?;

    let mut cmd = Command::new("curl.exe");
    spawn_hidden(&mut cmd)
        .arg("-fsSL")
        .arg("--max-time")
        .arg("20")
        .arg("-H")
        .arg("Content-Type: application/json")
        .arg("--data-binary")
        .arg(format!("@{}", tmp.to_string_lossy()))
        .arg(&valid_url);
    let out = cmd.output();
    let _ = fs::remove_file(&tmp);

    let out = out.map_err(|e| format!("Không gọi được Apps Script: {}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Gọi Google Apps Script thất bại.".to_string()
        } else {
            format!("Lỗi Apps Script: {}", stderr)
        });
    }
    let body = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let lower = body.to_ascii_lowercase();
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return Err(
            "Apps Script trả về HTML đăng nhập — hãy deploy Web App với quyền 'Anyone' (Bất kỳ ai).".to_string(),
        );
    }
    let parsed = parse_json(&body)
        .map_err(|_| format!("Phản hồi Apps Script không phải JSON hợp lệ: {}", body))?;
    if parsed.get("ok").and_then(JsonVal::as_bool) != Some(true) {
        let msg = parsed
            .get("error")
            .and_then(JsonVal::as_str)
            .unwrap_or("Apps Script từ chối cập nhật");
        return Err(msg.to_string());
    }
    Ok(parsed
        .get("message")
        .and_then(JsonVal::as_str)
        .unwrap_or("Đã cập nhật Google Sheet")
        .to_string())
}

pub fn ping_apps_script(apps_script_url: &str) -> Result<String, String> {
    let payload = JsonVal::obj(vec![("action", JsonVal::Str("ping".to_string()))]);
    post_apps_script_json(apps_script_url, &payload)
}

pub fn writeback_sheet_status(
    apps_script_url: &str,
    sheet_id: &str,
    gid: &str,
    row_index: usize,
    stt: &str,
    status: &str,
    posted_at: &str,
) -> Result<String, String> {
    let payload = JsonVal::obj(vec![
        ("action", JsonVal::Str("update_status".to_string())),
        ("sheet_id", JsonVal::Str(sheet_id.to_string())),
        ("gid", JsonVal::Str(gid.to_string())),
        ("row_index", JsonVal::Num(row_index as f64)),
        ("stt", JsonVal::Str(stt.to_string())),
        ("status", JsonVal::Str(status.to_string())),
        ("posted_at", JsonVal::Str(posted_at.to_string())),
    ]);
    post_apps_script_json(apps_script_url, &payload)
}

pub fn format_now_local_vi() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SysTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SysTime);
        }
        let mut st = SysTime {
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
        return format!(
            "{:02}/{:02}/{:04} {:02}:{:02}",
            st.day, st.month, st.year, st.hour, st.minute
        );
    }
    #[cfg(not(target_os = "windows"))]
    {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        secs.to_string()
    }
}

pub fn apps_script_template() -> &'static str {
    r#"function doPost(e) {
  try {
    var data = JSON.parse((e && e.postData && e.postData.contents) || "{}");
    if (data.action === "ping") {
      return ContentService.createTextOutput(JSON.stringify({ ok: true, message: "TPbrowser kết nối thành công!" }))
        .setMimeType(ContentService.MimeType.JSON);
    }
    var ss = data.sheet_id ? SpreadsheetApp.openById(data.sheet_id) : SpreadsheetApp.getActiveSpreadsheet();
    var sheet = ss.getSheets()[0];
    if (data.gid !== undefined && data.gid !== "") {
      var targetGid = Number(data.gid);
      var found = ss.getSheets().filter(function(s) { return s.getSheetId() === targetGid; })[0];
      if (found) sheet = found;
    }
    var headers = sheet.getRange(1, 1, 1, Math.max(1, sheet.getLastColumn())).getValues()[0];
    var norm = function(s) {
      return String(s || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").trim();
    };
    var statusCol = -1;
    for (var c = 0; c < headers.length; c++) {
      var h = norm(headers[c]);
      if (h === "trang thai" || h === "status" || h.indexOf("trang thai") >= 0) { statusCol = c + 1; break; }
    }
    if (statusCol < 0) {
      statusCol = headers.length + 1;
      sheet.getRange(1, statusCol).setValue("Trạng thái");
    }
    var rowIdx = Number(data.row_index || 0);
    if (rowIdx >= 2) {
      sheet.getRange(rowIdx, statusCol).setValue(String(data.status || "Đã đăng"));
      return ContentService.createTextOutput(JSON.stringify({ ok: true, row: rowIdx, message: "Đã ghi trạng thái dòng " + rowIdx }))
        .setMimeType(ContentService.MimeType.JSON);
    }
    return ContentService.createTextOutput(JSON.stringify({ ok: false, error: "Thiếu row_index hợp lệ" }))
      .setMimeType(ContentService.MimeType.JSON);
  } catch (err) {
    return ContentService.createTextOutput(JSON.stringify({ ok: false, error: String(err) }))
      .setMimeType(ContentService.MimeType.JSON);
  }
}"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_google_sheet_url_extracts_id_and_gid() {
        let (id, gid, csv_url) = parse_google_sheet_url(
            "https://docs.google.com/spreadsheets/d/1AbCdEfGhIjKlMnOpQrStUvWxYz1234567890/edit?gid=98765#gid=98765",
        )
        .unwrap();
        assert_eq!(id, "1AbCdEfGhIjKlMnOpQrStUvWxYz1234567890");
        assert_eq!(gid, "98765");
        assert_eq!(
            csv_url,
            "https://docs.google.com/spreadsheets/d/1AbCdEfGhIjKlMnOpQrStUvWxYz1234567890/export?format=csv&gid=98765"
        );
    }

    #[test]
    fn parse_csv_and_rows_handles_quotes_newlines_and_vi_headers() {
        let csv = "\u{FEFF}\"Số thứ tự\",\"Thời gian tạo\",\"Text\",\"Ảnh\",\"Video\",\"Thời gian đăng\",\"Trạng thái\"\n\
1,29/11/2026 01:00,\"Dòng 1\nCó xuống dòng, và \"\"ngoặc\"\"\",https://drive.google.com/file/d/FILE123/view,,Đăng ngay,Chờ đăng\n\
2,29/11/2026 01:05,\"Bài hẹn giờ\",,D:\\videos\\demo.mp4,30/11/2026 20:30,\n";
        let tbl = parse_sheet_rows("sheet1", "0", "https://example.com", csv).unwrap();
        assert_eq!(tbl.rows.len(), 2);
        assert_eq!(tbl.rows[0].row_index, 2);
        assert_eq!(tbl.rows[0].stt, "1");
        assert_eq!(tbl.rows[0].text, "Dòng 1\nCó xuống dòng, và \"ngoặc\"");
        assert_eq!(tbl.rows[0].schedule, FbScheduleSpec::PublishNow);
        assert_eq!(
            normalize_media_sources(&tbl.rows[0].image),
            vec!["https://drive.google.com/uc?export=download&id=FILE123".to_string()]
        );

        assert_eq!(tbl.rows[1].row_index, 3);
        assert_eq!(
            tbl.rows[1].schedule,
            FbScheduleSpec::Schedule {
                year: 2026,
                month: 11,
                day: 30,
                hour: 20,
                minute: 30,
                fb_date_vi: "30 Tháng 11, 2026".to_string(),
                fb_time: "20:30".to_string(),
            }
        );
    }

    #[test]
    fn parse_sheet_rows_rejects_private_html_response() {
        let err = parse_sheet_rows("s", "0", "u", "<!doctype html><html><body>Sign in</body></html>")
            .unwrap_err();
        assert!(err.contains("riêng tư") || err.contains("Chia sẻ"));
    }

    #[test]
    fn resolve_media_local_files_accepts_existing_file_without_temp_copy() {
        let tmp_dir = env::temp_dir().join("tp_fb_sheet_unit_test_media");
        let resolved = resolve_media_local_files("Cargo.toml", "", &tmp_dir).unwrap();
        assert_eq!(resolved.media_paths.len(), 1);
        assert!(resolved.media_paths[0].ends_with("Cargo.toml"));
        assert!(!resolved.media_paths[0].starts_with(r"\\?\"));
        assert!(resolved.temp_paths.is_empty());
    }

    #[test]
    fn approval_status_matches_expected_variants_and_rejects_empty_or_pending() {
        for ok in ["Đã duyệt", "  da duyet ", "Duyệt", "OK", "ok", "Approved"] {
            assert!(is_fb_row_approved(ok), "expected approved for {ok:?}");
        }
        for no in ["", "Chờ duyệt", "Chưa duyệt", "Nháp", "Đã đăng", "Lỗi: timeout"] {
            assert!(!is_fb_row_approved(no), "expected not approved for {no:?}");
        }
        assert!(is_fb_row_terminal("Đã đăng"));
        assert!(is_fb_row_terminal("Đã lên lịch"));
        assert!(is_fb_row_terminal("Lỗi: thiếu ảnh"));
        assert!(!is_fb_row_terminal("Đã duyệt"));
    }

    #[test]
    fn normalize_media_sources_handles_drive_and_commas_safely() {
        let srcs = normalize_media_sources(
            "https://cdn.example.com/w_800,q_auto/a.jpg, https://drive.google.com/open?id=DRIVE999",
        );
        assert_eq!(
            srcs,
            vec![
                "https://cdn.example.com/w_800,q_auto/a.jpg".to_string(),
                "https://drive.google.com/uc?export=download&id=DRIVE999".to_string(),
            ]
        );
        assert_eq!(
            extract_google_drive_file_id("https://drive.usercontent.google.com/download?id=ABC_123&export=download").as_deref(),
            Some("ABC_123")
        );
    }

    #[test]
    fn html_anchor_extraction_recovers_drive_link_from_chip_or_hyperlink_label() {
        let html = r#"<table><tr><td><a target="_blank" href="https://www.google.com/url?q=https%3A%2F%2Fdrive.google.com%2Ffile%2Fd%2F1AbCdEf99%2Fview%3Fusp%3Dsharing&amp;sa=D"><span>ai_test_post_01.png</span></a></td></tr></table>"#;
        let links = extract_html_anchor_links(html);
        assert_eq!(
            links,
            vec![(
                "ai_test_post_01.png".to_string(),
                "https://drive.google.com/uc?export=download&id=1AbCdEf99".to_string()
            )]
        );
        let recovered = apply_link_map_to_media_field("ai_test_post_01.png", &links);
        assert_eq!(recovered, "https://drive.google.com/uc?export=download&id=1AbCdEf99");
    }

    #[test]
    fn resolve_media_finds_bare_filename_in_extra_dir_and_explains_missing_bare_name() {
        let dir = env::temp_dir().join("tp_fb_sheet_bare_lookup_test");
        let _ = fs::create_dir_all(&dir);
        let img = dir.join("ai_test_post_local_99.png");
        let _ = fs::write(&img, b"\x89PNG\r\n\x1a\ntest");
        let resolved = resolve_media_local_files("ai_test_post_local_99.png", "", &dir).unwrap();
        assert_eq!(resolved.media_paths.len(), 1);
        assert!(resolved.media_paths[0].ends_with("ai_test_post_local_99.png"));
        let _ = fs::remove_file(&img);
        let _ = fs::remove_dir(&dir);

        let err = resolve_media_local_files("definitely_missing_chip_999.png", "", &env::temp_dir()).unwrap_err();
        assert!(err.contains("Smart Chip"));
        assert!(err.contains("definitely_missing_chip_999.png"));
    }
}
