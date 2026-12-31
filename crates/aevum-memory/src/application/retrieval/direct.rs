//! 명시한 원문, 주장, 구간 ID를 첫 등장 순서대로 검색한다.

use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

use thiserror::Error;

use super::{SearchFilter, SearchHit, rank_claims, rank_segments, rank_sources};
use crate::{
    application::ports::{
        ClaimReadError, ClaimReader, SegmentReadError, SegmentReader, SourceReadError, SourceReader,
    },
    domain::{
        claim::ClaimId,
        segment::SegmentId,
        source::{Source, SourceId, Speaker},
    },
};

/// 직접 참조한 대상이나 필터 판정에 필요한 원문이 없거나 저장소 조회에 실패한 경우.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DirectSearchError {
    #[error(transparent)]
    Source(#[from] SourceReadError),
    #[error(transparent)]
    Claim(#[from] ClaimReadError),
    #[error(transparent)]
    Segment(#[from] SegmentReadError),
}

/// 직접 참조한 원문을 검색한다. 현재 발화는 조회 전에 제외한다.
pub async fn search_sources_by_id(
    reader: &impl SourceReader,
    ids: &[SourceId],
    filter: &SearchFilter,
    limit: usize,
) -> Result<Vec<SearchHit<SourceId>>, DirectSearchError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let ids = source_ids(ids.iter().copied(), filter);
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    let sources = reader
        .read_sources(&ids)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rank_sources(
        sources.iter().map(|source| (source, None)),
        filter,
        limit,
    ))
}

/// 직접 참조한 주장을 검색한다. 근거 원문은 검색 범위를 판정할 때만 조회한다.
pub async fn search_claims_by_id(
    reader: &(impl ClaimReader + SourceReader),
    ids: &[ClaimId],
    filter: &SearchFilter,
    limit: usize,
) -> Result<Vec<SearchHit<ClaimId>>, DirectSearchError> {
    if limit == 0 || ids.is_empty() {
        return Ok(Vec::new());
    }

    let ids = unique_ids(ids.iter().copied());
    let claims = reader
        .read_claims(&ids)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;

    let evidence = claims
        .iter()
        .filter(|claim| filter.matches_claim_fields(claim))
        .flat_map(|claim| claim.evidence())
        .map(|link| link.source_id());
    let sources = filter_sources(reader, evidence, filter, None).await?;
    Ok(rank_claims(
        claims.iter().map(|claim| (claim, None)),
        |id| sources.get(&id),
        filter,
        limit,
    ))
}

/// 직접 참조한 구간을 검색한다. 구간에 직접 소속된 원문만 검색 범위 판정에 사용한다.
pub async fn search_segments_by_id(
    reader: &(impl SegmentReader + SourceReader),
    ids: &[SegmentId],
    filter: &SearchFilter,
    limit: usize,
) -> Result<Vec<SearchHit<SegmentId>>, DirectSearchError> {
    if limit == 0 || ids.is_empty() {
        return Ok(Vec::new());
    }

    let ids = unique_ids(ids.iter().copied());
    let segments = reader
        .read_segments(&ids)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;

    let members = segments
        .iter()
        .filter(|segment| filter.matches_segment_state(segment))
        .flat_map(|segment| segment.sources().iter().copied());
    let sources = filter_sources(reader, members, filter, filter.speaker).await?;
    Ok(rank_segments(
        segments.iter().map(|segment| (segment, None)),
        |id| sources.get(&id),
        filter,
        limit,
    ))
}

fn unique_ids<Id: Copy + Eq + Hash>(ids: impl Iterator<Item = Id>) -> Vec<Id> {
    let mut seen = HashSet::new();
    ids.filter(|id| seen.insert(*id)).collect()
}

fn source_ids(ids: impl Iterator<Item = SourceId>, filter: &SearchFilter) -> Vec<SourceId> {
    unique_ids(ids.filter(|&id| id != filter.current_source_id))
}

// 필터 판정에 필요한 연결 원문이 하나라도 누락되면 조회 오류를 그대로 전달한다.
async fn filter_sources(
    reader: &impl SourceReader,
    ids: impl Iterator<Item = SourceId>,
    filter: &SearchFilter,
    speaker: Option<Speaker>,
) -> Result<HashMap<SourceId, Source>, SourceReadError> {
    if !filter.needs_source_metadata(speaker) {
        return Ok(HashMap::new());
    }
    let ids = source_ids(ids, filter);
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    reader
        .read_sources(&ids)
        .await
        .into_iter()
        .map(|result| result.map(|source| (source.id(), source)))
        .collect()
}
