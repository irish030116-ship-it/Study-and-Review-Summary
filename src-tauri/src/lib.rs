mod commands;
mod logging;
mod menu;
mod proactive;
mod settings;
mod state;
mod turns;
mod windows;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::{App, Manager};

use crate::state::AppState;
use crate::windows::character;

/// 데이터 폴더를 바꾸는 환경 변수. 테스트나 여러 프로필을 쓸 때 사용한다.
const DATA_DIR_VAR: &str = "COMPANION_DATA_DIR";

pub fn run() {
    // 창을 다루는 스레드에서 패닉이 나면 앱을 이어 갈 수 없다. 조용히 사라지지 않게 알린다.
    if std::panic::catch_unwind(start).is_err() {
        close_with(
            "예상하지 못한 문제가 생겨서 앱을 닫아야 해요.\n\n\
             지금까지 나눈 대화와 설정은 저장되어 있어요. 앱을 다시 실행해 주세요.",
        );
    }
}

fn start() {
    // 그대로 두면 Tauri가 영어로 알리고 끝난다.
    if tauri::webview_version().is_err() {
        close_with(
            "화면을 그리는 데 필요한 Microsoft Edge WebView2 런타임을 찾지 못했어요.\n\n\
             https://developer.microsoft.com/microsoft-edge/webview2 에서 받아 설치한 뒤 다시 실행해 주세요.",
        );
    }
    let mut builder = tauri::Builder::default();
    // 두 번 실행하면 새로 켜는 대신 이미 떠 있는 캐릭터를 보여 준다. 프로필을 따로 정했으면 함께 켤 수 있다.
    if custom_data_dir().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            character::talk(app);
            menu::refresh_tray(app);
        }));
    }
    let app = builder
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
            commands::list_messages,
            commands::clear_messages,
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
            commands::set_hit_regions,
            commands::start_dragging,
            commands::set_character_scale,
            commands::show_menu,
            commands::app_info,
            commands::open_data_folder,
        ])
        .on_menu_event(|app, event| menu::on_event(app, &event))
        .setup(|app| {
            // 여기서 오류를 돌려주면 이유를 알리지 못하고 패닉으로 끝난다.
            if let Err(error) = setup(app) {
                fail_to_start(error.as_ref());
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|_, _| {}),
        Err(error) => fail_to_start(&error),
    }
}

fn setup(app: &App) -> Result<(), Box<dyn Error>> {
    let custom_dir = custom_data_dir();
    let profile = custom_dir
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    // 대화 기록은 이 PC에만 둔다. Roaming 폴더는 회사 계정으로 동기화될 수 있어서 Local 폴더를 쓴다.
    let data_dir = match custom_dir {
        Some(path) => path,
        None => app.path().app_local_data_dir()?,
    };
    // 폴더를 만들지 못하면 저장소가 메모리로 대신 동작하고 화면에 알린다.
    let _ = std::fs::create_dir_all(&data_dir);
    logging::init(&data_dir.join("logs"));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "시작합니다");

    let state = Arc::new(AppState::open(&data_dir, profile.as_deref())?);
    app.manage(state.clone());
    character::create(app.handle(), &state)?;
    if let Err(error) = menu::create_tray(app.handle()) {
        tracing::warn!(%error, "트레이 아이콘을 만들지 못했습니다");
    }
    proactive::start(app.handle().clone(), state);
    Ok(())
}

fn custom_data_dir() -> Option<PathBuf> {
    std::env::var_os(DATA_DIR_VAR)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn fail_to_start(error: &dyn Error) -> ! {
    tracing::error!(%error, "앱을 시작하지 못했습니다");
    close_with(&format!(
        "앱을 시작하지 못했어요. PC를 다시 시작한 뒤 한 번 더 실행해 주세요.\n\n\
         자세한 이유: {error}"
    ));
}

/// 창을 띄울 수 없으므로 운영체제의 알림 창으로 이유를 알리고 끝낸다.
fn close_with(message: &str) -> ! {
    companion_platform::show_error("Desk Companion", message);
    std::process::exit(1);
}
