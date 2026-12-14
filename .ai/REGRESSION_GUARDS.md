# Regression Guards — TPbrowser

## Default-browser external URL delivery

- **User symptom:** Windows routes an HTTP/HTTPS link to TPbrowser, but the window may only wake or the URL is absent from the tab.
- **Root cause fixed:** the already-running single-instance handoff serialized its HTTP request with invalid LF-only framing, so `/wake` could succeed without the JSON-RPC `tp_open_tab` body being parsed.
- **Invariant:** build the request with CRLF header lines and a blank-line boundary; compute `Content-Length` from UTF-8 body bytes. Validate only hosted HTTP/HTTPS URLs. Keep both fresh-launch and already-running activation paths routing the URL into a tab.
- **Regression coverage:** Rust `default_browser_launch_tests` checks CRLF framing/body length and URL validation. Live verification should separately confirm the native window is visible and the requested URL reaches a tab; process existence or `/wake` alone is insufficient.
- **Do not:** write Windows-protected `UserChoice` registry values or treat successful window wake as proof that URL delivery succeeded.
