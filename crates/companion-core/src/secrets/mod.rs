//! API 키 보관과 선택 규칙.
//!
//! 키는 SQLite나 설정 파일에 저장하지 않는다. 설정 화면에서 입력한 키는 운영체제의
//! 자격 증명 저장소에 두고, 환경 변수로 준 키는 읽기만 한다.

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::endpoint::Endpoint;
use crate::error::Result;
use crate::settings::Settings;

/// 키를 쓰는 곳. 서비스마다 다른 키를 쓸 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SecretSlot {
    Llm,
    Stt,
    Tts,
}

impl SecretSlot {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Llm => "llm-api-key",
            Self::Stt => "stt-api-key",
            Self::Tts => "tts-api-key",
        }
    }

    pub const fn env_var(self) -> &'static str {
        match self {
            Self::Llm => "COMPANION_LLM_API_KEY",
            Self::Stt => "COMPANION_STT_API_KEY",
            Self::Tts => "COMPANION_TTS_API_KEY",
        }
    }
}

/// OpenAI 공식 도구들이 함께 쓰는 환경 변수. OpenAI 서버로 보낼 때만 사용한다.
pub const OPENAI_ENV_VAR: &str = "OPENAI_API_KEY";

/// 실수로 로그나 화면에 찍히지 않도록 감싼 비밀 값.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// 앞뒤 공백을 지우고, 빈 값이면 `None`.
    pub fn new(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| Self(trimmed.to_owned()))
    }

    /// 요청 헤더를 만들 때만 사용한다.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(비공개)")
    }
}

/// 비밀 값을 보관하는 곳. Windows에서는 자격 증명 관리자를 쓴다.
pub trait SecretStore: Send + Sync {
    fn get(&self, slot: SecretSlot) -> Result<Option<Secret>>;
    fn set(&self, slot: SecretSlot, secret: &Secret) -> Result<()>;
    fn delete(&self, slot: SecretSlot) -> Result<()>;
    /// 앱을 다시 켜도 남아 있는지.
    fn is_persistent(&self) -> bool;
}

/// 앱이 켜져 있는 동안만 기억하는 저장소. 테스트와 Windows 외 개발 환경에서 쓴다.
#[derive(Default)]
pub struct InMemorySecretStore {
    values: Mutex<HashMap<SecretSlot, Secret>>,
}

impl SecretStore for InMemorySecretStore {
    fn get(&self, slot: SecretSlot) -> Result<Option<Secret>> {
        Ok(crate::sync::lock(&self.values).get(&slot).cloned())
    }

    fn set(&self, slot: SecretSlot, secret: &Secret) -> Result<()> {
        crate::sync::lock(&self.values).insert(slot, secret.clone());
        Ok(())
    }

    fn delete(&self, slot: SecretSlot) -> Result<()> {
        crate::sync::lock(&self.values).remove(&slot);
        Ok(())
    }

    fn is_persistent(&self) -> bool {
        false
    }
}

/// 지금 쓰는 키가 어디에서 왔는지. 화면에는 값 대신 이 정보만 보낸다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum KeySource {
    /// 설정 화면에서 저장한 키
    Settings,
    /// 환경 변수
    Environment { variable: String },
    /// 같은 서버를 쓰는 대화(LLM) 설정의 키를 함께 사용
    SharedWithLlm,
    /// 키 없음(로컬 서버는 보통 필요 없다)
    None,
}

/// 설정 화면에 보여 줄 키 상태. 키 값은 담지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KeyStatus {
    pub slot: SecretSlot,
    pub source: KeySource,
    /// 키를 대신 넣을 수 있는 환경 변수 이름
    pub env_var: String,
    /// 앱을 다시 켜도 저장한 키가 남아 있는지
    pub persistent: bool,
}

/// 키를 고르는 데 필요한 정보.
struct KeyLookup<'a> {
    slot: SecretSlot,
    /// 키를 보낼 서버
    endpoint: &'a Endpoint,
    /// 대화(LLM)에 설정된 서버
    llm_endpoint: Option<&'a Endpoint>,
}

/// 설정 화면의 키 → 전용 환경 변수 → `OPENAI_API_KEY` → 같은 서버의 LLM 키 순서로 찾는다.
///
/// `OPENAI_API_KEY`는 OpenAI 서버로 보낼 때만 쓴다. 사용자가 서버 주소를 다른 곳으로
/// 바꿨을 때 OpenAI 키가 엉뚱한 서버로 전송되는 것을 막기 위해서다.
fn resolve_key(
    lookup: &KeyLookup<'_>,
    store: &dyn SecretStore,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(Option<Secret>, KeySource)> {
    let (secret, source) = own_key(lookup.slot, lookup.endpoint, store, env)?;
    if secret.is_some() || lookup.slot == SecretSlot::Llm {
        return Ok((secret, source));
    }
    let shares_server = lookup
        .llm_endpoint
        .is_some_and(|llm| llm.same_host(lookup.endpoint));
    if shares_server {
        let (secret, _) = own_key(SecretSlot::Llm, lookup.endpoint, store, env)?;
        if secret.is_some() {
            return Ok((secret, KeySource::SharedWithLlm));
        }
    }
    Ok((None, KeySource::None))
}

fn own_key(
    slot: SecretSlot,
    endpoint: &Endpoint,
    store: &dyn SecretStore,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(Option<Secret>, KeySource)> {
    if let Some(secret) = store.get(slot)? {
        return Ok((Some(secret), KeySource::Settings));
    }
    let mut variables = vec![slot.env_var()];
    if endpoint.is_openai() {
        variables.push(OPENAI_ENV_VAR);
    }
    for variable in variables {
        if let Some(secret) = env(variable).as_deref().and_then(Secret::new) {
            let source = KeySource::Environment {
                variable: variable.to_owned(),
            };
            return Ok((Some(secret), source));
        }
    }
    Ok((None, KeySource::None))
}

/// 실제 프로세스 환경 변수를 읽는다.
fn process_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// 설정에 적힌 서버로 보낼 키를 찾는다.
pub fn configured_key(
    slot: SecretSlot,
    settings: &Settings,
    store: &dyn SecretStore,
) -> Result<(Option<Secret>, KeySource)> {
    let llm_endpoint = settings.endpoint(SecretSlot::Llm).ok();
    let lookup = KeyLookup {
        slot,
        endpoint: &settings.endpoint(slot)?,
        llm_endpoint: llm_endpoint.as_ref(),
    };
    resolve_key(&lookup, store, &process_env)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(url: &str) -> Endpoint {
        Endpoint::parse(url).unwrap()
    }

    fn env_with(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    fn resolve(
        slot: SecretSlot,
        target: &str,
        llm: Option<&str>,
        store: &InMemorySecretStore,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> (Option<String>, KeySource) {
        let target = endpoint(target);
        let llm = llm.map(endpoint);
        let lookup = KeyLookup {
            slot,
            endpoint: &target,
            llm_endpoint: llm.as_ref(),
        };
        let (secret, source) = resolve_key(&lookup, store, env).unwrap();
        (secret.map(|s| s.expose().to_owned()), source)
    }

    #[test]
    fn debug_output_hides_value() {
        let secret = Secret::new("sk-very-secret").unwrap();
        assert!(!format!("{secret:?}").contains("sk-very-secret"));
        assert!(Secret::new("   ").is_none());
    }

    #[test]
    fn settings_key_wins_over_environment() {
        let store = InMemorySecretStore::default();
        store
            .set(SecretSlot::Llm, &Secret::new("from-settings").unwrap())
            .unwrap();
        let env = env_with(&[("COMPANION_LLM_API_KEY", "from-env")]);
        let (key, source) = resolve(SecretSlot::Llm, "https://api.openai.com/v1", None, &store, &env);
        assert_eq!(key.as_deref(), Some("from-settings"));
        assert_eq!(source, KeySource::Settings);
    }

    #[test]
    fn openai_variable_is_never_sent_to_other_servers() {
        let store = InMemorySecretStore::default();
        let env = env_with(&[("OPENAI_API_KEY", "sk-openai")]);
        let (key, _) = resolve(SecretSlot::Llm, "https://api.openai.com/v1", None, &store, &env);
        assert_eq!(key.as_deref(), Some("sk-openai"));

        let (key, source) = resolve(SecretSlot::Llm, "https://other.example/v1", None, &store, &env);
        assert_eq!(key, None);
        assert_eq!(source, KeySource::None);
    }

    #[test]
    fn voice_reuses_llm_key_only_on_the_same_server() {
        let store = InMemorySecretStore::default();
        store
            .set(SecretSlot::Llm, &Secret::new("llm-key").unwrap())
            .unwrap();
        let env = env_with(&[]);
        let llm = Some("https://api.openai.com/v1");

        let (key, source) = resolve(SecretSlot::Tts, "https://api.openai.com/v1", llm, &store, &env);
        assert_eq!(key.as_deref(), Some("llm-key"));
        assert_eq!(source, KeySource::SharedWithLlm);

        let (key, source) = resolve(SecretSlot::Tts, "https://tts.example/v1", llm, &store, &env);
        assert_eq!(key, None);
        assert_eq!(source, KeySource::None);
    }

    #[test]
    fn deleting_restores_environment_key() {
        let store = InMemorySecretStore::default();
        store.set(SecretSlot::Stt, &Secret::new("a").unwrap()).unwrap();
        store.delete(SecretSlot::Stt).unwrap();
        let env = env_with(&[("COMPANION_STT_API_KEY", "b")]);
        let (key, source) = resolve(SecretSlot::Stt, "http://localhost:9000/v1", None, &store, &env);
        assert_eq!(key.as_deref(), Some("b"));
        assert_eq!(
            source,
            KeySource::Environment {
                variable: "COMPANION_STT_API_KEY".into()
            }
        );
    }
}
