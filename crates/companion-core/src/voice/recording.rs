use std::f64::consts::PI;
use std::fmt;
use std::time::Duration;

/// 음성 인식이 쓰는 1초당 표본 수
pub const SAMPLE_RATE: u32 = 16_000;

/// 필터의 길이. 클수록 소리를 정확하게 나누지만 계산이 늘어난다.
const ZERO_CROSSINGS: f64 = 16.0;

/// 음성 인식에 넘길 녹음. 한 채널, 16kHz이고 메모리에만 둔다.
#[derive(Clone, PartialEq)]
pub struct Recording {
    samples: Vec<f32>,
}

impl Recording {
    /// 마이크마다 다른 표본 수를 음성 인식에 맞춘다.
    pub fn new(samples: &[f32], sample_rate: u32) -> Self {
        Self {
            samples: resample(samples, sample_rate, SAMPLE_RATE),
        }
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(SAMPLE_RATE))
    }

    /// 16비트 WAV 파일로 만든다.
    pub fn to_wav(&self) -> Vec<u8> {
        let data_len = (self.samples.len() * 2) as u32;
        let mut wav = Vec::with_capacity(44 + self.samples.len() * 2);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // 한 채널
        wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        for sample in &self.samples {
            let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            wav.extend_from_slice(&value.to_le_bytes());
        }
        wav
    }
}

// 녹음 내용이 로그에 찍히지 않게 길이만 보여 준다.
impl fmt::Debug for Recording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Recording({:?})", self.duration())
    }
}

/// 표본 수를 바꾼다. 새 형식에 담을 수 없는 높은 소리는 걸러 낸다. 그대로 두면 낮은 잡음으로 바뀌어 들린다.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || input.is_empty() {
        return input.to_vec();
    }
    let divisor = gcd(from, to);
    let (step, phases) = ((from / divisor) as usize, (to / divisor) as usize);
    let cutoff = (f64::from(to) / f64::from(from)).min(1.0) * 0.92;
    let reach = (ZERO_CROSSINGS / cutoff).ceil() as usize;
    // 새 표본이 원래 표본 사이에 놓이는 자리는 `phases`가지뿐이라서 필터를 미리 만들어 둔다.
    let filters: Vec<Vec<f32>> = (0..phases)
        .map(|phase| low_pass(phase as f64 / phases as f64, cutoff, reach))
        .collect();

    (0..input.len() * phases / step)
        .map(|index| {
            let position = index * step;
            let (start, filter) = (position / phases, &filters[position % phases]);
            filter
                .iter()
                .enumerate()
                .filter_map(|(tap, weight)| {
                    let at = (start + tap + 1).checked_sub(reach)?;
                    Some(input.get(at)? * weight)
                })
                .sum()
        })
        .collect()
}

/// `offset`(0~1)만큼 떨어진 자리의 값을 구하는 저역 통과 필터. 앞뒤로 `reach`개씩 본다.
fn low_pass(offset: f64, cutoff: f64, reach: usize) -> Vec<f32> {
    let weights: Vec<f64> = (0..reach * 2)
        .map(|tap| {
            let distance = tap as f64 + 1.0 - reach as f64 - offset;
            let angle = PI * distance * cutoff;
            let sinc = if angle.abs() < 1e-9 {
                1.0
            } else {
                angle.sin() / angle
            };
            let window = 0.5 + 0.5 * (PI * distance / reach as f64).cos();
            sinc * window
        })
        .collect();
    let total: f64 = weights.iter().sum();
    weights.iter().map(|weight| (weight / total) as f32).collect()
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, rate: u32, seconds: f64) -> Vec<f32> {
        (0..(f64::from(rate) * seconds) as usize)
            .map(|i| (2.0 * PI * hz * i as f64 / f64::from(rate)).sin() as f32 * 0.5)
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn keeps_the_voice_when_the_rate_changes() {
        for rate in [8_000, 44_100, 48_000, 96_000] {
            let recording = Recording::new(&tone(440.0, rate, 0.5), rate);
            let expected = tone(440.0, SAMPLE_RATE, 0.5);
            assert!(recording.samples().len().abs_diff(expected.len()) <= 1, "{rate}");
            // 양 끝은 필터가 볼 표본이 모자라서 뺀다.
            for (at, want) in expected.iter().enumerate().take(7_000).skip(1_000) {
                assert!((recording.samples()[at] - want).abs() < 0.01, "{rate} {at}");
            }
        }
    }

    #[test]
    fn removes_sound_that_does_not_fit() {
        // 16kHz로는 8kHz까지만 담을 수 있다. 12kHz를 그대로 솎아 내면 4kHz로 들린다.
        let recording = Recording::new(&tone(12_000.0, 48_000, 0.5), 48_000);
        assert!(rms(&recording.samples()[1_000..7_000]) < 0.003);
    }

    #[test]
    fn writes_wav() {
        let recording = Recording::new(&[0.0, 1.0, -2.0], SAMPLE_RATE);
        let wav = recording.to_wav();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize,
            wav.len() - 8
        );
        assert_eq!(&wav[44..], [0, 0, 0xff, 0x7f, 0x01, 0x80]);
        assert_eq!(format!("{recording:?}"), "Recording(187.5µs)");
    }
}
