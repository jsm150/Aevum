//! 에이전트가 기억을 저장하고 조회하는 데 필요한 API와 타입을 공개한다.

mod application;
mod domain;
mod infra;

pub use application::context::ConversationContext;
pub use application::ingestion::{Ingestion, IngestionError, Receipt};
pub use application::ports::{
    ConversationReader, SourceReadError, SourceReader, SourceStore, SourceWrite,
};
pub use application::processing::{ProcessingJob, ProcessingStage};
pub use domain::claim::{
    Claim, ClaimAct, ClaimError, ClaimId, ClaimSpan, ClaimSpanRole, InvalidValidityRange, Validity,
};
pub use domain::entity::{Entity, EntityError, EntityId, EntityMention};
pub use domain::relation::{
    SegmentRelation, SegmentRelationError, SegmentRelationEvidence, SegmentRelationKind,
    SegmentRelationReconnectError,
};
pub use domain::segment::{
    MergeSpec, Segment, SegmentContentError, SegmentError, SegmentId, SegmentReplacementError,
    SegmentSpan, SegmentSpanRole, SegmentState, SegmentStateError, SplitPart,
};
pub use domain::source::{Source, SourceId, SourceMetadata, Speaker};
pub use domain::span::{InvalidSpanRange, Span, SpanError, SpanId, SpanKind};
