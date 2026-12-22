//! 캐릭터 표정과 감정 강도.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 캐릭터가 지을 수 있는 표정. 캐릭터 팩은 이 이름으로 프레임을 제공한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Expression {
    /// 기본
    #[default]
    Neutral,
    /// 기쁨
    Joy,
    /// 놀람
    Surprise,
    /// 졸림
    Sleepy,
    /// 걱정
    Worry,
    /// 부끄러움
    Shy,
}

/// 표정과 그 강도(0.0~1.0).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Emotion {
    pub expression: Expression,
    pub intensity: f32,
}
