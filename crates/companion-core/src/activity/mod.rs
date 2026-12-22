//! 지금 쓰는 앱과 사용 시간.
//!
//! 앱 이름과 시간만 다룬다. 창 제목에는 문서 이름이나 보고 있는 페이지가 들어 있어서
//! 어디에서도 읽지 않는다. 잰 시간은 메모리에만 두고 앱을 끄면 사라진다.

mod usage;

use std::time::Duration;

use crate::error::Result;

pub use usage::{AppUsage, Usage, UsageTracker};

/// 앱 하나. 창 제목은 일부러 담지 않는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// 같은 앱인지 비교하는 값. Windows에서는 실행 파일 이름이다.
    pub id: String,
    /// 사람이 읽는 이름. "Visual Studio Code"
    pub name: String,
}

impl App {
    /// 이름은 다른 프로그램이 정한 값이라서 한 줄로 만들고 길이를 제한한다.
    pub fn new(id: &str, name: &str) -> Self {
        const MAX_NAME_CHARS: usize = 40;
        let tidy = |text: &str| -> String {
            let words: Vec<&str> = text
                .split(|c: char| c.is_whitespace() || c.is_control())
                .filter(|word| !word.is_empty())
                .collect();
            words.join(" ").chars().take(MAX_NAME_CHARS).collect()
        };
        let name = tidy(name);
        Self {
            id: id.to_lowercase(),
            name: if name.is_empty() { tidy(id) } else { name },
        }
    }
}

/// 사용자가 지금 앞에 두고 있는 것.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Foreground {
    App(App),
    /// 캐릭터나 설정 창
    Companion,
    /// 바탕 화면이나 잠금 화면처럼 쓰는 앱이 없음
    Nothing,
}

/// 한 번 살펴본 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivitySample {
    pub foreground: Foreground,
    /// 키보드나 마우스를 마지막으로 쓴 뒤 지난 시간
    pub idle: Duration,
    /// 전체 화면으로 게임이나 발표를 하는 중이라 끼어들면 안 되는 때
    pub do_not_disturb: bool,
}

/// 지금 쓰는 앱을 운영체제에 물어보는 쪽.
pub trait ActivitySensor: Send + Sync {
    fn sample(&self) -> Result<ActivitySample>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_are_one_short_line() {
        let app = App::new("Code.exe", "  Visual\nStudio \u{0}Code ");
        assert_eq!(
            (app.id.as_str(), app.name.as_str()),
            ("code.exe", "Visual Studio Code")
        );
        assert_eq!(App::new("tool.exe", " ").name, "tool.exe");
        assert_eq!(App::new("a", &"가".repeat(100)).name.chars().count(), 40);
    }
}
