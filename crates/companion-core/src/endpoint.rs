//! 서버 주소 해석. 데이터가 어디까지 나가는지 사용자에게 알려 주는 근거가 된다.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use url::{Host, Url};

use crate::error::{AppError, ErrorCode, Result};

/// 서버가 어디에 있는지. 대화가 내 PC 밖으로 나가는지 판단할 때 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EndpointLocality {
    /// 이 컴퓨터
    ThisDevice,
    /// 같은 공유기 안의 다른 기기(미니 서버 등)
    LocalNetwork,
    /// 인터넷
    Internet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EndpointInfo {
    pub host: String,
    pub locality: EndpointLocality,
    /// 암호화되지 않은 http로 인터넷에 보내는 경우 true.
    pub insecure: bool,
}

/// OpenAI 호환 서버의 기준 주소(예: `http://localhost:11434/v1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    base: Url,
}

impl Endpoint {
    pub fn parse(raw: &str) -> Result<Self> {
        let invalid = || AppError::new(ErrorCode::InvalidEndpoint, "invalid base url");
        let mut base = Url::parse(raw.trim()).map_err(|_| invalid())?;
        if !matches!(base.scheme(), "http" | "https") || base.host().is_none() {
            return Err(invalid());
        }
        // 주소에 섞인 계정 정보나 질의 문자열은 로그나 화면에 새어 나갈 수 있어서 버린다.
        let _ = base.set_username("");
        let _ = base.set_password(None);
        base.set_query(None);
        base.set_fragment(None);
        let path = base.path().trim_end_matches('/').to_owned();
        base.set_path(&path);
        Ok(Self { base })
    }

    /// 기준 주소 뒤에 경로를 붙인다. `join("chat/completions")`
    pub fn join(&self, path: &str) -> Url {
        let mut url = self.base.clone();
        let joined = format!("{}/{}", self.base.path().trim_end_matches('/'), path);
        url.set_path(&joined);
        url
    }

    pub fn host(&self) -> &str {
        self.base.host_str().unwrap_or_default()
    }

    pub fn same_host(&self, other: &Self) -> bool {
        self.host().eq_ignore_ascii_case(other.host())
    }

    pub fn is_openai(&self) -> bool {
        self.host().eq_ignore_ascii_case("api.openai.com")
    }

    pub fn info(&self) -> EndpointInfo {
        let locality = match self.base.host() {
            Some(Host::Domain(name)) => domain_locality(name),
            Some(Host::Ipv4(ip)) => ip_locality(IpAddr::V4(ip)),
            Some(Host::Ipv6(ip)) => ip_locality(IpAddr::V6(ip)),
            None => EndpointLocality::Internet,
        };
        EndpointInfo {
            host: self.host().to_owned(),
            locality,
            insecure: locality == EndpointLocality::Internet && self.base.scheme() == "http",
        }
    }
}

fn domain_locality(name: &str) -> EndpointLocality {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if name == "localhost" || name.ends_with(".localhost") {
        EndpointLocality::ThisDevice
    } else if !name.contains('.') || name.ends_with(".local") || name.ends_with(".lan") {
        EndpointLocality::LocalNetwork
    } else {
        EndpointLocality::Internet
    }
}

fn ip_locality(ip: IpAddr) -> EndpointLocality {
    if ip.is_loopback() {
        return EndpointLocality::ThisDevice;
    }
    let private = match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unique_local() || v6.is_unicast_link_local(),
    };
    if private {
        EndpointLocality::LocalNetwork
    } else {
        EndpointLocality::Internet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locality(url: &str) -> EndpointLocality {
        Endpoint::parse(url).unwrap().info().locality
    }

    #[test]
    fn classifies_where_data_goes() {
        assert_eq!(
            locality("http://localhost:11434/v1"),
            EndpointLocality::ThisDevice
        );
        assert_eq!(locality("http://127.0.0.1:1234/v1"), EndpointLocality::ThisDevice);
        assert_eq!(locality("http://[::1]:8080"), EndpointLocality::ThisDevice);
        assert_eq!(
            locality("http://192.168.0.10:8080/v1"),
            EndpointLocality::LocalNetwork
        );
        assert_eq!(
            locality("http://miniserver:8080/v1"),
            EndpointLocality::LocalNetwork
        );
        assert_eq!(
            locality("http://miniserver.local/v1"),
            EndpointLocality::LocalNetwork
        );
        assert_eq!(locality("https://api.openai.com/v1"), EndpointLocality::Internet);
        assert_eq!(locality("http://8.8.8.8/v1"), EndpointLocality::Internet);
    }

    #[test]
    fn warns_only_for_plain_http_over_internet() {
        let insecure = |url: &str| Endpoint::parse(url).unwrap().info().insecure;
        assert!(insecure("http://example.com/v1"));
        assert!(!insecure("https://example.com/v1"));
        assert!(!insecure("http://192.168.0.10/v1"));
    }

    #[test]
    fn joins_paths_without_losing_prefix() {
        let endpoint = Endpoint::parse(" https://host.example/v1beta/openai/ ").unwrap();
        assert_eq!(
            endpoint.join("chat/completions").as_str(),
            "https://host.example/v1beta/openai/chat/completions"
        );
        let bare = Endpoint::parse("http://localhost:8080").unwrap();
        assert_eq!(bare.join("models").as_str(), "http://localhost:8080/models");
    }

    #[test]
    fn drops_credentials_and_query() {
        let endpoint = Endpoint::parse("https://user:pw@host.example/v1?key=secret#x").unwrap();
        assert_eq!(endpoint.join("models").as_str(), "https://host.example/v1/models");
    }

    #[test]
    fn rejects_non_http_addresses() {
        for raw in [
            "",
            "localhost:1234",
            "file:///etc/passwd",
            "ftp://host/v1",
            "그냥 글자",
        ] {
            let error = Endpoint::parse(raw).unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidEndpoint, "{raw}");
        }
    }
}
