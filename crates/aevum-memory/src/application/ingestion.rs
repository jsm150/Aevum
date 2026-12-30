//! [`Source`](crate::Source)를 수신해 원문과 처리 대기 작업을 함께 기록한다.
//! 같은 원문을 재전송하면 최초 수신 시각이 담긴 기존 영수증을 반환한다.

use std::time::SystemTime;

use thiserror::Error;

use super::ports::{SourceStore, SourceWrite};
use crate::domain::source::{Source, SourceId};

/// 원문 수신과 최초 분석 작업의 등록을 요청한다.
pub struct Ingestion<S> {
    store: S,
    pipeline_version: u64,
}

impl<S: SourceStore> Ingestion<S> {
    /// 새 원문을 저장할 저장소와 분석에 사용할 파이프라인 버전을 지정한다.
    pub fn new(store: S, pipeline_version: u64) -> Self {
        Self {
            store,
            pipeline_version,
        }
    }

    /// 원문과 분석 작업을 함께 전달한다. 중복 여부는 저장소가 저장 시점에 판단한다.
    pub async fn ingest(&self, source: Source) -> Result<Receipt, IngestionError> {
        let write = SourceWrite::new(source, self.pipeline_version);
        self.store.accept_and_enqueue(write).await
    }
}

/// 원문과 처리 대기 작업의 저장을 확인하는 수신 영수증.
/// 구간이나 주장으로 구조화하는 작업은 수신 후에 진행된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Receipt {
    source_id: SourceId,
    accepted_at: SystemTime,
}

impl Receipt {
    pub const fn new(source_id: SourceId, accepted_at: SystemTime) -> Self {
        Self {
            source_id,
            accepted_at,
        }
    }

    pub fn source_id(&self) -> SourceId {
        self.source_id
    }

    /// 기억 엔진이 원문을 처음 수신한 시각.
    pub fn accepted_at(&self) -> SystemTime {
        self.accepted_at
    }
}

/// 원문 수신에 실패한 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IngestionError {
    /// 같은 식별자의 원문과 화자, 본문 또는 메타데이터가 다르다.
    #[error("원문 {0:?}의 기존 기록과 수신한 내용이 다릅니다.")]
    SourceConflict(SourceId),
    /// 삭제한 원문은 재전송해도 복원하지 않는다.
    #[error("원문 {0:?}은 이미 삭제되었습니다.")]
    SourceDeleted(SourceId),
    /// 원문과 분석 작업의 저장을 확인할 수 없어 같은 원문 ID로 재시도할 수 있다.
    #[error("원문 {0:?}과 분석 작업의 저장을 확인할 수 없습니다.")]
    StorageFailure(SourceId),
}
