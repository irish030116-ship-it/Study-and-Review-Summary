//! 음성 합성(TTS).

mod openai;
mod system;

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{ErrorCode, Result};
use crate::http::HttpClients;
use crate::secrets::{SecretSlot, SecretStore};
use crate::settings::{Settings, TtsProviderKind};
use crate::voice::server::VoiceServer;

pub use openai::OpenAiSpeech;
pub use system::{SystemSpeech, SystemTts, korean_voices};

/// 글을 소리로 바꾸는 제공자.
#[async_trait]
pub trait TtsProvider: Send + Sync {
    /// 화면이 바로 재생할 수 있는 소리 파일(WAV나 MP3)을 만든다.
    async fn synthesize(&self, text: &str) -> Result<Vec<u8>>;
}

/// 운영체제에 설치된 목소리 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// `ko-KR` 같은 언어 태그
    pub language: String,
}

/// 설정에 맞는 음성 합성기를 만든다.
pub fn create_tts(
    settings: &Settings,
    secrets: &dyn SecretStore,
    http: &HttpClients,
    system: &Arc<dyn SystemSpeech>,
) -> Result<Box<dyn TtsProvider>> {
    let tts = &settings.tts;
    Ok(match tts.provider {
        TtsProviderKind::Off => return Err(ErrorCode::TtsDisabled.into()),
        TtsProviderKind::System => {
            Box::new(SystemTts::new(system.clone(), tts.system_voice.clone(), tts.rate))
        }
        TtsProviderKind::OpenaiCompatible => {
            let server = VoiceServer::configured(SecretSlot::Tts, settings, secrets, http)?;
            Box::new(OpenAiSpeech::new(server, tts))
        }
    })
}
