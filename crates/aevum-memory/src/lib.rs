//! 에이전트가 기억을 저장하고 조회하는 데 필요한 API와 타입을 공개한다.

mod application;
mod domain;
mod infra;

pub use application::context::ConversationContext;
pub use application::embedding::{Embedding, EmbeddingError};
pub use application::ingestion::{Ingestion, IngestionError, Receipt};
pub use application::ports::{
    ClaimReadError, ClaimReader, ConversationReader, Embedder, KeywordSearch, KeywordSearchError,
    SegmentReadError, SegmentReader, SourceReadError, SourceReader, SourceStore, SourceWrite,
    VectorSearch, VectorSearchError,
};
pub use application::processing::{ProcessingJob, ProcessingStage};
pub use application::retrieval::{
    DirectSearchError, ReverseSearchError, ReverseSearchHit, SearchFilter, SearchHit, rank_claims,
    rank_segments, rank_sources, search_claims_by_id, search_claims_by_sources,
    search_segments_by_claims, search_segments_by_id, search_segments_by_sources,
    search_sources_by_id,
};
pub use domain::claim::{
    Claim, ClaimAct, ClaimError, ClaimId, ClaimSource, ClaimSourceRole, InvalidValidityRange,
    Validity,
};
pub use domain::segment::{
    MergeSpec, Segment, SegmentClaim, SegmentClaimRole, SegmentContentError, SegmentError,
    SegmentId, SegmentReplacementError, SegmentState, SegmentStateError, SplitPart,
};
pub use domain::source::{Source, SourceId, SourceMetadata, Speaker};
