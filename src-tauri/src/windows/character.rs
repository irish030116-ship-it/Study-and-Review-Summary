//! 캐릭터 창. 위치와 크기를 맞추고, 투명한 곳은 마우스가 통과하게 한다.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use companion_core::error::ErrorPayload;
use companion_core::geometry::Rect;
use companion_core::ipc::CharacterRequest;
use companion_core::placement::{Anchor, Display, Grip, HitRegion, Insets, place, window_size};
use companion_core::settings::WindowSettings;
use companion_core::sync::lock;
use companion_platform::{Pointer, PointerState};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewWindow, WindowEvent,
};

use super::click_through::ClickThrough;
use super::{CHARACTER, warn_if_failed};
use crate::state::{AppState, Shared};

const INSETS_EVENT: &str = "insets";
const REQUEST_EVENT: &str = "character-request";
const PROBLEM_EVENT: &str = "problem";
/// 사용자가 캐릭터를 세워 둔 자리를 저장하는 이름
const ANCHOR_KEY: &str = "character_anchor";

/// 마지막으로 움직이고 이만큼 지나면 다 옮긴 것으로 본다.
const SETTLE_AFTER: Duration = Duration::from_millis(150);
/// 모니터를 꽂거나 빼거나 해상도를 바꿨는지 확인하는 간격
const CHECK_DISPLAYS_EVERY: Duration = Duration::from_secs(3);
/// 포인터를 확인하는 간격. 캐릭터 근처에 있을 때만 자주 본다.
const WATCH_CLOSELY: Duration = Duration::from_millis(30);
const WATCH_LOOSELY: Duration = Duration::from_millis(100);
const NEARBY_PIXELS: f64 = 250.0;
/// 끄는 동안 창을 포인터에 맞추는 간격. 144Hz 모니터가 화면을 한 번 그리는 7ms보다 짧다.
const FOLLOW_EVERY: Duration = Duration::from_millis(6);
/// 운영체제가 정한 자리에 창을 놓아 주지 않을 때 다시 시도하는 횟수
const MAX_CORRECTIONS: u8 = 3;

#[derive(Default)]
pub struct CharacterState(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// 사용자가 세워 둔 자리. 모니터가 줄어 잠시 다른 곳에 두더라도 바꾸지 않는다.
    anchor: Option<Anchor>,
    displays: Vec<Display>,
    window: Option<Rect>,
    insets: Insets,
    scale_factor: f64,
    regions: Vec<HitRegion>,
    moved_at: Option<Instant>,
    /// 사용자가 끌어서 옮겼는지. 앱이 옮긴 자리는 저장하지 않는다.
    dragged: bool,
    corrections: u8,
}

impl CharacterState {
    /// 창에서 화면 밖으로 나간 길이
    pub fn insets(&self) -> Insets {
        lock(&self.0).insets
    }

    /// 말풍선, 캐릭터, 입력칸처럼 눌러야 하는 곳
    pub fn set_regions(&self, regions: Vec<HitRegion>) {
        lock(&self.0).regions = regions;
    }

    fn is_over_region(&self, pointer: PointerState) -> bool {
        let inner = lock(&self.0);
        let Some(window) = inner.window else { return true };
        let x = f64::from(pointer.x - window.x) / inner.scale_factor;
        let y = f64::from(pointer.y - window.y) / inner.scale_factor;
        inner.regions.iter().any(|region| region.contains(x, y))
    }

    fn is_near(&self, pointer: PointerState) -> bool {
        lock(&self.0)
            .window
            .is_some_and(|window| window.distance_to(pointer.x, pointer.y) < NEARBY_PIXELS)
    }
}

pub fn create(app: &AppHandle, state: &Shared) -> tauri::Result<()> {
    let settings = state.settings.get().window;
    let (width, height) = window_size(settings.scale);
    let window = super::build(|| {
        super::window(app, CHARACTER, "index.html")
            .title("Desk Companion")
            .inner_size(width, height)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .always_on_top(settings.always_on_top)
            .skip_taskbar(true)
            // GTK는 크기 조절을 막아 둔 창의 크기를 코드로도 바꾸지 못한다.
            .resizable(cfg!(target_os = "linux"))
            .focused(false)
            // 자리를 잡은 다음에 보여 준다.
            .visible(false)
            .build()
    })?;

    lock(&state.character.0).anchor = saved_anchor(state);
    arrange(&window, state);
    window.show()?;

    let (handle, shared) = (app.clone(), state.clone());
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            lock(&shared.character.0).moved_at = Some(Instant::now());
        }
        // 창이 하나뿐인 앱처럼 Alt+F4로 끌 수 있게 한다.
        WindowEvent::CloseRequested { .. } => handle.exit(0),
        _ => {}
    });
    tauri::async_runtime::spawn(watch(window, state.clone()));
    Ok(())
}

/// 바뀐 설정을 창에 반영한다.
pub fn apply(app: &AppHandle, state: &AppState, settings: &WindowSettings) {
    let Some(window) = app.get_webview_window(CHARACTER) else {
        return;
    };
    warn_if_failed(window.set_always_on_top(settings.always_on_top));
    lock(&state.character.0).corrections = 0;
    arrange(&window, state);
}

/// 버튼을 뗄 때까지 창이 포인터를 따라가게 한다. 다 옮기면 [`watch`]가 자리를 저장한다.
///
/// 운영체제의 창 끌기를 빌리면, 놓는 순간 Windows가 창의 위쪽 끝을 화면 안으로 끌어내린다. 창의 위쪽은
/// 말풍선이 들어갈 빈 자리라서, 그러면 캐릭터를 화면 위쪽에 둘 수 없다.
pub fn start_dragging(window: WebviewWindow, state: Shared, grip: Grip) {
    let pointer = Pointer::open();
    if pointer.state().is_none() {
        // 포인터를 알 수 없는 운영체제에서는 맡기는 수밖에 없다.
        lock(&state.character.0).dragged = true;
        return warn_if_failed(window.start_dragging());
    }
    tauri::async_runtime::spawn_blocking(move || {
        warn_if_failed(follow(&pointer, &window, &state, grip));
    });
}

fn follow(pointer: &Pointer, window: &WebviewWindow, state: &AppState, grip: Grip) -> tauri::Result<()> {
    let mut scale_factor = window.scale_factor()?;
    // 창의 왼쪽 위에서 잡은 곳까지의 거리(실제 픽셀)
    let pixels = |length: f64| (length * scale_factor).round() as i32;
    let mut held = (pixels(grip.x), pixels(grip.y));
    while let Some(now) = pointer.state() {
        let corner = window.outer_position()?;
        let current = window.scale_factor()?;
        if current != scale_factor {
            // 배율이 다른 모니터로 넘어가면 운영체제가 창의 크기와 자리를 바꾼다. 거기서부터 다시 따라간다.
            scale_factor = current;
            held = (now.x - corner.x, now.y - corner.y);
        }
        let target = PhysicalPosition::new(now.x - held.0, now.y - held.1);
        if target != corner {
            lock(&state.character.0).dragged = true;
            window.set_position(target)?;
        }
        // 버튼을 뗀 자리까지 옮긴 다음에 끝낸다.
        if !now.pressed {
            break;
        }
        std::thread::sleep(FOLLOW_EVERY);
    }
    Ok(())
}

/// 숨겨 두었더라도 다시 보여 주고 앞으로 가져온다.
pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(CHARACTER) {
        warn_if_failed(window.show());
        warn_if_failed(window.set_focus());
    }
}

/// 바로 말을 걸 수 있게 한다.
pub fn talk(app: &AppHandle) {
    show(app);
    warn_if_failed(app.emit_to(CHARACTER, REQUEST_EVENT, CharacterRequest::Talk));
}

/// 메뉴에서 시킨 일을 하지 못한 이유를 말풍선으로 알린다.
pub fn report(app: &AppHandle, problem: ErrorPayload) {
    show(app);
    warn_if_failed(app.emit_to(CHARACTER, PROBLEM_EVENT, problem));
}

pub fn hide(app: &AppHandle) {
    warn_if_failed(app.emit_to(CHARACTER, REQUEST_EVENT, CharacterRequest::Quiet));
    if let Some(window) = app.get_webview_window(CHARACTER) {
        warn_if_failed(window.hide());
    }
}

pub fn is_visible(app: &AppHandle) -> bool {
    app.get_webview_window(CHARACTER)
        .is_some_and(|window| window.is_visible().unwrap_or(true))
}

/// 창이 놓인 모니터 전체.
pub fn monitor_area(window: &WebviewWindow) -> Option<Rect> {
    let current = window.current_monitor().ok().flatten();
    let monitor = current.or_else(|| window.primary_monitor().ok().flatten())?;
    Some(Rect {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width,
        height: monitor.size().height,
    })
}

/// 정해 둔 자리와 크기에 맞춘다. 이미 맞으면 건드리지 않는다.
fn arrange(window: &WebviewWindow, state: &AppState) {
    let scale = state.settings.get().window.scale;
    let displays = displays(window);
    let anchor = lock(&state.character.0).anchor;
    let Some(placement) = place(anchor, scale, &displays) else {
        return;
    };
    let target = placement.window;
    if current_rect(window) != Some(target) {
        // 배율이 다른 모니터로 옮겨도 크기가 맞도록 논리 픽셀로 정한다.
        let (width, height) = window_size(scale);
        warn_if_failed(window.set_size(LogicalSize::new(width, height)));
        warn_if_failed(window.set_position(PhysicalPosition::new(target.x, target.y)));
    }

    let mut inner = lock(&state.character.0);
    inner.scale_factor = placement.scale_factor;
    inner.displays = displays;
    inner.window = Some(target);
    if inner.insets != placement.insets {
        inner.insets = placement.insets;
        drop(inner);
        warn_if_failed(window.emit_to(CHARACTER, INSETS_EVENT, placement.insets));
    }
}

/// 앱이 켜져 있는 동안 포인터와 창의 위치를 지켜본다.
async fn watch(window: WebviewWindow, state: Shared) {
    let pointer = Pointer::open();
    let mut click_through = ClickThrough::new(&window);
    let mut displays_checked = Instant::now();
    loop {
        let now = pointer.state();
        // 끌거나 글자를 고르는 도중에는 아무것도 바꾸지 않는다.
        if !now.is_some_and(|pointer| pointer.pressed) {
            settle(&window, &state);
            let wanted = state.settings.get().window.click_through
                && now.is_some_and(|pointer| !state.character.is_over_region(pointer));
            click_through.set(&window, wanted);
        }
        if displays_checked.elapsed() > CHECK_DISPLAYS_EVERY {
            displays_checked = Instant::now();
            follow_displays(&window, &state);
        }
        let nearby = now.is_some_and(|pointer| state.character.is_near(pointer));
        tokio::time::sleep(if nearby { WATCH_CLOSELY } else { WATCH_LOOSELY }).await;
    }
}

/// 움직임이 멈췄으면 자리를 정리한다.
fn settle(window: &WebviewWindow, state: &AppState) {
    let dragged = {
        let mut inner = lock(&state.character.0);
        if !inner.moved_at.is_some_and(|moved| moved.elapsed() > SETTLE_AFTER) {
            return;
        }
        inner.moved_at = None;
        let dragged = std::mem::take(&mut inner.dragged);
        if dragged {
            inner.corrections = 0;
        } else if inner.corrections >= MAX_CORRECTIONS {
            return;
        } else {
            inner.corrections += 1;
        }
        dragged
    };
    if dragged && let Some(rect) = current_rect(window) {
        let scale = state.settings.get().window.scale;
        let dropped = place(Some(Anchor::of(rect)), scale, &displays(window));
        if let Some(anchor) = dropped.map(|placement| placement.anchor) {
            lock(&state.character.0).anchor = Some(anchor);
            save_anchor(state, anchor);
        }
    }
    arrange(window, state);
}

fn follow_displays(window: &WebviewWindow, state: &AppState) {
    let changed = displays(window) != lock(&state.character.0).displays;
    if changed {
        lock(&state.character.0).corrections = 0;
        arrange(window, state);
    }
}

fn current_rect(window: &WebviewWindow) -> Option<Rect> {
    let (position, size) = (window.outer_position().ok()?, window.inner_size().ok()?);
    Some(Rect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

/// 주 모니터가 맨 앞에 오는 모니터 목록.
fn displays(window: &WebviewWindow) -> Vec<Display> {
    let primary = window.primary_monitor().ok().flatten();
    let is_primary = |monitor: &Monitor| {
        primary
            .as_ref()
            .is_some_and(|primary| primary.position() == monitor.position())
    };
    let mut monitors = window.available_monitors().unwrap_or_default();
    monitors.sort_by_key(|monitor| !is_primary(monitor));
    monitors
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            Display {
                work_area: Rect {
                    x: area.position.x,
                    y: area.position.y,
                    width: area.size.width,
                    height: area.size.height,
                },
                scale_factor: monitor.scale_factor(),
            }
        })
        .collect()
}

fn saved_anchor(state: &AppState) -> Option<Anchor> {
    let saved = state.db.kv_get(ANCHOR_KEY).ok().flatten()?;
    serde_json::from_str(&saved).ok()
}

fn save_anchor(state: &AppState, anchor: Anchor) {
    let saved = serde_json::to_string(&anchor)
        .map_err(|error| error.to_string())
        .and_then(|json| {
            state
                .db
                .kv_set(ANCHOR_KEY, &json)
                .map_err(|error| error.to_string())
        });
    if let Err(error) = saved {
        tracing::warn!(error, "캐릭터의 자리를 저장하지 못했습니다");
    }
}
