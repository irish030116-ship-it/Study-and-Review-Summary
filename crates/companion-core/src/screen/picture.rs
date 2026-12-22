//! 가져온 화면을 모델에 보낼 크기와 형식으로 바꾼다.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{FilterType, resize};
use image::{ExtendedColorType, RgbImage};

use super::Screenshot;
use crate::error::{AppError, ErrorCode, Result};
use crate::llm::ChatImage;

/// 긴 쪽의 최대 길이. 글자를 읽을 수 있으면서 전송과 분석이 오래 걸리지 않는 크기다.
const MAX_SIDE: u32 = 1600;
const JPEG_QUALITY: u8 = 82;

pub fn for_model(screenshot: Screenshot) -> Result<ChatImage> {
    let failed = |detail: &str| AppError::new(ErrorCode::ScreenCaptureFailed, detail);
    let Screenshot { width, height, rgb } = screenshot;
    let picture = RgbImage::from_raw(width, height, rgb).ok_or_else(|| failed("pixel count mismatch"))?;
    let picture = match fit(width, height) {
        size if size == (width, height) => picture,
        (width, height) => resize(&picture, width, height, FilterType::Triangle),
    };
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            &picture,
            picture.width(),
            picture.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|error| failed(&error.to_string()))?;
    Ok(ChatImage {
        mime: "image/jpeg",
        base64: STANDARD.encode(jpeg),
    })
}

/// 비율을 지키면서 줄인다. 작은 화면을 키우지는 않는다.
fn fit(width: u32, height: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= MAX_SIDE {
        return (width, height);
    }
    let scale = |side: u32| {
        let scaled = u64::from(side) * u64::from(MAX_SIDE) / u64::from(longest);
        u32::try_from(scaled).unwrap_or(MAX_SIDE).max(1)
    };
    (scale(width), scale(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_shape_when_shrinking() {
        assert_eq!(fit(1280, 720), (1280, 720));
        assert_eq!(fit(3840, 2160), (1600, 900));
        assert_eq!(fit(1440, 2560), (900, 1600));
        assert_eq!(fit(100_000, 10), (1600, 1));
    }

    #[test]
    fn makes_a_small_jpeg() {
        let (width, height) = (3200, 200);
        let screenshot = Screenshot {
            width,
            height,
            rgb: (0..width * height * 3).map(|i| (i % 256) as u8).collect(),
        };
        let image = for_model(screenshot).unwrap();
        let jpeg = STANDARD.decode(&image.base64).unwrap();
        assert_eq!(&jpeg[..3], [0xFF, 0xD8, 0xFF]);
        let decoded = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (1600, 100));
    }

    #[test]
    fn refuses_a_broken_picture() {
        let screenshot = Screenshot {
            width: 10,
            height: 10,
            rgb: vec![0; 5],
        };
        let error = for_model(screenshot).unwrap_err();
        assert_eq!(error.code, ErrorCode::ScreenCaptureFailed);
    }
}
