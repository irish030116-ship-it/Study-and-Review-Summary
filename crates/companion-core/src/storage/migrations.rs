use rusqlite::Connection;

/// 순서대로 한 번씩만 적용한다. 이미 배포한 항목은 고치지 말고 뒤에 새 항목을 더한다.
const MIGRATIONS: &[&str] = &[
    // 1: 최초 구조
    "
    CREATE TABLE kv (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

    CREATE TABLE messages (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        role       TEXT    NOT NULL CHECK (role IN ('user', 'assistant')),
        origin     TEXT    NOT NULL CHECK (origin IN ('chat', 'proactive')),
        content    TEXT    NOT NULL,
        expression TEXT,
        intensity  REAL,
        created_at INTEGER NOT NULL
    );

    CREATE TABLE memories (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        kind       TEXT    NOT NULL CHECK (kind IN ('profile', 'preference', 'appointment', 'fact')),
        content    TEXT    NOT NULL,
        importance REAL    NOT NULL,
        due_at     TEXT,
        source     TEXT    NOT NULL CHECK (source IN ('auto', 'manual')),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX memories_due_at ON memories (due_at) WHERE due_at IS NOT NULL;

    CREATE TABLE proactive_log (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        app_id    TEXT    NOT NULL,
        line      TEXT    NOT NULL,
        spoken_at INTEGER NOT NULL
    );
    ",
];

pub fn run(connection: &mut Connection) -> rusqlite::Result<()> {
    let applied: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (version, sql) in (1_u32..).zip(MIGRATIONS) {
        if version <= applied {
            continue;
        }
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_once_and_is_repeatable() {
        let mut connection = Connection::open_in_memory().unwrap();
        run(&mut connection).unwrap();
        run(&mut connection).unwrap();
        let version: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version as usize, MIGRATIONS.len());
    }
}
