//! 운영체제의 기본 화면을 빌려 쓰는 기능.

use std::io;
use std::path::Path;
use std::process::Command;

/// 파일 탐색기로 폴더를 연다.
pub fn open_folder(path: &Path) -> io::Result<()> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    // 탐색기는 잘 열렸을 때도 0이 아닌 값으로 끝나므로 결과를 기다리지 않는다.
    Command::new(opener).arg(path).spawn().map(drop)
}

/// 창을 띄우지 못할 만큼 큰 문제가 생겼을 때 운영체제의 알림 창으로 알린다. 확인을 누를 때까지 기다린다.
pub fn show_error(title: &str, message: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        use windows::core::HSTRING;

        let (title, message) = (HSTRING::from(title), HSTRING::from(message));
        // SAFETY: 두 문자열은 함수가 끝날 때까지 살아 있다.
        unsafe { MessageBoxW(None, &message, &title, MB_OK | MB_ICONERROR) };
    }
    #[cfg(not(windows))]
    eprintln!("{title}: {message}");
}
