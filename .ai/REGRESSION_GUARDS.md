# Regression Guards — TPbrowser

## Default-browser external URL delivery

- **User symptom:** Windows routes an HTTP/HTTPS link to TPbrowser, but the window may only wake or the URL is absent from the tab.
- **Root cause fixed:** the already-running single-instance handoff serialized its HTTP request with invalid LF-only framing, so `/wake` could succeed without the JSON-RPC `tp_open_tab` body being parsed.
- **Invariant:** build the request with CRLF header lines and a blank-line boundary; compute `Content-Length` from UTF-8 body bytes. Validate only hosted HTTP/HTTPS URLs. Keep both fresh-launch and already-running activation paths routing the URL into a tab.
- **Regression coverage:** Rust `default_browser_launch_tests` checks CRLF framing/body length and URL validation. Live verification should separately confirm the native window is visible and the requested URL reaches a tab; process existence or `/wake` alone is insufficient.
- **Do not:** write Windows-protected `UserChoice` registry values or treat successful window wake as proof that URL delivery succeeded.

## New-tab omnibox focus / first keystroke

- **User symptom:** after opening a New Tab, typing without clicking failed to enter text in the central search box.
- **Root cause fixed:** NewTab WebView creation did not consistently own native focus; later focus restoration could fall back to browser chrome instead of the visible `#nt_input`.
- **Invariant:** create the active NewTab WebView focused; when the app window regains focus, refocus the active NewTab's central input unless an overlay is open. Preserve the first printable key if it arrives before the input owns focus, without consuming modified shortcuts or typing intended for another editable control.
- **Regression coverage:** `tests/test_browser_polish_features.py` checks the native focus/recovery wiring and first-keystroke path. Live-verify by opening a fresh New Tab and typing without clicking; confirm text appears in `#nt_input`.
- **Live verification:** on rebuilt root EXE, typed `tpfocuscheck` without clicking and observed it in the central field; app closed after the test. Root/release copies were byte-identical at SHA-256 `c650727980e84fe5f7c9c4ca8a11fd4a1d7032685500a16b84576a67b6de7f61`.
