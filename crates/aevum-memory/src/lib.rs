//! 에이전트가 기억을 저장하고 조회하는 데 필요한 API와 타입을 공개한다.

mod application;
mod domain;
mod infra;

pub use domain::id::{SegmentId, SourceId, SpanId};
pub use domain::segment::{
    MergeSpec, Segment, SegmentContentError, SegmentError, SegmentReplacementError, SegmentSpan,
    SegmentSpanRole, SegmentState, SegmentStateError, SplitPart,
};
pub use domain::source::{Source, SourceMetadata, Speaker};
pub use domain::span::{InvalidSpanRange, Span, SpanError, SpanKind};
