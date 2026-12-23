use companion_core::screen::ScreenGrabber;

/// 화면을 가져오는 운영체제 기능. 사용자가 켰는지와 보낼지는 `companion-core`가 확인한다.
pub fn screen_grabber() -> Box<dyn ScreenGrabber> {
    #[cfg(windows)]
    return Box::new(windows::Gdi);
    #[cfg(target_os = "linux")]
    return Box::new(x11::X11Screen);
    #[cfg(not(any(windows, target_os = "linux")))]
    Box::new(unsupported::Unsupported)
}

/// 파랑, 초록, 빨강, 빈 칸 순서로 놓인 점을 빨강, 초록, 파랑으로 바꾼다.
#[cfg(any(windows, target_os = "linux"))]
fn bgrx_to_rgb(pixels: &[u8]) -> Vec<u8> {
    let (pixels, _) = pixels.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
        .collect()
}

#[cfg(windows)]
mod windows {
    use companion_core::error::{AppError, ErrorCode, Result};
    use companion_core::geometry::Rect;
    use companion_core::screen::{ScreenGrabber, Screenshot};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HBITMAP, HDC, ReleaseDC, SRCCOPY,
        SelectObject,
    };

    use super::bgrx_to_rgb;

    /// GDI로 화면을 복사한다. 추가 권한이나 안내 창 없이 모든 Windows 버전에서 쓸 수 있다.
    pub struct Gdi;

    impl ScreenGrabber for Gdi {
        fn grab(&self, area: Rect) -> Result<Screenshot> {
            let failed = |step: &str| AppError::new(ErrorCode::ScreenCaptureFailed, format!("gdi {step}"));
            let (Ok(width), Ok(height)) = (i32::try_from(area.width), i32::try_from(area.height)) else {
                return Err(failed("size"));
            };
            let screen = ScreenDc::open().ok_or_else(|| failed("GetDC"))?;
            let memory = MemoryDc::new(screen.0).ok_or_else(|| failed("CreateCompatibleDC"))?;
            let bitmap =
                Bitmap::new(screen.0, width, height).ok_or_else(|| failed("CreateCompatibleBitmap"))?;

            // SAFETY: 세 핸들 모두 이 함수가 끝날 때까지 살아 있다. 비트맵은 읽기 전에 다시 떼어 놓는다.
            unsafe {
                let previous = SelectObject(memory.0, bitmap.0.into());
                let copied = BitBlt(
                    memory.0,
                    0,
                    0,
                    width,
                    height,
                    Some(screen.0),
                    area.x,
                    area.y,
                    SRCCOPY | CAPTUREBLT,
                );
                SelectObject(memory.0, previous);
                copied.map_err(|_| failed("BitBlt"))?;
            }

            let mut pixels = vec![0_u8; area.width as usize * area.height as usize * 4];
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // 음수면 위에서 아래로 읽는다.
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            // SAFETY: 버퍼는 32비트 점을 가로×세로만큼 담을 수 있다.
            let lines = unsafe {
                GetDIBits(
                    memory.0,
                    bitmap.0,
                    0,
                    area.height,
                    Some(pixels.as_mut_ptr().cast()),
                    &raw mut info,
                    DIB_RGB_COLORS,
                )
            };
            if lines != height {
                return Err(failed("GetDIBits"));
            }
            Ok(Screenshot {
                width: area.width,
                height: area.height,
                rgb: bgrx_to_rgb(&pixels),
            })
        }
    }

    /// 모든 모니터를 아우르는 화면.
    struct ScreenDc(HDC);

    impl ScreenDc {
        fn open() -> Option<Self> {
            // SAFETY: 창을 주지 않으면 화면 전체를 뜻한다.
            let dc = unsafe { GetDC(None::<HWND>) };
            (!dc.is_invalid()).then_some(Self(dc))
        }
    }

    impl Drop for ScreenDc {
        fn drop(&mut self) {
            // SAFETY: `open`에서 받은 핸들을 한 번만 돌려준다.
            unsafe { ReleaseDC(None::<HWND>, self.0) };
        }
    }

    struct MemoryDc(HDC);

    impl MemoryDc {
        fn new(screen: HDC) -> Option<Self> {
            // SAFETY: `screen`은 열려 있는 핸들이다.
            let dc = unsafe { CreateCompatibleDC(Some(screen)) };
            (!dc.is_invalid()).then_some(Self(dc))
        }
    }

    impl Drop for MemoryDc {
        fn drop(&mut self) {
            // SAFETY: `new`에서 만든 핸들을 한 번만 지운다.
            let _ = unsafe { DeleteDC(self.0) };
        }
    }

    struct Bitmap(HBITMAP);

    impl Bitmap {
        fn new(screen: HDC, width: i32, height: i32) -> Option<Self> {
            // SAFETY: `screen`은 열려 있는 핸들이다.
            let bitmap = unsafe { CreateCompatibleBitmap(screen, width, height) };
            (!bitmap.is_invalid()).then_some(Self(bitmap))
        }
    }

    impl Drop for Bitmap {
        fn drop(&mut self) {
            // SAFETY: `new`에서 만든 핸들을 한 번만 지운다. 다른 곳에 선택되어 있지 않다.
            let _ = unsafe { DeleteObject(self.0.into()) };
        }
    }
}

/// 리눅스에서 개발하고 테스트할 때 쓰는 구현.
#[cfg(target_os = "linux")]
mod x11 {
    use std::error::Error;

    use companion_core::error::{AppError, ErrorCode, Result};
    use companion_core::geometry::Rect;
    use companion_core::screen::{ScreenGrabber, Screenshot};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat};

    use super::bgrx_to_rgb;

    pub struct X11Screen;

    impl ScreenGrabber for X11Screen {
        fn grab(&self, area: Rect) -> Result<Screenshot> {
            grab(area).map_err(|error| AppError::new(ErrorCode::ScreenCaptureFailed, error.to_string()))
        }
    }

    fn grab(area: Rect) -> std::result::Result<Screenshot, Box<dyn Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let image = connection
            .get_image(
                ImageFormat::Z_PIXMAP,
                connection.setup().roots[screen].root,
                area.x.try_into()?,
                area.y.try_into()?,
                area.width.try_into()?,
                area.height.try_into()?,
                u32::MAX,
            )?
            .reply()?;
        Ok(Screenshot {
            width: area.width,
            height: area.height,
            rgb: bgrx_to_rgb(&image.data),
        })
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod unsupported {
    use companion_core::error::{ErrorCode, Result};
    use companion_core::geometry::Rect;
    use companion_core::screen::{ScreenGrabber, Screenshot};

    pub struct Unsupported;

    impl ScreenGrabber for Unsupported {
        fn grab(&self, _: Rect) -> Result<Screenshot> {
            Err(ErrorCode::ScreenCaptureFailed.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use companion_core::geometry::Rect;

    use super::*;

    #[test]
    fn reorders_colors() {
        assert_eq!(bgrx_to_rgb(&[1, 2, 3, 0, 4, 5, 6, 0]), [3, 2, 1, 6, 5, 4]);
    }

    /// 화면이 있어야 해서 평소에는 건너뛴다. `cargo test -p companion-platform -- --ignored`
    #[test]
    #[ignore = "실제 화면이 필요하다"]
    fn grabs_the_real_screen() {
        let area = Rect {
            x: 10,
            y: 20,
            width: 300,
            height: 200,
        };
        let screenshot = screen_grabber().grab(area).unwrap();
        assert_eq!((screenshot.width, screenshot.height), (300, 200));
        assert_eq!(screenshot.rgb.len(), 300 * 200 * 3);
        assert!(
            screenshot.rgb.iter().any(|&value| value != 0),
            "모든 점이 검은색이다"
        );
    }
}
