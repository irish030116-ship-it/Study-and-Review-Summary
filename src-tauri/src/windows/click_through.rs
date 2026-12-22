//! 캐릭터 창을 마우스가 통과하게 하거나 되돌린다.

use tauri::WebviewWindow;

pub struct ClickThrough {
    #[cfg(windows)]
    window: Option<companion_platform::ClickThrough>,
    #[cfg(not(windows))]
    enabled: bool,
}

#[cfg(windows)]
impl ClickThrough {
    pub fn new(window: &WebviewWindow) -> Self {
        let window = window.hwnd().ok().map(companion_platform::ClickThrough::new);
        Self { window }
    }

    /// 이미 그런 상태면 아무것도 하지 않는다.
    pub fn set(&mut self, window: &WebviewWindow, enabled: bool) {
        let Some(target) = self.window.filter(|target| target.is_enabled() != enabled) else {
            return;
        };
        let changed = window.run_on_main_thread(move || {
            if let Err(error) = target.set(enabled) {
                tracing::warn!(%error, "마우스가 통과하는 설정을 바꾸지 못했습니다");
            }
        });
        super::warn_if_failed(changed);
    }
}

#[cfg(not(windows))]
impl ClickThrough {
    pub fn new(_: &WebviewWindow) -> Self {
        Self { enabled: false }
    }

    /// 이미 그런 상태면 아무것도 하지 않는다.
    pub fn set(&mut self, window: &WebviewWindow, enabled: bool) {
        if self.enabled != enabled && window.set_ignore_cursor_events(enabled).is_ok() {
            self.enabled = enabled;
        }
    }
}
