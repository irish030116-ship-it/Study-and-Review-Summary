//! 트레이 아이콘과, 캐릭터를 오른쪽 클릭했을 때 나오는 메뉴. 두 메뉴는 내용이 같다.

use companion_core::settings::Settings;
use serde_json::{Value, json};
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuEvent};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewWindow, Wry};

use crate::state::Shared;
use crate::windows::{character, settings as settings_window};

const TRAY: &str = "main";

const TALK: &str = "talk";
const SETTINGS: &str = "settings";
const ALWAYS_ON_TOP: &str = "always_on_top";
const PROACTIVE: &str = "proactive";
const HIDE: &str = "hide";
const SHOW: &str = "show";
const QUIT: &str = "quit";

/// 트레이를 만들지 못해도 캐릭터를 오른쪽 클릭하면 같은 메뉴를 쓸 수 있다.
pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Desk Companion")
        .menu(&build(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                character::talk(tray.app_handle());
                refresh_tray(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// 체크 표시를 지금 상태에 맞춘다.
pub fn refresh_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY) else { return };
    if let Err(error) = build(app).and_then(|menu| tray.set_menu(Some(menu))) {
        tracing::warn!(%error, "트레이 메뉴를 바꾸지 못했습니다");
    }
}

/// 메뉴를 닫을 때까지 기다린다.
pub fn popup(window: &WebviewWindow) -> tauri::Result<()> {
    let menu = build(window.app_handle())?;
    #[cfg(windows)]
    let keyboard = companion_platform::KeyboardFocus::of(window.hwnd()?);
    #[cfg(windows)]
    window.run_on_main_thread(move || keyboard.release())?;
    let shown = window.popup_menu(&menu);
    #[cfg(windows)]
    window.run_on_main_thread(move || keyboard.restore())?;
    shown
}

fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let Settings {
        window, proactive, ..
    } = app.state::<Shared>().settings.get();
    let check = |id, text, checked| {
        CheckMenuItemBuilder::with_id(id, text)
            .checked(checked)
            .build(app)
    };
    let menu = MenuBuilder::new(app)
        .text(TALK, "말 걸기")
        .text(SETTINGS, "설정")
        .separator()
        .item(&check(ALWAYS_ON_TOP, "항상 위에 표시", window.always_on_top)?)
        .item(&check(PROACTIVE, "캐릭터가 먼저 말 걸기", proactive.enabled)?)
        .separator();
    let menu = if character::is_visible(app) {
        menu.text(HIDE, "숨기기")
    } else {
        menu.text(SHOW, "다시 보이기")
    };
    menu.text(QUIT, "종료").build()
}

pub fn on_event(app: &AppHandle, event: &MenuEvent) {
    match event.id().as_ref() {
        TALK => character::talk(app),
        SETTINGS => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = settings_window::open(&app, None).await {
                    character::report(&app, error.into());
                }
            });
        }
        ALWAYS_ON_TOP => toggle(
            app,
            |now| json!({ "window": { "alwaysOnTop": !now.window.always_on_top } }),
        ),
        PROACTIVE => toggle(
            app,
            |now| json!({ "proactive": { "enabled": !now.proactive.enabled } }),
        ),
        HIDE => character::hide(app),
        SHOW => character::show(app),
        QUIT => return app.exit(0),
        _ => return,
    }
    refresh_tray(app);
}

fn toggle(app: &AppHandle, patch: impl Fn(&Settings) -> Value) {
    let state = app.state::<Shared>();
    let patch = patch(&state.settings.get());
    if let Err(error) = crate::settings::change(app, &state, &patch) {
        tracing::warn!(%error, "메뉴에서 설정을 바꾸지 못했습니다");
        character::report(app, error.into());
    }
}
