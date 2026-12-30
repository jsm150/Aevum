//! 분할·병합으로 교체하는 구간에 연결된 관계를 근거 쌍에 따라 다시 묶는다.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

use super::{SegmentId, SegmentRelation, SegmentRelationEvidence, SpanId};
use crate::domain::segment::{Segment, SegmentReplacementError, SegmentSpan};

/// 구간을 교체하면서 기존 관계의 근거를 후속 구간에 연결할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentRelationReconnectError {
    #[error(transparent)]
    Replacement(#[from] SegmentReplacementError),
    #[error("기존 구간 {segment_id:?}에 근거 구절 {span_id:?}이 없습니다.")]
    MissingOriginalSpan {
        segment_id: SegmentId,
        span_id: SpanId,
    },
    #[error("구절 {0:?}을 포함하는 후속 구간이 없습니다.")]
    MissingSuccessor(SpanId),
    #[error("구절 {0:?}을 공유하는 후속 구간 중 하나를 선택해야 합니다.")]
    AmbiguousSuccessor(SpanId),
    #[error("선택한 구간 {segment_id:?}은 구절 {span_id:?}을 포함하는 후속 구간이 아닙니다.")]
    InvalidSuccessor {
        segment_id: SegmentId,
        span_id: SpanId,
    },
}

impl SegmentRelation {
    /// [`Segment::split`] 결과를 사용해 기존 구간으로 들어오거나 나가는 관계를 다시 연결한다.
    /// 구절을 공유하는 후보가 여럿일 때만 기존 관계, 근거 쌍, 후보 ID를 `choose`에 전달한다.
    /// 후보를 선택하지 못하면 원본을 유지하고 전체 결과 대신 오류를 반환한다.
    pub fn reconnect_after_split(
        relations: &[Self],
        original: &Segment,
        parts: &[Segment],
        choose: impl FnMut(&Self, SegmentRelationEvidence, &[SegmentId]) -> Option<SegmentId>,
    ) -> Result<Vec<Self>, SegmentRelationReconnectError> {
        if parts.len() < 2 {
            return Err(SegmentReplacementError::TooFewSuccessors.into());
        }
        Self::reconnect(relations, std::slice::from_ref(original), parts, choose)
    }

    /// [`Segment::merge`] 결과로 관계를 모으고 병합한 구간끼리의 관계는 제거한다.
    /// 방향과 종류가 같은 관계에서 중복된 근거 쌍은 처음 등장한 위치에 한 번만 남긴다.
    pub fn reconnect_after_merge(
        relations: &[Self],
        originals: &[Segment],
        merged: &Segment,
    ) -> Result<Vec<Self>, SegmentRelationReconnectError> {
        if originals.len() < 2 {
            return Err(SegmentReplacementError::TooFewPredecessors.into());
        }
        Self::reconnect(
            relations,
            originals,
            std::slice::from_ref(merged),
            |_, _, _| None,
        )
    }

    fn reconnect(
        relations: &[Self],
        originals: &[Segment],
        successors: &[Segment],
        mut choose: impl FnMut(&Self, SegmentRelationEvidence, &[SegmentId]) -> Option<SegmentId>,
    ) -> Result<Vec<Self>, SegmentRelationReconnectError> {
        let spans = ReplacementSpans::new(originals, successors, relations)?;
        let mut result = Vec::<Self>::new();
        let mut positions = HashMap::new();
        let mut seen = HashSet::new();

        for relation in relations {
            for &pair in &relation.evidence {
                let mut resolve = |id, span_id| {
                    spans.resolve(id, span_id, |candidates| choose(relation, pair, candidates))
                };
                let from = resolve(relation.from, pair.from_span_id)?;
                let to = resolve(relation.to, pair.to_span_id)?;
                if from == to {
                    continue;
                }

                let kind = relation.kind;
                let index = *positions.entry((from, to, kind)).or_insert(result.len());
                if !seen.insert((index, pair)) {
                    continue;
                }
                match result.get_mut(index) {
                    Some(existing) => existing.evidence.push(pair),
                    None => result.push(Self {
                        from,
                        to,
                        kind,
                        evidence: vec![pair],
                    }),
                }
            }
        }
        Ok(result)
    }
}

/// 한 번의 교체에 참여하는 구간에서만 구절의 소속을 찾는다.
struct ReplacementSpans {
    originals: HashMap<SegmentId, HashSet<SpanId>>,
    successors: HashMap<SpanId, Vec<SegmentId>>,
}

impl ReplacementSpans {
    fn new(
        originals: &[Segment],
        successors: &[Segment],
        relations: &[SegmentRelation],
    ) -> Result<Self, SegmentReplacementError> {
        let mut previous = HashMap::new();
        for segment in originals {
            let spans = segment.spans().iter().map(SegmentSpan::span_id).collect();
            if previous.insert(segment.id(), spans).is_some() {
                return Err(SegmentReplacementError::DuplicateSegment(segment.id()));
            }
        }

        // 후속 ID가 교체하지 않는 반대쪽 구간과 겹치면 정상 관계까지 자기 참조로 사라진다.
        let mut used: HashSet<_> = previous.keys().copied().collect();
        used.extend(
            relations
                .iter()
                .flat_map(|relation| [relation.from, relation.to]),
        );
        let mut next = HashMap::<_, Vec<_>>::new();
        for segment in successors {
            if !used.insert(segment.id()) {
                return Err(SegmentReplacementError::DuplicateSegment(segment.id()));
            }
            for span in segment.spans() {
                next.entry(span.span_id()).or_default().push(segment.id());
            }
        }
        Ok(Self {
            originals: previous,
            successors: next,
        })
    }

    fn resolve(
        &self,
        segment_id: SegmentId,
        span_id: SpanId,
        choose: impl FnOnce(&[SegmentId]) -> Option<SegmentId>,
    ) -> Result<SegmentId, SegmentRelationReconnectError> {
        use SegmentRelationReconnectError::*;

        let Some(original) = self.originals.get(&segment_id) else {
            return Ok(segment_id);
        };
        if !original.contains(&span_id) {
            return Err(MissingOriginalSpan {
                segment_id,
                span_id,
            });
        }
        let candidates = self
            .successors
            .get(&span_id)
            .ok_or(MissingSuccessor(span_id))?;
        if let [only] = candidates.as_slice() {
            return Ok(*only);
        }
        let selected = choose(candidates).ok_or(AmbiguousSuccessor(span_id))?;
        if !candidates.contains(&selected) {
            return Err(InvalidSuccessor {
                segment_id: selected,
                span_id,
            });
        }
        Ok(selected)
    }
}
