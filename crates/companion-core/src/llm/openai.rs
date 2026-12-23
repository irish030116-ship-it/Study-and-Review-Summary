//! OpenAI 호환 `/chat/completions` 어댑터.
//!
//! OpenAI, Ollama, LM Studio, llama.cpp 서버, vLLM, 미니 서버가 모두 이 형식을 쓴다.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{RequestBuilder, Response, StatusCode, header};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::sse::SseParser;
use super::{ChatMessage, ChatRequest, DeltaHandler, LlmProvider};
use crate::endpoint::{Endpoint, EndpointLocality};
use crate::error::{AppError, ErrorCode, Result};
use crate::http::{HttpClients, describe};
use crate::secrets::Secret;

/// 로컬 서버는 첫 요청 때 모델을 메모리에 올리느라 오래 걸릴 수 있다.
const FIRST_RESPONSE_TIMEOUT: Duration = Duration::from_secs(120);
/// 글자가 나오다가 멈춘 경우.
const STALL_TIMEOUT: Duration = Duration::from_secs(60);
const MODEL_LIST_TIMEOUT: Duration = Duration::from_secs(10);
/// 로컬 서버에 보내는 온도. 작은 모델은 이보다 높으면 엉뚱한 낱말을 고를 때가 있다.
const LOCAL_TEMPERATURE: f32 = 0.7;

pub struct OpenAiCompatible {
    http: HttpClients,
    endpoint: Endpoint,
    model: String,
    key: Option<Secret>,
}

impl OpenAiCompatible {
    pub fn new(http: HttpClients, endpoint: Endpoint, model: &str, key: Option<Secret>) -> Self {
        Self {
            http,
            endpoint,
            model: model.trim().to_owned(),
            key,
        }
    }

    fn authorize(&self, request: RequestBuilder) -> RequestBuilder {
        match &self.key {
            Some(key) => request.bearer_auth(key.expose()),
            None => request,
        }
    }

    async fn send(&self, body: &Value) -> Result<Response> {
        let url = self.endpoint.join("chat/completions");
        let request = self
            .authorize(self.http.for_endpoint(&self.endpoint).post(url))
            .json(body);
        match timeout(FIRST_RESPONSE_TIMEOUT, request.send()).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(error)) => Err(transport_error(&error)),
            Err(_) => Err(AppError::new(ErrorCode::LlmTimeout, "no response headers")),
        }
    }

    /// 모델마다 받는 옵션이 달라서, 거절당한 옵션만 빼고 다시 보낸다.
    async fn send_with_supported_options(&self, request: &ChatRequest) -> Result<Response> {
        let mut options = Options::first(&self.endpoint, request);
        loop {
            let response = self.send(&self.body(request, options)).await?;
            let status = response.status();
            if status.is_success() {
                return Ok(response);
            }
            let text = response.text().await.unwrap_or_default();
            if matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY)
                && let Some(simpler) = options.without_rejected(request, &text)
            {
                tracing::debug!("모델이 받지 않는 옵션을 빼고 다시 요청합니다");
                options = simpler;
                continue;
            }
            return Err(self.rejection(status, &text, request.has_image()));
        }
    }

    /// 키 없이 보냈다가 거절당했으면 "키가 틀렸다"가 아니라 "키가 없다"고 알려 준다.
    fn rejection(&self, status: StatusCode, body: &str, sent_image: bool) -> AppError {
        let error = status_error(status, body, sent_image);
        if error.code == ErrorCode::LlmUnauthorized && self.key.is_none() {
            return AppError::new(ErrorCode::ApiKeyMissing, error.detail);
        }
        error
    }

    fn body(&self, request: &ChatRequest, options: Options) -> Value {
        let messages: Vec<Value> = request.messages.iter().map(message_json).collect();
        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "stream": true,
        });
        if options.tuned {
            body["presence_penalty"] = json!(0);
        }
        if let Some(temperature) = options.temperature(request) {
            // f32를 그대로 넣으면 0.7이 0.699999988로 전송된다.
            body["temperature"] = json!((f64::from(temperature) * 100.0).round() / 100.0);
        }
        if let (Some(name), Some(limit)) = (options.token_limit.name(), request.max_output_tokens) {
            body[name] = json!(limit);
        }
        if let Some(effort) = options.reasoning.effort() {
            body["reasoning_effort"] = json!(effort);
        }
        body
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatible {
    async fn stream_chat(&self, request: &ChatRequest, on_delta: DeltaHandler<'_>) -> Result<()> {
        if self.model.is_empty() {
            return Err(AppError::new(ErrorCode::LlmModelNotFound, "model name is empty"));
        }
        let started = Instant::now();
        let response = self.send_with_supported_options(request).await?;
        let streaming = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_none_or(|value| !value.starts_with("application/json"));

        let mut chars = 0_usize;
        let mut counted = |delta: &str| {
            chars += delta.chars().count();
            on_delta(delta)
        };
        if streaming {
            read_stream(response, &mut counted).await?;
        } else {
            read_whole(response, &mut counted).await?;
        }
        tracing::info!(
            host = self.endpoint.host(),
            model = %self.model,
            chars,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "LLM 응답 완료"
        );
        Ok(())
    }

    async fn list_models(&self) -> Result<Vec<String>> {
        let url = self.endpoint.join("models");
        let request = self
            .authorize(self.http.for_endpoint(&self.endpoint).get(url))
            .timeout(MODEL_LIST_TIMEOUT);
        let response = request.send().await.map_err(|error| transport_error(&error))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(self.rejection(status, &text, false));
        }
        let value: Value = serde_json::from_str(&text)
            .map_err(|_| AppError::new(ErrorCode::LlmBadResponse, "model list is not json"))?;
        let mut models: Vec<String> = value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|model| model["id"].as_str().map(str::to_owned))
            .collect();
        models.sort();
        Ok(models)
    }
}

async fn read_stream(response: Response, on_delta: DeltaHandler<'_>) -> Result<()> {
    let mut parser = SseParser::default();
    let mut chunks = response.bytes_stream();
    loop {
        let events = match timeout(STALL_TIMEOUT, chunks.next()).await {
            Err(_) => return Err(AppError::new(ErrorCode::LlmTimeout, "stream stalled")),
            Ok(Some(Err(error))) => return Err(transport_error(&error)),
            Ok(Some(Ok(chunk))) => parser.push(&chunk),
            Ok(None) => {
                for event in parser.finish() {
                    if handle_event(&event, on_delta)?.is_break() {
                        break;
                    }
                }
                return Ok(());
            }
        };
        for event in events {
            if handle_event(&event, on_delta)?.is_break() {
                return Ok(());
            }
        }
    }
}

/// `stream: true`를 무시하고 한 번에 답하는 서버를 위한 처리.
async fn read_whole(response: Response, on_delta: DeltaHandler<'_>) -> Result<()> {
    let body = timeout(FIRST_RESPONSE_TIMEOUT, response.text())
        .await
        .map_err(|_| AppError::new(ErrorCode::LlmTimeout, "body timeout"))?
        .map_err(|error| transport_error(&error))?;
    let _ = handle_event(&body, on_delta)?;
    Ok(())
}

fn handle_event(event: &str, on_delta: DeltaHandler<'_>) -> Result<ControlFlow<()>> {
    let event = event.trim();
    if event == "[DONE]" {
        return Ok(ControlFlow::Break(()));
    }
    if event.is_empty() {
        return Ok(ControlFlow::Continue(()));
    }
    let value: Value = serde_json::from_str(event)
        .map_err(|_| AppError::new(ErrorCode::LlmBadResponse, "event is not json"))?;
    if !value["error"].is_null() {
        return Err(AppError::new(ErrorCode::LlmServerError, "error event in stream"));
    }
    let choice = &value["choices"][0];
    let content = choice["delta"]["content"]
        .as_str()
        .or_else(|| choice["message"]["content"].as_str());
    match content {
        Some(text) if !text.is_empty() => Ok(on_delta(text)),
        _ => Ok(ControlFlow::Continue(())),
    }
}

fn message_json(message: &ChatMessage) -> Value {
    let content = match &message.image {
        // 이미지가 없으면 문자열로 보낸다. 배열 형식을 모르는 서버가 있다.
        None => json!(message.text),
        Some(image) => json!([
            { "type": "text", "text": message.text },
            { "type": "image_url", "image_url": { "url": image.data_url() } },
        ]),
    };
    json!({ "role": message.role.as_str(), "content": content })
}

/// 답변 길이 제한을 보내는 이름. 서버마다 다르다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenLimit {
    MaxTokens,
    MaxCompletionTokens,
    Omit,
}

impl TokenLimit {
    const fn name(self) -> Option<&'static str> {
        match self {
            Self::MaxTokens => Some("max_tokens"),
            Self::MaxCompletionTokens => Some("max_completion_tokens"),
            Self::Omit => None,
        }
    }
}

/// 답하기 전에 생각하는 과정. OpenAI, Ollama, llama.cpp가 `reasoning_effort`라는 같은 이름으로 받는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reasoning {
    Off,
    Low,
    ModelDefault,
}

impl Reasoning {
    const fn effort(self) -> Option<&'static str> {
        match self {
            Self::Off => Some("none"),
            Self::Low => Some("low"),
            Self::ModelDefault => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Options {
    token_limit: TokenLimit,
    temperature: bool,
    /// 모델에 딸린 기본값 대신 앱이 고른 값을 보낸다.
    ///
    /// Ollama의 qwen3.5는 온도 1에 반복 억제(presence penalty) 1.5가 기본값이라서 한국어에 한자가 섞인다.
    /// 클라우드 모델은 제공자가 맞춰 둔 값이 있고 바꾸지 못하는 것도 있어서 그대로 둔다.
    tuned: bool,
    reasoning: Reasoning,
}

impl Options {
    fn first(endpoint: &Endpoint, request: &ChatRequest) -> Self {
        Self {
            token_limit: if endpoint.is_openai() {
                TokenLimit::MaxCompletionTokens
            } else {
                TokenLimit::MaxTokens
            },
            temperature: true,
            tuned: endpoint.info().locality != EndpointLocality::Internet,
            reasoning: if request.think {
                Reasoning::ModelDefault
            } else {
                Reasoning::Off
            },
        }
    }

    /// 보낼 온도. 사용자가 정한 값이 먼저다.
    fn temperature(self, request: &ChatRequest) -> Option<f32> {
        let chosen = request.temperature.or(self.tuned.then_some(LOCAL_TEMPERATURE));
        chosen.filter(|_| self.temperature)
    }

    /// 서버가 거절 이유로 든 옵션을 뺀 구성. 더 뺄 것이 없으면 `None`.
    fn without_rejected(self, request: &ChatRequest, body: &str) -> Option<Self> {
        let body = body.to_ascii_lowercase();
        if self.temperature(request).is_some() && body.contains("temperature") {
            return Some(Self {
                temperature: false,
                ..self
            });
        }
        if self.tuned && body.contains("presence_penalty") {
            return Some(Self { tuned: false, ..self });
        }
        if request.max_output_tokens.is_some()
            && self.token_limit.name().is_some_and(|name| body.contains(name))
        {
            let token_limit = match self.token_limit {
                TokenLimit::MaxTokens if body.contains("max_completion_tokens") => {
                    TokenLimit::MaxCompletionTokens
                }
                _ => TokenLimit::Omit,
            };
            return Some(Self { token_limit, ..self });
        }
        if self.reasoning != Reasoning::ModelDefault
            && ["reasoning", "thinking"].iter().any(|word| body.contains(word))
        {
            // 생각을 끌 수 없는 모델은 대신 쓸 수 있는 값을 알려 준다.
            let offers_low = ["'low'", "\"low"].iter().any(|value| body.contains(value));
            let reasoning = if self.reasoning == Reasoning::Off && offers_low {
                Reasoning::Low
            } else {
                Reasoning::ModelDefault
            };
            return Some(Self { reasoning, ..self });
        }
        None
    }
}

fn transport_error(error: &reqwest::Error) -> AppError {
    let code = if error.is_timeout() {
        ErrorCode::LlmTimeout
    } else {
        ErrorCode::LlmUnreachable
    };
    AppError::new(code, describe(error))
}

/// 서버 오류 본문에는 사용자가 보낸 문장이나 키 일부가 섞일 수 있어서 상태 코드만 남긴다.
fn status_error(status: StatusCode, body: &str, sent_image: bool) -> AppError {
    let body = body.to_ascii_lowercase();
    let blames_image = ["image", "vision", "multimodal"]
        .iter()
        .any(|word| body.contains(word));
    let code = match status.as_u16() {
        400 | 415 | 422 | 500 | 501 if sent_image && blames_image => ErrorCode::LlmImageUnsupported,
        401 | 403 => ErrorCode::LlmUnauthorized,
        404 => ErrorCode::LlmModelNotFound,
        408 | 504 => ErrorCode::LlmTimeout,
        429 => ErrorCode::LlmRateLimited,
        500..=599 => ErrorCode::LlmServerError,
        _ => ErrorCode::LlmRequestRejected,
    };
    AppError::new(code, format!("status {}", status.as_u16()))
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    use super::*;
    use crate::llm::{ChatImage, Role};

    fn provider(server: &MockServer, key: Option<&str>) -> OpenAiCompatible {
        OpenAiCompatible::new(
            HttpClients::new().unwrap(),
            Endpoint::parse(&format!("{}/v1", server.uri())).unwrap(),
            "test-model",
            key.and_then(Secret::new),
        )
    }

    fn request(text: &str) -> ChatRequest {
        ChatRequest {
            messages: vec![ChatMessage::new(Role::User, text)],
            temperature: None,
            max_output_tokens: None,
            think: false,
        }
    }

    fn sse(parts: &[&str]) -> ResponseTemplate {
        let mut body = String::new();
        for part in parts {
            let chunk = json!({"choices": [{"delta": {"content": part}}]});
            body.push_str(&format!("data: {chunk}\n\n"));
        }
        body.push_str("data: [DONE]\n\n");
        ResponseTemplate::new(200).set_body_raw(body, "text/event-stream")
    }

    async fn mount(server: &MockServer, response: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(response)
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn streams_korean_text_with_key() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(header("authorization", "Bearer secret-key"))
            .and(body_partial_json(json!({"model": "test-model", "stream": true})))
            .respond_with(sse(&["안녕", "하세요", "!"]))
            .expect(1)
            .mount(&server)
            .await;

        let mut deltas = Vec::new();
        provider(&server, Some("secret-key"))
            .stream_chat(&request("안녕"), &mut |delta: &str| {
                deltas.push(delta.to_owned());
                ControlFlow::Continue(())
            })
            .await
            .unwrap();
        assert_eq!(deltas, ["안녕", "하세요", "!"]);
    }

    #[tokio::test]
    async fn stops_when_receiver_has_enough() {
        let server = MockServer::start().await;
        mount(&server, sse(&["하나", "둘", "셋"])).await;
        let mut seen = 0;
        provider(&server, None)
            .stream_chat(&request("세어 줘"), &mut |_: &str| {
                seen += 1;
                ControlFlow::Break(())
            })
            .await
            .unwrap();
        assert_eq!(seen, 1);
    }

    #[tokio::test]
    async fn accepts_servers_that_ignore_streaming() {
        let server = MockServer::start().await;
        let body = json!({"choices": [{"message": {"role": "assistant", "content": "한 번에 답해요"}}]});
        mount(&server, ResponseTemplate::new(200).set_body_json(body)).await;
        let text = provider(&server, None).complete(&request("안녕")).await.unwrap();
        assert_eq!(text, "한 번에 답해요");
    }

    #[tokio::test]
    async fn translates_failures_into_understandable_codes() {
        for (status, expected) in [
            (401, ErrorCode::LlmUnauthorized),
            (404, ErrorCode::LlmModelNotFound),
            (429, ErrorCode::LlmRateLimited),
            (400, ErrorCode::LlmRequestRejected),
            (503, ErrorCode::LlmServerError),
        ] {
            let server = MockServer::start().await;
            let body = "Incorrect API key provided: sk-leaked. 사용자 문장";
            mount(&server, ResponseTemplate::new(status).set_body_string(body)).await;
            let error = provider(&server, Some("wrong"))
                .complete(&request("안녕"))
                .await
                .unwrap_err();
            assert_eq!(error.code, expected);
            assert!(
                !error.detail.contains("sk-leaked"),
                "본문이 로그용 정보에 섞이면 안 된다"
            );
        }
    }

    #[tokio::test]
    async fn rejection_without_key_asks_for_a_key() {
        let server = MockServer::start().await;
        mount(&server, ResponseTemplate::new(401)).await;
        let error = provider(&server, None)
            .complete(&request("안녕"))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ApiKeyMissing);
    }

    #[tokio::test]
    async fn reports_unreachable_server() {
        // 아무도 듣지 않는 포트
        let provider = OpenAiCompatible::new(
            HttpClients::new().unwrap(),
            Endpoint::parse("http://127.0.0.1:9/v1").unwrap(),
            "m",
            None,
        );
        let error = provider.complete(&request("안녕")).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::LlmUnreachable);
    }

    #[tokio::test]
    async fn error_inside_stream_is_an_error() {
        let server = MockServer::start().await;
        let body = "data: {\"error\":{\"message\":\"model crashed\"}}\n\n";
        mount(
            &server,
            ResponseTemplate::new(200).set_body_raw(body, "text/event-stream"),
        )
        .await;
        let error = provider(&server, None)
            .complete(&request("안녕"))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::LlmServerError);
    }

    #[tokio::test]
    async fn drops_options_the_model_rejects() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(|request: &Request| {
                let body: Value = request.body_json().unwrap();
                for name in ["temperature", "presence_penalty"] {
                    if body.get(name).is_some() {
                        let complaint = format!("Unsupported value: '{name}'");
                        return ResponseTemplate::new(400).set_body_string(complaint);
                    }
                }
                if body.get("max_tokens").is_some() {
                    return ResponseTemplate::new(400).set_body_string(
                        "'max_tokens' is not supported. Use 'max_completion_tokens' instead.",
                    );
                }
                assert_eq!(body["max_completion_tokens"], json!(300));
                sse(&["됐어요"])
            })
            .expect(4)
            .mount(&server)
            .await;
        let mut request = request("안녕");
        request.temperature = Some(0.7);
        request.max_output_tokens = Some(300);
        assert_eq!(
            provider(&server, None).complete(&request).await.unwrap(),
            "됐어요"
        );
    }

    #[tokio::test]
    async fn turns_thinking_off_as_far_as_the_model_allows() {
        const PICKY: &str = "Unsupported value: 'reasoning_effort' does not support 'none' with this model. \
                             Supported values are: 'low' and 'high'.";
        const UNKNOWN: &str = "Unrecognized request argument supplied: reasoning_effort";
        for (think, accepts, complaint, sent) in [
            (false, "none", PICKY, vec!["none"]),
            (false, "low", PICKY, vec!["none", "low"]),
            (false, "", UNKNOWN, vec!["none", ""]),
            (true, "", UNKNOWN, vec![""]),
        ] {
            let server = MockServer::start().await;
            let effort = |request: &Request| {
                let body: Value = request.body_json().unwrap();
                body["reasoning_effort"].as_str().unwrap_or_default().to_owned()
            };
            Mock::given(method("POST"))
                .respond_with(move |request: &Request| {
                    if effort(request) == accepts {
                        sse(&["됐어요"])
                    } else {
                        ResponseTemplate::new(400).set_body_string(complaint)
                    }
                })
                .mount(&server)
                .await;
            let mut request = request("안녕");
            request.think = think;
            assert_eq!(
                provider(&server, None).complete(&request).await.unwrap(),
                "됐어요"
            );
            let requests = server.received_requests().await.unwrap();
            assert_eq!(requests.iter().map(effort).collect::<Vec<_>>(), sent);
        }
    }

    #[tokio::test]
    async fn image_rejection_is_explained() {
        let server = MockServer::start().await;
        let response = ResponseTemplate::new(400).set_body_string("this model does not support image input");
        mount(&server, response).await;
        let mut request = request("이 화면 어때?");
        request.messages[0].image = Some(ChatImage {
            mime: "image/jpeg",
            base64: "AAAA".into(),
        });
        let error = provider(&server, None).complete(&request).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::LlmImageUnsupported);
        assert!(
            !format!("{request:?}").contains("AAAA"),
            "디버그 출력에 이미지가 나오면 안 된다"
        );
    }

    #[tokio::test]
    async fn lists_models() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "b"}, {"id": "a"}]})),
            )
            .mount(&server)
            .await;
        assert_eq!(provider(&server, None).list_models().await.unwrap(), ["a", "b"]);
    }

    #[test]
    fn tunes_local_models_but_not_cloud_models() {
        let sent = |server: &str, temperature: Option<f32>| {
            let endpoint = Endpoint::parse(server).unwrap();
            let provider = OpenAiCompatible::new(HttpClients::new().unwrap(), endpoint, "m", None);
            let mut request = request("안녕");
            request.temperature = temperature;
            let body = provider.body(&request, Options::first(&provider.endpoint, &request));
            // 0.7이 0.699999988로 나가지 않는지도 함께 본다.
            ["temperature", "presence_penalty"].map(|name| body.get(name).map(Value::to_string))
        };
        let text = |value: &str| Some(value.to_owned());
        for local in ["http://localhost:11434/v1", "http://192.168.0.10:8080/v1"] {
            assert_eq!(sent(local, None), [text("0.7"), text("0")]);
            assert_eq!(sent(local, Some(0.3)), [text("0.3"), text("0")]);
        }
        assert_eq!(sent("https://api.openai.com/v1", None), [None, None]);
        assert_eq!(sent("https://api.openai.com/v1", Some(0.7)), [text("0.7"), None]);
    }
}
