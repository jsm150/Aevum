//! 근거 구절을 원문 식별자와 UTF-8 바이트 범위로 표현한다.

use std::ops::Range;

use thiserror::Error;

use super::source::{Source, SourceId};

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

/// 원문에서 구절이 쓰인 형식.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpanKind {
    Text,
    Quote,
    Code,
}

/// 시작과 끝이 같거나 시작이 끝보다 뒤에 있는 구절의 범위.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("근거 구절의 시작 위치({start_byte})는 끝 위치({end_byte})보다 앞서야 합니다.")]
pub struct InvalidSpanRange {
    pub start_byte: usize,
    pub end_byte: usize,
}

/// 근거 구절을 원문에서 읽을 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SpanError {
    #[error("근거 구절이 참조하는 원문과 전달된 원문의 식별자가 다릅니다.")]
    SourceMismatch,
    #[error("근거 구절의 바이트 범위가 원문 길이를 초과합니다.")]
    OutOfBounds,
    #[error("근거 구절의 시작 또는 끝 위치가 UTF-8 문자 경계에 있지 않습니다.")]
    InvalidCharBoundary,
}

/// 원문 안에서 하나의 연속된 구절을 가리키는 참조.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    id: SpanId,
    source_id: SourceId,
    start_byte: usize,
    end_byte: usize,
    kind: SpanKind,
}

impl Span {
    /// 시작 바이트를 포함하고 끝 바이트를 제외하는 범위로 구절을 만든다.
    /// 원문 길이와 UTF-8 문자 경계는 원문을 대조할 때 확인한다.
    pub fn new(
        id: SpanId,
        source_id: SourceId,
        start_byte: usize,
        end_byte: usize,
        kind: SpanKind,
    ) -> Result<Self, InvalidSpanRange> {
        if start_byte >= end_byte {
            return Err(InvalidSpanRange {
                start_byte,
                end_byte,
            });
        }

        Ok(Self {
            id,
            source_id,
            start_byte,
            end_byte,
            kind,
        })
    }

    pub fn id(&self) -> SpanId {
        self.id
    }

    pub fn source_id(&self) -> SourceId {
        self.source_id
    }

    pub fn byte_range(&self) -> Range<usize> {
        self.start_byte..self.end_byte
    }

    /// 원문 식별자, 바이트 범위, UTF-8 문자 경계를 차례로 확인하고 구절을 빌려 반환한다.
    pub fn text<'a>(&self, source: &'a Source) -> Result<&'a str, SpanError> {
        if self.source_id != source.id() {
            return Err(SpanError::SourceMismatch);
        }

        let body = source.body();
        if self.end_byte > body.len() {
            return Err(SpanError::OutOfBounds);
        }

        body.get(self.byte_range())
            .ok_or(SpanError::InvalidCharBoundary)
    }

    pub fn kind(&self) -> SpanKind {
        self.kind
    }
}
