use companion_core::error::Result;
use companion_core::settings::Settings;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::menu;
use crate::state::AppState;
use crate::windows::character;

const SETTINGS_CHANGED_EVENT: &str = "settings-changed";

/// 바뀐 부분만 받아서 저장하고 창과 트레이와 화면에 반영한다.
///
/// 설정 창, 메뉴, 휠로 크기 바꾸기 모두 이 함수를 거친다.
pub fn change(app: &AppHandle, state: &AppState, patch: &Value) -> Result<Settings> {
    let before = state.settings.get();
    let settings = state.settings.update(patch)?;
    if !settings.screen.enabled {
        state.screen.discard();
    }
    if settings.window != before.window {
        character::apply(app, state, &settings.window);
    }
    menu::refresh_tray(app);
    if app.emit(SETTINGS_CHANGED_EVENT, &settings).is_err() {
        tracing::warn!("설정이 바뀐 것을 창에 알리지 못했습니다");
    }
    Ok(settings)
}
