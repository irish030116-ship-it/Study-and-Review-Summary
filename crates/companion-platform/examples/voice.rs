//! 이 PC의 한국어 목소리로 말하고, 그 소리를 Whisper가 제대로 알아듣는지 확인한다. 마이크는 쓰지 않는다.
//!
//! ```sh
//! cargo run --release -p companion-platform --features local-whisper --example voice -- small target/models
//! ```
//!
//! 첫째는 모델 이름(`base`, `small`, `large-v3-turbo-q5_0`), 둘째는 모델을 둘 폴더다.
//! 폴더에 모델이 없으면 앱과 같은 방법으로 내려받는다.

use std::error::Error;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use companion_core::http::HttpClients;
use companion_core::secrets::InMemorySecretStore;
use companion_core::settings::Settings;
use companion_core::voice::Recording;
use companion_core::voice::stt::{WhisperModels, clean_transcript, create_stt};
use companion_core::voice::tts::create_tts;
use companion_platform::{run_as_whisper_worker, system_speech, whisper_engine};
use serde_json::json;

const LINES: &[&str] = &[
    "안녕하세요. 만나서 반가워요.",
    "내일 오후에 치과 예약이 있어. 기억해 줘.",
    "저녁으로 뭘 먹으면 좋을까?",
    "요즘 잠을 잘 못 자서 너무 피곤해.",
    "오늘 자격증 시험에 합격해서 정말 기뻐.",
];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    if run_as_whisper_worker() {
        return Ok(());
    }
    let mut arguments = std::env::args().skip(1);
    let (Some(model), Some(folder)) = (arguments.next(), arguments.next()) else {
        return Err("사용법: voice <모델> <모델을 둘 폴더>".into());
    };
    let settings = Settings::default().merged(&json!({ "stt": { "whisperModel": model } }))?;
    let (secrets, http) = (InMemorySecretStore::default(), HttpClients::new()?);

    let system = system_speech();
    for voice in system.voices()? {
        println!("설치된 목소리: {} ({})", voice.name, voice.language);
    }
    let tts = create_tts(&settings, &secrets, &http, &system)?;

    let models = WhisperModels::new(folder.into(), http.clone());
    if models.installed(&model).is_err() {
        let (started, steps) = (Instant::now(), AtomicU64::new(0));
        models
            .download(&model, || {
                steps.fetch_add(1, Ordering::Relaxed);
            })
            .await?;
        println!(
            "모델을 내려받고 확인함: {:.0}초, 진행률 알림 {}번",
            started.elapsed().as_secs_f32(),
            steps.into_inner()
        );
    }

    let engine = whisper_engine();
    for line in LINES {
        let spoken = decode(&tts.synthesize(line).await?).ok_or("16비트 WAV가 아니다")?;
        let started = Instant::now();
        let mut stt = create_stt(&settings, &secrets, &http, &models, engine.as_ref())?;
        let heard = clean_transcript(&stt.transcribe(&spoken).await?).unwrap_or_default();
        println!(
            "\n말한 것: {line}\n들은 것: {heard}\n  (맞은 글자 {:.0}%, 소리 {:.1}초, 인식 {:.1}초)",
            accuracy(line, &heard) * 100.0,
            spoken.duration().as_secs_f32(),
            started.elapsed().as_secs_f32(),
        );
    }
    Ok(())
}

/// 한 채널짜리 16비트 WAV에서 소리를 꺼낸다.
fn decode(wav: &[u8]) -> Option<Recording> {
    let mut rate = 0;
    let mut chunks = wav.get(12..)?;
    loop {
        let (header, rest) = chunks.split_at_checked(8)?;
        let size = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
        let body = &rest[..size.min(rest.len())];
        match &header[..4] {
            b"fmt " if body.get(2..4)? == [1, 0] && body.get(14..16)? == [16, 0] => {
                rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            }
            b"data" if rate > 0 => {
                let samples: Vec<f32> = body
                    .as_chunks()
                    .0
                    .iter()
                    .map(|bytes| f32::from(i16::from_le_bytes(*bytes)) / f32::from(i16::MAX))
                    .collect();
                return Some(Recording::new(&samples, rate));
            }
            _ => {}
        }
        chunks = rest.get(size + size % 2..)?;
    }
}

/// 띄어쓰기와 문장 부호를 빼고 견준 정확도(편집 거리).
fn accuracy(said: &str, heard: &str) -> f32 {
    let letters = |text: &str| -> Vec<char> { text.chars().filter(|c| c.is_alphanumeric()).collect() };
    let (said, heard) = (letters(said), letters(heard));
    let mut row: Vec<usize> = (0..=heard.len()).collect();
    for (index, letter) in said.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = index + 1;
        for (column, other) in heard.iter().enumerate() {
            let replaced = diagonal + usize::from(letter != other);
            diagonal = row[column + 1];
            row[column + 1] = replaced.min(diagonal + 1).min(row[column] + 1);
        }
    }
    let wrong = row.last().copied().unwrap_or_default();
    1.0 - (wrong as f32 / said.len().max(1) as f32).min(1.0)
}
