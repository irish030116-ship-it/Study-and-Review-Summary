//! 현재 시각. 시간에 따라 달라지는 로직은 시각을 인자로 받아 테스트할 수 있게 한다.

use chrono::{Local, NaiveDateTime, Utc};

/// 유닉스 시각(밀리초).
pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// 사용자 PC의 현지 시각.
pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}
