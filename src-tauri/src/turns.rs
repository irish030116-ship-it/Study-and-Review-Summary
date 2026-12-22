//! 대화 엔진과 기억과 캐릭터 창을 잇는다.

use std::sync::Arc;

use companion_core::clock::now_local;
use companion_core::conversation::{TurnContext, TurnEvent, TurnSink, UserInput};
use companion_core::llm::{LlmProvider, create_llm};
use companion_core::memory::{LlmExtractor, MemoryExtractor, RuleExtractor};
use companion_core::settings::{LlmProviderKind, Settings};
use tauri::{AppHandle, Emitter};

use crate::state::Shared;
use crate::windows::CHARACTER;

const TURN_EVENT: &str = "turn";
const MEMORIES_CHANGED_EVENT: &str = "memories-changed";

/// 대화 진행 상황을 캐릭터 창에 전달한다.
pub struct CharacterWindow(pub AppHandle);

impl TurnSink for CharacterWindow {
    fn emit(&self, event: TurnEvent) {
        if let Err(error) = self.0.emit_to(CHARACTER, TURN_EVENT, event) {
            tracing::warn!(%error, "캐릭터 창에 알리지 못했습니다");
        }
    }
}

/// 답변은 백그라운드에서 만들고, 진행 상황은 이벤트로 알린다.
pub fn start(app: AppHandle, state: Shared, input: UserInput) {
    tauri::async_runtime::spawn(async move {
        let sink = CharacterWindow(app.clone());
        let settings = state.settings.get();
        let llm = match create_llm(&settings, state.secrets.as_ref(), &state.http) {
            Ok(llm) => llm,
            Err(error) => return state.engine.reject(error, &sink),
        };
        let now = now_local();
        let said = input.text.clone();
        let memories = if settings.memory.enabled {
            state.memory.recall(&said, now).await
        } else {
            Vec::new()
        };
        let context = TurnContext {
            settings: &settings,
            llm: llm.as_ref(),
            now,
            memories: &memories,
        };
        let answered = state.engine.respond(input, &context, &sink).await.is_some();
        if !settings.memory.enabled {
            return;
        }
        // 방금 답하지 못한 모델에게 다시 묻지 않는다.
        let extractor = extractor(&settings, llm, answered);
        let learned = state
            .memory
            .learn(&said, now, settings.memory.auto_extract, extractor.as_ref())
            .await;
        if learned.is_empty() {
            return;
        }
        tracing::info!(count = learned.len(), "새로 기억했습니다");
        if let Err(error) = app.emit(MEMORIES_CHANGED_EVENT, ()) {
            tracing::warn!(%error, "기억이 바뀐 것을 창에 알리지 못했습니다");
        }
    });
}

fn extractor(settings: &Settings, llm: Arc<dyn LlmProvider>, llm_works: bool) -> Box<dyn MemoryExtractor> {
    if llm_works && settings.llm.provider != LlmProviderKind::Demo {
        Box::new(LlmExtractor::new(llm))
    } else {
        Box::new(RuleExtractor)
    }
}
