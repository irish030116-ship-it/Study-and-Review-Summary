//! 한국어 글을 가볍게 다루는 도구.
//!
//! 형태소 분석기를 넣으면 설치 용량이 크게 늘어서, 기억 검색에 필요한 만큼만 규칙으로 처리한다.

const HANGUL_START: u32 = 0xAC00;
const HANGUL_END: u32 = 0xD7A3;

/// 한 단어. 조사를 떼어 낸 모양(`stem`)을 함께 들고 있다.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Token {
    pub text: String,
    pub stem: String,
}

/// 조사가 붙을 수 있는 앞 글자의 받침.
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Any,
    /// 받침이 있을 때만
    Closed,
    /// 받침이 없을 때만
    Open,
}

/// 긴 조사부터 확인해야 "에서는"이 "는"으로만 잘리지 않는다.
const JOSA: &[(&str, After)] = &[
    ("에게서", After::Any),
    ("한테서", After::Any),
    ("에서는", After::Any),
    ("에서도", After::Any),
    ("에게는", After::Any),
    ("한테는", After::Any),
    ("까지는", After::Any),
    ("부터는", After::Any),
    ("으로는", After::Closed),
    ("이라고", After::Closed),
    ("이라는", After::Closed),
    ("이에요", After::Closed),
    ("에서", After::Any),
    ("에게", After::Any),
    ("한테", After::Any),
    ("까지", After::Any),
    ("부터", After::Any),
    ("처럼", After::Any),
    ("보다", After::Any),
    ("마다", After::Any),
    ("에는", After::Any),
    ("하고", After::Any),
    ("으로", After::Closed),
    ("이랑", After::Closed),
    ("이나", After::Closed),
    ("이야", After::Closed),
    ("라고", After::Open),
    ("라는", After::Open),
    ("예요", After::Open),
    ("은", After::Closed),
    ("을", After::Closed),
    ("이", After::Closed),
    ("과", After::Closed),
    ("는", After::Open),
    ("를", After::Open),
    ("가", After::Open),
    ("와", After::Open),
    ("랑", After::Open),
    ("로", After::Open),
    ("야", After::Open),
    ("에", After::Any),
    ("의", After::Any),
    ("도", After::Any),
    ("만", After::Any),
];

/// 목적어에 붙는 조사. "이/가"는 "고양이"처럼 단어의 일부일 때가 많아서 넣지 않는다.
const OBJECT_JOSA: &[(&str, After)] = &[
    ("을", After::Closed),
    ("를", After::Open),
    ("은", After::Closed),
    ("는", After::Open),
    ("도", After::Any),
    ("만", After::Any),
];

impl Token {
    /// 같은 단어인지. "회의"의 "의"를 조사로 잘못 떼어 내도 "회의는"과 맞는지 알아본다.
    pub fn is_same_word(&self, other: &Self) -> bool {
        self.stem == other.stem
            || self.text == other.text
            || self.stem == other.text
            || self.text == other.stem
    }
}

/// 띄어쓰기와 문장 부호로 나눈 단어 목록.
pub fn tokens(text: &str) -> Vec<Token> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let text = word.to_lowercase();
            let stem = strip_josa(&text).to_owned();
            Token { text, stem }
        })
        .collect()
}

/// 단어 끝의 조사를 뗀다. "마을"의 "을"처럼 받침이 맞지 않으면 조사가 아니므로 그대로 둔다.
pub fn strip_josa(word: &str) -> &str {
    strip_any(word, JOSA)
}

/// 목적어 끝의 조사를 뗀다. "커피를" → "커피"
pub fn strip_object_josa(word: &str) -> &str {
    strip_any(word, OBJECT_JOSA)
}

fn strip_any<'a>(word: &'a str, josa: &[(&str, After)]) -> &'a str {
    josa.iter()
        .find_map(|(suffix, after)| {
            let rest = word.strip_suffix(suffix)?;
            let closed = has_final_consonant(rest);
            let attaches = match after {
                After::Any => !rest.is_empty(),
                After::Closed => closed != Some(false) && !rest.is_empty(),
                After::Open => closed != Some(true) && !rest.is_empty(),
            };
            attaches.then_some(rest)
        })
        .unwrap_or(word)
}

/// 두 단어나 문장이 글자 단위로 얼마나 비슷한지(0.0~1.0). 두 글자씩 묶어서 비교한다.
pub fn similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let bigrams = |text: &str| -> Vec<(char, char)> {
        let chars: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
        chars.windows(2).map(|pair| (pair[0], pair[1])).collect()
    };
    let (first, mut second) = (bigrams(a), bigrams(b));
    let total = first.len() + second.len();
    if total == 0 {
        return 0.0;
    }
    let mut shared = 0;
    for pair in &first {
        if let Some(index) = second.iter().position(|other| other == pair) {
            second.swap_remove(index);
            shared += 1;
        }
    }
    2.0 * shared as f32 / total as f32
}

/// 받침이 있는지. 한글로 끝나지 않으면 `None`.
fn has_final_consonant(word: &str) -> Option<bool> {
    let code = u32::from(word.chars().last()?);
    (HANGUL_START..=HANGUL_END)
        .contains(&code)
        .then(|| !(code - HANGUL_START).is_multiple_of(28))
}

/// 받침에 맞는 조사를 붙인다. `with_josa("커피", "을", "를")` → `커피를`
///
/// 한글로 끝나지 않으면 "Slack을(를)"처럼 둘 다 적는다.
pub fn with_josa(word: &str, closed: &str, open: &str) -> String {
    match has_final_consonant(word) {
        Some(true) => format!("{word}{closed}"),
        Some(false) => format!("{word}{open}"),
        None => format!("{word}{closed}({open})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_particles() {
        for (word, stem) in [
            ("커피를", "커피"),
            ("회사에서는", "회사"),
            ("술이", "술"),
            ("친구랑", "친구"),
            ("마을", "마을"),
            ("가을은", "가을"),
            ("는", "는"),
            ("python", "python"),
            ("Slack을", "Slack"),
        ] {
            assert_eq!(strip_josa(word), stem, "{word}");
        }
        assert_eq!(strip_object_josa("고양이"), "고양이");
        assert_eq!(strip_object_josa("고양이를"), "고양이");
    }

    #[test]
    fn recognises_the_same_word_with_different_particles() {
        let word = |text: &str| tokens(text).remove(0);
        assert!(word("회의").is_same_word(&word("회의는")));
        assert!(word("포도를").is_same_word(&word("포도")));
        assert!(!word("회의").is_same_word(&word("회사")));
    }

    #[test]
    fn splits_words_and_drops_punctuation() {
        let words: Vec<String> = tokens("내일, 치과에 가요!").into_iter().map(|t| t.stem).collect();
        assert_eq!(words, ["내일", "치과", "가요"]);
    }

    #[test]
    fn measures_similarity() {
        assert_eq!(similarity("커피", "커피"), 1.0);
        assert_eq!(similarity("커피", "녹차"), 0.0);
        assert!(similarity("아이스커피", "커피") > 0.3);
        assert_eq!(similarity("", ""), 1.0);
        assert_eq!(similarity("가", "나"), 0.0);
    }

    #[test]
    fn chooses_matching_josa() {
        assert_eq!(with_josa("커피", "을", "를"), "커피를");
        assert_eq!(with_josa("음식", "을", "를"), "음식을");
        assert_eq!(with_josa("Slack", "을", "를"), "Slack을(를)");
    }
}
