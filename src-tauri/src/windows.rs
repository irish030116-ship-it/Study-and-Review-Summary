//! 앱이 쓰는 창.

use companion_core::error::SettingsTab;
use companion_core::screen::ScreenArea;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const CHARACTER: &str = "character";
pub const SETTINGS: &str = "settings";

/// 설정 창이 이미 떠 있을 때 탭을 바꾸라고 알리는 이벤트
const SETTINGS_TAB_EVENT: &str = "settings-tab";

pub fn create_character(app: &AppHandle, always_on_top: bool) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, CHARACTER, WebviewUrl::App("index.html".into()))
        .title("Desk Companion")
        .inner_size(340.0, 600.0)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(always_on_top)
        .skip_taskbar(true)
        .resizable(false)
        .build()?;
    Ok(())
}

/// 창이 놓인 모니터 전체.
pub fn monitor_of(window: &WebviewWindow) -> Option<ScreenArea> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let (position, size) = (monitor.position(), monitor.size());
    Some(ScreenArea {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

/// 설정 창을 열거나, 이미 열려 있으면 앞으로 가져온다.
pub fn open_settings(app: &AppHandle, tab: Option<SettingsTab>) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(SETTINGS) {
        if let Some(tab) = tab {
            app.emit_to(SETTINGS, SETTINGS_TAB_EVENT, tab)?;
        }
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let page = match tab.and_then(|tab| serde_json::to_value(tab).ok()) {
        Some(serde_json::Value::String(name)) => format!("settings.html#{name}"),
        _ => "settings.html".to_owned(),
    };
    WebviewWindowBuilder::new(app, SETTINGS, WebviewUrl::App(page.into()))
        .title("Desk Companion 설정")
        .inner_size(780.0, 640.0)
        .min_inner_size(620.0, 460.0)
        .center()
        .build()?;
    Ok(())
}
