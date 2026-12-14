import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_devtools_command_is_wired():
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    assert "OpenDevTools" in source
    assert "open_devtools" in source
    assert "devtools" in titlebar


def test_mobile_preview_controls_and_emulation_are_wired():
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")

    assert "SetMobilePreview" in source
    assert "Emulation.setDeviceMetricsOverride" in source
    assert "Emulation.clearDeviceMetricsOverride" in source
    assert "Emulation.setTouchEmulationEnabled" in source
    assert "__tpMobilePreviewFrame" in source
    assert "valid_mobile_preview_size" in source
    assert "set_mobile_preview" in titlebar
    assert "clear_mobile_preview" in titlebar
    assert "width:390, height:844" in titlebar
    assert "width:412, height:915" in titlebar
    assert "Number.isInteger(w)" in titlebar


def test_devtools_mobile_preview_panel_targets_the_inspected_tab():
    ext_dir = ROOT / "extensions/tpbrowser_mobile_preview"
    manifest = json.loads((ext_dir / "manifest.json").read_text(encoding="utf-8"))
    devtools_js = (ext_dir / "devtools.js").read_text(encoding="utf-8")
    panel_html = (ext_dir / "panel.html").read_text(encoding="utf-8")
    panel_js = (ext_dir / "panel.js").read_text(encoding="utf-8")
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")

    assert manifest["manifest_version"] == 3
    assert manifest["devtools_page"] == "devtools.html"
    assert "chrome.devtools.panels.create" in devtools_js
    assert "chrome.devtools.inspectedWindow.eval" in panel_js
    assert "window.chrome.webview.postMessage" in panel_js
    for control in ("390", "844", "412", "915", "mobile-preview-custom", "mobile-preview-clear"):
        assert control in panel_html
    assert "sender_tab_id" in source
    assert "tpbrowser_mobile_preview" in source
    assert "tab_id: sender_tab_id" in source
    assert "Some(id) => self.tabs.iter().find(|tab| tab.id == id)" in source
    assert "None => self.tabs.get(self.active_idx)" in source


def test_reader_mode_command_is_wired():
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    assert "ToggleReaderMode" in source
    assert "reader_mode" in source
    assert "reader_mode" in titlebar


def test_mcp_remains_enabled():
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    assert "mod mcp_server;" in source
    assert "McpDispatch" in source


def test_screenshot_capture_preview_and_mcp_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    screenshot_rs = (ROOT / "src/screenshot.rs").read_text(encoding="utf-8")
    mcp_rs = (ROOT / "src/mcp_server.rs").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    settings = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    ai_panel = (ROOT / "src/ai_panel.html").read_text(encoding="utf-8")

    assert "mod screenshot;" in main_rs
    assert "CapturePreview" in main_rs
    assert "CapturePreviewCompletedHandler" in main_rs
    assert "CallDevToolsProtocolMethod" in main_rs
    assert "Page.captureScreenshot" in main_rs
    assert '"tp_screenshot"' in main_rs
    assert '"tp_screenshot"' in mcp_rs
    assert "full_page" in mcp_rs
    assert "CaptureScreenshot" in main_rs
    assert "StartAreaScreenshot" in main_rs
    assert "SaveAnnotatedScreenshot" in main_rs
    assert "AskAiWithScreenshot" in main_rs
    assert "GdipCreateBitmapFromStream" in screenshot_rs
    assert "GdipCloneBitmapAreaI" in screenshot_rs
    assert "decode_base64" in screenshot_rs
    assert "OpenClipboard" in screenshot_rs
    assert 'id="btn_screenshot"' in titlebar
    assert 'id="tb_screenshot_popover"' in titlebar
    assert 'id="v_shot_btn"' not in tab_shell
    assert "capture_screenshot" in tab_shell
    assert '["screenshot"' in settings
    assert '["screenshot_area"' in settings
    assert '["screenshot_full"' in settings
    assert "__tpStartAreaScreenshot" in content_js
    assert "__tpOpenScreenshotEditor" in content_js
    assert "__tpOnScreenshotCaptured" in content_js
    assert "pixelateRect" in content_js
    assert "triggerCoworkWithImage" in ai_panel
    assert ".innerHTML" not in content_js
    assert ".outerHTML" not in content_js
    assert "insertAdjacentHTML" not in content_js


def test_dynamic_betting_ad_shield_preserves_widgets_and_youtube():
    import json
    import subprocess

    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    assert "isBettingHeuristicBypassedHost" in content_js
    assert "isProtectedTpOrMediaSurface" in content_js
    assert "cleanDynamicBettingOverlays" in content_js
    assert "restoreBettingHiddenElements" in content_js
    assert "installPopunderWindowOpenGuard" in content_js

    node_script = r"""
const fs = require("fs");
const vm = require("vm");
const src = fs.readFileSync(process.argv[1], "utf8");

function makeClassList(el) {
  return {
    _set: new Set(),
    add(...args) { args.forEach(a => this._set.add(a)); },
    remove(...args) { args.forEach(a => this._set.delete(a)); },
    contains(a) { return this._set.has(a); },
  };
}

function makeStyle() {
  const map = {};
  return {
    setProperty(k, v) { map[k] = v; },
    getPropertyValue(k) { return map[k] || ""; },
    removeProperty(k) { delete map[k]; },
    _map: map,
  };
}

function makeEl(tag, opts = {}) {
  const el = {
    nodeType: 1,
    tagName: tag.toUpperCase(),
    id: opts.id || "",
    children: [],
    parentElement: null,
    parentNode: null,
    attrs: Object.assign({}, opts.attrs || {}),
    style: makeStyle(),
    classList: makeClassList(),
    _text: opts.text || "",
    _computed: Object.assign({ position: "static", zIndex: "0", display: "block", visibility: "visible", opacity: "1" }, opts.computed || {}),
    _rect: Object.assign({ width: 320, height: 80, left: 0, top: 0 }, opts.rect || {}),
    appendChild(child) {
      child.parentElement = this;
      child.parentNode = this;
      this.children.push(child);
      return child;
    },
    removeChild(child) {
      this.children = this.children.filter(c => c !== child);
      child.parentElement = null;
      child.parentNode = null;
    },
    setAttribute(k, v) { this.attrs[k] = String(v); if (k === "id") this.id = String(v); },
    getAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k) ? this.attrs[k] : null; },
    removeAttribute(k) { delete this.attrs[k]; },
    hasAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k); },
    contains(target) {
      let cur = target;
      while (cur) {
        if (cur === this) return true;
        cur = cur.parentElement;
      }
      return false;
    },
    closest(sel) {
      const parts = sel.split(",").map(s => s.trim());
      let cur = this;
      while (cur) {
        for (const p of parts) {
          if (p.startsWith("#") && cur.id === p.slice(1)) return cur;
          if (p.startsWith(".") && cur.classList.contains(p.slice(1))) return cur;
          if (p.includes("data-tp-betting-safe") && cur.getAttribute("data-tp-betting-safe") === "1") return cur;
        }
        cur = cur.parentElement;
      }
      return null;
    },
    querySelectorAll(sel) {
      const res = [];
      const walk = (n) => {
        for (const c of n.children) {
          if (matchesSelector(c, sel)) res.push(c);
          walk(c);
        }
      };
      walk(this);
      return res;
    },
    querySelector(sel) { return this.querySelectorAll(sel)[0] || null; },
    getBoundingClientRect() { return this._rect; },
    getClientRects() { return [this._rect]; },
    addEventListener() {},
    remove() { if (this.parentNode) this.parentNode.removeChild(this); },
    get textContent() {
      return this._text + this.children.map(c => c.textContent).join("");
    },
    set textContent(v) { this._text = String(v); },
  };
  return el;
}

function matchesSelector(el, sel) {
  return sel.split(",").some(raw => {
    const s = raw.trim();
    if (s === "a[href]") return el.tagName === "A" && el.hasAttribute("href");
    if (s === "iframe[src]") return el.tagName === "IFRAME" && el.hasAttribute("src");
    if (s === "img[src]" || s === "img[alt]") return el.tagName === "IMG";
    if (s === "img") return el.tagName === "IMG";
    if (s === "video") return el.tagName === "VIDEO";
    if (s === "#movie_player") return el.id === "movie_player";
    if (s === "#__tp_bubble_root") return el.id === "__tp_bubble_root";
    if (s === "[data-tp-betting-blocked='1']") return el.getAttribute("data-tp-betting-blocked") === "1";
    if (s.includes("fixed")) return (el.getAttribute("style") || "").includes("fixed");
    if (s.includes("sticky")) return (el.getAttribute("style") || "").includes("sticky");
    if (s.includes("z-index")) return (el.getAttribute("style") || "").includes("z-index");
    if (s.includes("popup")) return (el.id || "").toLowerCase().includes("popup");
    return false;
  });
}

const body = makeEl("body");
const head = makeEl("head");
const docEl = makeEl("html");
docEl.appendChild(head);
docEl.appendChild(body);

// 1. TPbrowser Widget root + AI/FB/Zalo buttons
const bubbleRoot = makeEl("div", { id: "__tp_bubble_root", computed: { position: "fixed", zIndex: "2147483647" } });
const aiOrb = makeEl("div", { attrs: { class: "tp-web-orb" }, text: "AI" });
bubbleRoot.appendChild(aiOrb);
body.appendChild(bubbleRoot);

// 2. Dynamic betting popup with randomized id/class and brand link
const dynBetPopup = makeEl("div", {
  id: "x9k2_overlay",
  attrs: { style: "position:fixed; bottom:0; z-index:9999" },
  computed: { position: "fixed", zIndex: "9999" },
  rect: { width: 720, height: 110 }
});
const betLink = makeEl("a", { attrs: { href: "https://kubet-promo.example/vip" }, text: "Tặng 100k chơi ngay" });
dynBetPopup.appendChild(betLink);
body.appendChild(dynBetPopup);

// 3. Dynamic floating catfish betting phrase without explicit brand domain
const dynPhraseBox = makeEl("div", {
  id: "rnd_box_42",
  attrs: { style: "position:fixed; z-index:9000" },
  computed: { position: "fixed", zIndex: "9000" },
  text: "Nhà cái uy tín nạp rút 1-1 khuyến mãi",
  rect: { width: 320, height: 90 }
});
dynPhraseBox.appendChild(makeEl("img", { attrs: { src: "https://cdn.example/banner.gif" } }));
body.appendChild(dynPhraseBox);

// 4. Legitimate video wrapper containing a <video> must NEVER be collapsed
const playerWrap = makeEl("div", { attrs: { style: "position:fixed; z-index:500" }, computed: { position: "fixed", zIndex: "500" } });
playerWrap.appendChild(makeEl("video"));
body.appendChild(playerWrap);

const document = {
  readyState: "complete",
  title: "Phim Hay",
  documentElement: docEl,
  head,
  body,
  getElementById(id) {
    const stack = [docEl];
    while (stack.length) {
      const n = stack.shift();
      if (n.id === id) return n;
      stack.push(...n.children);
    }
    return null;
  },
  querySelectorAll(sel) { return docEl.querySelectorAll(sel); },
  querySelector(sel) { return docEl.querySelector(sel); },
  createElement(tag) { return makeEl(tag); },
  createElementNS(ns, tag) { return makeEl(tag); },
  createTextNode(t) { return { nodeType: 3, textContent: String(t) }; },
  addEventListener() {},
};

const windowObj = {
  location: { hostname: "phimhay.example", protocol: "https:", href: "https://phimhay.example/xem-phim" },
  ipc: { postMessage() {} },
  history: { pushState() {}, replaceState() {} },
  getComputedStyle(el) { return el._computed; },
  addEventListener() {},
  setInterval() { return 1; },
  setTimeout() { return 1; },
  open() { return { ok: true }; },
  document,
  innerWidth: 1440,
  innerHeight: 900,
};
windowObj.window = windowObj;

const ctx = vm.createContext({
  __TAB_ID__: 1,
  window: windowObj,
  document,
  history: windowObj.history,
  navigator: { userAgent: "Test" },
  MutationObserver: function() { return { observe() {} }; },
  Node: { ELEMENT_NODE: 1 },
  URL,
  setInterval: () => 1,
  clearInterval: () => {},
  setTimeout: () => 1,
  clearTimeout: () => {},
  getComputedStyle: (el) => el._computed,
  console,
});

vm.runInContext(src, ctx);
const hooks = windowObj.__tpAdShieldTestHooks;
hooks.cleanDynamicBettingOverlays("phimhay.example");

const result = {
  ytBypassed: hooks.isBettingHeuristicBypassedHost("www.youtube.com"),
  movieSiteBypassed: hooks.isBettingHeuristicBypassedHost("phimhay.example"),
  bubbleBlocked: bubbleRoot.getAttribute("data-tp-betting-blocked"),
  bubbleOpacity: bubbleRoot.style.getPropertyValue("opacity"),
  betPopupBlocked: dynBetPopup.getAttribute("data-tp-betting-blocked"),
  betPhraseBlocked: dynPhraseBox.getAttribute("data-tp-betting-blocked"),
  playerBlocked: playerWrap.getAttribute("data-tp-betting-blocked"),
};
hooks.restoreBettingHiddenElements();
result.betPopupAfterRestore = dynBetPopup.getAttribute("data-tp-betting-blocked");
console.log(JSON.stringify(result));
"""
    proc = subprocess.run(
        ["node", "-e", node_script, str(ROOT / "src/content_agent.js")],
        capture_output=True,
        text=True,
        check=True,
    )
    data = json.loads(proc.stdout.strip())
    assert data["ytBypassed"] is True
    assert data["movieSiteBypassed"] is False
    assert data["bubbleBlocked"] is None
    assert data["bubbleOpacity"] == ""
    assert data["betPopupBlocked"] == "1"
    assert data["betPhraseBlocked"] == "1"
    assert data["playerBlocked"] is None
    assert data["betPopupAfterRestore"] is None


def test_facebook_is_excluded_from_generic_adshield_css():
    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    assert 'CURRENT_HOST === "facebook.com"' in content_js
    assert 'CURRENT_HOST.endsWith(".facebook.com")' in content_js
    mount_fn = content_js.split("function mountAdShieldCss()", 1)[1].split("function isYouTubeProtectedSurface", 1)[0]
    assert "if (IS_FACEBOOK_HOST ||" in mount_fn


def test_auto_route_space_and_keyword_command_bar_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    settings = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")

    assert "auto_route_domains" in main_rs
    assert "auto_route_enabled" in main_rs
    assert "fn normalize_auto_route_domains(" in main_rs
    assert "fn find_auto_route_workspace_in(" in main_rs
    assert "last_sb_bookmarks_rev" in main_rs
    assert 'id="space_edit_domains"' in tab_shell
    assert 'id="space_add_current_domain"' in tab_shell
    assert "findAutoRouteSpaceForUrl" in tab_shell
    assert "cachedShellBookmarks" in tab_shell
    assert 'id="sw_auto_route"' in settings
    assert "renderAutoRouteSummary" in settings


def test_zen_reader_mode_v2_extracts_article_and_respects_trusted_types():
    import json
    import subprocess

    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")

    assert "__tpToggleReaderMode" in main_rs and "__tpToggleReaderMode" in content_js
    assert 'cmd: "reader_mode"' in content_js
    assert 'cmd: "reader_mode"' in tab_shell
    assert "Alt+R" in titlebar
    assert ".innerHTML" not in content_js

    node_script = r"""
const fs = require("fs");
const vm = require("vm");
const src = fs.readFileSync(process.argv[1], "utf8");

function makeClassList() {
  const s = new Set();
  return {
    add(...a) { a.forEach(x => s.add(x)); },
    remove(...a) { a.forEach(x => s.delete(x)); },
    toggle(x, f) { if (f === undefined) { s.has(x) ? s.delete(x) : s.add(x); } else { f ? s.add(x) : s.delete(x); } },
    contains(x) { return s.has(x); },
  };
}

function makeEl(tag, opts = {}) {
  const styleMap = {};
  const el = {
    nodeType: 1,
    tagName: tag.toUpperCase(),
    id: opts.id || "",
    childNodes: [],
    children: [],
    parentElement: null,
    parentNode: null,
    attrs: Object.assign({}, opts.attrs || {}),
    classList: makeClassList(),
    style: {
      setProperty(k, v) { styleMap[k] = v; },
      getPropertyValue(k) { return styleMap[k] || ""; },
      width: "",
      maxWidth: "",
      fontSize: "",
      lineHeight: "",
      fontFamily: "",
    },
    _text: opts.text || "",
    appendChild(child) {
      child.parentElement = this;
      child.parentNode = this;
      this.childNodes.push(child);
      if (child.nodeType === 1) this.children.push(child);
      return child;
    },
    removeChild(child) {
      this.childNodes = this.childNodes.filter(c => c !== child);
      this.children = this.children.filter(c => c !== child);
      child.parentElement = null;
      child.parentNode = null;
    },
    setAttribute(k, v) { this.attrs[k] = String(v); if (k === "id") this.id = String(v); },
    getAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k) ? this.attrs[k] : null; },
    removeAttribute(k) { delete this.attrs[k]; },
    hasAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k); },
    addEventListener() {},
    closest() { return null; },
    querySelectorAll(sel) {
      const res = [];
      const parts = sel.split(",").map(s => s.trim());
      const walk = (n) => {
        for (const c of n.children) {
          if (parts.some(p => {
            if (p === "article") return c.tagName === "ARTICLE";
            if (p === "p") return c.tagName === "P";
            if (p === "a") return c.tagName === "A";
            if (p === "h1") return c.tagName === "H1";
            if (p === "div" || p === "section") return c.tagName === p.toUpperCase();
            return false;
          })) res.push(c);
          walk(c);
        }
      };
      walk(this);
      return res;
    },
    querySelector(sel) {
      if (sel.includes("meta[name='author']")) return null;
      if (sel.includes("og:site_name")) return null;
      if (sel === "time") return null;
      return this.querySelectorAll(sel)[0] || null;
    },
    get textContent() { return this._text + this.childNodes.map(c => c.textContent).join(""); },
    set textContent(v) { this._text = String(v); },
  };
  return el;
}

const head = makeEl("head");
const body = makeEl("body");
const docEl = makeEl("html");
docEl.appendChild(head);
docEl.appendChild(body);

const article = makeEl("article");
article.appendChild(makeEl("h1", { text: "Hướng Dẫn Tối Ưu Trình Duyệt" }));
article.appendChild(makeEl("p", { text: "Đoạn văn thứ nhất trình bày kiến trúc trình duyệt hiện đại giúp đọc tập trung không bị phân tâm bởi quảng cáo hay thanh điều hướng." }));
article.appendChild(makeEl("p", { text: "Đoạn văn thứ hai bổ sung thêm chi tiết kỹ thuật để vượt ngưỡng độ dài tối thiểu khi bóc tách nội dung bài viết sạch sẽ." }));
article.appendChild(makeEl("script", { text: "alert('xss')" }));
article.appendChild(makeEl("nav", { text: "Menu điều hướng phụ" }));
body.appendChild(article);

const document = {
  readyState: "complete",
  title: "Hướng Dẫn Tối Ưu Trình Duyệt - Blog",
  documentElement: docEl,
  head,
  body,
  getElementById(id) {
    const q = [docEl];
    while (q.length) {
      const n = q.shift();
      if (n.id === id) return n;
      q.push(...n.children);
    }
    return null;
  },
  querySelectorAll(sel) { return docEl.querySelectorAll(sel); },
  querySelector(sel) { return docEl.querySelector(sel); },
  createElement(tag) { return makeEl(tag); },
  createElementNS(ns, tag) { return makeEl(tag); },
  createTextNode(t) { return { nodeType: 3, nodeValue: String(t), textContent: String(t) }; },
  addEventListener() {},
  removeEventListener() {},
};

const store = {};
const windowObj = {
  location: { hostname: "blog.example", protocol: "https:", href: "https://blog.example/post-1" },
  ipc: { postMessage() {} },
  history: { pushState() {}, replaceState() {} },
  localStorage: {
    getItem(k) { return store[k] || null; },
    setItem(k, v) { store[k] = String(v); },
  },
  getComputedStyle() { return { position: "static", zIndex: "0" }; },
  addEventListener() {},
  document,
};
windowObj.window = windowObj;

const ctx = vm.createContext({
  __TAB_ID__: 1,
  window: windowObj,
  document,
  history: windowObj.history,
  navigator: { userAgent: "Test" },
  MutationObserver: function() { return { observe() {} }; },
  Node: { ELEMENT_NODE: 1 },
  URL,
  setInterval: () => 1,
  clearInterval: () => {},
  setTimeout: () => 1,
  clearTimeout: () => {},
  getComputedStyle: () => ({ position: "static", zIndex: "0" }),
  console,
});

vm.runInContext(src, ctx);
const opened = windowObj.__tpToggleReaderMode("obsidian-gold");
const overlay = document.getElementById("__tp_reader_overlay");
const overlayText = overlay ? overlay.textContent : "";
const closed = windowObj.__tpToggleReaderMode("obsidian-gold");
const afterExit = document.getElementById("__tp_reader_overlay");
console.log(JSON.stringify({
  opened,
  closed,
  hasOverlay: !!overlay,
  rtheme: overlay ? overlay.getAttribute("data-rtheme") : null,
  hasTitle: overlayText.includes("Hướng Dẫn Tối Ưu Trình Duyệt"),
  strippedScript: !overlayText.includes("alert('xss')"),
  strippedNav: !overlayText.includes("Menu điều hướng phụ"),
  afterExitIsNull: afterExit === null,
  attrAfterExit: docEl.getAttribute("data-tp-reader"),
}));
"""
    proc = subprocess.run(
        ["node", "-e", node_script, str(ROOT / "src/content_agent.js")],
        capture_output=True,
        text=True,
        check=True,
    )
    data = json.loads(proc.stdout.strip())
    assert data["opened"] is True
    assert data["closed"] is False
    assert data["hasOverlay"] is True
    assert data["rtheme"] == "obsidian"
    assert data["hasTitle"] is True
    assert data["strippedScript"] is True
    assert data["strippedNav"] is True
    assert data["afterExitIsNull"] is True
    assert data["attrAfterExit"] is None


def test_little_zen_global_hotkey_runtime_and_ai_lookup_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    little_zen_html = (ROOT / "src/little_zen.html").read_text(encoding="utf-8")
    settings_html = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    tab_shell_html = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")

    # Win32 RegisterHotKey / WM_HOTKEY + tray menu + dedicated runtime
    assert "RegisterHotKey" in main_rs
    assert "UnregisterHotKey" in main_rs
    assert "WM_HOTKEY" in main_rs
    assert "LITTLE_ZEN_HOTKEY_ID" in main_rs
    assert "struct LittleZenRuntime" in main_rs
    assert "AppCmd::ToggleLittleZen" in main_rs
    assert "AppCmd::LittleZenAskAi" in main_rs
    assert "AppCmd::LittleZenOpenInMain" in main_rs
    assert "little_zen_enabled" in main_rs

    # UI surface + Trusted-safe JS + AI & TPbrowser handoff
    assert "window.__tpLittleZenSync" in little_zen_html
    assert "window.__tpOnLittleZenAiResult" in little_zen_html
    assert "window.__tpFocusLittleZenInput" in little_zen_html
    assert "little_zen_ask_ai" in little_zen_html
    assert "little_zen_open_main" in little_zen_html
    assert "innerHTML" not in little_zen_html
    assert "sw_little_zen" in settings_html
    assert "toggle_little_zen" in tab_shell_html


def test_custom_and_per_space_wallpaper_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    media_rs = (ROOT / "src/media.rs").read_text(encoding="utf-8")
    newtab_html = (ROOT / "src/newtab.html").read_text(encoding="utf-8")
    history_html = (ROOT / "src/history.html").read_text(encoding="utf-8")
    settings_html = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    tab_shell_html = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")

    assert "pub fn pick_image_file_dialog()" in media_rs
    assert "pub fn copy_wallpaper_to_store(" in media_rs
    assert "AppCmd::PickWallpaper" in main_rs
    assert "AppCmd::WallpaperPicked" in main_rs
    assert "wallpaper_dark" in main_rs and "wallpaper_light" in main_rs
    assert "wallpaper_opacity" in main_rs and "wallpaper_blur" in main_rs
    assert "effective_wallpaper_css_for_workspace" in main_rs

    assert "applyNewTabWallpaper" in newtab_html
    assert 'typeof wallpaperCss === "string"' in newtab_html
    assert "typeof cfg.wallpaper_css === \"string\" ? cfg.wallpaper_css : undefined" in newtab_html
    assert "nt_space_pill" in newtab_html
    assert "var(--tp-aurelia-bg)" in main_rs and "wallpaper_backdrop" in main_rs
    assert "applyHistoryWallpaper" in history_html
    assert "wp_preview_dark" in settings_html and "wp_preview_light" in settings_html
    assert "applyWallpaperPreset" in settings_html
    assert "space_edit_wallpaper" in tab_shell_html and "space_pick_wallpaper" in tab_shell_html


def test_clean_profile_backup_export_import_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    media_rs = (ROOT / "src/media.rs").read_text(encoding="utf-8")
    settings_html = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    tab_shell_html = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")

    assert "pub fn pick_json_backup_open_dialog()" in media_rs
    assert "pub fn pick_json_backup_save_dialog(" in media_rs
    assert "AppCmd::ExportProfileBackup" in main_rs
    assert "AppCmd::ImportProfileBackup" in main_rs
    assert "AppCmd::ImportProfileBackupData" in main_rs
    assert "build_clean_profile_backup_json" in main_rs
    assert "parse_and_validate_profile_backup" in main_rs

    backup_fn = main_rs.split("fn build_clean_profile_backup_json(", 1)[1].split("fn parse_and_validate_profile_backup(", 1)[0]
    for secret_field in ("self.ai_api_key", "self.mcp_auth_token", "self.pancake_api_key"):
        assert secret_field not in backup_fn

    assert "btn_export_backup" in settings_html and "btn_import_backup" in settings_html
    assert "window.__tpOnBackupStatus" in settings_html
    assert "export_profile_backup" in tab_shell_html and "import_profile_backup" in tab_shell_html


def test_grid_2x2_multi_pane_split_view_contract():
    layout_rs = (ROOT / "src/layout.rs").read_text(encoding="utf-8")
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    titlebar_html = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    tab_shell_html = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    settings_html = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")

    assert "Grid2x2" in layout_rs
    assert "pub fn compute_grid_in_area(" in layout_rs
    assert "split_extra_tab_ids" in main_rs
    assert "AppCmd::SetMultiSplit" in main_rs
    assert "AppCmd::AddTabToSplit" in main_rs
    assert "AppCmd::RotateSplitPanes" in main_rs

    assert "tb_split_popover" in titlebar_html
    assert "applyPickedSplitTabs" in titlebar_html
    assert "add_tab_to_split" in tab_shell_html and "set_multi_split" in tab_shell_html
    assert "rotate_split_panes" in tab_shell_html and "rotate_split_panes" in titlebar_html
    assert "seg_view_grid" in settings_html and "seg_view_rows" in settings_html


def test_sidebar_url_pill_and_paste_and_go_context_menu_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")

    assert "pub fn read_clipboard_text()" in main_rs
    assert "pub fn clipboard_looks_like_url(" in main_rs
    assert "AppCmd::RequestUrlContextMenu" in main_rs
    assert "AppCmd::PasteAndGoClipboard" in main_rs

    for hook in (
        'id="v_url_sec_btn"',
        'id="v_url_copy_btn"',
        'id="v_url_bm_btn"',
        'id="v_url_clear_btn"',
        'id="v_url_context_menu"',
        "formatVerticalUrlDisplay",
        "window.__tpOpenUrlContextMenu",
        "paste_and_go_clipboard",
    ):
        assert hook in tab_shell

    assert 'id="tb_url_context_menu"' in titlebar
    assert "window.__tpOpenUrlContextMenu" in titlebar
    assert "paste_and_go_clipboard" in titlebar


def test_zen_urlbar_options_floating_bar_and_dropdown_v2_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    settings = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")

    for rust_sym in (
        "urlbar_behavior",
        "urlbar_replace_newtab",
        "urlbar_show_domain_only",
        "urlbar_show_copy_btn",
        "urlbar_show_zoom_badge",
        "urlbar_wait_to_clear_sec",
        "floating_urlbar_open",
        "AppCmd::OpenFloatingUrlBar",
        "AppCmd::CloseFloatingUrlBar",
        "last_sb_history_rev",
    ):
        assert rust_sym in main_rs

    for shell_sym in (
        'id="floating_urlbar_overlay"',
        'id="floating_url_input"',
        'id="floating_urlbar_results"',
        'id="v_url_zoom_btn"',
        'id="v_url_info_popover"',
        "buildUrlBarSuggestions",
        "window.__tpOpenFloatingUrlBar",
        "saveActiveTabUrlDraft",
        "suppressFloatOnUrlFocus",
        "z-index: 100050;",
    ):
        assert shell_sym in tab_shell

    for setting_sym in (
        "seg_ub_float",
        "seg_ub_on_type",
        "seg_ub_default",
        "sw_ub_replace_newtab",
        "sw_ub_domain_only",
        "sw_ub_copy_btn",
        "sw_ub_zoom_badge",
        "seg_ub_wtc_45",
    ):
        assert setting_sym in settings


def test_tab_context_menu_runtime_no_reference_error_and_sidebar_blur_contract():
    import subprocess

    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")

    assert "sidebar_menu_open" in main_rs
    assert "AppCmd::SetSidebarMenuOpen" in main_rs
    assert "DWMWA_SYSTEMBACKDROP_TYPE" in main_rs
    assert "selectedTabIds" not in tab_shell
    assert 'id="v_side_glass_bg"' in tab_shell
    assert 'id="v_menu_backdrop"' in tab_shell
    assert "openExpandedSidebarMenu" in tab_shell
    assert "window.__tpOnSidebarMenuHostExpanded" in tab_shell
    assert "backdrop-filter: blur(26px)" in tab_shell

    # Execute the tab_shell inline script's context menu functions in Node VM to verify zero ReferenceError
    script_start = tab_shell.rfind("<script>")
    script_end = tab_shell.rfind("</script>")
    assert script_start != -1 and script_end > script_start
    inline_js = tab_shell[script_start + 8:script_end]
    for placeholder in ("/*__TP_MOTION_JS__*/", "/*__TP_BRAND_ASSETS_JS__*/", "/*__TP_BOOTSTRAP_JS__*/"):
        inline_js = inline_js.replace(placeholder, "")

    node_probe = r"""
const fs = require("fs");
const vm = require("vm");
const code = fs.readFileSync(0, "utf8");
const elements = {};
function makeEl(id, tag) {
  const cls = new Set();
  const children = [];
  const listeners = {};
  const el = {
    id: id || "",
    tagName: (tag || "div").toUpperCase(),
    style: { setProperty: () => {}, removeProperty: () => {} },
    value: "",
    hidden: false,
    disabled: false,
    children,
    classList: {
      add: (c) => cls.add(c),
      remove: (c) => cls.delete(c),
      toggle: (c, force) => {
        if (force === undefined) { if (cls.has(c)) cls.delete(c); else cls.add(c); }
        else if (force) cls.add(c);
        else cls.delete(c);
      },
      contains: (c) => cls.has(c),
    },
    setAttribute: () => {},
    getAttribute: () => "",
    appendChild: (c) => { children.push(c); return c; },
    replaceChildren: (...args) => { children.length = 0; children.push(...args); },
    querySelectorAll: () => [],
    contains: () => false,
    addEventListener: (ev, fn) => { (listeners[ev] ||= []).push(fn); },
    focus: () => {},
    select: () => {},
    blur: () => {},
    scrollIntoView: () => {},
    getBoundingClientRect: () => ({ left: 10, top: 10, right: 200, bottom: 200, width: 190, height: 190 }),
  };
  return el;
}
const sent = [];
const sandbox = {
  console,
  setTimeout,
  clearTimeout,
  window: null,
  document: {
    documentElement: makeEl("html", "html"),
    body: makeEl("body", "body"),
    activeElement: null,
    getElementById: (id) => (elements[id] ||= makeEl(id, "div")),
    querySelector: () => makeEl("q", "div"),
    querySelectorAll: () => [],
    createElement: (t) => makeEl("", t),
    createElementNS: (_ns, t) => makeEl("", t),
    addEventListener: () => {},
  },
  chrome: { webview: { postMessage: (m) => sent.push(m) } },
  ipc: { postMessage: (m) => sent.push(m) },
  URL,
  Object,
  Array,
  Set,
  Number,
  String,
  Math,
  Date,
  JSON,
};
sandbox.window = sandbox;
sandbox.window.innerWidth = 1400;
sandbox.window.innerHeight = 900;
sandbox.window.addEventListener = () => {};
vm.createContext(sandbox);
vm.runInContext(code, sandbox);

// Hydrate mock shell state & test tab right-click + URL right-click
sandbox.__tpSyncShellState({
  orientation: "vertical",
  sidebar_width: 180,
  active_idx: 0,
  active_workspace_id: "default",
  workspaces: [{ id: "default", name: "Default", icon: "✦", container_id: "default" }, { id: "work", name: "Work", icon: "💼", container_id: "work" }],
  tabs: [
    { id: 10, title: "YouTube", url: "https://youtube.com", selected: true },
    { id: 11, title: "GitHub", url: "https://github.com", selected: true }
  ],
  folders: []
});
sandbox.openTabContextMenu(150, 120, { id: 11, title: "GitHub", url: "https://github.com", pinned: false, essential: false, muted: false }, false);
if (!sandbox.tabContextMenu.classList.contains("open") || sandbox.tabContextMenu.children.length < 4) {
  throw new Error("tabContextMenu did not populate cleanly");
}
sent.length = 0;
sandbox.__tpOpenUrlContextMenu({ source: "vertical", x: 140, y: 60, has_selection: false, has_value: true, has_clip: true, is_url: true, clip_text: "https://example.com", active_url: "https://youtube.com" });
if (!sandbox.urlContextMenu.classList.contains("open") || sandbox.urlContextMenu.children.length < 4) {
  throw new Error("urlContextMenu did not populate cleanly");
}
const menuMsgs = sent.map((m) => JSON.parse(m)).filter((m) => m.cmd === "set_sidebar_menu_open");
if (menuMsgs.some((m) => m.open === false) || !menuMsgs.some((m) => m.open === true)) {
  throw new Error("urlContextMenu emitted wrong set_sidebar_menu_open sequence: " + JSON.stringify(menuMsgs));
}
console.log("NODE_CONTEXT_MENU_OK", sent.length);
"""
    proc = subprocess.run(
        ["node", "-e", node_probe],
        input=inline_js,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert proc.returncode == 0, f"Node VM error:\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
    assert "NODE_CONTEXT_MENU_OK" in proc.stdout


def test_webchat_gemini_bridge_trusted_types_and_runtime_protocol():
    import json
    import re
    import subprocess

    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    chat_header = (ROOT / "src/chat_header.html").read_text(encoding="utf-8")
    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    ai_panel = (ROOT / "src/ai_panel.html").read_text(encoding="utf-8")

    m_bridge = re.search(
        r'const WEBCHAT_BRIDGE_JS: &str = r##"(.*?)"##;',
        main_rs,
        flags=re.S,
    )
    assert m_bridge, "WEBCHAT_BRIDGE_JS missing in src/main.rs"
    bridge_js = m_bridge.group(1)
    assert ".innerHTML" not in bridge_js
    assert ".outerHTML" not in bridge_js
    assert "insertAdjacentHTML" not in bridge_js
    assert "__tpCollectDomForWebChat" in content_js
    assert "open_gemini_web" in ai_panel and "open_gemini_web" in chat_header

    m_hdr = re.search(r"<script>(.*)</script>", chat_header, flags=re.S)
    assert m_hdr, "chat_header.html missing <script>"
    hdr_js = m_hdr.group(1)

    node_script = r"""
const fs = require("fs");
const vm = require("vm");
const [bridgeJs, hdrJs] = JSON.parse(fs.readFileSync(0, "utf8"));

const sentBridge = [];
const pastedEvents = [];
let sendClicks = 0;
const editor = {
  tagName: "DIV",
  isContentEditable: true,
  textContent: "",
  getAttribute: (k) => (k === "contenteditable" ? "true" : null),
  getBoundingClientRect: () => ({ width: 220, height: 42 }),
  focus: () => {},
  dispatchEvent: (ev) => { pastedEvents.push(ev); return true; },
};
const sendBtn = {
  disabled: false,
  getAttribute: (k) => (k === "aria-label" ? "Send message" : null),
  getBoundingClientRect: () => ({ width: 32, height: 32 }),
  click: () => { sendClicks++; },
};
const bridgeSandbox = {
  location: { hostname: "gemini.google.com", href: "https://gemini.google.com/app" },
  window: null,
  ipc: { postMessage: (m) => sentBridge.push(JSON.parse(m)) },
  ClipboardEvent: function (t, init) { this.type = t; Object.assign(this, init || {}); },
  InputEvent: function (t, init) { this.type = t; Object.assign(this, init || {}); },
  Event: function (t, init) { this.type = t; Object.assign(this, init || {}); },
  DataTransfer: function () { this.items = { add: (f) => { this._file = f; } }; this.files = []; },
  File: function (parts, name, opts) { this.parts = parts; this.name = name; this.type = opts.type; },
  Blob: function (parts, opts) { this.parts = parts; this.type = opts.type; },
  MutationObserver: function () { this.observe = () => {}; },
  HTMLTextAreaElement: { prototype: {} },
  document: {
    readyState: "complete",
    body: {
      __isBody: true,
    },
    execCommand: (_cmd, _ui, val) => { if (typeof val === "string") editor.textContent = val; return true; },
    addEventListener: () => {},
    querySelector: () => null,
    querySelectorAll: (sel) => {
      if (sel.indexOf("contenteditable") !== -1) return [editor];
      if (sel.indexOf("Send") !== -1 || sel.indexOf("send") !== -1) return [sendBtn];
      if (sel.indexOf("Stop") !== -1) return [];
      return [];
    },
  },
  atob: (s) => Buffer.from(s, "base64").toString("binary"),
  setTimeout: (fn) => { fn(); return 1; },
  clearTimeout: () => {},
  console,
  JSON,
  Uint8Array,
  String,
  Array,
  Object,
  Number,
};
bridgeSandbox.window = bridgeSandbox;
vm.createContext(bridgeSandbox);
vm.runInContext(bridgeJs, bridgeSandbox);

bridgeSandbox.__tpInjectWebChatContext({
  prompt: "Tóm tắt trang và bấm nút Tìm kiếm",
  png_b64: Buffer.from("PNGDATA").toString("base64"),
  auto_submit: true,
  title: "Test",
  url: "https://example.com",
});

// Header script runtime check
const sentHdr = [];
function makeEl(id) {
  const cl = new Set();
  return {
    id,
    style: {},
    value: "",
    placeholder: "",
    textContent: "",
    disabled: false,
    classList: {
      toggle: (k, f) => { f ? cl.add(k) : cl.delete(k); },
      add: (k) => cl.add(k),
      remove: (k) => cl.delete(k),
      contains: (k) => cl.has(k),
    },
    addEventListener: () => {},
    matches: () => false,
  };
}
const hdrEls = {
  ch_channel_name: makeEl("ch_channel_name"),
  ch_quick_switch: makeEl("ch_quick_switch"),
  sw_fb: makeEl("sw_fb"),
  sw_zalo: makeEl("sw_zalo"),
  sw_gemini: makeEl("sw_gemini"),
  bdg_fb: makeEl("bdg_fb"),
  bdg_zalo: makeEl("bdg_zalo"),
  btn_dock_style: makeEl("btn_dock_style"),
  btn_open_tab: makeEl("btn_open_tab"),
  btn_scan_task: makeEl("btn_scan_task"),
  wc_bridge_row: makeEl("wc_bridge_row"),
  wc_confirm_row: makeEl("wc_confirm_row"),
  wc_confirm_txt: makeEl("wc_confirm_txt"),
  wc_goal_inp: makeEl("wc_goal_inp"),
  wc_run_btn: makeEl("wc_run_btn"),
  wc_auto_btn: makeEl("wc_auto_btn"),
};
const docEl = { style: {}, setAttribute: () => {} };
const hdrSandbox = {
  window: null,
  document: {
    documentElement: docEl,
    body: { style: {} },
    getElementById: (id) => hdrEls[id] || null,
  },
  ipc: { postMessage: (m) => sentHdr.push(JSON.parse(m)) },
  addEventListener: () => {},
  String,
  parseInt,
  JSON,
};
hdrSandbox.window = hdrSandbox;
vm.createContext(hdrSandbox);
vm.runInContext(hdrJs, hdrSandbox);
hdrSandbox.__tpSyncChatHeader({
  channel: "custom",
  custom_id: "gemini_web",
  custom_title: "Gemini Web",
  webchat_bridge: true,
  webchat_pending_count: 2,
  webchat_auto: true,
  webchat_confirm_reason: "Thanh toán",
});

console.log(JSON.stringify({
  hostReady: sentBridge.some((m) => m.cmd === "webchat_bridge_host_ready"),
  pastedImg: pastedEvents.some((e) => e.type === "paste"),
  promptInserted: editor.textContent.indexOf("Tóm tắt trang") !== -1,
  sendClicks,
  waitingReply: sentBridge.some((m) => m.cmd === "webchat_bridge_status" && m.state === "waiting_reply"),
  hdrHeight: docEl.style.height,
  runText: hdrEls.wc_run_btn.textContent,
  autoText: hdrEls.wc_auto_btn.textContent,
  confirmVisible: hdrEls.wc_confirm_row.classList.contains("show"),
}));
"""
    proc = subprocess.run(
        ["node", "-e", node_script],
        input=json.dumps([bridge_js, hdr_js]),
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert proc.returncode == 0, f"Node VM error:\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
    res = json.loads(proc.stdout.strip().splitlines()[-1])
    assert res["hostReady"] is True
    assert res["pastedImg"] is True
    assert res["promptInserted"] is True
    assert res["sendClicks"] == 1
    assert res["waitingReply"] is True
    assert res["hdrHeight"] == "98px"
    assert res["runText"] == "⚡ Chạy (2)"
    assert res["autoText"] == "⏹ Dừng"
    assert res["confirmVisible"] is True


def test_sidebar_logo_background_and_hover_only_icons_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    settings = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    newtab = (ROOT / "src/newtab.html").read_text(encoding="utf-8")

    # 1. Hamburger replaced with brand logo + custom logo in Settings & Rust
    assert 'id="vertical_brand_img"' in tab_shell
    assert "menu-glyph" not in tab_shell
    assert "syncVerticalBrandLogo" in tab_shell
    assert "custom_logo" in main_rs
    assert "custom_logo_data_url" in main_rs
    assert "normalize_custom_logo_spec" in main_rs
    assert 'id="btn_pick_custom_logo"' in settings
    assert 'id="btn_reset_custom_logo"' in settings
    assert "currentCustomLogoDataUrl" in titlebar
    assert "currentCustomLogoDataUrl" in newtab

    # 2. Dedicated Sidebar Background controls in Settings & Rust
    assert "sidebar_wallpaper" in main_rs
    assert "sidebar_wallpaper_opacity" in main_rs
    assert "sidebar_wallpaper_blur" in main_rs
    assert "effective_sidebar_wallpaper_css" in main_rs
    assert "normalize_sidebar_wallpaper_spec" in main_rs
    assert 'id="grp_sidebar_background"' in settings
    assert 'id="rng_sb_opacity"' in settings
    assert 'id="rng_sb_blur"' in settings
    assert 'id="inp_sb_color"' in settings
    assert "has-custom-sb-bg" in tab_shell

    # 3. Hover-only URL bar & vertical tab icons, no tab-pin or URL camera button
    assert "tab-pin" not in tab_shell
    assert "v_shot_btn" not in tab_shell
    assert "v_shot_popover" not in tab_shell
    assert ".url-form:hover .url-actions-view" in tab_shell
    assert ".v-tab-item:hover .tab-close" in tab_shell
    assert "  .tab-close {\n    width: 23px;" in tab_shell
    close_btn_css = tab_shell.split("  .tab-close {\n    width: 23px;", 1)[1].split("  }", 1)[0]
    assert "height: 23px;" in close_btn_css
    assert "font-size: 16px;" in close_btn_css and "var(--text-secondary)" in close_btn_css
    assert ".v-tab-item.active .tab-close { display: inline-flex; opacity: 0.76; }" in tab_shell
    assert ".v-tab-item:hover .tab-audio-btn" in tab_shell
    assert ".tab-audio-btn.is-muted" in tab_shell

    # 4. Larger window control buttons & live maximized state sync
    assert 'id="v_win_max_btn"' in tab_shell
    assert "syncVerticalWindowMaximizeBtn" in tab_shell
    assert ".v-window-btn.is-maximized" in tab_shell
    assert ".tb-win-btn.is-maximized" in titlebar
    assert '\\"maximized\\":{}' in main_rs

    # 5. Minimum sidebar width raised & URL context menu keeps host expanded
    layout_rs = (ROOT / "src/layout.rs").read_text(encoding="utf-8")
    assert "pub const MIN_LEFT_SIDEBAR_WIDTH: u32 = 196;" in layout_rs
    assert "MIN_LEFT_SIDEBAR_WIDTH" in main_rs
    assert "openExpandedSidebarMenu(urlContextMenu, info.x, info.y)" in tab_shell
    assert "white-space: nowrap;" in tab_shell.split(".v-newtab-btn {", 1)[1].split("}", 1)[0]


def test_newtab_first_keystroke_is_inserted_when_omnibox_focus_recovers():
    import subprocess

    newtab_html = (ROOT / "src/newtab.html").read_text(encoding="utf-8")
    fn_start = newtab_html.index("function routeNewTabFirstKeyToOmnibox(")
    fn_end = newtab_html.index("\n    (function bindNewTabOmniboxKeys(", fn_start)
    fn_src = newtab_html[fn_start:fn_end]
    probe = r"""
const fs = require("fs");
const vm = require("vm");
const source = fs.readFileSync(0, "utf-8");
let active = { tagName: "BODY", isContentEditable: false };
const body = active;
const document = {
  body,
  documentElement: {},
  get activeElement() { return active; },
  querySelector: () => null
};
class MockEvent { constructor(type, options) { this.type = type; this.bubbles = options.bubbles; } }
const context = { document, Event: MockEvent };
vm.runInNewContext(source, context);
const input = {
  value: "",
  selectionStart: 0,
  selectionEnd: 0,
  focused: false,
  events: [],
  focus() { this.focused = true; active = this; },
  setRangeText(text, start, end, mode) {
    this.value = this.value.slice(0, start) + text + this.value.slice(end);
    this.selectionStart = this.selectionEnd = start + text.length;
  },
  dispatchEvent(event) { this.events.push(event.type); }
};
const first = { key: "h", preventDefault() { this.prevented = true; } };
const accepted = context.routeNewTabFirstKeyToOmnibox(first, input);
const modified = { key: "i", ctrlKey: true, preventDefault() { this.prevented = true; } };
const shortcutAccepted = context.routeNewTabFirstKeyToOmnibox(modified, input);
console.log(JSON.stringify({ accepted, value: input.value, focused: input.focused,
  prevented: first.prevented, events: input.events, shortcutAccepted }));
"""
    proc = subprocess.run(["node", "-e", probe], input=fn_src, text=True, capture_output=True)
    assert proc.returncode == 0, f"First-key probe failed:\\n{proc.stderr}"
    import json
    result = json.loads(proc.stdout)
    assert result == {
        "accepted": True,
        "value": "h",
        "focused": True,
        "prevented": True,
        "events": ["input"],
        "shortcutAccepted": False,
    }
    key_handler = newtab_html.split('document.addEventListener("keydown", function (ev) {', 1)[1].split(
        'document.addEventListener("mousedown"', 1
    )[0]
    assert "routeNewTabFirstKeyToOmnibox(ev, inp)" in key_handler


def test_newtab_url_autofocus_hardened_context_menu_middle_close_logo_gif_and_sidebar_hint():
    import json
    import subprocess

    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    media_rs = (ROOT / "src/media.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    settings = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")

    newtab_html = (ROOT / "src/newtab.html").read_text(encoding="utf-8")

    # 1. Auto-focus NewTab center omnibox (#nt_input) with Bookmark/History suggestions ONLY on type,
    #    and Sidebar #v_url_input never pops floating bar or dropdown on mousedown/focus alone.
    assert "fn focus_newtab_or_chrome_url(&mut self, tab_id: u64)" in main_rs
    focus_newtab = main_rs.split("fn focus_newtab_or_chrome_url(&mut self, tab_id: u64)", 1)[1].split("fn focus_chrome_url_bar_direct", 1)[0]
    assert 't.id == tab_id && t.url == "tp://newtab"' in focus_newtab
    assert "if self.floating_omnibox" not in focus_newtab
    assert "window.__tpFocusNewTabOmnibox" in focus_newtab
    tab_builder = main_rs.split("fn build_tab_webview(", 1)[1].split("fn add_tab_internal(", 1)[0]
    assert '.with_focused(visible && url == "tp://newtab" && !is_worker)' in tab_builder
    focus_restore = main_rs.split("WindowEvent::Focused(true)", 1)[1].split("WindowEvent::KeyboardInput", 1)[0]
    assert "!app.floating_urlbar_open" in focus_restore
    assert 'tab.url == "tp://newtab"' in focus_restore
    assert "app.focus_newtab_or_chrome_url(tab_id);" in focus_restore
    assert 'if url == "tp://newtab" && !is_worker' in main_rs
    assert "self.focus_newtab_or_chrome_url(tab_id);" in main_rs
    assert 'id="nt_suggest_dropdown"' in newtab_html
    assert 'id="nt_focus_backdrop"' in newtab_html
    assert "nt-suggest-open" in newtab_html
    assert "background: var(--bg-modal);" in newtab_html
    assert "backdrop-filter: blur(" not in newtab_html
    assert "AppCmd::FocusNewTabOmnibox" in main_rs
    assert "window.__tpFocusNewTabOmnibox" in newtab_html
    assert "buildNewTabSuggestions" in newtab_html
    assert r'\"history\":{}' in main_rs

    bind_section = tab_shell.split("(function bindVerticalUrlInput() {", 1)[1].split("function submitUrlHorizontal", 1)[0]
    mousedown_section = bind_section.split('inp.addEventListener("mousedown"', 1)[1].split('inp.addEventListener("mouseup"', 1)[0]
    focus_section = bind_section.split('inp.addEventListener("focus"', 1)[1].split('inp.addEventListener("blur"', 1)[0]
    assert "open_floating_url_bar" not in mousedown_section
    assert "open_floating_url_bar" not in focus_section
    assert "renderVerticalUrlDropdown" not in focus_section
    vroot_css = tab_shell.split("body.mode-vertical #vertical_root {", 1)[1].split("}", 1)[0]
    assert "width: 100%;" in vroot_css
    vroot_overlay_css = tab_shell.split("body.overlay-fullscreen.mode-vertical #vertical_root {", 1)[1].split("}", 1)[0]
    assert "width: var(--sb-w, 228px);" in vroot_overlay_css
    assert "document.documentElement.style.setProperty('--sb-w'" in main_rs
    assert "suppressTitlebarDropdownOnFocus" in titlebar

    # Node check: NewTab buildNewTabSuggestions stays empty on blank input & ranks Bookmark/History when typing
    nt_js_fn = newtab_html.split("function hostOf(url) {", 1)[1].split("function openBookmark(", 1)[0]
    nt_suggest_fn = newtab_html.split("function buildNewTabSuggestions(rawQuery) {", 1)[1].split("function highlightNewTabSuggestion(", 1)[0]
    nt_probe = r"""
const fs = require("fs");
const vm = require("vm");
const src = fs.readFileSync(0, "utf-8");
const ctx = {
  currentBookmarks: [{ title: "Facebook", url: "https://www.facebook.com/", folder: "MXH", keyword: "fb", tags: ["social"] }],
  currentHistory: [{ title: "Shopee Seller", url: "https://banhang.shopee.vn/" }],
  URL,
  Object,
  String,
  Array,
};
vm.createContext(ctx);
vm.runInContext(src, ctx);
console.log(JSON.stringify({
  emptyCount: ctx.buildNewTabSuggestions("").length,
  spaceCount: ctx.buildNewTabSuggestions("   ").length,
  fbHits: ctx.buildNewTabSuggestions("fb"),
  histHits: ctx.buildNewTabSuggestions("shopee"),
}));
"""
    nt_proc = subprocess.run(
        ["node", "-e", nt_probe],
        input=f"function hostOf(url) {{{nt_js_fn}\nfunction buildNewTabSuggestions(rawQuery) {{{nt_suggest_fn}",
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert nt_proc.returncode == 0, f"NewTab suggest VM error:\n{nt_proc.stderr}\n{nt_proc.stdout}"
    nt_res = json.loads(nt_proc.stdout.strip().splitlines()[-1])
    assert nt_res["emptyCount"] == 0 and nt_res["spaceCount"] == 0
    assert len(nt_res["fbHits"]) == 1 and nt_res["fbHits"][0]["url"] == "https://www.facebook.com/"
    assert len(nt_res["histHits"]) == 1 and nt_res["histHits"][0]["badge"] == "Lịch sử"

    # 2. Hardened Zen context menu attached BEFORE iframe early-return & covers window+document
    iframe_guard_idx = content_js.index("if (window.top !== window.self) return;")
    ctx_handler_idx = content_js.index("function handleZenWebContextMenu(e)")
    win_listener_idx = content_js.index('window.addEventListener("contextmenu", handleZenWebContextMenu, true)')
    doc_listener_idx = content_js.index('document.addEventListener("contextmenu", handleZenWebContextMenu, true)')
    assert ctx_handler_idx < iframe_guard_idx
    assert win_listener_idx < iframe_guard_idx
    assert doc_listener_idx < iframe_guard_idx
    assert content_js.count("function shouldBypassZenWebContextMenu") == 1
    assert ".innerHTML" not in content_js

    # Node VM check: normal link/text-node right-click in page or iframe prevents default & renders menu;
    # Shift+RightClick or input/textarea/contenteditable bypasses for native menu.
    node_script = r"""
const fs = require("fs");
const vm = require("vm");
const code = fs.readFileSync(0, "utf-8");

function makeHarness(isIframe, pageUrl) {
  const listeners = { window: {}, document: {} };
  const appended = [];
  const targetUrl = pageUrl || "https://www.facebook.com/";
  const parsedUrl = new URL(targetUrl);
  function makeEl(tag) {
    const attrs = {};
    const children = [];
    const elListeners = {};
    const el = {
      tagName: tag.toUpperCase(),
      nodeType: 1,
      style: {
        setProperty(k, v) { this[k] = v; },
        cssText: "",
      },
      className: "",
      textContent: "",
      children,
      classList: {
        _set: new Set(),
        add(c) { this._set.add(c); },
        remove(c) { this._set.delete(c); },
        contains(c) { return this._set.has(c); },
      },
      setAttribute(k, v) { attrs[k] = String(v); },
      getAttribute(k) { return attrs[k] || null; },
      appendChild(c) { c.parentNode = el; children.push(c); appended.push(c); return c; },
      removeChild(c) { const i = children.indexOf(c); if (i >= 0) children.splice(i, 1); },
      contains(node) {
        if (node === el) return true;
        return children.some((c) => typeof c.contains === "function" && c.contains(node));
      },
      addEventListener(type, fn) { elListeners[type] = elListeners[type] || []; elListeners[type].push(fn); },
      dispatchEvent(ev) {
        (elListeners[ev.type] || []).forEach((fn) => fn(ev));
      },
      getBoundingClientRect() { return { left: 140, top: 220, right: 360, bottom: 440, width: 220, height: 220 }; },
      closest(sel) {
        if (attrs["data-editable"] === "1" || attrs.contenteditable === "true") return el;
        if (tag === "a" && sel.includes("a[href]")) return el;
        return null;
      },
      querySelector() { return null; },
      offsetWidth: 210,
      offsetHeight: 180,
    };
    return el;
  }
  const body = makeEl("body");
  const head = makeEl("head");
  const docEl = makeEl("html");
  const docObj = {
    head,
    body,
    documentElement: docEl,
    createElement: (t) => makeEl(t),
    createElementNS: (_, t) => makeEl(t),
    querySelectorAll: () => [],
    querySelector: () => null,
    getElementById: () => null,
    addEventListener(type, fn, cap) { listeners.document[type] = fn; },
    elementsFromPoint: () => [],
  };
  const winObj = {
    location: { protocol: parsedUrl.protocol, hostname: parsedUrl.hostname, href: parsedUrl.href, origin: parsedUrl.origin },
    innerWidth: 1280,
    innerHeight: 800,
    ipc: { postMessage() {} },
    document: docObj,
    addEventListener(type, fn, cap) { listeners.window[type] = fn; },
    getSelection: () => ({ toString: () => "" }),
    getComputedStyle: () => ({ backgroundImage: "" }),
    __tpContextMenuPrefs: { web_menu_enabled: true },
    __tpInstalledExtensions: [],
  };
  winObj.top = isIframe ? { fake: true } : winObj;
  winObj.self = winObj;
  const ctx = Object.assign({
    window: winObj,
    document: docObj,
    navigator: {},
    URL,
    Node: undefined,
    MutationObserver: undefined,
    setTimeout: () => 0,
    clearTimeout: () => {},
    setInterval: () => 0,
    clearInterval: () => {},
    console,
  }, {});
  vm.createContext(ctx);
  vm.runInContext(code.replace("__TAB_ID__", "1"), ctx);
  return { listeners, makeEl, appended, docObj, body };
}

function dispatchCtx(h, target, shiftKey) {
  let prevented = false;
  let stopped = false;
  const ev = {
    target,
    clientX: 140,
    clientY: 220,
    shiftKey: !!shiftKey,
    preventDefault() { prevented = true; },
    stopPropagation() { stopped = true; },
    stopImmediatePropagation() { stopped = true; },
  };
  h.listeners.window.contextmenu(ev);
  const menuEl = h.body.children.find((e) => e.tagName === "DIV" && e.getAttribute("id") === "__tp_web_ctx_menu") || null;
  const subHostEl = h.body.children.find((e) => e.tagName === "DIV" && e.getAttribute("id") === "__tp_web_ctx_sub_host") || null;
  const subCountInMenu = menuEl ? JSON.stringify(menuEl.children.map((c) => c.className)).includes("tp-wctx-submenu") : false;
  const subCountInPortal = subHostEl ? subHostEl.children.filter((c) => (c.className || "").includes("tp-wctx-submenu")).length : 0;
  return { prevented, stopped, menuMounted: !!menuEl, subHostEl, subCountInMenu, subCountInPortal };
}

const topH = makeHarness(false);
const textNode = { nodeType: 3, parentElement: topH.makeEl("a") };
textNode.parentElement.setAttribute("href", "https://www.facebook.com/groups/");
const resTopText = dispatchCtx(topH, textNode, false);
const resShift = dispatchCtx(topH, textNode, true);
const inputTarget = topH.makeEl("input");
inputTarget.setAttribute("type", "text");
const resInput = dispatchCtx(topH, inputTarget, false);

const normalSiteH = makeHarness(false, "https://example.com/article");
const normalDiv = normalSiteH.makeEl("div");
const resNormalSite = dispatchCtx(normalSiteH, normalDiv, false);
const subItem = resNormalSite.subHostEl && resNormalSite.subHostEl.children[0] && resNormalSite.subHostEl.children[0].children[0];
let stayedOpenOnSubMousedown = false;
if (subItem && normalSiteH.listeners.document.mousedown) {
  normalSiteH.listeners.document.mousedown({ target: subItem });
  stayedOpenOnSubMousedown = normalSiteH.body.children.some((e) => e.getAttribute("id") === "__tp_web_ctx_menu");
}
let stayedOpenOnChildScroll = false;
let closedOnDocScroll = false;
if (normalSiteH.listeners.window.scroll) {
  normalSiteH.listeners.window.scroll({ target: normalDiv });
  stayedOpenOnChildScroll = normalSiteH.body.children.some((e) => e.getAttribute("id") === "__tp_web_ctx_menu");
  normalSiteH.listeners.window.scroll({ target: normalSiteH.docObj });
  closedOnDocScroll = !normalSiteH.body.children.some((e) => e.getAttribute("id") === "__tp_web_ctx_menu");
}

const iframeH = makeHarness(true);
const iframeDiv = iframeH.makeEl("div");
const resIframe = dispatchCtx(iframeH, iframeDiv, false);

const errorH = makeHarness(false);
errorH.docObj.createElement = () => { throw new Error("simulated custom menu failure"); };
const resError = dispatchCtx(errorH, errorH.makeEl("div"), false);

console.log(JSON.stringify({
  resTopText: { prevented: resTopText.prevented, menuMounted: resTopText.menuMounted },
  resShift: { prevented: resShift.prevented },
  resInput: { prevented: resInput.prevented },
  resNormalSite: {
    prevented: resNormalSite.prevented,
    menuMounted: resNormalSite.menuMounted,
    subCountInMenu: resNormalSite.subCountInMenu,
    subCountInPortal: resNormalSite.subCountInPortal,
    stayedOpenOnSubMousedown,
    stayedOpenOnChildScroll,
    closedOnDocScroll,
  },
  resIframe: { prevented: resIframe.prevented, menuMounted: resIframe.menuMounted },
  resError,
}));
"""
    proc = subprocess.run(
        ["node", "-e", node_script],
        input=content_js,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert proc.returncode == 0, f"Node contextmenu test failed:\n{proc.stderr}\n{proc.stdout}"
    res = json.loads(proc.stdout.strip().splitlines()[-1])
    assert res["resTopText"]["prevented"] is True and res["resTopText"]["menuMounted"] is True
    assert res["resNormalSite"]["prevented"] is True and res["resNormalSite"]["menuMounted"] is True
    assert res["resNormalSite"]["subCountInMenu"] is False
    assert res["resNormalSite"]["subCountInPortal"] >= 1
    assert res["resNormalSite"]["stayedOpenOnSubMousedown"] is True
    assert res["resNormalSite"]["stayedOpenOnChildScroll"] is True
    assert res["resNormalSite"]["closedOnDocScroll"] is True
    assert res["resIframe"]["prevented"] is True and res["resIframe"]["menuMounted"] is True
    assert res["resShift"]["prevented"] is False
    assert res["resInput"]["prevented"] is False
    assert res["resError"]["prevented"] is False and res["resError"]["stopped"] is False
    assert res["resError"]["menuMounted"] is False

    # 3. Middle-click closes vertical and horizontal tabs (including worker/essential tabs) reliably across WebView2 events
    assert "function bindMiddleClickCloseTab(el, tabId)" in tab_shell
    assert 'el.addEventListener("pointerup", finish);' in tab_shell
    assert 'el.addEventListener("mouseup", finish);' in tab_shell
    assert 'el.addEventListener("auxclick", finish);' in tab_shell
    assert "bindMiddleClickCloseTab(row, t.id);" in tab_shell
    assert "function bindHorizMiddleClickCloseTab(el, tabId)" in titlebar
    assert 'el.addEventListener("pointerup", finish);' in titlebar
    assert 'el.addEventListener("mouseup", finish);' in titlebar
    assert 'el.addEventListener("auxclick", finish);' in titlebar
    assert "bindHorizMiddleClickCloseTab(item, t.id);" in titlebar
    assert "let target_in_active_view = idx < self.tabs.len()" in main_rs
    assert "tab.essential || tab.workspace_id == self.active_workspace_id" in main_rs
    assert titlebar.count('cmd: "close_tab_by_id"') >= 2
    assert tab_shell.count('cmd: "close_tab_by_id"') >= 2

    # 4. Larger logo Settings button (36x36 / 28x28) & .gif support
    vmenu_css = tab_shell.split(".vertical-menu {", 1)[1].split("}", 1)[0]
    assert "width: 36px;" in vmenu_css and "height: 36px;" in vmenu_css
    vmenu_img_css = tab_shell.split(".vertical-menu .brand-logo-img {", 1)[1].split("}", 1)[0]
    assert "width: 28px;" in vmenu_img_css and "height: 28px;" in vmenu_img_css
    assert "*.gif" in media_rs
    assert '"gif"' in media_rs
    assert 'lower.ends_with(".gif")' in main_rs
    assert '"image/gif"' in main_rs

    # 5. Sidebar AI image generation recommended dimensions (9:16 preset)
    assert 'id="lbl_sb_ai_hint"' in settings
    assert "9:16" in settings and "768×1344 px" in settings

    # 6. Compact Sidebar: smooth hover reveal, right-click keeps sidebar visible, visible top drag box, and clean Ghim/Bo ghim labels
    assert "COMPACT_MENU_OPEN" in main_rs
    assert "let left_trigger_px = (14.0 * scale).round() as i32;" in main_rs
    assert "if !hover && self.sidebar_menu_open {" in main_rs
    assert "body.modal-overlay-open.mode-vertical.compact-mode #vertical_root" in tab_shell
    assert "body.overlay-fullscreen.mode-vertical.compact-mode #vertical_root" not in tab_shell
    assert 'id="v_compact_pin_btn"' not in tab_shell
    assert 'class="v-drag-region" id="v_drag_region"' in tab_shell
    assert "v-drag-dots" not in tab_shell
    assert 'id="v_ctx_compact_btn"' in tab_shell
    assert "📌 Ghim Sidebar" in tab_shell and "⇄ Bỏ ghim Sidebar" in tab_shell


def test_vertical_sidebar_blank_space_moves_window_without_stealing_tab_drag():
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    assert 'verticalRoot.addEventListener("mousedown"' in tab_shell
    assert 'sendRust({ cmd: "drag_window" });' in tab_shell
    assert "isVerticalWindowDragBlockedTarget(event.target)" in tab_shell
    assert "node.draggable || node.onclick || node.onmousedown || node.onpointerdown" in tab_shell
    assert '.v-drag-region, .v-tab-item, .v-folder-header' in tab_shell
    assert "isVerticalScrollbarDrag(event)" in tab_shell
    assert 'id="v_drag_region"' in tab_shell
    assert "ondblclick=\"sendRust({cmd:'win_toggle_maximize'})\"" in tab_shell
    drag_region_css = tab_shell.split("\n  .v-drag-region {", 1)[1].split("}", 1)[0]
    assert "height: 26px;" in drag_region_css and "cursor: grab;" in drag_region_css
    assert "border:" not in drag_region_css and "background:" not in drag_region_css
    assert ".v-drag-region:hover" not in tab_shell
    vertical_tab = tab_shell.split('function renderVerticalTab(t, isAct, iconOnly) {', 1)[1].split('function renderFolderBlock', 1)[0]
    assert "row.draggable = true;" in vertical_tab
    assert 'row.addEventListener("dragstart"' in vertical_tab


def test_zen_library_downloads_and_history_drawer():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")

    # 1. Sidebar footer has compact Downloads + History buttons, while bulky sidebar downloads card stays hidden
    assert 'id="v_dl_drawer_btn"' in tab_shell
    assert 'id="v_hist_drawer_btn"' in tab_shell
    assert "open_library_tab" in tab_shell
    assert "toggle_library_tab" in main_rs
    dl_card_css = tab_shell.split("#v_downloads_card {", 1)[1].split("}", 1)[0]
    assert "display: none !important;" in dl_card_css
    assert "card.hidden = true;" in tab_shell

    # 2. Unified 2-tab Zen Library drawer with collapsible filters, date/site grouping, closed tabs, and hover swap
    for required_id in (
        'id="downloads_drawer_overlay"',
        'id="zl_nav_downloads"',
        'id="zl_nav_history"',
        'id="zl_pane_downloads"',
        'id="zl_pane_history"',
        'id="zd_filter_toggle"',
        'id="zd_filter_panel"',
        'id="zd_search"',
        'id="zd_time"',
        'id="zd_cats"',
        'id="zh_filter_toggle"',
        'id="zh_filter_panel"',
        'id="zh_search"',
        'id="zh_source_pills"',
        'id="zh_group_pills"',
        'id="zh_time"',
        'id="zh_clear_scope"',
        'id="zh_clear_btn"',
        'id="zh_list"',
    ):
        assert required_id in tab_shell, f"Missing Zen Library element {required_id}"

    assert "renderZenDownloadsDrawer" in tab_shell
    assert "renderZenHistoryDrawer" in tab_shell
    assert "triggerZenLibraryButton" in tab_shell
    assert "window.__tpOpenZenLibrary = openZenLibrary;" in tab_shell
    vroot_base_css = tab_shell.split("body.mode-vertical #vertical_root {", 1)[1].split("}", 1)[0]
    assert "max-width: var(--sb-w, 228px);" in vroot_base_css
    assert "zl-sub-hover" in tab_shell
    assert "open_history_tab" in tab_shell
    assert ".innerHTML" not in tab_shell
    assert ".outerHTML" not in tab_shell
    assert "insertAdjacentHTML" not in tab_shell

    # 3. Rust backend Zen Library commands, closed_tabs sync, and Ctrl+H Vertical mode hook
    for sym in (
        "OpenLibraryTab(String)",
        "ToggleLibraryTab(String)",
        "DeleteHistoryItem(String)",
        "ClearHistoryScope(String)",
        r'\"closed_tabs\":{}',
        'ToggleLibraryTab("history".to_string())',
        "window.__tpOpenZenLibrary",
    ):
        assert sym in main_rs, f"Missing Zen Library backend symbol {sym}"


def test_gemini_blob_shadow_and_overlay_image_detection():
    import json
    import subprocess

    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    assert "collectDeepElementsFromPoint" in content_js
    assert "findCoveredMediaUnderPoint" in content_js
    assert r"/^(https?:|blob:|data:image\/)/i" in content_js
    assert "lh\\d+\\.googleusercontent\\.com" in content_js

    node_script = r"""
const vm = require("vm");
const fs = require("fs");
const src = fs.readFileSync(0, "utf8");
const start = src.indexOf("function extractUrlExt(raw)");
const end = src.indexOf("function openZenWebContextMenu(e)");
const slice = src.slice(start, end);

function makeNode(tag, opts = {}) {
  return {
    nodeType: 1,
    tagName: tag.toUpperCase(),
    currentSrc: opts.currentSrc || "",
    src: opts.src || "",
    width: opts.width || 0,
    height: opts.height || 0,
    parentElement: null,
    shadowRoot: opts.shadowRoot || null,
    _children: opts.children || [],
    _rect: opts.rect || { left: 0, top: 0, right: 512, bottom: 512, width: 512, height: 512 },
    closest() { return null; },
    getAttribute(k) { return k === "src" ? (opts.src || "") : null; },
    getBoundingClientRect() { return this._rect; },
    querySelectorAll(sel) {
      const want = sel.toUpperCase();
      return this._children.filter(c => c.tagName === want);
    }
  };
}

const blobImg = makeNode("img", { currentSrc: "blob:https://gemini.google.com/abc-123", src: "blob:https://gemini.google.com/abc-123" });
const overlayDiv = makeNode("div");
const wrapperDiv = makeNode("div", { children: [blobImg, overlayDiv] });
overlayDiv.parentElement = wrapperDiv;

const shadowImg = makeNode("img", { currentSrc: "data:image/png;base64,iVBORw0KGgo=", src: "data:image/png;base64,iVBORw0KGgo=" });
const shadowHost = makeNode("generated-image", {
  shadowRoot: { elementsFromPoint: () => [shadowImg] }
});

const ctx1 = {
  window: { location: { href: "https://gemini.google.com/app/1" }, getComputedStyle: () => ({ backgroundImage: "none" }) },
  document: { title: "Naruto", elementsFromPoint: () => [overlayDiv, wrapperDiv] },
  URL,
};
vm.createContext(ctx1);
vm.runInContext(slice, ctx1);
const resBlobWrapped = ctx1.detectContextTargets({ target: overlayDiv, clientX: 200, clientY: 200 });

const ctx2 = {
  window: { location: { href: "https://gemini.google.com/app/2" }, getComputedStyle: () => ({ backgroundImage: "none" }) },
  document: { title: "Gemini", elementsFromPoint: () => [shadowHost] },
  URL,
};
vm.createContext(ctx2);
vm.runInContext(slice, ctx2);
const resShadow = ctx2.detectContextTargets({ target: shadowHost, clientX: 200, clientY: 200 });

console.log(JSON.stringify({
  blobSrc: resBlobWrapped.imgSrc,
  blobHasImg: !!resBlobWrapped.imgEl,
  blobStem: ctx1.inferMediaStem(resBlobWrapped.imgSrc, "tp_image"),
  shadowSrc: resShadow.imgSrc,
  shadowExt: ctx2.extractUrlExt(resShadow.imgSrc)
}));
"""
    proc = subprocess.run(
        ["node", "-e", node_script],
        input=content_js,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert proc.returncode == 0, f"Node Gemini media test failed:\n{proc.stderr}\n{proc.stdout}"
    res = json.loads(proc.stdout.strip().splitlines()[-1])
    assert res["blobSrc"] == "blob:https://gemini.google.com/abc-123"
    assert res["blobHasImg"] is True
    assert res["blobStem"] == "Naruto"
    assert res["shadowSrc"].startswith("data:image/png;base64,")
    assert res["shadowExt"] == "png"

    # Web context menu groups screenshot actions into submenu and drops Quét ô mật khẩu (Autofill)
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    assert 'addSubmenu("📸 Chụp ảnh màn hình..."' in content_js
    assert "Quét ô mật khẩu" not in content_js
    assert "Quét ô mật khẩu" not in tab_shell
    assert "Quét ô mật khẩu" not in titlebar


def test_space_and_container_cookie_polish_and_sync():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")

    # 1. Clean slug naming & full container lifecycle in Rust
    for sym in (
        "container_slug_from_workspace_name",
        "migrate_tab_container",
        "ReopenTabInContainer",
        "ClearContainerData",
        "reopen_tab_in_container",
        "clear_container_data",
    ):
        assert sym in main_rs, f"Missing Space/Container symbol {sym} in src/main.rs"

    create_ws_blk = main_rs.split("AppCmd::CreateWorkspace(name) => {", 1)[1].split("AppCmd::SetActiveWorkspace", 1)[0]
    assert "container_slug_from_workspace_name" in create_ws_blk
    assert "normalize_container_id(&id)" not in create_ws_blk

    move_ws_blk = main_rs.split("AppCmd::MoveTabToWorkspace { tab_id, workspace_id } => {", 1)[1].split("AppCmd::ReorderTab { source_id,", 1)[0]
    assert "migrate_tab_container" in move_ws_blk

    space_move_blk = tab_shell.split("var otherSpaces = spaces.filter(function(w)", 1)[1].split("if (!tab.worker_kind", 1)[0]
    assert "Di chuyển Tab sang Space:" in space_move_blk
    assert "move_tab_to_workspace" in space_move_blk
    assert "contTag" not in space_move_blk

    container_open_blk = tab_shell.split('var curCont = normalizeContainerSlugJs(tab.container_id || "default");', 1)[1].split('addSep();\n      if (!prefs.hide_close_others)', 1)[0]
    assert "getSpacePrimaryContainerMap" in tab_shell
    assert "!spacePrimaryContainers[c]" in container_open_blk
    assert 'cmd: "new_tab", url: tab.url || "tp://newtab", isolated: false, container_id: cid' in container_open_blk
    assert 'cmd: "reopen_tab_in_container"' not in container_open_blk

    upd_ws_blk = main_rs.rsplit("AppCmd::UpdateWorkspaceStyle {", 1)[1].split("AppCmd::ReopenTabInContainer { tab_id,", 1)[0]
    assert "migrate_tab_container" in upd_ws_blk
    assert "self.save_session();" in upd_ws_blk

    # 2. Space Popover expands outside narrow sidebar, scrolls cleanly, and avoids duplicated wpBox init
    sp_css = tab_shell.split(".space-popover {", 1)[1].split("}", 1)[0]
    assert "position: fixed;" in sp_css
    assert "overflow-y: auto;" in sp_css
    assert "max-height:" in sp_css
    open_ed_blk = tab_shell.split("function openSpaceEditor(space, focusField) {", 1)[1].split("function openSpaceDeleteConfirm", 1)[0]
    assert open_ed_blk.count('getElementById("space_wallpaper_choices")') == 1

    # 3. Vertical tabs show container indicator, right-click tab & + New Tab offer Container actions, and clear cookie button works
    for required in (
        'id="space_clear_container_btn"',
        'id="v_container_quick_menu"',
        'id="v_newtab_btn"',
        "v-tab-container-pill",
        "has-container",
        "openContainerNewTabMenu",
        "reopen_tab_in_container",
        "clear_container_data",
        'id="space_manager_overlay"',
        'id="multi_container_overlay"',
        'id="space_create_btn"',
        "submitCreateSpace",
        "set_container_workspaces",
        "open_url_in_containers",
        "allowed_containers",
        "extension_mode",
        "enabled_extensions",
    ):
        assert required in tab_shell, f"Missing Space/Container UI hook {required}"

    # 4. #v_menu_backdrop must not sit at a sibling z-index above #space_popover inside a separate isolation stacking context
    vroot_close_marker = 'id="v_worker_list" class="extension-tab-list"></div>\n    </section>\n  </div>'
    assert vroot_close_marker in tab_shell
    assert tab_shell.index(vroot_close_marker) < tab_shell.index('id="space_popover"'), (
        "#space_popover must sit outside #vertical_root stacking isolation"
    )
    assert "#space_manager_overlay.open" in tab_shell
    assert "#multi_container_overlay.open" in tab_shell
    assert "isSpaceOverlayOpen" in tab_shell
    assert 'id="v_url_cont_pill"' in tab_shell
    assert 'id="v_newtab_cont_btn"' in tab_shell
    assert 'id="v_container_strip"' in tab_shell
    assert 'id="v_container_popover"' in tab_shell
    assert 'id="space_cont_btn"' in tab_shell
    assert 'id="space_quick_add_btn"' in tab_shell
    assert ".v-cont-chip.is-container" in tab_shell
    assert "overflow-x: auto" in tab_shell and "scrollbar-width: none" in tab_shell
    assert 'setAttribute("aria-pressed", String(isAct))' in tab_shell
    assert 'document.createElementNS("http://www.w3.org/2000/svg", "svg")' in tab_shell
    assert 'scLbl.textContent = String(spAllowed.length)' in tab_shell
    assert 'id="space_delete_container_btn"' in tab_shell
    assert "openActiveTabContainerMenu" in tab_shell
    assert "openQuickCreateSpacePopover" in tab_shell
    assert "openContainerQuickPopover" in tab_shell
    assert "renderContainerStrip" in tab_shell
    assert "submitQuickCreateContainer" in tab_shell
    assert "deleteSelectedMatrixContainer" in tab_shell

    for sym in (
        "SetContainerWorkspaces",
        "OpenUrlInContainers",
        "DeleteContainer",
        "apply_workspace_extension_policy",
        "set_container_workspaces",
        "open_url_in_containers",
        "delete_container",
        "allowed_containers",
        "extension_mode",
        "enabled_extensions",
    ):
        assert sym in main_rs, f"Missing Multi-Container/Extension symbol {sym} in src/main.rs"

    assert ".innerHTML" not in tab_shell
    assert ".outerHTML" not in tab_shell
    assert "insertAdjacentHTML" not in tab_shell


def test_fb_sheet_auto_poster_contract():
    import json

    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    fb_sheet_rs = (ROOT / "src/fb_sheet.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    ai_panel = (ROOT / "src/ai_panel.html").read_text(encoding="utf-8")
    content_js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    skills = json.loads((ROOT / "skills/skills.json").read_text(encoding="utf-8"))

    for sym in (
        "parse_google_sheet_url",
        "parse_sheet_rows",
        "parse_schedule_time",
        "is_fb_row_approved",
        "is_fb_row_terminal",
        "fb_row_content_sig",
        "load_media_payloads",
        "writeback_sheet_status",
        "ping_apps_script",
        "apps_script_template",
    ):
        assert sym in fb_sheet_rs, f"Missing {sym} in src/fb_sheet.rs"

    for sym in (
        "mod fb_sheet;",
        "OpenFbSheetModal",
        "FetchFbSheet",
        "RunFbSheetPost",
        "SetFbSheetAutoWatch",
        "FbSheetAutoWatchTick",
        "FbSheetPostDomFinished",
        "FbSheetWritebackFinished",
        "open_fb_sheet_modal",
        "set_fb_sheet_auto_watch",
        "fb_sheet_post_done",
    ):
        assert sym in main_rs, f"Missing {sym} in src/main.rs"

    assert 'id="fb_sheet_overlay"' not in tab_shell
    assert "open_fb_sheet_modal" in tab_shell
    assert "cachedShellSkills" in tab_shell

    for hook in (
        'id="tab_mode_fb_sheet"',
        'id="fb_sheet_view"',
        'id="fb_sh_url_inp"',
        'id="fb_sh_script_inp"',
        'id="fb_sh_auto_watch_btn"',
        'id="fb_sh_cards_list"',
        "open_fb_sheet_poster",
        "set_fb_sheet_auto_watch",
        "__tpOpenFbSheetInCowork",
        "__tpOnFbSheetFetched",
        "__tpOnFbSheetPostResult",
        "fb_sheet_config",
    ):
        assert hook in ai_panel, f"Missing {hook} in src/ai_panel.html"

    assert "window.__tpRunFbPostAutomation" in content_js
    assert ".innerHTML" not in content_js
    assert ".innerHTML" not in tab_shell
    assert '<input type="checkbox"' not in tab_shell

    fb_skill = next((s for s in skills if "Facebook" in s.get("name", "")), None)
    assert fb_skill is not None
    assert any(st.get("type") == "open_fb_sheet_poster" for st in fb_skill.get("steps", []))


def test_mcp_cdp_bridge_contract():
    cdp_rs = (ROOT / "src" / "cdp_bridge.rs").read_text(encoding="utf-8")
    mcp_rs = (ROOT / "src" / "mcp_server.rs").read_text(encoding="utf-8")
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    fb_rs = (ROOT / "src" / "fb_sheet.rs").read_text(encoding="utf-8")
    content_js = (ROOT / "src" / "content_agent.js").read_text(encoding="utf-8")

    for hook in (
        "CallDevToolsProtocolMethod",
        "DOM.getDocument",
        "DOM.querySelector",
        "DOM.setFileInputFiles",
        "DOM.getBoxModel",
        "Input.dispatchMouseEvent",
        "Input.insertText",
        "Input.dispatchKeyEvent",
    ):
        assert hook in cdp_rs, f"Missing {hook} in src/cdp_bridge.rs"

    for tool in (
        "tp_cdp_call",
        "tp_set_file_input_files",
        "tp_cdp_click",
        "tp_cdp_type",
    ):
        assert tool in mcp_rs, f"Missing {tool} schema in src/mcp_server.rs"
        assert f'"{tool}"' in main_rs, f"Missing {tool} handler in src/main.rs"

    assert "resolve_media_local_files" in fb_rs
    assert "extract_google_drive_file_id" in fb_rs
    assert "MAX_CDP_MEDIA_BYTES" in fb_rs
    assert "fb_sheet_attach_media_cdp" in content_js
    assert "fb_sheet_insert_text_cdp" in content_js
    assert "fb_sheet_click_cdp" in content_js
    assert "fb_sheet_progress" in content_js
    assert "__tpOnFbMediaAttached" in content_js
    assert "__tpOnFbTextInserted" in content_js
    assert "__tpOnFbClickedCdp" in content_js
    assert "fb_sheet_attach_media_cdp" in main_rs
    assert "fb_sheet_insert_text_cdp" in main_rs
    assert "fb_sheet_click_cdp" in main_rs
    assert "fb_sheet_progress" in main_rs
    assert "is_fb_composer_capable_url" in main_rs
    ai_panel_html = (ROOT / "src" / "ai_panel.html").read_text(encoding="utf-8")
    assert 'id="fb_sh_steps_bar"' in ai_panel_html
    assert "__tpOnFbSheetProgress" in ai_panel_html
    assert "pruneFbSheetErrorHistory" in ai_panel_html
    assert "openedScheduleBtn" in content_js
    assert "lên lịch đăng bài" in content_js
    assert "/post/create" in main_rs
    assert "/professional_dashboard/content_calendar/" in main_rs
    assert "fb_sheet_reopen_home" in main_rs
    assert "fb_sheet_reopen_home" in content_js
    assert "ensure_fb_poster_worker_tab" in main_rs
    assert '"fb_poster"' in main_rs
    assert "strip_error_entries_from_fb_history_json" in main_rs
    assert ".innerHTML" not in content_js
    assert "insertAdjacentHTML" not in content_js


def test_zen_library_bookmarks_tree_and_html_transfer():
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    bookmarks_rs = (ROOT / "src" / "bookmarks.rs").read_text(encoding="utf-8")
    settings_html = (ROOT / "src" / "settings_modal.html").read_text(encoding="utf-8")
    content_js = (ROOT / "src" / "content_agent.js").read_text(encoding="utf-8")

    for required_id in (
        'id="zl_nav_bookmarks"',
        'id="zl_cnt_bookmarks"',
        'id="zl_pane_bookmarks"',
        'id="zb_search"',
        'id="zb_filter_toggle"',
        'id="zb_filter_panel"',
        'id="zb_editor_panel"',
        'id="zb_list"',
        'id="zb_status_banner"',
    ):
        assert required_id in tab_shell, f"Missing Zen Library bookmarks element {required_id}"

    assert "renderZenBookmarksDrawer" in tab_shell
    assert "openZbEditor" in tab_shell
    assert "saveZbEditor" in tab_shell
    assert "import_bookmarks_html" in tab_shell
    assert "export_bookmarks_html" in tab_shell
    assert "import_bookmarks_html" in settings_html
    assert "export_bookmarks_html" in settings_html
    assert "__tpOnBookmarksTransferStatus" in settings_html
    assert "parse_netscape_bookmarks_html" in bookmarks_rs
    assert "merge_bookmarks_json" in bookmarks_rs
    assert "export_netscape_bookmarks_html" in bookmarks_rs
    assert "mod bookmarks;" in main_rs
    assert "ImportBookmarksHtml" in main_rs
    assert "ExportBookmarksHtml" in main_rs
    assert 'ToggleLibraryTab("bookmarks".to_string())' in main_rs
    assert 'toggle_library_tab", tab: "bookmarks"' in content_js


def test_container_proxy_and_user_agent_contract():
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")

    for required_id in (
        'id="sm_net_cid_badge"',
        'id="sm_cont_proxy"',
        'id="sm_cont_ua_preset"',
        'id="sm_cont_ua"',
        'id="sm_cont_net_status"',
    ):
        assert required_id in tab_shell, f"Missing Container Network element {required_id}"

    assert "saveSelectedContainerNetwork" in tab_shell
    assert "resetSelectedContainerNetwork" in tab_shell
    assert "save_container_network" in tab_shell
    assert "container_network_profiles" in main_rs
    assert "parse_wry_proxy_config" in main_rs
    assert "effective_user_agent_for_profile" in main_rs
    assert "effective_proxy_for_profile" in main_rs
    assert "with_proxy_config" in main_rs
    assert "SaveContainerNetwork" in main_rs


def test_container_editor_compact_visual_contract():
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")
    pane = tab_shell.split('<section class="sm-pane active" id="sm_pane_containers"', 1)[1].split("</section>", 1)[0]
    tabs = tab_shell.split('<div class="sm-tabs" id="sm_tabs">', 1)[1].split("</div>", 1)[0]

    assert '<details class="sm-box sm-network-box" id="sm_container_network_details">' in pane
    assert "<details" in pane and "<details open" not in pane
    assert "sm-icon-btn" in pane and "aria-label=\"Dọn Cookie\"" in pane
    assert "sm-confirm-label" in pane and 'querySelector(".sm-confirm-label")' in tab_shell
    assert "id=\"space_delete_container_btn\"" in pane
    assert "Container trong Space" in pane and "Dùng trong Spaces" in pane
    assert "1. Container" not in pane and "2. Chọn Space" not in pane
    assert "ui-ico" in tabs and "📦" not in tabs and "🧩" not in tabs and "🎨" not in tabs

    for element_id in (
        "sm_space_containers_list", "sm_container_presentation_editor", "sm_new_container_inp",
        "sm_matrix_container_sel", "sm_edit_matrix_container_btn",
        "sm_matrix_spaces_list", "sm_cont_proxy", "sm_cont_ua_preset", "sm_cont_ua",
        "sm_cont_net_status", "sm_net_cid_badge",
    ):
        assert f'id="{element_id}"' in pane, f"Missing Container editor hook {element_id}"

    assert "saveSelectedContainerNetwork()" in pane
    assert "resetSelectedContainerNetwork()" in pane
    assert "sendRust({ cmd: \"set_container_workspaces\"" in tab_shell
    assert "createSvgIcon([{ d: \"m3 8.2 3.1 3.1L13 4.8\" }])" in tab_shell
    assert "openContainerPresentationEditor" in tab_shell
    assert "saveContainerPresentation" in tab_shell
    assert "save_container_presentation" in tab_shell
    assert "createContainerIdentityIcon" in tab_shell
    assert "SaveContainerPresentation" in (ROOT / "src" / "main.rs").read_text(encoding="utf-8")


def test_force_dark_glass_24px_15pct_contract():
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    content_js = (ROOT / "src" / "content_agent.js").read_text(encoding="utf-8")
    settings_html = (ROOT / "src" / "settings_modal.html").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")

    assert "WALLPAPER_BACKDROP_HTML" in main_rs
    assert "wallpaper_backdrop_shell" in main_rs
    assert "force_dark_glass_opacity: 30" in main_rs
    assert "force_dark_glass_blur: 24" in main_rs
    assert "sync_tab_glass_backgrounds" in main_rs
    assert "ToggleForceDarkGlass" in main_rs
    assert "ToggleForceDarkDomain" in main_rs

    assert "applyForceDarkGlassCss" in content_js
    assert "__tp_force_dark_glass_css" in content_js
    assert "softenOpaqueLightSurfaces" in content_js
    assert "data-tp-glass-shell" in content_js
    assert "data-tp-glass-text" in content_js
    assert "data-tp-glass-icon" in content_js
    assert "data-tp-glass-fill" in content_js
    assert "stripWhiteLogoBorder" in content_js
    assert "--yt-spec-frosted-glass-desktop" in content_js
    assert "backdrop-filter: blur(18px)" in content_js
    assert "toggle_force_dark_domain" in content_js
    assert ".innerHTML" not in content_js

    for required_id in (
        'id="grp_force_dark_glass"',
        'id="sw_force_dark_glass"',
        'id="rng_fd_opacity"',
        'id="rng_fd_blur"',
        'id="inp_fd_excluded"',
    ):
        assert required_id in settings_html, f"Missing Force Dark Glass settings element {required_id}"

    assert "toggle_force_dark_glass" in tab_shell
    assert "toggle_force_dark_domain" in tab_shell


def test_per_site_permissions_contract():
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    settings_html = (ROOT / "src" / "settings_modal.html").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")

    for sym in (
        "SitePermissionRule",
        "TAB_PERMISSION_DOMAINS",
        "SITE_PERMISSION_OVERRIDES",
        "permission_response_for_tab",
        "resolve_site_permission_policy",
        "SaveSitePermission",
        "DeleteSitePermission",
        "site_permissions",
    ):
        assert sym in main_rs, f"Missing Per-Site Permission symbol {sym} in main.rs"

    for required_id in (
        'id="grp_per_site_permissions"',
        'id="inp_site_perm_domain"',
        'id="sel_site_perm_type"',
        'id="sel_site_perm_policy"',
        'id="site_perms_list"',
    ):
        assert required_id in settings_html, f"Missing settings element {required_id}"

    assert "renderSitePermissionsList" in settings_html
    assert "saveSitePermissionOverride" in settings_html
    assert "deleteSitePermissionOverride" in settings_html
    assert 'id="v_url_info_perms"' in tab_shell
    assert "renderVerticalUrlInfoPerms" in tab_shell
    assert "save_site_permission" in tab_shell


def test_tab_folders_sidebar_upgrade_contract():
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")

    for sym in (
        "normalize_color",
        "normalize_icon",
        "allow_empty",
        "CreateTabFolder",
        "UpdateTabFolderStyle",
        "NewTabInFolder",
        "SleepFolderTabs",
        "SplitScreenFolderTabs",
        "CloseTabFolder",
    ):
        assert sym in main_rs, f"Missing TabFolder symbol {sym} in main.rs"

    for ui_marker in (
        'id="v_newfolder_btn"',
        "v-folder-badge-ico",
        "v-folder-favicons",
        "v-folder-ungroup-drop",
        "openFolderStyleMenu",
        "openFolderContextMenu",
        "new_tab_in_folder",
        "update_tab_folder_style",
        "sleep_tab_folder",
        "split_screen_tab_folder",
        "close_tab_folder",
        "create_tab_folder",
    ):
        assert ui_marker in tab_shell, f"Missing TabFolder UI marker {ui_marker} in tab_shell.html"


def test_zen_pro_six_upgrades_contract():
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    layout_rs = (ROOT / "src" / "layout.rs").read_text(encoding="utf-8")
    split_resizer = (ROOT / "src" / "split_resizer.html").read_text(encoding="utf-8")
    settings_html = (ROOT / "src" / "settings_modal.html").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")
    content_js = (ROOT / "src" / "content_agent.js").read_text(encoding="utf-8")

    # 1. Live Split Resizer
    assert "compute_split_resizer_rect" in layout_rs
    assert "SPLIT_RESIZER_HTML" in main_rs
    assert "split_resizer_shell" in main_rs
    assert "StartSplitResize" in main_rs and "SetSplitRatio" in main_rs
    assert "start_split_resize" in split_resizer and "reset_split_ratio" in split_resizer

    # 2. Per-Domain Cookie Inspector & Clear
    assert "InspectCookies" in main_rs and "ClearDomainCookies" in main_rs
    assert "cookie_domain_matches" in main_rs and "summarize_cookie_domains" in main_rs
    assert 'id="grp_site_cookies_inspector"' in settings_html
    assert "__tpOnCookieDomains" in settings_html
    assert 'id="v_url_info_clear_cookies"' in tab_shell

    # 3. Tab Search Filter + Hover Tab Preview + 4. SuperPins + Auto-Archive
    assert 'id="v_tab_filter_btn"' in tab_shell and 'id="v_tab_filter_bar"' in tab_shell
    assert 'id="v_tab_hover_preview"' in tab_shell and "attachTabHoverPreview" in tab_shell
    assert "v-superpin-dot" in tab_shell
    assert "tab_archive_hours" in main_rs and "can_auto_archive_tab" in main_rs
    assert 'id="seg_archive_24"' in settings_html

    # 5. Calculator/Converter + AI Summarize + 6. Media Speed/Boost + Swipe Gesture
    assert "evaluateInstantOmniboxExpr" in tab_shell
    assert "AI Cowork: Tóm tắt trang đang mở" in tab_shell
    assert 'id="v_media_speed_btn"' in tab_shell and 'id="v_media_boost_btn"' in tab_shell
    assert "action.indexOf(\"speed:\")" in content_js and "action.indexOf(\"boost:\")" in content_js
    assert "initEdgeSwipeNav" in content_js
    assert ".innerHTML" not in content_js


def test_horizontal_titlebar_compact_more_menu_contract():
    titlebar = (ROOT / "src" / "titlebar.html").read_text(encoding="utf-8")

    # 1. URL bar widened & bookmark star embedded inside .tb-omni-form
    assert "body.mode-horizontal .tb-omni-wrap:focus-within" in titlebar
    omni_block = titlebar.split('<form class="tb-omni-form"', 1)[1].split("</form>", 1)[0]
    assert 'id="btn_copy_url"' in omni_block
    assert 'id="btn_bookmark"' in omni_block
    assert ".omni-mini-btn.bookmarked" in titlebar

    # 2. + New Tab sits right after #tb_horiz_tabs; "Thả ở cuối" hidden until dragging
    main_bar = titlebar.split('<div class="tb-main-bar">', 1)[1].split('<div class="tb-win-controls', 1)[0]
    pos_tabs = main_bar.index('id="tb_horiz_tabs"')
    pos_new_tab = main_bar.index('id="btn_new_tab"')
    assert pos_new_tab > pos_tabs
    assert ".tb-horiz-tabs.is-dragging .tb-tab-drop-end" in titlebar
    assert "setHorizontalTabDragging(true)" in titlebar
    assert "setHorizontalTabDragging(false)" in titlebar

    # 3. Secondary tools consolidated into #btn_more_tools (⋯) & #tb_more_popover
    right_tools = main_bar.split('<div class="tb-right-tools tb-no-drag">', 1)[1]
    assert 'id="btn_more_tools"' in right_tools
    assert 'id="tb_more_popover"' in right_tools
    more_pop = right_tools.split('id="tb_more_popover"', 1)[1]
    for marker in (
        'id="btn_new_window"',
        "new_private_tab",
        "open_history",
        "open_bookmarks_library",
        "reader_mode",
        'id="btn_screenshot"',
        'id="tb_screenshot_popover"',
        "print_active",
        "open_devtools",
        'id="lbl_zoom_pct"',
    ):
        assert marker in more_pop, f"Expected {marker} inside #tb_more_popover"

    # Right bar outside popovers keeps only Extensions pin zone, Downloads, Extensions, Split & More
    bar_before_more = right_tools.split('id="btn_more_tools"', 1)[0]
    assert 'id="btn_bookmark"' not in bar_before_more
    assert 'id="btn_new_window"' not in bar_before_more
    assert "toggleMoreMenu" in titlebar
    assert "closeMoreMenu" in titlebar


def test_sidebar_zen_polish_and_instant_switch_contract():
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")

    # 1. Frosted glass surface tokens + clean narrow + New Tab row without Ctr clip
    assert "--bg-glass-pill:" in tab_shell and "--bg-glass-active:" in tab_shell
    assert "@media (max-width: 268px)" in tab_shell
    assert "#vertical_root.is-dragging-tabs .tab-drop-end" in tab_shell
    assert "setVerticalTabDragging(true)" in tab_shell
    assert "setVerticalTabDragging(false)" in tab_shell

    # 2. Vector SVGs replace raw OS emojis on New Folder / Filter / Downloads / History / Extensions
    for raw_emoji in (">📁+</button>", ">🔍</button>"):
        assert raw_emoji not in tab_shell
    ext_row = tab_shell.split('id="v_ext_row"', 1)[1].split('id="v_ext_popover"', 1)[0]
    for raw_emoji in ("<span>⬇</span>", "<span>🕘</span>", "<span>🧩</span>"):
        assert raw_emoji not in ext_row

    # 3. 2-row compact footer without duplicate "✦ x · ★ x ⚙" or "+1c" clutter
    space_strip = tab_shell.split('<div class="space-strip-row">', 1)[1].split('<div class="v-ext-row"', 1)[0]
    assert 'id="space_icon_strip"' in space_strip
    assert 'id="space_toggle"' in space_strip
    assert 'id="space_cont_btn"' in space_strip
    assert 'id="space_quick_add_btn"' in space_strip
    assert '+1c' not in tab_shell

    # 4. 0ms optimistic tab active switch + sliding pill + DOM reuse (no replaceChildren on active switch)
    assert 'id="v_active_pill"' in tab_shell
    assert "function applyOptimisticVerticalActiveTab(tabId)" in tab_shell
    assert "function positionVerticalActiveIndicator(animate)" in tab_shell
    assert "function reconcileVerticalTabStates(tabs, activeIdx)" in tab_shell
    assert "function buildVerticalLayoutSig(" in tab_shell

    # Active tab border and sliding pill follow the tab's live Container color.
    active_pill_css = tab_shell.split("  .v-active-pill {", 1)[1].split("  .v-active-pill::before", 1)[0]
    active_tab_css = tab_shell.split("  .v-tab-item.active {", 1)[1].split("  .v-tab-item.active::after", 1)[0]
    assert "border: 1px solid var(--tab-container-color, var(--space-accent, var(--accent)));" in active_pill_css
    assert "border-color: var(--tab-container-color, var(--space-accent, var(--accent)));" in active_tab_css
    assert ".v-tab-item.selected:not(.active)" in tab_shell
    reconcile_block = tab_shell.split("function reconcileVerticalTabStates(tabs, activeIdx)", 1)[1].split("function appendVerticalEndDropTarget", 1)[0]
    assert 'var contColor = getContainerColor(contId);' in reconcile_block
    assert 'row.style.setProperty("--tab-container-color", contColor)' in reconcile_block

    # 5. FocusIndex syncs single-tab selection natively to skip duplicate set_tab_selection IPC
    focus_idx = main_rs.split("AppCmd::FocusIndex(idx) => {", 1)[1].split("AppCmd::FocusLastTab =>", 1)[0]
    assert "self.selected_tab_ids.insert(tab_id);" in focus_idx


def test_silvermu_typography_and_ui_font_size_contract():
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src" / "titlebar.html").read_text(encoding="utf-8")
    settings_html = (ROOT / "src" / "settings_modal.html").read_text(encoding="utf-8")

    # 1. Bundled WOFF2 subsets for Lora (Vietnamese + Latin) & Philosopher (Display, Vietnamese + Latin)
    for asset in (
        "Lora-normal-400-700-vietnamese.woff2",
        "Lora-normal-400-700-latin.woff2",
        "Lora-italic-400-700-vietnamese.woff2",
        "Philosopher-normal-400-vietnamese.woff2",
        "Philosopher-normal-700-vietnamese.woff2",
    ):
        assert (ROOT / "assets" / "fonts" / asset).exists(), f"Missing font asset {asset}"
        assert asset in main_rs

    # 2. CSS tokens & preset/size switching in heading_font_css + Rust config
    for marker in (
        "Lora TP",
        "Philosopher TP",
        "--tp-font-body",
        "--tp-font-display",
        "--tp-fs-base",
        "normalize_ui_font_preset",
        "normalize_ui_font_size",
        "ui_font_preset",
        "ui_font_size",
    ):
        assert marker in main_rs

    # 3. Larger readable defaults on Sidebar, Titlebar, Settings & Settings UI picker
    assert "var(--tp-fs-base" in tab_shell
    assert "var(--tp-fs-sm" in titlebar
    for picker in ('id="seg_font_silvermu"', 'id="seg_font_system"', 'id="seg_fsize_medium"', 'id="seg_fsize_large"', 'id="seg_fsize_xlarge"'):
        assert picker in settings_html

    # 4. Page Translate triggers surfaced cleanly across Web Context Menu, URL Popover, Command Bar & Titlebar More
    content_js = (ROOT / "src" / "content_agent.js").read_text(encoding="utf-8")
    assert "window.__tpTogglePageTranslate" in content_js
    assert "Dịch toàn trang" in content_js
    assert "TranslateActivePage" in main_rs and "translate_active_page" in main_rs
    assert 'id="v_url_info_translate"' in tab_shell
    assert "translate_active_page" in titlebar


def test_translate_vn_font_fix_web_ctx_font_and_sidebar_url_nav_contract():
    content_js = (ROOT / "src" / "content_agent.js").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")

    # 1. Full-page translation normalizes NFC & swaps non-Vietnamese webfonts cleanly
    for marker in (
        "normalizeTranslatedText",
        'normalize("NFC")',
        "detectVnFontFixKind",
        "__tp-translated-vi",
        "data-tp-tr-fix",
        "__tpTranslatedFontEls",
    ):
        assert marker in content_js

    # 2. Web right-click context menu uses active page font with crisp 13px sizing
    assert "resolvePageContextFont" in content_js
    assert 'menu.style.setProperty("font-family", resolvePageContextFont(), "important")' in content_js
    assert "font-size: 13px !important" in content_js

    # 3. Sidebar URL bar houses Back / Forward / Reload navigation controls ABOVE the URL pill
    url_row = tab_shell.split('id="v_url_form"', 1)[1].split('id="v_url_pill"', 1)[0]
    assert 'class="v-url-nav"' in url_row
    assert "flex-direction: column;" in tab_shell.split(".v-controls {", 1)[1].split("}", 1)[0]
    for btn_id, cmd in (("v_nav_back", "nav_back"), ("v_nav_fwd", "nav_forward"), ("v_nav_reload", "reload")):
        assert f'id="{btn_id}"' in url_row
        assert f"cmd:'{cmd}'" in url_row


def test_kurama_peeker_is_disabled():
    main_rs = (ROOT / "src" / "main.rs").read_text(encoding="utf-8")

    assert 'include_str!("kurama_peeker.html")' not in main_rs
    assert "with_html(KURAMA_PEEKER_HTML)" not in main_rs
    assert "let show_kurama =" not in main_rs


def test_sidebar_container_chip_strip_url_pill_and_quick_popover_contract():
    tab_shell = (ROOT / "src" / "tab_shell.html").read_text(encoding="utf-8")

    # 1. URL container pill stays hidden on default container without custom network config
    url_pill_blk = tab_shell.split('var contPill = document.getElementById("v_url_cont_pill");', 1)[1].split("var isReal = isVerticalRealWebUrl", 1)[0]
    assert 'curCid !== "default" || hasCustomNet' in url_pill_blk
    assert "spAllowed.length > 1" not in url_pill_blk

    # 2. Tab rows use compact colored dot indicator instead of text pill crowding titles
    pill_blk = tab_shell.split("if (!iconOnly && hasCont && !t.worker_kind) {", 1)[1].split("row.appendChild(cPill);", 1)[0]
    assert 'cPill.textContent = ""' in pill_blk
    assert 'cPill.setAttribute("aria-label", "Container cookie: " + getContainerLabel(contId))' in pill_blk

    # 3. 1-tap Container chip strip + footer quick popover + Space toggle without "+1c"
    assert "+1c" not in tab_shell
    assert 'label.textContent = activeName + " ▾";' in tab_shell
    assert 'id="v_container_strip"' in tab_shell
    assert 'id="v_container_popover"' in tab_shell
    assert 'id="space_cont_btn"' in tab_shell
    assert "cloneSpaceToDraft(actWs)" in tab_shell
    assert "vTabContainerFilter" in tab_shell

    # 4. Inline JS inside tab_shell.html parses cleanly in Node vm
    import subprocess
    scripts = tab_shell.split("<script>")[1:]
    main_js = scripts[-1].split("</script>", 1)[0]
    proc = subprocess.run(
        ["node", "-e", "const fs=require('fs'),vm=require('vm'); new vm.Script(fs.readFileSync(0,'utf8'));"],
        input=main_js,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert proc.returncode == 0, f"tab_shell.html inline JS syntax error:\n{proc.stderr}"


def test_vertical_webview_left_corners_use_native_clip_region():
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    assert "fn build_web_corner_cap_html" in source
    assert "web_corner_top_shell" in source
    assert "web_corner_bot_shell" in source
    assert "EnableWindow(wv.hwnd().0 as isize, 0)" in source
    assert "self.tab_orientation == TabOrientation::VerticalLeft" in source
    assert "Self::send_webview_to_back(&active_tab.webview)" in source
