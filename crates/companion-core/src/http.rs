//! HTTP 클라이언트 구성.

use std::time::Duration;

use reqwest::Client;

use crate::endpoint::{Endpoint, EndpointLocality};
use crate::error::{AppError, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// 앱 전체가 나눠 쓰는 HTTP 클라이언트.
#[derive(Clone)]
pub struct HttpClients {
    internet: Client,
    /// 이 PC나 같은 네트워크로 가는 요청. 회사 프록시 설정이 있어도 직접 연결한다.
    direct: Client,
}

impl HttpClients {
    pub fn new() -> Result<Self> {
        let builder = || {
            Client::builder()
                .user_agent(concat!("desk-companion/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(CONNECT_TIMEOUT)
        };
        let build = |b: reqwest::ClientBuilder| {
            b.build()
                .map_err(|_| AppError::internal("http client initialization"))
        };
        Ok(Self {
            internet: build(builder())?,
            direct: build(builder().no_proxy())?,
        })
    }

    pub fn for_endpoint(&self, endpoint: &Endpoint) -> &Client {
        match endpoint.info().locality {
            EndpointLocality::Internet => &self.internet,
            EndpointLocality::ThisDevice | EndpointLocality::LocalNetwork => &self.direct,
        }
    }

    pub fn internet(&self) -> &Client {
        &self.internet
    }
}

/// 요청 실패의 종류만 남긴다. reqwest의 오류 문장에는 주소가 들어 있어서 그대로 쓰지 않는다.
pub fn describe(error: &reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connect failed"
    } else if error.is_body() || error.is_decode() {
        "broken response body"
    } else {
        "request failed"
    }
}
