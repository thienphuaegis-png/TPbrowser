from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_devtools_command_is_wired():
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")
    assert "OpenDevTools" in source
    assert "open_devtools" in source
    assert "devtools" in titlebar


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
    assert 'id="v_shot_btn"' in tab_shell
    assert 'id="v_shot_popover"' in tab_shell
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
