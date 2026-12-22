//! 대화 엔진과 캐릭터 창을 잇는다.

use companion_core::clock::now_local;
use companion_core::conversation::{TurnContext, TurnEvent, TurnSink, UserInput};
use companion_core::llm::create_llm;
use tauri::{AppHandle, Emitter};

use crate::state::Shared;
use crate::windows::CHARACTER;

const TURN_EVENT: &str = "turn";

struct CharacterWindow(AppHandle);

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
        let sink = CharacterWindow(app);
        let settings = state.settings.get();
        let llm = match create_llm(&settings, state.secrets.as_ref(), &state.http) {
            Ok(llm) => llm,
            Err(error) => return state.engine.reject(error, &sink),
        };
        let context = TurnContext {
            settings: &settings,
            llm: llm.as_ref(),
            now: now_local(),
            memories: &[],
        };
        state.engine.respond(input, &context, &sink).await;
    });
}
