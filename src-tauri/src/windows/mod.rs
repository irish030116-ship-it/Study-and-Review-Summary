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
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .browser_accelerator_keys(cfg!(debug_assertions));
    #[cfg(all(windows, debug_assertions))]
    let builder = connect_webdriver(builder);
    builder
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

/// E2E에서 WebDriver가 환경 변수로 주는 값을 직접 넘긴다.
///
/// 관리자 권한으로 실행하면 WebView2가 이 환경 변수를 무시한다. GitHub의 Windows 실행 환경이 그렇다.
/// <https://learn.microsoft.com/microsoft-edge/webview2/concepts/security>
#[cfg(all(windows, debug_assertions))]
fn connect_webdriver(
    builder: WebviewWindowBuilder<'_, Wry, AppHandle>,
) -> WebviewWindowBuilder<'_, Wry, AppHandle> {
    let Ok(args) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") else {
        return builder;
    };
    // 옵션을 직접 정하면 wry의 기본값이 빠져서 함께 적는다.
    let builder = builder.additional_browser_args(&format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --autoplay-policy=no-user-gesture-required {args}"
    ));
    match std::env::var_os("WEBVIEW2_USER_DATA_FOLDER") {
        Some(folder) => builder.data_directory(folder.into()),
        None => builder,
    }
}
