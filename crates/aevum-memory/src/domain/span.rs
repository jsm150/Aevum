//! 근거 구절을 원문 식별자와 UTF-8 바이트 범위로 표현한다.

use std::ops::Range;

use thiserror::Error;

use super::id::{SourceId, SpanId};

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

    pub fn kind(&self) -> SpanKind {
        self.kind
    }
}
