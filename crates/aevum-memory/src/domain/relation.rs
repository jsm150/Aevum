//! 대화 구간 사이의 방향이 있는 관계와 이를 뒷받침하는 원문 구절 쌍을 관리한다.

mod reconnect;

use thiserror::Error;

use super::{segment::SegmentId, span::SpanId};
pub use reconnect::SegmentRelationReconnectError;

/// 출발 구간이 대상 구간과 맺는 관계의 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentRelationKind {
    /// 이전 구간에서 다루던 논의를 새 구간에서 이어간다.
    Continues,
    /// 다른 구간에서 다룬 내용을 참조한다.
    References,
}

/// 출발 구간의 구절과 그에 대응하는 도착 구간의 구절.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegmentRelationEvidence {
    from_span_id: SpanId,
    to_span_id: SpanId,
}

impl SegmentRelationEvidence {
    pub const fn new(from_span_id: SpanId, to_span_id: SpanId) -> Self {
        Self {
            from_span_id,
            to_span_id,
        }
    }

    pub fn from_span_id(&self) -> SpanId {
        self.from_span_id
    }

    pub fn to_span_id(&self) -> SpanId {
        self.to_span_id
    }
}

/// 서로 다른 두 구간 사이의 관계와 이를 뒷받침하는 하나 이상의 구절 쌍.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentRelation {
    from: SegmentId,
    to: SegmentId,
    kind: SegmentRelationKind,
    evidence: Vec<SegmentRelationEvidence>,
}

impl SegmentRelation {
    /// 논의를 이어가거나 참조하는 구간에서 대상 구간으로 향하는 관계를 첫 근거와 함께 만든다.
    pub fn new(
        from: SegmentId,
        to: SegmentId,
        kind: SegmentRelationKind,
        first_evidence: SegmentRelationEvidence,
    ) -> Result<Self, SegmentRelationError> {
        if from == to {
            return Err(SegmentRelationError::SelfReference(from));
        }

        Ok(Self {
            from,
            to,
            kind,
            evidence: vec![first_evidence],
        })
    }

    /// 근거 구절이 달라도 출발점, 도착점, 종류가 같으면 같은 관계로 식별한다.
    pub fn key(&self) -> (SegmentId, SegmentId, SegmentRelationKind) {
        (self.from, self.to, self.kind)
    }

    pub fn from(&self) -> SegmentId {
        self.from
    }

    pub fn to(&self) -> SegmentId {
        self.to
    }

    pub fn kind(&self) -> SegmentRelationKind {
        self.kind
    }

    /// 관계를 뒷받침하는 구절 쌍을 추가한 순서대로 반환한다.
    pub fn evidence(&self) -> &[SegmentRelationEvidence] {
        &self.evidence
    }

    /// 한쪽 구절이 같아도 대응하는 구절이 다르면 별도의 근거로 추가한다.
    pub fn add_evidence(
        &mut self,
        evidence: SegmentRelationEvidence,
    ) -> Result<(), SegmentRelationError> {
        if self.evidence.contains(&evidence) {
            return Err(SegmentRelationError::DuplicateEvidence(evidence));
        }
        self.evidence.push(evidence);
        Ok(())
    }

    /// 지정한 구절 쌍을 제거하면 참을, 해당 쌍이 없으면 거짓을 반환한다.
    /// 마지막 근거까지 없애려면 관계 자체를 삭제해야 한다.
    pub fn remove_evidence(
        &mut self,
        evidence: SegmentRelationEvidence,
    ) -> Result<bool, SegmentRelationError> {
        let Some(index) = self.evidence.iter().position(|&pair| pair == evidence) else {
            return Ok(false);
        };
        if self.evidence.len() == 1 {
            return Err(SegmentRelationError::LastEvidence(evidence));
        }
        self.evidence.remove(index);
        Ok(true)
    }
}

/// 구간 사이의 관계를 생성하거나 근거를 변경할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentRelationError {
    #[error("대화 구간 {0:?}은 자기 자신과 관계를 맺을 수 없습니다.")]
    SelfReference(SegmentId),
    #[error("구절 쌍 {0:?}은 이미 이 관계의 근거로 연결되어 있습니다.")]
    DuplicateEvidence(SegmentRelationEvidence),
    #[error("마지막 근거 구절 쌍 {0:?}을 제거하려면 관계를 함께 삭제해야 합니다.")]
    LastEvidence(SegmentRelationEvidence),
}
