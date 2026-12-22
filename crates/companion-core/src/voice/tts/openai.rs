//! OpenAI 호환 `/audio/speech` 어댑터.

use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::json;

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
}

#[async_trait]
impl TtsProvider for OpenAiSpeech {
    async fn synthesize(&self, text: &str) -> Result<Vec<u8>> {
        let started = Instant::now();
        let mut body = json!({
            "model": self.model,
            "voice": self.voice,
            "input": text,
            // 거의 모든 호환 서버가 지원하는 형식
            "response_format": "mp3",
        });
        // 속도를 받지 않는 모델도 있어서 바꿨을 때만 보낸다.
        if (self.rate - 1.0).abs() > 0.01 {
            body["speed"] = json!((f64::from(self.rate) * 100.0).round() / 100.0);
        }
        let request = self.server.post("audio/speech").json(&body);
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
            bytes = audio.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "음성 합성 완료"
        );
        Ok(audio.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::HttpClients;
    use crate::secrets::{InMemorySecretStore, Secret, SecretSlot, SecretStore};
    use crate::settings::Settings;

    async fn speak(server: &MockServer, rate: f32) -> Result<Vec<u8>> {
        let mut settings = Settings::default();
        settings.tts.base_url = format!("{}/v1", server.uri());
        settings.tts.rate = rate;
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

    #[tokio::test]
    async fn requests_speech() {
        let server = answer(200, b"ID3-audio").await;
        assert_eq!(speak(&server, 1.0).await.unwrap(), b"ID3-audio");
        speak(&server, 1.25).await.unwrap();

        let requests = server.received_requests().await.unwrap();
        let bodies: Vec<Value> = requests
            .iter()
            .map(|request| serde_json::from_slice(&request.body).unwrap())
            .collect();
        assert_eq!(bodies[0]["input"], "안녕하세요");
        assert_eq!(bodies[0]["voice"], "coral");
        assert!(bodies[0].get("speed").is_none());
        assert_eq!(bodies[1]["speed"], 1.25);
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
            assert_eq!(speak(&server, 1.0).await.unwrap_err().code, code, "{status}");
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
