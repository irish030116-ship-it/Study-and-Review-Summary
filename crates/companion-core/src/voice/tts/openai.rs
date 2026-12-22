//! OpenAI 호환 `/audio/speech` 어댑터.

use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{Value, json};

use super::TtsProvider;
use crate::error::{AppError, ErrorCode, Result};
use crate::settings::TtsSettings;
use crate::voice::server::{VoiceServer, transport_error};

const TIMEOUT: Duration = Duration::from_secs(60);

pub struct OpenAiSpeech {
    server: VoiceServer,
    model: String,
    voice: String,
    rate: f32,
}

impl OpenAiSpeech {
    pub fn new(server: VoiceServer, settings: &TtsSettings) -> Self {
        Self {
            server,
            model: settings.model.trim().to_owned(),
            voice: settings.voice.trim().to_owned(),
            rate: settings.rate,
        }
    }

    fn body(&self, text: &str, format: &str) -> Value {
        let mut body = json!({ "input": text, "response_format": format });
        for (name, value) in [("model", &self.model), ("voice", &self.voice)] {
            if !value.is_empty() {
                body[name] = json!(value);
            }
        }
        // 속도를 받지 않는 모델도 있어서 바꿨을 때만 보낸다.
        if (self.rate - 1.0).abs() > 0.01 {
            body["speed"] = json!((f64::from(self.rate) * 100.0).round() / 100.0);
        }
        body
    }

    async fn request(&self, text: &str, format: &str) -> Result<Vec<u8>> {
        let started = Instant::now();
        let request = self.server.post("audio/speech").json(&self.body(text, format));
        let audio = self
            .server
            .send(request, TIMEOUT)
            .await?
            .bytes()
            .await
            .map_err(|error| transport_error(&error))?;
        // 오류를 200으로 돌려주는 서버가 있다. JSON이면 소리가 아니다.
        if audio.is_empty() || audio.starts_with(b"{") {
            return Err(AppError::new(
                ErrorCode::VoiceServerFailed,
                "response is not audio",
            ));
        }
        tracing::info!(
            host = self.server.host(),
            model = %self.model,
            format,
            bytes = audio.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "음성 합성 완료"
        );
        Ok(audio.to_vec())
    }
}

#[async_trait]
impl TtsProvider for OpenAiSpeech {
    async fn synthesize(&self, text: &str) -> Result<Vec<u8>> {
        match self.request(text, "mp3").await {
            // 크기가 작은 mp3를 먼저 부탁하지만, wav만 만드는 서버도 있다.
            Err(error) if error.code == ErrorCode::VoiceServerRejected => self.request(text, "wav").await,
            result => result,
        }
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::HttpClients;
    use crate::secrets::{InMemorySecretStore, Secret, SecretSlot, SecretStore};
    use crate::settings::Settings;

    async fn speak(server: &MockServer, change: impl FnOnce(&mut TtsSettings)) -> Result<Vec<u8>> {
        let mut settings = Settings::default();
        settings.tts.base_url = format!("{}/v1", server.uri());
        change(&mut settings.tts);
        let secrets = InMemorySecretStore::default();
        secrets.set(SecretSlot::Tts, &Secret::new("voice-key").unwrap())?;
        let http = HttpClients::new()?;
        let voice_server = VoiceServer::configured(SecretSlot::Tts, &settings, &secrets, &http)?;
        OpenAiSpeech::new(voice_server, &settings.tts)
            .synthesize("안녕하세요")
            .await
    }

    async fn answer(status: u16, body: &[u8]) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/audio/speech"))
            .and(header("authorization", "Bearer voice-key"))
            .respond_with(ResponseTemplate::new(status).set_body_bytes(body))
            .mount(&server)
            .await;
        server
    }

    async fn bodies(server: &MockServer) -> Vec<Value> {
        let requests = server.received_requests().await.unwrap();
        requests
            .iter()
            .map(|request| serde_json::from_slice(&request.body).unwrap())
            .collect()
    }

    #[tokio::test]
    async fn requests_speech() {
        let server = answer(200, b"ID3-audio").await;
        assert_eq!(speak(&server, |_| {}).await.unwrap(), b"ID3-audio");
        speak(&server, |tts| {
            tts.model = "tts-model".into();
            tts.voice = "F1".into();
            tts.rate = 1.25;
        })
        .await
        .unwrap();

        assert_eq!(
            bodies(&server).await,
            [
                json!({"input": "안녕하세요", "response_format": "mp3"}),
                json!({
                    "input": "안녕하세요", "response_format": "mp3",
                    "model": "tts-model", "voice": "F1", "speed": 1.25,
                }),
            ]
        );
    }

    #[tokio::test]
    async fn falls_back_to_wav() {
        let server = answer(400, b"unsupported response_format 'mp3'").await;
        Mock::given(body_partial_json(json!({"response_format": "wav"})))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"RIFF-audio"))
            .with_priority(1)
            .mount(&server)
            .await;
        assert_eq!(speak(&server, |_| {}).await.unwrap(), b"RIFF-audio");
        assert_eq!(bodies(&server).await.len(), 2);
    }

    #[tokio::test]
    async fn reports_what_went_wrong() {
        for (status, body, code) in [
            (401, "", ErrorCode::VoiceServerUnauthorized),
            (404, "", ErrorCode::VoiceServerRejected),
            (429, "", ErrorCode::VoiceServerFailed),
            (500, "", ErrorCode::VoiceServerFailed),
            (200, r#"{"error":"no such voice"}"#, ErrorCode::VoiceServerFailed),
        ] {
            let server = answer(status, body.as_bytes()).await;
            assert_eq!(speak(&server, |_| {}).await.unwrap_err().code, code, "{status}");
        }
    }

    #[tokio::test]
    async fn unreachable_server() {
        // 비어 있는 포트를 얻은 다음 바로 닫는다.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut settings = Settings::default();
        settings.tts.base_url = format!("http://127.0.0.1:{port}/v1");
        let http = HttpClients::new().unwrap();
        let secrets = InMemorySecretStore::default();
        let voice_server = VoiceServer::configured(SecretSlot::Tts, &settings, &secrets, &http).unwrap();
        let error = OpenAiSpeech::new(voice_server, &settings.tts)
            .synthesize("안녕")
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::VoiceServerUnreachable);
    }
}
