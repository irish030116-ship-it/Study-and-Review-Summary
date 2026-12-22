//! 앱이 쓰는 창.

pub mod character;
mod click_through;
pub mod settings;

pub const CHARACTER: &str = "character";
pub const SETTINGS: &str = "settings";

/// 창을 다루다 실패해도 앱은 계속 돌아간다.
fn warn_if_failed(result: tauri::Result<()>) {
    if let Err(error) = result {
        tracing::warn!(%error, "창을 바꾸지 못했습니다");
    }
}
