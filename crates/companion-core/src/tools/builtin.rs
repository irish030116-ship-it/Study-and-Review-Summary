//! 읽기만 하는 기본 도구. 새 도구를 만들 때 본보기로도 쓴다.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{Tool, ToolRisk, ToolSpec};
use crate::clock::now_local;
use crate::conversation::describe_time;
use crate::error::{AppError, ErrorCode, Result};
use crate::memory::MemoryService;

/// 지금 날짜와 시각.
pub struct CurrentTime {
    spec: ToolSpec,
}

impl Default for CurrentTime {
    fn default() -> Self {
        Self {
            spec: ToolSpec {
                name: "current_time".into(),
                description: "지금 날짜, 요일, 시각을 알려 준다.".into(),
                parameters: json!({ "type": "object", "properties": {} }),
                risk: ToolRisk::ReadOnly,
            },
        }
    }
}

#[async_trait]
impl Tool for CurrentTime {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn describe(&self, _: &Value) -> String {
        "지금 시각을 확인해요.".into()
    }

    async fn run(&self, _: &Value) -> Result<String> {
        Ok(describe_time(now_local()))
    }
}

/// 저장된 기억에서 관련 있는 것을 찾는다.
pub struct SearchMemory {
    spec: ToolSpec,
    memory: Arc<MemoryService>,
}

impl SearchMemory {
    pub fn new(memory: Arc<MemoryService>) -> Self {
        Self {
            spec: ToolSpec {
                name: "search_memory".into(),
                description: "사용자의 취향이나 약속처럼 예전에 저장해 둔 기억을 찾는다.".into(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "찾고 싶은 내용. \"다음 주 약속\"" },
                    },
                    "required": ["query"],
                }),
                risk: ToolRisk::ReadOnly,
            },
            memory,
        }
    }
}

#[async_trait]
impl Tool for SearchMemory {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn describe(&self, arguments: &Value) -> String {
        format!("저장된 기억에서 {}을(를) 찾아요.", arguments["query"])
    }

    async fn run(&self, arguments: &Value) -> Result<String> {
        let query = arguments["query"]
            .as_str()
            .ok_or_else(|| AppError::new(ErrorCode::ToolFailed, "query is not a string"))?;
        let found = self.memory.recall(query, now_local()).await;
        Ok(if found.is_empty() {
            "관련된 기억이 없다.".into()
        } else {
            found.join("\n")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Database, MemoryDraft, MemoryKind};
    use crate::tools::{RefuseAll, ToolRegistry};

    #[tokio::test]
    async fn built_in_tools_only_read() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let memory = Arc::new(MemoryService::new(db));
        memory
            .add(MemoryDraft {
                kind: MemoryKind::Preference,
                content: "커피보다 홍차를 좋아한다".into(),
                importance: 0.5,
                due_at: None,
            })
            .unwrap();
        let mut registry = ToolRegistry::default();
        registry.register(Arc::new(CurrentTime::default())).unwrap();
        registry.register(Arc::new(SearchMemory::new(memory))).unwrap();
        assert!(registry.specs().all(|spec| spec.risk == ToolRisk::ReadOnly));

        let call = |name, arguments| registry.call(name, arguments, &RefuseAll);
        assert!(call("current_time", json!({})).await.unwrap().contains("년"));
        let found = call("search_memory", json!({ "query": "홍차" })).await.unwrap();
        assert!(found.contains("홍차를 좋아한다"));
        let nothing = call("search_memory", json!({ "query": "자동차 수리" }))
            .await
            .unwrap();
        assert_eq!(nothing, "관련된 기억이 없다.");
    }
}
