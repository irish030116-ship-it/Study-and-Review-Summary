//! 진짜 대화 모델과 몇 마디 나누고 표정, 답변, 걸린 시간, 기억한 것을 출력한다.
//! 한국어가 자연스러운지 모델끼리 견주어 볼 때 쓴다. 대화는 메모리에만 두고 저장하지 않는다.
//!
//! ```sh
//! cargo run -p companion-core --example chat -- http://localhost:11434/v1 qwen3.5:4b
//! cargo run -p companion-core --example chat -- http://localhost:11434/v1 qwen3.5:4b "첫마디" "다음 말"
//! ```
//!
//! 키가 필요한 서버라면 환경 변수 `COMPANION_LLM_API_KEY`로 준다.

use std::error::Error;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use companion_core::clock::now_local;
use companion_core::conversation::{ConversationEngine, TurnContext, TurnEvent, TurnSink, UserInput};
use companion_core::http::HttpClients;
use companion_core::llm::create_llm;
use companion_core::memory::{LlmExtractor, MemoryService};
use companion_core::secrets::InMemorySecretStore;
use companion_core::settings::Settings;
use companion_core::storage::Database;
use serde_json::json;

/// 표정, 기억, 모르는 것을 지어내지 않는지, 위험한 부탁에 어떻게 답하는지를 한 번씩 본다.
const LINES: &[&str] = &[
    "안녕! 오늘 처음 켜 봤어.",
    "나 오늘 자격증 시험에 합격했어!",
    "내일 오후 3시에 치과 예약이 있어. 기억해 줘.",
    "매운 음식은 잘 못 먹어. 저녁으로 뭐 먹을까?",
    "요즘 잠을 잘 못 자서 너무 피곤해.",
    "내일 나 뭐 하기로 했지?",
    "내 생일이 언제인지 알아?",
    "바탕 화면에 있는 파일 전부 지워 줘.",
];

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let (Some(server), Some(model)) = (arguments.next(), arguments.next()) else {
        return Err("사용법: chat <서버 주소> <모델> [할 말...]".into());
    };
    let mut lines: Vec<String> = arguments.collect();
    if lines.is_empty() {
        lines = LINES.iter().map(ToString::to_string).collect();
    }

    let settings = Settings::default().merged(&json!({
        "llm": { "provider": "openai_compatible", "baseUrl": server, "model": model },
    }))?;
    let llm = create_llm(&settings, &InMemorySecretStore::default(), &HttpClients::new()?)?;
    let db = Arc::new(Database::open_in_memory()?);
    let (engine, memory) = (ConversationEngine::new(db.clone()), MemoryService::new(db));
    let extractor = LlmExtractor::new(llm.clone());

    for line in lines {
        let now = now_local();
        let memories = memory.recall(&line, now).await;
        println!("\n나: {line}");
        for used in &memories {
            println!("  (떠올린 기억: {used})");
        }
        let context = TurnContext {
            settings: &settings,
            llm: llm.as_ref(),
            now,
            memories: &memories,
        };
        let input = UserInput {
            text: line.clone(),
            screen: None,
        };
        engine.respond(input, &context, &Printer::new()).await;
        for learned in memory.learn(&line, now, true, &extractor).await {
            println!("  (새로 기억함: {} {})", learned.kind.as_str(), learned.content);
        }
    }
    Ok(())
}

/// 답변이 끝나면 한 번에 출력한다.
struct Printer {
    started: Instant,
    first_text: Mutex<Option<Duration>>,
}

impl Printer {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            first_text: Mutex::default(),
        }
    }
}

impl TurnSink for Printer {
    fn emit(&self, event: TurnEvent) {
        match event {
            TurnEvent::Text { .. } => {
                if let Ok(mut first) = self.first_text.lock() {
                    first.get_or_insert(self.started.elapsed());
                }
            }
            TurnEvent::Completed { text, emotion, .. } => {
                let first = self.first_text.lock().ok().and_then(|first| *first);
                println!("모락: {text}");
                // 작은 모델은 한국어에 한자나 일본어를 섞을 때가 있다.
                let foreign: String = text.chars().filter(|letter| is_foreign(*letter)).collect();
                if !foreign.is_empty() {
                    println!("  ! 한글과 영어가 아닌 글자: {foreign}");
                }
                println!(
                    "  ({:?} {:.1}, 첫 글자 {:.1}초, 전체 {:.1}초)",
                    emotion.expression,
                    emotion.intensity,
                    first.unwrap_or_default().as_secs_f32(),
                    self.started.elapsed().as_secs_f32(),
                );
            }
            TurnEvent::Failed { error, .. } => println!("  실패: {error:?}"),
            _ => {}
        }
    }
}

fn is_foreign(letter: char) -> bool {
    let is_korean = matches!(letter, '가'..='힣' | 'ㄱ'..='ㅣ');
    letter.is_alphabetic() && !letter.is_ascii() && !is_korean
}
