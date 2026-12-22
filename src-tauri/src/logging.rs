//! 파일 로그.
//!
//! 대화 원문, API 키, 화면 이미지는 로그 문장에 넣지 않는 것이 원칙이다. 그래도 새는 경우를
//! 막기 위해 외부 라이브러리는 경고만 남기고, 모든 줄을 [`RedactingWriter`]로 한 번 더 거른다.

use std::path::Path;
use std::sync::Mutex;

use companion_core::redact::RedactingWriter;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const KEEP_DAYS: usize = 7;

pub fn init(directory: &Path) {
    let level = match std::env::var("COMPANION_LOG").as_deref() {
        Ok("debug") => LevelFilter::DEBUG,
        Ok("off") => LevelFilter::OFF,
        _ => LevelFilter::INFO,
    };
    let filter = Targets::new()
        .with_default(LevelFilter::WARN)
        .with_target("companion_core", level)
        .with_target("companion_platform", level)
        .with_target("desk_companion_lib", level);
    // 폴더를 만들지 못하면 파일 로그 없이 계속 실행한다.
    let _ = std::fs::create_dir_all(directory);
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("desk-companion")
        .filename_suffix("log")
        .max_log_files(KEEP_DAYS)
        .build(directory)
        .ok()
        .map(|appender| {
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(Mutex::new(RedactingWriter(appender)))
        });
    let console = cfg!(debug_assertions)
        .then(|| tracing_subscriber::fmt::layer().with_writer(|| RedactingWriter(std::io::stderr())));
    // 이미 설정되어 있으면(테스트) 그대로 둔다.
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(file)
        .with(console)
        .try_init();
    log_panics();
}

/// 문자열 처리 중에 난 패닉의 설명에는 대화 내용이 들어갈 수 있어서 위치만 남긴다.
fn log_panics() {
    std::panic::set_hook(Box::new(|info| {
        let location = info.location().map(ToString::to_string).unwrap_or_default();
        tracing::error!(%location, "예상하지 못한 패닉");
    }));
}
