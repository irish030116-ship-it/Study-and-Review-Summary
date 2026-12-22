//! 로그에서 비밀 값과 이미지 데이터를 지우는 마지막 안전망.
//!
//! 원칙은 "애초에 로그로 넘기지 않는다"이고, 이 모듈은 외부 라이브러리가 만든 문장처럼
//! 우리가 통제하지 못하는 경우를 막는다.

use std::borrow::Cow;
use std::io::{self, Write};
use std::sync::LazyLock;

use regex::{Captures, Regex};

const MASK: &str = "[가림]";

static PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    let compile = |pattern: &str| Regex::new(pattern).expect("고정된 정규식");
    vec![
        // data:image/png;base64,....
        (
            compile(r"data:[\w.+-]+/[\w.+-]+;base64,[A-Za-z0-9+/=]*"),
            "[이미지 가림]",
        ),
        // Authorization: Bearer xxx
        (
            compile(r"(?i)(bearer|basic)\s+[A-Za-z0-9._~+/=-]{6,}"),
            "$1 [가림]",
        ),
        // sk-..., sk-proj-..., gsk_..., AIza..., xai-...
        (compile(r"\b(?:sk|gsk|xai|pk|rk)[-_][A-Za-z0-9_*-]{6,}"), MASK),
        (compile(r"\bAIza[A-Za-z0-9_-]{10,}"), MASK),
        // api_key=..., "apiKey": "...", token: ...
        (
            compile(r#"(?i)((?:api[-_ ]?key|token|secret|password)["']?\s*[:=]\s*["']?)[^\s"',&}]{4,}"#),
            "$1[가림]",
        ),
        // 긴 base64 덩어리
        (compile(r"[A-Za-z0-9+/]{200,}={0,2}"), "[데이터 가림]"),
    ]
});

/// 비밀 값처럼 보이는 부분을 가린다.
pub fn redact(text: &str) -> Cow<'_, str> {
    let mut current = Cow::Borrowed(text);
    for (pattern, replacement) in PATTERNS.iter() {
        if pattern.is_match(&current) {
            let replaced = pattern
                .replace_all(&current, |captures: &Captures<'_>| {
                    let mut expanded = String::new();
                    captures.expand(replacement, &mut expanded);
                    expanded
                })
                .into_owned();
            current = Cow::Owned(replaced);
        }
    }
    current
}

/// 쓰는 내용마다 [`redact`]를 거치는 출력기. 로그 파일과 콘솔에 함께 쓴다.
pub struct RedactingWriter<W: Write>(pub W);

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        self.0.write_all(redact(&text).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_api_keys_in_many_shapes() {
        let samples = [
            "Incorrect API key provided: sk-proj-abcDEF123456.",
            "Authorization: Bearer abcdef.123456-xyz",
            r#"{"api_key": "super-secret-value"}"#,
            "GET /v1/models?token=abcd1234efgh",
            "key AIzaSyA1234567890abcdef",
        ];
        for sample in samples {
            let masked = redact(sample);
            assert!(masked.contains("가림"), "{sample} -> {masked}");
            for secret in [
                "abcDEF123456",
                "abcdef.123456",
                "super-secret",
                "abcd1234efgh",
                "SyA1234567890",
            ] {
                assert!(!masked.contains(secret), "{masked}");
            }
        }
    }

    #[test]
    fn masks_screen_captures() {
        let payload = format!("body data:image/jpeg;base64,{} end", "QUJD".repeat(100));
        let masked = redact(&payload);
        assert_eq!(masked, "body [이미지 가림] end");
        assert_eq!(redact(&"A".repeat(400)), "[데이터 가림]");
    }

    #[test]
    fn keeps_ordinary_log_lines() {
        let line = "turn=3 status=200 chars=42 elapsed_ms=812 host=localhost";
        assert!(matches!(redact(line), Cow::Borrowed(same) if same == line));
    }

    #[test]
    fn writer_redacts_before_reaching_the_file() {
        let mut out = Vec::new();
        RedactingWriter(&mut out)
            .write_all("키는 sk-abcdef123456 입니다\n".as_bytes())
            .unwrap();
        let written = String::from_utf8(out).unwrap();
        assert_eq!(written, "키는 [가림] 입니다\n");
    }
}
