//! 화면에서 부르는 명령. 여기서는 입력을 받아 각 모듈로 넘기는 일만 한다.

use std::time::Duration;

use companion_core::conversation::UserInput;
use companion_core::endpoint::{Endpoint, EndpointInfo};
use companion_core::error::{ErrorCode, ErrorPayload, SettingsTab};
use companion_core::llm::create_llm;
use companion_core::secrets::{KeySource, KeyStatus, Secret, SecretSlot, configured_key};
use companion_core::settings::Settings;
use companion_core::storage::{Memory, MemoryDraft};
use companion_core::voice::speakable;
use companion_core::voice::stt::{WhisperModel, create_stt};
use companion_core::voice::tts::{Voice, create_tts, korean_voices};
use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use ts_rs::TS;

use crate::state::Shared;
use crate::{turns, windows};

type CommandResult<T = ()> = Result<T, ErrorPayload>;

const SETTINGS_CHANGED_EVENT: &str = "settings-changed";
const LISTENING_EVENT: &str = "listening";
const WHISPER_MODELS_EVENT: &str = "whisper-models";

/// 캐릭터 창이 처음 뜰 때 필요한 정보.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bootstrap {
    pub settings: Settings,
    /// 시작하면서 생긴 문제
    pub notices: Vec<ErrorPayload>,
}

#[tauri::command]
pub fn bootstrap(state: State<'_, Shared>) -> Bootstrap {
    Bootstrap {
        settings: state.settings.get(),
        notices: state.startup_notices.clone(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, Shared>) -> Settings {
    state.settings.get()
}

/// 바뀐 부분만 받아서 저장하고 모든 창에 알린다.
#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<'_, Shared>, patch: Value) -> CommandResult<Settings> {
    let settings = state.settings.update(&patch)?;
    if app.emit(SETTINGS_CHANGED_EVENT, &settings).is_err() {
        tracing::warn!("설정이 바뀐 것을 창에 알리지 못했습니다");
    }
    Ok(settings)
}

#[tauri::command]
pub fn send_message(app: AppHandle, state: State<'_, Shared>, text: String) {
    turns::start(app, state.inner().clone(), UserInput { text, screen: None });
}

#[tauri::command]
pub fn cancel_reply(state: State<'_, Shared>) {
    state.engine.cancel();
}

/// Windows에서는 동기 명령 안에서 창을 만들면 멈추기 때문에 비동기로 둔다.
#[tauri::command]
pub async fn open_settings(app: AppHandle, tab: Option<SettingsTab>) -> CommandResult {
    windows::open_settings(&app, tab).map_err(|error| {
        tracing::error!(%error, "설정 창을 열지 못했습니다");
        ErrorCode::Internal.into()
    })
}

/// 키 값은 화면으로 보내지 않고 어디에서 온 키인지만 알려 준다.
#[tauri::command]
pub fn key_status(state: State<'_, Shared>) -> Vec<KeyStatus> {
    let settings = state.settings.get();
    [SecretSlot::Llm, SecretSlot::Stt, SecretSlot::Tts]
        .into_iter()
        .map(|slot| KeyStatus {
            slot,
            source: configured_key(slot, &settings, state.secrets.as_ref())
                .map_or(KeySource::None, |(_, source)| source),
            env_var: slot.env_var().to_owned(),
            persistent: state.secrets.is_persistent(),
        })
        .collect()
}

#[tauri::command]
pub fn save_api_key(state: State<'_, Shared>, slot: SecretSlot, key: String) -> CommandResult {
    let secret = Secret::new(&key).ok_or(ErrorCode::InvalidInput)?;
    Ok(state.secrets.set(slot, &secret)?)
}

#[tauri::command]
pub fn delete_api_key(state: State<'_, Shared>, slot: SecretSlot) -> CommandResult {
    Ok(state.secrets.delete(slot)?)
}

/// 대화가 어디로 전송되는지 설정 화면에 보여 줄 때 쓴다.
#[tauri::command]
pub fn describe_endpoint(url: String) -> CommandResult<EndpointInfo> {
    Ok(Endpoint::parse(&url)?.info())
}

/// 서버에 연결해서 쓸 수 있는 모델 목록을 가져온다. 연결 확인을 겸한다.
#[tauri::command]
pub async fn list_llm_models(state: State<'_, Shared>) -> CommandResult<Vec<String>> {
    let llm = create_llm(&state.settings.get(), state.secrets.as_ref(), &state.http)?;
    Ok(llm.list_models().await?)
}

#[tauri::command]
pub fn list_memories(state: State<'_, Shared>) -> CommandResult<Vec<Memory>> {
    Ok(state.memory.list()?)
}

#[tauri::command]
pub fn add_memory(state: State<'_, Shared>, draft: MemoryDraft) -> CommandResult<Memory> {
    Ok(state.memory.add(draft)?)
}

#[tauri::command]
pub fn edit_memory(state: State<'_, Shared>, id: i64, draft: MemoryDraft) -> CommandResult {
    Ok(state.memory.edit(id, draft)?)
}

#[tauri::command]
pub fn delete_memory(state: State<'_, Shared>, id: i64) -> CommandResult {
    Ok(state.memory.delete(id)?)
}

#[tauri::command]
pub fn clear_memories(state: State<'_, Shared>) -> CommandResult {
    Ok(state.memory.clear()?)
}

/// 글을 소리로 바꾼다. 화면은 받은 소리를 재생하면서 입을 움직인다.
///
/// 읽을 글자가 없으면(이모지뿐인 답 등) 빈 값을 돌려준다.
#[tauri::command]
pub async fn synthesize_speech(state: State<'_, Shared>, text: String) -> CommandResult<Response> {
    let settings = state.settings.get();
    let tts = create_tts(
        &settings,
        state.secrets.as_ref(),
        &state.http,
        &state.system_speech,
    )?;
    let Some(text) = speakable(&text) else {
        return Ok(Response::new(Vec::new()));
    };
    match tts.synthesize(&text).await {
        Ok(audio) => Ok(Response::new(audio)),
        Err(error) => {
            tracing::warn!(%error, "소리를 만들지 못했습니다");
            Err(error.into())
        }
    }
}

#[tauri::command(async)]
pub fn list_system_voices(state: State<'_, Shared>) -> CommandResult<Vec<Voice>> {
    Ok(korean_voices(state.system_speech.as_ref())?)
}

/// 마이크를 켜고 말이 끝날 때까지 들은 다음 글로 바꿔 돌려준다. 그만두면 `null`이다.
///
/// 듣는 동안의 상태는 부른 창에만 이벤트로 알린다.
#[tauri::command]
pub async fn listen(window: WebviewWindow, state: State<'_, Shared>) -> CommandResult<Option<String>> {
    let settings = state.settings.get();
    let heard = async {
        let stt = create_stt(
            &settings,
            state.secrets.as_ref(),
            &state.http,
            &state.whisper_models,
            state.whisper.as_ref(),
        )?;
        let silence = Duration::from_millis(settings.stt.silence_ms.into());
        let notify = |event| {
            let _ = window.emit_to(window.label(), LISTENING_EVENT, event);
        };
        state
            .listener
            .listen(state.microphone.clone(), stt, silence, notify)
            .await
    };
    heard.await.map_err(|error| {
        tracing::warn!(%error, "말을 알아듣지 못했습니다");
        error.into()
    })
}

/// 침묵을 기다리지 않고 지금까지 들은 말을 글로 바꾼다.
#[tauri::command]
pub fn finish_listening(state: State<'_, Shared>) {
    state.listener.finish();
}

#[tauri::command]
pub fn cancel_listening(state: State<'_, Shared>) {
    state.listener.cancel();
}

#[tauri::command]
pub fn list_whisper_models(state: State<'_, Shared>) -> Vec<WhisperModel> {
    state.whisper_models.list()
}

/// 다 받을 때까지 기다린다. 진행률은 목록을 통째로 보내서 알린다.
#[tauri::command]
pub async fn download_whisper_model(
    app: AppHandle,
    state: State<'_, Shared>,
    id: String,
) -> CommandResult<bool> {
    let notify = || notify_whisper_models(&app, &state);
    state.whisper_models.download(&id, notify).await.map_err(|error| {
        tracing::warn!(%error, "음성 인식 모델을 내려받지 못했습니다");
        error.into()
    })
}

#[tauri::command]
pub fn cancel_model_download(state: State<'_, Shared>) {
    state.whisper_models.cancel_download();
}

#[tauri::command]
pub fn remove_whisper_model(app: AppHandle, state: State<'_, Shared>, id: String) -> CommandResult {
    state.whisper_models.remove(&id)?;
    notify_whisper_models(&app, &state);
    Ok(())
}

fn notify_whisper_models(app: &AppHandle, state: &Shared) {
    let _ = app.emit(WHISPER_MODELS_EVENT, state.whisper_models.list());
}
