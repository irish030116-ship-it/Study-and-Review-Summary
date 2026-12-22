//! 서버 없이 정해진 말로 답하는 체험 모드.
//!
//! API 키나 로컬 모델이 없어도 말풍선, 표정, 음성이 어떻게 움직이는지 볼 수 있게 한다.
//! 진짜 모델과 같은 형식(표정 JSON + 대사)을 조금씩 내보내므로 전체 흐름이 똑같이 실행된다.

use std::time::Duration;

use async_trait::async_trait;

use super::{ChatRequest, DeltaHandler, LlmProvider, Role};
use crate::emotion::Expression;
use crate::error::Result;

const TYPING_DELAY: Duration = Duration::from_millis(28);

pub struct DemoLlm {
    casual: bool,
    delay: Duration,
}

struct Rule {
    cues: &'static [&'static str],
    expression: Expression,
    intensity: f32,
    polite: &'static str,
    casual: &'static str,
}

const RULES: &[Rule] = &[
    Rule {
        cues: &["고마", "감사", "귀여", "귀엽", "예쁘", "좋아해", "최고"],
        expression: Expression::Shy,
        intensity: 0.8,
        polite: "그렇게 말씀해 주시니 조금 부끄럽네요. 그래도 정말 기뻐요.",
        casual: "그렇게 말해 주니까 조금 부끄럽다. 그래도 진짜 기뻐.",
    },
    Rule {
        cues: &["힘들", "우울", "속상", "아파", "걱정", "불안", "지쳤"],
        expression: Expression::Worry,
        intensity: 0.7,
        polite: "그런 일이 있으셨군요. 마음 편하실 때 조금 더 들려주세요.",
        casual: "그런 일이 있었구나. 마음 편할 때 조금 더 들려줘.",
    },
    Rule {
        cues: &["졸려", "졸리", "피곤", "잠이", "하품"],
        expression: Expression::Sleepy,
        intensity: 0.7,
        polite: "하암, 저도 같이 졸려지네요. 잠깐 눈을 붙이셔도 좋겠어요.",
        casual: "하암, 나도 같이 졸려진다. 잠깐 눈 붙여도 좋겠어.",
    },
    Rule {
        cues: &["대박", "깜짝", "놀라", "헐", "세상에"],
        expression: Expression::Surprise,
        intensity: 0.9,
        polite: "앗, 정말요? 무슨 일인지 더 듣고 싶어요!",
        casual: "앗, 진짜? 무슨 일인지 더 듣고 싶어!",
    },
    Rule {
        cues: &["안녕", "반가", "기뻐", "성공", "합격", "신나", "끝났"],
        expression: Expression::Joy,
        intensity: 0.7,
        polite: "반가워요! 이렇게 이야기 나누니까 좋네요.",
        casual: "반가워! 이렇게 이야기하니까 좋다.",
    },
];

const FALLBACK: Rule = Rule {
    cues: &[],
    expression: Expression::Neutral,
    intensity: 0.4,
    polite: "지금은 체험 모드라서 정해진 말만 할 수 있어요. 설정에서 대화 모델을 연결하면 제대로 이야기할 수 있어요.",
    casual: "지금은 체험 모드라서 정해진 말만 할 수 있어. 설정에서 대화 모델을 연결하면 제대로 이야기할 수 있어.",
};

impl DemoLlm {
    pub fn new(casual: bool) -> Self {
        Self {
            casual,
            delay: TYPING_DELAY,
        }
    }

    fn reply(&self, user_text: &str) -> String {
        let rule = RULES
            .iter()
            .find(|rule| rule.cues.iter().any(|cue| user_text.contains(cue)))
            .unwrap_or(&FALLBACK);
        let line = if self.casual { rule.casual } else { rule.polite };
        format!(
            "{{\"expression\":\"{}\",\"intensity\":{}}}\n{line}",
            rule.expression.as_str(),
            rule.intensity
        )
    }
}

#[async_trait]
impl LlmProvider for DemoLlm {
    async fn stream_chat(&self, request: &ChatRequest, on_delta: DeltaHandler<'_>) -> Result<()> {
        let user_text = request
            .messages
            .iter()
            .rev()
            .find(|message| message.role == Role::User)
            .map_or("", |message| message.text.as_str());
        let reply = self.reply(user_text);
        let (header, line) = reply.split_once('\n').unwrap_or(("", &reply));
        if on_delta(&format!("{header}\n")).is_break() {
            return Ok(());
        }
        let chars: Vec<char> = line.chars().collect();
        for piece in chars.chunks(2) {
            tokio::time::sleep(self.delay).await;
            if on_delta(&piece.iter().collect::<String>()).is_break() {
                return Ok(());
            }
        }
        Ok(())
    }

    async fn list_models(&self) -> Result<Vec<String>> {
        Ok(vec!["demo".into()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::ReplyParser;
    use crate::llm::ChatMessage;

    async fn ask(casual: bool, text: &str) -> crate::conversation::Reply {
        let llm = DemoLlm {
            casual,
            delay: Duration::ZERO,
        };
        let request = ChatRequest {
            messages: vec![ChatMessage::new(Role::User, text)],
            temperature: None,
            max_output_tokens: None,
            think: false,
        };
        let raw = llm.complete(&request).await.unwrap();
        let mut parser = ReplyParser::default();
        parser.push(&raw);
        parser.finish().1
    }

    #[tokio::test]
    async fn shows_every_expression() {
        for (text, expected) in [
            ("안녕!", Expression::Joy),
            ("너 정말 귀엽다", Expression::Shy),
            ("오늘 너무 힘들었어", Expression::Worry),
            ("졸려", Expression::Sleepy),
            ("대박 사건이야", Expression::Surprise),
            ("2 더하기 2는?", Expression::Neutral),
        ] {
            assert_eq!(ask(false, text).await.emotion.expression, expected, "{text}");
        }
    }

    #[tokio::test]
    async fn follows_speech_style() {
        assert!(ask(false, "안녕").await.text.contains("요"));
        assert!(!ask(true, "안녕").await.text.contains("요"));
    }
}
