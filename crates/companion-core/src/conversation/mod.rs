//! 대화 엔진. 기억과 최근 대화로 프롬프트를 만들고, 답변을 표정과 대사로 나눠 화면에 전달한다.

mod engine;
mod prompt;
mod reply_parser;

pub use engine::{ConversationEngine, TurnContext, TurnEvent, TurnSink, UserInput};
pub use prompt::{PromptContext, describe_time, system_prompt, weekday_name};
pub use reply_parser::{Reply, ReplyParser, ReplyPiece, infer_emotion};
