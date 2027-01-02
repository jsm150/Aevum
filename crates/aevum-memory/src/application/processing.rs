//! 원문 분석과 임베딩 생성을 위한 비동기 작업을 정의한다.

use crate::domain::source::SourceId;

/// 원문 한 건에 수행할 처리 단계.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessingStage {
    /// 원문과 대화 문맥을 분석해 구간과 주장 등의 후보를 추출한다.
    AnalyzeSource,
    /// 의미 검색에 사용할 원문 임베딩을 생성한다.
    EmbedSource,
}

/// 원문을 식별자로 참조하는 비동기 작업.
/// 원문 ID, 처리 단계, 파이프라인 버전이 모두 같으면 재시도해도 같은 작업이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessingJob {
    source_id: SourceId,
    stage: ProcessingStage,
    pipeline_version: u64,
}

impl ProcessingJob {
    pub const fn new(source_id: SourceId, stage: ProcessingStage, pipeline_version: u64) -> Self {
        Self {
            source_id,
            stage,
            pipeline_version,
        }
    }

    pub fn source_id(&self) -> SourceId {
        self.source_id
    }

    pub fn stage(&self) -> ProcessingStage {
        self.stage
    }

    /// 같은 원문을 다시 분석하거나 임베딩을 다시 생성할 때 처리 규칙을 구분하는 버전.
    pub fn pipeline_version(&self) -> u64 {
        self.pipeline_version
    }
}
