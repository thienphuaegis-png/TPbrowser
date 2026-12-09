# TPbrowser Mobile Preview Implementation Plan

> **For agentic workers:** Use the existing AURELIA dark/light UI conventions; no new dependency.

**Goal:** Add a first-class “Điện thoại” panel inside TPbrowser's WebView2 Developer Tools, with device-sized viewport presets, custom dimensions, and an explicit off action.

**Architecture:** Keep the existing browser-menu controls as a fallback, and add a bundled internal Manifest V3 DevTools extension which registers a “Điện thoại” panel through `chrome.devtools.panels`. The panel calls `chrome.devtools.inspectedWindow.eval` in its inspected page to post the existing bounded mobile-preview IPC command; native routing uses the sending WebView's stable tab ID so the panel always emulates the page DevTools is inspecting. The native handler continues to apply WebView2 CDP device metrics/touch emulation and the pointer-transparent frame; turning preview off clears those overrides.

**Tech Stack:** Rust + tao/wry/WebView2 CDP (`Emulation.setDeviceMetricsOverride`, `Emulation.clearDeviceMetricsOverride`), internal WebExtension DevTools panel (`devtools_page`, `chrome.devtools.panels`, `chrome.devtools.inspectedWindow.eval`), HTML/CSS/JS and Python contract tests.

## Global Constraints
- Do not overwrite or revert existing unrelated changes. Current worktree already contains user/source changes including `TPbrowser.exe`; leave that binary untouched.
- Keep the feature opt-in and scoped to the active tab; preserve the existing DevTools command and all default desktop behavior.
- Use the existing AURELIA UI theme and message/IPC conventions; no new packages.
- Keep `.ai/` planning/checkpoint files in their required location. Do not read `config.json`, `.env*`, private keys, or `user_data/`.
- After source changes, update `.ai/STATE.md` and `.ai/MAP.html`, regenerate `.ai/checkpoints/PROJECT_STATE.json` with `python scripts/generate_checkpoint.py`, and run `pytest -q tests/test_checkpoint_integrity.py`.

## Files
| File | Responsibility |
|---|---|
| `extensions/tpbrowser_mobile_preview/manifest.json`, `devtools.html`, `devtools.js`, `panel.html`, `panel.js`, `phone.svg` | Register a built-in DevTools panel; expose presets, bounded custom dimensions and enable/disable controls; send commands through the inspected page's Wry IPC bridge. |
| `src/main.rs` (`AppCmd`, IPC dispatch, `TpBrowserApp::execute`) | Validate dimensions and route DevTools-originated commands to the source WebView/tab before applying/clearing CDP metrics, touch emulation, and frame. |
| `src/extensions.rs` / `src/main.rs` extension metadata projection | Keep this internal DevTools panel out of the user's install/disable/remove list while leaving extension loading enabled. |
| `.gitignore` | Keep the existing large extension bundles ignored while tracking this small built-in panel extension. |
| `src/titlebar.html` (existing browser menu) | Keep existing fallback presets/custom-size prompts and disable action. |
| `tests/test_browser_polish_features.py`, Rust unit test in `src/main.rs` | Contract checks for DevTools panel manifest/API, sender-tab routing, IPC/CDP and size validation. |
| `.ai/STATE.md`, `.ai/MAP.html`, `.ai/checkpoints/PROJECT_STATE.json` | Required checkpoint/project-map synchronization. |

## Scope Boundary & Anti-Drift Guards
1. Implement only the in-DevTools mobile-preview panel and native routing; do not add real-device USB/Wi-Fi support or replace the DevTools frontend.
2. Use reasonable presets (phone portrait sizes) plus custom width/height fields; validate integer bounds before sending native commands.
3. Ensure disabling preview clears CDP metrics and restores normal content bounds; tab changes must not leave stale emulation active on the wrong tab.
4. Verify via focused UI contract tests, checkpoint integrity, Rust tests/build. Do not claim live visual verification unless a fresh application launch and interaction are performed.

## Implementation Tasks

### Task 1: Define and test viewport dimension validation
- Reject widths outside 240–1440 and heights outside 320–2560, including zero/malformed input.
- Verify minimum/maximum boundaries and representative phone dimensions with the Rust unit test.

### Task 2: Wire active-WebView emulation
- Add typed IPC commands for setting and clearing mobile preview metrics.
- Apply/clear `Emulation.setDeviceMetricsOverride` and touch emulation on the active WebView; inject/remove a pointer-transparent rounded viewport border.
- Keep default desktop behavior unchanged; command applies only to the active tab when invoked.

### Task 3: Add the bundled DevTools panel
- Add the internal Manifest V3 extension under `extensions/tpbrowser_mobile_preview/`; register a “Điện thoại” panel using `chrome.devtools.panels.create`.
- Add 390×844 and 412×915 presets, custom width/height inputs with client-side validation, an enable action, and an explicit disable action.
- Route panel actions with `chrome.devtools.inspectedWindow.eval` to the inspected page's `window.chrome.webview.postMessage`; native IPC must bind the request to the sending `tab_id` rather than whichever tab is active later.
- Hide the internal panel from the user extension-management list without preventing the WebView2 profile from loading it.
- Verify extension manifest/JS contracts, source-tab targeting, and panel control wiring with tests.

### Task 4: Verify and sync project checkpoints
- Run focused tests, checkpoint integrity, Rust tests, release build, and `git diff --check`.
- Update `.ai/STATE.md` and `.ai/MAP.html`, regenerate the checkpoint.
- Do not modify or copy `TPbrowser.exe` unless separately requested.

## Acceptance Checklist
- [x] Mobile metrics and touch emulation can be enabled and cleared through the existing browser-menu controls.
- [x] Common phone presets and validated custom width/height are available in the browser menu.
- [ ] “Điện thoại” panel appears inside the real WebView2 DevTools window and controls the inspected tab.
- [x] A rounded viewport boundary is injected and removed with preview mode.
- [x] Default desktop behavior is unchanged while mobile preview is off.
- [x] Focused tests, checkpoint test, Rust tests, release build, and diff hygiene pass.
- [ ] Fresh live UI launch and visual interaction verified (not performed in this run).
