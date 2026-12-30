//! 저장소, 모델, 검색 색인, 그래프, 작업 큐에 필요한 인터페이스를 정의한다.

use thiserror::Error;

use super::{
    ingestion::{IngestionError, Receipt},
    processing::{ProcessingJob, ProcessingStage},
};
use crate::domain::source::{Source, SourceId};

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

/// 처리 작업이 참조하는 원문을 조회한다.
pub trait SourceReader: Send + Sync {
    /// 조회 시점에 열람할 수 있는 원문의 화자, 본문, 메타데이터를 그대로 반환한다.
    /// 미등록, 삭제, 열람 권한 회수는 모두 [`SourceReadError::Unavailable`]로 처리한다.
    fn read_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Source, SourceReadError>> + Send;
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
