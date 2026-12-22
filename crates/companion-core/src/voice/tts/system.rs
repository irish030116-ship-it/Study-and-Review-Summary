use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::{TtsProvider, Voice};
use crate::error::{AppError, ErrorCode, Result};

/// 운영체제 기능이 멈춰서 돌아오지 않는 경우를 막는 한도
const TIMEOUT: Duration = Duration::from_secs(20);

/// 운영체제에 들어 있는 음성 합성 기능. 구현은 `companion-platform`에 있다.
///
/// 끝날 때까지 기다리는 함수라서 별도 스레드에서 부른다.
pub trait SystemSpeech: Send + Sync {
    fn voices(&self) -> Result<Vec<Voice>>;
    fn synthesize(&self, text: &str, voice_id: &str, rate: f32) -> Result<Vec<u8>>;
}

pub struct SystemTts {
    speech: Arc<dyn SystemSpeech>,
    voice: Option<String>,
    rate: f32,
}

impl SystemTts {
    pub fn new(speech: Arc<dyn SystemSpeech>, voice: Option<String>, rate: f32) -> Self {
        Self { speech, voice, rate }
    }
}

#[async_trait]
impl TtsProvider for SystemTts {
    async fn synthesize(&self, text: &str) -> Result<Vec<u8>> {
        let (speech, text) = (self.speech.clone(), text.to_owned());
        let (wanted, rate) = (self.voice.clone(), self.rate);
        let work = tokio::task::spawn_blocking(move || {
            let voice = choose_voice(korean_voices(speech.as_ref())?, wanted.as_deref())?;
            speech.synthesize(&text, &voice.id, rate)
        });
        match tokio::time::timeout(TIMEOUT, work).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(AppError::new(ErrorCode::TtsFailed, "system speech panicked")),
            Err(_) => Err(AppError::new(ErrorCode::TtsFailed, "system speech timeout")),
        }
    }
}

/// 한국어를 읽을 수 있는 목소리만 고른다. 다른 언어의 목소리는 한글을 건너뛴다.
pub fn korean_voices(speech: &dyn SystemSpeech) -> Result<Vec<Voice>> {
    let mut voices = speech.voices()?;
    voices.retain(|voice| voice.language.to_ascii_lowercase().starts_with("ko"));
    Ok(voices)
}

/// 골라 둔 목소리가 지워졌으면 남아 있는 한국어 목소리로 대신한다.
fn choose_voice(mut voices: Vec<Voice>, wanted: Option<&str>) -> Result<Voice> {
    if voices.is_empty() {
        return Err(ErrorCode::TtsKoreanVoiceMissing.into());
    }
    let index = voices
        .iter()
        .position(|voice| Some(voice.id.as_str()) == wanted)
        .unwrap_or(0);
    Ok(voices.swap_remove(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Vec<Voice>);

    impl SystemSpeech for Fake {
        fn voices(&self) -> Result<Vec<Voice>> {
            Ok(self.0.clone())
        }

        fn synthesize(&self, text: &str, voice_id: &str, rate: f32) -> Result<Vec<u8>> {
            Ok(format!("{voice_id}/{rate}/{text}").into_bytes())
        }
    }

    fn voice(id: &str, language: &str) -> Voice {
        Voice {
            id: id.into(),
            name: id.into(),
            language: language.into(),
        }
    }

    async fn speak(voices: Vec<Voice>, wanted: Option<&str>) -> Result<String> {
        SystemTts::new(Arc::new(Fake(voices)), wanted.map(str::to_owned), 1.2)
            .synthesize("안녕")
            .await
            .map(|bytes| String::from_utf8(bytes).unwrap())
    }

    #[tokio::test]
    async fn picks_a_korean_voice() {
        let voices = vec![
            voice("zira", "en-US"),
            voice("heami", "ko-KR"),
            voice("other", "ko"),
        ];
        assert_eq!(speak(voices.clone(), None).await.unwrap(), "heami/1.2/안녕");
        assert_eq!(
            speak(voices.clone(), Some("other")).await.unwrap(),
            "other/1.2/안녕"
        );
        assert_eq!(
            speak(voices, Some("지워진 목소리")).await.unwrap(),
            "heami/1.2/안녕"
        );
    }

    #[tokio::test]
    async fn explains_when_no_korean_voice_is_installed() {
        let error = speak(vec![voice("zira", "en-US")], Some("zira"))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::TtsKoreanVoiceMissing);
    }
}
