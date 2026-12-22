//! OpenAI 호환 음성 서버에 요청을 보내는 공통 부분.

use std::time::Duration;

use reqwest::{RequestBuilder, Response, StatusCode};

use crate::endpoint::Endpoint;
use crate::error::{AppError, ErrorCode, Result};
use crate::http::{HttpClients, describe};
use crate::secrets::{Secret, SecretSlot, SecretStore, configured_key};
use crate::settings::Settings;

pub struct VoiceServer {
    http: HttpClients,
    endpoint: Endpoint,
    key: Option<Secret>,
}

impl VoiceServer {
    pub fn configured(
        slot: SecretSlot,
        settings: &Settings,
        secrets: &dyn SecretStore,
        http: &HttpClients,
    ) -> Result<Self> {
        let (key, _) = configured_key(slot, settings, secrets)?;
        Ok(Self {
            http: http.clone(),
            endpoint: settings.endpoint(slot)?,
            key,
        })
    }

    pub fn host(&self) -> &str {
        self.endpoint.host()
    }

    pub fn post(&self, path: &str) -> RequestBuilder {
        let request = self
            .http
            .for_endpoint(&self.endpoint)
            .post(self.endpoint.join(path));
        match &self.key {
            Some(key) => request.bearer_auth(key.expose()),
            None => request,
        }
    }

    /// 성공 응답만 돌려준다. `limit`은 본문까지 다 받는 데 허용하는 시간이다.
    pub async fn send(&self, request: RequestBuilder, limit: Duration) -> Result<Response> {
        let response = request
            .timeout(limit)
            .send()
            .await
            .map_err(|error| transport_error(&error))?;
        let status = response.status();
        if status.is_success() {
            Ok(response)
        } else {
            Err(status_error(status))
        }
    }
}

pub fn transport_error(error: &reqwest::Error) -> AppError {
    let code = if error.is_connect() {
        ErrorCode::VoiceServerUnreachable
    } else {
        ErrorCode::VoiceServerFailed
    };
    AppError::new(code, describe(error))
}

fn status_error(status: StatusCode) -> AppError {
    let code = match status.as_u16() {
        401 | 403 => ErrorCode::VoiceServerUnauthorized,
        408 | 429 | 500.. => ErrorCode::VoiceServerFailed,
        _ => ErrorCode::VoiceServerRejected,
    };
    AppError::new(code, format!("http {}", status.as_u16()))
}
