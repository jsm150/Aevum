//! 한 구간의 근거 구절을 목표별로 나누어 새 구간들을 생성한다.

use std::collections::HashSet;

use super::{
    Segment, SegmentContentError, SegmentError, SegmentId, SegmentReplacementError, SegmentSpan,
};

/// 분할로 생성할 구간 하나의 식별자, 목표와 순서가 정해진 근거 구절.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPart {
    pub id: SegmentId,
    pub goal: String,
    pub spans: Vec<SegmentSpan>,
}

impl Segment {
    /// 기존 구간을 유지하면서 입력한 순서대로 둘 이상의 새 구간을 생성한다.
    /// 기존 구절을 빠짐없이 배정해야 하며 여러 구간이 같은 구절을 다른 역할로 공유할 수 있다.
    pub fn split(&self, parts: Vec<SplitPart>) -> Result<Vec<Self>, SegmentError> {
        if parts.len() < 2 {
            return Err(SegmentReplacementError::TooFewSuccessors.into());
        }

        let mut ids = HashSet::from([self.id]);
        let original: HashSet<_> = self.spans.iter().map(SegmentSpan::span_id).collect();
        let mut assigned = HashSet::new();
        for part in &parts {
            if !ids.insert(part.id) {
                return Err(SegmentReplacementError::DuplicateSegment(part.id).into());
            }
            Self::validate_goal(&part.goal)?;
            if part.spans.is_empty() {
                return Err(SegmentReplacementError::EmptyPart(part.id).into());
            }

            let mut seen = HashSet::new();
            for span in &part.spans {
                if !original.contains(&span.span_id) {
                    return Err(SegmentReplacementError::UnexpectedSpan(span.span_id).into());
                }
                if !seen.insert(span.span_id) {
                    return Err(SegmentContentError::DuplicateSpan(span.span_id).into());
                }
                assigned.insert(span.span_id);
            }
        }

        for span in &self.spans {
            if !assigned.contains(&span.span_id) {
                return Err(SegmentReplacementError::MissingSpan(span.span_id).into());
            }
        }

        Ok(parts
            .into_iter()
            .map(|part| Self::from_validated_parts(part.id, part.goal, part.spans))
            .collect())
    }
}
