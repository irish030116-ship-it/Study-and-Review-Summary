//! 대화 모델 없이 먼저 건네는 말.
//!
//! 지켜보고 있었다는 느낌이나 죄책감을 주지 않는다. 쉬라고 다그치지 않고 가볍게 권하기만 하며,
//! 무엇을 하고 있는지 아는 척하지 않는다.

use std::time::Duration;

use crate::activity::App;
use crate::conversation::Reply;
use crate::emotion::{Emotion, Expression};
use crate::settings::SpeechStyle;

/// `{app}`은 앱 이름으로, `{time}`은 "45분"이나 "한 시간 반"으로 바꾼다.
/// 앱 이름은 받침을 알 수 없는 영어가 많아서 "에"처럼 모양이 변하지 않는 조사만 붙인다.
pub struct Line {
    pub polite: &'static str,
    pub casual: &'static str,
    expression: Expression,
    intensity: f32,
    /// 늦은 밤에만 하는 말
    night: bool,
}

const fn day(expression: Expression, intensity: f32, polite: &'static str, casual: &'static str) -> Line {
    Line {
        polite,
        casual,
        expression,
        intensity,
        night: false,
    }
}

const fn night(expression: Expression, intensity: f32, polite: &'static str, casual: &'static str) -> Line {
    Line {
        polite,
        casual,
        expression,
        intensity,
        night: true,
    }
}

pub const LINES: &[Line] = &[
    day(
        Expression::Joy,
        0.4,
        "{time} 넘게 집중하셨네요. 어깨 한번 으쓱하고 갈까요?",
        "{time} 넘게 집중했네. 어깨 한번 으쓱하고 갈까?",
    ),
    day(
        Expression::Joy,
        0.3,
        "{app}에 푹 빠져 계셨네요. 물 한 모금 어떠세요?",
        "{app}에 푹 빠져 있었구나. 물 한 모금 어때?",
    ),
    day(
        Expression::Neutral,
        0.3,
        "저는 옆에서 조용히 응원하고 있었어요. 이야기하고 싶어지면 언제든 불러 주세요.",
        "난 옆에서 조용히 응원하고 있었어. 얘기하고 싶어지면 언제든 불러.",
    ),
    day(
        Expression::Sleepy,
        0.5,
        "하암, 저는 방금 기지개를 켰어요. 같이 쭉 펴 볼까요?",
        "하암, 난 방금 기지개 켰어. 같이 쭉 펴 볼까?",
    ),
    day(
        Expression::Neutral,
        0.3,
        "눈이 조금 뻑뻑하지 않으세요? 잠깐 먼 곳을 보면 편해져요.",
        "눈 좀 뻑뻑하지 않아? 잠깐 먼 곳을 보면 편해져.",
    ),
    day(
        Expression::Shy,
        0.4,
        "요즘 어떤 일을 하시는지 조금 궁금했어요. 쉬는 김에 들려주셔도 좋아요.",
        "요즘 어떤 일 하는지 조금 궁금했어. 쉬는 김에 들려줘도 좋아.",
    ),
    day(
        Expression::Joy,
        0.5,
        "여기까지 온 것만으로도 꽤 멋진데요. 한숨 돌리고 이어 가도 괜찮아요.",
        "여기까지 온 것만으로도 꽤 멋진데. 한숨 돌리고 이어 가도 괜찮아.",
    ),
    day(
        Expression::Neutral,
        0.3,
        "혹시 막히는 데가 있으면 저한테 말해 보세요. 말하다 보면 풀리기도 하거든요.",
        "혹시 막히는 데 있으면 나한테 말해 봐. 말하다 보면 풀리기도 하거든.",
    ),
    day(
        Expression::Joy,
        0.3,
        "하던 것 한번 저장해 두고, 따뜻한 차 한 잔 어떠세요?",
        "하던 것 한번 저장해 두고, 따뜻한 차 한 잔 어때?",
    ),
    day(
        Expression::Surprise,
        0.4,
        "벌써 시간이 이렇게 됐네요. 저도 덩달아 집중했나 봐요.",
        "벌써 시간이 이렇게 됐네. 나도 덩달아 집중했나 봐.",
    ),
    day(
        Expression::Joy,
        0.4,
        "좋아하는 노래 한 곡 틀어 두고 잠깐 쉬는 건 어때요?",
        "좋아하는 노래 한 곡 틀어 두고 잠깐 쉬는 건 어때?",
    ),
    day(
        Expression::Worry,
        0.3,
        "손목은 괜찮으세요? 살살 돌려 주면 한결 가벼워질 거예요.",
        "손목은 괜찮아? 살살 돌려 주면 한결 가벼워질 거야.",
    ),
    night(
        Expression::Sleepy,
        0.6,
        "밤이 깊었네요. 오늘은 이만하면 됐다 싶을 때 쉬어도 괜찮아요.",
        "밤이 깊었네. 오늘은 이만하면 됐다 싶을 때 쉬어도 괜찮아.",
    ),
    night(
        Expression::Sleepy,
        0.5,
        "조용한 밤이네요. 저는 조금 졸리지만 옆에 있을게요.",
        "조용한 밤이네. 난 조금 졸리지만 옆에 있을게.",
    ),
];

impl Line {
    /// 기록에 남기는 이름. 앱이나 말투가 달라져도 같은 말인지 알아볼 수 있게 채우기 전의 문장을 쓴다.
    pub const fn key(&self) -> &'static str {
        self.polite
    }

    /// 말투를 직접 적은 경우에는 그대로 따라 할 수 없어서 존댓말로 말한다.
    pub fn say(&self, app: &App, used: Duration, style: SpeechStyle) -> Reply {
        let text = match style {
            SpeechStyle::Casual => self.casual,
            SpeechStyle::Polite | SpeechStyle::Custom => self.polite,
        };
        Reply {
            text: fill(text, app, used),
            emotion: Emotion::new(self.expression, self.intensity),
        }
    }
}

/// `{app}`과 `{time}`을 채운다.
pub fn fill(text: &str, app: &App, used: Duration) -> String {
    text.replace("{time}", &describe_duration(used))
        .replace("{app}", &app.name)
}

/// 한 지 가장 오래된 말을 고른다. 모든 말을 한 번씩 하기 전에는 같은 말을 되풀이하지 않는다.
///
/// `recent`는 최근에 한 말의 이름이고 최신순이다. 후보가 여럿이면 `seed`로 하나를 고른다.
pub fn pick(recent: &[&str], is_night: bool, seed: usize) -> &'static Line {
    let last_said = |line: &Line| {
        recent
            .iter()
            .position(|said| *said == line.key())
            .unwrap_or(usize::MAX)
    };
    let suitable = || LINES.iter().filter(|line| is_night || !line.night);
    let oldest = suitable().map(last_said).max().unwrap_or(usize::MAX);
    let mut candidates: Vec<&'static Line> = suitable().filter(|line| last_said(line) == oldest).collect();
    if candidates.iter().any(|line| line.night) {
        candidates.retain(|line| line.night);
    }
    candidates[seed % candidates.len()]
}

/// "45분", "한 시간", "두 시간 반". 말로 했을 때 자연스럽도록 어림잡아 줄여 말한다.
pub fn describe_duration(duration: Duration) -> String {
    const HOURS: [&str; 10] = [
        "한", "두", "세", "네", "다섯", "여섯", "일곱", "여덟", "아홉", "열",
    ];
    let minutes = duration.as_secs() / 60;
    let hours = usize::try_from(minutes / 60).unwrap_or(usize::MAX);
    match hours {
        0 if minutes < 10 => format!("{}분", minutes.max(1)),
        0 => format!("{}분", minutes / 5 * 5),
        _ => {
            let half = if minutes % 60 >= 30 { " 반" } else { "" };
            match HOURS.get(hours - 1) {
                Some(name) => format!("{name} 시간{half}"),
                None => format!("{hours}시간{half}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes(value: u64) -> Duration {
        Duration::from_secs(value * 60)
    }

    #[test]
    fn describes_time_the_way_people_say_it() {
        for (value, text) in [
            (0, "1분"),
            (7, "7분"),
            (48, "45분"),
            (60, "한 시간"),
            (95, "한 시간 반"),
            (125, "두 시간"),
            (60 * 12 + 40, "12시간 반"),
        ] {
            assert_eq!(describe_duration(minutes(value)), text);
        }
    }

    #[test]
    fn says_every_line_before_repeating_one() {
        let mut said: Vec<&str> = Vec::new();
        let available = LINES.iter().filter(|line| !line.night).count();
        for turn in 0..available {
            let line = pick(&said, false, turn * 7);
            assert!(!said.contains(&line.key()), "{} 번째에 되풀이함", turn + 1);
            said.insert(0, line.key());
        }
        // 다 썼으면 가장 오래전에 한 말부터 다시 한다.
        assert_eq!(pick(&said, false, 3).key(), *said.last().unwrap());
    }

    #[test]
    fn night_lines_are_for_the_night() {
        for seed in 0..LINES.len() {
            assert!(!pick(&[], false, seed).night);
            assert!(pick(&[], true, seed).night);
        }
    }

    #[test]
    fn follows_the_speech_style() {
        let app = App::new("code.exe", "Visual Studio Code");
        for line in LINES {
            for (style, casual) in [
                (SpeechStyle::Polite, false),
                (SpeechStyle::Custom, false),
                (SpeechStyle::Casual, true),
            ] {
                let reply = line.say(&app, minutes(50), style);
                assert!(!reply.text.contains('{'), "{}", reply.text);
                let polite = reply
                    .text
                    .split_inclusive(['.', '?'])
                    .all(|sentence| sentence.trim().ends_with("요.") || sentence.trim().ends_with("요?"));
                assert_eq!(polite, !casual, "{}", reply.text);
            }
        }
    }

    #[test]
    fn never_scolds_or_sounds_like_surveillance() {
        for line in LINES {
            for word in ["그만", "너무", "아직도", "지켜", "감시", "또 ", "왜", "해야"] {
                assert!(
                    !line.polite.contains(word) && !line.casual.contains(word),
                    "{word}: {}",
                    line.polite
                );
            }
        }
    }
}
