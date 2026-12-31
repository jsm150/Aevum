//! 한 구간의 원문과 주장을 목표별로 나누어 새 구간들을 생성한다.

use std::collections::HashSet;

use super::{
    Segment, SegmentClaim, SegmentContentError, SegmentError, SegmentId, SegmentReplacementError,
    SourceId,
};

/// 분할로 생성할 구간 하나의 식별자, 목표와 순서가 정해진 원문 및 주장 목록.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPart {
    pub id: SegmentId,
    pub goal: String,
    pub sources: Vec<SourceId>,
    pub claims: Vec<SegmentClaim>,
}

impl Segment {
    /// 기존 구간을 유지하면서 입력한 순서대로 둘 이상의 새 구간을 생성한다.
    /// 기존 원문과 주장을 각각 빠짐없이 배정한다. 여러 구간이 같은 원문이나 주장을
    /// 공유할 수 있으며, 공유하는 주장의 역할은 구간마다 다를 수 있다.
    pub fn split(&self, parts: Vec<SplitPart>) -> Result<Vec<Self>, SegmentError> {
        if parts.len() < 2 {
            return Err(SegmentReplacementError::TooFewSuccessors.into());
        }

        let mut ids = HashSet::from([self.id]);
        let original_sources: HashSet<_> = self.sources.iter().copied().collect();
        let original_claims: HashSet<_> = self.claims.iter().map(SegmentClaim::claim_id).collect();
        let mut assigned_sources = HashSet::new();
        let mut assigned_claims = HashSet::new();
        for part in &parts {
            if !ids.insert(part.id) {
                return Err(SegmentReplacementError::DuplicateSegment(part.id).into());
            }
            Self::validate_goal(&part.goal)?;
            if part.sources.is_empty() {
                return Err(SegmentReplacementError::EmptyPartSources(part.id).into());
            }
            if part.claims.is_empty() {
                return Err(SegmentReplacementError::EmptyPartClaims(part.id).into());
            }

            let mut seen_sources = HashSet::new();
            for &id in &part.sources {
                if !original_sources.contains(&id) {
                    return Err(SegmentReplacementError::UnexpectedSource(id).into());
                }
                if !seen_sources.insert(id) {
                    return Err(SegmentContentError::DuplicateSource(id).into());
                }
                assigned_sources.insert(id);
            }

            let mut seen_claims = HashSet::new();
            for claim in &part.claims {
                let id = claim.claim_id;
                if !original_claims.contains(&id) {
                    return Err(SegmentReplacementError::UnexpectedClaim(id).into());
                }
                if !seen_claims.insert(id) {
                    return Err(SegmentContentError::DuplicateClaim(id).into());
                }
                assigned_claims.insert(id);
            }
        }

        for &id in &self.sources {
            if !assigned_sources.contains(&id) {
                return Err(SegmentReplacementError::MissingSource(id).into());
            }
        }
        for claim in &self.claims {
            if !assigned_claims.contains(&claim.claim_id) {
                return Err(SegmentReplacementError::MissingClaim(claim.claim_id).into());
            }
        }

        Ok(parts
            .into_iter()
            .map(|part| Self::from_validated_parts(part.id, part.goal, part.sources, part.claims))
            .collect())
    }
}
