use std::path::Path;
use std::sync::Arc;

use companion_core::conversation::ConversationEngine;
use companion_core::error::{ErrorPayload, Result};
use companion_core::http::HttpClients;
use companion_core::memory::MemoryService;
use companion_core::secrets::SecretStore;
use companion_core::settings::SettingsStore;
use companion_core::storage::Database;

/// 앱이 켜져 있는 동안 모든 창과 백그라운드 작업이 함께 쓰는 상태.
pub struct AppState {
    pub settings: SettingsStore,
    pub secrets: Box<dyn SecretStore>,
    pub http: HttpClients,
    pub engine: ConversationEngine,
    pub memory: MemoryService,
    /// 시작할 때 생긴 문제. 캐릭터 창이 준비되면 보여 준다.
    pub startup_notices: Vec<ErrorPayload>,
}

pub type Shared = Arc<AppState>;

impl AppState {
    pub fn open(data_dir: &Path, secrets: Box<dyn SecretStore>) -> Result<Self> {
        let (db, notice) = Database::open_or_recover(&data_dir.join("companion.db"))?;
        let db = Arc::new(db);
        Ok(Self {
            settings: SettingsStore::load(db.clone()),
            secrets,
            http: HttpClients::new()?,
            memory: MemoryService::new(db.clone()),
            engine: ConversationEngine::new(db),
            startup_notices: notice.into_iter().map(ErrorPayload::from).collect(),
        })
    }
}
