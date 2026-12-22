//! SQLite 저장소. 모든 데이터는 사용자 PC의 파일 하나에만 저장된다.

mod memories;
mod messages;
mod migrations;
mod proactive_log;

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::sync::lock;

pub use memories::{Memory, MemoryDraft, MemoryKind, MemorySource};
pub use messages::{MessageOrigin, MessageRole, NewMessage, StoredMessage};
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

    /// 지운 내용이 WAL 파일에도 남지 않도록 정리한다.
    fn purge_deleted(&self) -> Result<()> {
        self.with(|c| c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
