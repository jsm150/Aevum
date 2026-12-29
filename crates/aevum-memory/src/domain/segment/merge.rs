//! 여러 구간의 근거 구절을 모아 하나의 새 구간을 생성한다.

use std::collections::{HashMap, HashSet};

use super::{
    Segment, SegmentError, SegmentId, SegmentReplacementError, SegmentSpan, SegmentSpanRole, SpanId,
};

/// 병합으로 생성할 구간의 식별자, 목표와 구절별 역할 지정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSpec {
    pub id: SegmentId,
    pub goal: String,
    /// 기존 역할보다 우선한다. 같은 구절의 역할이 구간마다 다르면 반드시 지정한다.
    pub role_overrides: HashMap<SpanId, SegmentSpanRole>,
}

impl Segment {
    /// 둘 이상의 기존 구간을 변경하지 않고 하나의 새 구간을 생성한다.
    /// 입력 구간과 각 구간의 구절을 순서대로 읽어 같은 구절은 처음 등장한 위치에 한 번만 둔다.
    pub fn merge(segments: &[Self], spec: MergeSpec) -> Result<Self, SegmentError> {
        if segments.len() < 2 {
            return Err(SegmentReplacementError::TooFewPredecessors.into());
        }
        let mut ids = HashSet::from([spec.id]);
        for segment in segments {
            if !ids.insert(segment.id) {
                return Err(SegmentReplacementError::DuplicateSegment(segment.id).into());
            }
        }
        Self::validate_goal(&spec.goal)?;

        let mut roles = HashMap::new();
        let mut spans = Vec::new();
        for span in segments.iter().flat_map(Self::spans) {
            let id = span.span_id;
            let role = spec.role_overrides.get(&id).copied().unwrap_or(span.role);
            match roles.insert(id, role) {
                None => spans.push(SegmentSpan::new(id, role)),
                Some(previous) if previous != role => {
                    return Err(SegmentReplacementError::ConflictingSpanRole(id).into());
                }
                Some(_) => {}
            }
        }
        for &id in spec.role_overrides.keys() {
            if !roles.contains_key(&id) {
                return Err(SegmentReplacementError::UnexpectedSpan(id).into());
            }
        }

        Ok(Self::from_validated_parts(spec.id, spec.goal, spans))
    }
}
