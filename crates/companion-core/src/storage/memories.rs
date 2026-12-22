use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Database;
use crate::clock::now_ms;
use crate::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MemoryKind {
    /// 이름이나 호칭처럼 사용자를 나타내는 정보
    Profile,
    /// 좋아하는 것과 싫어하는 것
    Preference,
    /// 날짜가 있는 약속과 일정
    Appointment,
    /// 그 밖에 기억할 만한 사실
    Fact,
}

impl MemoryKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Preference => "preference",
            Self::Appointment => "appointment",
            Self::Fact => "fact",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "profile" => Self::Profile,
            "preference" => Self::Preference,
            "appointment" => Self::Appointment,
            "fact" => Self::Fact,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MemorySource {
    /// 대화에서 자동으로 뽑은 기억
    Auto,
    /// 사용자가 직접 적거나 고친 기억
    Manual,
}

/// 저장된 장기 기억 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Memory {
    pub id: i64,
    pub kind: MemoryKind,
    pub content: String,
    /// 0.0~1.0
    pub importance: f32,
    /// 약속 날짜. `2026-12-25` 또는 `2026-12-25T15:00` (사용자 PC의 현지 시각)
    pub due_at: Option<String>,
    pub source: MemorySource,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 저장하기 전의 기억.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDraft {
    pub kind: MemoryKind,
    pub content: String,
    pub importance: f32,
    pub due_at: Option<String>,
}

const COLUMNS: &str = "id, kind, content, importance, due_at, source, created_at, updated_at";

impl Database {
    pub fn insert_memory(&self, draft: &MemoryDraft, source: MemorySource) -> Result<Memory> {
        let now = now_ms();
        let id = self.with(|c| {
            c.execute(
                "INSERT INTO memories (kind, content, importance, due_at, source, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    draft.kind.as_str(),
                    draft.content,
                    f64::from(draft.importance),
                    draft.due_at,
                    source_name(source),
                    now
                ],
            )?;
            Ok(c.last_insert_rowid())
        })?;
        Ok(Memory {
            id,
            kind: draft.kind,
            content: draft.content.clone(),
            importance: draft.importance,
            due_at: draft.due_at.clone(),
            source,
            created_at: now,
            updated_at: now,
        })
    }

    /// 고친 기억이 있으면 `true`.
    pub fn update_memory(&self, id: i64, draft: &MemoryDraft, source: MemorySource) -> Result<bool> {
        let changed = self.with(|c| {
            c.execute(
                "UPDATE memories SET kind = ?2, content = ?3, importance = ?4, due_at = ?5,
                                     source = ?6, updated_at = ?7 WHERE id = ?1",
                params![
                    id,
                    draft.kind.as_str(),
                    draft.content,
                    f64::from(draft.importance),
                    draft.due_at,
                    source_name(source),
                    now_ms()
                ],
            )
        })?;
        Ok(changed > 0)
    }

    pub fn delete_memory(&self, id: i64) -> Result<bool> {
        let changed = self.with(|c| c.execute("DELETE FROM memories WHERE id = ?1", [id]))?;
        self.purge_deleted()?;
        Ok(changed > 0)
    }

    /// 최근에 바뀐 순서로 모두 읽는다.
    pub fn all_memories(&self) -> Result<Vec<Memory>> {
        self.with(|c| {
            let mut statement = c.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM memories ORDER BY updated_at DESC, id DESC"
            ))?;
            statement.query_map([], from_row)?.collect()
        })
    }

    pub fn clear_memories(&self) -> Result<()> {
        self.with(|c| c.execute("DELETE FROM memories", []))?;
        self.purge_deleted()
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Memory> {
    let kind: String = row.get(1)?;
    let importance: f64 = row.get(3)?;
    let source: String = row.get(5)?;
    Ok(Memory {
        id: row.get(0)?,
        kind: MemoryKind::parse(&kind).unwrap_or(MemoryKind::Fact),
        content: row.get(2)?,
        importance: importance as f32,
        due_at: row.get(4)?,
        source: if source == "manual" {
            MemorySource::Manual
        } else {
            MemorySource::Auto
        },
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn source_name(source: MemorySource) -> &'static str {
    match source {
        MemorySource::Auto => "auto",
        MemorySource::Manual => "manual",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(content: &str) -> MemoryDraft {
        MemoryDraft {
            kind: MemoryKind::Preference,
            content: content.into(),
            importance: 0.5,
            due_at: None,
        }
    }

    #[test]
    fn create_update_delete() {
        let db = Database::open_in_memory().unwrap();
        let saved = db
            .insert_memory(&draft("커피를 좋아함"), MemorySource::Auto)
            .unwrap();
        assert!(
            db.update_memory(saved.id, &draft("커피보다 차를 좋아함"), MemorySource::Manual)
                .unwrap()
        );

        let all = db.all_memories().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].content, "커피보다 차를 좋아함");
        assert_eq!(all[0].source, MemorySource::Manual);

        assert!(db.delete_memory(saved.id).unwrap());
        assert!(!db.delete_memory(saved.id).unwrap());
        assert!(db.all_memories().unwrap().is_empty());
    }

    #[test]
    fn memories_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        Database::open(&path)
            .unwrap()
            .insert_memory(
                &MemoryDraft {
                    kind: MemoryKind::Appointment,
                    content: "치과 예약".into(),
                    importance: 0.8,
                    due_at: Some("2026-12-25T15:00".into()),
                },
                MemorySource::Auto,
            )
            .unwrap();
        let reopened = Database::open(&path).unwrap().all_memories().unwrap();
        assert_eq!(reopened[0].content, "치과 예약");
        assert_eq!(reopened[0].due_at.as_deref(), Some("2026-12-25T15:00"));
    }

    #[test]
    fn clearing_messages_keeps_memories() {
        let db = Database::open_in_memory().unwrap();
        db.insert_memory(&draft("고양이를 좋아함"), MemorySource::Auto)
            .unwrap();
        db.clear_messages().unwrap();
        assert_eq!(db.all_memories().unwrap().len(), 1);
        db.clear_memories().unwrap();
        assert!(db.all_memories().unwrap().is_empty());
    }
}
