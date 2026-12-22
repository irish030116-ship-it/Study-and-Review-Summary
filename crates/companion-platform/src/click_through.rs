//! 창 전체를 마우스가 통과하게 한다(Windows 전용).
//!
//! Tauri에도 같은 기능이 있지만, 켜고 끌 때마다 창을 앞으로 부르는 `ShowWindow`를 함께 부른다.
//! 포인터가 캐릭터 위를 지나갈 때마다 바꾸므로, 글을 쓰던 창에서 포커스를 빼앗지 않게 창의
//! 속성만 바꾼다.

use std::ffi::c_void;
use std::io;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowLongW, SetWindowPos, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

/// 다른 앱의 창으로 클릭이 넘어가려면 두 속성이 모두 있어야 한다.
const PASSES: u32 = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;

/// 마우스가 통과하게 할 창. 스레드 사이에서 옮길 수 있도록 핸들을 숫자로 들고 있다.
#[derive(Debug, Clone, Copy)]
pub struct ClickThrough(isize);

impl ClickThrough {
    pub fn new(window: HWND) -> Self {
        Self(window.0 as isize)
    }

    /// 항상 위 표시를 바꾸면 Tauri가 속성을 새로 쓰면서 지우기 때문에, 기억해 두지 말고 창에 물어본다.
    pub fn is_enabled(self) -> bool {
        self.style() & PASSES == PASSES
    }

    /// 창을 만든 스레드에서 부른다.
    pub fn set(self, enabled: bool) -> io::Result<()> {
        let style = if enabled {
            self.style() | PASSES
        } else {
            self.style() & !PASSES
        };
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: 이 프로세스가 만든 창의 속성만 바꾼다. 창이 이미 없으면 오류를 돌려준다.
        unsafe {
            SetWindowLongW(self.handle(), GWL_EXSTYLE, style.cast_signed());
            SetWindowPos(self.handle(), None, 0, 0, 0, 0, keep | SWP_FRAMECHANGED)?;
        }
        Ok(())
    }

    fn style(self) -> u32 {
        // SAFETY: 값을 읽기만 한다. 창이 없으면 0이 온다.
        unsafe { GetWindowLongW(self.handle(), GWL_EXSTYLE) }.cast_unsigned()
    }

    fn handle(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetForegroundWindow, SetForegroundWindow, WINDOW_EX_STYLE,
        WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WindowFromPoint,
    };
    use windows::core::w;

    use super::*;

    fn open(style: WINDOW_EX_STYLE) -> HWND {
        // SAFETY: 운영체제에 들어 있는 창 종류를 쓰고, 포인터는 넘기지 않는다.
        unsafe {
            CreateWindowExW(
                style,
                w!("BUTTON"),
                w!("click-through test"),
                WS_POPUP | WS_VISIBLE,
                100,
                100,
                200,
                200,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    #[test]
    fn clicks_reach_the_window_behind_without_taking_focus() {
        let front = open(WS_EX_TOPMOST);
        let behind = open(WINDOW_EX_STYLE::default());
        // SAFETY: 이 테스트가 만든 창만 다룬다.
        unsafe {
            let under_pointer = || WindowFromPoint(POINT { x: 200, y: 200 });
            let _ = SetForegroundWindow(behind);
            let focused = GetForegroundWindow();
            assert_ne!(focused, front);
            assert_eq!(under_pointer(), front);

            let clicks = ClickThrough::new(front);
            assert!(!clicks.is_enabled());
            for _ in 0..3 {
                clicks.set(true).unwrap();
                assert!(clicks.is_enabled());
                assert_eq!(under_pointer(), behind);
                assert_eq!(GetForegroundWindow(), focused);

                clicks.set(false).unwrap();
                assert!(!clicks.is_enabled());
                assert_eq!(under_pointer(), front);
                assert_eq!(GetForegroundWindow(), focused);
            }

            DestroyWindow(front).unwrap();
            DestroyWindow(behind).unwrap();
            assert!(clicks.set(true).is_err());
        }
    }
}
