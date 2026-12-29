//! 에이전트가 기억을 저장하고 조회하는 데 필요한 API와 타입을 공개한다.

mod application;
mod domain;
mod infra;

pub use domain::id::{SourceId, SpanId};
pub use domain::source::{Source, SourceMetadata, Speaker};
pub use domain::span::{InvalidSpanRange, Span, SpanError, SpanKind};
