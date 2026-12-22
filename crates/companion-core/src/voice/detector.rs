//! 소리를 들으면서 말이 시작되고 끝나는 때를 찾는다.

use std::collections::VecDeque;
use std::ops::Range;
use std::time::Duration;

const FRAME: Duration = Duration::from_millis(20);
/// 배경 소음을 짐작할 때 돌아보는 시간
const BACKGROUND: Duration = Duration::from_secs(3);
/// 배경 소음보다 이만큼 커야 말소리로 본다.
const LOUDER: f32 = 3.0;
/// 아무리 조용한 방이어도 이보다 작은 소리는 말소리가 아니다.
const MIN_LEVEL: f32 = 0.0025;
/// 시끄러운 곳이어도 이보다 큰 소리는 말소리로 본다.
const MAX_LEVEL: f32 = 0.04;
/// 최근 12개 가운데 6개가 말소리여야 말을 시작했다고 본다. 마우스 클릭 같은 짧은 소리를 거른다.
const START_WINDOW: u32 = 12;
const START_FRAMES: u32 = 6;
/// 말이 시작되기를 기다리는 시간
const PATIENCE: Duration = Duration::from_secs(8);
/// 한 번에 말할 수 있는 가장 긴 시간
const MAX_LENGTH: Duration = Duration::from_secs(60);
/// 말의 앞뒤로 남겨 두는 여유. 첫소리와 끝소리는 작아서 잘리기 쉽다.
const MARGIN: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// 아직 말을 시작하지 않았다.
    Waiting,
    Speaking,
    /// 말을 마쳤다.
    Done,
    /// 기다렸지만 말이 없었다.
    Silent,
}

/// 방마다 배경 소음이 달라서, 최근에 가장 조용했던 순간과 비교해 말소리인지 판단한다.
pub struct SpeechDetector {
    frame_len: usize,
    /// 말을 멈춘 뒤 끝났다고 볼 때까지의 프레임 수
    silence: usize,
    /// 아직 한 프레임이 되지 않은 소리
    partial: Vec<f32>,
    frames: usize,
    recent_levels: VecDeque<f32>,
    /// 최근 프레임이 말소리였는지. 가장 낮은 비트가 방금 것이다.
    history: u32,
    /// 말소리가 처음 들린 프레임과 마지막으로 들린 프레임
    speech: Option<(usize, usize)>,
    /// 화면에 마지막으로 보여 준 뒤로 가장 컸던 소리
    loudest: f32,
}

impl SpeechDetector {
    pub fn new(sample_rate: u32, silence: Duration) -> Self {
        Self {
            frame_len: ((f64::from(sample_rate) * FRAME.as_secs_f64()) as usize).max(1),
            silence: frames(silence),
            partial: Vec::new(),
            frames: 0,
            recent_levels: VecDeque::new(),
            history: 0,
            speech: None,
            loudest: 0.0,
        }
    }

    /// 이어지는 소리를 넣고 지금 상태를 돌려받는다.
    pub fn push(&mut self, samples: &[f32]) -> Hearing {
        self.partial.extend_from_slice(samples);
        let whole = self.partial.len() / self.frame_len * self.frame_len;
        let ready: Vec<f32> = self.partial.drain(..whole).collect();
        for frame in ready.chunks_exact(self.frame_len) {
            self.push_frame(frame);
            // 한꺼번에 많이 들어와도 말이 끝난 자리에서 멈춘다.
            let hearing = self.hearing();
            if matches!(hearing, Hearing::Done | Hearing::Silent) {
                return hearing;
            }
        }
        self.hearing()
    }

    /// 지난번에 물어본 뒤로 가장 컸던 소리(0~1). 귀에 들리는 느낌에 맞춰 데시벨로 나타낸다.
    pub fn take_level(&mut self) -> f32 {
        let loudest = std::mem::take(&mut self.loudest);
        ((20.0 * loudest.max(1e-6).log10() + 55.0) / 45.0).clamp(0.0, 1.0)
    }

    /// 앞뒤의 침묵을 뺀 말소리의 범위. 음성 인식 모델은 침묵이 길면 없는 말을 지어낸다.
    pub fn speech(&self) -> Option<Range<usize>> {
        let (first, last) = self.speech?;
        let margin = frames(MARGIN);
        let end = (last + 1 + margin).min(self.frames);
        Some(first.saturating_sub(margin) * self.frame_len..end * self.frame_len)
    }

    fn push_frame(&mut self, frame: &[f32]) {
        let sum: f32 = frame.iter().map(|sample| sample * sample).sum();
        let level = (sum / frame.len() as f32).sqrt();
        self.loudest = self.loudest.max(level);
        if self.recent_levels.len() >= frames(BACKGROUND) {
            self.recent_levels.pop_front();
        }
        self.recent_levels.push_back(level);

        let quietest = self.recent_levels.iter().copied().fold(f32::MAX, f32::min);
        let mut threshold = (quietest * LOUDER).clamp(MIN_LEVEL, MAX_LEVEL);
        if self.speech.is_some() {
            // 말끝은 점점 작아지므로 말하는 중에는 기준을 낮춘다.
            threshold *= 0.7;
        }
        let voiced = level > threshold;
        self.history = (self.history << 1 | u32::from(voiced)) & ((1 << START_WINDOW) - 1);

        let now = self.frames;
        self.frames += 1;
        match &mut self.speech {
            Some((_, last)) if voiced => *last = now,
            None if self.history.count_ones() >= START_FRAMES => {
                let since = START_WINDOW.min(32 - self.history.leading_zeros()) as usize;
                self.speech = Some(((now + 1).saturating_sub(since), now));
            }
            _ => {}
        }
    }

    fn hearing(&self) -> Hearing {
        match self.speech {
            Some((_, last)) if self.frames - 1 - last >= self.silence => Hearing::Done,
            _ if self.frames >= frames(MAX_LENGTH) => Hearing::Done,
            Some(_) => Hearing::Speaking,
            None if self.frames >= frames(PATIENCE) => Hearing::Silent,
            None => Hearing::Waiting,
        }
    }
}

fn frames(time: Duration) -> usize {
    (time.as_millis() / FRAME.as_millis()) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// 배경 소음과 말소리를 흉내 낸 소리. 말소리는 음절처럼 커졌다 작아진다.
    fn sound(parts: &[(f32, u32)], noise: f32) -> Vec<f32> {
        let mut seed = 7u32;
        let mut samples = Vec::new();
        for &(level, millis) in parts {
            for i in 0..RATE * millis / 1000 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let hiss = (seed >> 16) as f32 / 32_768.0 - 1.0;
                let time = i as f32 / RATE as f32;
                let syllable = (std::f32::consts::TAU * 4.0 * time).sin().abs();
                let voice = (std::f32::consts::TAU * 200.0 * time).sin() * 1.41;
                samples.push(voice * syllable * level + hiss * 1.73 * noise);
            }
        }
        samples
    }

    /// 10ms씩 넣으면서 끝난 시각과 상태를 구한다.
    fn listen(samples: &[f32], silence_ms: u64) -> (Hearing, u32, Option<Range<u32>>) {
        let mut detector = SpeechDetector::new(RATE, Duration::from_millis(silence_ms));
        let to_ms = |at: usize| (at as u64 * 1000 / u64::from(RATE)) as u32;
        let mut hearing = Hearing::Waiting;
        for (index, chunk) in samples.chunks(480).enumerate() {
            hearing = detector.push(chunk);
            if matches!(hearing, Hearing::Done | Hearing::Silent) {
                let speech = detector.speech().map(|r| to_ms(r.start)..to_ms(r.end));
                return (hearing, (index as u32 + 1) * 10, speech);
            }
        }
        (
            hearing,
            to_ms(samples.len()),
            detector.speech().map(|r| to_ms(r.start)..to_ms(r.end)),
        )
    }

    #[test]
    fn finds_speech_in_quiet_and_noisy_rooms() {
        for (level, noise) in [(0.1, 0.0), (0.1, 0.002), (0.01, 0.0008), (0.12, 0.012)] {
            let samples = sound(&[(0.0, 1000), (level, 1500), (0.0, 3000)], noise);
            let (hearing, ended, speech) = listen(&samples, 800);
            assert_eq!(hearing, Hearing::Done, "{level}/{noise}");
            assert!((3200..3500).contains(&ended), "{level}/{noise}: {ended}");
            let speech = speech.unwrap();
            assert!(
                (600..=1000).contains(&speech.start),
                "{level}/{noise}: {speech:?}"
            );
            assert!((2500..=2900).contains(&speech.end), "{level}/{noise}: {speech:?}");
        }
    }

    #[test]
    fn starts_right_away() {
        let samples = sound(&[(0.1, 1200), (0.0, 2000)], 0.001);
        let (hearing, _, speech) = listen(&samples, 800);
        assert_eq!(hearing, Hearing::Done);
        assert_eq!(speech.unwrap().start, 0);
    }

    #[test]
    fn short_pauses_do_not_end_the_sentence() {
        let samples = sound(&[(0.1, 1000), (0.0, 700), (0.1, 1000), (0.0, 2000)], 0.001);
        let (_, ended, speech) = listen(&samples, 1200);
        assert!((3800..4100).contains(&ended), "{ended}");
        assert!(speech.unwrap().end > 2700);
    }

    #[test]
    fn long_speech_is_not_mistaken_for_noise() {
        let samples = sound(&[(0.0, 500), (0.05, 12_000), (0.0, 2000)], 0.001);
        let (hearing, ended, _) = listen(&samples, 1200);
        assert_eq!(hearing, Hearing::Done);
        assert!((13_500..14_000).contains(&ended), "{ended}");
    }

    #[test]
    fn clicks_and_steady_noise_are_not_speech() {
        let clicks = sound(
            &[(0.0, 500), (0.3, 40), (0.0, 900), (0.3, 40), (0.0, 8000)],
            0.001,
        );
        assert_eq!(listen(&clicks, 800), (Hearing::Silent, 8000, None));
        let fan = sound(&[(0.0, 9000)], 0.03);
        assert_eq!(listen(&fan, 800), (Hearing::Silent, 8000, None));
    }

    #[test]
    fn endless_sound_is_cut() {
        let samples = sound(&[(0.1, 61_000)], 0.001);
        let (hearing, ended, _) = listen(&samples, 800);
        assert_eq!((hearing, ended), (Hearing::Done, 60_000));
    }

    #[test]
    fn meter_follows_loudness() {
        let mut detector = SpeechDetector::new(RATE, Duration::from_secs(1));
        detector.push(&sound(&[(0.0, 100)], 0.0));
        assert_eq!(detector.take_level(), 0.0);
        detector.push(&sound(&[(0.0, 100)], 0.01));
        let quiet = detector.take_level();
        // 큰 소리가 난 뒤에 조용해져도 그 사이의 큰 소리를 놓치지 않는다.
        detector.push(&sound(&[(0.0, 100)], 0.1));
        detector.push(&sound(&[(0.0, 100)], 0.0));
        assert!(quiet > 0.1 && detector.take_level() > quiet + 0.2);
        assert_eq!(detector.take_level(), 0.0);
    }
}
