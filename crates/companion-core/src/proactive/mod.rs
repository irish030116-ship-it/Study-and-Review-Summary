//! 캐릭터가 먼저 말을 거는 때와 할 말.
//!
//! 같은 앱을 정해 둔 시간 넘게 쓰면 한 번 말을 걸고, 그 뒤로 쿨다운 동안은 조용히 있는다.
//! 언제 무슨 말을 했는지 저장해 두기 때문에 앱을 껐다 켜도 쿨다운이 이어지고 같은 말을 피한다.

mod compose;
mod lines;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{NaiveDateTime, Timelike};

use crate::activity::{ActivitySample, App, AppUsage, Usage, UsageTracker};
use crate::conversation::Reply;
use crate::llm::LlmProvider;
use crate::settings::{ProactiveSettings, Settings};
use crate::storage::{Database, MessageOrigin, ProactiveRecord};
use crate::sync::lock;

/// 사용자와 이야기한 뒤 이만큼은 먼저 말을 걸지 않는다.
const QUIET_AFTER_CHAT: Duration = Duration::from_secs(3 * 60);
/// 기억해 두는 말의 개수
const HISTORY: u32 = 40;
/// 모델에게 피하라고 알려 주는 최근 말의 개수
const AVOID: usize = 5;

/// 살펴본 시각.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// 앱을 켠 뒤로 지난 시간. 시계를 고쳐도 뒤로 가지 않는다.
    pub running: Duration,
    /// 유닉스 시각(밀리초). 앱을 껐다 켜도 이어지는 쿨다운에 쓴다.
    pub unix_ms: i64,
}

/// 말을 걸 만한 상황.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occasion {
    pub app: App,
    pub used: Duration,
}

impl From<&Usage> for Occasion {
    fn from(usage: &Usage) -> Self {
        Self {
            app: usage.app.clone(),
            used: usage.used,
        }
    }
}

/// 먼저 건넬 말.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    pub reply: Reply,
    /// 같은 말을 피하려고 기록해 두는 문장
    line: String,
}

pub struct Proactive {
    db: Arc<Database>,
    usage: Mutex<UsageTracker>,
    /// 먼저 건넨 말. 최신순이다. 저장하지 못해도 쿨다운이 지켜지도록 메모리에도 둔다.
    said: Mutex<Vec<ProactiveRecord>>,
}

impl Proactive {
    pub fn new(db: Arc<Database>) -> Self {
        let said = db.recent_proactive(HISTORY).unwrap_or_else(|error| {
            tracing::warn!(%error, "먼저 건넨 말의 기록을 읽지 못했습니다");
            Vec::new()
        });
        Self {
            db,
            usage: Mutex::default(),
            said: Mutex::new(said),
        }
    }

    /// 살펴본 결과를 더하고, 지금 말을 걸 만하면 어떤 상황인지 돌려준다.
    pub fn observe(
        &self,
        sample: &ActivitySample,
        now: Moment,
        settings: &ProactiveSettings,
    ) -> Option<Occasion> {
        let occasion = lock(&self.usage)
            .observe(sample, now.running)
            .map(Occasion::from)?;
        let timing = settings.timing();
        let ready = occasion.used >= minutes(timing.threshold_minutes)
            && !sample.do_not_disturb
            && !self.is_resting(now.unix_ms, minutes(timing.cooldown_minutes))
            && !self.just_talked(now.unix_ms);
        ready.then_some(occasion)
    }

    /// 살펴보기를 멈춘다. 그동안 잰 시간도 지운다.
    pub fn stop_observing(&self) {
        *lock(&self.usage) = UsageTracker::default();
    }

    pub fn usage(&self) -> Vec<AppUsage> {
        lock(&self.usage).summary()
    }

    /// 설정 화면에서 미리 볼 때 쓰는 상황. 아직 잰 앱이 없으면 앱 이름 대신 두루 쓰는 말을 넣는다.
    pub fn example(&self, settings: &ProactiveSettings) -> Occasion {
        let threshold = minutes(settings.timing().threshold_minutes);
        let app = lock(&self.usage)
            .longest()
            .map_or_else(|| App::new("", "하던 일"), |usage| usage.app.clone());
        Occasion { app, used: threshold }
    }

    /// 건넬 말을 만든다. 대화 모델에게 부탁했다가 실패하면 준비해 둔 말로 대신한다.
    pub async fn compose(
        &self,
        occasion: &Occasion,
        settings: &Settings,
        llm: Option<&dyn LlmProvider>,
        now: NaiveDateTime,
    ) -> Opening {
        if let Some(llm) = llm {
            let recent: Vec<String> = lock(&self.said)
                .iter()
                .take(AVOID)
                .map(|record| lines::fill(&record.line, &occasion.app, occasion.used))
                .collect();
            match compose::compose(llm, settings, occasion, &recent, now).await {
                Ok(reply) => {
                    return Opening {
                        line: reply.text.clone(),
                        reply,
                    };
                }
                Err(error) => {
                    tracing::warn!(%error, "먼저 건넬 말을 만들지 못해서 준비해 둔 말을 씁니다");
                }
            }
        }
        let said = lock(&self.said);
        let recent: Vec<&str> = said.iter().map(|record| record.line.as_str()).collect();
        let is_night = now.hour() >= 23 || now.hour() < 5;
        let seed = now.and_utc().timestamp_subsec_millis() + now.num_seconds_from_midnight();
        let line = lines::pick(&recent, is_night, seed as usize);
        Opening {
            line: line.key().to_owned(),
            reply: line.say(&occasion.app, occasion.used, settings.character.speech_style),
        }
    }

    /// 말을 건넸음을 기록한다. 이때부터 쿨다운을 센다.
    pub fn remember(&self, occasion: &Occasion, opening: &Opening, unix_ms: i64) {
        let record = ProactiveRecord {
            app_id: occasion.app.id.clone(),
            line: opening.line.clone(),
            spoken_at: unix_ms,
        };
        if let Err(error) = self.db.log_proactive(&record) {
            tracing::warn!(%error, "먼저 건넨 말을 기록하지 못했습니다");
        }
        let mut said = lock(&self.said);
        said.insert(0, record);
        said.truncate(HISTORY as usize);
    }

    fn is_resting(&self, now_ms: i64, cooldown: Duration) -> bool {
        lock(&self.said)
            .first()
            .is_some_and(|last| is_within(now_ms, last.spoken_at, cooldown))
    }

    /// 먼저 건넨 말은 대화로 치지 않는다. 그 뒤에 얼마나 쉴지는 쿨다운이 정한다.
    fn just_talked(&self, now_ms: i64) -> bool {
        const LOOK_BACK: u32 = 10;
        // 읽지 못하면 끼어들지 않는 쪽을 고른다.
        self.db.recent_messages(LOOK_BACK).map_or(true, |messages| {
            messages
                .iter()
                .rfind(|message| message.origin == MessageOrigin::Chat)
                .is_some_and(|last| is_within(now_ms, last.created_at, QUIET_AFTER_CHAT))
        })
    }
}

fn minutes(value: u32) -> Duration {
    Duration::from_secs(u64::from(value) * 60)
}

/// `then`부터 `span`이 아직 지나지 않았는지. 시계를 뒤로 돌려서 `then`이 미래가 되었으면 지난 것으로 본다.
fn is_within(now_ms: i64, then_ms: i64, span: Duration) -> bool {
    u64::try_from(now_ms - then_ms).is_ok_and(|elapsed| Duration::from_millis(elapsed) < span)
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use chrono::NaiveDate;

    use super::*;
    use crate::activity::Foreground;
    use crate::error::{ErrorCode, Result};
    use crate::llm::{ChatRequest, DeltaHandler};
    use crate::settings::{ProactiveFrequency, SpeechStyle};
    use crate::storage::NewMessage;

    const STEP: u64 = 5;

    /// 편집기를 켜 두고 5초마다 살펴보는 책상.
    struct Desk {
        proactive: Proactive,
        db: Arc<Database>,
        settings: Settings,
        do_not_disturb: bool,
        seconds: u64,
    }

    impl Desk {
        fn new(threshold: u32, cooldown: u32) -> Self {
            let db = Arc::new(Database::open_in_memory().unwrap());
            let mut settings = Settings::default();
            settings.proactive.frequency = ProactiveFrequency::Custom;
            settings.proactive.custom_threshold_minutes = threshold;
            settings.proactive.custom_cooldown_minutes = cooldown;
            Self {
                proactive: Proactive::new(db.clone()),
                db,
                settings,
                do_not_disturb: false,
                seconds: 0,
            }
        }

        /// 이 시각에 켰다고 치고 `minutes` 분 동안 일한다. 말을 건 때를 분 단위로 돌려준다.
        async fn work(&mut self, minutes: u64) -> Vec<(u64, String)> {
            let mut spoken = Vec::new();
            for _ in 0..minutes * 60 / STEP {
                self.seconds += STEP;
                let sample = ActivitySample {
                    foreground: Foreground::App(App::new("code.exe", "Visual Studio Code")),
                    idle: Duration::ZERO,
                    do_not_disturb: self.do_not_disturb,
                };
                let now = Moment {
                    running: Duration::from_secs(self.seconds),
                    unix_ms: self.unix_ms(),
                };
                if let Some(occasion) = self.proactive.observe(&sample, now, &self.settings.proactive) {
                    let opening = self
                        .proactive
                        .compose(&occasion, &self.settings, None, afternoon())
                        .await;
                    self.proactive.remember(&occasion, &opening, now.unix_ms);
                    // 대화 엔진이 하는 것처럼 대화 기록에도 남긴다.
                    let reply = &opening.reply;
                    let message = NewMessage::assistant(&reply.text, reply.emotion, MessageOrigin::Proactive);
                    self.db.append_message(&message).unwrap();
                    spoken.push((self.seconds / 60, opening.reply.text));
                }
            }
            spoken
        }

        fn unix_ms(&self) -> i64 {
            crate::clock::now_ms() + i64::try_from(self.seconds * 1000).unwrap()
        }
    }

    fn afternoon() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(15, 0, 0)
            .unwrap()
    }

    #[tokio::test]
    async fn speaks_once_and_then_rests() {
        let mut desk = Desk::new(45, 60);
        assert_eq!(desk.work(44).await, []);
        let spoken = desk.work(60).await;
        assert_eq!(spoken.len(), 1, "{spoken:?}");
        assert_eq!(spoken[0].0, 45);
        // 쿨다운이 끝났는데도 계속 쓰고 있으면 다른 말을 건넨다.
        let again = desk.work(5).await;
        assert_eq!(again.len(), 1, "{again:?}");
        assert_ne!(again[0].1, spoken[0].1);
    }

    #[tokio::test]
    async fn its_own_words_do_not_count_as_a_chat() {
        let mut desk = Desk::new(1, 1);
        let minutes: Vec<_> = desk.work(4).await.into_iter().map(|(minute, _)| minute).collect();
        assert_eq!(minutes, [1, 2, 3]);
    }

    #[tokio::test]
    async fn rests_after_a_restart_too() {
        let mut desk = Desk::new(10, 60);
        assert_eq!(desk.work(11).await.len(), 1);
        desk.proactive = Proactive::new(desk.db.clone());
        assert_eq!(desk.work(55).await, []);
        assert_eq!(desk.work(6).await.len(), 1);
    }

    #[tokio::test]
    async fn waits_while_a_game_or_a_talk_is_on() {
        let mut desk = Desk::new(10, 60);
        desk.do_not_disturb = true;
        assert_eq!(desk.work(30).await, []);
        desk.do_not_disturb = false;
        assert_eq!(desk.work(1).await.len(), 1);
    }

    #[tokio::test]
    async fn does_not_interrupt_right_after_a_chat() {
        let mut desk = Desk::new(1, 60);
        desk.db.append_message(&NewMessage::user("안녕")).unwrap();
        assert_eq!(desk.work(2).await, []);
        assert_eq!(desk.work(2).await.len(), 1);
    }

    #[tokio::test]
    async fn keeps_resting_even_if_nothing_can_be_saved() {
        let mut desk = Desk::new(1, 60);
        desk.db.break_table("proactive_log");
        assert_eq!(desk.work(30).await.len(), 1);
    }

    #[test]
    fn a_clock_set_back_does_not_silence_forever() {
        let hour = Duration::from_secs(3600);
        assert!(is_within(1_000, 0, hour));
        assert!(!is_within(3_600_000, 0, hour));
        assert!(!is_within(0, 1_000, hour));
    }

    #[test]
    fn forgets_everything_when_turned_off() {
        let proactive = Proactive::new(Arc::new(Database::open_in_memory().unwrap()));
        let settings = ProactiveSettings::default();
        assert_eq!(proactive.example(&settings).app.name, "하던 일");
        let sample = ActivitySample {
            foreground: Foreground::App(App::new("code.exe", "Visual Studio Code")),
            idle: Duration::ZERO,
            do_not_disturb: false,
        };
        let now = Moment {
            running: Duration::ZERO,
            unix_ms: 0,
        };
        assert_eq!(proactive.observe(&sample, now, &settings), None);
        assert_eq!(proactive.usage()[0].name, "Visual Studio Code");
        assert_eq!(proactive.example(&settings).app.name, "Visual Studio Code");
        proactive.stop_observing();
        assert_eq!(proactive.usage(), []);
    }

    struct Offline;

    #[async_trait]
    impl LlmProvider for Offline {
        async fn stream_chat(&self, _: &ChatRequest, _: DeltaHandler<'_>) -> Result<()> {
            Err(ErrorCode::LlmUnreachable.into())
        }

        async fn list_models(&self) -> Result<Vec<String>> {
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn uses_a_prepared_line_when_the_model_fails() {
        let desk = Desk::new(45, 60);
        let mut settings = desk.settings.clone();
        settings.character.speech_style = SpeechStyle::Casual;
        let occasion = desk.proactive.example(&settings.proactive);
        let opening = desk
            .proactive
            .compose(&occasion, &settings, Some(&Offline), afternoon())
            .await;
        assert!(
            lines::LINES
                .iter()
                .any(|line| line.key() == opening.line && line.casual.len() / 2 < opening.reply.text.len())
        );
    }
}
