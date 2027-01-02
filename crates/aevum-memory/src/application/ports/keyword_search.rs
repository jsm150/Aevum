//! 키워드 검색 인터페이스와 검색 오류를 정의한다.

use thiserror::Error;

use crate::{
    application::retrieval::{SearchFilter, SearchHit},
    domain::{claim::ClaimId, segment::SegmentId, source::SourceId},
};

/// 원문, 주장, 구간을 각각 자체 텍스트로 키워드 검색한다.
///
/// - [`SearchFilter`]는 후보의 포함 여부만 결정하며 BM25 점수에 기여하지 않는다.
/// - 조건을 통과한 후보를 ID별로 한 번씩, BM25 점수 내림차순으로 최대 `limit`건 반환한다.
///   점수가 같으면 ID가 작은 후보가 앞선다.
/// - [`SearchHit`]의 `rank`는 각 결과 목록에서 1부터 연속으로 매기고 `score`에는
///   `Some(BM25 원점수)`를 담는다.
/// - 검색어가 비었거나 공백뿐인 경우와 `limit == 0`인 경우에는 저장소를 조회하지 않고
///   빈 목록을 반환한다. 일치하는 후보가 없어도 빈 목록을 반환한다.
/// - 검색에 실패하면 부분 결과를 반환하지 않고 [`KeywordSearchError`]를 전달한다.
pub trait KeywordSearch: Send + Sync {
    /// 현재 발화를 제외하고 원문 전체에서 검색한다. 범위는 [`SearchFilter::matches_source`]를 따른다.
    fn search_sources_by_keyword(
        &self,
        keyword: &str,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<SourceId>>, KeywordSearchError>> + Send;

    /// 주장 본문에서 검색한다. 근거 원문은 [`SearchFilter::matches_claim`]의 범위 판정에만 사용한다.
    fn search_claims_by_keyword(
        &self,
        keyword: &str,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<ClaimId>>, KeywordSearchError>> + Send;

    /// 구간의 목표, 진행 상황, 남은 질문에서 검색한다.
    /// 직접 소속된 원문으로 [`SearchFilter::matches_segment`]의 범위를 판정한다.
    fn search_segments_by_keyword(
        &self,
        keyword: &str,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<SegmentId>>, KeywordSearchError>> + Send;
}

/// 키워드 검색을 완료하지 못한 원인.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum KeywordSearchError {
    #[error("저장소 오류로 키워드 검색을 완료하지 못했습니다.")]
    StorageFailure,
}
