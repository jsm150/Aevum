//! 한 발화의 원문과 발화자, 대화 맥락을 보존한다.

use std::time::SystemTime;

/// 하나의 불변 원문을 가리키는 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceId(u64);

impl SourceId {
    /// 원문 식별자를 생성한다.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<SourceId> for u64 {
    fn from(id: SourceId) -> Self {
        id.0
    }
}

/// 원문을 작성하거나 생성한 주체.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Speaker {
    User,
    Assistant,
    Tool,
    /// 첨부 문서나 검색 결과 등 외부 자료의 작성 주체.
    External,
}

/// 원문의 발화 시각과 대화 안에서의 위치.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMetadata {
    /// 비서가 관리하는 대화 스레드의 식별자.
    pub thread_id: String,
    /// 스레드 안에서의 발화 순서.
    pub seq: u64,
    /// 발화가 실제로 이루어진 시각.
    pub said_at: SystemTime,
    /// 직접 답글을 단 원문의 식별자.
    pub reply_to: Option<SourceId>,
}

/// 하나의 발화를 담는 불변 원문. 정정 발화는 새 식별자로 기록한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    id: SourceId,
    speaker: Speaker,
    body: String,
    metadata: SourceMetadata,
}

impl Source {
    /// 근거 구절의 바이트 위치를 보존하기 위해 본문을 가공하지 않는다.
    pub fn new(
        id: SourceId,
        speaker: Speaker,
        body: impl Into<String>,
        metadata: SourceMetadata,
    ) -> Self {
        Self {
            id,
            speaker,
            body: body.into(),
            metadata,
        }
    }

    pub fn id(&self) -> SourceId {
        self.id
    }

    pub fn speaker(&self) -> Speaker {
        self.speaker
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn metadata(&self) -> &SourceMetadata {
        &self.metadata
    }
}
