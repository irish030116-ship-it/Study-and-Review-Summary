use std::time::Duration;

use serde::Serialize;
use ts_rs::TS;

use super::{ActivitySample, App, Foreground};

/// 이만큼 입력이 없으면 자리를 비웠거나 영상을 보는 중으로 보고 시간을 더하지 않는다.
const AWAY_AFTER: Duration = Duration::from_secs(3 * 60);
/// 이만큼 쓰지 않은 앱은 쉬었다 온 것으로 보고 처음부터 다시 잰다.
///
/// 잠깐 다른 앱에 다녀오는 일은 흔하다. 바로 처음부터 재면 편집기와 브라우저를 오가며
/// 오래 일한 사람에게는 한 번도 말을 걸지 못한다.
const RESET_AFTER: Duration = Duration::from_secs(5 * 60);
/// 살펴본 간격이 이보다 벌어졌으면 PC가 잠들어 있던 것으로 보고 그 시간은 더하지 않는다.
const LONGEST_STEP: Duration = Duration::from_secs(30);

/// 앱 하나를 쉬지 않고 쓴 시간.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub app: App,
    pub used: Duration,
    last_used: Duration,
}

/// 설정 화면에 보여 주는 앱별 사용 시간.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppUsage {
    pub name: String,
    pub seconds: u32,
    /// 지금 쓰고 있는지
    pub active: bool,
}

/// 살펴본 결과를 모아서 앱마다 사용 시간을 잰다.
#[derive(Debug, Default)]
pub struct UsageTracker {
    apps: Vec<Usage>,
    /// 지난번에 살펴본 때
    checked_at: Duration,
    /// 지난번에 쓰고 있던 앱
    active: Option<String>,
}

impl UsageTracker {
    /// 지금 쓰는 앱의 사용 시간을 돌려준다. 앱을 쓰지 않으면 `None`이다.
    ///
    /// `now`에는 앱을 켠 뒤로 지난 시간처럼 뒤로 가지 않는 시계의 값을 넣는다.
    pub fn observe(&mut self, sample: &ActivitySample, now: Duration) -> Option<&Usage> {
        let step = now.saturating_sub(self.checked_at);
        self.checked_at = now;
        self.apps
            .retain(|usage| now.saturating_sub(usage.last_used) < RESET_AFTER);

        let before = self.active.take();
        let Foreground::App(app) = &sample.foreground else {
            return None;
        };
        if sample.idle >= AWAY_AFTER {
            return None;
        }
        let index = match self.apps.iter().position(|usage| usage.app.id == app.id) {
            Some(index) => index,
            None => {
                self.apps.push(Usage {
                    app: app.clone(),
                    used: Duration::ZERO,
                    last_used: now,
                });
                self.apps.len() - 1
            }
        };
        let usage = self.apps.get_mut(index)?;
        if before.as_ref() == Some(&app.id) && step <= LONGEST_STEP {
            usage.used += step;
        }
        usage.last_used = now;
        self.active = Some(app.id.clone());
        Some(usage)
    }

    /// 가장 오래 쓴 앱.
    pub fn longest(&self) -> Option<&Usage> {
        self.apps.iter().max_by_key(|usage| usage.used)
    }

    /// 오래 쓴 순서로 늘어놓은 목록.
    pub fn summary(&self) -> Vec<AppUsage> {
        let mut apps: Vec<&Usage> = self.apps.iter().collect();
        apps.sort_by_key(|usage| std::cmp::Reverse(usage.used));
        apps.into_iter()
            .map(|usage| AppUsage {
                name: usage.app.name.clone(),
                seconds: u32::try_from(usage.used.as_secs()).unwrap_or(u32::MAX),
                active: self.active.as_ref() == Some(&usage.app.id),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_secs(5);

    /// 5초마다 살펴보면서 시간을 흘려보낸다.
    #[derive(Default)]
    struct Desk {
        tracker: UsageTracker,
        now: Duration,
    }

    impl Desk {
        fn look(&mut self, foreground: Foreground, idle: Duration) -> Option<Duration> {
            let sample = ActivitySample {
                foreground,
                idle,
                do_not_disturb: false,
            };
            self.tracker.observe(&sample, self.now).map(|usage| usage.used)
        }

        fn pass(&mut self, foreground: &Foreground, minutes: u64) -> Option<Duration> {
            let mut used = None;
            for _ in 0..minutes * 60 / STEP.as_secs() {
                self.now += STEP;
                used = self.look(foreground.clone(), Duration::ZERO);
            }
            used
        }
    }

    fn app(name: &str) -> Foreground {
        Foreground::App(App::new(name, name))
    }

    fn minutes(value: u64) -> Duration {
        Duration::from_secs(value * 60)
    }

    #[test]
    fn adds_up_the_time_in_one_app() {
        let mut desk = Desk::default();
        desk.look(app("code"), Duration::ZERO);
        assert_eq!(desk.pass(&app("code"), 45), Some(minutes(45)));
    }

    #[test]
    fn short_visits_to_other_apps_do_not_start_over() {
        let mut desk = Desk::default();
        desk.look(app("code"), Duration::ZERO);
        desk.pass(&app("code"), 20);
        for elsewhere in [app("browser"), Foreground::Companion, Foreground::Nothing] {
            desk.pass(&elsewhere, 4);
            desk.look(app("code"), Duration::ZERO);
        }
        // 다른 곳에 있던 시간은 더하지 않는다.
        assert_eq!(desk.pass(&app("code"), 10), Some(minutes(30)));
    }

    #[test]
    fn a_real_break_starts_over() {
        let mut desk = Desk::default();
        desk.look(app("code"), Duration::ZERO);
        desk.pass(&app("code"), 40);
        desk.pass(&app("browser"), 6);
        desk.look(app("code"), Duration::ZERO);
        assert_eq!(desk.pass(&app("code"), 1), Some(minutes(1)));
        assert_eq!(desk.tracker.summary().len(), 1 + 1);
    }

    #[test]
    fn time_away_from_the_desk_is_not_counted() {
        let mut desk = Desk::default();
        desk.look(app("code"), Duration::ZERO);
        desk.pass(&app("code"), 10);
        desk.now += STEP;
        assert_eq!(desk.look(app("code"), minutes(3)), None);
        // 자리를 오래 비웠다 돌아오면 처음부터 다시 잰다.
        desk.now += minutes(6);
        assert_eq!(desk.look(app("code"), Duration::ZERO), Some(Duration::ZERO));
    }

    #[test]
    fn a_sleeping_computer_is_not_counted() {
        let mut desk = Desk::default();
        desk.look(app("code"), Duration::ZERO);
        desk.pass(&app("code"), 10);
        desk.now += minutes(4);
        assert_eq!(desk.look(app("code"), Duration::ZERO), Some(minutes(10)));
    }

    #[test]
    fn summary_lists_the_longest_first() {
        let mut desk = Desk::default();
        desk.look(app("browser"), Duration::ZERO);
        desk.pass(&app("browser"), 2);
        desk.look(app("code"), Duration::ZERO);
        desk.pass(&app("code"), 3);
        let summary = desk.tracker.summary();
        let names: Vec<_> = summary.iter().map(|usage| usage.name.as_str()).collect();
        assert_eq!(names, ["code", "browser"]);
        assert_eq!(summary[0].seconds, 180);
        assert!(summary[0].active && !summary[1].active);
        assert_eq!(desk.tracker.longest().unwrap().app.name, "code");
    }
}
