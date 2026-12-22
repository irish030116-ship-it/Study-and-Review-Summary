//! 한국어 날짜 표현 해석. "다음 주 금요일 오후 3시" → `2026-12-25T15:00`

use std::sync::LazyLock;

use chrono::{Datelike, Days, Months, NaiveDate, NaiveDateTime, NaiveTime, Weekday};
use regex::{Captures, Regex};

use crate::conversation::weekday_name;

/// 약속 시각. 시간을 말하지 않았으면 날짜만 안다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct When {
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
}

impl When {
    /// 저장 형식. `2026-12-25` 또는 `2026-12-25T15:00`
    pub fn to_storage(self) -> String {
        match self.time {
            Some(time) => format!("{}T{}", self.date, time.format("%H:%M")),
            None => self.date.to_string(),
        }
    }

    pub fn from_storage(text: &str) -> Option<Self> {
        let (date, time) = match text.split_once('T') {
            Some((date, time)) => (date, Some(NaiveTime::parse_from_str(time, "%H:%M").ok()?)),
            None => (text, None),
        };
        Some(Self {
            date: date.parse().ok()?,
            time,
        })
    }

    /// 오늘부터 며칠 남았는지. 지났으면 음수다.
    pub fn days_from(self, today: NaiveDate) -> i64 {
        (self.date - today).num_days()
    }

    /// 대화에 쓰기 좋은 표현. `내일(12월 23일 수요일) 오후 3시`
    pub fn describe(self, today: NaiveDate) -> String {
        let date = format!(
            "{}{}월 {}일 {}",
            if self.date.year() == today.year() {
                String::new()
            } else {
                format!("{}년 ", self.date.year())
            },
            self.date.month(),
            self.date.day(),
            weekday_name(self.date.weekday())
        );
        let relative = match self.days_from(today) {
            -1 => Some("어제"),
            0 => Some("오늘"),
            1 => Some("내일"),
            2 => Some("모레"),
            _ => None,
        };
        let mut text = match relative {
            Some(word) => format!("{word}({date})"),
            None => date,
        };
        if let Some(time) = self.time {
            text.push(' ');
            text.push_str(&describe_time_of_day(time));
        }
        text
    }
}

fn describe_time_of_day(time: NaiveTime) -> String {
    use chrono::Timelike;
    let (is_pm, hour) = time.hour12();
    let half = if is_pm { "오후" } else { "오전" };
    match time.minute() {
        0 => format!("{half} {hour}시"),
        minute => format!("{half} {hour}시 {minute}분"),
    }
}

static MONTH_DAY: LazyLock<Regex> = LazyLock::new(|| regex(r"(?:(내년)\s*)?(\d{1,2})\s*월\s*(\d{1,2})\s*일"));
static WEEKDAY: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?:(다다음|다음|이번|오는)\s*(?:주)?\s*)?([월화수목금토일])요일"));
// "이번 주 일 많아"의 "일"은 요일이 아니라서 뺀다.
static NEXT_WEEK_SHORT: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(다다음|다음|이번)\s*주\s*([월화수목금토])(?:에|\s|$)"));
static WEEKEND: LazyLock<Regex> = LazyLock::new(|| regex(r"(다다음|다음|이번)?\s*주말"));
static DAYS_LATER: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(\d{1,3}|하루|이틀|사흘|나흘|열흘|일주일|보름)\s*(일|주|주일|달|개월)?\s*(?:뒤|후|있다가)")
});
static RELATIVE_DAY: LazyLock<Regex> = LazyLock::new(|| regex(r"(오늘|내일모레|모레|글피|내일)"));
static DAY_ONLY: LazyLock<Regex> = LazyLock::new(|| regex(r"(?:(다음|이번)\s*달\s*)(\d{1,2})\s*일"));
// 마지막 "간"은 "한 시간 뒤"처럼 시각이 아닌 경우를 가려내려고 함께 읽는다.
static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(오전|오후|아침|점심|낮|저녁|밤|새벽)?\s*(\d{1,2}|한|두|세|네|다섯|여섯|일곱|여덟|아홉|열한|열두|열)\s*시(?:\s*(\d{1,2})\s*분|\s*(반)|(간))?",
    )
});

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("고정된 정규식")
}

/// 문장에서 앞으로의 날짜를 찾는다. 날짜가 없으면 `None`.
pub fn find_when(text: &str, now: NaiveDateTime) -> Option<When> {
    let today = now.date();
    let date = month_day(text, today)
        .or_else(|| day_of_month(text, today))
        .or_else(|| days_later(text, today))
        .or_else(|| weekday(text, today))
        .or_else(|| relative_day(text, today))?;
    Some(When {
        date,
        time: clock(text),
    })
}

/// 문장 안의 날짜와 시간 표현을 지운다. 기억 문장을 짧게 다듬을 때 쓴다.
pub fn strip_when(text: &str) -> String {
    let mut result = text.to_owned();
    for pattern in [
        &*MONTH_DAY,
        &*DAY_ONLY,
        &*DAYS_LATER,
        &*WEEKDAY,
        &*NEXT_WEEK_SHORT,
        &*WEEKEND,
        &*RELATIVE_DAY,
    ] {
        result = pattern.replace_all(&result, " ").into_owned();
    }
    let result = CLOCK.replace_all(&result, |captures: &Captures<'_>| {
        if captures.get(5).is_some() {
            captures[0].to_owned()
        } else {
            " ".to_owned()
        }
    });
    // 날짜 뒤에 붙어 있던 조사만 덩그러니 남은 것을 치운다.
    result
        .split_whitespace()
        .filter(|word| {
            !matches!(
                *word,
                "에" | "에는" | "엔" | "까지" | "부터" | "쯤" | "쯤에" | "정도"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn month_day(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let captures = MONTH_DAY.captures(text)?;
    let (month, day) = (number(&captures, 2)?, number(&captures, 3)?);
    if captures.get(1).is_some() {
        return NaiveDate::from_ymd_opt(today.year() + 1, month, day);
    }
    let this_year = NaiveDate::from_ymd_opt(today.year(), month, day)?;
    if this_year >= today {
        return Some(this_year);
    }
    // 12월에 "1월 5일"이라고 하면 내년이다. 얼마 지나지 않은 날짜는 지난 일을 말하는 것으로 본다.
    let recently_passed = (today - this_year).num_days() <= 60;
    if recently_passed {
        None
    } else {
        NaiveDate::from_ymd_opt(today.year() + 1, month, day)
    }
}

fn day_of_month(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let captures = DAY_ONLY.captures(text)?;
    let first = today.with_day(1)?;
    let month = if &captures[1] == "다음" {
        first.checked_add_months(Months::new(1))?
    } else {
        first
    };
    month
        .with_day(number(&captures, 2)?)
        .filter(|date| *date >= today)
}

fn days_later(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let captures = DAYS_LATER.captures(text)?;
    let unit = captures.get(2).map(|unit| unit.as_str());
    let days = match &captures[1] {
        "하루" => 1,
        "이틀" => 2,
        "사흘" => 3,
        "나흘" => 4,
        "일주일" => 7,
        "열흘" => 10,
        "보름" => 15,
        digits => {
            let count: u64 = digits.parse().ok()?;
            match unit? {
                "일" => count,
                "주" | "주일" => count * 7,
                _ => return today.checked_add_months(Months::new(count as u32)),
            }
        }
    };
    today.checked_add_days(Days::new(days))
}

fn weekday(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let (week, target) = if let Some(captures) = NEXT_WEEK_SHORT.captures(text) {
        (
            captures.get(1).map(|m| m.as_str().to_owned()),
            parse_weekday(&captures[2])?,
        )
    } else if let Some(captures) = WEEKDAY.captures(text) {
        (
            captures.get(1).map(|m| m.as_str().to_owned()),
            parse_weekday(&captures[2])?,
        )
    } else {
        let captures = WEEKEND.captures(text)?;
        (captures.get(1).map(|m| m.as_str().to_owned()), Weekday::Sat)
    };
    let monday = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
    let in_week = |weeks: u64| monday + Days::new(weeks * 7 + u64::from(target.num_days_from_monday()));
    let date = match week.as_deref() {
        Some("다다음") => in_week(2),
        Some("다음") => in_week(1),
        _ if in_week(0) >= today => in_week(0),
        // "월요일에 회의가 있어"를 수요일에 말했다면 돌아오는 월요일이다.
        _ => in_week(1),
    };
    Some(date)
}

fn relative_day(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let days = match &RELATIVE_DAY.captures(text)?[1] {
        "오늘" => 0,
        "내일" => 1,
        "글피" => 3,
        _ => 2,
    };
    today.checked_add_days(Days::new(days))
}

fn clock(text: &str) -> Option<NaiveTime> {
    let captures = CLOCK
        .captures_iter(text)
        .find(|captures| captures.get(5).is_none())?;
    let hour = match &captures[2] {
        "한" => 1,
        "두" => 2,
        "세" => 3,
        "네" => 4,
        "다섯" => 5,
        "여섯" => 6,
        "일곱" => 7,
        "여덟" => 8,
        "아홉" => 9,
        "열" => 10,
        "열한" => 11,
        "열두" => 12,
        digits => digits.parse().ok()?,
    };
    let minute = match (captures.get(3), captures.get(4)) {
        (Some(minute), _) => minute.as_str().parse().ok()?,
        (None, Some(_)) => 30,
        _ => 0,
    };
    let hour = match captures.get(1).map(|m| m.as_str()) {
        Some("오전" | "아침" | "새벽") => hour % 12,
        // "오늘 밤 12시"는 오늘이 끝나는 때다. 날짜가 하루 밀리지 않게 자정 직전으로 적는다.
        Some("밤") if hour == 12 => return NaiveTime::from_hms_opt(23, 59, 0),
        Some(_) if hour < 12 => hour + 12,
        Some(_) => hour,
        // 때를 말하지 않으면 보통 활동 시간으로 이해한다. "3시에 보자"는 오후 3시다.
        None if (1..=7).contains(&hour) => hour + 12,
        None => hour,
    };
    NaiveTime::from_hms_opt(hour, minute, 0)
}

fn number(captures: &Captures<'_>, index: usize) -> Option<u32> {
    captures.get(index)?.as_str().parse().ok()
}

fn parse_weekday(letter: &str) -> Option<Weekday> {
    Some(match letter {
        "월" => Weekday::Mon,
        "화" => Weekday::Tue,
        "수" => Weekday::Wed,
        "목" => Weekday::Thu,
        "금" => Weekday::Fri,
        "토" => Weekday::Sat,
        "일" => Weekday::Sun,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026년 12월 22일 화요일 오후 2시
    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 0, 0)
            .unwrap()
    }

    fn stored(text: &str) -> Option<String> {
        find_when(text, now()).map(When::to_storage)
    }

    #[test]
    fn understands_common_expressions() {
        for (text, expected) in [
            ("내일 병원 예약이 있어", "2026-12-23"),
            ("모레 3시에 친구 만나기로 했어", "2026-12-24T15:00"),
            ("내일모레 시험이야", "2026-12-24"),
            ("이번 주 금요일 저녁 7시에 회식이야", "2026-12-25T19:00"),
            ("다음 주 월요일 오전 10시 면접", "2026-12-28T10:00"),
            ("다음주 수요일에 발표해", "2026-12-30"),
            ("다음 주 목에 여행 가", "2026-12-31"),
            ("월요일에 회의가 있어", "2026-12-28"),
            ("12월 25일은 엄마 생신이야", "2026-12-25"),
            ("1월 5일 오후 2시 30분에 건강검진", "2027-01-05T14:30"),
            ("3일 뒤에 이사해", "2026-12-25"),
            ("일주일 뒤에 치과 가야 해", "2026-12-29"),
            ("2주 후에 출장", "2027-01-05"),
            ("이번 주말에 등산 가기로 했어", "2026-12-26"),
            ("다음 달 3일에 월세 내야 해", "2027-01-03"),
            ("오늘 밤 12시에 마감", "2026-12-22T23:59"),
            ("오늘 저녁에 한 시간 동안 회의", "2026-12-22"),
            ("내일 열두 시 반에 점심 약속", "2026-12-23T12:30"),
            ("토요일 세 시에 결혼식", "2026-12-26T15:00"),
        ] {
            assert_eq!(stored(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn ignores_sentences_without_future_dates() {
        for text in [
            "안녕하세요",
            "요일이 헷갈려",
            "12월 1일에 다녀왔어",
            "13월 40일",
            "일이 많아서 힘들어",
            "시간이 없어",
            "이번 주 일 너무 많아",
        ] {
            assert_eq!(stored(text), None, "{text}");
        }
    }

    #[test]
    fn storage_round_trip() {
        for text in ["2026-12-25", "2026-12-25T15:00"] {
            assert_eq!(When::from_storage(text).unwrap().to_storage(), text);
        }
        assert_eq!(When::from_storage("언젠가"), None);
    }

    #[test]
    fn describes_relative_to_today() {
        let describe = |text: &str| When::from_storage(text).unwrap().describe(now().date());
        assert_eq!(describe("2026-12-23T15:00"), "내일(12월 23일 수요일) 오후 3시");
        assert_eq!(describe("2026-12-25"), "12월 25일 금요일");
        assert_eq!(
            describe("2027-01-05T09:30"),
            "2027년 1월 5일 화요일 오전 9시 30분"
        );
    }

    #[test]
    fn strips_date_words() {
        assert_eq!(strip_when("다음 주 금요일 오후 3시에 치과 예약"), "치과 예약");
        assert_eq!(strip_when("내일까지 과제 제출"), "과제 제출");
        assert_eq!(strip_when("내일 한 시간 동안 회의"), "한 시간 동안 회의");
    }
}
