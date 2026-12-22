//! 마이크를 켜고, 말이 끝나면 끄고, 글로 바꾸는 흐름.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use super::detector::{Hearing, SpeechDetector};
use super::recording::Recording;
use super::stt::{SttProvider, clean_transcript};
use crate::error::{AppError, ErrorCode, Result};
use crate::sync::lock;

/// 마이크를 여는 데 허용하는 시간
const OPEN_LIMIT: Duration = Duration::from_secs(8);
/// 소리가 이만큼 끊기면 장치에 문제가 생긴 것으로 본다.
const STALL_LIMIT: Duration = Duration::from_secs(3);
/// 화면에 소리 크기를 알리는 간격
const METER_INTERVAL: Duration = Duration::from_millis(80);
/// 직접 "다 말했어요"를 눌렀을 때 글로 바꿔 볼 만한 가장 짧은 길이
const SHORTEST: Duration = Duration::from_millis(400);

/// 마이크. 구현은 `companion-platform`에 있다.
pub trait Microphone: Send + Sync {
    /// 기본 마이크로 녹음을 시작한다. 열릴 때까지 기다리는 함수라서 별도 스레드에서 부른다.
    fn open(&self) -> Result<MicStream>;
}

/// 녹음 중인 마이크. 버리면 마이크가 꺼진다.
pub struct MicStream {
    pub sample_rate: u32,
    /// 한 채널로 합친 소리. 녹음 중에 문제가 생기면 오류가 온다.
    pub chunks: UnboundedReceiver<Result<Vec<f32>>>,
    /// 운영체제의 녹음 장치. 붙잡고 있는 동안 녹음이 이어진다.
    pub device: Box<dyn Send>,
}

/// 듣는 동안 화면에 알리는 상태.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ListenEvent {
    /// 마이크가 켜졌다. 이제 말하면 된다.
    Ready,
    /// 지금 들리는 소리의 크기(0~1)
    Level { level: f32 },
    /// 마이크를 끄고 글로 바꾸는 중이다.
    Transcribing,
}

/// 한 번에 하나씩만 듣는다.
#[derive(Default)]
pub struct Listener {
    current: Mutex<Option<Arc<Session>>>,
}

#[derive(Default)]
struct Session {
    finish: CancellationToken,
    cancel: CancellationToken,
}

impl Listener {
    /// 말이 끝날 때까지 듣고 글로 바꾼다. 도중에 취소하면 `None`이다.
    ///
    /// `silence`만큼 조용하면 말이 끝났다고 본다.
    pub async fn listen(
        &self,
        mic: Arc<dyn Microphone>,
        stt: Box<dyn SttProvider>,
        silence: Duration,
        on_event: impl Fn(ListenEvent) + Send + Sync,
    ) -> Result<Option<String>> {
        let session = Arc::new(Session::default());
        if let Some(previous) = lock(&self.current).replace(session.clone()) {
            previous.cancel.cancel();
        }
        // 취소하면 진행하던 일을 통째로 버린다. 마이크도 꺼지고 인식 작업도 멈춘다.
        let result = tokio::select! {
            biased;
            () = session.cancel.cancelled() => Ok(None),
            heard = hear(mic, stt, silence, &session.finish, &on_event) => heard.map(Some),
        };
        let mut current = lock(&self.current);
        if current.as_ref().is_some_and(|now| Arc::ptr_eq(now, &session)) {
            *current = None;
        }
        result
    }

    /// 마이크를 켰거나 글로 바꾸는 중인지
    pub fn is_active(&self) -> bool {
        lock(&self.current).is_some()
    }

    /// 침묵을 기다리지 않고 지금까지 들은 말을 글로 바꾼다.
    pub fn finish(&self) {
        if let Some(session) = lock(&self.current).as_ref() {
            session.finish.cancel();
        }
    }

    /// 들은 것을 버리고 그만둔다.
    pub fn cancel(&self) {
        if let Some(session) = lock(&self.current).take() {
            session.cancel.cancel();
        }
    }
}

async fn hear(
    mic: Arc<dyn Microphone>,
    mut stt: Box<dyn SttProvider>,
    silence: Duration,
    finish: &CancellationToken,
    on_event: &(impl Fn(ListenEvent) + Send + Sync),
) -> Result<String> {
    let recording = record(mic, silence, finish, on_event).await?;
    on_event(ListenEvent::Transcribing);
    let text = stt.transcribe(&recording).await?;
    clean_transcript(&text).ok_or_else(|| ErrorCode::SttNothingHeard.into())
}

async fn record(
    mic: Arc<dyn Microphone>,
    silence: Duration,
    finish: &CancellationToken,
    on_event: &(impl Fn(ListenEvent) + Send + Sync),
) -> Result<Recording> {
    let opening = tokio::task::spawn_blocking(move || mic.open());
    let mut stream = match tokio::time::timeout(OPEN_LIMIT, opening).await {
        Ok(Ok(stream)) => stream?,
        Ok(Err(_)) => return Err(AppError::new(ErrorCode::MicFailed, "microphone panicked")),
        Err(_) => return Err(AppError::new(ErrorCode::MicFailed, "open timeout")),
    };
    on_event(ListenEvent::Ready);

    let rate = stream.sample_rate;
    let meter_step = (f64::from(rate) * METER_INTERVAL.as_secs_f64()) as usize;
    let mut detector = SpeechDetector::new(rate, silence);
    let mut samples: Vec<f32> = Vec::new();
    let mut metered = 0;
    let mut asked_to_finish = false;
    loop {
        let chunk = tokio::select! {
            biased;
            () = finish.cancelled() => {
                asked_to_finish = true;
                break;
            }
            chunk = tokio::time::timeout(STALL_LIMIT, stream.chunks.recv()) => chunk,
        };
        let Ok(Some(chunk)) = chunk else {
            return Err(AppError::new(ErrorCode::MicFailed, "no more audio"));
        };
        let chunk = chunk?;
        samples.extend_from_slice(&chunk);
        let hearing = detector.push(&chunk);
        if samples.len() - metered >= meter_step {
            metered = samples.len();
            on_event(ListenEvent::Level {
                level: detector.take_level(),
            });
        }
        if matches!(hearing, Hearing::Done | Hearing::Silent) {
            break;
        }
    }
    // 글로 바꾸는 동안에는 듣지 않는다.
    drop(stream);

    let whole = Duration::from_secs_f64(samples.len() as f64 / f64::from(rate));
    if let Some(range) = detector.speech() {
        return Ok(Recording::new(&samples[range], rate));
    }
    if !samples.is_empty() && samples.iter().all(|sample| *sample == 0.0) {
        return Err(ErrorCode::MicMuted.into());
    }
    if asked_to_finish && whole >= SHORTEST {
        // 목소리가 작아서 알아채지 못했을 수 있다. 직접 끝냈다고 했으니 믿고 바꿔 본다.
        return Ok(Recording::new(&samples, rate));
    }
    Err(ErrorCode::SttNothingHeard.into())
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use tokio::sync::mpsc;

    use super::*;

    const RATE: u32 = 16_000;

    /// 정해 둔 소리를 차례로 들려주는 마이크.
    struct FakeMic {
        chunks: Vec<Result<Vec<f32>>>,
        /// 다 들려준 뒤에도 켜져 있는지
        stays_open: bool,
        open_until: CancellationToken,
    }

    impl FakeMic {
        fn new(chunks: Vec<Result<Vec<f32>>>) -> Self {
            Self {
                chunks,
                stays_open: true,
                open_until: CancellationToken::new(),
            }
        }
    }

    impl Microphone for FakeMic {
        fn open(&self) -> Result<MicStream> {
            let (sender, chunks) = mpsc::unbounded_channel();
            for chunk in &self.chunks {
                let chunk = match chunk {
                    Ok(samples) => Ok(samples.clone()),
                    Err(error) => Err(AppError::from(error.code)),
                };
                sender.send(chunk).unwrap();
            }
            Ok(MicStream {
                sample_rate: RATE,
                chunks,
                device: Box::new((
                    self.stays_open.then_some(sender),
                    self.open_until.clone().drop_guard(),
                )),
            })
        }
    }

    struct FakeStt {
        /// `{초}`는 넘겨받은 녹음의 길이로 바뀐다.
        answer: &'static str,
        never_ends: bool,
    }

    #[async_trait]
    impl SttProvider for FakeStt {
        async fn transcribe(&mut self, audio: &Recording) -> Result<String> {
            if self.never_ends {
                std::future::pending::<()>().await;
            }
            Ok(self
                .answer
                .replace("{초}", &format!("{:.1}", audio.duration().as_secs_f32())))
        }
    }

    fn voice(level: f32, millis: u32) -> Result<Vec<f32>> {
        Ok((0..RATE * millis / 1000)
            .map(|i| (i as f32 * 0.1).sin() * 1.41 * level + (i as f32 * 1.7).sin() * 0.0005)
            .collect())
    }

    fn stt(answer: &'static str) -> Box<dyn SttProvider> {
        Box::new(FakeStt {
            answer,
            never_ends: false,
        })
    }

    async fn listen(mic: FakeMic, answer: &'static str) -> (Result<Option<String>>, Vec<ListenEvent>) {
        let events = Mutex::new(Vec::new());
        let result = Listener::default()
            .listen(Arc::new(mic), stt(answer), Duration::from_millis(800), |event| {
                lock(&events).push(event);
            })
            .await;
        (result, events.into_inner().unwrap())
    }

    #[tokio::test]
    async fn hears_until_the_speaker_stops() {
        let mic = FakeMic::new(vec![voice(0.0, 500), voice(0.1, 1000), voice(0.0, 1000)]);
        let closed = mic.open_until.clone();
        let (result, events) = listen(mic, "안녕하세요 {초}").await;
        // 앞뒤로 0.3초씩만 남긴다.
        assert_eq!(result.unwrap().as_deref(), Some("안녕하세요 1.6"));
        assert!(closed.is_cancelled(), "마이크가 꺼져야 한다");
        assert_eq!(events.first(), Some(&ListenEvent::Ready));
        assert_eq!(events.last(), Some(&ListenEvent::Transcribing));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ListenEvent::Level { level } if *level > 0.3))
        );
    }

    #[tokio::test]
    async fn explains_why_nothing_was_heard() {
        let quiet = FakeMic::new(vec![voice(0.0, 8000)]);
        assert_eq!(
            listen(quiet, "").await.0.unwrap_err().code,
            ErrorCode::SttNothingHeard
        );
        let muted = FakeMic::new(vec![Ok(vec![0.0; 8 * RATE as usize])]);
        assert_eq!(listen(muted, "").await.0.unwrap_err().code, ErrorCode::MicMuted);
        let unplugged = FakeMic::new(vec![voice(0.1, 300), Err(ErrorCode::MicFailed.into())]);
        assert_eq!(
            listen(unplugged, "").await.0.unwrap_err().code,
            ErrorCode::MicFailed
        );
        let mut gone = FakeMic::new(vec![voice(0.1, 300)]);
        gone.stays_open = false;
        assert_eq!(listen(gone, "").await.0.unwrap_err().code, ErrorCode::MicFailed);
        let noise = FakeMic::new(vec![voice(0.1, 1000), voice(0.0, 1000)]);
        assert_eq!(
            listen(noise, "시청해주셔서 감사합니다.")
                .await
                .0
                .unwrap_err()
                .code,
            ErrorCode::SttNothingHeard
        );
    }

    async fn wait_for(listener: &Listener, active: bool) {
        while listener.is_active() != active {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn finishing_early_uses_what_was_heard() {
        let listener = Arc::new(Listener::default());
        // 너무 작아서 말소리로 알아채지 못하는 크기
        let mic = Arc::new(FakeMic::new(vec![voice(0.001, 1000)]));
        let task = tokio::spawn({
            let listener = listener.clone();
            async move {
                listener
                    .listen(mic, stt("작은 목소리 {초}"), Duration::from_secs(1), |_| {})
                    .await
            }
        });
        wait_for(&listener, true).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        listener.finish();
        assert_eq!(task.await.unwrap().unwrap().as_deref(), Some("작은 목소리 1.0"));
        assert!(!listener.is_active());
    }

    #[tokio::test]
    async fn cancelling_stops_the_microphone_and_recognition() {
        for (chunks, never_ends) in [
            (vec![voice(0.1, 300)], false),
            (vec![voice(0.1, 500), voice(0.0, 2000)], true),
        ] {
            let listener = Arc::new(Listener::default());
            let mic = FakeMic::new(chunks);
            let closed = mic.open_until.clone();
            let provider = Box::new(FakeStt {
                answer: "",
                never_ends,
            });
            let task = tokio::spawn({
                let listener = listener.clone();
                async move {
                    listener
                        .listen(Arc::new(mic), provider, Duration::from_secs(1), |_| {})
                        .await
                }
            });
            wait_for(&listener, true).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
            listener.cancel();
            assert_eq!(task.await.unwrap().unwrap(), None);
            assert!(closed.is_cancelled());
        }
    }

    #[tokio::test]
    async fn listening_again_replaces_the_previous_one() {
        let listener = Arc::new(Listener::default());
        let first = tokio::spawn({
            let listener = listener.clone();
            let mic = Arc::new(FakeMic::new(vec![voice(0.1, 300)]));
            async move {
                listener
                    .listen(mic, stt("처음"), Duration::from_secs(1), |_| {})
                    .await
            }
        });
        wait_for(&listener, true).await;
        let mic = Arc::new(FakeMic::new(vec![voice(0.1, 700), voice(0.0, 2000)]));
        let second = listener
            .listen(mic, stt("다음"), Duration::from_millis(500), |_| {})
            .await;
        assert_eq!(first.await.unwrap().unwrap(), None);
        assert!(second.unwrap().unwrap().starts_with("다음"));
        assert!(!listener.is_active());
    }
}
