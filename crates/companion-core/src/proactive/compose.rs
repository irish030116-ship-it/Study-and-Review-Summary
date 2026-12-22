//! 대화 모델로 먼저 건넬 말을 만든다. 사용자가 켰을 때만 쓴다.

use std::time::Duration;

use chrono::NaiveDateTime;

use super::Occasion;
use super::lines::describe_duration;
use crate::conversation::{PromptContext, Reply, ReplyParser, system_prompt};
use crate::error::{AppError, ErrorCode, Result};
use crate::korean::{similarity, with_josa};
use crate::llm::{ChatMessage, ChatRequest, LlmProvider, Role};
use crate::settings::Settings;

/// 급한 말이 아니라서 오래 기다릴 수 있지만, 응답 없는 서버를 끝없이 기다리지는 않는다.
const TIME_LIMIT: Duration = Duration::from_secs(30);
/// 먼저 거는 말이 이보다 길면 부담스럽다.
const MAX_CHARS: usize = 120;
/// 최근에 한 말과 이만큼 비슷하면 같은 말로 본다.
const TOO_SIMILAR: f32 = 0.7;

pub async fn compose(
    llm: &dyn LlmProvider,
    settings: &Settings,
    occasion: &Occasion,
    recent: &[String],
    now: NaiveDateTime,
) -> Result<Reply> {
    let request = ChatRequest {
        messages: vec![
            ChatMessage::new(
                Role::System,
                system_prompt(&PromptContext {
                    character: &settings.character,
                    now,
                    memories: &[],
                    can_remember: settings.memory.enabled,
                    screen_shared: false,
                }),
            ),
            ChatMessage::new(Role::User, situation(occasion, recent)),
        ],
        temperature: settings.llm.temperature,
        max_output_tokens: settings.llm.max_output_tokens,
        think: false,
    };
    let answer = tokio::time::timeout(TIME_LIMIT, llm.complete(&request))
        .await
        .map_err(|_| AppError::new(ErrorCode::LlmTimeout, "proactive line"))??;

    let mut parser = ReplyParser::default();
    parser.push(&answer);
    let (_, reply) = parser.finish();
    let unusable = |detail: &'static str| Err(AppError::new(ErrorCode::LlmBadResponse, detail));
    if reply.text.is_empty() {
        return unusable("empty proactive line");
    }
    if reply.text.chars().count() > MAX_CHARS {
        return unusable("proactive line is too long");
    }
    if recent
        .iter()
        .any(|said| similarity(said, &reply.text) >= TOO_SIMILAR)
    {
        return unusable("proactive line repeats a recent one");
    }
    Ok(reply)
}

fn situation(occasion: &Occasion, recent: &[String]) -> String {
    let mut text = format!(
        "(사용자의 말이 아니라 상황 설명이다. 이번에는 네가 먼저 말을 건다.)\n\
         사용자가 {app} {time} 넘게 쓰고 있다. 아는 것은 앱 이름과 시간뿐이다.\n\
         - 한두 문장으로 짧고 가볍게 말을 건넨다. 대답하지 않아도 되는 말이 좋다.\n\
         - 칭찬, 응원, 가벼운 휴식 권유, 시시콜콜한 이야기 중에서 하나만 고른다.\n\
         - 지켜보고 있었다는 느낌을 주거나 사용 시간을 따지지 않는다.\n\
         - 무엇을 하고 있는지 아는 척하지 않는다.\n",
        app = with_josa(&format!("'{}'", occasion.app.name), "을", "를"),
        time = describe_duration(occasion.used),
    );
    if !recent.is_empty() {
        text.push_str("- 최근에 한 말과 겹치지 않게 다른 이야기를 한다. 최근에 한 말:\n");
        for said in recent {
            text.push_str(&format!("  · {said}\n"));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use std::ops::ControlFlow;
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;
    use crate::activity::App;
    use crate::clock::now_local;
    use crate::emotion::Expression;
    use crate::llm::DeltaHandler;
    use crate::sync::lock;

    struct Canned {
        answer: String,
        asked: Mutex<Vec<ChatRequest>>,
    }

    #[async_trait]
    impl LlmProvider for Canned {
        async fn stream_chat(&self, request: &ChatRequest, on_delta: DeltaHandler<'_>) -> Result<()> {
            lock(&self.asked).push(request.clone());
            let ControlFlow::Continue(()) = on_delta(&self.answer) else {
                return Ok(());
            };
            Ok(())
        }

        async fn list_models(&self) -> Result<Vec<String>> {
            Ok(Vec::new())
        }
    }

    async fn ask(answer: &str, recent: &[String]) -> (Result<Reply>, String) {
        let llm = Canned {
            answer: answer.to_owned(),
            asked: Mutex::default(),
        };
        let occasion = Occasion {
            app: App::new("code.exe", "Visual Studio Code"),
            used: Duration::from_secs(65 * 60),
        };
        let reply = compose(&llm, &Settings::default(), &occasion, recent, now_local()).await;
        let asked = lock(&llm.asked)[0].messages[1].text.clone();
        (reply, asked)
    }

    #[tokio::test]
    async fn asks_the_model_for_a_short_new_line() {
        let recent = ["물 한 모금 어떠세요?".to_owned()];
        let (reply, asked) = ask(
            "{\"expression\":\"joy\",\"intensity\":0.5}\n오늘따라 손이 가벼워 보여요. 잠깐 스트레칭 어때요?",
            &recent,
        )
        .await;
        let reply = reply.unwrap();
        assert_eq!(reply.emotion.expression, Expression::Joy);
        assert_eq!(reply.text, "오늘따라 손이 가벼워 보여요. 잠깐 스트레칭 어때요?");
        assert!(asked.contains("Visual Studio Code") && asked.contains("한 시간 넘게"));
        assert!(asked.contains("물 한 모금 어떠세요?"));
    }

    #[tokio::test]
    async fn refuses_empty_long_or_repeated_lines() {
        let said = ["물 한 모금 마시고 오면 어떨까요?".to_owned()];
        for answer in [
            "",
            "{\"expression\":\"joy\",\"intensity\":0.5}\n",
            "물 한 모금 마시고 오면 어떨까요?",
            "물 한 모금 마시고 오는 건 어떨까요?",
            &"길다 ".repeat(MAX_CHARS),
        ] {
            let (reply, _) = ask(answer, &said).await;
            assert_eq!(reply.unwrap_err().code, ErrorCode::LlmBadResponse, "{answer}");
        }
    }
}
