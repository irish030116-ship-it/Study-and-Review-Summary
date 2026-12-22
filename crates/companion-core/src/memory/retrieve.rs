//! 관련 기억 찾기.
//!
//! 기억을 전부 프롬프트에 넣으면 비용이 늘고 엉뚱한 이야기를 꺼내게 된다. 지금 하는 말과
//! 관련 있는 것만 골라서 넣는다. 나중에 임베딩 검색으로 바꾸려면 [`MemoryRetriever`]를 구현한다.

use std::collections::HashSet;

use async_trait::async_trait;
use chrono::NaiveDateTime;

use super::when::{When, find_when};
use crate::korean::{Token, similarity, tokens};
use crate::storage::{Memory, MemoryKind};

/// 한 번에 프롬프트에 넣는 기억의 최대 개수
const MAX_RELATED: usize = 5;
/// 말과 관련이 없어도 알고 있어야 하는 기억(이름, 다가온 약속)의 최대 개수
const MAX_PINNED: usize = 3;
/// 약속을 며칠 전부터 챙길지
const UPCOMING_DAYS: i64 = 3;
const MIN_SCORE: f32 = 0.45;

#[async_trait]
pub trait MemoryRetriever: Send + Sync {
    /// `said`와 관련 있는 기억을 중요한 순서로 돌려준다.
    async fn retrieve(&self, said: &str, now: NaiveDateTime, memories: &[Memory]) -> Vec<Memory>;
}

/// 단어가 얼마나 겹치는지와 주제로 찾는다. 모델이나 서버 없이 바로 동작한다.
pub struct LexicalRetriever;

#[async_trait]
impl MemoryRetriever for LexicalRetriever {
    async fn retrieve(&self, said: &str, now: NaiveDateTime, memories: &[Memory]) -> Vec<Memory> {
        search(said, now, memories)
    }
}

/// 말에 자주 나오지만 내용을 가리키지 않는 단어
const STOPWORDS: &[&str] = &[
    "나",
    "너",
    "저",
    "내",
    "제",
    "네",
    "난",
    "넌",
    "전",
    "우리",
    "그",
    "이",
    "저기",
    "거",
    "것",
    "게",
    "건",
    "수",
    "좀",
    "더",
    "잘",
    "안",
    "못",
    "또",
    "다",
    "왜",
    "뭐",
    "뭘",
    "무슨",
    "어떤",
    "어떻게",
    "언제",
    "어디",
    "누구",
    "오늘",
    "지금",
    "요즘",
    "아까",
    "이번",
    "다음",
    "진짜",
    "정말",
    "너무",
    "그냥",
    "같이",
    "아",
    "음",
    "응",
    "네",
    "있어",
    "있다",
    "없어",
    "없다",
    "해",
    "했어",
    "하고",
    "할까",
    "하면",
    "싶어",
    "같아",
    "그래",
    "그럼",
    "근데",
];

/// 단어는 달라도 같은 이야기로 볼 수 있는 주제. 앞부분이 같으면 그 주제로 본다.
const TOPICS: &[&[&str]] = &[
    // 음식
    &[
        "먹",
        "배고",
        "밥",
        "점심",
        "저녁",
        "아침",
        "야식",
        "간식",
        "메뉴",
        "요리",
        "맛",
        "식당",
        "음식",
        "커피",
        "카페",
        "차",
        "술",
        "맥주",
        "디저트",
        "빵",
        "라면",
        "치킨",
        "피자",
        "고기",
        "과일",
        "알레르기",
        "매운",
        "매워",
        "마시",
        "마실",
    ],
    // 음악
    &[
        "노래",
        "음악",
        "가수",
        "앨범",
        "콘서트",
        "플레이리스트",
        "듣",
        "들을",
        "밴드",
        "아이돌",
    ],
    // 영상과 책
    &[
        "영화",
        "드라마",
        "예능",
        "애니",
        "넷플릭스",
        "유튜브",
        "볼까",
        "책",
        "소설",
        "만화",
        "웹툰",
        "읽",
    ],
    // 게임
    &["게임", "롤", "플레이", "스팀", "콘솔", "랭크"],
    // 운동과 야외
    &[
        "운동",
        "헬스",
        "등산",
        "산책",
        "달리기",
        "러닝",
        "수영",
        "축구",
        "야구",
        "농구",
        "요가",
        "자전거",
    ],
    // 동물
    &["고양이", "강아지", "반려", "산책", "냥", "멍"],
    // 일과 공부
    &[
        "회사",
        "직장",
        "업무",
        "일하",
        "야근",
        "퇴근",
        "출근",
        "프로젝트",
        "회의",
        "직업",
        "공부",
        "시험",
        "과제",
        "학교",
        "수업",
        "전공",
        "이직",
        "퇴사",
        "그만두",
    ],
    // 여행
    &["여행", "비행기", "호텔", "숙소", "관광"],
    // 사는 곳
    &["사는", "살아", "살고", "산다", "집", "동네", "이사"],
    // 휴식과 취미
    &["취미", "쉬", "주말", "심심", "놀"],
    // 선물과 기념일
    &["생일", "생신", "선물", "기념일"],
];

/// 저장된 일정을 묻는 말
const SCHEDULE_CUES: &[&str] = &["일정", "약속", "스케줄", "계획", "예정", "예약"];
/// 기억하는지 묻는 말
const RECALL_CUES: &[&str] = &[
    "기억",
    "나에 대해",
    "나 대해",
    "내가 말",
    "내가 뭐",
    "내가 뭘",
    "내가 좋아",
    "알고 있",
];

pub fn search(said: &str, now: NaiveDateTime, memories: &[Memory]) -> Vec<Memory> {
    let query = Query::new(said, now);
    let documents: Vec<Vec<Token>> = memories
        .iter()
        .map(|memory| content_words(&memory.content))
        .collect();

    let mut scored: Vec<(f32, &Memory)> = memories
        .iter()
        .zip(&documents)
        .filter(|(memory, _)| !is_old_appointment(memory, now))
        .filter_map(|(memory, words)| {
            let relevance = query.relevance(memory, words, &documents);
            (relevance >= MIN_SCORE).then_some((relevance + 0.2 * memory.importance, memory))
        })
        .collect();
    // 점수가 같으면 입력 순서(최근에 바뀐 순서)를 지킨다.
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut result: Vec<Memory> = memories
        .iter()
        .filter(|memory| is_pinned(memory, now))
        .take(MAX_PINNED)
        .cloned()
        .collect();
    for (_, memory) in scored.into_iter().take(MAX_RELATED) {
        if !result.iter().any(|chosen| chosen.id == memory.id) {
            result.push(memory.clone());
        }
    }
    result
}

struct Query {
    words: Vec<Token>,
    topics: HashSet<usize>,
    when: Option<When>,
    asks_schedule: bool,
    asks_recall: bool,
    asks_liking: bool,
}

impl Query {
    fn new(said: &str, now: NaiveDateTime) -> Self {
        let words = content_words(said);
        Self {
            topics: topics(&words),
            words,
            when: find_when(said, now),
            asks_schedule: SCHEDULE_CUES.iter().any(|cue| said.contains(cue)),
            asks_recall: RECALL_CUES.iter().any(|cue| said.contains(cue)),
            asks_liking: ["좋아", "싫어", "취향"].iter().any(|word| said.contains(word))
                && ["뭐", "뭘", "무슨", "어떤", "취향"]
                    .iter()
                    .any(|word| said.contains(word)),
        }
    }

    fn relevance(&self, memory: &Memory, words: &[Token], corpus: &[Vec<Token>]) -> f32 {
        // 가장 잘 맞는 단어 하나가 중요하다. 흔한 단어보다 드문 단어가 맞았을 때 점수를 더 준다.
        let lexical = self
            .words
            .iter()
            .flat_map(|asked| {
                words
                    .iter()
                    .map(move |known| match_words(asked, known) * rarity(known, corpus))
            })
            .fold(0.0_f32, f32::max);
        let topical = if topics(words).is_disjoint(&self.topics) {
            0.0
        } else {
            0.55
        };
        let appointment = memory.kind == MemoryKind::Appointment;
        let scheduled = match (appointment, self.when, due(memory)) {
            (true, Some(asked), Some(due)) if asked.date == due.date => 0.9,
            (true, _, _) if self.asks_schedule => 0.6,
            _ => 0.0,
        };
        let recalled = match memory.kind {
            MemoryKind::Preference if self.asks_liking => 0.7,
            _ if self.asks_recall => 0.5,
            _ => 0.0,
        };
        lexical.max(topical).max(scheduled).max(recalled)
    }
}

fn content_words(text: &str) -> Vec<Token> {
    tokens(text)
        .into_iter()
        .filter(|token| {
            !STOPWORDS.contains(&token.text.as_str())
                && !STOPWORDS.contains(&token.stem.as_str())
                // 취향 문장마다 들어가는 서술어는 내용을 구별해 주지 않는다.
                && !["좋아", "싫어", "못", "먹는다", "있다", "한다"].iter().any(|common| token.text.starts_with(common))
        })
        .collect()
}

fn match_words(asked: &Token, known: &Token) -> f32 {
    if asked.is_same_word(known) {
        return 1.0;
    }
    let (short, long) = if asked.stem.chars().count() <= known.stem.chars().count() {
        (&asked.stem, &known.stem)
    } else {
        (&known.stem, &asked.stem)
    };
    if short.chars().count() >= 2 && long.contains(short.as_str()) {
        return 0.8;
    }
    // 활용형("키우는"/"키운다")처럼 일부만 겹치는 경우
    similarity(&asked.stem, &known.stem) * 0.8
}

fn rarity(word: &Token, corpus: &[Vec<Token>]) -> f32 {
    let containing = corpus
        .iter()
        .filter(|words| words.iter().any(|other| other.is_same_word(word)))
        .count();
    if containing * 2 > corpus.len() && corpus.len() >= 4 {
        0.6
    } else {
        1.0
    }
}

fn topics(words: &[Token]) -> HashSet<usize> {
    TOPICS
        .iter()
        .enumerate()
        .filter(|(_, cues)| {
            words
                .iter()
                .any(|word| cues.iter().any(|cue| word.text.starts_with(cue)))
        })
        .map(|(index, _)| index)
        .collect()
}

fn due(memory: &Memory) -> Option<When> {
    memory.due_at.as_deref().and_then(When::from_storage)
}

/// 이름과 호칭, 곧 다가오거나 막 지난 약속은 말하지 않아도 알고 있어야 자연스럽다.
fn is_pinned(memory: &Memory, now: NaiveDateTime) -> bool {
    match memory.kind {
        MemoryKind::Profile => ["이름:", "호칭:"]
            .iter()
            .any(|label| memory.content.starts_with(label)),
        MemoryKind::Appointment => {
            due(memory).is_some_and(|due| (-1..=UPCOMING_DAYS).contains(&due.days_from(now.date())))
        }
        MemoryKind::Preference | MemoryKind::Fact => false,
    }
}

fn is_old_appointment(memory: &Memory, now: NaiveDateTime) -> bool {
    memory.kind == MemoryKind::Appointment && due(memory).is_some_and(|due| due.days_from(now.date()) < -1)
}

/// 프롬프트에 넣는 한 줄. `(약속) 치과 예약 - 내일(12월 23일 수요일) 오후 3시`
pub fn describe(memory: &Memory, now: NaiveDateTime) -> String {
    let label = match memory.kind {
        MemoryKind::Profile => "정보",
        MemoryKind::Preference => "취향",
        MemoryKind::Appointment => "약속",
        MemoryKind::Fact => "사실",
    };
    match due(memory) {
        Some(due) if due.days_from(now.date()) < 0 => {
            format!("(지난 {label}) {} - {}", memory.content, due.describe(now.date()))
        }
        Some(due) => format!("({label}) {} - {}", memory.content, due.describe(now.date())),
        None => format!("({label}) {}", memory.content),
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::storage::MemorySource;

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(14, 0, 0)
            .unwrap()
    }

    fn memory(id: i64, kind: MemoryKind, content: &str, due_at: Option<&str>) -> Memory {
        Memory {
            id,
            kind,
            content: content.into(),
            importance: 0.6,
            due_at: due_at.map(str::to_owned),
            source: MemorySource::Auto,
            created_at: id,
            updated_at: id,
        }
    }

    fn library() -> Vec<Memory> {
        use MemoryKind::{Appointment, Fact, Preference, Profile};
        vec![
            memory(1, Preference, "매운 음식을 못 먹는다", None),
            memory(2, Preference, "재즈를 좋아한다", None),
            memory(3, Preference, "취미: 등산", None),
            memory(4, Profile, "사는 곳: 서울", None),
            memory(5, Fact, "고양이 이름은 나비다", None),
            memory(6, Appointment, "면접", Some("2027-01-15T10:00")),
            memory(7, Appointment, "치과 예약", Some("2026-11-01")),
            memory(8, Preference, "커피를 좋아한다", None),
        ]
    }

    fn found(said: &str) -> Vec<i64> {
        search(said, now(), &library())
            .into_iter()
            .map(|memory| memory.id)
            .collect()
    }

    #[test]
    fn finds_by_word_and_topic() {
        assert_eq!(found("저녁에 뭐 먹을까?")[0], 1);
        assert_eq!(found("재즈 틀어 줘"), [2]);
        assert_eq!(found("노래 추천해 줘"), Vec::<i64>::new());
        assert!(found("고양이가 자꾸 울어").contains(&5));
        assert!(found("이번 주말에 뭐 하지").contains(&3));
        assert!(found("커피 한 잔 하고 싶다").contains(&8));
    }

    #[test]
    fn unrelated_talk_brings_nothing() {
        for said in ["안녕!", "오늘 날씨 어때?", "코드가 자꾸 에러가 나", "고마워"] {
            assert_eq!(found(said), Vec::<i64>::new(), "{said}");
        }
    }

    #[test]
    fn schedule_questions_bring_future_appointments_only() {
        assert_eq!(found("내 일정 알려 줘"), [6]);
        assert_eq!(found("1월 15일에 뭐 있었지?"), [6]);
    }

    #[test]
    fn recall_questions_bring_the_most_important() {
        let mut memories = library();
        memories[4].importance = 1.0;
        let result = search("나에 대해 뭐 알고 있어?", now(), &memories);
        assert_eq!(result.len(), MAX_RELATED);
        assert_eq!(result[0].id, 5);
    }

    #[test]
    fn questions_about_taste_bring_preferences() {
        let mut result = found("내가 뭐 좋아하는지 알아?");
        result.truncate(4);
        result.sort_unstable();
        assert_eq!(result, [1, 2, 3, 8]);
    }

    #[test]
    fn name_and_upcoming_appointments_are_always_known() {
        let mut memories = library();
        memories.push(memory(20, MemoryKind::Profile, "이름: 지훈", None));
        memories.push(memory(
            21,
            MemoryKind::Appointment,
            "치과 예약",
            Some("2026-12-23T15:00"),
        ));
        let ids: Vec<i64> = search("안녕!", now(), &memories).iter().map(|m| m.id).collect();
        assert_eq!(ids, [20, 21]);
    }

    #[test]
    fn describes_for_the_prompt() {
        let tomorrow = memory(1, MemoryKind::Appointment, "치과 예약", Some("2026-12-23T15:00"));
        assert_eq!(
            describe(&tomorrow, now()),
            "(약속) 치과 예약 - 내일(12월 23일 수요일) 오후 3시"
        );
        let yesterday = memory(1, MemoryKind::Appointment, "면접", Some("2026-12-21"));
        assert_eq!(
            describe(&yesterday, now()),
            "(지난 약속) 면접 - 어제(12월 21일 월요일)"
        );
        let liking = memory(1, MemoryKind::Preference, "커피를 좋아한다", None);
        assert_eq!(describe(&liking, now()), "(취향) 커피를 좋아한다");
    }
}
