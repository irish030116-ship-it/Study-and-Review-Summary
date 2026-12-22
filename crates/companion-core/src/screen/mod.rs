//! 화면 보기.
//!
//! 기본값은 꺼짐이다. 켜더라도 캐릭터가 알아서 화면을 보는 일은 없고, 언제나 두 번 확인한다.
//!
//! 1. 사용자가 화면 버튼을 누르면 한 장을 가져와서 미리 보여 준다.
//! 2. 사용자가 그림과 받는 곳을 보고 보내기를 눌러야 대화 모델에 전송된다.
//!
//! 그림은 메모리에만 있다. 보내거나, 그만두거나, 시간이 지나면 지우고 파일과 데이터베이스와
//! 로그에는 남기지 않는다.

mod picture;

use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use ts_rs::TS;

use crate::error::{AppError, ErrorCode, Result};
use crate::llm::ChatImage;
use crate::settings::ScreenSettings;
use crate::sync::lock;

/// 미리 보기를 들고 있는 시간. 지나면 지우고 다시 가져와야 한다.
pub const PREVIEW_LIFETIME: Duration = Duration::from_secs(3 * 60);

/// 가져올 영역. 화면 배율을 곱한 실제 픽셀 단위다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// 가져온 그대로의 화면. 점마다 빨강, 초록, 파랑 순서로 한 바이트씩이다.
#[derive(Clone, PartialEq, Eq)]
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// 화면 내용이 로그에 찍히지 않도록 크기만 보여 준다.
impl fmt::Debug for Screenshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Screenshot({}x{})", self.width, self.height)
    }
}

/// 화면을 가져오는 운영체제 기능.
pub trait ScreenGrabber: Send + Sync {
    fn grab(&self, area: ScreenArea) -> Result<Screenshot>;
}

/// 보내기 전에 사용자에게 보여 주는 그림.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScreenPreview {
    /// 보낼 때 어떤 그림인지 가리키는 번호. 한 번만 쓸 수 있다.
    pub id: u32,
    pub data_url: String,
}

impl fmt::Debug for ScreenPreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ScreenPreview({})", self.id)
    }
}

struct Pending {
    id: u32,
    image: ChatImage,
    taken_at: Instant,
}

#[derive(Default)]
struct Held {
    last_id: u32,
    pending: Option<Pending>,
}

/// 화면을 가져와서 사용자가 보낼 때까지 들고 있는다.
pub struct ScreenView {
    grabber: Box<dyn ScreenGrabber>,
    held: Mutex<Held>,
}

impl ScreenView {
    pub fn new(grabber: Box<dyn ScreenGrabber>) -> Self {
        Self {
            grabber,
            held: Mutex::default(),
        }
    }

    /// 화면을 한 장 가져온다. 앞서 가져온 그림이 남아 있으면 지운다.
    pub fn capture(&self, settings: &ScreenSettings, area: ScreenArea) -> Result<ScreenPreview> {
        self.discard();
        if !settings.enabled {
            return Err(ErrorCode::ScreenDisabled.into());
        }
        let screenshot = self.grabber.grab(area)?;
        if screenshot.is_blank() {
            // 잠긴 화면이나 보호된 내용은 한 가지 색으로만 찍힌다.
            return Err(AppError::new(ErrorCode::ScreenCaptureFailed, "blank screen"));
        }
        let image = picture::for_model(screenshot)?;
        let mut held = lock(&self.held);
        held.last_id += 1;
        let id = held.last_id;
        let data_url = image.data_url();
        held.pending = Some(Pending {
            id,
            image,
            taken_at: Instant::now(),
        });
        Ok(ScreenPreview { id, data_url })
    }

    /// 사용자가 보내기로 한 그림을 꺼낸다. 꺼내고 나면 남지 않는다.
    pub fn take(&self, settings: &ScreenSettings, id: u32) -> Result<ChatImage> {
        let pending = lock(&self.held).pending.take();
        if !settings.enabled {
            return Err(ErrorCode::ScreenDisabled.into());
        }
        match pending {
            Some(pending) if pending.id == id && pending.taken_at.elapsed() < PREVIEW_LIFETIME => {
                Ok(pending.image)
            }
            _ => Err(ErrorCode::ScreenPreviewExpired.into()),
        }
    }

    pub fn discard(&self) {
        lock(&self.held).pending = None;
    }

    /// 사용자가 미리 보기를 보면서 보낼지 고르는 중인지.
    pub fn is_waiting(&self) -> bool {
        lock(&self.held).pending.is_some()
    }

    /// 시간이 지난 그림을 지운다. 그사이 새로 가져온 그림은 건드리지 않는다.
    pub fn expire(&self, id: u32) {
        let mut held = lock(&self.held);
        if held.pending.as_ref().is_some_and(|pending| pending.id == id) {
            held.pending = None;
        }
    }
}

impl Screenshot {
    fn is_blank(&self) -> bool {
        let mut pixels = self.rgb.chunks_exact(3);
        let first = pixels.next();
        pixels.all(|pixel| Some(pixel) == first)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const ON: ScreenSettings = ScreenSettings { enabled: true };
    const OFF: ScreenSettings = ScreenSettings { enabled: false };
    const AREA: ScreenArea = ScreenArea {
        x: 0,
        y: 0,
        width: 64,
        height: 32,
    };

    /// 몇 번 찍었는지 세는 가짜 화면.
    #[derive(Default)]
    struct FakeScreen {
        grabbed: Arc<AtomicUsize>,
        blank: bool,
    }

    impl ScreenGrabber for FakeScreen {
        fn grab(&self, area: ScreenArea) -> Result<Screenshot> {
            self.grabbed.fetch_add(1, Ordering::Relaxed);
            let size = (area.width * area.height * 3) as usize;
            let rgb = (0..size)
                .map(|i| if self.blank { 0 } else { (i % 251) as u8 })
                .collect();
            Ok(Screenshot {
                width: area.width,
                height: area.height,
                rgb,
            })
        }
    }

    fn view() -> ScreenView {
        ScreenView::new(Box::new(FakeScreen::default()))
    }

    #[test]
    fn never_looks_while_turned_off() {
        let grabbed = Arc::new(AtomicUsize::new(0));
        let view = ScreenView::new(Box::new(FakeScreen {
            grabbed: grabbed.clone(),
            blank: false,
        }));
        let error = view.capture(&OFF, AREA).unwrap_err();
        assert_eq!(error.code, ErrorCode::ScreenDisabled);
        assert_eq!(grabbed.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_preview_can_be_sent_only_once() {
        let view = view();
        let preview = view.capture(&ON, AREA).unwrap();
        assert!(preview.data_url.starts_with("data:image/jpeg;base64,"));
        let image = view.take(&ON, preview.id).unwrap();
        assert_eq!(image.data_url(), preview.data_url);
        let again = view.take(&ON, preview.id).unwrap_err();
        assert_eq!(again.code, ErrorCode::ScreenPreviewExpired);
    }

    #[test]
    fn nothing_is_sent_after_turning_it_off() {
        let view = view();
        let preview = view.capture(&ON, AREA).unwrap();
        assert_eq!(
            view.take(&OFF, preview.id).unwrap_err().code,
            ErrorCode::ScreenDisabled
        );
        // 다시 켜도 예전 그림은 남아 있지 않다.
        assert!(view.take(&ON, preview.id).is_err());
    }

    #[test]
    fn old_previews_do_not_linger() {
        let view = view();
        let first = view.capture(&ON, AREA).unwrap();
        let second = view.capture(&ON, AREA).unwrap();
        assert_ne!(first.id, second.id);
        view.expire(first.id);
        assert!(view.is_waiting());
        assert!(view.take(&ON, second.id).is_ok());
        assert!(!view.is_waiting());

        let third = view.capture(&ON, AREA).unwrap();
        view.expire(third.id);
        assert!(view.take(&ON, third.id).is_err());
        let fourth = view.capture(&ON, AREA).unwrap();
        view.discard();
        assert!(view.take(&ON, fourth.id).is_err());
    }

    #[test]
    fn a_blank_screen_is_a_failure() {
        let view = ScreenView::new(Box::new(FakeScreen {
            blank: true,
            ..FakeScreen::default()
        }));
        let error = view.capture(&ON, AREA).unwrap_err();
        assert_eq!(error.code, ErrorCode::ScreenCaptureFailed);
    }

    #[test]
    fn debug_output_never_contains_the_picture() {
        let preview = view().capture(&ON, AREA).unwrap();
        assert_eq!(format!("{preview:?}"), "ScreenPreview(1)");
        let screenshot = FakeScreen::default().grab(AREA).unwrap();
        assert_eq!(format!("{screenshot:?}"), "Screenshot(64x32)");
    }
}
