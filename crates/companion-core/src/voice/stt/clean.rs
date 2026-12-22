use std::sync::LazyLock;

use regex::Regex;

/// "[음악]", "(웃음)", "♪"처럼 말이 아닌 소리를 적은 것
static ANNOTATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[^\]]*\]|\([^)]*\)|\*[^*]*\*|[♪♫]").expect("고정된 정규식"));

/// Whisper가 잡음만 듣고 지어내는 말. 학습에 쓰인 영상 자막에서 나온 것들이고,
/// 캐릭터에게 이런 말을 할 일은 없다.
static MADE_UP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:지금까지 )?시청해 ?주셔서 (?:대단히 )?감사합니다|구독(?:과|,)? ?좋아요.*|좋아요(?:와|,)? ?구독.*|다음 (?:영상|시간)에(?:서)? (?:만나요|뵙겠습니다|또 만나요)|(?:한글 ?)?자막(?: ?제공| ?by|:).*|MBC 뉴스 \S+입니다|KBS 뉴스 \S+입니다)[.!]?$",
    )
    .expect("고정된 정규식")
});

/// 인식 결과에서 말이 아닌 것을 지운다. 남는 말이 없으면 `None`.
pub fn clean_transcript(text: &str) -> Option<String> {
    let text = ANNOTATION.replace_all(text, " ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let spoken = text.chars().any(char::is_alphanumeric) && !MADE_UP.is_match(&text);
    spoken.then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_said() {
        for (text, expected) in [
            (" 안녕하세요. ", "안녕하세요."),
            ("오늘\n날씨 어때요?", "오늘 날씨 어때요?"),
            ("[음악] 노래 틀어 줘 (웃음)", "노래 틀어 줘"),
            ("감사합니다.", "감사합니다."),
            ("구독 서비스 해지하는 걸 도와줘", "구독 서비스 해지하는 걸 도와줘"),
        ] {
            assert_eq!(clean_transcript(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn drops_what_nobody_said() {
        for text in [
            "",
            " . ",
            "[음악]",
            "♪♪♪",
            "시청해주셔서 감사합니다.",
            "지금까지 시청해 주셔서 감사합니다",
            "구독과 좋아요 부탁드립니다!",
            "다음 영상에서 만나요!",
            "한글자막 by 한효정",
            "MBC 뉴스 이덕영입니다.",
        ] {
            assert_eq!(clean_transcript(text), None, "{text}");
        }
    }
}
