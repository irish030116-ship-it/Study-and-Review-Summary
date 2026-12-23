use companion_core::activity::ActivitySensor;

/// 지금 앞에 있는 앱을 알려 주는 운영체제 기능.
pub fn activity_sensor() -> Box<dyn ActivitySensor> {
    #[cfg(windows)]
    return Box::new(windows::WindowsActivity::default());
    #[cfg(target_os = "linux")]
    return Box::new(x11::X11Activity);
    #[cfg(not(any(windows, target_os = "linux")))]
    Box::new(unsupported::Unsupported)
}

#[cfg(windows)]
mod windows {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::path::Path;
    use std::sync::Mutex;
    use std::time::Duration;

    use companion_core::activity::{ActivitySample, ActivitySensor, App, Foreground};
    use companion_core::error::Result;
    use companion_core::sync::lock;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsZoomed, WS_CAPTION,
    };
    use windows::core::{BOOL, HSTRING, PWSTR};

    /// 스토어 앱의 창을 대신 띄워 주는 프로그램. 진짜 앱은 이 창 안에 있다.
    const STORE_APP_FRAME: &str = "applicationframehost.exe";
    const EXPLORER: &str = "explorer.exe";
    /// 파일 탐색기 창. 같은 프로그램이 바탕 화면과 작업 표시줄도 띄운다.
    const EXPLORER_WINDOW: &str = "CabinetWClass";
    /// 시작 메뉴, 검색, 잠금 화면처럼 앱이라고 보기 어려운 것
    const SHELL_PARTS: [&str; 6] = [
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "shellexperiencehost.exe",
        "shellhost.exe",
        "lockapp.exe",
        "logonui.exe",
    ];

    /// 앞에 있는 창이 어느 실행 파일의 것인지만 본다. 창 제목은 읽지 않는다.
    #[derive(Default)]
    pub struct WindowsActivity {
        /// 실행 파일에서 읽은 이름. 매번 디스크를 읽지 않게 기억해 둔다.
        names: Mutex<HashMap<String, String>>,
    }

    impl ActivitySensor for WindowsActivity {
        fn sample(&self) -> Result<ActivitySample> {
            // SAFETY: 인자가 없다. 앞에 있는 창이 없으면 빈 핸들을 돌려준다.
            let window = unsafe { GetForegroundWindow() };
            let foreground = self.app_of(window);
            let in_full_screen = matches!(foreground, Foreground::App(_)) && fills_monitor(window);
            Ok(ActivitySample {
                foreground,
                idle: idle_time(),
                do_not_disturb: in_full_screen || is_presenting_or_playing(),
            })
        }
    }

    impl WindowsActivity {
        fn app_of(&self, window: HWND) -> Foreground {
            if window.is_invalid() {
                return Foreground::Nothing;
            }
            let process = process_of(window);
            if process == std::process::id() {
                return Foreground::Companion;
            }
            let Some(mut path) = executable_of(process) else {
                return Foreground::Nothing;
            };
            if file_name(&path) == STORE_APP_FRAME
                && let Some(inner) = store_app_in(window, process).and_then(executable_of)
            {
                path = inner;
            }
            let id = file_name(&path);
            let is_desktop = id == EXPLORER && class_name(window) != EXPLORER_WINDOW;
            if is_desktop || SHELL_PARTS.contains(&id.as_str()) {
                return Foreground::Nothing;
            }
            let name = lock(&self.names)
                .entry(path)
                .or_insert_with_key(|path| description_of(path).unwrap_or_else(|| file_stem(path)))
                .clone();
            Foreground::App(App::new(&id, &name))
        }
    }

    fn file_name(path: &str) -> String {
        let name = Path::new(path).file_name().unwrap_or_default();
        name.to_string_lossy().to_lowercase()
    }

    fn file_stem(path: &str) -> String {
        let stem = Path::new(path).file_stem().unwrap_or_default();
        stem.to_string_lossy().into_owned()
    }

    fn process_of(window: HWND) -> u32 {
        let mut process = 0;
        // SAFETY: `process`는 호출이 끝날 때까지 살아 있다. 창이 그사이 닫혔으면 0으로 남는다.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        process
    }

    fn class_name(window: HWND) -> String {
        let mut buffer = [0; 64];
        // SAFETY: 버퍼의 길이는 슬라이스로 함께 전달된다.
        let length = unsafe { GetClassNameW(window, &mut buffer) };
        String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
    }

    /// 실행 파일의 경로. 관리자 권한으로 실행한 앱도 이 정도 정보는 읽을 수 있다.
    fn executable_of(process: u32) -> Option<String> {
        let mut buffer = [0; 1024];
        let mut length = u32::try_from(buffer.len()).ok()?;
        // SAFETY: 연 핸들은 바로 아래에서 닫는다. `length`는 버퍼의 크기이고, 끝나면 적힌 글자 수가 된다.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
            let result = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &raw mut length,
            );
            let _ = CloseHandle(handle);
            result.ok()?;
        }
        Some(String::from_utf16_lossy(buffer.get(..length as usize)?))
    }

    /// 스토어 앱 틀 안에 들어 있는 다른 프로세스의 창을 찾는다.
    fn store_app_in(frame: HWND, frame_process: u32) -> Option<u32> {
        struct Search {
            frame_process: u32,
            found: Option<u32>,
        }
        unsafe extern "system" fn visit(child: HWND, search: LPARAM) -> BOOL {
            // SAFETY: 아래에서 넘긴 `Search`의 주소이고, 열거가 끝날 때까지 살아 있다.
            let search = unsafe { &mut *(search.0 as *mut Search) };
            let process = process_of(child);
            if process == 0 || process == search.frame_process {
                return true.into();
            }
            search.found = Some(process);
            false.into()
        }
        let mut search = Search {
            frame_process,
            found: None,
        };
        // SAFETY: `visit`은 이 호출이 끝나기 전에만 불린다. 돌려주는 값은 열거를 끝까지 했는지일 뿐이라 무시한다.
        unsafe {
            let _ = EnumChildWindows(Some(frame), Some(visit), LPARAM(&raw mut search as isize));
        }
        search.found
    }

    /// 실행 파일에 적힌 설명. 작업 관리자에 나오는 이름과 같다.
    fn description_of(path: &str) -> Option<String> {
        let path = HSTRING::from(path);
        // SAFETY: 버퍼는 Windows가 알려 준 크기만큼 잡는다.
        let data = unsafe {
            let size = GetFileVersionInfoSizeW(&path, None);
            if size == 0 {
                return None;
            }
            let mut data = vec![0_u8; size as usize];
            GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
            data
        };
        // 언어와 문자 집합의 짝. 보통 하나만 들어 있다.
        let translation = query(&data, "\\VarFileInfo\\Translation", 1)?;
        let [language, codepage] = translation.get(..2)? else {
            return None;
        };
        let key = format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription");
        let text = String::from_utf16_lossy(&query(&data, &key, 2)?);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// 버전 정보에서 값을 하나 읽는다. 길이의 단위가 글자면 `unit`은 2, 바이트면 1이다.
    fn query(data: &[u8], key: &str, unit: usize) -> Option<Vec<u16>> {
        let mut value: *mut c_void = std::ptr::null_mut();
        let mut length = 0;
        // SAFETY: `data`는 `GetFileVersionInfoW`가 채운 값이고, 돌려받는 주소는 그 안을 가리킨다.
        unsafe {
            VerQueryValueW(
                data.as_ptr().cast(),
                &HSTRING::from(key),
                &raw mut value,
                &raw mut length,
            )
            .as_bool()
            .then_some(())?;
        }
        let start = (value as usize).checked_sub(data.as_ptr() as usize)?;
        let (units, _) = data.get(start..start + length as usize * unit)?.as_chunks();
        Some(units.iter().map(|unit| u16::from_le_bytes(*unit)).collect())
    }

    fn idle_time() -> Duration {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: 크기를 적은 구조체를 넘긴다.
        let known = unsafe { GetLastInputInfo(&raw mut info) }.as_bool();
        if !known {
            return Duration::ZERO;
        }
        // 두 값 모두 49.7일마다 0으로 돌아가는 같은 시계다.
        // SAFETY: 인자가 없다.
        let now = unsafe { GetTickCount() };
        Duration::from_millis(now.wrapping_sub(info.dwTime).into())
    }

    /// 창이 작업 표시줄까지 모니터를 모두 덮는지.
    ///
    /// 화면을 가득 채운 창이 앞에 있어도 Windows의 알림 상태에는 나오지 않을 때가 있어서 크기로도 확인한다.
    fn fills_monitor(window: HWND) -> bool {
        let mut area = RECT::default();
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: 값을 읽기만 한다. 그사이 창이 닫혔으면 실패한다.
        unsafe {
            // 작업 표시줄을 자동으로 숨기면 최대화한 창도 모니터를 다 덮는다. 제목 표시줄이 있으면 전체 화면이 아니다.
            let has_title = GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
            if has_title && IsZoomed(window).as_bool() {
                return false;
            }
            let nearest = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            GetWindowRect(window, &raw mut area).is_ok()
                && GetMonitorInfoW(nearest, &raw mut monitor).as_bool()
                && covers(area, monitor.rcMonitor)
        }
    }

    fn covers(window: RECT, monitor: RECT) -> bool {
        window.left <= monitor.left
            && window.top <= monitor.top
            && window.right >= monitor.right
            && window.bottom >= monitor.bottom
    }

    /// Windows가 알림을 띄우지 않는 때. 전체 화면 앱, 게임, 발표, 화면 잠금이 해당한다.
    fn is_presenting_or_playing() -> bool {
        // SAFETY: 인자가 없다.
        unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| {
            [
                QUNS_NOT_PRESENT,
                QUNS_BUSY,
                QUNS_RUNNING_D3D_FULL_SCREEN,
                QUNS_PRESENTATION_MODE,
            ]
            .contains(&state)
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reads_the_name_written_in_an_executable() {
            let windir = std::env::var("WINDIR").unwrap();
            assert!(description_of(&format!("{windir}\\System32\\kernel32.dll")).is_some());
            assert_eq!(description_of("C:\\없는 파일.exe"), None);
        }

        #[test]
        fn finds_its_own_executable() {
            let path = executable_of(std::process::id()).unwrap();
            let expected = std::env::current_exe().unwrap();
            assert_eq!(file_name(&path), file_name(&expected.to_string_lossy()));
            assert_eq!(executable_of(u32::MAX), None);
        }

        #[test]
        fn a_full_screen_window_covers_the_taskbar_too() {
            let area = |left, top, right, bottom| RECT {
                left,
                top,
                right,
                bottom,
            };
            let monitor = area(-1920, 0, 0, 1080);
            assert!(covers(monitor, monitor));
            assert!(covers(area(-1928, -8, 8, 1088), monitor));
            // 최대화한 창은 테두리만큼 밖으로 나가지만 작업 표시줄은 덮지 않는다.
            assert!(!covers(area(-1928, -8, 8, 1040), monitor));
            // 옆 모니터를 채운 창
            assert!(!covers(area(0, 0, 1920, 1080), monitor));
        }

        #[test]
        fn sampling_never_fails() {
            let sensor = WindowsActivity::default();
            for _ in 0..3 {
                sensor.sample().unwrap();
            }
        }
    }
}

/// 리눅스에서 개발하고 테스트할 때 쓰는 구현.
#[cfg(target_os = "linux")]
mod x11 {
    use std::error::Error;
    use std::time::Duration;

    use companion_core::activity::{ActivitySample, ActivitySensor, App, Foreground};
    use companion_core::error::{AppError, ErrorCode, Result};
    use x11rb::connection::Connection;
    use x11rb::protocol::screensaver::ConnectionExt as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};
    use x11rb::rust_connection::RustConnection;

    pub struct X11Activity;

    impl ActivitySensor for X11Activity {
        fn sample(&self) -> Result<ActivitySample> {
            look().map_err(|error| AppError::new(ErrorCode::ActivityUnavailable, error.to_string()))
        }
    }

    fn look() -> std::result::Result<ActivitySample, Box<dyn Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        let idle = connection
            .screensaver_query_info(root)?
            .reply()?
            .ms_since_user_input;
        Ok(ActivitySample {
            // 확인하는 사이에 창이 닫히면 오류가 난다. 그때는 앞에 있는 앱이 없는 것으로 본다.
            foreground: foreground(&connection, root).unwrap_or(Foreground::Nothing),
            idle: Duration::from_millis(idle.into()),
            do_not_disturb: false,
        })
    }

    fn foreground(
        connection: &RustConnection,
        root: Window,
    ) -> std::result::Result<Foreground, Box<dyn Error>> {
        let window = number(connection, root, b"_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)?;
        let Some(window) = window.filter(|&window| window != 0) else {
            return Ok(Foreground::Nothing);
        };
        if number(connection, window, b"_NET_WM_PID", AtomEnum::CARDINAL)? == Some(std::process::id()) {
            return Ok(Foreground::Companion);
        }
        // "xterm\0XTerm\0"처럼 두 이름이 이어져 있다. 뒤쪽이 프로그램 이름이다.
        let class = connection
            .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64)?
            .reply()?;
        let class = String::from_utf8_lossy(&class.value).into_owned();
        let name = class.split('\0').rfind(|part| !part.is_empty());
        Ok(name.map_or(Foreground::Nothing, |name| Foreground::App(App::new(name, name))))
    }

    fn number(
        connection: &RustConnection,
        window: Window,
        name: &[u8],
        kind: AtomEnum,
    ) -> std::result::Result<Option<u32>, Box<dyn Error>> {
        let atom = connection.intern_atom(false, name)?.reply()?.atom;
        let property = connection
            .get_property(false, window, atom, kind, 0, 1)?
            .reply()?;
        Ok(property.value32().and_then(|mut values| values.next()))
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod unsupported {
    use companion_core::activity::{ActivitySample, ActivitySensor};
    use companion_core::error::{ErrorCode, Result};

    pub struct Unsupported;

    impl ActivitySensor for Unsupported {
        fn sample(&self) -> Result<ActivitySample> {
            Err(ErrorCode::ActivityUnavailable.into())
        }
    }
}
