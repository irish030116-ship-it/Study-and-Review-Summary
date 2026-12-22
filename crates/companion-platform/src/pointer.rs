//! 마우스 포인터.
//!
//! 캐릭터 창에서 투명한 곳은 마우스가 통과해야 한다. 통과하는 창에는 마우스 이벤트가 오지 않아서,
//! 포인터가 캐릭터 위로 돌아왔는지는 운영체제에 직접 물어보는 수밖에 없다.

/// 실제 픽셀 단위의 화면 좌표.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerState {
    pub x: i32,
    pub y: i32,
    /// 왼쪽이나 오른쪽 버튼을 누르고 있는지
    pub pressed: bool,
}

pub use platform::Pointer;

#[cfg(windows)]
mod platform {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VIRTUAL_KEY, VK_LBUTTON, VK_RBUTTON,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    use super::PointerState;

    pub struct Pointer;

    impl Pointer {
        pub fn open() -> Self {
            Self
        }

        /// 화면이 잠겨 있을 때처럼 알 수 없으면 `None`이다.
        pub fn state(&self) -> Option<PointerState> {
            let mut point = POINT::default();
            // SAFETY: 함수가 끝날 때까지 살아 있는 값을 넘긴다.
            unsafe { GetCursorPos(&raw mut point) }.ok()?;
            Some(PointerState {
                x: point.x,
                y: point.y,
                pressed: is_down(VK_LBUTTON) || is_down(VK_RBUTTON),
            })
        }
    }

    fn is_down(key: VIRTUAL_KEY) -> bool {
        // SAFETY: 상태를 읽기만 한다. 누르고 있으면 가장 높은 비트가 1이라 음수가 된다.
        unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
    }
}

/// 리눅스에서 개발하고 테스트할 때 쓰는 구현.
#[cfg(target_os = "linux")]
mod platform {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask, Window};
    use x11rb::rust_connection::RustConnection;

    use super::PointerState;

    pub struct Pointer(Option<(RustConnection, Window)>);

    impl Pointer {
        pub fn open() -> Self {
            let connected = x11rb::connect(None).ok().map(|(connection, screen)| {
                let root = connection.setup().roots[screen].root;
                (connection, root)
            });
            Self(connected)
        }

        pub fn state(&self) -> Option<PointerState> {
            let (connection, root) = self.0.as_ref()?;
            let pointer = connection.query_pointer(*root).ok()?.reply().ok()?;
            Some(PointerState {
                x: pointer.root_x.into(),
                y: pointer.root_y.into(),
                pressed: pointer.mask.intersects(KeyButMask::BUTTON1 | KeyButMask::BUTTON3),
            })
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::PointerState;

    pub struct Pointer;

    impl Pointer {
        pub fn open() -> Self {
            Self
        }

        pub fn state(&self) -> Option<PointerState> {
            None
        }
    }
}
