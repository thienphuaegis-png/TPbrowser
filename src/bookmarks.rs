use std::collections::{BTreeMap, HashSet};

use crate::json_mini::{parse_json, JsonVal};

fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.find(';') {
            if semi <= 12 {
                let entity = &after[1..semi];
                let replaced = match entity {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    "nbsp" => Some(" ".to_string()),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string())
                    }
                    _ if entity.starts_with('#') => entity[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string()),
                    _ => None,
                };
                if let Some(rep) = replaced {
                    out.push_str(&rep);
                    rest = &after[semi + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn extract_html_attr(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let needle = format!("{}=", name.to_ascii_lowercase());
    let bytes = lower.as_bytes();
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find(&needle) {
        let abs = offset + pos;
        let boundary_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
        if boundary_ok {
            let val_start = abs + needle.len();
            let rest = &attrs[val_start..];
            let trimmed = rest.trim_start();
            if let Some(first) = trimmed.chars().next() {
                if first == '"' || first == '\'' {
                    let inner = &trimmed[first.len_utf8()..];
                    if let Some(end_q) = inner.find(first) {
                        return Some(decode_html_entities(&inner[..end_q]));
                    }
                } else {
                    let end = trimmed
                        .find(|c: char| c.is_whitespace() || c == '>')
                        .unwrap_or(trimmed.len());
                    return Some(decode_html_entities(&trimmed[..end]));
                }
            }
        }
        offset = abs + needle.len();
    }
    None
}

fn normalize_folder_segment(raw: &str) -> String {
    raw.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn is_browsable_bookmark_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    !lower.starts_with("javascript:")
        && !lower.starts_with("place:")
        && !lower.starts_with("data:text/html")
        && (lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("tp://")
            || lower.starts_with("file://"))
}

fn url_dedupe_key(url: &str) -> String {
    let trimmed = url.trim();
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        let normalized_rest = rest.trim_end_matches('/');
        if let Some((host, path)) = normalized_rest.split_once('/') {
            format!("{}://{}/{}", scheme.to_ascii_lowercase(), host.to_ascii_lowercase(), path)
        } else {
            format!("{}://{}", scheme.to_ascii_lowercase(), normalized_rest.to_ascii_lowercase())
        }
    } else {
        trimmed.to_ascii_lowercase()
    }
}

/// Parses Chrome/Edge/Firefox/Zen Netscape `bookmarks.html` into TPbrowser bookmark JSON items.
pub fn parse_netscape_bookmarks_html(html: &str) -> Vec<JsonVal> {
    let mut items = Vec::new();
    let mut folder_stack: Vec<String> = Vec::new();
    let mut pending_folder: Option<String> = None;
    let mut dl_pushed_folder: Vec<bool> = Vec::new();

    let mut pos = 0usize;
    let bytes = html.as_bytes();
    while pos < bytes.len() {
        let Some(rel_lt) = html[pos..].find('<') else {
            break;
        };
        let tag_start = pos + rel_lt;
        let Some(rel_gt) = html[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_gt;
        let tag_inner = html[tag_start + 1..tag_end].trim();
        let lower_tag = tag_inner.to_ascii_lowercase();
        pos = tag_end + 1;

        if lower_tag == "dl" || lower_tag.starts_with("dl ") {
            if let Some(f) = pending_folder.take() {
                let clean = normalize_folder_segment(&f);
                let is_synthetic_root = dl_pushed_folder.is_empty()
                    && matches!(clean.to_ascii_lowercase().as_str(), "bookmarks" | "dấu trang");
                if !clean.is_empty() && !is_synthetic_root {
                    folder_stack.push(clean);
                    dl_pushed_folder.push(true);
                } else {
                    dl_pushed_folder.push(false);
                }
            } else {
                dl_pushed_folder.push(false);
            }
            continue;
        }

        if lower_tag == "/dl" {
            pending_folder = None;
            if let Some(pushed) = dl_pushed_folder.pop() {
                if pushed {
                    folder_stack.pop();
                }
            }
            continue;
        }

        if lower_tag == "h3" || lower_tag.starts_with("h3 ") {
            let lower_rest = html[pos..].to_ascii_lowercase();
            if let Some(close_rel) = lower_rest.find("</h3>") {
                let raw_name = &html[pos..pos + close_rel];
                let decoded = decode_html_entities(raw_name).trim().to_string();
                if !decoded.is_empty() {
                    pending_folder = Some(decoded);
                }
                pos += close_rel + 5;
            }
            continue;
        }

        if lower_tag == "a" || lower_tag.starts_with("a ") {
            let attrs = if tag_inner.len() > 1 {
                &tag_inner[1..]
            } else {
                ""
            };
            let lower_rest = html[pos..].to_ascii_lowercase();
            let (raw_title, next_pos) = if let Some(close_rel) = lower_rest.find("</a>") {
                (&html[pos..pos + close_rel], pos + close_rel + 4)
            } else {
                ("", pos)
            };
            pos = next_pos;

            let Some(href) = extract_html_attr(attrs, "href") else {
                continue;
            };
            let url = href.trim().to_string();
            if !is_browsable_bookmark_url(&url) {
                continue;
            }
            let title_decoded = decode_html_entities(raw_title)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let title = if title_decoded.is_empty() {
                url.clone()
            } else {
                title_decoded
            };
            let folder = folder_stack.join(" / ");
            let keyword = extract_html_attr(attrs, "shortcuturl")
                .or_else(|| extract_html_attr(attrs, "alias"))
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join("").to_ascii_lowercase())
                .unwrap_or_default();

            let mut tags = Vec::new();
            if let Some(raw_tags) = extract_html_attr(attrs, "tags") {
                let mut seen = HashSet::new();
                for part in raw_tags.split(',') {
                    let t = part.trim().trim_start_matches('#').trim();
                    if !t.is_empty() && seen.insert(t.to_ascii_lowercase()) {
                        tags.push(JsonVal::Str(t.to_string()));
                    }
                }
            }

            items.push(JsonVal::obj(vec![
                ("title", JsonVal::Str(title)),
                ("url", JsonVal::Str(url)),
                ("folder", JsonVal::Str(folder)),
                ("tags", JsonVal::Arr(tags)),
                ("keyword", JsonVal::Str(keyword)),
            ]));
        }
    }
    items
}

/// Merges imported bookmarks into existing JSON array, deduplicating by URL.
/// Returns `(merged_json_array, added_count, skipped_duplicates)`.
pub fn merge_bookmarks_json(existing_raw: &str, imported: &[JsonVal]) -> (String, usize, usize) {
    let mut merged = match parse_json(existing_raw.trim()) {
        Ok(JsonVal::Arr(arr)) => arr,
        _ => Vec::new(),
    };
    let mut seen_urls: HashSet<String> = merged
        .iter()
        .filter_map(|item| item.get("url").and_then(JsonVal::as_str))
        .map(url_dedupe_key)
        .collect();

    let mut added = 0usize;
    let mut skipped = 0usize;
    for item in imported {
        let Some(url) = item.get("url").and_then(JsonVal::as_str) else {
            continue;
        };
        let key = url_dedupe_key(url);
        if key.is_empty() || seen_urls.contains(&key) {
            skipped += 1;
            continue;
        }
        seen_urls.insert(key);
        merged.push(item.clone());
        added += 1;
    }
    (JsonVal::Arr(merged).to_json(), added, skipped)
}

#[derive(Default)]
struct ExportFolderNode {
    children: BTreeMap<String, ExportFolderNode>,
    items: Vec<(String, String, String, Vec<String>)>,
}

fn insert_export_node(
    node: &mut ExportFolderNode,
    segments: &[&str],
    entry: (String, String, String, Vec<String>),
) {
    if let Some((first, rest)) = segments.split_first() {
        let child = node.children.entry((*first).to_string()).or_default();
        insert_export_node(child, rest, entry);
    } else {
        node.items.push(entry);
    }
}

fn write_export_node(out: &mut String, node: &ExportFolderNode, indent: usize) {
    let pad = "    ".repeat(indent);
    for (title, url, keyword, tags) in &node.items {
        let mut attrs = format!("HREF=\"{}\"", escape_html(url));
        if !keyword.trim().is_empty() {
            attrs.push_str(&format!(" SHORTCUTURL=\"{}\"", escape_html(keyword.trim())));
        }
        if !tags.is_empty() {
            attrs.push_str(&format!(" TAGS=\"{}\"", escape_html(&tags.join(","))));
        }
        out.push_str(&format!(
            "{}<DT><A {}>{}</A>\n",
            pad,
            attrs,
            escape_html(title)
        ));
    }
    for (folder_name, child) in &node.children {
        out.push_str(&format!("{}<DT><H3>{}</H3>\n", pad, escape_html(folder_name)));
        out.push_str(&format!("{}<DL><p>\n", pad));
        write_export_node(out, child, indent + 1);
        out.push_str(&format!("{}</DL><p>\n", pad));
    }
}

/// Serializes TPbrowser bookmarks JSON into standard Netscape `bookmarks.html`.
pub fn export_netscape_bookmarks_html(bookmarks_raw: &str) -> String {
    let arr = match parse_json(bookmarks_raw.trim()) {
        Ok(JsonVal::Arr(arr)) => arr,
        _ => Vec::new(),
    };
    let mut root = ExportFolderNode::default();
    for item in arr {
        let Some(url) = item.get("url").and_then(JsonVal::as_str).map(str::trim) else {
            continue;
        };
        if url.is_empty() {
            continue;
        }
        let title = item
            .get("title")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(url)
            .to_string();
        let folder = item
            .get("folder")
            .and_then(JsonVal::as_str)
            .map(normalize_folder_segment)
            .unwrap_or_default();
        let keyword = item
            .get("keyword")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let tags: Vec<String> = item
            .get("tags")
            .and_then(JsonVal::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(JsonVal::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let segments: Vec<&str> = folder
            .split('/')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        insert_export_node(&mut root, &segments, (title, url.to_string(), keyword, tags));
    }

    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
         <!-- This is an automatically generated file.\n\
              It will be read and overwritten.\n\
              DO NOT EDIT! -->\n\
         <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n\
         <H1>Bookmarks</H1>\n\
         <DL><p>\n",
    );
    write_export_node(&mut out, &root, 1);
    out.push_str("</DL><p>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_netscape_bookmarks_html_with_entities_tags_and_keywords() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
        <META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
        <TITLE>Bookmarks</TITLE>
        <H1>Bookmarks</H1>
        <DL><p>
          <DT><A HREF="https://google.com">Google &amp; Search</A>
          <DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Work</H3>
          <DL><p>
            <DT><H3>Shopee &amp; Ads</H3>
            <DL><p>
              <DT><A HREF="https://banhang.shopee.vn/" SHORTCUTURL="sp" TAGS="ecom,shop">Kênh Người Bán</A>
              <DT><A HREF="javascript:alert(1)">Bad Bookmarklet</A>
            </DL><p>
          </DL><p>
        </DL><p>"#;
        let parsed = parse_netscape_bookmarks_html(html);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].get("title").and_then(JsonVal::as_str), Some("Google & Search"));
        assert_eq!(parsed[0].get("folder").and_then(JsonVal::as_str), Some(""));
        assert_eq!(parsed[1].get("title").and_then(JsonVal::as_str), Some("Kênh Người Bán"));
        assert_eq!(parsed[1].get("folder").and_then(JsonVal::as_str), Some("Work / Shopee & Ads"));
        assert_eq!(parsed[1].get("keyword").and_then(JsonVal::as_str), Some("sp"));
        let tags: Vec<&str> = parsed[1]
            .get("tags")
            .and_then(JsonVal::as_arr)
            .unwrap()
            .iter()
            .filter_map(JsonVal::as_str)
            .collect();
        assert_eq!(tags, vec!["ecom", "shop"]);
    }

    #[test]
    fn merges_and_roundtrips_bookmarks_html() {
        let existing = r#"[{"title":"Google","url":"https://google.com/","folder":"","tags":[],"keyword":""}]"#;
        let imported = parse_netscape_bookmarks_html(
            r#"<DL><p>
              <DT><A HREF="https://google.com">Google Duplicate</A>
              <DT><H3>AI</H3>
              <DL><p>
                <DT><H3>Tools</H3>
                <DL><p>
                  <DT><A HREF="https://gemini.google.com" SHORTCUTURL="gem" TAGS="ai,chat">Gemini</A>
                </DL><p>
              </DL><p>
            </DL><p>"#,
        );
        let (merged, added, skipped) = merge_bookmarks_json(existing, &imported);
        assert_eq!(added, 1);
        assert_eq!(skipped, 1);
        let exported = export_netscape_bookmarks_html(&merged);
        assert!(exported.contains("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
        assert!(exported.contains("<H3>AI</H3>"));
        assert!(exported.contains("<H3>Tools</H3>"));
        assert!(exported.contains("SHORTCUTURL=\"gem\""));
        let reparsed = parse_netscape_bookmarks_html(&exported);
        assert_eq!(reparsed.len(), 2);
        assert_eq!(reparsed[1].get("folder").and_then(JsonVal::as_str), Some("AI / Tools"));
    }
}
