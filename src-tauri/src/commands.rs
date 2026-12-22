//! 화면에서 부르는 명령. 여기서는 입력을 받아 각 모듈로 넘기는 일만 한다.

use std::time::Duration;

use companion_core::conversation::UserInput;
use companion_core::endpoint::{Endpoint, EndpointInfo};
use companion_core::error::{ErrorCode, ErrorPayload, SettingsTab};
use companion_core::ipc::{AppInfo, Bootstrap, ProactiveStatus, ScreenOffer};
use companion_core::llm::create_llm;
use companion_core::placement::HitRegion;
use companion_core::screen::PREVIEW_LIFETIME;
use companion_core::secrets::{KeySource, KeyStatus, Secret, SecretSlot, configured_key};
use companion_core::settings::Settings;
use companion_core::storage::{Memory, MemoryDraft, MessagePage};
use companion_core::sync::lock;
use companion_core::voice::speakable;
use companion_core::voice::stt::{WhisperModel, create_stt};
use companion_core::voice::tts::{Voice, create_tts, korean_voices};
use serde_json::{Value, json};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::state::Shared;
use crate::windows::{character, settings as settings_window};
use crate::{menu, proactive, settings, turns};

type CommandResult<T = ()> = Result<T, ErrorPayload>;

const LISTENING_EVENT: &str = "listening";
const WHISPER_MODELS_EVENT: &str = "whisper-models";

#[tauri::command]
pub fn bootstrap(state: State<'_, Shared>) -> Bootstrap {
    Bootstrap {
        settings: state.settings.get(),
        insets: state.character.insets(),
        first_run: state.db.first_time("greeting").unwrap_or(false),
        notices: state.startup_notices.clone(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, Shared>) -> Settings {
    state.settings.get()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<'_, Shared>, patch: Value) -> CommandResult<Settings> {
    Ok(settings::change(&app, &state, &patch)?)
}

/// `screen`은 사용자가 미리 보고 보내기로 한 화면의 번호다.
#[tauri::command]
pub fn send_message(
    app: AppHandle,
    state: State<'_, Shared>,
    text: String,
    screen: Option<u32>,
) -> CommandResult {
    let screen = screen
        .map(|id| state.screen.take(&state.settings.get().screen, id))
        .transpose()?;
    turns::start(app, state.inner().clone(), UserInput { text, screen });
    Ok(())
}

#[tauri::command]
pub fn cancel_reply(state: State<'_, Shared>) {
    state.engine.cancel();
}

/// Windows에서는 동기 명령 안에서 창을 만들면 멈추기 때문에 비동기로 둔다.
#[tauri::command]
pub async fn open_settings(app: AppHandle, tab: Option<SettingsTab>) -> CommandResult {
    settings_window::open(&app, tab).map_err(|error| {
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

/// `before`보다 오래된 대화를 돌려준다. 비워 두면 가장 최근 대화다.
#[tauri::command]
pub fn list_messages(state: State<'_, Shared>, before: Option<i64>) -> CommandResult<MessagePage> {
    const PAGE_SIZE: u32 = 50;
    Ok(state.db.message_page(before, PAGE_SIZE)?)
}

/// 대화 기록을 모두 지운다. 먼저 건넨 말의 기록도 함께 지운다.
#[tauri::command]
pub fn clear_messages(state: State<'_, Shared>) -> CommandResult {
    state.engine.cancel();
    state.db.clear_messages()?;
    Ok(state.db.clear_proactive_log()?)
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
pub fn list_whisper_models(state: State<'_, Shared>) -> CommandResult<Vec<WhisperModel>> {
    state.whisper.check()?;
    Ok(state.whisper_models.list())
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

/// 캐릭터가 있는 모니터를 한 장 가져온다. 사용자가 화면 버튼을 눌렀을 때만 부른다.
#[tauri::command]
pub async fn capture_screen(window: WebviewWindow, state: State<'_, Shared>) -> CommandResult<ScreenOffer> {
    let settings = state.settings.get();
    let destination = settings.endpoint(SecretSlot::Llm)?.info();
    let area = character::monitor_area(&window).ok_or(ErrorCode::ScreenCaptureFailed)?;
    let shared = state.inner().clone();
    // 큰 화면을 줄이는 동안 다른 명령이 밀리지 않게 따로 돌린다.
    let captured =
        tauri::async_runtime::spawn_blocking(move || shared.screen.capture(&settings.screen, area)).await;
    let preview = captured
        .map_err(|_| ErrorCode::ScreenCaptureFailed)?
        .inspect_err(|error| {
            tracing::warn!(%error, "화면을 가져오지 못했습니다");
        })?;

    // 보내지 않고 두면 알아서 지운다.
    let (shared, id) = (state.inner().clone(), preview.id);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(PREVIEW_LIFETIME).await;
        shared.screen.expire(id);
    });
    Ok(ScreenOffer { preview, destination })
}

#[tauri::command]
pub fn discard_screen(state: State<'_, Shared>) {
    state.screen.discard();
}

#[tauri::command]
pub fn proactive_status(state: State<'_, Shared>) -> ProactiveStatus {
    ProactiveStatus {
        timing: state.settings.get().proactive.timing(),
        apps: state.proactive.usage(),
        problem: lock(&state.activity_problem).map(ErrorPayload::from),
    }
}

#[tauri::command]
pub async fn preview_proactive(app: AppHandle, state: State<'_, Shared>) -> CommandResult {
    proactive::preview(&app, &state).await
}

/// 창에서 마우스로 누를 수 있는 곳을 알려 준다. 나머지는 마우스가 통과한다.
#[tauri::command]
pub fn set_hit_regions(state: State<'_, Shared>, regions: Vec<HitRegion>) {
    state.character.set_regions(regions);
}

#[tauri::command]
pub fn start_dragging(window: WebviewWindow, state: State<'_, Shared>) {
    character::start_dragging(&window, &state);
}

#[tauri::command]
pub fn set_character_scale(app: AppHandle, state: State<'_, Shared>, scale: f64) -> CommandResult {
    settings::change(&app, &state, &json!({ "window": { "scale": scale } }))?;
    Ok(())
}

/// 메뉴가 떠 있는 동안 웹뷰의 이벤트 처리를 붙잡지 않도록 비동기로 둔다.
#[tauri::command]
pub async fn show_menu(window: WebviewWindow) -> CommandResult {
    menu::popup(&window).map_err(|error| {
        tracing::warn!(%error, "메뉴를 열지 못했습니다");
        ErrorCode::Internal.into()
    })
}

#[tauri::command]
pub fn app_info(state: State<'_, Shared>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        data_dir: state.data_dir.display().to_string(),
    }
}

#[tauri::command]
pub fn open_data_folder(state: State<'_, Shared>) -> CommandResult {
    companion_platform::open_folder(&state.data_dir).map_err(|error| {
        tracing::warn!(%error, "데이터 폴더를 열지 못했습니다");
        ErrorCode::Internal.into()
    })
}
