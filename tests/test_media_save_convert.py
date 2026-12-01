from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]


def test_media_module_exposes_discovery_dialog_and_converters():
    media_rs = (ROOT / "src/media.rs").read_text(encoding="utf-8")
    assert "pub fn discover_media_tools" in media_rs
    assert "pub fn pick_media_save_dialog" in media_rs
    assert "pub fn convert_and_save_image" in media_rs
    assert "pub fn convert_and_save_video" in media_rs
    assert "pub fn wrap_png_as_ico" in media_rs
    assert "pub fn install_portable_tool" in media_rs
    assert "pub fn validate_http_url" in media_rs
    assert "is_streaming_video_source" in media_rs


def test_content_agent_media_submenus_are_trusted_types_safe():
    js = (ROOT / "src/content_agent.js").read_text(encoding="utf-8")
    assert not re.search(r"\.(innerHTML|outerHTML)\s*=", js)
    assert "insertAdjacentHTML" not in js
    assert "Lưu ảnh thành..." in js
    assert "Lưu video thành..." in js
    assert "saveImageWithFormat" in js
    assert "saveVideoWithFormat" in js
    assert "tp-wctx-submenu" in js
    assert 'cmd: "save_media_as"' in js
    assert ".m3u8" in js


def test_main_rs_wires_media_commands_and_preserves_order():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    assert "mod media;" in main_rs
    assert "SaveMediaAs {" in main_rs
    assert "MediaSaveProgress {" in main_rs
    assert "MediaSaveFinished {" in main_rs
    assert "PickMediaToolPath {" in main_rs
    assert "InstallPortableMediaTool {" in main_rs
    assert "MediaToolInstallFinished {" in main_rs
    assert r'\"cmd\":\"save_media_as\"' in main_rs
    assert r'\"cmd\":\"pick_media_tool_path\"' in main_rs
    assert r'\"cmd\":\"install_portable_media_tool\"' in main_rs
    assert "media_jpg_quality" in main_rs
    assert "media_last_save_dir" in main_rs

    # Guardrail: AppCmd new variants must stay after CopyActiveHost at end of enum
    assert main_rs.index("CopyActiveHost") < main_rs.index("SaveMediaAs {")
    # Guardrail: new IPC branches must stay after ask_ai_with_screenshot
    assert main_rs.index(r'\"cmd\":\"ask_ai_with_screenshot\"') < main_rs.index(r'\"cmd\":\"save_media_as\"')


def test_settings_modal_exposes_media_saver_controls():
    settings = (ROOT / "src/settings_modal.html").read_text(encoding="utf-8")
    assert 'id="grp_media_saver"' in settings
    assert "renderMediaToolsSettings" in settings
    assert "applySetting('media_jpg_quality'" in settings
    assert "pick_media_tool_path" in settings
    assert "install_portable_media_tool" in settings
    assert '<input type="checkbox"' not in settings


def test_sidebar_and_titlebar_downloads_support_dismiss_collapse_and_clear():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")

    assert "DismissDownload {" in main_rs
    assert "ClearDownloads," in main_rs
    assert r'\"cmd\":\"dismiss_download\"' in main_rs
    assert r'\"cmd\":\"clear_downloads\"' in main_rs
    assert main_rs.index("MediaToolInstallFinished {") < main_rs.index("DismissDownload {")
    assert main_rs.index(r'\"cmd\":\"install_portable_media_tool\"') < main_rs.index(r'\"cmd\":\"dismiss_download\"')

    assert 'id="v_media_close_btn"' in tab_shell
    assert 'id="v_dl_clear_btn"' in tab_shell
    assert 'id="v_dl_collapse_btn"' in tab_shell
    assert 'id="v_dl_hide_btn"' in tab_shell
    assert "toggleDownloadsCardCollapse" in tab_shell
    assert "hideDownloadsCard" in tab_shell
    assert "dismiss_download" in tab_shell
    assert "clear_downloads" in tab_shell

    assert "dismiss_download" in titlebar
    assert "clear_downloads" in titlebar


def test_zen_downloads_library_drawer_contract():
    main_rs = (ROOT / "src/main.rs").read_text(encoding="utf-8")
    tab_shell = (ROOT / "src/tab_shell.html").read_text(encoding="utf-8")
    titlebar = (ROOT / "src/titlebar.html").read_text(encoding="utf-8")

    assert "OpenDownloadsDrawer," in main_rs
    assert "RetryDownload {" in main_rs
    assert "DeleteDownloadedFile {" in main_rs
    assert "CopyDownloadSource {" in main_rs
    assert "save_downloads" in main_rs
    assert "load_downloads" in main_rs
    assert "KeyCode::KeyJ" in main_rs

    assert 'id="v_dl_drawer_btn"' in tab_shell
    assert 'id="downloads_drawer_overlay"' in tab_shell
    assert 'id="zd_search"' in tab_shell
    assert 'id="zd_time"' in tab_shell
    assert 'id="zd_cats"' in tab_shell
    assert "renderZenDownloadsDrawer" in tab_shell
    assert "retry_download" in tab_shell
    assert "delete_downloaded_file" in tab_shell
    assert "copy_download_source" in tab_shell
    assert "retry_download" in titlebar
    assert "open_downloads_drawer" in titlebar


