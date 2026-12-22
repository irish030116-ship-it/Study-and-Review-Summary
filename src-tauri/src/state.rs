use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use companion_core::activity::ActivitySensor;
use companion_core::conversation::ConversationEngine;
use companion_core::error::{ErrorCode, ErrorPayload, Result};
use companion_core::http::HttpClients;
use companion_core::memory::MemoryService;
use companion_core::proactive::Proactive;
use companion_core::screen::ScreenView;
use companion_core::secrets::SecretStore;
use companion_core::settings::SettingsStore;
use companion_core::storage::Database;
use companion_core::voice::stt::{WhisperEngine, WhisperModels};
use companion_core::voice::tts::SystemSpeech;
use companion_core::voice::{Listener, Microphone};

use crate::windows::character::CharacterState;

/// 앱이 켜져 있는 동안 모든 창과 백그라운드 작업이 함께 쓰는 상태.
pub struct AppState {
    pub data_dir: PathBuf,
    pub db: Arc<Database>,
    pub settings: SettingsStore,
    pub secrets: Box<dyn SecretStore>,
    pub http: HttpClients,
    pub engine: ConversationEngine,
    pub memory: MemoryService,
    pub system_speech: Arc<dyn SystemSpeech>,
    pub microphone: Arc<dyn Microphone>,
    pub listener: Listener,
    pub whisper: Arc<dyn WhisperEngine>,
    pub whisper_models: WhisperModels,
    pub activity: Box<dyn ActivitySensor>,
    /// 쓰고 있는 앱을 확인하지 못했다면 그 이유
    pub activity_problem: Mutex<Option<ErrorCode>>,
    pub proactive: Proactive,
    pub screen: ScreenView,
    pub character: CharacterState,
    /// 시작할 때 생긴 문제. 캐릭터 창이 준비되면 보여 준다.
    pub startup_notices: Vec<ErrorPayload>,
}

pub type Shared = Arc<AppState>;

impl AppState {
    /// `profile`은 데이터 폴더를 따로 지정했을 때의 이름이다.
    pub fn open(data_dir: &Path, profile: Option<&str>) -> Result<Self> {
        let (db, notice) = Database::open_or_recover(&data_dir.join("companion.db"))?;
        let db = Arc::new(db);
        let http = HttpClients::new()?;
        Ok(Self {
            data_dir: data_dir.to_owned(),
            settings: SettingsStore::load(db.clone()),
            secrets: companion_platform::secret_store(profile),
            system_speech: companion_platform::system_speech(),
            microphone: companion_platform::system_microphone(),
            listener: Listener::default(),
            whisper: companion_platform::whisper_engine(),
            whisper_models: WhisperModels::new(data_dir.join("models"), http.clone()),
            http,
            memory: MemoryService::new(db.clone()),
            activity: companion_platform::activity_sensor(),
            activity_problem: Mutex::default(),
            proactive: Proactive::new(db.clone()),
            screen: ScreenView::new(companion_platform::screen_grabber()),
            engine: ConversationEngine::new(db.clone()),
            db,
            character: CharacterState::default(),
            startup_notices: notice.into_iter().map(ErrorPayload::from).collect(),
        })
    }
}
