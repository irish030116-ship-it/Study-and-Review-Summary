//! 음성 인식(STT).

mod clean;
mod models;
mod openai;

use std::path::Path;

use async_trait::async_trait;

use super::recording::Recording;
use super::server::VoiceServer;
use crate::error::{ErrorCode, Result};
use crate::http::HttpClients;
use crate::secrets::{SecretSlot, SecretStore};
use crate::settings::{Settings, SttProviderKind};

pub use clean::clean_transcript;
pub use models::{WhisperModel, WhisperModels};
pub use openai::OpenAiTranscription;

/// 음성을 글로 바꾸는 제공자.
#[async_trait]
pub trait SttProvider: Send {
    /// 한국어로 말한 녹음을 글로 바꾼다.
    async fn transcribe(&mut self, audio: &Recording) -> Result<String>;
}

/// 이 PC 안에서 돌아가는 Whisper. 구현은 `companion-platform`에 있다.
pub trait WhisperEngine: Send + Sync {
    /// 이 앱에서 쓸 수 있는지. 빼고 빌드했으면 큰 모델을 내려받기 전에 알려야 한다.
    fn check(&self) -> Result<()> {
        Ok(())
    }

    /// 모델을 읽기 시작한다. 다 읽을 때까지 기다리지 않는다.
    fn start(&self, model: &Path) -> Result<Box<dyn SttProvider>>;
}

/// 설정에 맞는 음성 인식기를 준비한다.
///
/// 녹음을 시작하기 전에 부른다. 준비가 안 됐으면 말하기 전에 알릴 수 있고,
/// 모델을 읽는 시간은 말하는 시간에 묻힌다.
pub fn create_stt(
    settings: &Settings,
    secrets: &dyn SecretStore,
    http: &HttpClients,
    models: &WhisperModels,
    whisper: &dyn WhisperEngine,
) -> Result<Box<dyn SttProvider>> {
    match settings.stt.provider {
        SttProviderKind::Off => Err(ErrorCode::SttDisabled.into()),
        SttProviderKind::LocalWhisper => {
            whisper.check()?;
            whisper.start(&models.installed(&settings.stt.whisper_model)?)
        }
        SttProviderKind::OpenaiCompatible => {
            let server = VoiceServer::configured(SecretSlot::Stt, settings, secrets, http)?;
            Ok(Box::new(OpenAiTranscription::new(server, &settings.stt)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::InMemorySecretStore;

    struct Engine {
        included: bool,
    }

    impl WhisperEngine for Engine {
        fn check(&self) -> Result<()> {
            if self.included {
                Ok(())
            } else {
                Err(ErrorCode::SttNotIncluded.into())
            }
        }

        fn start(&self, _: &Path) -> Result<Box<dyn SttProvider>> {
            panic!("모델이 없으면 시작하지 않는다");
        }
    }

    #[test]
    fn says_it_is_not_included_before_asking_for_a_model() {
        let dir = tempfile::tempdir().unwrap();
        let http = HttpClients::new().unwrap();
        let models = WhisperModels::new(dir.path().to_owned(), http.clone());
        let problem = |included| {
            create_stt(
                &Settings::default(),
                &InMemorySecretStore::default(),
                &http,
                &models,
                &Engine { included },
            )
            .err()
            .map(|error| error.code)
        };
        assert_eq!(problem(true), Some(ErrorCode::SttModelMissing));
        assert_eq!(problem(false), Some(ErrorCode::SttNotIncluded));
    }
}
