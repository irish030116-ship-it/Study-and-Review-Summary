//! 앱이 쓰는 창.

pub mod character;
mod click_through;
pub mod settings;

use std::time::Duration;

use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

pub const CHARACTER: &str = "character";
pub const SETTINGS: &str = "settings";

const RETRY_AFTER: Duration = Duration::from_millis(300);

/// 창을 다루다 실패해도 앱은 계속 돌아간다.
fn warn_if_failed(result: tauri::Result<()>) {
    if let Err(error) = result {
        tracing::warn!(%error, "창을 바꾸지 못했습니다");
    }
}

/// 모든 창에 똑같이 필요한 설정을 넣어서 창을 만들기 시작한다.
fn window<'a>(app: &'a AppHandle, label: &str, page: &str) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .browser_accelerator_keys(cfg!(debug_assertions))
}

/// 창을 만들지 못하면 한 번 더 시도한다.
///
/// 앱이 켜져 있는 동안 WebView2가 업데이트된 때처럼 웹 화면을 만들지 못할 수 있다. Microsoft는 이럴 때
/// 환경부터 새로 만들라고 권하는데, 창을 새로 만들면 그렇게 된다.
/// <https://learn.microsoft.com/microsoft-edge/webview2/reference/win32/icorewebview2environment>
fn build(make: impl Fn() -> tauri::Result<WebviewWindow>) -> tauri::Result<WebviewWindow> {
    make().or_else(|error| {
        tracing::warn!(%error, "창을 만들지 못해서 한 번 더 시도합니다");
        std::thread::sleep(RETRY_AFTER);
        make()
    })
}
