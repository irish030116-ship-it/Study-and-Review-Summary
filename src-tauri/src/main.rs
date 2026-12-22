// 릴리스 빌드에서 콘솔 창이 함께 뜨지 않게 한다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 음성 인식은 이 실행 파일을 한 번 더 띄워서 따로 돌린다.
    if companion_platform::run_as_whisper_worker() {
        return;
    }
    // 개발할 때만 저장소의 `.env`에서 환경 변수를 읽는다. 이미 있는 값은 바꾸지 않는다.
    #[cfg(debug_assertions)]
    let _ = dotenvy::dotenv();
    desk_companion_lib::run();
}
