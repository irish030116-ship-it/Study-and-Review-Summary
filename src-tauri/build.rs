/// 화면에서 부를 수 있는 명령. 창마다 허용할 명령은 `capabilities/*.json`에서 고른다.
const COMMANDS: &[&str] = &[
    // 공통
    "get_settings",
    "update_settings",
    "synthesize_speech",
    "listen",
    "finish_listening",
    "cancel_listening",
    // 캐릭터 창
    "bootstrap",
    "send_message",
    "cancel_reply",
    "open_settings",
    "capture_screen",
    "discard_screen",
    "set_hit_regions",
    "start_dragging",
    "set_character_scale",
    "show_menu",
    // 설정 창
    "key_status",
    "save_api_key",
    "delete_api_key",
    "describe_endpoint",
    "list_llm_models",
    "list_memories",
    "add_memory",
    "edit_memory",
    "delete_memory",
    "clear_memories",
    "list_messages",
    "clear_messages",
    "list_system_voices",
    "list_whisper_models",
    "download_whisper_model",
    "cancel_model_download",
    "remove_whisper_model",
    "proactive_status",
    "preview_proactive",
    "app_info",
    "open_data_folder",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Tauri 빌드 설정을 확인해 주세요");
}
