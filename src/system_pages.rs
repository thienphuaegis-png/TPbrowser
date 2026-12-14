use std::sync::OnceLock;

use crate::screenshot::encode_base64;

const SLEEP_ASTRONAUT_WEBP: &[u8] = include_bytes!("../assets/backgrounds/sleep_astronaut.webp");
const ERROR404_ASTRONAUT_WEBP: &[u8] =
    include_bytes!("../assets/backgrounds/error404_astronaut.webp");

static SLEEP_BG_DATA_URL: OnceLock<String> = OnceLock::new();
static ERROR404_BG_DATA_URL: OnceLock<String> = OnceLock::new();

fn sleep_bg_data_url() -> &'static str {
    SLEEP_BG_DATA_URL
        .get_or_init(|| format!("data:image/webp;base64,{}", encode_base64(SLEEP_ASTRONAUT_WEBP)))
        .as_str()
}

fn error404_bg_data_url() -> &'static str {
    ERROR404_BG_DATA_URL
        .get_or_init(|| {
            format!(
                "data:image/webp;base64,{}",
                encode_base64(ERROR404_ASTRONAUT_WEBP)
            )
        })
        .as_str()
}

/// Escapes untrusted strings (tab title, URL, host) before embedding into internal HTML.
pub(crate) fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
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

/// Describes a user-facing navigation failure in Vietnamese for our custom 404/Error page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NavErrorCopy {
    pub code_label: String,
    pub headline: &'static str,
    pub subtitle: String,
}

/// Maps an HTTP status (`404` or `500..=599`) or Chromium WebView2 failure into localized copy.
/// Returns `None` if the status should not trigger a custom error replacement (e.g. `OPERATION_CANCELED`).
pub(crate) fn error_copy_for_http_status(http_status: i32) -> Option<NavErrorCopy> {
    if http_status == 404 {
        Some(NavErrorCopy {
            code_label: "HTTP 404".to_string(),
            headline: "Úi! Có vẻ như bạn đã bị lạc...",
            subtitle: "Trang bạn đang tìm kiếm không tồn tại hoặc đã được chuyển sang một thiên hà khác.".to_string(),
        })
    } else if (500..=599).contains(&http_status) {
        Some(NavErrorCopy {
            code_label: format!("HTTP {}", http_status),
            headline: "Máy chủ đang tạm thời gián đoạn...",
            subtitle: format!(
                "Trang web phản hồi lỗi hệ thống (HTTP {}). Bạn có thể tải lại sau giây lát hoặc quay về Trang chủ.",
                http_status
            ),
        })
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn error_copy_for_web_error(
    status: webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_ERROR_STATUS,
) -> Option<NavErrorCopy> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN
    {
        return None;
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED {
        return Some(NavErrorCopy {
            code_label: "ERR_INTERNET_DISCONNECTED".to_string(),
            headline: "Mất kết nối Internet...",
            subtitle: "Thiết bị hiện không có kết nối mạng. Hãy kiểm tra lại Wi-Fi hoặc dây mạng rồi thử tải lại.".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED {
        return Some(NavErrorCopy {
            code_label: "ERR_NAME_NOT_RESOLVED".to_string(),
            headline: "Úi! Không tìm thấy địa chỉ này...",
            subtitle: "Tên miền không tồn tại hoặc DNS chưa phản hồi. Hãy kiểm tra lại đường dẫn hoặc tìm kiếm bên dưới.".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT {
        return Some(NavErrorCopy {
            code_label: "ERR_CONNECTION_TIMED_OUT".to_string(),
            headline: "Hết thời gian kết nối...",
            subtitle: "Máy chủ phản hồi quá lâu. Vui lòng thử tải lại trang hoặc kiểm tra đường truyền.".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
    {
        return Some(NavErrorCopy {
            code_label: "ERR_SSL_CERTIFICATE".to_string(),
            headline: "Kết nối chưa được bảo mật...",
            subtitle: "Chứng chỉ SSL/HTTPS của trang web này không hợp lệ hoặc đã hết hạn.".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED {
        return Some(NavErrorCopy {
            code_label: "ERR_CONNECTION_ABORTED".to_string(),
            headline: "Kết nối tới trang web bị gián đoạn...",
            subtitle: "Kết nối đã bị ngắt giữa chừng khi đang tải trang. Bạn có thể thử tải lại.".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET {
        return Some(NavErrorCopy {
            code_label: "ERR_CONNECTION_RESET".to_string(),
            headline: "Kết nối tới máy chủ bị đặt lại...",
            subtitle: "Máy chủ hoặc đường truyền vừa ngắt kết nối (reset). Hãy thử tải lại trang.".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT {
        return Some(NavErrorCopy {
            code_label: "ERR_CANNOT_CONNECT".to_string(),
            headline: "Không thể kết nối tới trang web...",
            subtitle: "Máy chủ đích hiện không phản hồi hoặc từ chối kết nối (kiểm tra lại mạng hoặc Proxy nếu đang bật).".to_string(),
        });
    }
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE {
        return Some(NavErrorCopy {
            code_label: "ERR_SERVER_UNREACHABLE".to_string(),
            headline: "Không thể truy cập máy chủ...",
            subtitle: "Không tìm thấy đường tới máy chủ đích. Hãy kiểm tra lại kết nối mạng hoặc Proxy.".to_string(),
        });
    }
    Some(NavErrorCopy {
        code_label: format!("WEB_ERROR_{}", status.0),
        headline: "Úi! Không tải được trang này...",
        subtitle: "Trình duyệt gặp sự cố khi tải nội dung. Bạn có thể tải lại, quay lại hoặc tìm kiếm bên dưới.".to_string(),
    })
}

fn compact_display_host(url: &str) -> (&str, String) {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed);
    let badge = host
        .trim_start_matches("www.")
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "☾".to_string());
    (host, badge)
}

fn render_space_page(
    page_title: &str,
    mode_class: &str,
    bg_data_url: &str,
    bg_position: &str,
    body_overlay_html: &str,
    script_js: &str,
    click_stage_attr: &str,
) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="vi">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>{title}</title>
<style>
  :root {{
    --bg-sky: #131524;
    --text-main: #f4f7ff;
    --text-muted: #b4bed9;
    --accent-from: #22d3ee;
    --accent-to: #0ea5e9;
    --accent-glow: rgba(34, 211, 238, 0.45);
    --accent-soft: rgba(34, 211, 238, 0.16);
  }}
  * {{ box-sizing: border-box; }}
  html, body {{
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-sky);
    color: var(--text-main);
    font-family: "Segoe UI", -apple-system, BlinkMacSystemFont, "Inter", Roboto, sans-serif;
    user-select: none;
  }}
  .stage {{
    position: relative;
    width: 100%;
    height: 100%;
    background-color: var(--bg-sky);
    overflow: hidden;
  }}
  .scene-bg {{
    position: absolute;
    inset: 0;
    background-image: url('{bg_url}');
    background-position: {bg_pos};
    background-size: cover;
    background-repeat: no-repeat;
  }}
  .scene-bg.mode-404 {{
    background-size: 100% auto;
  }}
  @media (max-width: 980px), (max-aspect-ratio: 13/10) {{
    .scene-bg.mode-404 {{
      background-size: cover;
      background-position: center 26%;
    }}
  }}
  .scene-vignette {{
    position: absolute;
    inset: 0;
    pointer-events: none;
    background:
      linear-gradient(180deg, #131524 0%, rgba(19, 21, 36, 0.22) 10%, rgba(19, 21, 36, 0.0) 22%, rgba(19, 21, 36, 0.0) 54%, rgba(15, 17, 30, 0.72) 78%, rgba(15, 17, 30, 0.94) 100%),
      radial-gradient(ellipse 68% 42% at 50% 84%, rgba(15, 17, 30, 0.88) 0%, rgba(15, 17, 30, 0.0) 100%);
  }}
  .ambient-layer {{
    position: absolute;
    inset: 0;
    pointer-events: none;
  }}
  .twinkle {{
    position: absolute;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: #fef08a;
    box-shadow: 0 0 12px 3px rgba(254, 240, 138, 0.55);
    animation: pulseStar 3.8s ease-in-out infinite;
  }}
  .twinkle.t1 {{ top: 18%; left: 26%; animation-delay: 0s; width: 4px; height: 4px; }}
  .twinkle.t2 {{ top: 24%; left: 71%; animation-delay: 1.1s; }}
  .twinkle.t3 {{ top: 61%; left: 24%; animation-delay: 0.6s; width: 6px; height: 6px; background: #fde68a; }}
  .twinkle.t4 {{ top: 66%; left: 77%; animation-delay: 1.9s; background: #fde68a; }}
  .twinkle.t5 {{ top: 44%; left: 86%; animation-delay: 2.5s; width: 4px; height: 4px; }}
  @keyframes pulseStar {{
    0%, 100% {{ opacity: 0.28; transform: scale(0.85); }}
    50% {{ opacity: 0.95; transform: scale(1.22); }}
  }}
  .content-overlay {{
    position: absolute;
    left: 50%;
    bottom: 6%;
    transform: translateX(-50%);
    width: min(640px, 88vw);
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    z-index: 10;
  }}
  .status-chip {{
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: min(560px, 86vw);
    padding: 5px 13px;
    border-radius: 999px;
    background: rgba(20, 24, 42, 0.72);
    backdrop-filter: blur(10px);
    border: 1px solid rgba(255, 255, 255, 0.13);
    font-size: 12px;
    color: #cbd5e1;
    margin-bottom: 11px;
  }}
  .status-dot {{
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
    background: var(--accent-from);
    box-shadow: 0 0 8px var(--accent-from);
  }}
  .status-chip code {{
    color: #f1f5f9;
    font-family: "Cascadia Code", Consolas, monospace;
    font-size: 11.5px;
    opacity: 0.92;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }}
  h1.hero-title {{
    margin: 0 0 9px 0;
    font-size: clamp(22px, 3vw, 34px);
    font-weight: 800;
    line-height: 1.22;
    letter-spacing: -0.02em;
    color: #ffffff;
    text-shadow: 0 4px 18px rgba(0, 0, 0, 0.65);
  }}
  p.hero-sub {{
    margin: 0 0 20px 0;
    max-width: 480px;
    font-size: 14.5px;
    line-height: 1.55;
    color: var(--text-muted);
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.7);
  }}
  .btn-row {{
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 12px;
    margin-bottom: 16px;
  }}
  .btn-primary {{
    border: 0;
    cursor: pointer;
    padding: 11px 24px;
    border-radius: 999px;
    font-size: 14px;
    font-weight: 700;
    color: #ffffff;
    background: linear-gradient(135deg, var(--accent-from), var(--accent-to));
    box-shadow: 0 0 24px var(--accent-glow), 0 6px 18px rgba(0, 0, 0, 0.35);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    transition: transform 0.16s ease, box-shadow 0.2s ease, filter 0.16s ease;
  }}
  .btn-primary:hover {{
    transform: translateY(-1px);
    filter: brightness(1.07);
    box-shadow: 0 0 32px var(--accent-glow), 0 10px 24px rgba(0, 0, 0, 0.45);
  }}
  .btn-primary:active {{ transform: translateY(0); }}
  .btn-secondary {{
    border: 1px solid rgba(255, 255, 255, 0.22);
    background: rgba(255, 255, 255, 0.08);
    backdrop-filter: blur(10px);
    color: #e6ecff;
    padding: 10px 20px;
    border-radius: 999px;
    font-size: 13.5px;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    transition: background 0.16s ease, border-color 0.16s ease, transform 0.16s ease;
  }}
  .btn-secondary:hover {{
    background: rgba(255, 255, 255, 0.15);
    border-color: rgba(255, 255, 255, 0.34);
    transform: translateY(-1px);
  }}
  .search-form {{
    width: min(360px, 84vw);
    position: relative;
    display: flex;
    align-items: center;
  }}
  .search-input {{
    width: 100%;
    padding: 10px 42px 10px 18px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.18);
    background: rgba(22, 26, 44, 0.72);
    backdrop-filter: blur(12px);
    color: #f8fafc;
    font-size: 13.5px;
    outline: none;
    transition: border-color 0.2s, box-shadow 0.2s, background 0.2s;
  }}
  .search-input::placeholder {{ color: #8c98b8; }}
  .search-input:focus {{
    border-color: var(--accent-from);
    background: rgba(22, 26, 44, 0.92);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }}
  .search-icon-btn {{
    position: absolute;
    right: 6px;
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: #9aa5c4;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }}
  .search-icon-btn:hover {{ color: #ffffff; background: rgba(255,255,255,0.08); }}
  .sleep-tab-pill {{
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 8px 16px;
    border-radius: 14px;
    background: rgba(18, 22, 38, 0.76);
    backdrop-filter: blur(12px);
    border: 1px solid rgba(255, 255, 255, 0.14);
    margin-bottom: 16px;
    max-width: min(520px, 88vw);
  }}
  .favicon-badge {{
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: linear-gradient(135deg, #22d3ee, #0284c7);
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 800;
    font-size: 13px;
    color: #ffffff;
    flex-shrink: 0;
  }}
  .sleep-tab-text {{ text-align: left; min-width: 0; }}
  .sleep-tab-title {{
    font-size: 13px;
    font-weight: 600;
    color: #f1f5f9;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 290px;
  }}
  .sleep-tab-url {{
    font-size: 11.5px;
    color: #94a3b8;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 290px;
  }}
  .ram-badge {{
    padding: 3px 9px;
    border-radius: 999px;
    background: rgba(34, 197, 94, 0.16);
    border: 1px solid rgba(74, 222, 128, 0.30);
    color: #86efac;
    font-size: 11px;
    font-weight: 700;
    white-space: nowrap;
  }}
  .wake-hint {{ font-size: 12px; color: #8c98b8; }}
</style>
</head>
<body>
  <div class="stage" {stage_attr}>
    <div class="scene-bg {mode_cls}"></div>
    <div class="scene-vignette"></div>
    <div class="ambient-layer" aria-hidden="true">
      <div class="twinkle t1"></div>
      <div class="twinkle t2"></div>
      <div class="twinkle t3"></div>
      <div class="twinkle t4"></div>
      <div class="twinkle t5"></div>
    </div>
    {body_overlay}
  </div>
<script>
  function sendIpc(payload) {{
    try {{
      var msg = JSON.stringify(payload);
      if (window.chrome && window.chrome.webview && typeof window.chrome.webview.postMessage === 'function') {{
        window.chrome.webview.postMessage(msg);
      }} else if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(msg);
      }}
    }} catch (_) {{}}
  }}
  {script}
</script>
</body>
</html>"#,
        title = html_escape(page_title),
        bg_url = bg_data_url,
        bg_pos = bg_position,
        mode_cls = mode_class,
        stage_attr = click_stage_attr,
        body_overlay = body_overlay_html,
        script = script_js,
    )
}

/// Renders the custom "Tab Ngủ Đông" sleeping astronaut HTML for unloaded tabs.
pub(crate) fn build_sleep_tab_html(tab_title: &str, tab_url: &str) -> String {
    let display_title = if tab_title.trim().is_empty() {
        "Tab đã ngủ đông"
    } else {
        tab_title.trim()
    };
    let (host, badge_char) = compact_display_host(tab_url);
    let page_title = format!("☾ {} — Đang ngủ đông", display_title);
    let overlay = format!(
        r#"<div class="content-overlay" onclick="event.stopPropagation(); wakeTab();">
      <div class="status-chip">
        <span class="status-dot"></span>
        <span>Tab đang ngủ đông • Tiết kiệm tài nguyên hệ thống</span>
      </div>
      <h1 class="hero-title">Đang ngủ để tiết kiệm RAM...</h1>
      <div class="sleep-tab-pill">
        <div class="favicon-badge">{badge}</div>
        <div class="sleep-tab-text">
          <div class="sleep-tab-title">{title}</div>
          <div class="sleep-tab-url">{url}</div>
        </div>
        <span class="ram-badge">Đã giải phóng RAM</span>
      </div>
      <div class="btn-row">
        <button class="btn-primary" type="button" onclick="wakeTab()">
          <span>⚡</span>
          <span>Đánh thức Tab này</span>
        </button>
      </div>
      <div class="wake-hint">Mẹo: Bấm vào bất kỳ đâu trên trang này để đánh thức ngay</div>
    </div>"#,
        badge = html_escape(&badge_char),
        title = html_escape(display_title),
        url = html_escape(if host.is_empty() { tab_url } else { tab_url }),
    );
    let script = r#"function wakeTab() { sendIpc({ cmd: 'wake_this_tab' }); }"#;
    render_space_page(
        &page_title,
        "mode-sleep",
        sleep_bg_data_url(),
        "center 38%",
        &overlay,
        script,
        r#"onclick="wakeTab()""#,
    )
}

/// Renders the custom 404 / network error astronaut HTML with home, back, reload, and search controls.
pub(crate) fn build_error_404_html(
    failed_url: &str,
    code_label: &str,
    headline: &str,
    subtitle: &str,
) -> String {
    let overlay = format!(
        r#"<div class="content-overlay">
      <div class="status-chip">
        <span class="status-dot"></span>
        <span>{code}</span>
        <span>•</span>
        <code>{url}</code>
      </div>
      <h1 class="hero-title">{headline}</h1>
      <p class="hero-sub">{subtitle}</p>
      <div class="btn-row">
        <button class="btn-primary" type="button" onclick="sendIpc({{ cmd: 'go_home' }})">
          <span>Trở về Trang chủ</span>
        </button>
        <button class="btn-secondary" type="button" onclick="sendIpc({{ cmd: 'error_go_back' }})">
          <span>Quay lại</span>
        </button>
        <button class="btn-secondary" type="button" onclick="sendIpc({{ cmd: 'reload' }})">
          <span>↻ Tải lại</span>
        </button>
      </div>
      <form class="search-form" onsubmit="return submitErrorSearch(event);">
        <input class="search-input" id="searchInput" type="text" placeholder="Tìm kiếm..." autocomplete="off" />
        <button class="search-icon-btn" type="submit" aria-label="Tìm kiếm">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="11" cy="11" r="8"></circle>
            <line x1="21" y1="21" x2="16.65" y2="16.65"></line>
          </svg>
        </button>
      </form>
    </div>"#,
        code = html_escape(code_label),
        url = html_escape(failed_url),
        headline = html_escape(headline),
        subtitle = html_escape(subtitle),
    );
    let script = r#"
      function submitErrorSearch(e) {
        if (e) e.preventDefault();
        var el = document.getElementById('searchInput');
        var q = el ? el.value.trim() : '';
        if (!q) return false;
        sendIpc({ cmd: 'navigate_active', url: q });
        return false;
      }
    "#;
    render_space_page(
        &format!("{} — TPbrowser", code_label),
        "mode-404",
        error404_bg_data_url(),
        "center 24%",
        &overlay,
        script,
        "",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_tab_html_embeds_escaped_title_url_and_wake_ipc() {
        let html = build_sleep_tab_html("Tin tức <XSS>", "https://example.com/?a=1&b=2");
        assert!(html.contains("data:image/webp;base64,"));
        assert!(html.contains("Đang ngủ để tiết kiệm RAM..."));
        assert!(html.contains("Tin tức &lt;XSS&gt;"));
        assert!(html.contains("https://example.com/?a=1&amp;b=2"));
        assert!(html.contains("wake_this_tab"));
        assert!(html.contains("--accent-from: #22d3ee"));
    }

    #[test]
    fn error_404_html_embeds_actions_search_and_escaped_url() {
        let html = build_error_404_html(
            "https://example.com/<bad>",
            "HTTP 404",
            "Úi! Có vẻ như bạn đã bị lạc...",
            "Trang bạn đang tìm kiếm không tồn tại.",
        );
        assert!(html.contains("data:image/webp;base64,"));
        assert!(html.contains("mode-404"));
        assert!(html.contains("HTTP 404"));
        assert!(html.contains("https://example.com/&lt;bad&gt;"));
        assert!(html.contains("Trở về Trang chủ"));
        assert!(html.contains("error_go_back"));
        assert!(html.contains("navigate_active"));
        assert!(html.contains("Tìm kiếm..."));
    }

    #[test]
    fn http_error_mapping_handles_404_5xx_and_ignores_200() {
        let e404 = error_copy_for_http_status(404).expect("404 mapped");
        assert_eq!(e404.code_label, "HTTP 404");
        assert!(e404.headline.contains("bị lạc"));

        let e502 = error_copy_for_http_status(502).expect("502 mapped");
        assert_eq!(e502.code_label, "HTTP 502");

        assert!(error_copy_for_http_status(200).is_none());
        assert!(error_copy_for_http_status(302).is_none());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn web_error_mapping_ignores_canceled_and_maps_dns_disconnect() {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
            COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
            COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET,
            COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
            COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
            COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
            COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE,
        };
        assert!(error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED).is_none());
        assert_eq!(
            error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED)
                .unwrap()
                .code_label,
            "ERR_INTERNET_DISCONNECTED"
        );
        assert_eq!(
            error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED)
                .unwrap()
                .code_label,
            "ERR_NAME_NOT_RESOLVED"
        );
        assert_eq!(
            error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED)
                .unwrap()
                .code_label,
            "ERR_CONNECTION_ABORTED"
        );
        assert_eq!(
            error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET)
                .unwrap()
                .code_label,
            "ERR_CONNECTION_RESET"
        );
        assert_eq!(
            error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT)
                .unwrap()
                .code_label,
            "ERR_CANNOT_CONNECT"
        );
        assert_eq!(
            error_copy_for_web_error(COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE)
                .unwrap()
                .code_label,
            "ERR_SERVER_UNREACHABLE"
        );
    }
}
