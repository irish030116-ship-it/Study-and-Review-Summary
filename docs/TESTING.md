# 테스트

## 한눈에 보기

| 무엇을 | 명령 | 미리 필요한 것 |
| --- | --- | --- |
| 화면 타입 검사와 린트 | `npm run typecheck`, `npm run lint` | `npm install` |
| 화면 단위 테스트 | `npm test` | `npm install` |
| Rust 린트 | `cargo clippy --workspace --all-targets -- -D warnings` | `npm run build` 한 번 |
| Rust 단위 테스트 | `cargo test --workspace` | `npm run build` 한 번 |
| 실제 앱 E2E | `npm run e2e` | 아래 [E2E 준비](#실제-앱-e2e) |

- 앱(`src-tauri`)을 컴파일하려면 `dist` 폴더가 있어야 해서 `npm run build`를 먼저 한 번 실행한다.
- CMake나 LLVM이 없으면 `cargo` 명령에 `--no-default-features`를 붙여서 로컬 음성 인식을 빼고 돌릴 수 있다.
- `cargo test`는 Rust 타입에서 `src/shared/generated`의 TypeScript 타입도 다시 만든다. Rust 쪽 타입을 바꿨으면 화면을 빌드하기 전에 한 번 돌려야 한다.

## 실제 앱 E2E

앱을 진짜로 띄우고 WebDriver로 화면을 누르면서 확인한다. 진짜 API 대신 `e2e/mock-openai-server.mjs`를 쓰고, PC에 있는 API 키는 쓰지 않는다. 데이터 폴더도 테스트마다 따로 만들었다가 지운다.

일부만 돌릴 때는 `npm run e2e -- e2e/chat.test.mjs`처럼 파일을 적는다. Windows에서는 테스트가 화면을 같이 쓰므로, 끝날 때까지 마우스와 키보드를 건드리지 않는다.

### Windows

```powershell
# 1. WebDriver 명령을 Tauri 앱에 전달하는 프로그램
cargo install tauri-driver --locked

# 2. PC에 있는 WebView2와 버전이 같은 Edge 드라이버를 지금 폴더에 받는다
cargo install --git https://github.com/chippers/msedgedriver-tool
& "$HOME/.cargo/bin/msedgedriver-tool.exe"
$env:NATIVE_DRIVER = "$PWD\msedgedriver.exe"

# 3. 앱과, 사람 대신 마우스를 움직이는 도구를 빌드하고 테스트한다
npx tauri build --debug --no-bundle
cargo build -p companion-platform --example desktop
npm run e2e
```

1번과 2번은 [Tauri 공식 WebDriver 문서](https://v2.tauri.app/develop/tests/webdriver/)의 방법이다. 두 프로그램은 사용자 폴더의 `.cargo\bin`에만 설치된다. `cargo uninstall tauri-driver msedgedriver-tool`로 지울 수 있다.

### Linux

앱을 배포하는 대상은 아니지만 Windows 전용 부분을 뺀 거의 전부를 확인할 수 있다. Ubuntu 24.04 기준이다.

```sh
# 빌드에 필요한 것(Tauri 공식 문서의 목록)
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
# 로컬 Whisper와 마이크
sudo apt install cmake libclang-dev libasound2-dev
# E2E: WebKit 드라이버, 한국어 음성, 가상 화면에서 진짜 마우스로 조작하는 도구
sudo apt install webkit2gtk-driver espeak-ng xvfb dbus openbox xdotool x11-utils x11-xserver-utils

cargo install tauri-driver --locked
npx tauri build --debug --no-bundle
npm run e2e        # 화면이 없는 서버라면 xvfb-run -a npm run e2e
```

### 환경 변수

| 이름 | 뜻 |
| --- | --- |
| `E2E_APP` | 테스트할 앱. 비워 두면 `target/debug/desk-companion` |
| `E2E_DESKTOP_TOOL` | Windows에서 마우스를 움직이는 도구. 비워 두면 `target/debug/examples/desktop.exe` |
| `E2E_CHANGE_SCALE` | 값이 있으면 Windows의 화면 배율을 150%로 바꿨다가 권장 배율로 되돌리는 테스트도 돌린다 |
| `TAURI_DRIVER` | `tauri-driver`가 `PATH`에 없을 때 그 위치 |
| `NATIVE_DRIVER` | Edge 드라이버(Windows)나 WebKitWebDriver(Linux)의 위치 |
| `E2E_MIC_PLAYER` | 가상 마이크로 WAV 파일을 흘려보내는 명령. Linux에서는 `paplay --device=micsink`, 가상 소리 장치를 넣은 Windows에서는 `pwsh -NoProfile -File .github/scripts/play.ps1` |
| `E2E_WHISPER_MODEL` | whisper.cpp가 배포하는 시험용 빈 모델 [`for-tests-ggml-tiny.bin`](https://github.com/ggml-org/whisper.cpp/tree/master/models) |

### 환경에 따라 건너뛰는 테스트

건너뛴 테스트는 결과의 `# skipped`에 나온다.

| 테스트 | 도는 조건 | 건너뛸 때 확인하는 방법 |
| --- | --- | --- |
| 진짜 마우스로 끌기, 클릭 통과, 휠, 화면 끝, 메뉴 | Windows이거나, Linux에 위의 도구가 있을 때 | 아래 [직접 확인하기](#windows-11에서-직접-확인하기) |
| 투명한 배경, 전체 화면으로 쓰는 앱에는 말 걸지 않기 | Windows에서만 | 위와 같음 |
| 트레이 아이콘으로 다시 부르기 | 알림 영역에 아이콘이 나오는 Windows에서만. GitHub의 Windows 11에는 나오지 않는다 | 위와 같음 |
| 켜 둔 채 배율 바꾸기 | Windows에서 `E2E_CHANGE_SCALE`이 있을 때 | 위와 같음 |
| 모니터 빼고 꽂기, 200% 배율 | Linux에서만 | 위와 같음 |
| 다른 앱을 오래 쓰면 먼저 말 걸기 | Windows이거나, Linux에 위의 도구가 있을 때 | `COMPANION_CLOCK_SPEED`로 빨리 돌려 보기 |
| 마이크로 말하기 | `E2E_MIC_PLAYER`가 있을 때 | 설정 > 음성 > "마이크 확인" |
| 이 PC의 Whisper | `E2E_MIC_PLAYER`와 `E2E_WHISPER_MODEL`이 모두 있을 때 | 설정 > 음성에서 모델을 받고 "마이크 확인" |
| 실제 화면 캡처 | `cargo test -p companion-platform -- --ignored screen`으로 직접 돌릴 때 | 화면 버튼을 눌러 미리 보기 |

## 진짜 모델로 확인하기

위의 테스트는 모의 서버를 써서 흐름만 본다. 한국어가 자연스러운지, 말과 화면을 제대로 알아보는지는 진짜 모델로 확인한다. 통과와 실패를 나누지 않고 결과를 출력하므로 읽고 판단한다.

```sh
# 대화 모델과 몇 마디 나누고 설정 창 그림을 보여 준다. 표정, 걸린 시간, 기억한 것도 나온다.
cargo run -p companion-core --example chat -- http://localhost:11434/v1 gemma4:e4b-it-qat

# PC의 한국어 목소리로 말한 것을 Whisper가 알아듣는지 본다. 모델이 없으면 내려받는다(466MB).
cargo run --release -p companion-platform --features local-whisper --example voice -- small target/models
```

GitHub에서는 `진짜 모델` 작업이 같은 것을 돌린다. 프롬프트나 이 예제나 작업을 고쳐서 올렸을 때, 또는 Actions 화면에서 직접 실행했을 때만 돈다.

## 손으로 확인할 때 쓰는 것

```sh
npm run mock-server       # OpenAI 호환 모의 서버. 주소 http://127.0.0.1:8787/v1, 모델 mock-chat
cargo run -p companion-platform --example activity   # 지금 앞에 있는 앱을 1초마다 출력
```

개발용 빌드에서 `COMPANION_CLOCK_SPEED=60`을 주면 1초를 1분으로 센다. 먼저 말 걸기를 45분 대신 45초 만에 볼 수 있다.

```powershell
$env:COMPANION_CLOCK_SPEED = "60"
npm run tauri dev
```

## Windows 11에서 직접 확인하기

다르게 나오는 것이 있으면 `%LOCALAPPDATA%\app.deskcompanion.desktop\logs`의 로그와 함께 이슈로 남긴다. 로그에는 대화 원문과 API 키가 들어가지 않는다.

**가상 PC에는 없어서 자동으로 확인하지 못한 것**

- [ ] 마이크 버튼을 누르고 말하면 글로 바뀌어 대화가 이어진다. 말을 마치면 알아서 끝난다.
- [ ] 스피커에서 한국어 음성이 들리고, 그동안 입이 움직이다가 멈춘다.
- [ ] Ollama를 연결하면 그래픽 카드로 돌아서 몇 초 안에 답이 나오기 시작한다.
- [ ] 배율이 다른 모니터로 옮겨도 크기와 누르는 위치가 맞는다.
- [ ] 게임을 전체 화면으로 하는 동안에는 먼저 말을 걸지 않는다. 자동 테스트는 화면을 가득 채운 창으로만 본다.
- [ ] 터치 화면에서 캐릭터를 누르고 끌 수 있다.

**자동으로 확인하지만 한 번 훑어보면 좋은 것**

- [ ] 앱을 켜면 배경이 투명한 캐릭터가 오른쪽 아래에 뜨고, 처음 한 번 인사한다.
- [ ] 캐릭터를 끌면 따라오고, 화면 맨 위에도 둘 수 있고, 껐다 켜도 그 자리에 있다.
- [ ] 다른 앱에 글을 쓰다가 캐릭터를 눌러도 바로 반응한다.
- [ ] 캐릭터 옆의 투명한 곳을 누르면 뒤에 있는 창이 눌린다.
- [ ] Ctrl+휠로 크기가 바뀐다. 화면 배율이 125%나 150%여도 흐릿하거나 잘리지 않는다.
- [ ] 캐릭터를 눌러 말을 걸면 답하고, 표정이 바뀐다.
- [ ] 화면 기능을 켜고 버튼을 누르면 미리 보기가 나오고, "보여 주기"를 누르기 전에는 전송되지 않는다. 이미지를 볼 수 있는 모델이면 화면에 맞는 답을 한다.
- [ ] 설정 > 먼저 말 걸기에 지금 쓰는 앱의 이름이 제대로 나온다. 정한 시간이 지나면 한 번 말을 건다.
- [ ] 오른쪽 클릭 메뉴와 트레이 아이콘으로 설정을 열고, 숨기고, 다시 부르고, 끝낼 수 있다.
- [ ] 끝내고 다시 켜도 설정, 대화 기록, 기억이 남아 있다.
