// 릴리스 빌드에서 콘솔 창이 함께 뜨지 않게 한다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 음성 인식은 이 실행 파일을 한 번 더 띄워서 따로 돌린다.
    if companion_platform::run_as_whisper_worker() {
        return;
    }
    desk_companion_lib::run();
}
