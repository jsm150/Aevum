//! 기억 검색 방식과 후보의 공통 조건, 목록별 순위 처리를 정의한다.

mod direct;
mod filter;
mod reverse;

use std::{collections::HashSet, hash::Hash, num::NonZeroUsize};

pub use direct::{
    DirectSearchError, search_claims_by_id, search_segments_by_id, search_sources_by_id,
};
pub use filter::SearchFilter;
pub use reverse::{
    ReverseSearchError, ReverseSearchHit, search_claims_by_sources, search_segments_by_claims,
    search_segments_by_sources,
};

use crate::domain::{
    claim::{Claim, ClaimId},
    segment::{Segment, SegmentId},
    source::{Source, SourceId},
};

/// 한 결과 목록의 검색 후보. 식별자 타입으로 원문, 주장, 구간을 구분한다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchHit<Id> {
    pub id: Id,
    /// 필터를 통과한 서로 다른 후보에 1부터 매긴 순위.
    pub rank: NonZeroUsize,
    /// 검색 방식이 반환한 원점수. 점수가 없는 방식은 비워 둔다.
    pub score: Option<f32>,
}

// 직접 조회와 역참조 모두 입력에서 처음 등장한 순서를 유지한다.
fn unique_ids<Id: Copy + Eq + Hash>(ids: impl Iterator<Item = Id>) -> Vec<Id> {
    let mut seen = HashSet::new();
    ids.filter(|id| seen.insert(*id)).collect()
}

fn source_ids(ids: impl Iterator<Item = SourceId>, filter: &SearchFilter) -> Vec<SourceId> {
    unique_ids(ids.filter(|&id| id != filter.current_source_id))
}

/// 검색 알고리즘이 정한 순서대로 원문 후보를 걸러 최대 `limit`건에 순위를 매긴다.
pub fn rank_sources<'a>(
    candidates: impl IntoIterator<Item = (&'a Source, Option<f32>)>,
    filter: &SearchFilter,
    limit: usize,
) -> Vec<SearchHit<SourceId>> {
    let matches = candidates
        .into_iter()
        .filter(|(source, _)| filter.matches_source(source))
        .map(|(source, score)| (source.id(), score));
    rank(matches, limit)
}

/// 근거 원문의 범위를 확인한 뒤 주장 후보에 순위를 매긴다.
/// `source`는 미리 조회한 원문을 ID로 찾는다.
pub fn rank_claims<'a, 's>(
    candidates: impl IntoIterator<Item = (&'a Claim, Option<f32>)>,
    source: impl Fn(SourceId) -> Option<&'s Source>,
    filter: &SearchFilter,
    limit: usize,
) -> Vec<SearchHit<ClaimId>> {
    let matches = candidates
        .into_iter()
        .filter(|(claim, _)| filter.matches_claim(claim, &source))
        .map(|(claim, score)| (claim.id(), score));
    rank(matches, limit)
}

/// 구간에 직접 소속된 원문을 기준으로 구간 후보에 순위를 매긴다.
/// `source`는 미리 조회한 원문을 ID로 찾는다.
pub fn rank_segments<'a, 's>(
    candidates: impl IntoIterator<Item = (&'a Segment, Option<f32>)>,
    source: impl Fn(SourceId) -> Option<&'s Source>,
    filter: &SearchFilter,
    limit: usize,
) -> Vec<SearchHit<SegmentId>> {
    let matches = candidates
        .into_iter()
        .filter(|(segment, _)| filter.matches_segment(segment, &source))
        .map(|(segment, score)| (segment.id(), score));
    rank(matches, limit)
}

// 정렬된 목록에서 같은 ID의 첫 결과만 남기고 개수 제한을 적용한다.
fn rank<Id: Copy + Eq + Hash>(
    candidates: impl Iterator<Item = (Id, Option<f32>)>,
    limit: usize,
) -> Vec<SearchHit<Id>> {
    let mut seen = HashSet::new();
    candidates
        .filter(|(id, _)| seen.insert(*id))
        .take(limit)
        .enumerate()
        .map(|(index, (id, score))| SearchHit {
            id,
            rank: NonZeroUsize::new(index + 1).unwrap(),
            score,
        })
        .collect()
}
