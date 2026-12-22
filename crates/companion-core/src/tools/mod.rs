//! 바깥 기능을 붙이는 도구 인터페이스.
//!
//! 캘린더, 파일 검색, 웹 검색은 [`Tool`]을 하나씩 구현해서 붙이고, MCP 서버처럼 여러 도구를
//! 한꺼번에 주는 쪽은 [`ToolSource`]를 구현한다. 이름, 설명, 매개변수(JSON Schema)가 MCP와
//! OpenAI의 함수 호출 형식에 그대로 맞는다.
//!
//! 도구는 [`ToolRegistry::call`]로만 실행한다. 읽기만 하는 도구가 아니면 실행하기 전에 반드시
//! [`Confirm`]으로 사용자에게 묻고, 허락받은 그 내용 그대로 한 번만 실행한다.

mod builtin;
mod registry;

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

pub use builtin::{CurrentTime, SearchMemory};
pub use registry::ToolRegistry;

/// 도구가 하는 일이 어디까지 영향을 주는지.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolRisk {
    /// 이 PC 안에서 읽기만 한다. 묻지 않고 실행한다.
    ReadOnly,
    /// 검색어처럼 사용자의 정보를 밖으로 보낸다.
    SendsData,
    /// 파일이나 일정을 만들거나 고친다.
    Changes,
    /// 지우거나 프로그램을 실행하는 것처럼 되돌리기 어렵다.
    Dangerous,
}

impl ToolRisk {
    pub const fn needs_confirmation(self) -> bool {
        !matches!(self, Self::ReadOnly)
    }
}

/// 모델과 사용자에게 도구를 소개하는 정보.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolSpec {
    /// 영문 소문자, 숫자, `_`, `-`만 쓴다. "calendar_list_events"
    pub name: String,
    /// 언제 쓰는 도구인지 모델에게 알려 주는 설명
    pub description: String,
    /// 매개변수의 JSON Schema. 가장 바깥은 `object`여야 한다.
    pub parameters: Value,
    pub risk: ToolRisk,
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn spec(&self) -> &ToolSpec;

    /// 사용자에게 허락받을 때 보여 줄 문장. 무엇을 어디에 하는지 구체적으로 적는다.
    ///
    /// "'회의록.txt' 파일을 휴지통으로 옮겨요."처럼 이 문장만 보고 판단할 수 있어야 한다.
    fn describe(&self, arguments: &Value) -> String;

    /// 실행한 결과를 모델이 읽을 글로 돌려준다.
    async fn run(&self, arguments: &Value) -> Result<String>;
}

/// 도구 여러 개를 한꺼번에 주는 쪽. MCP 서버를 연결하면 `tools/list`의 결과를 여기에 맞춘다.
#[async_trait]
pub trait ToolSource: Send + Sync {
    async fn tools(&self) -> Result<Vec<Arc<dyn Tool>>>;
}

/// 사용자에게 허락을 구하는 내용.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmRequest {
    pub tool: String,
    pub risk: ToolRisk,
    pub what: String,
}

/// 도구를 실행해도 되는지 사용자에게 묻는 쪽(화면).
#[async_trait]
pub trait Confirm: Send + Sync {
    /// 사용자가 허락한다고 답했을 때만 `true`. 창을 닫거나 답이 없으면 `false`다.
    async fn confirm(&self, request: &ConfirmRequest) -> bool;
}

/// 묻지 않고 모두 거절한다. 확인 화면이 없는 곳에서는 이것을 쓴다.
pub struct RefuseAll;

#[async_trait]
impl Confirm for RefuseAll {
    async fn confirm(&self, _: &ConfirmRequest) -> bool {
        false
    }
}
