#![allow(dead_code)]

use std::{fs, path::Path};

use wry::WebView;
#[cfg(target_os = "windows")]
use wry::WebViewExtWindows;

#[cfg(target_os = "windows")]
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2,
};
#[cfg(target_os = "windows")]
use windows_core::HSTRING;

use crate::json_mini::{parse_json, JsonVal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CdpKeySpec {
    pub key: &'static str,
    pub code: &'static str,
    pub windows_vk: i64,
    pub text: Option<&'static str>,
}

pub fn normalize_cdp_click_button(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "right" | "secondary" => "right",
        "middle" | "auxiliary" => "middle",
        _ => "left",
    }
}

pub fn map_cdp_key_spec(raw: &str) -> Result<CdpKeySpec, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Key name must not be empty".to_string());
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "enter" | "return" => Ok(CdpKeySpec {
            key: "Enter",
            code: "Enter",
            windows_vk: 13,
            text: Some("\r"),
        }),
        "tab" => Ok(CdpKeySpec {
            key: "Tab",
            code: "Tab",
            windows_vk: 9,
            text: None,
        }),
        "escape" | "esc" => Ok(CdpKeySpec {
            key: "Escape",
            code: "Escape",
            windows_vk: 27,
            text: None,
        }),
        "backspace" => Ok(CdpKeySpec {
            key: "Backspace",
            code: "Backspace",
            windows_vk: 8,
            text: None,
        }),
        "delete" | "del" => Ok(CdpKeySpec {
            key: "Delete",
            code: "Delete",
            windows_vk: 46,
            text: None,
        }),
        "space" | " " => Ok(CdpKeySpec {
            key: " ",
            code: "Space",
            windows_vk: 32,
            text: Some(" "),
        }),
        "arrowup" | "up" => Ok(CdpKeySpec {
            key: "ArrowUp",
            code: "ArrowUp",
            windows_vk: 38,
            text: None,
        }),
        "arrowdown" | "down" => Ok(CdpKeySpec {
            key: "ArrowDown",
            code: "ArrowDown",
            windows_vk: 40,
            text: None,
        }),
        "arrowleft" | "left" => Ok(CdpKeySpec {
            key: "ArrowLeft",
            code: "ArrowLeft",
            windows_vk: 37,
            text: None,
        }),
        "arrowright" | "right" => Ok(CdpKeySpec {
            key: "ArrowRight",
            code: "ArrowRight",
            windows_vk: 39,
            text: None,
        }),
        "home" => Ok(CdpKeySpec {
            key: "Home",
            code: "Home",
            windows_vk: 36,
            text: None,
        }),
        "end" => Ok(CdpKeySpec {
            key: "End",
            code: "End",
            windows_vk: 35,
            text: None,
        }),
        "pageup" => Ok(CdpKeySpec {
            key: "PageUp",
            code: "PageUp",
            windows_vk: 33,
            text: None,
        }),
        "pagedown" => Ok(CdpKeySpec {
            key: "PageDown",
            code: "PageDown",
            windows_vk: 34,
            text: None,
        }),
        _ => Err(format!(
            "Unsupported key '{}'. Use Enter, Tab, Escape, Backspace, Delete, Space, ArrowUp/Down/Left/Right, Home, End, PageUp, PageDown, or use 'text' for typing.",
            trimmed
        )),
    }
}

pub fn extract_cdp_root_node_id(raw_json: &str) -> Result<i64, String> {
    let val = parse_json(raw_json).map_err(|e| format!("Invalid DOM.getDocument JSON: {}", e))?;
    let id = val
        .get("root")
        .and_then(|r| r.get("nodeId"))
        .and_then(JsonVal::as_u64)
        .unwrap_or(0) as i64;
    if id <= 0 {
        return Err("CDP DOM.getDocument returned no root nodeId".to_string());
    }
    Ok(id)
}

pub fn extract_cdp_node_id(raw_json: &str, selector: &str) -> Result<i64, String> {
    let val = parse_json(raw_json).map_err(|e| format!("Invalid DOM.querySelector JSON: {}", e))?;
    let id = val.get("nodeId").and_then(JsonVal::as_u64).unwrap_or(0) as i64;
    if id <= 0 {
        return Err(format!("No element matched selector '{}'", selector));
    }
    Ok(id)
}

pub fn parse_box_model_center(raw_json: &str) -> Result<(f64, f64), String> {
    let val = parse_json(raw_json).map_err(|e| format!("Invalid DOM.getBoxModel JSON: {}", e))?;
    let model = val
        .get("model")
        .ok_or_else(|| "CDP DOM.getBoxModel returned no model (element may be hidden)".to_string())?;

    let quad = model
        .get("border")
        .and_then(JsonVal::as_arr)
        .filter(|arr| arr.len() >= 8)
        .or_else(|| {
            model
                .get("content")
                .and_then(JsonVal::as_arr)
                .filter(|arr| arr.len() >= 8)
        })
        .ok_or_else(|| "CDP DOM.getBoxModel quad unavailable".to_string())?;

    let mut xs = [0.0f64; 4];
    let mut ys = [0.0f64; 4];
    for i in 0..4 {
        xs[i] = quad[i * 2]
            .as_f64()
            .ok_or_else(|| "Invalid quad X coordinate".to_string())?;
        ys[i] = quad[i * 2 + 1]
            .as_f64()
            .ok_or_else(|| "Invalid quad Y coordinate".to_string())?;
    }
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (max_x - min_x).abs() < 0.5 && (max_y - min_y).abs() < 0.5 {
        return Err("Matched element has zero layout size".to_string());
    }
    Ok(((min_x + max_x) * 0.5, (min_y + max_y) * 0.5))
}

pub fn normalize_cdp_file_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty file path in files list".to_string());
    }
    let p = Path::new(trimmed);
    if !p.is_file() {
        return Err(format!("File does not exist on disk: {}", trimmed));
    }
    let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = abs.to_string_lossy().to_string();
    // Chromium CDP DOM.setFileInputFiles rejects Win32 verbatim prefix `\\?\`.
    let clean = s.strip_prefix("\\\\?\\").unwrap_or(&s).to_string();
    Ok(clean)
}

#[cfg(target_os = "windows")]
fn call_cdp_core<F>(core: &ICoreWebView2, method: &str, params_json: &str, callback: F)
where
    F: FnOnce(Result<String, String>) + 'static,
{
    let method_clean = method.trim();
    if method_clean.is_empty() {
        callback(Err("CDP method must not be empty".to_string()));
        return;
    }
    let params_clean = if params_json.trim().is_empty() {
        "{}"
    } else {
        params_json.trim()
    };
    let method_name = method_clean.to_string();
    let method_hs = HSTRING::from(method_clean);
    let params_hs = HSTRING::from(params_clean);
    let cb_cell: std::rc::Rc<std::cell::RefCell<Option<Box<dyn FnOnce(Result<String, String>)>>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Some(Box::new(callback))));
    let cb_handler = std::rc::Rc::clone(&cb_cell);
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, raw_json| {
        if let Some(cb) = cb_handler.borrow_mut().take() {
            if let Err(err) = hr {
                cb(Err(format!("CDP {} failed: {}", method_name, err)));
            } else if raw_json.trim().is_empty() {
                cb(Ok("{}".to_string()));
            } else {
                cb(Ok(raw_json));
            }
        }
        Ok(())
    }));
    if let Err(e) = unsafe { core.CallDevToolsProtocolMethod(&method_hs, &params_hs, &handler) } {
        if let Some(cb) = cb_cell.borrow_mut().take() {
            cb(Err(format!("CallDevToolsProtocolMethod({}) failed: {}", method_clean, e)));
        }
    }
}

pub fn call_cdp_method<F>(wv: &WebView, method: &str, params_json: &str, callback: F)
where
    F: FnOnce(Result<String, String>) + 'static,
{
    #[cfg(target_os = "windows")]
    {
        let core = wv.webview();
        call_cdp_core(&core, method, params_json, callback);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (wv, method, params_json);
        callback(Err("WebView2 CDP is only supported on Windows".to_string()));
    }
}

#[cfg(target_os = "windows")]
fn resolve_selector_node_core<F>(core: ICoreWebView2, selector: String, callback: F)
where
    F: FnOnce(Result<i64, String>) + 'static,
{
    if selector.trim().is_empty() {
        callback(Err("Selector must not be empty".to_string()));
        return;
    }
    let core_q = core.clone();
    call_cdp_core(
        &core,
        "DOM.getDocument",
        r#"{"depth":0,"pierce":true}"#,
        move |doc_res| match doc_res.and_then(|raw| extract_cdp_root_node_id(&raw)) {
            Ok(root_id) => {
                let q_params = JsonVal::obj(vec![
                    ("nodeId", JsonVal::Num(root_id as f64)),
                    ("selector", JsonVal::Str(selector.clone())),
                ])
                .to_json();
                call_cdp_core(&core_q, "DOM.querySelector", &q_params, move |q_res| {
                    callback(q_res.and_then(|raw| extract_cdp_node_id(&raw, &selector)));
                });
            }
            Err(e) => callback(Err(e)),
        },
    );
}

#[cfg(target_os = "windows")]
fn resolve_selector_center_core<F>(core: ICoreWebView2, selector: String, callback: F)
where
    F: FnOnce(Result<(i64, f64, f64), String>) + 'static,
{
    let core_scroll = core.clone();
    resolve_selector_node_core(core, selector, move |node_res| match node_res {
        Ok(node_id) => {
            let core_box = core_scroll.clone();
            let nid_json = JsonVal::obj(vec![("nodeId", JsonVal::Num(node_id as f64))]).to_json();
            let nid_json_box = nid_json.clone();
            call_cdp_core(&core_scroll, "DOM.scrollIntoViewIfNeeded", &nid_json, move |_scroll_res| {
                call_cdp_core(&core_box, "DOM.getBoxModel", &nid_json_box, move |box_res| {
                    match box_res.and_then(|raw| parse_box_model_center(&raw)) {
                        Ok((cx, cy)) => callback(Ok((node_id, cx, cy))),
                        Err(e) => callback(Err(e)),
                    }
                });
            });
        }
        Err(e) => callback(Err(e)),
    });
}

#[cfg(target_os = "windows")]
fn dispatch_click_core<F>(
    core: ICoreWebView2,
    x: f64,
    y: f64,
    button: &'static str,
    click_count: u32,
    callback: F,
) where
    F: FnOnce(Result<(), String>) + 'static,
{
    let moved_params = JsonVal::obj(vec![
        ("type", JsonVal::Str("mouseMoved".to_string())),
        ("x", JsonVal::Num(x)),
        ("y", JsonVal::Num(y)),
        ("button", JsonVal::Str("none".to_string())),
    ])
    .to_json();
    let core_press = core.clone();
    call_cdp_core(&core, "Input.dispatchMouseEvent", &moved_params, move |res| {
        if let Err(e) = res {
            callback(Err(e));
            return;
        }
        let pressed_params = JsonVal::obj(vec![
            ("type", JsonVal::Str("mousePressed".to_string())),
            ("x", JsonVal::Num(x)),
            ("y", JsonVal::Num(y)),
            ("button", JsonVal::Str(button.to_string())),
            ("clickCount", JsonVal::Num(click_count as f64)),
        ])
        .to_json();
        let core_rel = core_press.clone();
        call_cdp_core(&core_press, "Input.dispatchMouseEvent", &pressed_params, move |res| {
            if let Err(e) = res {
                callback(Err(e));
                return;
            }
            let released_params = JsonVal::obj(vec![
                ("type", JsonVal::Str("mouseReleased".to_string())),
                ("x", JsonVal::Num(x)),
                ("y", JsonVal::Num(y)),
                ("button", JsonVal::Str(button.to_string())),
                ("clickCount", JsonVal::Num(click_count as f64)),
            ])
            .to_json();
            call_cdp_core(&core_rel, "Input.dispatchMouseEvent", &released_params, move |res| {
                callback(res.map(|_| ()));
            });
        });
    });
}

#[cfg(target_os = "windows")]
fn dispatch_key_core<F>(core: ICoreWebView2, spec: CdpKeySpec, callback: F)
where
    F: FnOnce(Result<(), String>) + 'static,
{
    let mut down_fields = vec![
        (
            "type",
            JsonVal::Str(if spec.text.is_some() { "rawKeyDown" } else { "keyDown" }.to_string()),
        ),
        ("key", JsonVal::Str(spec.key.to_string())),
        ("code", JsonVal::Str(spec.code.to_string())),
        ("windowsVirtualKeyCode", JsonVal::Num(spec.windows_vk as f64)),
        ("nativeVirtualKeyCode", JsonVal::Num(spec.windows_vk as f64)),
    ];
    if let Some(txt) = spec.text {
        down_fields.push(("text", JsonVal::Str(txt.to_string())));
        down_fields.push(("unmodifiedText", JsonVal::Str(txt.to_string())));
    }
    let down_json = JsonVal::obj(down_fields).to_json();
    let core_up = core.clone();
    call_cdp_core(&core, "Input.dispatchKeyEvent", &down_json, move |res| {
        if let Err(e) = res {
            callback(Err(e));
            return;
        }
        let up_json = JsonVal::obj(vec![
            ("type", JsonVal::Str("keyUp".to_string())),
            ("key", JsonVal::Str(spec.key.to_string())),
            ("code", JsonVal::Str(spec.code.to_string())),
            ("windowsVirtualKeyCode", JsonVal::Num(spec.windows_vk as f64)),
            ("nativeVirtualKeyCode", JsonVal::Num(spec.windows_vk as f64)),
        ])
        .to_json();
        call_cdp_core(&core_up, "Input.dispatchKeyEvent", &up_json, move |res| {
            callback(res.map(|_| ()));
        });
    });
}

pub fn cdp_set_file_input_files<F>(wv: &WebView, selector: &str, files: Vec<String>, callback: F)
where
    F: FnOnce(Result<String, String>) + 'static,
{
    if files.is_empty() {
        callback(Err("Missing non-empty 'files' list".to_string()));
        return;
    }
    let mut normalized = Vec::with_capacity(files.len());
    for f in &files {
        match normalize_cdp_file_path(f) {
            Ok(p) => normalized.push(p),
            Err(e) => {
                callback(Err(e));
                return;
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let core = wv.webview();
        let core_set = core.clone();
        let selector_owned = selector.trim().to_string();
        let selector_for_err = selector_owned.clone();
        resolve_selector_node_core(core, selector_owned, move |node_res| match node_res {
            Ok(node_id) => {
                let files_json_arr: Vec<JsonVal> =
                    normalized.iter().map(|s| JsonVal::Str(s.clone())).collect();
                let params = JsonVal::obj(vec![
                    ("nodeId", JsonVal::Num(node_id as f64)),
                    ("files", JsonVal::Arr(files_json_arr.clone())),
                ])
                .to_json();
                call_cdp_core(&core_set, "DOM.setFileInputFiles", &params, move |res| match res {
                    Ok(_) => callback(Ok(JsonVal::obj(vec![
                        ("ok", JsonVal::Bool(true)),
                        ("selector", JsonVal::Str(selector_for_err)),
                        ("node_id", JsonVal::Num(node_id as f64)),
                        ("files", JsonVal::Arr(files_json_arr)),
                    ])
                    .to_json())),
                    Err(e) => callback(Err(e)),
                });
            }
            Err(e) => callback(Err(e)),
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (wv, selector, normalized);
        callback(Err("WebView2 CDP is only supported on Windows".to_string()));
    }
}

pub fn cdp_click_target<F>(
    wv: &WebView,
    selector: Option<String>,
    coords: Option<(f64, f64)>,
    button: &str,
    click_count: u32,
    callback: F,
) where
    F: FnOnce(Result<String, String>) + 'static,
{
    let btn = normalize_cdp_click_button(button);
    let count = click_count.clamp(1, 3);
    #[cfg(target_os = "windows")]
    {
        let core = wv.webview();
        if let Some((x, y)) = coords {
            let sel_label = selector.unwrap_or_default();
            dispatch_click_core(core, x, y, btn, count, move |res| match res {
                Ok(()) => callback(Ok(JsonVal::obj(vec![
                    ("ok", JsonVal::Bool(true)),
                    ("x", JsonVal::Num(x)),
                    ("y", JsonVal::Num(y)),
                    ("selector", JsonVal::Str(sel_label)),
                    ("button", JsonVal::Str(btn.to_string())),
                    ("click_count", JsonVal::Num(count as f64)),
                ])
                .to_json())),
                Err(e) => callback(Err(e)),
            });
            return;
        }
        let Some(sel) = selector.filter(|s| !s.trim().is_empty()) else {
            callback(Err("Provide 'selector' or both 'x' and 'y'".to_string()));
            return;
        };
        let core_click = core.clone();
        let sel_label = sel.clone();
        resolve_selector_center_core(core, sel, move |res| match res {
            Ok((node_id, cx, cy)) => {
                dispatch_click_core(core_click, cx, cy, btn, count, move |click_res| match click_res {
                    Ok(()) => callback(Ok(JsonVal::obj(vec![
                        ("ok", JsonVal::Bool(true)),
                        ("x", JsonVal::Num(cx)),
                        ("y", JsonVal::Num(cy)),
                        ("node_id", JsonVal::Num(node_id as f64)),
                        ("selector", JsonVal::Str(sel_label)),
                        ("button", JsonVal::Str(btn.to_string())),
                        ("click_count", JsonVal::Num(count as f64)),
                    ])
                    .to_json())),
                    Err(e) => callback(Err(e)),
                });
            }
            Err(e) => callback(Err(e)),
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (wv, selector, coords, btn, count);
        callback(Err("WebView2 CDP is only supported on Windows".to_string()));
    }
}

pub fn cdp_type_target<F>(
    wv: &WebView,
    selector: Option<String>,
    text: Option<String>,
    key: Option<String>,
    submit_enter: bool,
    callback: F,
) where
    F: FnOnce(Result<String, String>) + 'static,
{
    let text_opt = text.filter(|s| !s.is_empty());
    let key_spec_opt = match key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(k) => match map_cdp_key_spec(k) {
            Ok(spec) => Some(spec),
            Err(e) => {
                callback(Err(e));
                return;
            }
        },
        None => None,
    };

    if text_opt.is_none() && key_spec_opt.is_none() && !submit_enter {
        callback(Err("Provide 'text', 'key', or 'submit_enter: true'".to_string()));
        return;
    }

    #[cfg(target_os = "windows")]
    {
        let core = wv.webview();
        let typed_chars = text_opt.as_ref().map(|s| s.chars().count()).unwrap_or(0);
        let key_name = key_spec_opt.map(|k| k.key.to_string()).unwrap_or_default();

        let run_input_chain = move |core_in: ICoreWebView2, cb_done: Box<dyn FnOnce(Result<(), String>)>| {
            let step_keys = move |core_k: ICoreWebView2, cb_k: Box<dyn FnOnce(Result<(), String>)>| {
                if let Some(spec) = key_spec_opt {
                    let core_enter = core_k.clone();
                    dispatch_key_core(core_k, spec, move |r| {
                        if let Err(e) = r {
                            cb_k(Err(e));
                        } else if submit_enter && spec.key != "Enter" {
                            if let Ok(enter_spec) = map_cdp_key_spec("Enter") {
                                dispatch_key_core(core_enter, enter_spec, cb_k);
                            } else {
                                cb_k(Ok(()));
                            }
                        } else {
                            cb_k(Ok(()));
                        }
                    });
                } else if submit_enter {
                    if let Ok(enter_spec) = map_cdp_key_spec("Enter") {
                        dispatch_key_core(core_k, enter_spec, cb_k);
                    } else {
                        cb_k(Ok(()));
                    }
                } else {
                    cb_k(Ok(()));
                }
            };

            if let Some(txt) = text_opt {
                let params = JsonVal::obj(vec![("text", JsonVal::Str(txt))]).to_json();
                let core_after = core_in.clone();
                call_cdp_core(&core_in, "Input.insertText", &params, move |res| match res {
                    Ok(_) => step_keys(core_after, cb_done),
                    Err(e) => cb_done(Err(e)),
                });
            } else {
                step_keys(core_in, cb_done);
            }
        };

        let cb_cell = std::rc::Rc::new(std::cell::RefCell::new(Some(callback)));
        let make_finish = || -> Box<dyn FnOnce(Result<(), String>)> {
            let cb_cell = std::rc::Rc::clone(&cb_cell);
            let key_name = key_name.clone();
            Box::new(move |res: Result<(), String>| {
                if let Some(cb) = cb_cell.borrow_mut().take() {
                    match res {
                        Ok(()) => cb(Ok(JsonVal::obj(vec![
                            ("ok", JsonVal::Bool(true)),
                            ("typed_chars", JsonVal::Num(typed_chars as f64)),
                            ("key", JsonVal::Str(key_name)),
                            ("submit_enter", JsonVal::Bool(submit_enter)),
                        ])
                        .to_json())),
                        Err(e) => cb(Err(e)),
                    }
                }
            })
        };

        if let Some(sel) = selector.filter(|s| !s.trim().is_empty()) {
            let core_click = core.clone();
            let core_after = core.clone();
            let finish_ok = make_finish();
            let finish_err = make_finish();
            resolve_selector_center_core(core, sel, move |res| match res {
                Ok((_nid, cx, cy)) => {
                    dispatch_click_core(core_click, cx, cy, "left", 1, move |click_res| match click_res {
                        Ok(()) => run_input_chain(core_after, finish_ok),
                        Err(e) => finish_ok(Err(e)),
                    });
                }
                Err(e) => finish_err(Err(e)),
            });
        } else {
            run_input_chain(core, make_finish());
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (wv, selector, text_opt, key_spec_opt, submit_enter);
        callback(Err("WebView2 CDP is only supported on Windows".to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_cdp_node_id_parses_valid_and_missing_nodes() {
        assert_eq!(
            extract_cdp_root_node_id(r#"{"root":{"nodeId":1,"childNodeCount":2}}"#).unwrap(),
            1
        );
        assert!(extract_cdp_root_node_id(r#"{"root":{"nodeId":0}}"#).is_err());
        assert_eq!(
            extract_cdp_node_id(r#"{"nodeId":42}"#, "input[type=file]").unwrap(),
            42
        );
        let err = extract_cdp_node_id(r#"{"nodeId":0}"#, "#missing").unwrap_err();
        assert!(err.contains("#missing"));
    }

    #[test]
    fn parse_box_model_center_computes_midpoint_and_rejects_zero_box() {
        let ok_json = r#"{"model":{"border":[100,200,300,200,300,260,100,260]}}"#;
        let (x, y) = parse_box_model_center(ok_json).unwrap();
        assert!((x - 200.0).abs() < 0.01);
        assert!((y - 230.0).abs() < 0.01);

        let zero_json = r#"{"model":{"content":[10,10,10,10,10,10,10,10]}}"#;
        assert!(parse_box_model_center(zero_json).is_err());
    }

    #[test]
    fn normalize_cdp_click_button_and_key_mapping() {
        assert_eq!(normalize_cdp_click_button("RIGHT"), "right");
        assert_eq!(normalize_cdp_click_button("middle"), "middle");
        assert_eq!(normalize_cdp_click_button("weird"), "left");

        let enter = map_cdp_key_spec("enter").unwrap();
        assert_eq!(enter.windows_vk, 13);
        assert_eq!(enter.key, "Enter");
        assert_eq!(map_cdp_key_spec("esc").unwrap().windows_vk, 27);
        assert!(map_cdp_key_spec("F99").is_err());
    }

    #[test]
    fn normalize_cdp_file_path_strips_verbatim_prefix_for_existing_file() {
        let p = normalize_cdp_file_path("Cargo.toml").unwrap();
        assert!(!p.starts_with(r"\\?\"));
        assert!(p.ends_with("Cargo.toml"));
        assert!(normalize_cdp_file_path("nonexistent_file_123456.png").is_err());
    }
}
