//! 원문, 근거 구절, 대화 구간의 식별자를 정의한다.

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

/// 원문에 속한 근거 구절의 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanId(u64);

impl SpanId {
    /// 근거 구절 식별자를 생성한다.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<SpanId> for u64 {
    fn from(id: SpanId) -> Self {
        id.0
    }
}

/// 하나의 목표를 중심으로 묶은 대화 구간의 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegmentId(u64);

impl SegmentId {
    /// 대화 구간 식별자를 생성한다.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<SegmentId> for u64 {
    fn from(id: SegmentId) -> Self {
        id.0
    }
}
