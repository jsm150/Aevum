//! 기억 모델별로 검색 범위와 시간 조건을 판정한다.

use std::{ops::Range, time::SystemTime};

use crate::domain::{
    claim::{Claim, ClaimAct},
    segment::{Segment, SegmentState},
    source::{Source, SourceId, Speaker},
};

/// 현재 발화의 검색에 공통으로 적용할 조건. 지정한 조건은 모두 충족해야 한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchFilter {
    /// 처리 중인 발화는 검색 결과와 연결 범위의 판정에서 제외한다.
    pub current_source_id: SourceId,
    pub thread_id: Option<String>,
    pub speaker: Option<Speaker>,
    /// 발화 시각의 검색 구간. 시작을 포함하고 끝을 제외한다.
    pub said_at: Option<Range<SystemTime>>,
    /// 주장에 적용할 발화 유형. 비어 있으면 모든 유형을 허용한다.
    pub claim_acts: Vec<ClaimAct>,
    /// 주장의 적용 여부를 확인할 시각.
    pub at: Option<SystemTime>,
    /// 이 시각까지 발화된 원문과 기록된 주장을 대상으로 한다.
    pub known_at: Option<SystemTime>,
    /// 구간의 완료 여부를 명시한 경우에만 제한한다.
    pub segment_state: Option<SegmentState>,
}

impl SearchFilter {
    /// 별도 조건이 없으면 현재 발화만 제외한다.
    pub fn new(current_source_id: SourceId) -> Self {
        Self {
            current_source_id,
            thread_id: None,
            speaker: None,
            said_at: None,
            claim_acts: Vec::new(),
            at: None,
            known_at: None,
            segment_state: None,
        }
    }

    pub fn matches_source(&self, source: &Source) -> bool {
        source.id() != self.current_source_id && self.matches_scope(source, self.speaker)
    }

    /// 화자는 주장 자체에서 확인한다. 적용 기간이 불명확한 주장은 검증할 후보로 남긴다.
    pub fn matches_claim<'a>(
        &self,
        claim: &Claim,
        source: impl Fn(SourceId) -> Option<&'a Source>,
    ) -> bool {
        self.matches_claim_fields(claim)
            && claim
                .evidence()
                .iter()
                .any(|link| self.matches_link(link.source_id(), None, &source))
    }

    // 주장 자체에서 판정 가능한 조건을 먼저 적용해 불필요한 근거 조회를 피한다.
    pub(super) fn matches_claim_fields(&self, claim: &Claim) -> bool {
        self.speaker
            .is_none_or(|speaker| speaker == claim.speaker())
            && (self.claim_acts.is_empty() || self.claim_acts.contains(&claim.act()))
            && self.known_at.is_none_or(|time| claim.was_recorded_by(time))
            && self
                .at
                .is_none_or(|at| claim.validity().is_none_or(|period| period.contains(at)))
    }

    /// 화자와 발화 범위는 구간에 직접 소속된 같은 원문 한 건에서 모두 일치해야 한다.
    pub fn matches_segment<'a>(
        &self,
        segment: &Segment,
        source: impl Fn(SourceId) -> Option<&'a Source>,
    ) -> bool {
        self.matches_segment_state(segment)
            && segment
                .sources()
                .iter()
                .any(|&id| self.matches_link(id, self.speaker, &source))
    }

    pub(super) fn matches_segment_state(&self, segment: &Segment) -> bool {
        self.segment_state
            .is_none_or(|state| segment.state() == state)
    }

    // 주장은 자체 화자를 쓰고 구간은 소속 원문의 화자를 확인한다.
    pub(super) fn needs_source_metadata(&self, speaker: Option<Speaker>) -> bool {
        speaker.is_some()
            || self.thread_id.is_some()
            || self.said_at.is_some()
            || self.known_at.is_some()
    }

    fn matches_link<'a>(
        &self,
        id: SourceId,
        speaker: Option<Speaker>,
        source: &impl Fn(SourceId) -> Option<&'a Source>,
    ) -> bool {
        if id == self.current_source_id {
            return false;
        }
        // 원문의 속성을 검사할 필요가 없으면 연결된 ID만 확인한다.
        if !self.needs_source_metadata(speaker) {
            return true;
        }
        source(id)
            .is_some_and(|original| original.id() == id && self.matches_scope(original, speaker))
    }

    pub(super) fn matches_scope(&self, source: &Source, speaker: Option<Speaker>) -> bool {
        let metadata = source.metadata();
        speaker.is_none_or(|required| source.speaker() == required)
            && self
                .thread_id
                .as_ref()
                .is_none_or(|thread| thread == &metadata.thread_id)
            && self
                .said_at
                .as_ref()
                .is_none_or(|range| range.contains(&metadata.said_at))
            && self.known_at.is_none_or(|time| metadata.said_at <= time)
    }
}
