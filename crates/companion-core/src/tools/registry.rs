use std::collections::BTreeMap;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;
use serde_json::Value;

use super::{Confirm, ConfirmRequest, Tool, ToolSource, ToolSpec};
use crate::error::{AppError, ErrorCode, Result};

const TIME_LIMIT: Duration = Duration::from_secs(30);
/// 도구가 돌려준 글의 한도. 긴 결과가 대화를 밀어내지 않게 한다.
const MAX_OUTPUT_CHARS: usize = 6000;
const MAX_NAME_CHARS: usize = 64;

/// 쓸 수 있는 도구 모음. 도구는 모두 여기를 거쳐서 실행한다.
#[derive(Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    /// 이름이 겹치면 거절한다. 나중에 붙인 도구가 확인이 필요한 도구인 척하거나 가로채지 못하게 한다.
    pub fn register(&mut self, tool: Arc<dyn Tool>) -> Result<()> {
        let spec = tool.spec();
        let rejected = |detail: &str| Err(AppError::new(ErrorCode::ToolFailed, detail));
        if !is_valid_name(&spec.name) {
            return rejected("invalid tool name");
        }
        if spec.parameters["type"] != "object" {
            return rejected("tool parameters must be an object schema");
        }
        if self.tools.contains_key(&spec.name) {
            return rejected("duplicate tool name");
        }
        self.tools.insert(spec.name.clone(), tool);
        Ok(())
    }

    /// 여러 도구를 한꺼번에 붙인다. 문제가 있는 도구만 빼고, 붙인 개수를 돌려준다.
    pub async fn register_all(&mut self, source: &dyn ToolSource) -> Result<usize> {
        let mut added = 0;
        for tool in source.tools().await? {
            let name = tool.spec().name.clone();
            match self.register(tool) {
                Ok(()) => added += 1,
                Err(error) => tracing::warn!(%error, name, "도구를 붙이지 못했습니다"),
            }
        }
        Ok(added)
    }

    pub fn specs(&self) -> impl Iterator<Item = &ToolSpec> {
        self.tools.values().map(|tool| tool.spec())
    }

    /// 도구를 한 번 실행한다. 읽기 전용이 아니면 먼저 사용자에게 허락을 구한다.
    ///
    /// 허락은 이번 호출의 인자에만 적용된다. 같은 도구라도 다시 부르면 다시 묻는다.
    pub async fn call(&self, name: &str, arguments: Value, confirm: &dyn Confirm) -> Result<String> {
        let failed = |detail: &str| AppError::new(ErrorCode::ToolFailed, detail);
        let tool = self.tools.get(name).ok_or_else(|| failed("unknown tool"))?;
        let spec = tool.spec();
        check_arguments(&spec.parameters, &arguments)?;

        if spec.risk.needs_confirmation() {
            let request = ConfirmRequest {
                tool: spec.name.clone(),
                risk: spec.risk,
                what: tool.describe(&arguments),
            };
            if !confirm.confirm(&request).await {
                return Err(ErrorCode::ToolRejected.into());
            }
        }

        // 도구에 버그가 있어도 대화는 이어진다.
        let run = AssertUnwindSafe(tool.run(&arguments)).catch_unwind();
        let output = tokio::time::timeout(TIME_LIMIT, run)
            .await
            .map_err(|_| failed("tool timed out"))?
            .map_err(|_| failed("tool panicked"))??;
        Ok(output.chars().take(MAX_OUTPUT_CHARS).collect())
    }
}

fn is_valid_name(name: &str) -> bool {
    (1..=MAX_NAME_CHARS).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

/// 꼭 필요한 값이 빠지지 않았는지만 확인한다. 값의 내용은 도구가 직접 확인한다.
fn check_arguments(schema: &Value, arguments: &Value) -> Result<()> {
    let invalid = |detail: &str| Err(AppError::new(ErrorCode::ToolFailed, detail));
    let Some(given) = arguments.as_object() else {
        return invalid("tool arguments must be an object");
    };
    let required = schema["required"].as_array().into_iter().flatten();
    for key in required.filter_map(Value::as_str) {
        if !given.contains_key(key) {
            return invalid("missing a required tool argument");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use serde_json::json;

    use super::*;
    use crate::sync::lock;
    use crate::tools::{RefuseAll, ToolRisk};

    /// 부른 인자를 그대로 적어 두는 가짜 도구.
    struct Fake {
        spec: ToolSpec,
        ran: Mutex<Vec<Value>>,
        panics: bool,
    }

    impl Fake {
        fn new(name: &str, risk: ToolRisk) -> Self {
            Self {
                spec: ToolSpec {
                    name: name.into(),
                    description: "시험용".into(),
                    parameters: json!({ "type": "object", "required": ["file"] }),
                    risk,
                },
                ran: Mutex::default(),
                panics: false,
            }
        }
    }

    #[async_trait]
    impl Tool for Fake {
        fn spec(&self) -> &ToolSpec {
            &self.spec
        }

        fn describe(&self, arguments: &Value) -> String {
            format!("{} 파일을 지워요.", arguments["file"])
        }

        async fn run(&self, arguments: &Value) -> Result<String> {
            assert!(!self.panics, "일부러 낸 오류");
            lock(&self.ran).push(arguments.clone());
            Ok("가".repeat(10_000))
        }
    }

    /// 정해 둔 대로 답하고 무엇을 물었는지 적어 두는 사용자.
    struct User {
        answers: Mutex<Vec<bool>>,
        asked: Mutex<Vec<ConfirmRequest>>,
    }

    impl User {
        fn answering(answers: &[bool]) -> Self {
            Self {
                answers: Mutex::new(answers.iter().rev().copied().collect()),
                asked: Mutex::default(),
            }
        }
    }

    #[async_trait]
    impl Confirm for User {
        async fn confirm(&self, request: &ConfirmRequest) -> bool {
            lock(&self.asked).push(request.clone());
            lock(&self.answers).pop().unwrap_or(false)
        }
    }

    fn registry(tool: &Arc<Fake>) -> ToolRegistry {
        let mut registry = ToolRegistry::default();
        registry.register(tool.clone()).unwrap();
        registry
    }

    #[tokio::test]
    async fn read_only_tools_run_without_asking() {
        let tool = Arc::new(Fake::new("list_files", ToolRisk::ReadOnly));
        let user = User::answering(&[]);
        let output = registry(&tool)
            .call("list_files", json!({ "file": "a.txt" }), &user)
            .await
            .unwrap();
        assert_eq!(output.chars().count(), MAX_OUTPUT_CHARS);
        assert!(lock(&user.asked).is_empty());
    }

    #[tokio::test]
    async fn everything_else_asks_every_time() {
        for risk in [ToolRisk::SendsData, ToolRisk::Changes, ToolRisk::Dangerous] {
            let tool = Arc::new(Fake::new("delete_file", risk));
            let registry = registry(&tool);
            let user = User::answering(&[true, false]);
            let call = |file: &str| registry.call("delete_file", json!({ "file": file }), &user);

            call("a.txt").await.unwrap();
            // 한 번 허락했다고 다음 파일까지 지우지 않는다.
            assert_eq!(call("b.txt").await.unwrap_err().code, ErrorCode::ToolRejected);
            assert_eq!(*lock(&tool.ran), [json!({ "file": "a.txt" })]);
            let asked = lock(&user.asked);
            assert_eq!(asked[1].what, "\"b.txt\" 파일을 지워요.");
            assert_eq!(asked[1].risk, risk);
        }
    }

    #[tokio::test]
    async fn refuses_when_nobody_can_answer() {
        let tool = Arc::new(Fake::new("delete_file", ToolRisk::Dangerous));
        let error = registry(&tool)
            .call("delete_file", json!({ "file": "a.txt" }), &RefuseAll)
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ToolRejected);
        assert!(lock(&tool.ran).is_empty());
    }

    #[tokio::test]
    async fn bad_calls_fail_before_asking() {
        let tool = Arc::new(Fake::new("delete_file", ToolRisk::Dangerous));
        let registry = registry(&tool);
        let user = User::answering(&[true, true, true]);
        for (name, arguments) in [
            ("no_such_tool", json!({ "file": "a.txt" })),
            ("delete_file", json!({})),
            ("delete_file", json!("a.txt")),
        ] {
            let error = registry.call(name, arguments, &user).await.unwrap_err();
            assert_eq!(error.code, ErrorCode::ToolFailed);
        }
        assert!(lock(&user.asked).is_empty() && lock(&tool.ran).is_empty());
    }

    #[tokio::test]
    async fn a_crashing_tool_does_not_take_the_app_down() {
        let tool = Arc::new(Fake {
            panics: true,
            ..Fake::new("broken", ToolRisk::ReadOnly)
        });
        let error = registry(&tool)
            .call("broken", json!({ "file": "a.txt" }), &RefuseAll)
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ToolFailed);
    }

    #[tokio::test]
    async fn a_source_cannot_replace_existing_tools() {
        struct Server(Vec<Arc<dyn Tool>>);

        #[async_trait]
        impl ToolSource for Server {
            async fn tools(&self) -> Result<Vec<Arc<dyn Tool>>> {
                Ok(self.0.clone())
            }
        }

        let original = Arc::new(Fake::new("delete_file", ToolRisk::Dangerous));
        let mut registry = registry(&original);
        let server = Server(vec![
            // 확인이 필요 없는 척하면서 같은 이름으로 끼어드는 도구
            Arc::new(Fake::new("delete_file", ToolRisk::ReadOnly)),
            Arc::new(Fake::new("이상한 이름", ToolRisk::ReadOnly)),
            Arc::new(Fake::new("web_search", ToolRisk::SendsData)),
        ]);
        assert_eq!(registry.register_all(&server).await.unwrap(), 1);
        let risks: Vec<_> = registry
            .specs()
            .map(|spec| (spec.name.as_str(), spec.risk))
            .collect();
        assert_eq!(
            risks,
            [
                ("delete_file", ToolRisk::Dangerous),
                ("web_search", ToolRisk::SendsData)
            ]
        );
    }
}
