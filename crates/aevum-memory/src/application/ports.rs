//! 저장소, 모델, 검색 색인, 그래프, 작업 큐에 필요한 인터페이스를 정의한다.

use thiserror::Error;

use super::{
    embedding::{Embedding, EmbeddingError},
    ingestion::{IngestionError, Receipt},
    processing::{ProcessingJob, ProcessingStage},
    retrieval::{SearchFilter, SearchHit},
};
use crate::domain::{
    claim::{Claim, ClaimId},
    segment::{Segment, SegmentId},
    source::{Source, SourceId},
};

/// 저장소에 함께 전달할 원문과 최초 분석 작업.
#[derive(Debug, PartialEq, Eq)]
pub struct SourceWrite {
    source: Source,
    job: ProcessingJob,
}

impl SourceWrite {
    /// 수신한 원문의 식별자로 분석 작업을 만든다.
    pub fn new(source: Source, pipeline_version: u64) -> Self {
        let job = ProcessingJob::new(
            source.id(),
            ProcessingStage::AnalyzeSource,
            pipeline_version,
        );
        Self { source, job }
    }

    /// 저장소가 원문과 작업을 복사 없이 넘겨받는다.
    pub fn into_parts(self) -> (Source, ProcessingJob) {
        (self.source, self.job)
    }
}

/// 원문 수신에 필요한 저장소 연산.
pub trait SourceStore: Send + Sync {
    /// 새 원문과 분석 작업을 한 트랜잭션으로 저장하고 최초 수신 영수증을 반환한다.
    /// 동시 요청을 포함해 동일한 원문을 다시 받으면 작업을 추가하지 않고 기존 영수증을 반환한다.
    /// 파이프라인 버전이 바뀌어도 수신 재시도는 재처리를 예약하지 않는다.
    ///
    /// 같은 ID의 원문이 다르면 [`IngestionError::SourceConflict`], 이미 삭제됐으면
    /// [`IngestionError::SourceDeleted`]를 반환한다. 저장 실패 시에는
    /// [`IngestionError::StorageFailure`]를 반환하며 원문과 작업 중 하나만 남겨서는 안 된다.
    fn accept_and_enqueue(
        &self,
        write: SourceWrite,
    ) -> impl Future<Output = Result<Receipt, IngestionError>> + Send;
}

/// 원문을 식별자로 조회한다.
pub trait SourceReader: Send + Sync {
    /// 지정한 원문의 화자, 본문, 메타데이터를 그대로 반환한다.
    /// 해당 원문이 없으면 [`SourceReadError::Unavailable`]로 처리한다.
    fn read_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Source, SourceReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 원문의 조회 결과를 개별적으로 반환한다.
    fn read_sources(
        &self,
        source_ids: &[SourceId],
    ) -> impl Future<Output = Vec<Result<Source, SourceReadError>>> + Send;
}

/// 분석 대상 원문을 기준으로 앞선 대화를 조회한다.
pub trait ConversationReader: SourceReader {
    /// 같은 스레드에서 `before`보다 `seq`가 작은 원문 중
    /// 최근 `limit`건을 `seq` 오름차순으로 반환한다. 저장소 장애는 기준 원문의 ID로 보고한다.
    fn read_recent_sources(
        &self,
        before: &Source,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Source>, SourceReadError>> + Send;
}

/// 원문 누락과 저장소 장애를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SourceReadError {
    #[error("식별자 {0:?}에 해당하는 원문이 없습니다.")]
    Unavailable(SourceId),
    #[error("저장소 오류로 원문 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(SourceId),
}

/// 주장과 그 주장이 근거로 삼은 원문의 연결을 조회한다.
pub trait ClaimReader: Send + Sync {
    /// 주장을 근거 원문의 식별자와 역할까지 그대로 반환한다.
    fn read_claim(
        &self,
        claim_id: ClaimId,
    ) -> impl Future<Output = Result<Claim, ClaimReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 주장의 조회 결과를 개별적으로 반환한다.
    fn read_claims(
        &self,
        claim_ids: &[ClaimId],
    ) -> impl Future<Output = Vec<Result<Claim, ClaimReadError>>> + Send;

    /// 원문의 역할에 관계없이 이 원문을 근거로 삼은 주장 ID를 반환한다.
    /// 연결이 없으면 빈 목록을, 기준 원문이 없거나 조회에 실패하면 기준 원문의 오류를 반환한다.
    fn read_claim_ids_by_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Vec<ClaimId>, SourceReadError>> + Send;
}

/// 주장 누락과 저장소 장애를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClaimReadError {
    #[error("식별자 {0:?}에 해당하는 주장이 없습니다.")]
    Unavailable(ClaimId),
    #[error("저장소 오류로 주장 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(ClaimId),
}

/// 완료 여부와 관계없이 대화 구간과 그 구간에 직접 연결된 원문·주장을 조회한다.
pub trait SegmentReader: Send + Sync {
    /// 구간을 소속 원문과 주장별 역할까지 그대로 반환한다.
    fn read_segment(
        &self,
        segment_id: SegmentId,
    ) -> impl Future<Output = Result<Segment, SegmentReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 구간의 조회 결과를 개별적으로 반환한다.
    fn read_segments(
        &self,
        segment_ids: &[SegmentId],
    ) -> impl Future<Output = Vec<Result<Segment, SegmentReadError>>> + Send;

    /// 원문이 직접 소속된 구간 ID만 반환한다. 주장의 근거를 따라가지 않는다.
    /// 연결이 없으면 빈 목록을, 기준 원문이 없거나 조회에 실패하면 기준 원문의 오류를 반환한다.
    fn read_segment_ids_by_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Vec<SegmentId>, SourceReadError>> + Send;

    /// 주장에 부여된 역할에 관계없이 이 주장을 포함한 구간 ID를 반환한다.
    /// 연결이 없으면 빈 목록을, 기준 주장이 없거나 조회에 실패하면 기준 주장의 오류를 반환한다.
    fn read_segment_ids_by_claim(
        &self,
        claim_id: ClaimId,
    ) -> impl Future<Output = Result<Vec<SegmentId>, ClaimReadError>> + Send;
}

/// 구간 누락과 저장소 장애를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentReadError {
    #[error("식별자 {0:?}에 해당하는 구간이 없습니다.")]
    Unavailable(SegmentId),
    #[error("저장소 오류로 구간 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(SegmentId),
}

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

/// 활성 색인과 같은 모델을 사용하되 질의와 문서에 각각 맞는 전처리를 적용한다.
/// 한 요청의 질의 생성과 벡터 검색에는 같은 모델과 색인 설정을 유지한다.
/// 입력이 비었거나 공백뿐이면 모델을 호출하지 않고 [`EmbeddingError::EmptyInput`]을 반환한다.
pub trait Embedder: Send + Sync {
    /// 검색에 사용할 질의 텍스트를 임베딩한다.
    fn embed_query(
        &self,
        text: &str,
    ) -> impl Future<Output = Result<Embedding, EmbeddingError>> + Send;

    /// 원문 본문, 주장 본문, 구간 목표 또는 남은 질문 중 한 필드를 임베딩한다.
    fn embed_document(
        &self,
        text: &str,
    ) -> impl Future<Output = Result<Embedding, EmbeddingError>> + Send;
}

/// [`Embedder::embed_query`]로 생성한 질의 벡터를 각 필드의 문서 벡터와 비교한다.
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
