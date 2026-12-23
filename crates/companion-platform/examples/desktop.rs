//! E2E에서 사람 대신 마우스와 키보드를 움직이고 화면을 읽는 도구(Windows 전용).
//!
//! 표준 입력으로 명령을 한 줄 받을 때마다 결과를 한 줄로 돌려준다. `e2e/desktop/windows.mjs`가 쓴다.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    desktop::serve()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows에서만 쓸 수 있습니다.");
}

#[cfg(windows)]
mod desktop {
    use std::error::Error;
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{BufWriter, Write, stdin, stdout};
    use std::sync::mpsc;

    use companion_core::geometry::Rect;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::CreateSolidBrush;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
        MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_DOWN,
        VK_ESCAPE, VK_HOME, VK_RETURN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GWL_EXSTYLE, GetForegroundWindow,
        GetMessageW, GetSystemMetrics, GetWindowLongW, GetWindowRect, IsWindowVisible, MSG, RegisterClassW,
        SM_CXSCREEN, SM_CYSCREEN, SetCursorPos, WINDOW_EX_STYLE, WNDCLASSW, WS_EX_TOPMOST, WS_POPUP,
        WS_VISIBLE,
    };
    use windows::core::{HSTRING, w};

    type Answer = Result<String, Box<dyn Error>>;

    pub fn serve() -> Result<(), Box<dyn Error>> {
        // 화면 배율과 상관없이 실제 픽셀로 주고받는다.
        // SAFETY: 창을 만들거나 좌표를 읽기 전에 한 번만 부른다.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
        for line in stdin().lines() {
            let answer = answer(&line?)?;
            let mut stdout = stdout().lock();
            writeln!(stdout, "{answer}")?;
            stdout.flush()?;
        }
        Ok(())
    }

    fn answer(line: &str) -> Answer {
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let words: Vec<&str> = rest.split(' ').collect();
        match (command, words.as_slice()) {
            ("screen", _) => Ok(screen()),
            ("window", _) => Ok(window(rest)),
            // SAFETY: 값을 읽기만 한다.
            ("front", _) => Ok(id(unsafe { GetForegroundWindow() })),
            ("open", [x, y, width, height]) => open(x.parse()?, y.parse()?, width.parse()?, height.parse()?),
            ("point", [x, y]) => {
                // SAFETY: 포인터를 옮기기만 한다.
                unsafe { SetCursorPos(x.parse()?, y.parse()?)? };
                Ok(String::new())
            }
            ("button", ["left", "down"]) => mouse(MOUSEEVENTF_LEFTDOWN, 0),
            ("button", ["left", "up"]) => mouse(MOUSEEVENTF_LEFTUP, 0),
            ("button", ["right", "down"]) => mouse(MOUSEEVENTF_RIGHTDOWN, 0),
            ("button", ["right", "up"]) => mouse(MOUSEEVENTF_RIGHTUP, 0),
            ("wheel", [clicks]) => mouse(MOUSEEVENTF_WHEEL, clicks.parse::<i32>()? * 120),
            ("key", [name, "down"]) => key(name, KEYBD_EVENT_FLAGS(0)),
            ("key", [name, "up"]) => key(name, KEYEVENTF_KEYUP),
            ("save", [x, y, width, height, path @ ..]) => {
                let area = Rect {
                    x: x.parse()?,
                    y: y.parse()?,
                    width: width.parse()?,
                    height: height.parse()?,
                };
                save(area, &path.join(" "))
            }
            _ => Err(format!("모르는 명령: {line}").into()),
        }
    }

    /// 주 모니터의 가로, 세로, 배율.
    fn screen() -> String {
        // SAFETY: 값을 읽기만 한다.
        let (width, height, dpi) = unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
                GetDpiForSystem(),
            )
        };
        format!("{width} {height} {}", f64::from(dpi) / 96.0)
    }

    /// 보이는 창의 번호, 자리, 크기, 항상 위인지. 없으면 빈 줄이다.
    fn window(title: &str) -> String {
        let mut area = RECT::default();
        // SAFETY: 값을 읽기만 한다. 그사이 창이 닫히면 오류가 온다.
        unsafe {
            let Ok(window) = FindWindowW(None, &HSTRING::from(title)) else {
                return String::new();
            };
            if !IsWindowVisible(window).as_bool() || GetWindowRect(window, &raw mut area).is_err() {
                return String::new();
            }
            let on_top = GetWindowLongW(window, GWL_EXSTYLE).cast_unsigned() & WS_EX_TOPMOST.0 != 0;
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            format!(
                "{} {} {} {width} {height} {on_top}",
                id(window),
                area.left,
                area.top
            )
        }
    }

    fn id(window: HWND) -> String {
        (window.0 as isize).to_string()
    }

    /// 한 가지 색으로 칠한 창을 띄운다. 이 도구가 끝나면 함께 닫힌다.
    fn open(x: i32, y: i32, width: i32, height: i32) -> Answer {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY: 창을 만든 스레드가 메시지도 처리한다. 창 종류와 붓은 프로그램이 끝날 때까지 쓴다.
            unsafe {
                let instance = GetModuleHandleW(None).ok().map(Into::into);
                RegisterClassW(&raw const *Box::leak(Box::new(WNDCLASSW {
                    lpfnWndProc: Some(procedure),
                    hInstance: instance.unwrap_or_default(),
                    hbrBackground: CreateSolidBrush(COLORREF(BACKGROUND)),
                    lpszClassName: w!("behind"),
                    ..Default::default()
                })));
                let window = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("behind"),
                    w!("behind"),
                    WS_POPUP | WS_VISIBLE,
                    x,
                    y,
                    width,
                    height,
                    None,
                    None,
                    instance,
                    None::<*const c_void>,
                );
                let _ = sender.send(window.map(id));
                let mut message = MSG::default();
                while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
                    DispatchMessageW(&raw const message);
                }
            }
        });
        Ok(receiver.recv()??)
    }

    /// `0x00BBGGRR`
    const BACKGROUND: u32 = 0x0050_A014;

    extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
        // SAFETY: 운영체제가 준 값을 그대로 넘긴다.
        unsafe { DefWindowProcW(window, message, first, second) }
    }

    fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> Answer {
        send(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    mouseData: data.cast_unsigned(),
                    ..Default::default()
                },
            },
        })
    }

    fn key(name: &str, flags: KEYBD_EVENT_FLAGS) -> Answer {
        let key: VIRTUAL_KEY = match name {
            "Control" => VK_CONTROL,
            "Escape" => VK_ESCAPE,
            "Home" => VK_HOME,
            "Down" => VK_DOWN,
            "Return" => VK_RETURN,
            _ => return Err(format!("모르는 키: {name}").into()),
        };
        send(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        })
    }

    fn send(input: INPUT) -> Answer {
        // SAFETY: 입력 하나의 크기를 함께 넘긴다.
        let sent = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
        if sent == 1 {
            Ok(String::new())
        } else {
            Err("입력을 보내지 못했다. 관리자 권한 창이 앞에 있으면 막힌다.".into())
        }
    }

    /// 보이는 화면을 PPM 파일로 저장한다.
    fn save(area: Rect, path: &str) -> Answer {
        let shot = companion_platform::screen_grabber().grab(area)?;
        let mut file = BufWriter::new(File::create(path)?);
        write!(file, "P6\n{} {}\n255\n", shot.width, shot.height)?;
        file.write_all(&shot.rgb)?;
        file.flush()?;
        Ok(String::new())
    }
}
