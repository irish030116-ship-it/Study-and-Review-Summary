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

impl Expression {
    pub const ALL: [Self; 6] = [
        Self::Neutral,
        Self::Joy,
        Self::Surprise,
        Self::Sleepy,
        Self::Worry,
        Self::Shy,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Joy => "joy",
            Self::Surprise => "surprise",
            Self::Sleepy => "sleepy",
            Self::Worry => "worry",
            Self::Shy => "shy",
        }
    }

    /// 저장된 값을 읽는다. 정확한 이름만 받는다.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.as_str() == name)
    }

    /// LLM이 쓴 값을 읽는다. 작은 모델은 한국어나 비슷한 말로 답할 때가 있어서 너그럽게 받는다.
    pub fn parse_lenient(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        if let Some(exact) = Self::parse(&name) {
            return Some(exact);
        }
        Some(match name.as_str() {
            "기본" | "평온" | "보통" | "중립" | "calm" | "normal" | "default" => Self::Neutral,
            "기쁨" | "행복" | "웃음" | "신남" | "happy" | "happiness" | "smile" | "excited" | "love" => {
                Self::Joy
            }
            "놀람" | "놀라움" | "surprised" | "shock" | "shocked" | "curious" => Self::Surprise,
            "졸림" | "피곤" | "나른함" | "tired" | "sleep" | "bored" => Self::Sleepy,
            "걱정" | "슬픔" | "불안" | "미안" | "화남" | "worried" | "sad" | "sadness" | "concern"
            | "concerned" | "angry" | "anger" | "sorry" | "fear" => Self::Worry,
            "부끄러움" | "수줍음" | "민망" | "embarrassed" | "blush" | "bashful" => Self::Shy,
            _ => return None,
        })
    }
}

/// 표정과 그 강도(0.0~1.0).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Emotion {
    pub expression: Expression,
    pub intensity: f32,
}

impl Emotion {
    pub const NEUTRAL: Self = Self {
        expression: Expression::Neutral,
        intensity: 0.3,
    };

    /// 강도는 0.0~1.0으로 맞춘다. 숫자가 아니면 0.5로 본다.
    pub fn new(expression: Expression, intensity: f32) -> Self {
        let intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            0.5
        };
        Self {
            expression,
            intensity,
        }
    }
}

impl Default for Emotion {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_all_required_expressions() {
        for expression in Expression::ALL {
            assert_eq!(Expression::parse(expression.as_str()), Some(expression));
        }
        assert_eq!(Expression::ALL.len(), 6);
    }

    #[test]
    fn understands_synonyms_from_models() {
        assert_eq!(Expression::parse_lenient(" 기쁨 "), Some(Expression::Joy));
        assert_eq!(Expression::parse_lenient("Embarrassed"), Some(Expression::Shy));
        assert_eq!(Expression::parse_lenient("sad"), Some(Expression::Worry));
        assert_eq!(Expression::parse_lenient("춤추기"), None);
    }

    #[test]
    fn intensity_is_clamped() {
        assert_eq!(Emotion::new(Expression::Joy, 3.0).intensity, 1.0);
        assert_eq!(Emotion::new(Expression::Joy, -1.0).intensity, 0.0);
        assert_eq!(Emotion::new(Expression::Joy, f32::NAN).intensity, 0.5);
    }
}
