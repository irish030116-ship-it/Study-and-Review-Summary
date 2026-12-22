use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Database;
use crate::clock::now_ms;
use crate::emotion::{Emotion, Expression};
use crate::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MessageOrigin {
    /// 사용자가 시작한 대화
    Chat,
    /// 캐릭터가 먼저 건 말
    Proactive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoredMessage {
    pub id: i64,
    pub role: MessageRole,
    pub origin: MessageOrigin,
    pub content: String,
    pub emotion: Option<Emotion>,
    /// 유닉스 시각(밀리초)
    pub created_at: i64,
}

/// 대화 기록 한 쪽. 시간순이다.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MessagePage {
    pub messages: Vec<StoredMessage>,
    /// 더 오래된 대화가 남아 있는지
    pub has_older: bool,
}

pub struct NewMessage<'a> {
    pub role: MessageRole,
    pub origin: MessageOrigin,
    pub content: &'a str,
    pub emotion: Option<Emotion>,
}

impl<'a> NewMessage<'a> {
    pub fn user(content: &'a str) -> Self {
        Self {
            role: MessageRole::User,
            origin: MessageOrigin::Chat,
            content,
            emotion: None,
        }
    }

    pub fn assistant(content: &'a str, emotion: Emotion, origin: MessageOrigin) -> Self {
        Self {
            role: MessageRole::Assistant,
            origin,
            content,
            emotion: Some(emotion),
        }
    }
}

impl Database {
    pub fn append_message(&self, message: &NewMessage<'_>) -> Result<StoredMessage> {
        let created_at = now_ms();
        let id = self.with(|c| {
            c.execute(
                "INSERT INTO messages (role, origin, content, expression, intensity, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    role_name(message.role),
                    origin_name(message.origin),
                    message.content,
                    message.emotion.map(|e| e.expression.as_str()),
                    message.emotion.map(|e| f64::from(e.intensity)),
                    created_at,
                ],
            )?;
            Ok(c.last_insert_rowid())
        })?;
        Ok(StoredMessage {
            id,
            role: message.role,
            origin: message.origin,
            content: message.content.to_owned(),
            emotion: message.emotion,
            created_at,
        })
    }

    /// `before_id`보다 오래된 대화를 최신순으로 골라 시간순으로 돌려준다.
    pub fn messages_before(&self, before_id: Option<i64>, limit: u32) -> Result<Vec<StoredMessage>> {
        let mut messages = self.with(|c| {
            let mut statement = c.prepare_cached(
                "SELECT id, role, origin, content, expression, intensity, created_at FROM messages
                 WHERE ?1 IS NULL OR id < ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            statement
                .query_map(params![before_id, limit], from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })?;
        messages.reverse();
        Ok(messages)
    }

    pub fn message_page(&self, before_id: Option<i64>, size: u32) -> Result<MessagePage> {
        // 하나를 더 읽어 보고 남은 대화가 있는지 안다.
        let mut messages = self.messages_before(before_id, size + 1)?;
        let has_older = messages.len() > size as usize;
        if has_older {
            messages.remove(0);
        }
        Ok(MessagePage { messages, has_older })
    }

    pub fn recent_messages(&self, limit: u32) -> Result<Vec<StoredMessage>> {
        self.messages_before(None, limit)
    }

    /// 대화 기록을 모두 지운다. 기억은 건드리지 않는다.
    pub fn clear_messages(&self) -> Result<()> {
        self.with(|c| c.execute("DELETE FROM messages", []))?;
        self.purge_deleted()
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<StoredMessage> {
    let role: String = row.get(1)?;
    let origin: String = row.get(2)?;
    let expression: Option<String> = row.get(4)?;
    let intensity: Option<f64> = row.get(5)?;
    Ok(StoredMessage {
        id: row.get(0)?,
        role: if role == "user" {
            MessageRole::User
        } else {
            MessageRole::Assistant
        },
        origin: if origin == "proactive" {
            MessageOrigin::Proactive
        } else {
            MessageOrigin::Chat
        },
        content: row.get(3)?,
        emotion: expression
            .as_deref()
            .and_then(Expression::parse)
            .map(|expression| Emotion::new(expression, intensity.unwrap_or(0.5) as f32)),
        created_at: row.get(6)?,
    })
}

fn role_name(role: MessageRole) -> &'static str {
    match role {
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
    }
}

fn origin_name(origin: MessageOrigin) -> &'static str {
    match origin {
        MessageOrigin::Chat => "chat",
        MessageOrigin::Proactive => "proactive",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_order_and_emotion() {
        let db = Database::open_in_memory().unwrap();
        db.append_message(&NewMessage::user("안녕")).unwrap();
        let joy = Emotion::new(Expression::Joy, 0.75);
        db.append_message(&NewMessage::assistant("반가워요!", joy, MessageOrigin::Chat))
            .unwrap();

        let messages = db.recent_messages(10).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, MessageRole::User);
        assert_eq!(messages[0].emotion, None);
        assert_eq!(messages[1].content, "반가워요!");
        assert_eq!(messages[1].emotion, Some(joy));
    }

    #[test]
    fn pages_backwards() {
        let db = Database::open_in_memory().unwrap();
        for index in 1..=5 {
            db.append_message(&NewMessage::user(&format!("말 {index}")))
                .unwrap();
        }
        let latest = db.messages_before(None, 2).unwrap();
        assert_eq!(contents(&latest), ["말 4", "말 5"]);
        let older = db.messages_before(Some(latest[0].id), 2).unwrap();
        assert_eq!(contents(&older), ["말 2", "말 3"]);
    }

    #[test]
    fn knows_whether_older_messages_remain() {
        let db = Database::open_in_memory().unwrap();
        for index in 1..=5 {
            db.append_message(&NewMessage::user(&format!("말 {index}")))
                .unwrap();
        }
        let latest = db.message_page(None, 3).unwrap();
        assert_eq!(contents(&latest.messages), ["말 3", "말 4", "말 5"]);
        assert!(latest.has_older);
        let rest = db.message_page(Some(latest.messages[0].id), 3).unwrap();
        assert_eq!(contents(&rest.messages), ["말 1", "말 2"]);
        assert!(!rest.has_older);
    }

    fn contents(messages: &[StoredMessage]) -> Vec<&str> {
        messages.iter().map(|m| m.content.as_str()).collect()
    }
}
