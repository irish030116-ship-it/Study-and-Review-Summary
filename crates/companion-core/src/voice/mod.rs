//! 음성 입출력. 제공자는 모두 트레이트로 나눠서 설정으로 바꿔 끼운다.
//!
//! 여기서 실패해도 글로 하는 대화에는 영향을 주지 않는다. 호출한 쪽은 오류를 알리기만 하면 된다.

mod server;
mod speakable;
pub mod tts;

pub use speakable::speakable;
