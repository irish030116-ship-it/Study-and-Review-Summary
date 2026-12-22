mod commands;
mod logging;
mod proactive;
mod state;
mod turns;
mod windows;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{App, Manager};

use crate::state::AppState;

/// 데이터 폴더를 바꾸는 환경 변수. 테스트나 여러 프로필을 쓸 때 사용한다.
const DATA_DIR_VAR: &str = "COMPANION_DATA_DIR";

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::get_settings,
            commands::update_settings,
            commands::send_message,
            commands::cancel_reply,
            commands::open_settings,
            commands::key_status,
            commands::save_api_key,
            commands::delete_api_key,
            commands::describe_endpoint,
            commands::list_llm_models,
            commands::list_memories,
            commands::add_memory,
            commands::edit_memory,
            commands::delete_memory,
            commands::clear_memories,
            commands::synthesize_speech,
            commands::list_system_voices,
            commands::listen,
            commands::finish_listening,
            commands::cancel_listening,
            commands::list_whisper_models,
            commands::download_whisper_model,
            commands::cancel_model_download,
            commands::remove_whisper_model,
            commands::capture_screen,
            commands::discard_screen,
            commands::proactive_status,
            commands::preview_proactive,
        ])
        .setup(setup)
        .run(tauri::generate_context!())
        .expect("앱을 시작하지 못했습니다");
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let custom_dir = std::env::var_os(DATA_DIR_VAR).filter(|path| !path.is_empty());
    let profile = custom_dir
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    // 대화 기록은 이 PC에만 둔다. Roaming 폴더는 회사 계정으로 동기화될 수 있어서 Local 폴더를 쓴다.
    let data_dir = match custom_dir {
        Some(path) => PathBuf::from(path),
        None => app.path().app_local_data_dir()?,
    };
    // 폴더를 만들지 못하면 저장소가 메모리로 대신 동작하고 화면에 알린다.
    let _ = std::fs::create_dir_all(&data_dir);
    logging::init(&data_dir.join("logs"));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "시작합니다");

    let state = Arc::new(AppState::open(&data_dir, profile.as_deref())?);
    app.manage(state.clone());
    windows::create_character(app.handle(), state.settings.get().window.always_on_top)?;
    proactive::start(app.handle().clone(), state);
    Ok(())
}
