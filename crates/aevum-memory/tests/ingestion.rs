use std::time::{Duration, UNIX_EPOCH};

use aevum_memory::{
    Ingestion, IngestionError, ProcessingStage, Receipt, Source, SourceId, SourceMetadata,
    SourceStore, SourceWrite, Speaker,
};
use tokio::sync::Mutex;

fn metadata() -> SourceMetadata {
    SourceMetadata {
        thread_id: "thread-1".into(),
        seq: 2,
        said_at: UNIX_EPOCH + Duration::from_secs(100),
        reply_to: Some(SourceId::new(1)),
    }
}

struct RecordingStore<'a> {
    writes: &'a Mutex<Vec<SourceWrite>>,
    response: Result<Receipt, IngestionError>,
}

impl SourceStore for RecordingStore<'_> {
    async fn accept_and_enqueue(&self, write: SourceWrite) -> Result<Receipt, IngestionError> {
        self.writes.lock().await.push(write);
        self.response
    }
}

// 원문을 수신하면 지정한 버전의 분석 작업과 원문을 한 번만 전달하고 저장소의 최초 영수증을 반환한다.
#[tokio::test]
async fn ingest_submits_one_write_and_returns_the_store_receipt() {
    let source = Source::new(SourceId::new(42), Speaker::User, "그걸로 하자.", metadata());
    let receipt = Receipt::new(source.id(), UNIX_EPOCH + Duration::from_secs(123));
    let writes = Mutex::new(Vec::new());
    let store = RecordingStore {
        writes: &writes,
        response: Ok(receipt),
    };
    let ingestion = Ingestion::new(store, 7);

    let result = ingestion.ingest(source.clone()).await;

    assert_eq!(result, Ok(receipt));
    assert_eq!(writes.into_inner(), [SourceWrite::new(source, 7)]);
}

// 원문 충돌, 삭제 또는 저장 실패가 발생하면 자동으로 재시도하지 않고 해당 오류를 그대로 반환한다.
#[tokio::test]
async fn ingest_propagates_store_errors_without_retrying() {
    let source = Source::new(SourceId::new(42), Speaker::User, "그걸로 하자.", metadata());
    for error in [
        IngestionError::SourceConflict(source.id()),
        IngestionError::SourceDeleted(source.id()),
        IngestionError::StorageFailure(source.id()),
    ] {
        let writes = Mutex::new(Vec::new());
        let store = RecordingStore {
            writes: &writes,
            response: Err(error),
        };
        let ingestion = Ingestion::new(store, 3);

        let result = ingestion.ingest(source.clone()).await;

        assert_eq!(result, Err(error));
        assert_eq!(writes.into_inner().len(), 1);
    }
}

// 발화 후에 원문을 수신하면 영수증은 원문 ID와 수신 시각을 담고 원문의 발화 시각은 유지된다.
#[test]
fn receipt_preserves_source_id_and_acceptance_time() {
    let source = Source::new(SourceId::new(2), Speaker::User, "그걸로 하자.", metadata());
    let said_at = source.metadata().said_at;
    let accepted_at = said_at + Duration::from_millis(250);

    let receipt = Receipt::new(source.id(), accepted_at);

    assert_eq!(receipt.source_id(), source.id());
    assert_eq!(receipt.accepted_at(), accepted_at);
    assert_eq!(source.metadata().said_at, said_at);
}

// 저장 요청을 만들면 원문은 그대로 유지되고 같은 ID와 지정한 파이프라인 버전의 분석 작업이 함께 전달된다.
#[test]
fn source_write_pairs_the_original_source_with_its_analysis_job() {
    let source = Source::new(SourceId::new(42), Speaker::User, "그걸로 하자.", metadata());
    let write = SourceWrite::new(source.clone(), 3);

    let (submitted, job) = write.into_parts();

    assert_eq!(submitted, source);
    assert_eq!(job.source_id(), source.id());
    assert_eq!(job.stage(), ProcessingStage::AnalyzeSource);
    assert_eq!(job.pipeline_version(), 3);
}

// 같은 ID로 재전송한 요청은 화자, 본문, 메타데이터가 모두 일치할 때만 기존 원문과 같다.
#[test]
fn retry_identity_includes_speaker_body_and_metadata() {
    let id = SourceId::new(2);
    let body = "그걸로 하자.";
    let original = Source::new(id, Speaker::User, body, metadata());

    assert_eq!(original, Source::new(id, Speaker::User, body, metadata()));
    assert_ne!(
        original,
        Source::new(id, Speaker::Assistant, body, metadata())
    );
    assert_ne!(
        original,
        Source::new(id, Speaker::User, "그걸로 하자. ", metadata())
    );

    for changed in [
        SourceMetadata {
            thread_id: "thread-2".into(),
            ..metadata()
        },
        SourceMetadata {
            seq: 3,
            ..metadata()
        },
        SourceMetadata {
            said_at: UNIX_EPOCH,
            ..metadata()
        },
        SourceMetadata {
            reply_to: None,
            ..metadata()
        },
    ] {
        assert_ne!(original, Source::new(id, Speaker::User, body, changed));
    }
}
