//! 원문 수신과 최초 분석 작업 등록을 위한 저장소 인터페이스를 정의한다.

use crate::{
    application::{
        ingestion::{IngestionError, Receipt},
        processing::{ProcessingJob, ProcessingStage},
    },
    domain::source::Source,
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
