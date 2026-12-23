//! 사용자 설정.
//!
//! 설정 값의 의미와 허용 범위를 이 모듈이 책임진다. 화면은 바뀐 부분만 JSON으로 보내고,
//! [`Settings::merged`]가 합친 다음 [`Settings::sanitized`]로 범위를 맞춘다.

mod store;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::endpoint::Endpoint;
use crate::error::{AppError, ErrorCode, Result};
use crate::secrets::SecretSlot;

pub use store::SettingsStore;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    pub character: CharacterSettings,
    pub window: WindowSettings,
    pub llm: LlmSettings,
    pub stt: SttSettings,
    pub tts: TtsSettings,
    pub proactive: ProactiveSettings,
    pub memory: MemorySettings,
    pub screen: ScreenSettings,
}

/// 캐릭터의 이름, 성격, 말투.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct CharacterSettings {
    /// 캐릭터 팩 폴더 이름
    pub pack_id: String,
    pub name: String,
    /// 사용자를 부르는 말. 비어 있으면 특별한 호칭 없이 말한다.
    pub user_nickname: String,
    pub personality: String,
    pub speech_style: SpeechStyle,
    /// `speech_style`이 `custom`일 때 쓰는 설명
    pub custom_speech_style: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SpeechStyle {
    /// 자연스러운 존댓말
    #[default]
    Polite,
    /// 친한 친구 같은 반말
    Casual,
    /// 직접 적은 말투
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct WindowSettings {
    /// 캐릭터 크기 배율
    pub scale: f64,
    pub always_on_top: bool,
    /// 캐릭터 주변의 투명한 부분을 클릭하면 뒤에 있는 창이 눌리게 한다.
    pub click_through: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LlmProviderKind {
    /// 서버 없이 정해진 말로 답하는 체험 모드
    #[default]
    Demo,
    /// OpenAI 호환 API(OpenAI, Ollama, LM Studio, llama.cpp, 미니 서버 등)
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct LlmSettings {
    pub provider: LlmProviderKind,
    pub base_url: String,
    pub model: String,
    /// `None`이면 이 PC나 같은 네트워크의 모델에는 앱이 고른 값을 쓰고, 클라우드 모델에는 보내지 않는다.
    pub temperature: Option<f32>,
    /// `None`이면 제한하지 않는다. 추론 모델은 생각하는 토큰까지 세기 때문에 작게 잡으면 빈 답이 온다.
    pub max_output_tokens: Option<u32>,
    /// 답하기 전에 생각하는 과정을 쓸지. 끌 수 없는 모델에서는 그대로 생각한다.
    pub think: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SttProviderKind {
    Off,
    /// 내 PC에서 실행하는 Whisper
    #[default]
    LocalWhisper,
    /// OpenAI 호환 `/audio/transcriptions`
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct SttSettings {
    pub provider: SttProviderKind,
    /// 로컬 Whisper 모델 이름
    pub whisper_model: String,
    pub base_url: String,
    pub model: String,
    /// 말을 멈춘 뒤 녹음을 끝낼 때까지 기다리는 시간
    pub silence_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TtsProviderKind {
    Off,
    /// 운영체제에 들어 있는 음성
    #[default]
    System,
    /// OpenAI 호환 `/audio/speech`
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct TtsSettings {
    pub provider: TtsProviderKind,
    /// 운영체제 음성 식별자. `None`이면 한국어 음성을 알아서 고른다.
    pub system_voice: Option<String>,
    pub base_url: String,
    /// 비어 있으면 서버 기본값
    pub model: String,
    /// 비어 있으면 서버 기본값
    pub voice: String,
    /// 말하는 속도 배율
    pub rate: f32,
    /// 0.0~1.0
    pub volume: f32,
}

/// 캐릭터가 먼저 말을 거는 빈도.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProactiveFrequency {
    Rare,
    #[default]
    Normal,
    Often,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ProactiveSettings {
    pub enabled: bool,
    pub frequency: ProactiveFrequency,
    /// 빈도가 `custom`일 때: 같은 앱을 이만큼 쓰면 말을 건다(분).
    pub custom_threshold_minutes: u32,
    /// 빈도가 `custom`일 때: 한 번 말한 뒤 쉬는 시간(분).
    pub custom_cooldown_minutes: u32,
    /// 먼저 거는 말도 소리로 들려줄지.
    pub speak_aloud: bool,
    /// 문장을 LLM으로 만들지. 켜면 앱 이름과 사용 시간이 LLM 서버로 전송된다.
    pub use_llm: bool,
}

/// 실제로 적용되는 선제 발화 시간.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProactiveTiming {
    pub threshold_minutes: u32,
    pub cooldown_minutes: u32,
}

impl ProactiveSettings {
    pub fn timing(&self) -> ProactiveTiming {
        let (threshold_minutes, cooldown_minutes) = match self.frequency {
            ProactiveFrequency::Rare => (90, 120),
            ProactiveFrequency::Normal => (45, 60),
            ProactiveFrequency::Often => (25, 30),
            ProactiveFrequency::Custom => (self.custom_threshold_minutes, self.custom_cooldown_minutes),
        };
        ProactiveTiming {
            threshold_minutes,
            cooldown_minutes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct MemorySettings {
    /// 대화할 때 관련 기억을 함께 참고할지.
    pub enabled: bool,
    /// 대화에서 취향과 약속을 자동으로 기억할지.
    pub auto_extract: bool,
}

/// 화면 보기. 사용자가 직접 켜기 전에는 어떤 경로로도 화면을 가져오지 않는다.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ScreenSettings {
    pub enabled: bool,
}

pub const DEFAULT_PERSONALITY: &str =
    "따뜻하고 차분하지만 가끔 장난스럽다. 사용자의 이야기를 잘 들어 주고, 작은 일에도 진심으로 기뻐한다.";

impl Default for CharacterSettings {
    fn default() -> Self {
        Self {
            pack_id: "morak".into(),
            name: "모락".into(),
            user_nickname: String::new(),
            personality: DEFAULT_PERSONALITY.into(),
            speech_style: SpeechStyle::default(),
            custom_speech_style: String::new(),
        }
    }
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            always_on_top: true,
            click_through: true,
        }
    }
}

impl Default for LlmSettings {
    fn default() -> Self {
        Self {
            provider: LlmProviderKind::default(),
            base_url: "http://localhost:11434/v1".into(),
            model: String::new(),
            temperature: None,
            max_output_tokens: None,
            think: false,
        }
    }
}

impl Default for SttSettings {
    fn default() -> Self {
        Self {
            provider: SttProviderKind::default(),
            whisper_model: "small".into(),
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-transcribe".into(),
            silence_ms: 1200,
        }
    }
}

impl Default for TtsSettings {
    fn default() -> Self {
        Self {
            provider: TtsProviderKind::default(),
            system_voice: None,
            // OpenAI는 `/audio/speech`를 2027년 1월에 끝내서, 직접 실행하는 서버 주소로 시작한다.
            base_url: "http://localhost:8000/v1".into(),
            model: String::new(),
            voice: String::new(),
            rate: 1.0,
            volume: 0.8,
        }
    }
}

impl Default for ProactiveSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            frequency: ProactiveFrequency::default(),
            custom_threshold_minutes: 45,
            custom_cooldown_minutes: 60,
            speak_aloud: true,
            use_llm: false,
        }
    }
}

impl Default for MemorySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_extract: true,
        }
    }
}

impl Settings {
    /// 기능별로 설정한 서버 주소.
    pub fn endpoint(&self, slot: SecretSlot) -> Result<Endpoint> {
        Endpoint::parse(match slot {
            SecretSlot::Llm => &self.llm.base_url,
            SecretSlot::Stt => &self.stt.base_url,
            SecretSlot::Tts => &self.tts.base_url,
        })
    }

    /// 바뀐 부분만 담은 JSON을 합친다. 모르는 항목은 무시하고, 형식이 틀리면 아무것도 바꾸지 않는다.
    pub fn merged(&self, patch: &Value) -> Result<Self> {
        let invalid = |detail: &str| AppError::new(ErrorCode::InvalidInput, detail.to_owned());
        if !patch.is_object() {
            return Err(invalid("settings patch is not an object"));
        }
        let mut value = serde_json::to_value(self).map_err(|_| invalid("settings serialize"))?;
        merge_json(&mut value, patch);
        let merged: Self = serde_json::from_value(value).map_err(|_| invalid("settings patch type"))?;
        Ok(merged.sanitized())
    }

    /// 허용 범위를 벗어난 값을 바로잡는다. 저장할 때와 읽을 때 모두 거친다.
    pub fn sanitized(mut self) -> Self {
        let defaults = Self::default();

        let c = &mut self.character;
        c.name = clip(&c.name, 20);
        if c.name.is_empty() {
            c.name.clone_from(&defaults.character.name);
        }
        c.user_nickname = clip(&c.user_nickname, 20);
        c.personality = clip(&c.personality, 600);
        if c.personality.is_empty() {
            c.personality.clone_from(&defaults.character.personality);
        }
        c.custom_speech_style = clip(&c.custom_speech_style, 300);
        if c.pack_id.is_empty() || !c.pack_id.chars().all(is_pack_id_char) {
            c.pack_id.clone_from(&defaults.character.pack_id);
        }

        self.window.scale = clamp_f64(self.window.scale, 0.5, 2.0, defaults.window.scale);

        let llm = &mut self.llm;
        llm.base_url = llm.base_url.trim().to_owned();
        llm.model = clip(&llm.model, 200);
        llm.temperature = llm.temperature.map(|t| clamp_f32(t, 0.0, 2.0, 1.0));
        llm.max_output_tokens = llm.max_output_tokens.map(|n| n.clamp(64, 32_000));

        let stt = &mut self.stt;
        stt.base_url = stt.base_url.trim().to_owned();
        stt.model = clip(&stt.model, 200);
        stt.whisper_model = clip(&stt.whisper_model, 60);
        stt.silence_ms = stt.silence_ms.clamp(500, 4000);

        let tts = &mut self.tts;
        tts.base_url = tts.base_url.trim().to_owned();
        tts.model = clip(&tts.model, 200);
        tts.voice = clip(&tts.voice, 100);
        tts.rate = clamp_f32(tts.rate, 0.5, 2.0, defaults.tts.rate);
        tts.volume = clamp_f32(tts.volume, 0.0, 1.0, defaults.tts.volume);

        let proactive = &mut self.proactive;
        proactive.custom_threshold_minutes = proactive.custom_threshold_minutes.clamp(1, 600);
        proactive.custom_cooldown_minutes = proactive.custom_cooldown_minutes.clamp(1, 1440);
        self
    }
}

fn is_pack_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}

/// 앞뒤 공백을 지우고 글자 수를 제한한다.
fn clip(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
}

fn clamp_f64(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn clamp_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// 객체끼리는 안쪽까지 합치고, 그 밖의 값은 통째로 바꾼다. 없던 키는 더하지 않는다.
fn merge_json(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(target), Value::Object(patch)) => {
            for (key, value) in patch {
                if let Some(slot) = target.get_mut(key) {
                    merge_json(slot, value);
                }
            }
        }
        (target, patch) => *target = patch.clone(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn privacy_sensitive_features_are_off_by_default() {
        let settings = Settings::default();
        assert!(!settings.screen.enabled, "화면 보기는 기본값이 꺼짐이어야 한다");
        assert!(
            !settings.proactive.use_llm,
            "앱 사용 정보는 기본값으로 외부에 보내지 않는다"
        );
        assert_eq!(settings.llm.provider, LlmProviderKind::Demo);
        assert_eq!(settings.character.speech_style, SpeechStyle::Polite);
    }

    #[test]
    fn patch_changes_only_what_was_sent() {
        let base = Settings::default();
        let next = base
            .merged(&json!({"character": {"name": "  단풍 "}, "window": {"scale": 1.5}}))
            .unwrap();
        assert_eq!(next.character.name, "단풍");
        assert_eq!(next.window.scale, 1.5);
        assert_eq!(next.character.personality, base.character.personality);
        assert_eq!(next.llm, base.llm);
    }

    #[test]
    fn patch_can_clear_optional_values() {
        let base = Settings::default()
            .merged(&json!({"llm": {"temperature": 0.7}}))
            .unwrap();
        assert_eq!(base.llm.temperature, Some(0.7));
        let cleared = base.merged(&json!({"llm": {"temperature": null}})).unwrap();
        assert_eq!(cleared.llm.temperature, None);
    }

    #[test]
    fn broken_patch_is_rejected_as_a_whole() {
        let base = Settings::default();
        for patch in [
            json!("text"),
            json!({"window": {"scale": "크게"}}),
            json!({"character": {"speechStyle": "unknown"}}),
        ] {
            let error = base.merged(&patch).unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidInput);
        }
        let ignored = base
            .merged(&json!({"unknown": {"a": 1}, "window": {"b": 2}}))
            .unwrap();
        assert_eq!(ignored, base);
    }

    #[test]
    fn values_are_kept_in_range() {
        let next = Settings::default()
            .merged(&json!({
                "character": {"name": "", "packId": "../secret"},
                "window": {"scale": 99},
                "tts": {"rate": 0.01, "volume": 7},
                "stt": {"silenceMs": 10},
                "proactive": {"customThresholdMinutes": 0, "customCooldownMinutes": 999999},
            }))
            .unwrap();
        assert_eq!(next.character.name, "모락");
        assert_eq!(next.character.pack_id, "morak");
        assert_eq!(next.window.scale, 2.0);
        assert_eq!((next.tts.rate, next.tts.volume), (0.5, 1.0));
        assert_eq!(next.stt.silence_ms, 500);
        assert_eq!(next.proactive.custom_threshold_minutes, 1);
        assert_eq!(next.proactive.custom_cooldown_minutes, 1440);
    }

    #[test]
    fn frequency_decides_timing() {
        let timing = |frequency| {
            ProactiveSettings {
                frequency,
                custom_threshold_minutes: 7,
                custom_cooldown_minutes: 9,
                ..Default::default()
            }
            .timing()
        };
        let rare = timing(ProactiveFrequency::Rare);
        let normal = timing(ProactiveFrequency::Normal);
        let often = timing(ProactiveFrequency::Often);
        assert!(rare.threshold_minutes > normal.threshold_minutes);
        assert!(normal.threshold_minutes > often.threshold_minutes);
        let custom = timing(ProactiveFrequency::Custom);
        assert_eq!((custom.threshold_minutes, custom.cooldown_minutes), (7, 9));
    }

    #[test]
    fn older_saved_settings_still_load() {
        // 예전 버전에서 저장해 일부 항목이 없는 경우
        let loaded: Settings = serde_json::from_value(json!({"character": {"name": "솔"}})).unwrap();
        assert_eq!(loaded.character.name, "솔");
        assert_eq!(loaded.window, WindowSettings::default());
    }
}
