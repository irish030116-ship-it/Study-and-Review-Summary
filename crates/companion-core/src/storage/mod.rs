//! SQLite 저장소. 모든 데이터는 사용자 PC의 파일 하나에만 저장된다.

mod memories;
mod messages;
mod migrations;
mod proactive_log;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::clock::now_ms;
use crate::error::{ErrorCode, Result};
use crate::sync::lock;

pub use memories::{Memory, MemoryDraft, MemoryKind, MemorySource};
pub use messages::{MessageOrigin, MessagePage, MessageRole, NewMessage, StoredMessage};
pub use proactive_log::ProactiveRecord;

/// 데이터베이스 연결 하나를 여러 모듈이 나눠 쓴다. 작업이 모두 짧아서 잠금 하나로 충분하다.
pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        Self::prepare(connection)
    }

    /// 저장소에 문제가 있어도 앱은 켜지게 한다. 문제가 있었으면 사용자에게 알릴 내용을 함께 준다.
    ///
    /// 파일이 손상되었으면 지우지 않고 이름만 바꿔 보관한 다음 새로 만든다.
    pub fn open_or_recover(path: &Path) -> Result<(Self, Option<ErrorCode>)> {
        let error = match Self::open(path) {
            Ok(database) => return Ok((database, None)),
            Err(error) => error,
        };
        tracing::error!(%error, "저장소를 열지 못했습니다");
        if is_damaged(path)
            && set_aside(path)
            && let Ok(database) = Self::open(path)
        {
            return Ok((database, Some(ErrorCode::StorageRecovered)));
        }
        Ok((Self::open_in_memory()?, Some(ErrorCode::StorageUnavailable)))
    }

    /// 파일을 만들지 않는 저장소. 테스트와, 디스크를 쓸 수 없을 때의 임시 저장소로 쓴다.
    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        connection.pragma_update(None, "foreign_keys", "ON")?;
        // 지운 대화가 파일 안에 남지 않도록 덮어쓴다.
        connection.pragma_update(None, "secure_delete", "ON")?;
        migrations::run(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn with<T>(&self, work: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Result<T> {
        Ok(work(&mut lock(&self.connection))?)
    }

    /// 저장이 실패하는 상황을 만든다.
    #[cfg(test)]
    pub(crate) fn break_table(&self, table: &str) {
        self.with(|c| c.execute_batch(&format!("DROP TABLE {table}")))
            .unwrap();
    }

    pub fn kv_get(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| {
            c.query_row("SELECT value FROM kv WHERE key = ?1", [key], |row| row.get(0))
                .optional()
        })
    }

    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO kv (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
        })?;
        Ok(())
    }

    /// `key`로 처음 부르면 `true`다. 한 번만 할 일에 쓴다.
    pub fn first_time(&self, key: &str) -> Result<bool> {
        let first = self.kv_get(key)?.is_none();
        if first {
            self.kv_set(key, "done")?;
        }
        Ok(first)
    }

    /// 지운 내용이 WAL 파일에도 남지 않도록 정리한다.
    fn purge_deleted(&self) -> Result<()> {
        self.with(|c| c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())))
    }
}

/// 파일은 읽을 수 있는데 내용이 SQLite가 아니거나 깨졌는지 확인한다.
/// 권한 문제나 다른 프로그램의 잠금 때문에 멀쩡한 파일을 치우면 안 된다.
fn is_damaged(path: &Path) -> bool {
    use rusqlite::ffi::ErrorCode::{DatabaseCorrupt, NotADatabase};

    let check = || -> rusqlite::Result<String> {
        Connection::open(path)?.query_row("PRAGMA quick_check", [], |row| row.get(0))
    };
    match check() {
        Ok(result) => result != "ok",
        Err(rusqlite::Error::SqliteFailure(error, _)) => {
            matches!(error.code, DatabaseCorrupt | NotADatabase)
        }
        Err(_) => false,
    }
}

fn set_aside(path: &Path) -> bool {
    let stamp = now_ms();
    let with_suffix = |suffix: &str| -> PathBuf {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        name.into()
    };
    for suffix in ["-wal", "-shm"] {
        let _ = std::fs::rename(
            with_suffix(suffix),
            with_suffix(&format!(".broken-{stamp}{suffix}")),
        );
    }
    std::fs::rename(path, with_suffix(&format!(".broken-{stamp}"))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn something_happens_for_the_first_time_only_once() {
        let db = Database::open_in_memory().unwrap();
        assert!(db.first_time("greeting").unwrap());
        assert!(!db.first_time("greeting").unwrap());
        assert!(db.first_time("other").unwrap());
    }

    #[test]
    fn damaged_file_is_kept_and_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        std::fs::write(&path, "SQLite 파일이 아닌 내용".repeat(200)).unwrap();

        let (db, notice) = Database::open_or_recover(&path).unwrap();
        assert_eq!(notice, Some(ErrorCode::StorageRecovered));
        db.kv_set("a", "1").unwrap();
        drop(db);

        let kept = std::fs::read_dir(dir.path())
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains(".broken-")
            })
            .count();
        assert_eq!(kept, 1);
        let (reopened, notice) = Database::open_or_recover(&path).unwrap();
        assert_eq!(notice, None);
        assert_eq!(reopened.kv_get("a").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn unusable_location_falls_back_to_memory() {
        let dir = tempfile::tempdir().unwrap();
        let (db, notice) = Database::open_or_recover(&dir.path().join("없는 폴더/test.db")).unwrap();
        assert_eq!(notice, Some(ErrorCode::StorageUnavailable));
        db.kv_set("a", "1").unwrap();
    }

    #[test]
    fn key_values_are_overwritten() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.kv_get("a").unwrap(), None);
        db.kv_set("a", "1").unwrap();
        db.kv_set("a", "2").unwrap();
        assert_eq!(db.kv_get("a").unwrap().as_deref(), Some("2"));
    }

    #[test]
    fn deleted_conversation_does_not_remain_in_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let secret = "지워져야하는아주특별한문장";
        let db = Database::open(&path).unwrap();
        db.append_message(&NewMessage::user(secret)).unwrap();
        db.clear_messages().unwrap();

        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            let found = bytes
                .windows(secret.len())
                .any(|window| window == secret.as_bytes());
            assert!(!found, "삭제한 대화가 파일에 남아 있다");
        }
    }
}
