use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::error::Result;
use crate::storage::Database;
use crate::sync::lock;

use super::Settings;

const KEY: &str = "settings";
const BROKEN_KEY: &str = "settings.broken";

/// 설정을 메모리에 들고 있으면서 바뀔 때마다 SQLite에 저장한다.
pub struct SettingsStore {
    db: Arc<Database>,
    current: Mutex<Settings>,
}

impl SettingsStore {
    /// 저장된 설정을 읽는다. 내용이 깨졌으면 따로 보관하고 기본값으로 시작한다.
    pub fn load(db: Arc<Database>) -> Self {
        let settings = match db.kv_get(KEY) {
            Ok(Some(raw)) => serde_json::from_str::<Settings>(&raw).unwrap_or_else(|_| {
                tracing::warn!("저장된 설정을 읽지 못해 기본값으로 시작합니다");
                let _ = db.kv_set(BROKEN_KEY, &raw);
                Settings::default()
            }),
            Ok(None) => Settings::default(),
            Err(error) => {
                tracing::warn!(%error, "설정을 불러오지 못했습니다");
                Settings::default()
            }
        };
        Self {
            db,
            current: Mutex::new(settings.sanitized()),
        }
    }

    pub fn get(&self) -> Settings {
        lock(&self.current).clone()
    }

    /// 바뀐 부분만 합쳐서 저장하고 결과를 돌려준다. 저장에 실패하면 메모리 값도 그대로 둔다.
    pub fn update(&self, patch: &Value) -> Result<Settings> {
        let mut current = lock(&self.current);
        let next = current.merged(patch)?;
        let raw = serde_json::to_string(&next)
            .map_err(|_| crate::error::AppError::internal("settings serialize"))?;
        self.db.kv_set(KEY, &raw)?;
        *current = next.clone();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        {
            let store = SettingsStore::load(Arc::new(Database::open(&path).unwrap()));
            store
                .update(&json!({"character": {"name": "단풍", "speechStyle": "casual"}, "window": {"alwaysOnTop": false}}))
                .unwrap();
        }
        let reopened = SettingsStore::load(Arc::new(Database::open(&path).unwrap()));
        let settings = reopened.get();
        assert_eq!(settings.character.name, "단풍");
        assert_eq!(settings.character.speech_style, super::super::SpeechStyle::Casual);
        assert!(!settings.window.always_on_top);
    }

    #[test]
    fn broken_settings_fall_back_to_defaults_and_are_kept() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        db.kv_set(KEY, "{ 깨진 내용").unwrap();
        let store = SettingsStore::load(db.clone());
        assert_eq!(store.get(), Settings::default());
        assert_eq!(db.kv_get(BROKEN_KEY).unwrap().as_deref(), Some("{ 깨진 내용"));
    }

    #[test]
    fn failed_update_changes_nothing() {
        let store = SettingsStore::load(Arc::new(Database::open_in_memory().unwrap()));
        let before = store.get();
        assert!(store.update(&json!({"tts": {"rate": "빠르게"}})).is_err());
        assert_eq!(store.get(), before);
    }
}
