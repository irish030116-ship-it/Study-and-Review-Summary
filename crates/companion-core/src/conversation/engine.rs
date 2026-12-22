use std::ops::ControlFlow;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::NaiveDateTime;
use futures_util::FutureExt;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use super::prompt::{PromptContext, history_messages, system_prompt};
use super::reply_parser::{Reply, ReplyParser, ReplyPiece};
use crate::emotion::Emotion;
use crate::error::{AppError, ErrorCode, ErrorPayload, Result};
use crate::llm::{ChatImage, ChatMessage, ChatRequest, LlmProvider, Role};
use crate::settings::{Settings, TtsProviderKind};
use crate::storage::{Database, MessageOrigin, NewMessage};
use crate::sync::lock;

/// 프롬프트에 담는 지난 대화의 한도.
const HISTORY_MESSAGES: u32 = 24;
const HISTORY_CHARS: usize = 5000;
/// 모델이 멈추지 않고 계속 쓰는 경우를 막는 한도.
const MAX_REPLY_CHARS: usize = 1500;
const MAX_INPUT_CHARS: usize = 4000;

/// 화면에 전달하는 대화 진행 상황.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum TurnEvent {
    /// 답변을 준비하기 시작했다.
    Started {
        turn_id: u64,
        origin: MessageOrigin,
    },
    /// 표정이 정해졌다. 한 답변에서 여러 번 올 수 있다.
    Emotion {
        turn_id: u64,
        emotion: Emotion,
    },
    /// 말풍선에 이어 붙일 글자.
    Text {
        turn_id: u64,
        delta: String,
    },
    Completed {
        turn_id: u64,
        text: String,
        emotion: Emotion,
        /// 소리 내어 읽을지
        speak: bool,
        /// 답변 도중에 끊겼다면 그 이유
        interrupted: Option<ErrorPayload>,
    },
    Failed {
        turn_id: u64,
        error: ErrorPayload,
    },
    Cancelled {
        turn_id: u64,
    },
}

/// 진행 상황을 받는 쪽(화면).
pub trait TurnSink: Send + Sync {
    fn emit(&self, event: TurnEvent);
}

/// 사용자의 한 마디.
#[derive(Debug, Clone, Default)]
pub struct UserInput {
    pub text: String,
    /// 사용자가 직접 보내기를 누른 화면 이미지
    pub screen: Option<ChatImage>,
}

/// 한 번의 대화에 쓰는 환경. 대화 도중 설정이 바뀌어도 시작할 때의 값을 쓴다.
pub struct TurnContext<'a> {
    pub settings: &'a Settings,
    pub llm: &'a dyn LlmProvider,
    pub now: NaiveDateTime,
    /// 이번 말과 관련 있는 기억
    pub memories: &'a [String],
}

/// 대화는 한 번에 하나씩 진행한다. 사용자가 새로 말하면 하던 답을 멈추고 새 말에 답한다.
pub struct ConversationEngine {
    db: Arc<Database>,
    next_turn: AtomicU64,
    /// 가장 최근에 시작한 답변을 멈추는 신호
    current: Mutex<CancellationToken>,
    /// 앞선 답변이 정리된 다음에 새 답변을 시작하게 한다.
    running: tokio::sync::Mutex<()>,
}

impl ConversationEngine {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            next_turn: AtomicU64::new(1),
            current: Mutex::default(),
            running: tokio::sync::Mutex::default(),
        }
    }

    /// 답변하는 중인지. 캐릭터가 먼저 말을 걸어도 되는지 판단할 때 쓴다.
    pub fn is_busy(&self) -> bool {
        self.running.try_lock().is_err()
    }

    /// 하고 있던 답변을 멈춘다.
    pub fn cancel(&self) {
        lock(&self.current).cancel();
    }

    fn begin(&self, origin: MessageOrigin, sink: &dyn TurnSink) -> u64 {
        let turn_id = self.next_turn.fetch_add(1, Ordering::Relaxed);
        sink.emit(TurnEvent::Started { turn_id, origin });
        turn_id
    }

    /// 사용자의 말에 답한다. 오류는 모두 이벤트로 알리고, 끝까지 답했으면 그 답을 돌려준다.
    pub async fn respond(
        &self,
        input: UserInput,
        context: &TurnContext<'_>,
        sink: &dyn TurnSink,
    ) -> Option<Reply> {
        let cancel = CancellationToken::new();
        std::mem::replace(&mut *lock(&self.current), cancel.clone()).cancel();
        let _running = self.running.lock().await;

        let turn_id = self.begin(MessageOrigin::Chat, sink);
        let turn = self.run_turn(turn_id, input, context, sink, &cancel);
        // 모델 어댑터에 버그가 있어도 화면이 "생각 중"에 멈춰 있지 않게 한다.
        AssertUnwindSafe(turn).catch_unwind().await.unwrap_or_else(|_| {
            fail(sink, turn_id, AppError::internal("panic during a turn"));
            None
        })
    }

    /// 대화를 시작할 수 없을 때(설정 오류 등) 이유를 화면에 알린다.
    pub fn reject(&self, error: AppError, sink: &dyn TurnSink) {
        self.cancel();
        let turn_id = self.begin(MessageOrigin::Chat, sink);
        fail(sink, turn_id, error);
    }

    async fn run_turn(
        &self,
        turn_id: u64,
        input: UserInput,
        context: &TurnContext<'_>,
        sink: &dyn TurnSink,
        cancel: &CancellationToken,
    ) -> Option<Reply> {
        let request = match self.build_request(&input, context) {
            Ok(request) => request,
            Err(error) => {
                fail(sink, turn_id, error);
                return None;
            }
        };

        let mut parser = ReplyParser::default();
        let mut on_delta = |delta: &str| {
            forward(turn_id, parser.push(delta), sink);
            if parser.text_chars() > MAX_REPLY_CHARS {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        let outcome = tokio::select! {
            biased;
            () = cancel.cancelled() => None,
            result = context.llm.stream_chat(&request, &mut on_delta) => Some(result),
        };

        let (rest, reply) = parser.finish();
        forward(turn_id, rest, sink);
        let interrupted = match outcome {
            None => {
                // 이미 보여 준 말은 다음 대화에서 앞뒤가 맞도록 기록에 남긴다.
                self.save_reply(&reply, MessageOrigin::Chat);
                sink.emit(TurnEvent::Cancelled { turn_id });
                return None;
            }
            Some(Ok(())) if reply.text.is_empty() => {
                fail(
                    sink,
                    turn_id,
                    AppError::new(ErrorCode::LlmBadResponse, "empty reply"),
                );
                return None;
            }
            Some(Ok(())) => None,
            Some(Err(error)) if reply.text.is_empty() => {
                fail(sink, turn_id, error);
                return None;
            }
            Some(Err(error)) => {
                tracing::warn!(turn_id, %error, "답변이 중간에 끊겼습니다");
                Some(ErrorPayload::from(error))
            }
        };
        self.save_reply(&reply, MessageOrigin::Chat);
        sink.emit(TurnEvent::Completed {
            turn_id,
            text: reply.text.clone(),
            emotion: reply.emotion,
            speak: context.settings.tts.provider != TtsProviderKind::Off,
            interrupted,
        });
        Some(reply)
    }

    /// 캐릭터가 먼저 하는 말을 보여 주고 기록한다. 대화 중이면 끼어들지 않고 `false`를 돌려준다.
    pub fn announce(&self, reply: &Reply, speak: bool, sink: &dyn TurnSink) -> bool {
        let Ok(_running) = self.running.try_lock() else {
            return false;
        };
        let turn_id = self.begin(MessageOrigin::Proactive, sink);
        sink.emit(TurnEvent::Emotion {
            turn_id,
            emotion: reply.emotion,
        });
        self.save_reply(reply, MessageOrigin::Proactive);
        sink.emit(TurnEvent::Completed {
            turn_id,
            text: reply.text.clone(),
            emotion: reply.emotion,
            speak,
            interrupted: None,
        });
        true
    }

    fn build_request(&self, input: &UserInput, context: &TurnContext<'_>) -> Result<ChatRequest> {
        let text = input.text.trim();
        if text.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidInput, "empty message"));
        }
        if text.chars().count() > MAX_INPUT_CHARS {
            return Err(AppError::new(ErrorCode::InvalidInput, "message too long"));
        }
        // 저장에 실패해도 대화는 이어 간다.
        if let Err(error) = self.db.append_message(&NewMessage::user(text)) {
            tracing::warn!(%error, "사용자 말을 저장하지 못했습니다");
        }
        let history = self.db.recent_messages(HISTORY_MESSAGES).unwrap_or_default();
        let mut messages = vec![ChatMessage::new(
            Role::System,
            system_prompt(&PromptContext {
                character: &context.settings.character,
                now: context.now,
                memories: context.memories,
                can_remember: context.settings.memory.enabled,
                screen_shared: input.screen.is_some(),
            }),
        )];
        messages.extend(history_messages(&history, HISTORY_CHARS));
        match messages.last_mut() {
            Some(last) if last.role == Role::User => last.image.clone_from(&input.screen),
            _ => messages.push(ChatMessage {
                role: Role::User,
                text: text.to_owned(),
                image: input.screen.clone(),
            }),
        }
        Ok(ChatRequest {
            messages,
            temperature: context.settings.llm.temperature,
            max_output_tokens: context.settings.llm.max_output_tokens,
            think: context.settings.llm.think,
        })
    }

    fn save_reply(&self, reply: &Reply, origin: MessageOrigin) {
        if reply.text.is_empty() {
            return;
        }
        let message = NewMessage::assistant(&reply.text, reply.emotion, origin);
        if let Err(error) = self.db.append_message(&message) {
            tracing::warn!(%error, "캐릭터의 말을 저장하지 못했습니다");
        }
    }
}

fn forward(turn_id: u64, pieces: Vec<ReplyPiece>, sink: &dyn TurnSink) {
    for piece in pieces {
        sink.emit(match piece {
            ReplyPiece::Emotion(emotion) => TurnEvent::Emotion { turn_id, emotion },
            ReplyPiece::Text(delta) => TurnEvent::Text { turn_id, delta },
        });
    }
}

fn fail(sink: &dyn TurnSink, turn_id: u64, error: AppError) {
    tracing::warn!(turn_id, %error, "답변하지 못했습니다");
    sink.emit(TurnEvent::Failed {
        turn_id,
        error: error.into(),
    });
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;
    use crate::clock::now_local;
    use crate::emotion::Expression;
    use crate::llm::DeltaHandler;
    use crate::storage::MessageRole;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<TurnEvent>>);

    impl TurnSink for Recorder {
        fn emit(&self, event: TurnEvent) {
            lock(&self.0).push(event);
        }
    }

    impl Recorder {
        fn events(&self) -> Vec<TurnEvent> {
            lock(&self.0).clone()
        }

        fn last(&self) -> TurnEvent {
            self.events().last().cloned().unwrap()
        }

        fn text(&self) -> String {
            self.events()
                .iter()
                .filter_map(|event| match event {
                    TurnEvent::Text { delta, .. } => Some(delta.as_str()),
                    _ => None,
                })
                .collect()
        }
    }

    /// 정해진 조각을 내보내고, 필요하면 오류로 끝나거나 영원히 멈추는 가짜 모델.
    #[derive(Default)]
    struct ScriptedLlm {
        pieces: Vec<&'static str>,
        error: Option<ErrorCode>,
        hang: bool,
        panic: bool,
        seen: Mutex<Vec<ChatRequest>>,
    }

    #[async_trait]
    impl LlmProvider for ScriptedLlm {
        async fn stream_chat(&self, request: &ChatRequest, on_delta: DeltaHandler<'_>) -> Result<()> {
            lock(&self.seen).push(request.clone());
            for piece in &self.pieces {
                if on_delta(piece).is_break() {
                    return Ok(());
                }
            }
            assert!(!self.panic, "어댑터 버그");
            if self.hang {
                std::future::pending::<()>().await;
            }
            match self.error {
                Some(code) => Err(code.into()),
                None => Ok(()),
            }
        }

        async fn list_models(&self) -> Result<Vec<String>> {
            Ok(Vec::new())
        }
    }

    struct Fixture {
        db: Arc<Database>,
        engine: ConversationEngine,
        settings: Settings,
        sink: Recorder,
    }

    impl Fixture {
        fn new() -> Self {
            let db = Arc::new(Database::open_in_memory().unwrap());
            Self {
                engine: ConversationEngine::new(db.clone()),
                db,
                settings: Settings::default(),
                sink: Recorder::default(),
            }
        }

        async fn say(&self, text: &str, llm: &ScriptedLlm) -> Option<Reply> {
            self.say_with(text, llm, &[]).await
        }

        async fn say_with(&self, text: &str, llm: &ScriptedLlm, memories: &[String]) -> Option<Reply> {
            let context = TurnContext {
                settings: &self.settings,
                llm,
                now: now_local(),
                memories,
            };
            let input = UserInput {
                text: text.into(),
                screen: None,
            };
            self.engine.respond(input, &context, &self.sink).await
        }
    }

    fn joyful() -> ScriptedLlm {
        ScriptedLlm {
            pieces: vec![
                "{\"expression\":\"joy\",",
                "\"intensity\":0.7}\n",
                "반가",
                "워요!",
            ],
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn streams_emotion_then_text_and_saves_both_sides() {
        let fixture = Fixture::new();
        let reply = fixture.say("안녕", &joyful()).await.unwrap();
        assert_eq!(reply.text, "반가워요!");

        let events = fixture.sink.events();
        assert!(matches!(events[0], TurnEvent::Started { .. }));
        assert!(
            matches!(events[1], TurnEvent::Emotion { emotion, .. } if emotion.expression == Expression::Joy)
        );
        assert!(matches!(events[2], TurnEvent::Text { .. }));
        assert_eq!(fixture.sink.text(), "반가워요!");
        assert!(matches!(
            fixture.sink.last(),
            TurnEvent::Completed {
                speak: true,
                interrupted: None,
                ..
            }
        ));

        let saved = fixture.db.recent_messages(10).unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].role, MessageRole::User);
        assert_eq!(saved[1].emotion.unwrap().expression, Expression::Joy);
    }

    #[tokio::test]
    async fn request_contains_history_and_only_given_memories() {
        let fixture = Fixture::new();
        let llm = joyful();
        fixture.say("첫 번째 말", &llm).await;
        let memories = vec!["(취향) 매운 음식을 못 먹는다".to_owned()];
        fixture.say_with("두 번째 말", &llm, &memories).await;

        let requests = lock(&llm.seen);
        let second = &requests[1].messages;
        assert_eq!(second[0].role, Role::System);
        assert!(second[0].text.contains("매운 음식을 못 먹는다"));
        assert_eq!(second[1].text, "첫 번째 말");
        assert_eq!(second.last().unwrap().text, "두 번째 말");
        assert!(!requests[0].messages[0].text.contains("매운"));
    }

    #[tokio::test]
    async fn failure_is_reported_in_korean_and_next_turn_works() {
        let fixture = Fixture::new();
        let broken = ScriptedLlm {
            error: Some(ErrorCode::LlmUnreachable),
            ..Default::default()
        };
        assert!(fixture.say("안녕", &broken).await.is_none());
        let TurnEvent::Failed { error, .. } = fixture.sink.last() else {
            panic!("실패 이벤트가 와야 한다");
        };
        assert!(error.message.contains("연결하지 못했어요"));

        assert!(fixture.say("다시 안녕", &joyful()).await.is_some());
    }

    #[tokio::test]
    async fn partial_answer_is_kept_when_connection_drops() {
        let fixture = Fixture::new();
        let llm = ScriptedLlm {
            pieces: vec!["{\"expression\":\"joy\",\"intensity\":0.5}\n", "그러니까"],
            error: Some(ErrorCode::LlmTimeout),
            ..Default::default()
        };
        fixture.say("안녕", &llm).await;
        let TurnEvent::Completed {
            text, interrupted, ..
        } = fixture.sink.last()
        else {
            panic!("받은 만큼은 보여 줘야 한다");
        };
        assert_eq!(text, "그러니까");
        assert_eq!(interrupted.unwrap().code, ErrorCode::LlmTimeout);
    }

    fn endless() -> ScriptedLlm {
        ScriptedLlm {
            pieces: vec!["{\"expression\":\"joy\",\"intensity\":0.5}\n", "음, "],
            hang: true,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn cancelling_stops_immediately() {
        let fixture = Fixture::new();
        let llm = endless();
        let (reply, ()) = tokio::join!(fixture.say("길게 말해 줘", &llm), async {
            tokio::task::yield_now().await;
            assert!(fixture.engine.is_busy());
            fixture.engine.cancel();
        });
        assert!(reply.is_none());
        assert!(matches!(fixture.sink.last(), TurnEvent::Cancelled { .. }));
        assert!(!fixture.engine.is_busy());
    }

    #[tokio::test]
    async fn new_message_replaces_the_running_one_in_order() {
        let fixture = Fixture::new();
        let (slow, quick) = (endless(), joyful());
        let (first, second) = tokio::join!(fixture.say("첫 번째 말", &slow), async {
            tokio::task::yield_now().await;
            fixture.say("두 번째 말", &quick).await
        });
        assert!(first.is_none());
        assert_eq!(second.unwrap().text, "반가워요!");

        let events = fixture.sink.events();
        let cancelled = events
            .iter()
            .position(|event| matches!(event, TurnEvent::Cancelled { turn_id: 1 }));
        let restarted = events
            .iter()
            .position(|event| matches!(event, TurnEvent::Started { turn_id: 2, .. }));
        assert!(cancelled.unwrap() < restarted.unwrap());
        let saved: Vec<String> = fixture
            .db
            .recent_messages(10)
            .unwrap()
            .into_iter()
            .map(|message| message.content)
            .collect();
        assert_eq!(saved, ["첫 번째 말", "음,", "두 번째 말", "반가워요!"]);
    }

    #[tokio::test]
    async fn panicking_provider_becomes_an_error_message() {
        let fixture = Fixture::new();
        let broken = ScriptedLlm {
            panic: true,
            ..Default::default()
        };
        assert!(fixture.say("안녕", &broken).await.is_none());
        assert!(matches!(
            fixture.sink.last(),
            TurnEvent::Failed { error, .. } if error.code == ErrorCode::Internal
        ));
        assert!(fixture.say("다시 안녕", &joyful()).await.is_some());
    }

    #[tokio::test]
    async fn runaway_reply_is_cut() {
        let fixture = Fixture::new();
        let llm = ScriptedLlm {
            pieces: vec!["아주 긴 말을 계속해요. "; 1000],
            ..Default::default()
        };
        let reply = fixture.say("안녕", &llm).await.unwrap();
        assert!(reply.text.chars().count() < MAX_REPLY_CHARS + 100);
    }

    #[tokio::test]
    async fn blank_input_and_empty_output_do_not_crash() {
        let fixture = Fixture::new();
        fixture.say("   ", &joyful()).await;
        assert!(matches!(
            fixture.sink.last(),
            TurnEvent::Failed { error, .. } if error.code == ErrorCode::InvalidInput
        ));
        fixture.say("안녕", &ScriptedLlm::default()).await;
        assert!(matches!(
            fixture.sink.last(),
            TurnEvent::Failed { error, .. } if error.code == ErrorCode::LlmBadResponse
        ));
    }

    #[tokio::test]
    async fn screen_image_goes_only_with_the_latest_message() {
        let fixture = Fixture::new();
        let llm = joyful();
        fixture.say("첫 번째 말", &llm).await;
        let context = TurnContext {
            settings: &fixture.settings,
            llm: &llm,
            now: now_local(),
            memories: &[],
        };
        let input = UserInput {
            text: "이 화면 어때?".into(),
            screen: Some(ChatImage {
                mime: "image/jpeg",
                base64: "QUJD".into(),
            }),
        };
        fixture.engine.respond(input, &context, &fixture.sink).await;
        let requests = lock(&llm.seen);
        let with_image: Vec<bool> = requests[1].messages.iter().map(|m| m.image.is_some()).collect();
        assert_eq!(with_image, [false, false, false, true]);
        // 이미지는 저장하지 않는다.
        let saved = fixture.db.recent_messages(10).unwrap();
        assert!(saved.iter().all(|m| !m.content.contains("QUJD")));
    }

    #[tokio::test]
    async fn announcement_is_saved_but_never_interrupts() {
        let fixture = Fixture::new();
        let reply = Reply {
            text: "물 한 잔 어떠세요?".into(),
            emotion: Emotion::new(Expression::Joy, 0.4),
        };
        let llm = endless();
        tokio::join!(fixture.say("길게 말해 줘", &llm), async {
            tokio::task::yield_now().await;
            assert!(!fixture.engine.announce(&reply, false, &fixture.sink));
            fixture.engine.cancel();
        });

        assert!(fixture.engine.announce(&reply, false, &fixture.sink));
        assert!(matches!(
            fixture.sink.last(),
            TurnEvent::Completed { speak: false, .. }
        ));
        assert_eq!(
            fixture.db.recent_messages(1).unwrap()[0].origin,
            MessageOrigin::Proactive
        );
    }
}
