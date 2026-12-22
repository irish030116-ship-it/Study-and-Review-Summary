//! 여러 모듈의 값을 묶어서 화면에 보내는 타입.
//!
//! TypeScript 타입은 `cargo test`를 돌릴 때 만들어진다. 앱 크레이트의 테스트 실행 파일은 Windows에서
//! 매니페스트가 없어 켜지지 않을 수 있으므로, 화면과 주고받는 타입은 모두 이 크레이트에 둔다.

use serde::Serialize;
use ts_rs::TS;

use crate::activity::AppUsage;
use crate::endpoint::EndpointInfo;
use crate::error::ErrorPayload;
use crate::placement::Insets;
use crate::screen::ScreenPreview;
use crate::settings::{ProactiveTiming, Settings};

/// 캐릭터 창이 처음 뜰 때 필요한 정보.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bootstrap {
    pub settings: Settings,
    pub insets: Insets,
    /// 이 PC에서 처음 켰는지. 한 번만 `true`다.
    pub first_run: bool,
    /// 시작하면서 생긴 문제
    pub notices: Vec<ErrorPayload>,
}

/// 트레이나 메뉴에서 캐릭터에게 시키는 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CharacterRequest {
    /// 말을 걸 수 있게 입력칸을 연다.
    Talk,
    /// 하던 말을 멈추고 말풍선을 닫는다.
    Quiet,
}

/// 보내기 전에 보여 주는 화면과, 보내면 받는 곳.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScreenOffer {
    pub preview: ScreenPreview,
    pub destination: EndpointInfo,
}

/// 설정 화면에 보여 주는 앱 감지 상태.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProactiveStatus {
    /// 지금 설정대로라면 언제 말을 거는지
    pub timing: ProactiveTiming,
    /// 지금까지 잰 앱별 사용 시간
    pub apps: Vec<AppUsage>,
    /// 쓰고 있는 앱을 확인하지 못했다면 그 이유
    pub problem: Option<ErrorPayload>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    /// 대화, 기억, 설정, 로그를 저장하는 폴더
    pub data_dir: String,
}
