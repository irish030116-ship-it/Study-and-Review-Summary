//! 대화 모델(LLM) 추상화.
//!
//! 대화 엔진은 [`LlmProvider`]만 안다. 클라우드든 로컬이든 OpenAI 호환 API를 쓰면
//! [`OpenAiCompatible`] 하나로 연결되고, 다른 방식이 필요하면 트레이트를 새로 구현한다.

mod demo;
mod factory;
mod openai;
mod sse;

use std::fmt;
use std::ops::ControlFlow;

use async_trait::async_trait;

use crate::error::Result;

pub use demo::DemoLlm;
pub use factory::create_llm;
pub use openai::OpenAiCompatible;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
}

impl Role {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

/// 메시지에 붙이는 이미지. 화면 보기 기능에서만 쓴다.
#[derive(Clone, PartialEq, Eq)]
pub struct ChatImage {
    pub mime: &'static str,
    pub base64: String,
}

impl ChatImage {
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, self.base64)
    }
}

/// 화면 내용이 로그에 찍히지 않도록 크기만 보여 준다.
impl fmt::Debug for ChatImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ChatImage({}, {} bytes)", self.mime, self.base64.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: Role,
    pub text: String,
    pub image: Option<ChatImage>,
}

impl ChatMessage {
    pub fn new(role: Role, text: impl Into<String>) -> Self {
        Self {
            role,
            text: text.into(),
            image: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    pub temperature: Option<f32>,
    pub max_output_tokens: Option<u32>,
    /// 답하기 전에 생각하는 과정을 써도 되는지. 끄면 첫 마디가 빨리 나온다.
    pub think: bool,
}

impl ChatRequest {
    pub fn has_image(&self) -> bool {
        self.messages.iter().any(|message| message.image.is_some())
    }
}

/// 생성된 글자를 받는 쪽. `Break`를 돌려주면 생성을 멈춘다.
pub type DeltaHandler<'a> = &'a mut (dyn FnMut(&str) -> ControlFlow<()> + Send);

#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// 답변을 만들면서 새 글자가 생길 때마다 `on_delta`를 부른다.
    ///
    /// 취소는 이 퓨처를 버리는 것으로 한다. 구현은 그때 연결이 끊기도록 만들어야 한다.
    async fn stream_chat(&self, request: &ChatRequest, on_delta: DeltaHandler<'_>) -> Result<()>;

    /// 서버가 알려 주는 모델 목록. 설정 화면의 연결 확인에 쓴다.
    async fn list_models(&self) -> Result<Vec<String>>;

    /// 답변 전체를 한 번에 받는다. 기억 추출처럼 화면에 바로 보여 주지 않을 때 쓴다.
    async fn complete(&self, request: &ChatRequest) -> Result<String> {
        let mut text = String::new();
        self.stream_chat(request, &mut |delta: &str| {
            text.push_str(delta);
            ControlFlow::Continue(())
        })
        .await?;
        Ok(text)
    }
}
