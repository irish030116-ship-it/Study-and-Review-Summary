use rusqlite::params;

use super::Database;
use crate::error::Result;

/// 캐릭터가 먼저 건 말의 기록. 쿨다운을 재시작 뒤에도 이어 가고 같은 말을 피하는 데 쓴다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProactiveRecord {
    pub app_id: String,
    pub line: String,
    /// 유닉스 시각(밀리초)
    pub spoken_at: i64,
}

/// 이보다 오래된 기록은 쓸 일이 없어서 지운다.
const KEEP: u32 = 60;

impl Database {
    pub fn log_proactive(&self, record: &ProactiveRecord) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO proactive_log (app_id, line, spoken_at) VALUES (?1, ?2, ?3)",
                params![record.app_id, record.line, record.spoken_at],
            )?;
            c.execute(
                "DELETE FROM proactive_log WHERE id NOT IN
                     (SELECT id FROM proactive_log ORDER BY id DESC LIMIT ?1)",
                [KEEP],
            )
        })?;
        Ok(())
    }

    /// 최신순.
    pub fn recent_proactive(&self, limit: u32) -> Result<Vec<ProactiveRecord>> {
        self.with(|c| {
            let mut statement = c.prepare_cached(
                "SELECT app_id, line, spoken_at FROM proactive_log ORDER BY id DESC LIMIT ?1",
            )?;
            statement
                .query_map([limit], |row| {
                    Ok(ProactiveRecord {
                        app_id: row.get(0)?,
                        line: row.get(1)?,
                        spoken_at: row.get(2)?,
                    })
                })?
                .collect()
        })
    }

    pub fn clear_proactive_log(&self) -> Result<()> {
        self.with(|c| c.execute("DELETE FROM proactive_log", []))?;
        self.purge_deleted()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_recent_records() {
        let db = Database::open_in_memory().unwrap();
        for index in 0..(i64::from(KEEP) + 5) {
            db.log_proactive(&ProactiveRecord {
                app_id: "editor.exe".into(),
                line: format!("말 {index}"),
                spoken_at: index,
            })
            .unwrap();
        }
        let all = db.recent_proactive(1000).unwrap();
        assert_eq!(all.len(), KEEP as usize);
        assert_eq!(all[0].spoken_at, i64::from(KEEP) + 4);
    }
}
