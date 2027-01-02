//! 입력 원문이나 주장에서 한 단계 역참조하고 각 후보를 찾은 경로를 보존한다.

use std::{collections::HashMap, hash::Hash};

use super::{SearchFilter, SearchHit, rank, search_segments_by_id, source_ids, unique_ids};
use crate::{
    application::ports::{ClaimReader, SegmentReader, SourceReadError, SourceReader},
    domain::{
        claim::ClaimId,
        segment::SegmentId,
        source::{SourceId, Speaker},
    },
};

// 직접 참조와 역참조에서 같은 종류의 조회 오류를 그대로 전달한다.
pub use super::DirectSearchError as ReverseSearchError;

/// 역참조로 찾은 후보와 그 후보에 직접 연결된 검색 입력.
#[derive(Debug, Clone, PartialEq)]
pub struct ReverseSearchHit<Id, InputId> {
    /// 처음 발견한 순서로 순위를 매기며 점수는 비워 둔다.
    pub hit: SearchHit<Id>,
    /// 검색 범위를 통과한 입력 ID를 처음 등장한 순서대로 한 번씩 담는다.
    pub input_ids: Vec<InputId>,
}

/// 입력 원문을 근거로 삼은 주장을 찾는다. 화자 조건은 주장 자체에 적용한다.
pub async fn search_claims_by_sources(
    reader: &(impl ClaimReader + SourceReader),
    source_ids: &[SourceId],
    filter: &SearchFilter,
    limit: usize,
) -> Result<Vec<ReverseSearchHit<ClaimId, SourceId>>, ReverseSearchError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let inputs = matching_sources(reader, source_ids, filter, None).await?;
    let links = reverse_links(inputs, |id| reader.read_claim_ids_by_source(id)).await?;
    if links.ids.is_empty() {
        return Ok(Vec::new());
    }

    let claims = reader
        .read_claims(&links.ids)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let candidates = claims
        .iter()
        .filter(|claim| filter.matches_claim_fields(claim))
        .map(|claim| (claim.id(), None));
    Ok(links.attach(rank(candidates, limit)))
}

/// 입력 원문이 직접 소속된 구간을 찾는다. 주장의 근거를 따라 구간을 추가하지 않는다.
pub async fn search_segments_by_sources(
    reader: &(impl SegmentReader + SourceReader),
    source_ids: &[SourceId],
    filter: &SearchFilter,
    limit: usize,
) -> Result<Vec<ReverseSearchHit<SegmentId, SourceId>>, ReverseSearchError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let inputs = matching_sources(reader, source_ids, filter, filter.speaker).await?;
    let links = reverse_links(inputs, |id| reader.read_segment_ids_by_source(id)).await?;
    if links.ids.is_empty() {
        return Ok(Vec::new());
    }

    let segments = reader
        .read_segments(&links.ids)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let candidates = segments
        .iter()
        .filter(|segment| filter.matches_segment_state(segment))
        .map(|segment| (segment.id(), None));
    Ok(links.attach(rank(candidates, limit)))
}

/// 입력 주장을 포함하는 구간을 찾는다. 화자와 시점은 구간에 직접 소속된 원문에서 확인한다.
pub async fn search_segments_by_claims(
    reader: &(impl SegmentReader + SourceReader),
    claim_ids: &[ClaimId],
    filter: &SearchFilter,
    limit: usize,
) -> Result<Vec<ReverseSearchHit<SegmentId, ClaimId>>, ReverseSearchError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let inputs = unique_ids(claim_ids.iter().copied());
    let links = reverse_links(inputs, |id| reader.read_segment_ids_by_claim(id)).await?;
    let hits = search_segments_by_id(reader, &links.ids, filter, limit).await?;
    Ok(links.attach(hits))
}

// 입력에 없는 다른 근거나 소속 원문이 검색 범위를 대신 충족하지 않도록 역참조 전에 판정한다.
async fn matching_sources(
    reader: &impl SourceReader,
    inputs: &[SourceId],
    filter: &SearchFilter,
    speaker: Option<Speaker>,
) -> Result<Vec<SourceId>, SourceReadError> {
    let ids = source_ids(inputs.iter().copied(), filter);
    if ids.is_empty() || !filter.needs_source_metadata(speaker) {
        return Ok(ids);
    }
    let sources = reader
        .read_sources(&ids)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(sources
        .iter()
        .filter(|source| filter.matches_scope(source, speaker))
        .map(|source| source.id())
        .collect())
}

// 첫 발견 순서와 전체 경로를 분리해 뒤에 나온 입력도 앞선 후보의 경로에 남긴다.
struct ReverseLinks<Id, InputId> {
    ids: Vec<Id>,
    inputs: HashMap<Id, Vec<InputId>>,
}

impl<Id: Eq + Hash, InputId> ReverseLinks<Id, InputId> {
    fn attach(mut self, hits: Vec<SearchHit<Id>>) -> Vec<ReverseSearchHit<Id, InputId>> {
        hits.into_iter()
            .map(|hit| ReverseSearchHit {
                input_ids: self.inputs.remove(&hit.id).expect("역참조 후보의 입력 ID"),
                hit,
            })
            .collect()
    }
}

async fn reverse_links<Id, InputId, F, E>(
    inputs: Vec<InputId>,
    lookup: impl Fn(InputId) -> F,
) -> Result<ReverseLinks<Id, InputId>, E>
where
    Id: Copy + Eq + Hash + Into<u64>,
    InputId: Copy,
    F: Future<Output = Result<Vec<Id>, E>>,
{
    let mut links = ReverseLinks {
        ids: Vec::new(),
        inputs: HashMap::new(),
    };
    for input in inputs {
        let mut targets = lookup(input).await?;
        targets.sort_unstable_by_key(|&id| id.into());
        targets.dedup();
        for id in targets {
            links
                .inputs
                .entry(id)
                .or_insert_with(|| {
                    links.ids.push(id);
                    Vec::new()
                })
                .push(input);
        }
    }
    Ok(links)
}
