use companion_core::error::{AppError, ErrorCode, Result, SettingsTab};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

use super::SETTINGS;

/// 설정 창이 이미 떠 있을 때 탭을 바꾸라고 알리는 이벤트
const SETTINGS_TAB_EVENT: &str = "settings-tab";

/// 창을 다 만들기 전에 또 열면 창이 여러 개 생기므로 한 번에 하나씩 연다.
static OPENING: Mutex<()> = Mutex::const_new(());

/// 설정 창을 열거나, 이미 열려 있으면 앞으로 가져온다.
///
/// Windows에서는 이벤트 처리 중에 창을 만들면 멈추므로 비동기 작업 안에서 불러야 한다.
pub async fn open(app: &AppHandle, tab: Option<SettingsTab>) -> Result<()> {
    let _opening = OPENING.lock().await;
    show(app, tab).map_err(|error| {
        tracing::error!(%error, "설정 창을 열지 못했습니다");
        AppError::new(ErrorCode::SettingsWindowFailed, error.to_string())
    })
}

fn show(app: &AppHandle, tab: Option<SettingsTab>) -> tauri::Result<()> {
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
    super::build(|| {
        super::window(app, SETTINGS, &page)
            .title("Desk Companion 설정")
            .inner_size(780.0, 640.0)
            .min_inner_size(620.0, 460.0)
            .center()
            .build()
    })?;
    Ok(())
}
