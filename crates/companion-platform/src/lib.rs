//! 앱 감지, 음성, 화면 캡처, 자격 증명 등 운영체제 연동.
//!
//! 트레이트는 `companion-core`가 정의하고 여기서는 구현만 한다. 정식 대상은 Windows 11이고,
//! 다른 운영체제용 구현은 개발과 자동 테스트를 위한 것이다.

mod activity;
#[cfg(windows)]
mod click_through;
#[cfg(windows)]
mod focus;
mod microphone;
mod pointer;
mod screen;
mod secrets;
mod shell;
mod speech;
mod whisper;

pub use activity::activity_sensor;
#[cfg(windows)]
pub use click_through::ClickThrough;
#[cfg(windows)]
pub use focus::KeyboardFocus;
pub use microphone::system_microphone;
pub use pointer::{Pointer, PointerState};
pub use screen::screen_grabber;
pub use secrets::secret_store;
pub use shell::{open_folder, show_error};
pub use speech::system_speech;
pub use whisper::{run_as_whisper_worker, whisper_engine};
