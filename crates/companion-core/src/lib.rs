//! UI와 운영체제에 의존하지 않는 컴패니언 핵심 로직.
//!
//! 창, 마이크, 활성 앱 감지처럼 운영체제가 필요한 일은 이 크레이트가 정의한 트레이트를
//! `companion-platform`이 구현한다. 덕분에 여기 있는 로직은 화면 없이 테스트할 수 있다.

pub mod activity;
pub mod clock;
pub mod conversation;
pub mod emotion;
pub mod endpoint;
pub mod error;
pub mod geometry;
pub mod http;
pub mod ipc;
pub mod korean;
pub mod llm;
pub mod memory;
pub mod placement;
pub mod proactive;
pub mod redact;
pub mod screen;
pub mod secrets;
pub mod settings;
pub mod storage;
pub mod sync;
pub mod tools;
pub mod voice;
