use std::sync::Arc;

use super::{DemoLlm, LlmProvider, OpenAiCompatible};
use crate::error::Result;
use crate::http::HttpClients;
use crate::secrets::{SecretSlot, SecretStore, configured_key};
use crate::settings::{LlmProviderKind, Settings, SpeechStyle};

/// 설정에 맞는 대화 모델을 만든다. 설정이 바뀌면 다음 대화부터 새 모델을 쓴다.
pub fn create_llm(
    settings: &Settings,
    secrets: &dyn SecretStore,
    http: &HttpClients,
) -> Result<Arc<dyn LlmProvider>> {
    Ok(match settings.llm.provider {
        LlmProviderKind::Demo => {
            let casual = settings.character.speech_style == SpeechStyle::Casual;
            Arc::new(DemoLlm::new(casual))
        }
        LlmProviderKind::OpenaiCompatible => {
            let endpoint = settings.endpoint(SecretSlot::Llm)?;
            let (key, _) = configured_key(SecretSlot::Llm, settings, secrets)?;
            Arc::new(OpenAiCompatible::new(
                http.clone(),
                endpoint,
                &settings.llm.model,
                key,
            ))
        }
    })
}
