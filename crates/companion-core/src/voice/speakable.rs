use std::sync::LazyLock;

use regex::Regex;

static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:https?://|www\.)\S+").expect("고정된 정규식"));
/// "ㅋㅋㅋ"를 그대로 두면 "키읔 키읔 키읔"이라고 읽는다.
static LONE_JAMO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\u{3131}-\u{318E}]+").expect("고정된 정규식"));
static REPEATED_MARKS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([.,!?])[.,!?\s]*([.,!?])").expect("고정된 정규식"));

/// 소리 내어 읽기 좋게 다듬는다. 이모지뿐이어서 읽을 것이 없으면 `None`.
pub fn speakable(text: &str) -> Option<String> {
    let text = URL.replace_all(text, " 링크 ");
    let text = LONE_JAMO.replace_all(&text, " ");
    let kept: String = text
        .chars()
        // 글자를 꾸미는 기호는 흔적 없이 지워야 "**중요**한"이 "중요한"으로 읽힌다.
        .filter(|c| !matches!(c, '*' | '_' | '`' | '#' | '~'))
        .map(|c| match c {
            '…' => '.',
            _ if c.is_alphanumeric() => c,
            '.' | ',' | '!' | '?' | '%' | ':' | '\'' | '-' | '+' | '/' => c,
            _ => ' ',
        })
        .collect();
    let joined = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let joined = joined
        .replace(" .", ".")
        .replace(" ,", ",")
        .replace(" !", "!")
        .replace(" ?", "?");
    // "정말요?!"나 "음..."은 문장 부호 하나로 충분하다.
    let mut tidy = joined;
    while let Some(captures) = REPEATED_MARKS.captures(&tidy) {
        let mark = if captures[0].contains('?') {
            "?"
        } else {
            &captures[1]
        }
        .to_owned();
        let range = captures.get(0).map(|all| all.range())?;
        tidy.replace_range(range, &mark);
    }
    tidy.chars().any(char::is_alphanumeric).then_some(tidy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_can_be_read_aloud() {
        for (text, expected) in [
            ("안녕하세요! 반가워요.", "안녕하세요! 반가워요."),
            ("정말요?! 😆 대박ㅋㅋㅋ", "정말요? 대박"),
            ("음... 그건 잘 모르겠어요…", "음. 그건 잘 모르겠어요."),
            ("**중요**한 `코드`예요~", "중요한 코드예요"),
            ("https://example.com/a?b=1 여기예요", "링크 여기예요"),
            ("3시 30분, 50% 할인", "3시 30분, 50% 할인"),
            ("한 줄\n두 줄", "한 줄 두 줄"),
        ] {
            assert_eq!(speakable(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn nothing_to_say() {
        for text in ["", "😀🎉", "ㅎㅎㅎ", "...", " ~ "] {
            assert_eq!(speakable(text), None, "{text}");
        }
    }
}
