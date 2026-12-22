//! 쓰고 있는 앱을 주기적으로 살펴보고, 때가 되면 캐릭터가 먼저 말을 걸게 한다.

use std::time::{Duration, Instant};

use companion_core::activity::ActivitySample;
use companion_core::clock::{now_local, now_ms};
use companion_core::error::{ErrorCode, ErrorPayload};
use companion_core::llm::create_llm;
use companion_core::proactive::{Moment, Occasion, Opening};
use companion_core::settings::{LlmProviderKind, Settings, TtsProviderKind};
use companion_core::sync::lock;
use tauri::AppHandle;
use tokio::time::MissedTickBehavior;

use crate::state::{AppState, Shared};
use crate::turns::CharacterWindow;
use crate::windows::character;

const LOOK_EVERY: Duration = Duration::from_secs(5);

/// 시간을 빨리 감는 환경 변수. `60`이면 1초를 1분으로 센다. 오래 기다리지 않고 확인할 때 쓰며,
/// 개발용 빌드에서만 동작한다.
const CLOCK_SPEED_VAR: &str = "COMPANION_CLOCK_SPEED";

/// 앱이 켜져 있는 동안 계속 돈다.
pub fn start(app: AppHandle, state: Shared) {
    let clock = Clock::new();
    tauri::async_runtime::spawn(async move {
        let mut ticks = tokio::time::interval(LOOK_EVERY / clock.speed);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticks.tick().await;
            // 따로 띄워서, 한 번 살펴보다가 문제가 생겨도 다음부터는 다시 살펴본다.
            let look = tauri::async_runtime::spawn(look(app.clone(), state.clone(), clock.now()));
            if look.await.is_err() {
                tracing::error!("쓰고 있는 앱을 살펴보다가 문제가 생겼습니다");
            }
        }
    });
}

async fn look(app: AppHandle, state: Shared, now: Moment) {
    let settings = state.settings.get();
    if !settings.proactive.enabled {
        // 꺼 두었을 때는 어떤 앱을 쓰는지 아예 확인하지 않는다.
        state.proactive.stop_observing();
        return;
    }
    let Some(sample) = sample(&state) else { return };
    let Some(occasion) = state.proactive.observe(&sample, now, &settings.proactive) else {
        return;
    };
    let busy = state.engine.is_busy() || state.listener.is_active() || state.screen.is_waiting();
    if busy || !character::is_visible(&app) {
        return;
    }
    let opening = compose(&state, &settings, &occasion).await;
    if say(&app, &state, &settings, &opening) {
        state.proactive.remember(&occasion, &opening, now.unix_ms);
        // 무슨 앱에서 무슨 말을 했는지는 로그에 남기지 않는다.
        tracing::info!("먼저 말을 걸었습니다");
    }
}

/// 설정 화면에서 미리 들어 본다. 진짜로 말을 건 것이 아니라서 쿨다운을 세지 않는다.
pub async fn preview(app: &AppHandle, state: &AppState) -> Result<(), ErrorPayload> {
    let settings = state.settings.get();
    let occasion = state.proactive.example(&settings.proactive);
    let opening = compose(state, &settings, &occasion).await;
    if say(app, state, &settings, &opening) {
        Ok(())
    } else {
        Err(ErrorCode::CompanionBusy.into())
    }
}

/// 확인하지 못하는 동안에는 한 번만 기록한다.
fn sample(state: &AppState) -> Option<ActivitySample> {
    let sampled = state.activity.sample();
    let problem = sampled.as_ref().err().map(|error| error.code);
    let mut known = lock(&state.activity_problem);
    if let Err(error) = &sampled
        && known.is_none()
    {
        tracing::warn!(%error, "쓰고 있는 앱을 확인하지 못했습니다");
    }
    *known = problem;
    sampled.ok()
}

async fn compose(state: &AppState, settings: &Settings, occasion: &Occasion) -> Opening {
    let wants_llm = settings.proactive.use_llm && settings.llm.provider != LlmProviderKind::Demo;
    let llm = if wants_llm {
        create_llm(settings, state.secrets.as_ref(), &state.http)
            .inspect_err(|error| tracing::warn!(%error, "대화 모델 없이 먼저 말을 겁니다"))
            .ok()
    } else {
        None
    };
    state
        .proactive
        .compose(occasion, settings, llm.as_deref(), now_local())
        .await
}

fn say(app: &AppHandle, state: &AppState, settings: &Settings, opening: &Opening) -> bool {
    let speak = settings.proactive.speak_aloud && settings.tts.provider != TtsProviderKind::Off;
    state
        .engine
        .announce(&opening.reply, speak, &CharacterWindow(app.clone()))
}

struct Clock {
    started: Instant,
    started_ms: i64,
    speed: u32,
}

impl Clock {
    fn new() -> Self {
        let speed = std::env::var(CLOCK_SPEED_VAR)
            .ok()
            .filter(|_| cfg!(debug_assertions))
            .and_then(|value| value.parse().ok())
            .map_or(1, |speed: u32| speed.clamp(1, 600));
        Self {
            started: Instant::now(),
            started_ms: now_ms(),
            speed,
        }
    }

    fn now(&self) -> Moment {
        let running = self.started.elapsed() * self.speed;
        let unix_ms = if self.speed == 1 {
            // 사용자가 시계를 맞추거나 PC가 잠들었다 깨어도 실제 시각을 따른다.
            now_ms()
        } else {
            self.started_ms + i64::try_from(running.as_millis()).unwrap_or(i64::MAX)
        };
        Moment { running, unix_ms }
    }
}
