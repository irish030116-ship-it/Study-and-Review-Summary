//! 앱 전체에서 쓰는 오류 타입.
//!
//! 로그에 남길 기술 정보(`detail`)와 사용자에게 보여 줄 한국어 문장을 분리한다.
//! `detail`에는 상태 코드나 파일 종류처럼 원인 파악에 필요한 값만 넣고,
//! API 키·대화 내용·화면 이미지는 넣지 않는다.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub type Result<T, E = AppError> = std::result::Result<T, E>;

/// 사용자가 스스로 해결할 수 있을 때 열어 줄 설정 탭.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SettingsTab {
    Character,
    Llm,
    Voice,
    Proactive,
    Screen,
    Memory,
    History,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    InvalidInput,
    InvalidEndpoint,
    ApiKeyMissing,
    LlmUnreachable,
    LlmUnauthorized,
    LlmModelNotFound,
    LlmRateLimited,
    LlmRequestRejected,
    LlmServerError,
    LlmTimeout,
    LlmBadResponse,
    LlmImageUnsupported,
    SttDisabled,
    SttModelMissing,
    /// PC 안 음성 인식을 빼고 빌드한 앱
    SttNotIncluded,
    SttUnavailable,
    SttFailed,
    SttNothingHeard,
    TtsDisabled,
    TtsKoreanVoiceMissing,
    TtsUnavailable,
    TtsFailed,
    VoiceServerUnreachable,
    VoiceServerUnauthorized,
    VoiceServerRejected,
    VoiceServerFailed,
    MicNotFound,
    MicPermissionDenied,
    MicMuted,
    MicFailed,
    ModelDownloadFailed,
    ModelChecksumMismatch,
    ActivityUnavailable,
    CompanionBusy,
    ScreenDisabled,
    ScreenCaptureFailed,
    ScreenPreviewExpired,
    ToolRejected,
    ToolFailed,
    MemorySensitive,
    SecretStoreFailed,
    StorageFailed,
    /// 저장소를 열지 못해 메모리에서만 동작 중
    StorageUnavailable,
    /// 손상된 저장 파일을 치우고 새로 만들었다.
    StorageRecovered,
    SettingsWindowFailed,
    Internal,
}

impl ErrorCode {
    /// 무슨 일이 일어났는지 알려 주는 문장.
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidInput => "입력한 내용을 다시 확인해 주세요.",
            Self::InvalidEndpoint => "서버 주소 형식이 올바르지 않아요.",
            Self::ApiKeyMissing => "API 키가 아직 없어요.",
            Self::LlmUnreachable => "대화 서버에 연결하지 못했어요.",
            Self::LlmUnauthorized => "API 키가 맞지 않아서 대화 서버가 요청을 거절했어요.",
            Self::LlmModelNotFound => "설정한 모델을 서버에서 찾지 못했어요.",
            Self::LlmRateLimited => "요청이 많거나 사용 한도에 도달해서 잠시 답할 수 없어요.",
            Self::LlmRequestRejected => "대화 서버가 요청을 받아들이지 않았어요.",
            Self::LlmServerError => "대화 서버에 문제가 생겼어요.",
            Self::LlmTimeout => "답변이 너무 오래 걸려서 기다리는 것을 멈췄어요.",
            Self::LlmBadResponse => "대화 서버의 답변을 이해하지 못했어요.",
            Self::LlmImageUnsupported => "지금 쓰는 모델은 화면 이미지를 볼 수 없는 것 같아요.",
            Self::SttDisabled => "음성 입력이 꺼져 있어요.",
            Self::SttModelMissing => "음성 인식 모델을 아직 내려받지 않았어요.",
            Self::SttNotIncluded => "이 앱은 PC 안에서 음성을 인식하는 기능을 빼고 빌드했어요.",
            Self::SttUnavailable => "음성 인식을 시작하지 못했어요.",
            Self::SttFailed => "말씀을 글자로 바꾸지 못했어요.",
            Self::SttNothingHeard => "말소리를 듣지 못했어요.",
            Self::TtsDisabled => "음성 출력이 꺼져 있어요.",
            Self::TtsKoreanVoiceMissing => "이 PC에 한국어 음성이 설치되어 있지 않아요.",
            Self::TtsUnavailable => "음성 출력을 시작하지 못했어요.",
            Self::TtsFailed => "목소리를 만들지 못했어요.",
            Self::VoiceServerUnreachable => "음성 서버에 연결하지 못했어요.",
            Self::VoiceServerUnauthorized => "음성 서버에 쓸 API 키가 없거나 맞지 않아요.",
            Self::VoiceServerRejected => "음성 서버가 요청을 받아들이지 않았어요.",
            Self::VoiceServerFailed => "음성 서버에 문제가 생겼거나 사용 한도에 도달했어요.",
            Self::MicNotFound => "마이크를 찾지 못했어요.",
            Self::MicPermissionDenied => "마이크를 사용할 권한이 없어요.",
            Self::MicMuted => "마이크에서 아무 소리도 들어오지 않아요.",
            Self::MicFailed => "마이크 녹음 중에 문제가 생겼어요.",
            Self::ModelDownloadFailed => "음성 인식 모델을 내려받지 못했어요.",
            Self::ModelChecksumMismatch => "내려받은 모델 파일이 손상된 것 같아서 지웠어요.",
            Self::ActivityUnavailable => "지금 쓰는 앱을 확인하지 못했어요.",
            Self::CompanionBusy => "지금은 이야기하는 중이에요.",
            Self::ScreenDisabled => "화면 보기가 꺼져 있어서 화면을 보지 않았어요.",
            Self::ScreenCaptureFailed => "화면을 가져오지 못했어요.",
            Self::ScreenPreviewExpired => "화면 미리보기가 만료되었어요.",
            Self::ToolRejected => "확인을 받지 못해서 실행하지 않았어요.",
            Self::ToolFailed => "도구를 실행하지 못했어요.",
            Self::MemorySensitive => "비밀번호나 신분증 번호 같은 정보는 안전을 위해 기억하지 않아요.",
            Self::SecretStoreFailed => "API 키를 안전한 저장소에 저장하거나 읽지 못했어요.",
            Self::StorageFailed => "저장소를 읽거나 쓰지 못했어요.",
            Self::StorageUnavailable => "저장소를 열지 못해서 이번 대화와 설정은 앱을 끄면 사라져요.",
            Self::StorageRecovered => {
                "저장 파일이 손상되어 새로 만들었어요. 이전 파일은 지우지 않고 보관해 두었어요."
            }
            Self::SettingsWindowFailed => "설정 창을 열지 못했어요.",
            Self::Internal => "앱 안에서 예상하지 못한 문제가 생겼어요.",
        }
    }

    /// 다음에 무엇을 하면 되는지 알려 주는 문장.
    pub const fn hint(self) -> Option<&'static str> {
        Some(match self {
            Self::InvalidEndpoint => "http:// 또는 https://로 시작하는 주소를 입력해 주세요.",
            Self::ApiKeyMissing => "설정에서 키를 저장하거나 환경 변수로 넣어 주세요.",
            Self::LlmUnreachable => "인터넷 연결이나 로컬 LLM 서버가 켜져 있는지 확인해 주세요.",
            Self::LlmUnauthorized => "설정에서 API 키와 서버 주소를 확인해 주세요.",
            Self::LlmModelNotFound => {
                "설정에서 모델 이름과 서버 주소를 확인해 주세요. 로컬 서버라면 모델을 먼저 받아 두어야 해요."
            }
            Self::LlmRateLimited => "잠시 뒤에 다시 시도하거나 사용 한도를 확인해 주세요.",
            Self::LlmRequestRejected => "설정에서 모델과 고급 옵션을 확인해 주세요.",
            Self::LlmServerError | Self::LlmTimeout | Self::LlmBadResponse => "잠시 뒤에 다시 시도해 주세요.",
            Self::LlmImageUnsupported => "이미지를 볼 수 있는 모델로 바꾸면 화면을 함께 볼 수 있어요.",
            Self::SttDisabled => "설정에서 음성 입력을 켜거나 글로 적어 주세요.",
            Self::SttModelMissing => "설정의 음성 탭에서 내려받을 수 있어요. 그동안은 글로 적어 주세요.",
            Self::SttNotIncluded => "설정에서 음성 서버를 연결하거나, 그동안은 글로 적어 주세요.",
            Self::SttUnavailable | Self::SttFailed => "다시 말씀해 주시거나 글로 적어 주세요.",
            Self::SttNothingHeard => "마이크에 조금 더 가까이 말씀해 주시거나 글로 적어 주세요.",
            Self::TtsDisabled => "설정에서 음성 출력을 켤 수 있어요.",
            Self::TtsKoreanVoiceMissing => {
                "Windows 설정 > 시간 및 언어 > 음성에서 한국어 음성을 추가할 수 있어요. 답변은 글로 계속 보여 드릴게요."
            }
            Self::TtsUnavailable | Self::TtsFailed => "답변은 글로 계속 보여 드릴게요.",
            Self::VoiceServerUnreachable => {
                "서버가 켜져 있는지, 설정의 서버 주소가 맞는지 확인해 주세요. 글로는 계속 대화할 수 있어요."
            }
            Self::VoiceServerUnauthorized => {
                "설정의 음성 탭에서 API 키를 확인해 주세요. 글로는 계속 대화할 수 있어요."
            }
            Self::VoiceServerRejected => {
                "설정에서 모델과 목소리 이름을 확인해 주세요. 글로는 계속 대화할 수 있어요."
            }
            Self::VoiceServerFailed => "잠시 뒤에 다시 시도해 주세요. 글로는 계속 대화할 수 있어요.",
            Self::MicNotFound => "마이크 연결을 확인해 주세요. 글로도 대화할 수 있어요.",
            Self::MicPermissionDenied => {
                "Windows 설정 > 개인 정보 및 보안 > 마이크에서 데스크톱 앱의 접근을 허용해 주세요."
            }
            Self::MicMuted => {
                "마이크가 음소거됐는지, Windows 설정 > 개인 정보 및 보안 > 마이크에서 막혀 있지 않은지 확인해 주세요."
            }
            Self::MicFailed => "다른 앱이 마이크를 쓰고 있는지 확인해 주세요. 글로도 대화할 수 있어요.",
            Self::ModelDownloadFailed => "인터넷 연결과 디스크 여유 공간을 확인하고 다시 시도해 주세요.",
            Self::ModelChecksumMismatch => "다시 내려받아 주세요.",
            Self::ActivityUnavailable => "먼저 말을 걸지는 못하지만 대화는 그대로 할 수 있어요.",
            Self::CompanionBusy => "이야기가 끝난 뒤에 다시 눌러 주세요.",
            Self::ScreenDisabled => "필요하면 설정의 화면 탭에서 직접 켤 수 있어요.",
            Self::ScreenCaptureFailed | Self::ScreenPreviewExpired => "다시 한 번 화면을 가져와 주세요.",
            Self::SecretStoreFailed => "환경 변수로 API 키를 넣는 방법도 있어요.",
            Self::StorageFailed | Self::StorageUnavailable => "디스크 여유 공간과 폴더 권한을 확인해 주세요.",
            Self::SettingsWindowFailed | Self::Internal => "같은 문제가 계속되면 앱을 다시 시작해 주세요.",
            Self::InvalidInput
            | Self::ToolRejected
            | Self::ToolFailed
            | Self::MemorySensitive
            | Self::StorageRecovered => return None,
        })
    }

    /// 설정에서 해결할 수 있는 문제라면 어느 탭인지.
    pub const fn settings_tab(self) -> Option<SettingsTab> {
        Some(match self {
            Self::InvalidEndpoint
            | Self::ApiKeyMissing
            | Self::LlmUnreachable
            | Self::LlmUnauthorized
            | Self::LlmModelNotFound
            | Self::LlmRequestRejected
            | Self::LlmImageUnsupported => SettingsTab::Llm,
            Self::SttDisabled
            | Self::SttModelMissing
            | Self::SttNotIncluded
            | Self::SttUnavailable
            | Self::TtsDisabled
            | Self::TtsKoreanVoiceMissing
            | Self::TtsUnavailable
            | Self::VoiceServerUnreachable
            | Self::VoiceServerUnauthorized
            | Self::VoiceServerRejected => SettingsTab::Voice,
            Self::ScreenDisabled => SettingsTab::Screen,
            _ => return None,
        })
    }
}

/// 내부에서 주고받는 오류.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{code:?}: {detail}")]
pub struct AppError {
    pub code: ErrorCode,
    /// 로그용 기술 정보. 개인정보를 넣지 않는다.
    pub detail: String,
}

impl AppError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, detail)
    }
}

impl From<ErrorCode> for AppError {
    fn from(code: ErrorCode) -> Self {
        Self::new(code, "")
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        // rusqlite 오류 문장에는 값이 섞일 수 있어서 종류만 남긴다.
        let detail = match &error {
            rusqlite::Error::SqliteFailure(inner, _) => format!("sqlite {:?}", inner.code),
            rusqlite::Error::QueryReturnedNoRows => "sqlite no rows".to_owned(),
            _ => "sqlite error".to_owned(),
        };
        Self::new(ErrorCode::StorageFailed, detail)
    }
}

/// 화면에 전달하는 오류. 한국어 문장만 담고 기술 정보는 담지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ErrorPayload {
    pub code: ErrorCode,
    pub message: String,
    pub hint: Option<String>,
    pub settings_tab: Option<SettingsTab>,
}

impl From<ErrorCode> for ErrorPayload {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            message: code.message().to_owned(),
            hint: code.hint().map(str::to_owned),
            settings_tab: code.settings_tab(),
        }
    }
}

impl From<AppError> for ErrorPayload {
    fn from(error: AppError) -> Self {
        error.code.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_never_exposes_technical_detail() {
        let error = AppError::new(ErrorCode::LlmUnauthorized, "status 401");
        let payload = ErrorPayload::from(error);
        let json = serde_json::to_string(&payload).unwrap();
        assert!(!json.contains("401"));
        assert_eq!(payload.settings_tab, Some(SettingsTab::Llm));
        assert!(payload.message.contains("API 키"));
    }

    #[test]
    fn voice_failures_point_back_to_text() {
        for code in [
            ErrorCode::SttFailed,
            ErrorCode::SttNothingHeard,
            ErrorCode::MicNotFound,
            ErrorCode::TtsFailed,
        ] {
            assert!(code.hint().unwrap().contains("글로"), "{code:?}");
        }
    }
}
