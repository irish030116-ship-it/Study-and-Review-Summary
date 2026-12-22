//! OpenAI 호환 `/audio/transcriptions` 어댑터.

use std::time::{Duration, Instant};

use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;

use super::SttProvider;
use crate::error::{AppError, ErrorCode, Result};
use crate::settings::SttSettings;
use crate::voice::recording::Recording;
use crate::voice::server::VoiceServer;

const TIMEOUT: Duration = Duration::from_secs(60);

pub struct OpenAiTranscription {
    server: VoiceServer,
    model: String,
}

impl OpenAiTranscription {
    pub fn new(server: VoiceServer, settings: &SttSettings) -> Self {
        Self {
            server,
            model: settings.model.trim().to_owned(),
        }
    }
}

#[async_trait]
impl SttProvider for OpenAiTranscription {
    async fn transcribe(&mut self, audio: &Recording) -> Result<String> {
        #[derive(Deserialize)]
        struct Transcription {
            text: String,
        }

        let started = Instant::now();
        let file = Part::bytes(audio.to_wav())
            .file_name("speech.wav")
            .mime_str("audio/wav")
            .map_err(|_| AppError::internal("audio mime type"))?;
        let form = Form::new()
            .part("file", file)
            .text("model", self.model.clone())
            .text(language_field(&self.model), "ko")
            .text("response_format", "json");
        let request = self.server.post("audio/transcriptions").multipart(form);
        let answer: Transcription = self
            .server
            .send(request, TIMEOUT)
            .await?
            .json()
            .await
            .map_err(|_| AppError::new(ErrorCode::VoiceServerFailed, "unexpected response body"))?;
        tracing::info!(
            host = self.server.host(),
            model = %self.model,
            audio_ms = audio.duration().as_millis() as u64,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "음성 인식 완료"
        );
        Ok(answer.text)
    }
}

/// OpenAI의 새 모델은 예상 언어를 목록으로 받고, `language`를 함께 보내면 거절한다.
fn language_field(model: &str) -> &'static str {
    if model.starts_with("gpt-transcribe") {
        "languages[]"
    } else {
        "language"
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::HttpClients;
    use crate::secrets::{InMemorySecretStore, Secret, SecretSlot, SecretStore};
    use crate::settings::Settings;

    async fn transcribe(server: &MockServer, model: &str) -> Result<String> {
        let mut settings = Settings::default();
        settings.stt.base_url = format!("{}/v1", server.uri());
        settings.stt.model = model.into();
        let secrets = InMemorySecretStore::default();
        secrets.set(SecretSlot::Stt, &Secret::new("voice-key").unwrap())?;
        let http = HttpClients::new()?;
        let voice_server = VoiceServer::configured(SecretSlot::Stt, &settings, &secrets, &http)?;
        OpenAiTranscription::new(voice_server, &settings.stt)
            .transcribe(&Recording::new(&[0.1; 1600], 16_000))
            .await
    }

    async fn answer(status: u16, body: &str) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/audio/transcriptions"))
            .and(header("authorization", "Bearer voice-key"))
            .respond_with(ResponseTemplate::new(status).set_body_string(body))
            .mount(&server)
            .await;
        server
    }

    #[tokio::test]
    async fn sends_the_recording_and_reads_the_text() {
        let server = answer(200, r#"{"text":"안녕하세요","languages":[{"code":"ko"}]}"#).await;
        for (model, language) in [
            ("whisper-1", "name=\"language\"\r\n\r\nko"),
            ("gpt-transcribe", "name=\"languages[]\"\r\n\r\nko"),
        ] {
            assert_eq!(transcribe(&server, model).await.unwrap(), "안녕하세요");
            let requests = server.received_requests().await.unwrap();
            let body = String::from_utf8_lossy(&requests.last().unwrap().body);
            for part in ["name=\"file\"; filename=\"speech.wav\"", "RIFF", model, language] {
                assert!(body.contains(part), "{model}: {part}");
            }
            assert_eq!(body.matches("name=\"language").count(), 1, "{model}");
        }
    }

    #[tokio::test]
    async fn reports_failures() {
        let server = answer(401, "").await;
        assert_eq!(
            transcribe(&server, "whisper-1").await.unwrap_err().code,
            ErrorCode::VoiceServerUnauthorized
        );
        let server = answer(200, "<html>").await;
        assert_eq!(
            transcribe(&server, "whisper-1").await.unwrap_err().code,
            ErrorCode::VoiceServerFailed
        );
    }
}
