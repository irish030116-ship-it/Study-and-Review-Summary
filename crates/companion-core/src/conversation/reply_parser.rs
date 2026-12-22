//! LLM 답변에서 표정과 대사를 나누는 스트리밍 해석기.
//!
//! 모델에게는 첫 줄에 표정 JSON을, 다음 줄부터 대사를 쓰라고 요청한다.
//!
//! ```text
//! {"expression":"joy","intensity":0.7}
//! 시험 끝나셨군요! 고생 많으셨어요.
//! ```
//!
//! 이 방식은 구조화 출력(`response_format`)을 지원하지 않는 로컬 모델에서도 쓸 수 있고,
//! 표정이 대사보다 먼저 도착해서 말하기 전에 얼굴이 바뀐다. 모델이 형식을 어기는 경우도
//! 흔하므로 다음을 모두 받아들인다.
//!
//! - 대사까지 JSON 하나에 담은 답: `{"expression":"joy","text":"안녕하세요"}`
//! - 코드 블록(```)으로 감싼 답, 앞에 붙은 `<think>` 구간
//! - 표정 없이 대사만 온 답(대사 내용으로 표정을 추정한다)

use serde_json::Value;

use crate::emotion::{Emotion, Expression};

/// 해석한 조각.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplyPiece {
    Emotion(Emotion),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// 첫 내용을 기다리는 중
    Start,
    /// `<think>` 안쪽(버린다)
    Thinking,
    /// `{`로 시작한 머리말을 모으는 중
    Header,
    /// JSON 안에 담긴 대사를 읽는 중
    JsonText,
    /// JSON 대사가 끝난 뒤의 나머지
    JsonTail,
    /// 일반 대사
    Body,
}

/// 이보다 길어지면 표정 머리말이 아니라 대사로 본다.
const MAX_HEADER_BYTES: usize = 600;
const TEXT_KEYS: [&str; 6] = ["text", "reply", "message", "content", "response", "대사"];
const THINK_TAGS: [(&str, &str); 2] = [("<think>", "</think>"), ("<thinking>", "</thinking>")];

pub struct ReplyParser {
    state: State,
    /// 아직 해석하지 못한 입력
    buffer: String,
    /// 뒤에 글자가 더 오면 함께 내보낼 공백. 답변 끝의 빈 줄을 버리기 위해 미룬다.
    held_space: String,
    at_line_start: bool,
    /// 표정 줄을 지운 뒤 그 줄의 나머지 공백과 줄바꿈도 지워야 하는지
    skip_line_end: bool,
    text: String,
    emotion: Option<Emotion>,
}

impl Default for ReplyParser {
    fn default() -> Self {
        Self {
            state: State::Start,
            buffer: String::new(),
            held_space: String::new(),
            at_line_start: true,
            skip_line_end: false,
            text: String::new(),
            emotion: None,
        }
    }
}

impl ReplyParser {
    pub fn push(&mut self, delta: &str) -> Vec<ReplyPiece> {
        self.buffer.push_str(delta);
        let mut out = Vec::new();
        while self.step(&mut out, false) {}
        out
    }

    /// 남은 내용을 마저 내보낸다. 표정이 없었다면 대사로 추정해서 마지막에 덧붙인다.
    pub fn finish(mut self) -> (Vec<ReplyPiece>, Reply) {
        let mut out = Vec::new();
        while self.step(&mut out, true) {}
        if self.state == State::JsonTail && self.emotion.is_none() {
            // {"text": "...", "expression": "joy"}처럼 표정이 뒤에 온 경우
            let tail = std::mem::take(&mut self.buffer);
            if let Some(emotion) = emotion_from_loose_text(&tail) {
                self.set_emotion(emotion, &mut out);
            }
        }
        if self.emotion.is_none() && !self.text.is_empty() {
            let guessed = infer_emotion(&self.text);
            self.set_emotion(guessed, &mut out);
        }
        let reply = Reply {
            text: self.text,
            emotion: self.emotion.unwrap_or_default(),
        };
        (out, reply)
    }

    /// 지금까지 내보낸 대사의 글자 수.
    pub fn text_chars(&self) -> usize {
        self.text.chars().count()
    }

    /// 한 단계 진행한다. 입력이 더 필요하면 `false`.
    fn step(&mut self, out: &mut Vec<ReplyPiece>, last: bool) -> bool {
        match self.state {
            State::Start => self.step_start(last),
            State::Thinking => self.step_thinking(),
            State::Header => self.step_header(out, last),
            State::JsonText => self.step_json_text(out, last),
            State::JsonTail => false,
            State::Body => self.step_body(out, last),
        }
    }

    fn step_start(&mut self, last: bool) -> bool {
        let trimmed = self
            .buffer
            .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if trimmed.is_empty() {
            self.buffer.clear();
            return false;
        }
        if trimmed.len() != self.buffer.len() {
            self.buffer = trimmed.to_owned();
        }
        if self.buffer.starts_with('{') {
            self.state = State::Header;
            return true;
        }
        for (open, _) in THINK_TAGS {
            if self.buffer.starts_with(open) {
                self.state = State::Thinking;
                return true;
            }
        }
        if self.buffer.starts_with("```") {
            // ```json 줄을 버리고 다음 줄부터 다시 본다.
            if let Some(end) = self.buffer.find('\n') {
                self.buffer.drain(..=end);
                return true;
            }
            if last {
                self.buffer.clear();
            }
            return false;
        }
        let may_become = |prefix: &str| prefix.starts_with(self.buffer.as_str());
        let undecided = may_become("```") || THINK_TAGS.iter().any(|(open, _)| may_become(open));
        if undecided && !last {
            return false;
        }
        self.state = State::Body;
        true
    }

    fn step_thinking(&mut self) -> bool {
        let end = THINK_TAGS
            .iter()
            .filter_map(|(_, close)| self.buffer.find(close).map(|at| at + close.len()))
            .min();
        match end {
            Some(end) => {
                self.buffer.drain(..end);
                self.state = State::Start;
                true
            }
            None => false,
        }
    }

    fn step_header(&mut self, out: &mut Vec<ReplyPiece>, last: bool) -> bool {
        match scan_object(&self.buffer) {
            Scan::TextValue {
                key_start,
                value_start,
            } => {
                let head = self.buffer[..key_start].to_owned();
                if let Some(emotion) = emotion_from_loose_text(&head) {
                    self.set_emotion(emotion, out);
                }
                self.buffer.drain(..value_start);
                self.state = State::JsonText;
                true
            }
            Scan::Complete { end } => {
                let object = self.buffer[..end].to_owned();
                let parsed = emotion_from_json(&object).or_else(|| emotion_from_loose_text(&object));
                if let Some(emotion) = parsed {
                    self.set_emotion(emotion, out);
                    self.buffer.drain(..end);
                }
                // 표정 정보가 아니면 그대로 대사로 다룬다.
                self.at_line_start = parsed.is_some();
                self.state = State::Body;
                true
            }
            Scan::Incomplete if last || self.buffer.len() > MAX_HEADER_BYTES => {
                self.at_line_start = false;
                self.state = State::Body;
                true
            }
            Scan::Incomplete => false,
        }
    }

    fn step_json_text(&mut self, out: &mut Vec<ReplyPiece>, last: bool) -> bool {
        let decoded = decode_json_string(&self.buffer, last);
        if !decoded.text.is_empty() {
            self.emit(&decoded.text, out);
        }
        self.buffer.drain(..decoded.consumed);
        if decoded.closed {
            self.state = State::JsonTail;
        }
        false
    }

    /// 줄 단위로 대사를 내보낸다. 줄 첫머리가 `{`나 코드 블록 표시이면 정체가 드러날 때까지 기다린다.
    fn step_body(&mut self, out: &mut Vec<ReplyPiece>, last: bool) -> bool {
        if self.skip_line_end {
            let rest = self.buffer.trim_start_matches([' ', '\t', '\r']);
            if !rest.is_empty() {
                self.skip_line_end = false;
            }
            self.buffer = rest.strip_prefix('\n').unwrap_or(rest).to_owned();
        }
        if self.buffer.is_empty() {
            return false;
        }
        if self.at_line_start {
            let lead = self.buffer.len() - self.buffer.trim_start_matches([' ', '\t']).len();
            let line = &self.buffer[lead..];
            if line.is_empty() && !last {
                return false;
            }
            if line.starts_with('{') {
                match scan_object(line) {
                    Scan::Complete { end } => {
                        if let Some(emotion) = emotion_from_json(&line[..end]) {
                            self.set_emotion(emotion, out);
                            self.buffer.drain(..lead + end);
                            self.skip_line_end = true;
                            return true;
                        }
                    }
                    Scan::Incomplete if !last && !line.contains('\n') && line.len() < 200 => return false,
                    _ => {}
                }
            } else if line.starts_with('`') {
                match line.find('\n') {
                    Some(end) if line.starts_with("```") => {
                        self.buffer.drain(..=lead + end);
                        return true;
                    }
                    None if line.starts_with("```") && last => {
                        self.buffer.clear();
                        return false;
                    }
                    None if !last && "```".starts_with(line) || line.starts_with("```") => return false,
                    _ => {}
                }
            }
        }
        match self.buffer.find('\n') {
            Some(end) => {
                let line: String = self.buffer.drain(..=end).collect();
                self.emit(&line, out);
                self.at_line_start = true;
                true
            }
            None => {
                let rest = std::mem::take(&mut self.buffer);
                self.emit(&rest, out);
                self.at_line_start = false;
                false
            }
        }
    }

    fn emit(&mut self, text: &str, out: &mut Vec<ReplyPiece>) {
        let text = if self.text.is_empty() {
            text.trim_start()
        } else {
            text
        };
        let body = text.trim_end();
        if body.is_empty() {
            if !self.text.is_empty() {
                self.held_space.push_str(text);
            }
            return;
        }
        let mut piece = std::mem::take(&mut self.held_space);
        piece.push_str(body);
        self.held_space.push_str(&text[body.len()..]);
        self.text.push_str(&piece);
        match out.last_mut() {
            Some(ReplyPiece::Text(previous)) => previous.push_str(&piece),
            _ => out.push(ReplyPiece::Text(piece)),
        }
    }

    fn set_emotion(&mut self, emotion: Emotion, out: &mut Vec<ReplyPiece>) {
        self.emotion = Some(emotion);
        out.push(ReplyPiece::Emotion(emotion));
    }
}

/// 해석을 마친 답변.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reply {
    pub text: String,
    pub emotion: Emotion,
}

#[derive(Debug, PartialEq, Eq)]
enum Scan {
    Incomplete,
    /// 객체가 닫힌 위치(닫는 괄호 다음)
    Complete {
        end: usize,
    },
    /// 대사 키를 찾음. 키가 시작하는 위치와, 값의 첫 글자 위치
    TextValue {
        key_start: usize,
        value_start: usize,
    },
}

/// `{`로 시작하는 문자열을 훑어 객체의 끝이나 대사 값의 시작을 찾는다.
fn scan_object(input: &str) -> Scan {
    let mut depth = 0_u32;
    let mut chars = input.char_indices().peekable();
    // 깊이 1에서 방금 읽은 문자열이 키인지 판단하기 위한 값
    let mut last_string: Option<(usize, String)> = None;
    let mut after_text_key: Option<usize> = None;
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => {
                if depth == 1
                    && let Some(key_start) = after_text_key
                {
                    return Scan::TextValue {
                        key_start,
                        value_start: at + 1,
                    };
                }
                let mut content = String::new();
                let mut closed = false;
                while let Some((_, inner)) = chars.next() {
                    match inner {
                        '\\' => {
                            if chars.next().is_none() {
                                return Scan::Incomplete;
                            }
                        }
                        '"' => {
                            closed = true;
                            break;
                        }
                        _ => content.push(inner),
                    }
                }
                if !closed {
                    return Scan::Incomplete;
                }
                last_string = Some((at, content));
            }
            ':' if depth == 1 => {
                after_text_key = last_string
                    .take()
                    .filter(|(_, key)| TEXT_KEYS.contains(&key.as_str()))
                    .map(|(key_start, _)| key_start);
            }
            '{' | '[' => depth += 1,
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Scan::Complete {
                        end: at + c.len_utf8(),
                    };
                }
            }
            ',' => {
                after_text_key = None;
                last_string = None;
            }
            _ => {}
        }
    }
    Scan::Incomplete
}

fn emotion_from_json(object: &str) -> Option<Emotion> {
    let value: Value = serde_json::from_str(object).ok()?;
    let name = ["expression", "emotion", "표정"]
        .iter()
        .find_map(|key| value[key].as_str())?;
    let expression = Expression::parse_lenient(name)?;
    let intensity = match &value["intensity"] {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    Some(Emotion::new(expression, intensity.unwrap_or(0.5) as f32))
}

/// 형식이 조금 깨진 JSON에서 표정과 강도만 찾는다.
fn emotion_from_loose_text(text: &str) -> Option<Emotion> {
    use regex::Regex;
    use std::sync::LazyLock;
    static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"["']?(?:expression|emotion|표정)["']?\s*[:=]\s*["']?([\p{L}_]+)"#)
            .expect("고정된 정규식")
    });
    static INTENSITY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"["']?(?:intensity|강도)["']?\s*[:=]\s*["']?([0-9]*\.?[0-9]+)"#).expect("고정된 정규식")
    });
    let expression = Expression::parse_lenient(EXPRESSION.captures(text)?.get(1)?.as_str())?;
    let intensity = INTENSITY
        .captures(text)
        .and_then(|captures| captures[1].parse::<f32>().ok())
        .unwrap_or(0.5);
    Some(Emotion::new(expression, intensity))
}

struct Decoded {
    text: String,
    consumed: usize,
    closed: bool,
}

/// JSON 문자열 안쪽을 풀어 쓴다. 이스케이프가 중간에 잘렸으면 거기서 멈추고 다음 조각을 기다린다.
fn decode_json_string(input: &str, last: bool) -> Decoded {
    let mut text = String::new();
    let mut rest = input;
    let mut closed = false;
    while let Some(c) = rest.chars().next() {
        if c == '"' {
            rest = &rest[1..];
            closed = true;
            break;
        }
        if c != '\\' {
            text.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        match decode_escape(rest) {
            Some((decoded, length)) => {
                text.push(decoded);
                rest = &rest[length..];
            }
            None if last => {
                rest = "";
                break;
            }
            None => break,
        }
    }
    Decoded {
        text,
        consumed: input.len() - rest.len(),
        closed,
    }
}

/// `\`로 시작하는 이스케이프 하나를 푼다. 아직 다 오지 않았으면 `None`.
fn decode_escape(input: &str) -> Option<(char, usize)> {
    let kind = input[1..].chars().next()?;
    let simple = match kind {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'b' | 'f' => ' ',
        'u' => return decode_unicode(input),
        other => other,
    };
    Some((simple, 1 + kind.len_utf8()))
}

fn decode_unicode(input: &str) -> Option<(char, usize)> {
    let unit = |at: usize| -> Option<u32> { u32::from_str_radix(input.get(at..at + 4)?, 16).ok() };
    if input.len() < 6 {
        return None;
    }
    let first = unit(2).unwrap_or(0xfffd);
    if !(0xd800..0xdc00).contains(&first) {
        return Some((char::from_u32(first).unwrap_or('\u{fffd}'), 6));
    }
    // 이모지처럼 두 개로 나뉜 문자
    if input.len() < 12 {
        return None;
    }
    let second = if input[6..].starts_with("\\u") {
        unit(8)
    } else {
        None
    };
    match second {
        Some(low) if (0xdc00..0xe000).contains(&low) => {
            let code = 0x10000 + ((first - 0xd800) << 10) + (low - 0xdc00);
            Some((char::from_u32(code).unwrap_or('\u{fffd}'), 12))
        }
        _ => Some(('\u{fffd}', 6)),
    }
}

/// 모델이 표정을 알려 주지 않았을 때 대사로 추정한다.
pub fn infer_emotion(text: &str) -> Emotion {
    const CUES: [(Expression, &[&str]); 5] = [
        (
            Expression::Shy,
            &["부끄", "쑥스", "민망", "칭찬해 주셔서", "칭찬 고마"],
        ),
        (
            Expression::Worry,
            &[
                "걱정",
                "힘드",
                "힘들",
                "아프",
                "죄송",
                "미안",
                "안타",
                "속상",
                "조심하",
            ],
        ),
        (
            Expression::Surprise,
            &["우와", "세상에", "헉", "정말요?", "놀라", "깜짝"],
        ),
        (Expression::Sleepy, &["졸려", "졸리", "하암", "졸음"]),
        (
            Expression::Joy,
            &[
                "축하", "기뻐", "기쁘", "다행", "신나", "잘됐", "멋져", "반가", "최고", "하하", "ㅎㅎ",
            ],
        ),
    ];
    CUES.iter()
        .map(|(expression, cues)| {
            (
                *expression,
                cues.iter().filter(|cue| text.contains(**cue)).count(),
            )
        })
        .filter(|(_, count)| *count > 0)
        // 같은 개수면 앞에 적은 표정을 고른다.
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .map_or(Emotion::NEUTRAL, |(expression, _)| Emotion::new(expression, 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 입력을 `size`글자씩 잘라 넣고, 이어 붙인 대사와 최종 결과를 확인한다.
    fn run(input: &str, size: usize) -> (Vec<ReplyPiece>, Reply) {
        let mut parser = ReplyParser::default();
        let mut pieces = Vec::new();
        let chars: Vec<char> = input.chars().collect();
        for chunk in chars.chunks(size) {
            pieces.extend(parser.push(&chunk.iter().collect::<String>()));
        }
        let (rest, reply) = parser.finish();
        pieces.extend(rest);
        let joined: String = pieces
            .iter()
            .filter_map(|piece| match piece {
                ReplyPiece::Text(text) => Some(text.as_str()),
                ReplyPiece::Emotion(_) => None,
            })
            .collect();
        assert_eq!(
            joined, reply.text,
            "내보낸 조각과 최종 대사가 다르다 (조각 크기 {size})"
        );
        (pieces, reply)
    }

    /// 어떻게 잘려 와도 결과가 같아야 한다.
    fn check(input: &str, text: &str, expression: Expression, intensity: f32) {
        for size in 1..=input.chars().count().max(1) {
            let (_, reply) = run(input, size);
            assert_eq!(reply.text, text, "조각 크기 {size}");
            assert_eq!(
                reply.emotion,
                Emotion::new(expression, intensity),
                "조각 크기 {size}"
            );
        }
    }

    #[test]
    fn header_line_then_text() {
        check(
            "{\"expression\":\"joy\",\"intensity\":0.7}\n시험 끝나셨군요!\n고생 많으셨어요.\n",
            "시험 끝나셨군요!\n고생 많으셨어요.",
            Expression::Joy,
            0.7,
        );
    }

    #[test]
    fn emotion_arrives_before_first_text() {
        let (pieces, _) = run("{\"expression\":\"surprise\",\"intensity\":1}\n와!", 3);
        assert!(matches!(pieces[0], ReplyPiece::Emotion(e) if e.expression == Expression::Surprise));
        assert!(matches!(pieces[1], ReplyPiece::Text(_)));
    }

    #[test]
    fn whole_reply_inside_json() {
        check(
            r#"{"expression":"shy","intensity":0.6,"text":"그렇게 말씀하시면\n부끄러워요 \ud83d\ude33 \"진짜\"로요"}"#,
            "그렇게 말씀하시면\n부끄러워요 😳 \"진짜\"로요",
            Expression::Shy,
            0.6,
        );
    }

    #[test]
    fn emotion_after_text_in_json() {
        check(
            r#"{"text": "조금 걱정돼요", "expression": "worry", "intensity": 0.4}"#,
            "조금 걱정돼요",
            Expression::Worry,
            0.4,
        );
    }

    #[test]
    fn thinking_and_code_fences_are_removed() {
        check(
            "<think>\n사용자가 {인사}했다.\n</think>\n\n```json\n{\"expression\":\"joy\",\"intensity\":0.5}\n```\n안녕하세요!",
            "안녕하세요!",
            Expression::Joy,
            0.5,
        );
    }

    #[test]
    fn same_line_and_korean_header() {
        check(
            "{\"표정\": \"기쁨\", \"intensity\": \"0.9\"} 반가워요!",
            "반가워요!",
            Expression::Joy,
            0.9,
        );
    }

    #[test]
    fn slightly_broken_header() {
        check(
            "{expression: joy, intensity: 0.8}\n좋아요",
            "좋아요",
            Expression::Joy,
            0.8,
        );
    }

    #[test]
    fn plain_text_gets_inferred_emotion() {
        check(
            "축하드려요! 정말 잘됐네요.",
            "축하드려요! 정말 잘됐네요.",
            Expression::Joy,
            0.5,
        );
        check("네, 알겠습니다.", "네, 알겠습니다.", Expression::Neutral, 0.3);
    }

    #[test]
    fn repeated_header_changes_expression_midway() {
        let input = "{\"expression\":\"surprise\",\"intensity\":0.8}\n정말요?\n{\"expression\":\"joy\",\"intensity\":0.6}\n축하해요!";
        check(input, "정말요?\n축하해요!", Expression::Joy, 0.6);
        let (pieces, _) = run(input, 1);
        let emotions = pieces
            .iter()
            .filter(|p| matches!(p, ReplyPiece::Emotion(_)))
            .count();
        assert_eq!(emotions, 2);
    }

    #[test]
    fn braces_in_dialogue_are_not_lost() {
        check(
            "{이건 그냥 말이에요}",
            "{이건 그냥 말이에요}",
            Expression::Neutral,
            0.3,
        );
        check(
            "코드는 if (a) { b } 예요",
            "코드는 if (a) { b } 예요",
            Expression::Neutral,
            0.3,
        );
    }

    #[test]
    fn unknown_expression_does_not_hide_text() {
        let (_, reply) = run("{\"expression\":\"춤추기\",\"intensity\":0.7}\n신나요!", 4);
        assert!(reply.text.contains("신나요!"));
    }

    #[test]
    fn empty_output() {
        check("", "", Expression::Neutral, 0.3);
        check("  \n ", "", Expression::Neutral, 0.3);
        check("<think>끝나지 않은 생각", "", Expression::Neutral, 0.3);
    }
}
