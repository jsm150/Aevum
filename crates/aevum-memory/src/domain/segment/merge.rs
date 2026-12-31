//! 여러 구간의 원문과 주장을 모아 하나의 새 구간을 생성한다.

use std::collections::{HashMap, HashSet};

use super::{
    ClaimId, Segment, SegmentClaim, SegmentClaimRole, SegmentError, SegmentId,
    SegmentReplacementError,
};

/// 병합으로 생성할 구간의 식별자, 목표와 주장별 역할 지정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSpec {
    pub id: SegmentId,
    pub goal: String,
    /// 기존 역할보다 우선한다. 같은 주장의 역할이 구간마다 다르면 반드시 지정한다.
    pub role_overrides: HashMap<ClaimId, SegmentClaimRole>,
}

impl Segment {
    /// 둘 이상의 기존 구간을 변경하지 않고 하나의 새 구간을 생성한다.
    /// 입력 구간을 순서대로 읽어 원문과 주장을 각각 처음 등장한 위치에 한 번만 둔다.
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

        let mut seen_sources = HashSet::new();
        let mut sources = Vec::new();
        for &id in segments.iter().flat_map(Self::sources) {
            if seen_sources.insert(id) {
                sources.push(id);
            }
        }

        let mut roles = HashMap::new();
        let mut claims = Vec::new();
        for claim in segments.iter().flat_map(Self::claims) {
            let id = claim.claim_id;
            let role = spec.role_overrides.get(&id).copied().unwrap_or(claim.role);
            match roles.insert(id, role) {
                None => claims.push(SegmentClaim::new(id, role)),
                Some(previous) if previous != role => {
                    return Err(SegmentReplacementError::ConflictingClaimRole(id).into());
                }
                Some(_) => {}
            }
        }
        for &id in spec.role_overrides.keys() {
            if !roles.contains_key(&id) {
                return Err(SegmentReplacementError::UnexpectedClaim(id).into());
            }
        }

        Ok(Self::from_validated_parts(
            spec.id, spec.goal, sources, claims,
        ))
    }
}
