use std::sync::Arc;

use companion_core::voice::tts::SystemSpeech;

/// 운영체제에 들어 있는 음성 합성 기능.
pub fn system_speech() -> Arc<dyn SystemSpeech> {
    #[cfg(windows)]
    return Arc::new(windows::WindowsSpeech);
    #[cfg(not(windows))]
    Arc::new(dev::EspeakNg)
}

#[cfg(windows)]
mod windows {
    use companion_core::error::{AppError, ErrorCode, Result};
    use companion_core::voice::tts::{SystemSpeech, Voice};
    use windows::Media::SpeechSynthesis::{SpeechAppendedSilence, SpeechSynthesizer, VoiceInformation};
    use windows::Storage::Streams::DataReader;
    use windows::core::HSTRING;

    /// Windows에 설치된 목소리(WinRT `SpeechSynthesizer`). 한국어 기본 목소리는 "Heami"다.
    pub struct WindowsSpeech;

    impl SystemSpeech for WindowsSpeech {
        fn voices(&self) -> Result<Vec<Voice>> {
            read_voices().map_err(|error| describe(ErrorCode::TtsUnavailable, &error))
        }

        fn synthesize(&self, text: &str, voice_id: &str, rate: f32) -> Result<Vec<u8>> {
            speak(text, voice_id, rate).map_err(|error| describe(ErrorCode::TtsFailed, &error))
        }
    }

    /// `for`로 바로 돌면 목록을 읽지 못할 때 오류를 돌려주지 않고 패닉이 나서 하나씩 꺼낸다.
    fn installed() -> windows::core::Result<Vec<VoiceInformation>> {
        let voices = SpeechSynthesizer::AllVoices()?;
        (0..voices.Size()?).map(|index| voices.GetAt(index)).collect()
    }

    fn read_voices() -> windows::core::Result<Vec<Voice>> {
        installed()?
            .into_iter()
            .map(|voice| {
                Ok(Voice {
                    id: voice.Id()?.to_string_lossy(),
                    name: voice.DisplayName()?.to_string_lossy(),
                    language: voice.Language()?.to_string_lossy(),
                })
            })
            .collect()
    }

    fn speak(text: &str, voice_id: &str, rate: f32) -> windows::core::Result<Vec<u8>> {
        let synthesizer = SpeechSynthesizer::new()?;
        for voice in installed()? {
            if voice.Id()? == *voice_id {
                synthesizer.SetVoice(&voice)?;
                break;
            }
        }
        let options = synthesizer.Options()?;
        options.SetSpeakingRate(f64::from(rate))?;
        // 끝에 붙는 긴 침묵을 줄여서 말이 끝나는 때와 입이 멈추는 때를 맞춘다.
        options.SetAppendedSilence(SpeechAppendedSilence::Min)?;

        let stream = synthesizer
            .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
            .join()?;
        let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let loaded = reader.LoadAsync(size)?.join()?;
        let mut wav = vec![0; loaded as usize];
        reader.ReadBytes(&mut wav)?;
        Ok(wav)
    }

    /// 오류 문장에 읽던 글이 섞이지 않게 번호만 남긴다.
    fn describe(code: ErrorCode, error: &windows::core::Error) -> AppError {
        AppError::new(code, format!("winrt {:#010x}", error.code().0))
    }

    #[cfg(test)]
    mod tests {
        use companion_core::voice::tts::korean_voices;

        use super::*;

        /// 설치된 목소리로 실제로 소리를 만든다. 한국어 목소리가 없는 PC에서는 아무 목소리나 쓴다.
        #[test]
        fn synthesizes_wav() {
            let all = WindowsSpeech.voices().unwrap();
            assert!(!all.is_empty(), "설치된 목소리가 없습니다");
            let korean = korean_voices(&WindowsSpeech).unwrap();
            let voice = korean.first().unwrap_or(&all[0]);
            let wav = WindowsSpeech
                .synthesize("안녕하세요, hello", &voice.id, 1.2)
                .unwrap();
            assert_eq!(&wav[..4], b"RIFF");
            assert!(wav.len() > 10_000);
        }
    }
}

/// Windows가 아닌 개발 환경에서 `espeak-ng`로 대신한다. 기계음이지만 흐름을 확인할 수 있다.
#[cfg(not(windows))]
mod dev {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use companion_core::error::{AppError, ErrorCode, Result};
    use companion_core::voice::tts::{SystemSpeech, Voice};

    pub struct EspeakNg;

    impl SystemSpeech for EspeakNg {
        fn voices(&self) -> Result<Vec<Voice>> {
            let installed = Command::new("espeak-ng")
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            Ok(if installed {
                vec![Voice {
                    id: "ko".into(),
                    name: "eSpeak NG (개발용)".into(),
                    language: "ko".into(),
                }]
            } else {
                Vec::new()
            })
        }

        fn synthesize(&self, text: &str, voice_id: &str, rate: f32) -> Result<Vec<u8>> {
            let failed = |step: &str| AppError::new(ErrorCode::TtsFailed, format!("espeak-ng {step}"));
            let mut child = Command::new("espeak-ng")
                .args(["-v", voice_id, "--stdin", "--stdout", "-s"])
                .arg(format!("{:.0}", 175.0 * rate))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| failed("spawn"))?;
            // 글은 명령줄 인자로 넘기지 않는다. 다른 프로그램이 볼 수 있다.
            child
                .stdin
                .take()
                .ok_or_else(|| failed("stdin"))?
                .write_all(text.as_bytes())
                .map_err(|_| failed("write"))?;
            let output = child.wait_with_output().map_err(|_| failed("wait"))?;
            let mut wav = output.stdout;
            if !output.status.success() || wav.len() <= 44 {
                return Err(failed("output"));
            }
            // 길이를 모른 채 쓰기 시작한 헤더라서 실제 길이로 고친다.
            let total = u32::try_from(wav.len()).unwrap_or(u32::MAX);
            wav[4..8].copy_from_slice(&(total - 8).to_le_bytes());
            wav[40..44].copy_from_slice(&(total - 44).to_le_bytes());
            Ok(wav)
        }
    }
}
