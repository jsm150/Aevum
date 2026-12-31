//! 저장소, 모델, 검색 색인, 그래프, 작업 큐에 필요한 인터페이스를 정의한다.

use thiserror::Error;

use super::{
    ingestion::{IngestionError, Receipt},
    processing::{ProcessingJob, ProcessingStage},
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
    /// 조회 시점에 열람할 수 있는 원문의 화자, 본문, 메타데이터를 그대로 반환한다.
    /// 미등록, 삭제, 열람 권한 회수는 모두 [`SourceReadError::Unavailable`]로 처리한다.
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
    /// 같은 스레드에서 `before`보다 `seq`가 작고 열람 가능한 원문 중
    /// 최근 `limit`건을 `seq` 오름차순으로 반환한다. 저장소 장애는 기준 원문의 ID로 보고한다.
    fn read_recent_sources(
        &self,
        before: &Source,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Source>, SourceReadError>> + Send;
}

/// 원문을 사용할 수 없는 경우와 저장소 장애로 조회에 실패한 경우를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SourceReadError {
    #[error("원문 {0:?}을 열람할 수 없습니다.")]
    Unavailable(SourceId),
    #[error("저장소 오류로 원문 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(SourceId),
}

/// 주장과 그 주장이 근거로 삼은 원문의 연결을 조회한다.
pub trait ClaimReader: Send + Sync {
    /// 열람 가능한 주장을 근거 원문의 식별자와 역할까지 그대로 반환한다.
    fn read_claim(
        &self,
        claim_id: ClaimId,
    ) -> impl Future<Output = Result<Claim, ClaimReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 주장의 조회 결과를 개별적으로 반환한다.
    fn read_claims(
        &self,
        claim_ids: &[ClaimId],
    ) -> impl Future<Output = Vec<Result<Claim, ClaimReadError>>> + Send;

    /// 원문의 역할에 관계없이 이 원문을 근거로 삼은 열람 가능한 주장 ID를 반환한다.
    /// 연결이 없으면 빈 목록을, 기준 원문을 읽을 수 없거나 조회에 실패하면 기준 원문의 오류를 반환한다.
    fn read_claim_ids_by_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Vec<ClaimId>, SourceReadError>> + Send;
}

/// 미등록·열람 불가와 저장소 장애를 기준 주장의 식별자로 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClaimReadError {
    #[error("주장 {0:?}을 열람할 수 없습니다.")]
    Unavailable(ClaimId),
    #[error("저장소 오류로 주장 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(ClaimId),
}

/// 완료 여부와 관계없이 대화 구간과 그 구간에 직접 연결된 원문·주장을 조회한다.
pub trait SegmentReader: Send + Sync {
    /// 열람 가능한 구간을 소속 원문과 주장별 역할까지 그대로 반환한다.
    fn read_segment(
        &self,
        segment_id: SegmentId,
    ) -> impl Future<Output = Result<Segment, SegmentReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 구간의 조회 결과를 개별적으로 반환한다.
    fn read_segments(
        &self,
        segment_ids: &[SegmentId],
    ) -> impl Future<Output = Vec<Result<Segment, SegmentReadError>>> + Send;

    /// 원문이 직접 소속된 열람 가능한 구간 ID만 반환한다. 주장의 근거를 따라가지 않는다.
    /// 연결이 없으면 빈 목록을, 기준 원문을 읽을 수 없거나 조회에 실패하면 기준 원문의 오류를 반환한다.
    fn read_segment_ids_by_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Vec<SegmentId>, SourceReadError>> + Send;

    /// 주장에 부여된 역할에 관계없이 이 주장을 포함한 열람 가능한 구간 ID를 반환한다.
    /// 연결이 없으면 빈 목록을, 기준 주장을 읽을 수 없거나 조회에 실패하면 기준 주장의 오류를 반환한다.
    fn read_segment_ids_by_claim(
        &self,
        claim_id: ClaimId,
    ) -> impl Future<Output = Result<Vec<SegmentId>, ClaimReadError>> + Send;
}

/// 미등록·열람 불가와 저장소 장애를 구간의 식별자로 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentReadError {
    #[error("구간 {0:?}을 열람할 수 없습니다.")]
    Unavailable(SegmentId),
    #[error("저장소 오류로 구간 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(SegmentId),
}
