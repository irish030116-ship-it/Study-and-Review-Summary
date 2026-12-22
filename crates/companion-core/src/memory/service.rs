use std::sync::Arc;

use chrono::NaiveDateTime;

use super::extract::{
    AppointmentChange, MemoryExtractor, RuleExtractor, appointment_change, asks_to_remember, clean,
    is_sensitive, looks_memorable,
};
use super::retrieve::{LexicalRetriever, MemoryRetriever, describe};
use super::when::{When, find_when};
use crate::error::{AppError, ErrorCode, Result};
use crate::korean::{similarity, tokens};
use crate::storage::{Database, Memory, MemoryDraft, MemoryKind, MemorySource};

/// 기억을 배우고, 찾고, 고치는 창구.
pub struct MemoryService {
    db: Arc<Database>,
    retriever: Box<dyn MemoryRetriever>,
}

impl MemoryService {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            retriever: Box::new(LexicalRetriever),
        }
    }

    /// 지금 하는 말과 관련 있는 기억을 프롬프트에 넣을 문장으로 돌려준다.
    pub async fn recall(&self, said: &str, now: NaiveDateTime) -> Vec<String> {
        let memories = match self.db.all_memories() {
            Ok(memories) => memories,
            Err(error) => {
                tracing::warn!(%error, "기억을 읽지 못했습니다");
                return Vec::new();
            }
        };
        let related = self.retriever.retrieve(said, now, &memories).await;
        tracing::info!(total = memories.len(), related = related.len(), "관련 기억 검색");
        related.iter().map(|memory| describe(memory, now)).collect()
    }

    /// 사용자의 말에서 새로 알게 된 것을 저장하고, 새로 저장하거나 고친 기억을 돌려준다.
    ///
    /// `auto`가 꺼져 있으면 기억해 달라고 직접 부탁한 것만 저장한다.
    pub async fn learn(
        &self,
        said: &str,
        now: NaiveDateTime,
        auto: bool,
        extractor: &dyn MemoryExtractor,
    ) -> Vec<Memory> {
        let explicit = asks_to_remember(said);
        if is_sensitive(said) || !(explicit || auto && looks_memorable(said, now)) {
            return Vec::new();
        }
        let change = appointment_change(said);
        if change == Some(AppointmentChange::Cancelled) {
            return self.cancel_appointments(said, now).unwrap_or_else(|error| {
                tracing::warn!(%error, "취소된 약속을 표시하지 못했습니다");
                Vec::new()
            });
        }
        let drafts = match extractor.extract(said, now).await {
            Ok(drafts) if drafts.is_empty() && explicit => rules(said, now).await,
            Ok(drafts) => drafts,
            Err(error) => {
                tracing::warn!(%error, "모델로 기억을 뽑지 못해 규칙으로 대신합니다");
                rules(said, now).await
            }
        };
        let moved = change == Some(AppointmentChange::Moved);
        let mut learned = Vec::new();
        for draft in drafts {
            match self.remember(&draft, moved, now) {
                Ok(Some(memory)) => learned.push(memory),
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "기억을 저장하지 못했습니다"),
            }
        }
        learned
    }

    /// 이미 아는 내용이면 `None`, 예전 기억을 바로잡는 내용이면 고치고, 아니면 새로 저장한다.
    fn remember(&self, draft: &MemoryDraft, moved: bool, now: NaiveDateTime) -> Result<Option<Memory>> {
        let existing = self.db.all_memories()?;
        match compare(draft, &existing, moved, now) {
            Novelty::Known => Ok(None),
            Novelty::New => self.db.insert_memory(draft, MemorySource::Auto).map(Some),
            Novelty::Replaces(known) => {
                self.db.update_memory(known.id, draft, MemorySource::Auto)?;
                Ok(Some(Memory {
                    content: draft.content.clone(),
                    due_at: draft.due_at.clone(),
                    importance: draft.importance,
                    ..known.clone()
                }))
            }
        }
    }

    /// 지우지 않고 취소되었다고 적어 둔다. 그래야 "내일 치과 가시죠?"라고 묻지 않는다.
    fn cancel_appointments(&self, said: &str, now: NaiveDateTime) -> Result<Vec<Memory>> {
        let mut cancelled = Vec::new();
        for memory in self.db.all_memories()? {
            if !is_upcoming(&memory, now)
                || memory.content.ends_with(CANCELLED_MARK)
                || !mentions(said, &memory, now)
            {
                continue;
            }
            let draft = MemoryDraft {
                kind: memory.kind,
                content: format!("{}{CANCELLED_MARK}", memory.content),
                importance: memory.importance,
                due_at: memory.due_at.clone(),
            };
            self.db.update_memory(memory.id, &draft, memory.source)?;
            cancelled.push(Memory {
                content: draft.content,
                ..memory
            });
        }
        Ok(cancelled)
    }

    /// 최근에 바뀐 순서로 모두 돌려준다.
    pub fn list(&self) -> Result<Vec<Memory>> {
        self.db.all_memories()
    }

    /// 사용자가 설정 화면에서 직접 적은 기억.
    pub fn add(&self, draft: MemoryDraft) -> Result<Memory> {
        self.db.insert_memory(&checked(draft)?, MemorySource::Manual)
    }

    pub fn edit(&self, id: i64, draft: MemoryDraft) -> Result<()> {
        if self
            .db
            .update_memory(id, &checked(draft)?, MemorySource::Manual)?
        {
            Ok(())
        } else {
            Err(AppError::new(ErrorCode::InvalidInput, "no such memory"))
        }
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db.delete_memory(id).map(drop)
    }

    pub fn clear(&self) -> Result<()> {
        self.db.clear_memories()
    }
}

async fn rules(said: &str, now: NaiveDateTime) -> Vec<MemoryDraft> {
    RuleExtractor.extract(said, now).await.unwrap_or_default()
}

fn checked(draft: MemoryDraft) -> Result<MemoryDraft> {
    let sensitive = is_sensitive(&draft.content);
    let bad_date = draft
        .due_at
        .as_deref()
        .is_some_and(|due| When::from_storage(due).is_none());
    if bad_date {
        return Err(AppError::new(ErrorCode::InvalidInput, "bad due date"));
    }
    clean(draft).ok_or_else(|| {
        if sensitive {
            ErrorCode::MemorySensitive.into()
        } else {
            AppError::new(ErrorCode::InvalidInput, "memory is too short")
        }
    })
}

const CANCELLED_MARK: &str = " (취소됨)";

/// 새로 알게 된 것과 이미 있는 기억의 관계
#[derive(Debug, PartialEq)]
enum Novelty<'a> {
    New,
    Known,
    Replaces(&'a Memory),
}

fn compare<'a>(draft: &MemoryDraft, existing: &'a [Memory], moved: bool, now: NaiveDateTime) -> Novelty<'a> {
    let same_kind = existing.iter().filter(|memory| memory.kind == draft.kind);
    for known in same_kind {
        let same_content = similarity(&draft.content, &known.content) >= 0.85;
        let related = match draft.kind {
            // 값이 하나뿐인 정보. "사는 곳: 서울" → "사는 곳: 부산"
            MemoryKind::Profile => same_content || label(&draft.content) == label(&known.content),
            MemoryKind::Preference => {
                same_content
                    || same_favorite(&draft.content, &known.content)
                    || changed_mind(&draft.content, &known.content)
            }
            MemoryKind::Fact => same_content,
            MemoryKind::Appointment => {
                let (new, old) = (due(draft.due_at.as_deref()), due(known.due_at.as_deref()));
                let same_event = same_content || subject_similarity(&draft.content, &known.content) >= 0.7;
                let same_day = new.map(|when| when.date) == old.map(|when| when.date);
                if same_event
                    && same_day
                    && old.is_some_and(|when| when.time.is_some())
                    && new.is_some_and(|when| when.time.is_none())
                {
                    return Novelty::Known;
                }
                same_event && (same_day || moved && is_upcoming(known, now))
            }
        };
        if related {
            let identical = known.content == draft.content && known.due_at == draft.due_at;
            return if identical {
                Novelty::Known
            } else {
                Novelty::Replaces(known)
            };
        }
    }
    Novelty::New
}

fn label(content: &str) -> Option<&str> {
    content.split_once(':').map(|(label, _)| label.trim())
}

/// "최애 음식: 떡볶이" → "최애 음식: 라면". 취미처럼 여러 개일 수 있는 것은 바꾸지 않고 쌓는다.
fn same_favorite(a: &str, b: &str) -> bool {
    label(a).is_some_and(|name| {
        ["최애", "제일", "가장"].iter().any(|best| name.starts_with(best)) && label(b) == Some(name)
    })
}

/// "커피를 좋아한다" → "커피를 싫어한다"
fn changed_mind(a: &str, b: &str) -> bool {
    let has_stance = |text: &str| {
        ["좋아", "싫어", "못 먹", "안 먹"]
            .iter()
            .any(|word| text.contains(word))
    };
    has_stance(a) && has_stance(b) && subject_similarity(a, b) >= 0.7
}

fn due(text: Option<&str>) -> Option<When> {
    text.and_then(When::from_storage)
}

fn is_upcoming(memory: &Memory, now: NaiveDateTime) -> bool {
    memory.kind == MemoryKind::Appointment
        && due(memory.due_at.as_deref()).is_some_and(|due| due.date >= now.date())
}

/// 사용자의 말이 이 약속을 가리키는지. "약속"이나 "예약"만 겹치면 날짜까지 같아야 한다.
fn mentions(said: &str, memory: &Memory, now: NaiveDateTime) -> bool {
    const GENERIC: &[&str] = &["약속", "예약", "일정", "모임", "회의", "가기로", "만나기로", "함"];
    let same_day =
        find_when(said, now).map(|when| when.date) == due(memory.due_at.as_deref()).map(|when| when.date);
    let words = tokens(said);
    tokens(&memory.content)
        .iter()
        .filter(|known| words.iter().any(|word| word.is_same_word(known)))
        .any(|known| same_day || !GENERIC.contains(&known.text.as_str()))
}

/// 서술어와 정도를 나타내는 말을 빼고 무엇에 대한 말인지 비교한다.
fn subject_similarity(a: &str, b: &str) -> f32 {
    const DEGREES: &[&str] = &[
        "매우", "정말", "아주", "가장", "제일", "특히", "많이", "더", "못", "안",
    ];
    let subject = |text: &str| {
        let words = tokens(text);
        let keep = if words.len() > 1 {
            words.len() - 1
        } else {
            words.len()
        };
        words
            .into_iter()
            .take(keep)
            .filter(|word| !DEGREES.contains(&word.text.as_str()))
            .map(|word| word.stem)
            .collect::<Vec<_>>()
            .join("")
    };
    similarity(&subject(a), &subject(b))
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use chrono::NaiveDate;

    use super::*;

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 0, 0)
            .unwrap()
    }

    fn service() -> MemoryService {
        MemoryService::new(Arc::new(Database::open_in_memory().unwrap()))
    }

    async fn tell(service: &MemoryService, said: &str) -> Vec<String> {
        service
            .learn(said, now(), true, &RuleExtractor)
            .await
            .into_iter()
            .map(|memory| memory.content)
            .collect()
    }

    fn known(service: &MemoryService) -> Vec<String> {
        let mut contents: Vec<String> = service.list().unwrap().into_iter().map(|m| m.content).collect();
        contents.sort();
        contents
    }

    struct Broken;

    #[async_trait]
    impl MemoryExtractor for Broken {
        async fn extract(&self, _: &str, _: NaiveDateTime) -> Result<Vec<MemoryDraft>> {
            Err(ErrorCode::LlmBadResponse.into())
        }
    }

    #[tokio::test]
    async fn learns_once_and_recalls_only_what_matters() {
        let service = service();
        assert_eq!(
            tell(&service, "나는 매운 음식을 못 먹어").await,
            ["매운 음식을 못 먹는다"]
        );
        assert_eq!(tell(&service, "난 재즈를 좋아해").await, ["재즈를 좋아한다"]);
        assert_eq!(
            tell(&service, "나는 매운 음식을 못 먹어").await,
            Vec::<String>::new()
        );

        let recalled = service.recall("점심 뭐 먹을까?", now()).await;
        assert_eq!(recalled, ["(취향) 매운 음식을 못 먹는다"]);
    }

    #[tokio::test]
    async fn newer_information_replaces_the_old() {
        let service = service();
        tell(&service, "저는 서울에 살아요").await;
        tell(&service, "저는 부산에 살아요").await;
        tell(&service, "나는 커피를 좋아해").await;
        tell(&service, "나는 녹차를 좋아해").await;
        tell(&service, "나는 커피를 싫어해").await;
        assert_eq!(
            known(&service),
            ["녹차를 좋아한다", "사는 곳: 부산", "커피를 싫어한다"]
        );
    }

    #[tokio::test]
    async fn favorites_change_but_hobbies_add_up() {
        let service = service();
        for said in [
            "내 취미는 등산이야",
            "내 취미는 독서야",
            "내 최애 음식은 떡볶이야",
            "내 최애 음식은 라면이야",
        ] {
            tell(&service, said).await;
        }
        assert_eq!(known(&service), ["최애 음식: 라면", "취미: 독서", "취미: 등산"]);
    }

    fn appointments(service: &MemoryService) -> Vec<(String, String)> {
        let mut result: Vec<(String, String)> = service
            .list()
            .unwrap()
            .into_iter()
            .map(|memory| (memory.due_at.unwrap(), memory.content))
            .collect();
        result.sort();
        result
    }

    #[tokio::test]
    async fn appointments_follow_what_the_user_says() {
        let service = service();
        let expect = |rows: &[(&str, &str)]| {
            let rows: Vec<(String, String)> = rows
                .iter()
                .map(|(due, content)| ((*due).into(), (*content).into()))
                .collect();
            assert_eq!(appointments(&service), rows);
        };
        tell(&service, "내일 치과 예약이 있어").await;
        tell(&service, "내일 오후 3시에 치과 예약이 있어").await;
        expect(&[("2026-12-23T15:00", "치과 예약")]);
        // 시간을 빼고 다시 말해도 알고 있던 시간을 잊지 않는다.
        tell(&service, "내일 치과 예약이 있어").await;
        expect(&[("2026-12-23T15:00", "치과 예약")]);
        // 날짜가 다르면 다른 약속이다.
        tell(&service, "금요일에 회의가 있어").await;
        tell(&service, "다음 주 월요일에 회의가 있어").await;
        expect(&[
            ("2026-12-23T15:00", "치과 예약"),
            ("2026-12-25", "회의"),
            ("2026-12-28", "회의"),
        ]);
        tell(&service, "치과 예약이 토요일로 미뤄졌어").await;
        tell(&service, "금요일 회의는 취소됐어").await;
        expect(&[
            ("2026-12-25", "회의 (취소됨)"),
            ("2026-12-26", "치과 예약"),
            ("2026-12-28", "회의"),
        ]);
        tell(&service, "치과 예약 취소했어").await;
        assert_eq!(appointments(&service)[1].1, "치과 예약 (취소됨)");
    }

    #[tokio::test]
    async fn without_auto_only_explicit_requests_are_saved() {
        let service = service();
        let learned = service
            .learn("나는 커피를 좋아해", now(), false, &RuleExtractor)
            .await;
        assert!(learned.is_empty());
        let learned = service
            .learn("나는 커피를 좋아해. 기억해 줘", now(), false, &RuleExtractor)
            .await;
        assert_eq!(learned.len(), 1);
    }

    #[tokio::test]
    async fn rules_take_over_when_the_model_fails() {
        let service = service();
        let learned = service.learn("나는 커피를 좋아해", now(), true, &Broken).await;
        assert_eq!(learned[0].content, "커피를 좋아한다");
    }

    #[test]
    fn manual_edits_are_validated() {
        let service = service();
        let draft = |content: &str, due_at: Option<&str>| MemoryDraft {
            kind: MemoryKind::Fact,
            content: content.into(),
            importance: 0.5,
            due_at: due_at.map(str::to_owned),
        };
        let memory = service
            .add(draft("  화분에 물 주는 날은 수요일  ", None))
            .unwrap();
        assert_eq!(memory.content, "화분에 물 주는 날은 수요일");
        assert_eq!(memory.source, MemorySource::Manual);
        service
            .edit(memory.id, draft("화분에 물 주는 날은 목요일", None))
            .unwrap();
        assert_eq!(known(&service), ["화분에 물 주는 날은 목요일"]);

        let code = |result: Result<Memory>| result.unwrap_err().code;
        assert_eq!(code(service.add(draft(" ", None))), ErrorCode::InvalidInput);
        assert_eq!(
            code(service.add(draft("회의", Some("내일쯤")))),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code(service.add(draft("비밀번호: 1234", None))),
            ErrorCode::MemorySensitive
        );
        assert!(service.edit(9999, draft("없는 기억", None)).is_err());
        service.delete(memory.id).unwrap();
        assert!(known(&service).is_empty());
    }
}
