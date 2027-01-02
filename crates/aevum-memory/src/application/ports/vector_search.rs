//! 필드별 벡터 검색 인터페이스와 검색 오류를 정의한다.

use thiserror::Error;

use crate::{
    application::{
        embedding::Embedding,
        retrieval::{SearchFilter, SearchHit},
    },
    domain::{claim::ClaimId, segment::SegmentId, source::SourceId},
};

/// [`Embedder::embed_query`](super::Embedder::embed_query)로 생성한 질의 벡터를 각 필드의 문서 벡터와 비교한다.
///
/// - 질의와 같은 모델로 현재 필드 값을 임베딩한 후보만 검색한다. 벡터가 없거나
///   이전 내용을 가리키는 후보는 해당 목록에서 제외한다.
/// - [`SearchFilter`]는 후보의 포함 여부만 결정한다. 조건을 통과한 후보를 목록별로
///   ID당 한 번씩 코사인 유사도 내림차순으로 정렬하고 동점이면 ID 오름차순으로 정렬한다.
/// - 최대 `limit`건을 반환하며 [`SearchHit`]의 `rank`는 각 목록에서 1부터 연속으로 매긴다.
///   `score`에는 -1부터 1 사이의 코사인 유사도를 `Some`으로 담는다. 최소 유사도 기준은 적용하지 않는다.
/// - `limit == 0`이면 저장소를 조회하지 않고 빈 목록을 반환한다. 후보가 없어도 빈 목록을 반환한다.
/// - 질의 차원이 색인과 다르거나 검색에 실패하면 부분 결과 없이 [`VectorSearchError`]를 반환한다.
pub trait VectorSearch: Send + Sync {
    /// [`SearchFilter::matches_source`]를 충족하는 원문의 본문을 검색한다.
    fn search_sources_by_vector(
        &self,
        embedding: &Embedding,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<SourceId>>, VectorSearchError>> + Send;

    /// 주장 본문을 검색한다. 근거 원문은 [`SearchFilter::matches_claim`]의 범위 판정에만 사용한다.
    fn search_claims_by_vector(
        &self,
        embedding: &Embedding,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<ClaimId>>, VectorSearchError>> + Send;

    /// [`SearchFilter::matches_segment`]를 충족하는 구간의 목표를 검색한다.
    fn search_segment_goals_by_vector(
        &self,
        embedding: &Embedding,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<SegmentId>>, VectorSearchError>> + Send;

    /// [`SearchFilter::matches_segment`]를 충족하고 남은 질문이 있는 구간에서 질문만 검색한다.
    fn search_segment_open_questions_by_vector(
        &self,
        embedding: &Embedding,
        filter: &SearchFilter,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<SearchHit<SegmentId>>, VectorSearchError>> + Send;
}

/// 질의 벡터와 색인의 차원 불일치 또는 저장소 장애로 검색을 완료하지 못한 경우.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum VectorSearchError {
    #[error("질의 벡터 차원({actual})이 색인 차원({expected})과 다릅니다.")]
    DimensionMismatch { expected: usize, actual: usize },
    #[error("저장소 오류로 벡터 검색을 완료하지 못했습니다.")]
    StorageFailure,
}
