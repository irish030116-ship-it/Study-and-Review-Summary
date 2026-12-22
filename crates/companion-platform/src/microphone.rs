use std::sync::Arc;
use std::time::Duration;

use companion_core::error::{AppError, ErrorCode, Result};
use companion_core::voice::{MicStream, Microphone};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, ErrorKind, FromSample, SampleFormat, SizedSample};
use tokio::sync::mpsc;

/// 장치가 응답하지 않을 때 기다리는 한도
const OPEN_LIMIT: Duration = Duration::from_secs(5);
/// Windows가 마이크 접근을 막았을 때의 오류 번호(`E_ACCESSDENIED`)
const ACCESS_DENIED: &str = "-2147024891";

/// 운영체제에서 기본으로 고른 마이크.
pub fn system_microphone() -> Arc<dyn Microphone> {
    Arc::new(DefaultMicrophone)
}

struct DefaultMicrophone;

impl Microphone for DefaultMicrophone {
    fn open(&self) -> Result<MicStream> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(ErrorCode::MicNotFound)?;
        let config = device.default_input_config().map_err(explain)?;
        let format = config.sample_format();
        let channels = usize::from(config.channels()).max(1);

        let (sender, chunks) = mpsc::unbounded_channel();
        let failures = sender.clone();
        let stream = device
            .build_input_stream_raw(
                config.config(),
                format,
                move |data, _| {
                    // 받는 쪽이 사라졌으면 곧 마이크도 꺼지므로 무시한다.
                    let _ = sender.send(Ok(to_mono(data, channels)));
                },
                move |error| {
                    if !is_harmless(&error) {
                        let _ = failures.send(Err(explain(error)));
                    }
                },
                Some(OPEN_LIMIT),
            )
            .map_err(explain)?;
        stream.play().map_err(explain)?;
        tracing::info!(rate = config.sample_rate(), channels, %format, "마이크를 켰습니다");
        Ok(MicStream {
            sample_rate: config.sample_rate(),
            chunks,
            device: Box::new(stream),
        })
    }
}

/// 여러 채널을 평균 내서 하나로 합친다.
fn to_mono(data: &Data, channels: usize) -> Vec<f32> {
    match data.sample_format() {
        SampleFormat::F32 => mix::<f32>(data, channels),
        SampleFormat::F64 => mix::<f64>(data, channels),
        SampleFormat::I8 => mix::<i8>(data, channels),
        SampleFormat::I16 => mix::<i16>(data, channels),
        SampleFormat::I24 => mix::<cpal::I24>(data, channels),
        SampleFormat::I32 => mix::<i32>(data, channels),
        SampleFormat::U8 => mix::<u8>(data, channels),
        SampleFormat::U16 => mix::<u16>(data, channels),
        // 마이크가 이 밖의 형식을 쓰는 일은 없다. 빈 소리로 두면 듣는 쪽에서 문제를 알린다.
        _ => Vec::new(),
    }
}

fn mix<T: SizedSample>(data: &Data, channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    let samples = data.as_slice::<T>().unwrap_or_default();
    samples
        .chunks_exact(channels)
        .map(|frame| {
            let sum: f32 = frame.iter().map(|sample| f32::from_sample_(*sample)).sum();
            sum / channels as f32
        })
        .collect()
}

/// 녹음을 계속할 수 있는 문제
fn is_harmless(error: &cpal::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
    )
}

fn explain(error: cpal::Error) -> AppError {
    let detail = error.to_string();
    let code = match error.kind() {
        ErrorKind::PermissionDenied => ErrorCode::MicPermissionDenied,
        _ if detail.contains(ACCESS_DENIED) => ErrorCode::MicPermissionDenied,
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => ErrorCode::MicNotFound,
        _ => ErrorCode::MicFailed,
    };
    AppError::new(code, format!("{:?}: {detail}", error.kind()))
}
