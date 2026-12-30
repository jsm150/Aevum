use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use aevum_memory::{
    Ingestion, IngestionError, ProcessingJob, ProcessingStage, Receipt, Source, SourceId,
    SourceMetadata, SourceStore, SourceWrite, Speaker,
};
use tokio::{
    sync::{Barrier, Mutex},
    time::timeout,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum StoredSource {
    Active(Source, Receipt),
    Deleted,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Records {
    sources: HashMap<SourceId, StoredSource>,
    jobs: Vec<ProcessingJob>,
}

#[derive(Clone, Default)]
struct InMemoryStore {
    records: Arc<Mutex<Records>>,
    now_seconds: u64,
    fail_enqueue: bool,
}

impl InMemoryStore {
    // 저장된 원문과 작업을 공유하면서 호출별 수신 시각만 지정한다.
    fn at(&self, seconds: u64) -> Self {
        Self {
            now_seconds: seconds,
            ..self.clone()
        }
    }

    async fn mark_deleted(&self, id: SourceId) {
        let mut records = self.records.lock().await;
        records.sources.insert(id, StoredSource::Deleted);
        records.jobs.retain(|job| job.source_id() != id);
    }

    async fn snapshot(&self) -> Records {
        self.records.lock().await.clone()
    }
}

impl SourceStore for InMemoryStore {
    async fn accept_and_enqueue(&self, write: SourceWrite) -> Result<Receipt, IngestionError> {
        let (source, job) = write.into_parts();
        let id = source.id();
        let mut records = self.records.lock().await;
        match records.sources.get(&id) {
            Some(StoredSource::Deleted) => return Err(IngestionError::SourceDeleted(id)),
            Some(StoredSource::Active(existing, receipt)) if existing == &source => {
                return Ok(*receipt);
            }
            Some(StoredSource::Active(..)) => return Err(IngestionError::SourceConflict(id)),
            None => {}
        }

        let receipt = Receipt::new(id, UNIX_EPOCH + Duration::from_secs(self.now_seconds));
        records
            .sources
            .insert(id, StoredSource::Active(source, receipt));
        if self.fail_enqueue {
            // 작업 등록 실패 시 잠금을 풀기 전에 이번 수신으로 추가한 원문을 되돌린다.
            records.sources.remove(&id);
            return Err(IngestionError::StorageFailure(id));
        }
        records.jobs.push(job);
        Ok(receipt)
    }
}

fn message(id: u64, body: &str) -> Source {
    Source::new(
        SourceId::new(id),
        Speaker::User,
        body,
        SourceMetadata {
            seq: id,
            thread_id: "thread-1".into(),
            said_at: UNIX_EPOCH + Duration::from_secs(100),
            reply_to: Some(SourceId::new(1)),
        },
    )
}

async fn submit(
    store: InMemoryStore,
    version: u64,
    source: Source,
) -> Result<Receipt, IngestionError> {
    Ingestion::new(store, version).ingest(source).await
}

// 같은 본문도 ID가 다른 새 원문이면 각각 최초 영수증과 해당 원문의 분석 작업이 한 건씩 저장된다.
#[tokio::test]
async fn new_sources_get_independent_receipts_and_analysis_jobs() {
    let store = InMemoryStore::default();
    let mut expected = Records::default();

    for id in [41, 42] {
        let source = message(id, "그걸로 하자.");
        let receipt = Receipt::new(source.id(), UNIX_EPOCH + Duration::from_secs(120));
        assert_eq!(submit(store.at(120), 3, source.clone()).await, Ok(receipt));
        expected.jobs.push(ProcessingJob::new(
            source.id(),
            ProcessingStage::AnalyzeSource,
            3,
        ));
        expected
            .sources
            .insert(source.id(), StoredSource::Active(source, receipt));
        assert_eq!(store.snapshot().await, expected);
    }
}

// 저장소가 잠겨 있으면 수신 요청은 대기하고 잠금이 풀리면 원문과 분석 작업을 한 번씩 저장한다.
#[tokio::test(start_paused = true)]
async fn ingestion_resumes_when_the_store_lock_is_released() {
    let store = InMemoryStore::default();
    let source = message(41, "그걸로 하자.");
    let id = source.id();
    let lock = store.records.lock().await;
    let mut request = tokio::spawn(submit(store.at(120), 3, source.clone()));

    let wait = Duration::from_secs(1);
    // 핸들을 빌려서 대기만 중단하고 수신 태스크는 계속 실행한다.
    assert!(timeout(wait, &mut request).await.is_err());
    drop(lock);

    let result = timeout(wait, request)
        .await
        .expect("잠금 해제 후 수신 요청이 완료되어야 한다")
        .unwrap();
    let receipt = Receipt::new(id, UNIX_EPOCH + Duration::from_secs(120));
    assert_eq!(result, Ok(receipt));
    let records = store.snapshot().await;
    assert_eq!(records.sources.len(), 1);
    assert_eq!(records.sources[&id], StoredSource::Active(source, receipt));
    assert_eq!(
        records.jobs,
        [ProcessingJob::new(id, ProcessingStage::AnalyzeSource, 3)]
    );
}

// 잠금을 기다리던 수신 요청을 취소하면 원문과 작업이 남지 않고 재시도가 최초 수신으로 처리된다.
#[tokio::test(start_paused = true)]
async fn cancelling_a_waiting_request_leaves_no_source_or_job() {
    let store = InMemoryStore::default();
    let source = message(41, "그걸로 하자.");
    let id = source.id();
    let lock = store.records.lock().await;

    let request = submit(store.at(120), 3, source.clone());
    assert!(timeout(Duration::from_secs(1), request).await.is_err());
    drop(lock);
    assert_eq!(store.snapshot().await, Records::default());

    let receipt = Receipt::new(id, UNIX_EPOCH + Duration::from_secs(180));
    assert_eq!(submit(store.at(180), 4, source.clone()).await, Ok(receipt));
    let records = store.snapshot().await;
    assert_eq!(records.sources[&id], StoredSource::Active(source, receipt));
    assert_eq!(
        records.jobs,
        [ProcessingJob::new(id, ProcessingStage::AnalyzeSource, 4)]
    );
}

// 같은 원문을 나중에 재수신하면 파이프라인 버전이 바뀌어도 최초 영수증을 반환하고 저장된 작업은 그대로다.
#[tokio::test]
async fn retries_preserve_the_first_receipt_and_job_across_pipeline_changes() {
    let store = InMemoryStore::default();
    let source = message(41, "그걸로 하자.");
    let receipt = Receipt::new(source.id(), UNIX_EPOCH + Duration::from_secs(120));
    assert_eq!(submit(store.at(120), 3, source.clone()).await, Ok(receipt));
    let before = store.snapshot().await;

    for version in [3, 4] {
        assert_eq!(
            submit(store.at(180), version, source.clone()).await,
            Ok(receipt)
        );
        assert_eq!(store.snapshot().await, before);
    }
}

// 동일한 ID로 본문, 화자 또는 메타데이터를 바꿔 요청하면 충돌을 반환하고 원문과 최초 작업을 보존한다.
#[tokio::test]
async fn conflicting_requests_leave_the_original_and_job_unchanged() {
    let store = InMemoryStore::default();
    let original = message(41, "그걸로 하자.");
    let id = original.id();
    submit(store.at(120), 3, original.clone()).await.unwrap();
    let before = store.snapshot().await;

    for changed in [
        message(41, "다시 검토하자."),
        Source::new(
            id,
            Speaker::Assistant,
            original.body(),
            original.metadata().clone(),
        ),
        Source::new(
            id,
            Speaker::User,
            original.body(),
            SourceMetadata {
                reply_to: None,
                ..original.metadata().clone()
            },
        ),
    ] {
        assert_eq!(
            submit(store.at(150), 3, changed).await,
            Err(IngestionError::SourceConflict(id))
        );
        assert_eq!(store.snapshot().await, before);
    }
}

// 삭제한 ID로 같은 본문이나 다른 본문을 보내도 삭제 상태가 유지되고 작업은 생성되지 않는다.
#[tokio::test]
async fn retries_cannot_restore_a_deleted_source() {
    let store = InMemoryStore::default();
    let original = message(41, "그걸로 하자.");
    let id = original.id();
    submit(store.at(120), 3, original.clone()).await.unwrap();
    store.mark_deleted(id).await;
    let before = store.snapshot().await;
    assert!(before.jobs.is_empty());

    for retry in [original, message(41, "다시 검토하자.")] {
        assert_eq!(
            submit(store.at(150), 3, retry).await,
            Err(IngestionError::SourceDeleted(id))
        );
        assert_eq!(store.snapshot().await, before);
    }
}

// 작업 등록에 실패하면 기존 데이터만 남고 같은 원문을 재시도하면 성공한 시각으로 원문과 작업이 한 번 저장된다.
#[tokio::test]
async fn enqueue_failure_rolls_back_the_source_and_allows_a_clean_retry() {
    let store = InMemoryStore::default();
    submit(store.at(120), 3, message(41, "앞선 발화"))
        .await
        .unwrap();
    let mut expected = store.snapshot().await;
    let source = message(42, "다음 발화");
    let id = source.id();
    let mut failing = store.at(150);
    failing.fail_enqueue = true;

    assert_eq!(
        submit(failing, 3, source.clone()).await,
        Err(IngestionError::StorageFailure(id))
    );
    assert_eq!(store.snapshot().await, expected);

    let receipt = Receipt::new(id, UNIX_EPOCH + Duration::from_secs(180));
    assert_eq!(submit(store.at(180), 3, source.clone()).await, Ok(receipt));
    expected
        .sources
        .insert(id, StoredSource::Active(source, receipt));
    expected
        .jobs
        .push(ProcessingJob::new(id, ProcessingStage::AnalyzeSource, 3));
    assert_eq!(store.snapshot().await, expected);
}

async fn submit_concurrently(
    store: &InMemoryStore,
    [first, second]: [Source; 2],
) -> [Result<Receipt, IngestionError>; 2] {
    let barrier = Arc::new(Barrier::new(2));
    let [a, b] = [(first, 120, 3), (second, 121, 4)].map(|(source, time, version)| {
        let barrier = Arc::clone(&barrier);
        let store = store.at(time);
        tokio::spawn(async move {
            barrier.wait().await;
            submit(store, version, source).await
        })
    });
    let (first, second) = timeout(Duration::from_secs(5), async { tokio::try_join!(a, b) })
        .await
        .expect("동시 수신 요청이 제한 시간 안에 완료되어야 한다")
        .unwrap();
    [first, second]
}

// 서로 다른 버전으로 같은 원문을 동시에 수신하면 두 요청 모두 먼저 저장된 영수증을 받고 분석 작업은 하나만 남는다.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn simultaneous_retries_share_one_receipt_and_one_job() {
    let store = InMemoryStore::default();
    let source = message(41, "그걸로 하자.");
    let results = submit_concurrently(&store, [source.clone(), source.clone()]).await;
    let records = store.snapshot().await;
    assert_eq!(records.sources.len(), 1);
    assert_eq!(records.jobs.len(), 1);
    assert_eq!(records.jobs[0].source_id(), source.id());
    assert_eq!(records.jobs[0].stage(), ProcessingStage::AnalyzeSource);
    let time = match records.jobs[0].pipeline_version() {
        3 => 120,
        4 => 121,
        other => panic!("요청하지 않은 파이프라인 버전 {other}"),
    };
    let receipt = Receipt::new(source.id(), UNIX_EPOCH + Duration::from_secs(time));
    assert_eq!(results, [Ok(receipt); 2]);
    assert_eq!(
        records.sources[&source.id()],
        StoredSource::Active(source, receipt)
    );
}

// 같은 ID로 다른 본문을 동시에 수신하면 한 요청만 성공하고 그 요청의 원문과 분석 작업만 함께 남는다.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_conflicts_keep_only_the_winning_source_and_job() {
    let store = InMemoryStore::default();
    let sources = [message(41, "도입하자."), message(41, "보류하자.")];
    let results = submit_concurrently(&store, sources.clone()).await;
    let winner = results
        .iter()
        .position(Result::is_ok)
        .expect("한 요청은 성공해야 한다");
    let source = &sources[winner];
    let id = source.id();
    let receipt = Receipt::new(id, UNIX_EPOCH + Duration::from_secs([120, 121][winner]));
    let job = ProcessingJob::new(id, ProcessingStage::AnalyzeSource, [3, 4][winner]);

    assert_eq!(results[winner], Ok(receipt));
    assert_eq!(results[1 - winner], Err(IngestionError::SourceConflict(id)));
    let records = store.snapshot().await;
    assert_eq!(records.sources.len(), 1);
    assert_eq!(
        records.sources[&id],
        StoredSource::Active(source.clone(), receipt)
    );
    assert_eq!(records.jobs, [job]);
}
