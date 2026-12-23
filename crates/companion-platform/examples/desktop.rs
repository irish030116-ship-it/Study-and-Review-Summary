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
    use std::time::Duration;

    use companion_core::geometry::Rect;
    use serde_json::json;
    use windows::Win32::Foundation::{COLORREF, CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        CDS_TYPE, ChangeDisplaySettingsW, CreateSolidBrush, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_PELSHEIGHT,
        DM_PELSWIDTH, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
        SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
        MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_DOWN,
        VK_ESCAPE, VK_HOME, VK_RETURN,
    };
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect,
        Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowW, GA_ROOT,
        GWL_EXSTYLE, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, GetMessageW,
        GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
        HWND_TOPMOST, IDI_APPLICATION, IsWindowVisible, LoadIconW, MSG, PostMessageW, RegisterClassW,
        SM_CXSCREEN, SM_CYSCREEN, SPI_SETLOGICALDPIOVERRIDE, SPIF_UPDATEINIFILE, SW_HIDE, SWP_NOACTIVATE,
        SWP_NOSIZE, SetCursorPos, SetWindowPos, ShowWindowAsync, SystemParametersInfoW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_CLOSE, WNDCLASSW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WindowFromPoint,
    };
    use windows::core::{BOOL, HSTRING, PWSTR, w};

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
            ("screen", _) => screen(),
            ("resolution", [width, height]) => resolution(width.parse()?, height.parse()?),
            ("rescale", [steps]) => rescale(steps.parse()?),
            ("window", _) => Ok(window(rest)),
            ("has-tray", _) => has_tray(),
            ("tray", _) => Ok(tray()),
            ("raise", [process]) => raise(process.parse()?),
            ("describe", _) => describe(),
            ("clear", _) => clear(),
            // SAFETY: 값을 읽기만 한다.
            ("front", _) => Ok(id(unsafe { GetForegroundWindow() })),
            ("open", [x, y, width, height]) => open(x.parse()?, y.parse()?, width.parse()?, height.parse()?),
            ("close", [window]) => close(window.parse()?),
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
    fn screen() -> Answer {
        let (mut dpi, mut same) = (0, 0);
        // SAFETY: 값을 읽기만 한다. 왼쪽 위가 0,0인 모니터가 주 모니터다.
        let (width, height) = unsafe {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut same)?;
            (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        };
        Ok(format!("{width} {height} {}", f64::from(dpi) / 96.0))
    }

    /// 주 모니터의 해상도를 바꾼다. 저장하지 않아서 다시 로그인하면 원래대로 돌아간다.
    fn resolution(width: u32, height: u32) -> Answer {
        let mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            dmFields: DM_PELSWIDTH | DM_PELSHEIGHT,
            dmPelsWidth: width,
            dmPelsHeight: height,
            ..Default::default()
        };
        // SAFETY: `mode`는 호출이 끝날 때까지 살아 있고, 크기를 함께 적었다.
        let result = unsafe { ChangeDisplaySettingsW(Some(&raw const mode), CDS_TYPE(0)) };
        if result != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("해상도를 바꾸지 못했다: {}", result.0).into());
        }
        screen()
    }

    /// 주 모니터의 배율을 권장 배율보다 몇 단계 높인다. 권장 배율이 100%일 때 2단계면 150%다.
    ///
    /// 공식 문서에 쓰지 말라고 적힌 값이지만, 다시 로그인하지 않고 바꾸는 다른 방법이 없다. 테스트에서만 쓴다.
    fn rescale(steps: u32) -> Answer {
        // SAFETY: 이 값은 숫자 하나만 받는다.
        unsafe { SystemParametersInfoW(SPI_SETLOGICALDPIOVERRIDE, steps, None, SPIF_UPDATEINIFILE)? };
        screen()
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
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            format!(
                "{} {} {} {width} {height} {}",
                id(window),
                area.left,
                area.top,
                is_on_top(window)
            )
        }
    }

    /// 트레이 아이콘이 나오는 Windows인지. 시험 삼아 아이콘을 하나 넣고 자리가 생기는지 본다.
    ///
    /// 처음 켰을 때의 설정을 마치지 않은 Windows에서는 작업 표시줄이 비어 있어서 어떤 아이콘도 나오지 않는다.
    fn has_tray() -> Answer {
        // SAFETY: 보이지 않는 창에 아이콘을 붙였다가 둘 다 지운다. 구조체는 호출이 끝날 때까지 살아 있다.
        unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None::<*const c_void>,
            )?;
            let icon = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: 1,
                uFlags: NIF_ICON,
                hIcon: LoadIconW(None, IDI_APPLICATION)?,
                ..Default::default()
            };
            let mut found = Shell_NotifyIconW(NIM_ADD, &raw const icon).as_bool();
            if found {
                found = (0..20).any(|_| {
                    std::thread::sleep(Duration::from_millis(100));
                    icon_area(window, 1).is_some()
                });
                let _ = Shell_NotifyIconW(NIM_DELETE, &raw const icon);
            }
            DestroyWindow(window)?;
            Ok(found.to_string())
        }
    }

    /// 앱의 트레이 아이콘 가운데. 숨은 아이콘이면 펼치는 단추의 자리다. 아이콘이 없으면 빈 줄이다.
    fn tray() -> String {
        // SAFETY: 값을 읽기만 한다.
        let Ok(window) = (unsafe { FindWindowW(w!("tray_icon_app"), None) }) else {
            return String::new();
        };
        // `tray-icon`은 아이콘마다 이 종류의 안 보이는 창을 만든다. 번호는 1부터 매기지만 건너뛰는 것도 있다.
        let area = (1..10).find_map(|id| icon_area(window, id));
        area.map(center).unwrap_or_default()
    }

    fn icon_area(window: HWND, id: u32) -> Option<RECT> {
        let icon = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: window,
            uID: id,
            ..Default::default()
        };
        // SAFETY: `icon`은 호출이 끝날 때까지 살아 있고, 크기를 함께 적었다.
        unsafe { Shell_NotifyIconGetRect(&raw const icon) }.ok()
    }

    fn center(area: RECT) -> String {
        let (x, y) = (
            i32::midpoint(area.left, area.right),
            i32::midpoint(area.top, area.bottom),
        );
        format!("{x} {y}")
    }

    /// 프로그램의 창을 화면 왼쪽 위에, 다른 창보다 앞에 두고 제목 표시줄의 자리를 알려 준다. 아직 창이 없으면
    /// 빈 줄이다.
    ///
    /// 맨 앞에 있지 않은 프로그램은 다른 창을 활성화하지 못해서, 보이게만 하고 누르는 것은 마우스로 한다.
    fn raise(process: u32) -> Answer {
        let Some(window) = visible()?.into_iter().find(|it| process_of(*it) == process) else {
            return Ok(String::new());
        };
        // SAFETY: 창의 자리와 순서만 바꾼다.
        unsafe {
            SetWindowPos(
                window,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            )?
        };
        let mut title_bar = area_of(window);
        title_bar.bottom = title_bar.top + 30;
        Ok(center(title_bar))
    }

    fn process_of(window: HWND) -> u32 {
        let mut process = 0;
        // SAFETY: 값을 읽기만 한다. 창이 그사이 닫혔으면 0으로 남는다.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        process
    }

    fn is_on_top(window: HWND) -> bool {
        // SAFETY: 값을 읽기만 한다.
        let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) };
        style.cast_unsigned() & WS_EX_TOPMOST.0 != 0
    }

    /// 지금 화면이 어떤지 사람이 읽을 문장들로 알려 준다(JSON 배열). 테스트가 실패한 까닭을 찾을 때 쓴다.
    fn describe() -> Answer {
        let mut pointer = POINT::default();
        // SAFETY: 값을 읽기만 한다.
        let (under, front) = unsafe {
            GetCursorPos(&raw mut pointer)?;
            (
                GetAncestor(WindowFromPoint(pointer), GA_ROOT),
                GetForegroundWindow(),
            )
        };
        let mut lines = vec![
            format!("포인터 {},{} 아래: {}", pointer.x, pointer.y, about(under)),
            format!("맨 앞: {}", about(front)),
        ];
        lines.extend(
            visible()?
                .into_iter()
                .take(12)
                .map(|window| format!("창: {}", about(window))),
        );
        Ok(json!(lines).to_string())
    }

    /// 항상 위에 있으면서 화면 전체를 덮은 창을 치우고, 어떻게 했는지 알려 준다(JSON 배열).
    ///
    /// CI의 Windows 11에는 처음 켰을 때의 설정 화면이 이렇게 떠 있어서 클릭이 모두 그리로 간다.
    fn clear() -> Answer {
        // Windows 앱(UWP)의 창은 `EnumWindows`로 찾을 수 없어서, 화면 가운데에 무엇이 있는지 본다.
        let covering = || {
            // SAFETY: 값을 읽기만 한다.
            let (width, height, window) = unsafe {
                let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                let (x, y) = (width / 2, height / 2);
                (
                    width,
                    height,
                    GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT),
                )
            };
            let area = area_of(window);
            let covers = area.left <= 0 && area.top <= 0 && area.right >= width && area.bottom >= height;
            (covers && is_on_top(window)).then_some(window)
        };
        let mut done = Vec::new();
        // 하나를 치우면 그 아래에 또 있을 수 있다.
        for _ in 0..5 {
            let Some(window) = covering() else { break };
            done.push(format!("숨김: {}", about(window)));
            // SAFETY: 창을 보이지 않게만 한다. 그사이 닫혔으면 아무 일도 없다.
            let _ = unsafe { ShowWindowAsync(window, SW_HIDE) };
            std::thread::sleep(Duration::from_secs(1));
        }
        Ok(json!(done).to_string())
    }

    /// 화면에 실제로 보이는 창. 위에 있는 것부터 나온다.
    fn visible() -> Result<Vec<HWND>, Box<dyn Error>> {
        let mut windows: Vec<HWND> = Vec::new();
        // SAFETY: `windows`는 창을 다 셀 때까지 살아 있다.
        unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize))? };
        Ok(windows)
    }

    fn area_of(window: HWND) -> RECT {
        let mut area = RECT::default();
        // SAFETY: 값을 읽기만 한다. 창이 그사이 닫혔으면 빈 사각형으로 남는다.
        let _ = unsafe { GetWindowRect(window, &raw mut area) };
        area
    }

    extern "system" fn collect(window: HWND, windows: LPARAM) -> BOOL {
        let area = area_of(window);
        let mut cloaked = 0_u32;
        // SAFETY: `visible`이 넘긴 목록이고, 창을 세는 동안에는 이 함수만 쓴다. 나머지는 값을 읽기만 한다.
        unsafe {
            let _ = DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            if IsWindowVisible(window).as_bool() && cloaked == 0 && area.right > area.left {
                (*(windows.0 as *mut Vec<HWND>)).push(window);
            }
        }
        true.into()
    }

    /// 창의 제목, 종류, 프로그램, 자리와 크기.
    fn about(window: HWND) -> String {
        let (mut title, mut class, mut program) = ([0; 64], [0; 64], [0; 260]);
        let mut length = program.len() as u32;
        let area = area_of(window);
        // SAFETY: 값을 읽기만 한다. 연 핸들은 바로 닫는다. 읽지 못한 값은 빈 채로 둔다.
        let (title_length, class_length) = unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_of(window));
            if let Ok(handle) = process {
                let path = PWSTR(program.as_mut_ptr());
                let _ = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, path, &raw mut length);
                let _ = CloseHandle(handle);
            }
            (
                GetWindowTextW(window, &mut title),
                GetClassNameW(window, &mut class),
            )
        };
        let text = |buffer: &[u16], length: i32| String::from_utf16_lossy(&buffer[..length as usize]);
        let path = String::from_utf16_lossy(&program);
        format!(
            "\"{}\" [{}] {} {},{} {}x{}{}",
            text(&title, title_length),
            text(&class, class_length),
            path.trim_end_matches('\0')
                .rsplit('\\')
                .next()
                .unwrap_or_default(),
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            if is_on_top(window) { " 항상 위" } else { "" },
        )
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

    fn close(window: isize) -> Answer {
        // SAFETY: 닫아 달라고 부탁만 한다. 그사이 닫혔으면 오류가 난다.
        unsafe { PostMessageW(Some(HWND(window as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0))? };
        Ok(String::new())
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
