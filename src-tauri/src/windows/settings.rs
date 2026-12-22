use companion_core::error::SettingsTab;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use super::SETTINGS;

/// 설정 창이 이미 떠 있을 때 탭을 바꾸라고 알리는 이벤트
const SETTINGS_TAB_EVENT: &str = "settings-tab";

/// 설정 창을 열거나, 이미 열려 있으면 앞으로 가져온다.
///
/// Windows에서는 이벤트 처리 중에 창을 만들면 멈추므로 비동기 작업 안에서 불러야 한다.
pub fn open(app: &AppHandle, tab: Option<SettingsTab>) -> tauri::Result<()> {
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
        .browser_accelerator_keys(cfg!(debug_assertions))
        .center()
        .build()?;
    Ok(())
}
