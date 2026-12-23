//! 메뉴가 떠 있는 동안 키보드를 메뉴에 넘긴다(Windows 전용).
//!
//! 웹뷰는 다른 프로세스의 창이라서, 웹뷰에 포커스가 있으면 메뉴를 띄워도 방향키와 Enter가 웹뷰로 간다.

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// 포커스를 되돌려 받을 창. 스레드 사이에서 옮길 수 있도록 핸들을 숫자로 들고 있다.
#[derive(Debug, Clone, Copy)]
pub struct KeyboardFocus(isize);

impl KeyboardFocus {
    pub fn of(window: HWND) -> Self {
        Self(window.0 as isize)
    }

    /// 웹뷰에서 포커스를 뗀다. 창을 만든 스레드에서 부른다.
    pub fn release(self) {
        // SAFETY: 이 스레드에 딸린 포커스만 바꾼다. 원래 없었으면 오류가 오지만 바라던 상태다.
        let _ = unsafe { SetFocus(None) };
    }

    /// 창에 포커스를 돌려준다. 그러면 웹뷰가 이어받는다. 창을 만든 스레드에서 부른다.
    ///
    /// 메뉴에서 연 창처럼 그사이 다른 창이 앞으로 나왔으면 그대로 둔다.
    pub fn restore(self) {
        let window = HWND(self.0 as *mut c_void);
        // SAFETY: 이 프로세스가 만든 창이다. 창이 이미 없으면 맨 앞에 있을 수 없다.
        unsafe {
            if GetForegroundWindow() == window {
                let _ = SetFocus(Some(window));
            }
        }
    }
}
