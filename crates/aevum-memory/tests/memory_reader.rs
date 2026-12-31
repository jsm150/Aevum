//! 원문, 주장, 대화 구간의 직접 조회와 역참조를 공개 인터페이스로 검증한다.

#[path = "memory_reader/store.rs"]
mod store;

use std::time::{Duration, UNIX_EPOCH};

use aevum_memory::{
    Claim, ClaimAct, ClaimId, ClaimReadError, ClaimReader, ClaimSource, ClaimSourceRole, Segment,
    SegmentClaim, SegmentClaimRole, SegmentId, SegmentReadError, SegmentReader, SegmentState,
    Source, SourceId, SourceMetadata, SourceReadError, SourceReader, Speaker,
};
use store::InMemoryStore;

const PROPOSAL: SourceId = SourceId::new(1);
const REPLY: SourceId = SourceId::new(2);
const FOLLOW_UP: SourceId = SourceId::new(3);
const DECISION: ClaimId = ClaimId::new(1);
const REQUEST: ClaimId = ClaimId::new(2);
const DESIGN: SegmentId = SegmentId::new(1);
const EVALUATION: SegmentId = SegmentId::new(2);

fn source(id: SourceId, speaker: Speaker, body: &str) -> Source {
    let seq = u64::from(id);
    Source::new(
        id,
        speaker,
        body,
        SourceMetadata {
            thread_id: "search".into(),
            seq,
            said_at: UNIX_EPOCH + Duration::from_secs(seq),
        },
    )
}

fn fixture() -> InMemoryStore {
    let proposal = source(
        PROPOSAL,
        Speaker::Assistant,
        "검색 설정 제안\r\n  mode = \"hybrid\"\n",
    );
    let reply = source(REPLY, Speaker::User, "그걸로 하자.");
    let follow_up = source(FOLLOW_UP, Speaker::User, "그 방식의 비용을 측정해 줘.");
    let decision = Claim::new(
        DECISION,
        Speaker::User,
        ClaimAct::Decision,
        "검색 설정을 hybrid로 정한다.",
        vec![
            ClaimSource::new(PROPOSAL, ClaimSourceRole::Required),
            ClaimSource::new(REPLY, ClaimSourceRole::Required),
        ],
        None,
        reply.metadata().said_at,
    )
    .unwrap();
    let request = Claim::new(
        REQUEST,
        Speaker::User,
        ClaimAct::Request,
        "hybrid 검색 비용을 측정한다.",
        vec![
            ClaimSource::new(FOLLOW_UP, ClaimSourceRole::Required),
            ClaimSource::new(REPLY, ClaimSourceRole::Context),
        ],
        None,
        follow_up.metadata().said_at,
    )
    .unwrap();

    let mut design = Segment::new(
        DESIGN,
        "검색 방식 결정",
        REPLY,
        SegmentClaim::new(DECISION, SegmentClaimRole::Evidence),
    )
    .unwrap();
    design.close().unwrap();
    let mut evaluation = Segment::new(
        EVALUATION,
        "검색 비용 평가",
        FOLLOW_UP,
        SegmentClaim::new(REQUEST, SegmentClaimRole::Evidence),
    )
    .unwrap();
    evaluation.add_source(REPLY).unwrap();
    evaluation
        .add_claim(SegmentClaim::new(DECISION, SegmentClaimRole::Context))
        .unwrap();

    InMemoryStore::new(
        [proposal, reply, follow_up],
        [decision, request],
        [design, evaluation],
    )
}

// 구간에서 주장과 필수 근거를 차례로 읽으면 역할과 원문의 화자, 본문, 메타데이터가 보존된다.
#[tokio::test]
async fn direct_reads_preserve_links_and_original_source() {
    let store = fixture();
    let segment = store.read_segment(DESIGN).await.unwrap();
    assert_eq!(segment.sources(), &[REPLY]);
    assert_eq!(
        segment.claims(),
        &[SegmentClaim::new(DECISION, SegmentClaimRole::Evidence)]
    );

    let claim = store
        .read_claim(segment.claims()[0].claim_id())
        .await
        .unwrap();
    assert_eq!(claim.act(), ClaimAct::Decision);
    assert_eq!(
        claim.evidence(),
        &[
            ClaimSource::new(PROPOSAL, ClaimSourceRole::Required),
            ClaimSource::new(REPLY, ClaimSourceRole::Required),
        ]
    );
    let original = store
        .read_source(claim.evidence()[0].source_id())
        .await
        .unwrap();
    assert_eq!(
        original,
        source(
            PROPOSAL,
            Speaker::Assistant,
            "검색 설정 제안\r\n  mode = \"hybrid\"\n"
        )
    );
}

// 같은 원문과 주장을 공유하면 모든 직접 연결을 찾고 구간별 역할과 완료 상태를 유지한다.
#[tokio::test]
async fn reverse_reads_include_shared_links_in_both_segment_states() {
    let store = fixture();
    assert_eq!(
        store.read_claim_ids_by_source(REPLY).await.unwrap(),
        [DECISION, REQUEST]
    );
    let by_source = store.read_segment_ids_by_source(REPLY).await.unwrap();
    let by_claim = store.read_segment_ids_by_claim(DECISION).await.unwrap();
    assert_eq!(by_source, [DESIGN, EVALUATION]);
    assert_eq!(by_claim, by_source);
    assert_eq!(
        store.read_segment_ids_by_claim(REQUEST).await.unwrap(),
        [EVALUATION]
    );
    assert_eq!(
        store.read_segment_ids_by_source(FOLLOW_UP).await.unwrap(),
        [EVALUATION]
    );

    let design = store.read_segment(DESIGN).await.unwrap();
    let evaluation = store.read_segment(EVALUATION).await.unwrap();
    assert_eq!(design.state(), SegmentState::Closed);
    assert_eq!(evaluation.state(), SegmentState::Open);
    assert_eq!(
        design.claims()[0],
        SegmentClaim::new(DECISION, SegmentClaimRole::Evidence)
    );
    assert_eq!(
        evaluation.claims()[1],
        SegmentClaim::new(DECISION, SegmentClaimRole::Context)
    );
}

// 구간 밖의 필수 근거는 해당 주장을 찾을 수 있어도 그 주장이 속한 구간에 직접 소속되지 않는다.
#[tokio::test]
async fn evidence_does_not_imply_segment_membership() {
    let store = fixture();
    assert_eq!(
        store.read_claim_ids_by_source(PROPOSAL).await.unwrap(),
        [DECISION]
    );
    assert!(
        store
            .read_segment_ids_by_source(PROPOSAL)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store.read_segment_ids_by_claim(DECISION).await.unwrap(),
        [DESIGN, EVALUATION]
    );
}

// 열람 가능한 원문과 주장에 연결이 없으면 빈 목록을 반환하고 미등록 식별자는 열람 불가로 구분한다.
#[tokio::test]
async fn empty_links_are_distinct_from_unknown_ids() {
    let original = source(REPLY, Speaker::User, "hybrid로 결정하자.");
    let standalone = source(FOLLOW_UP, Speaker::User, "추가 질문");
    let claim = Claim::new(
        DECISION,
        Speaker::User,
        ClaimAct::Decision,
        "검색 설정을 hybrid로 정한다.",
        vec![ClaimSource::new(REPLY, ClaimSourceRole::Required)],
        None,
        original.metadata().said_at,
    )
    .unwrap();
    let store = InMemoryStore::new([original, standalone], [claim], []);

    assert_eq!(store.read_claim_ids_by_source(FOLLOW_UP).await, Ok(vec![]));
    assert_eq!(store.read_segment_ids_by_claim(DECISION).await, Ok(vec![]));
    assert_eq!(
        store.read_claim_ids_by_source(PROPOSAL).await,
        Err(SourceReadError::Unavailable(PROPOSAL))
    );
    assert_eq!(
        store.read_segment_ids_by_source(PROPOSAL).await,
        Err(SourceReadError::Unavailable(PROPOSAL))
    );
    assert_eq!(
        store.read_segment_ids_by_claim(REQUEST).await,
        Err(ClaimReadError::Unavailable(REQUEST))
    );
    assert_eq!(
        store.read_segment(DESIGN).await,
        Err(SegmentReadError::Unavailable(DESIGN))
    );
}

// 소속 목록의 순서가 등록 순서와 달라도 일괄 조회는 각 구간에 기록된 원문과 주장 순서를 따른다.
#[tokio::test]
async fn batches_follow_segment_link_order() {
    let store = fixture();
    let segment = store.read_segment(EVALUATION).await.unwrap();
    let claim_ids: Vec<_> = segment
        .claims()
        .iter()
        .map(SegmentClaim::claim_id)
        .collect();

    assert_eq!(
        store.read_sources(segment.sources()).await,
        [
            store.read_source(FOLLOW_UP).await,
            store.read_source(REPLY).await
        ]
    );
    assert_eq!(
        store.read_claims(&claim_ids).await,
        [
            store.read_claim(REQUEST).await,
            store.read_claim(DECISION).await
        ]
    );
}

// 빈 ID 목록으로 일괄 조회하면 세 기억 모델 모두 빈 결과를 반환한다.
#[tokio::test]
async fn empty_batches_return_no_results() {
    let store = fixture();
    assert!(store.read_sources(&[]).await.is_empty());
    assert!(store.read_claims(&[]).await.is_empty());
    assert!(store.read_segments(&[]).await.is_empty());
}

// 여러 ID의 조회 결과에 열람 불가와 장애가 섞여도 순서, 중복, 뒤따르는 정상 결과를 보존한다.
#[tokio::test]
async fn batches_preserve_each_result_in_input_order() {
    let mut store = fixture();
    let source = store.read_source(REPLY).await.unwrap();
    let claim = store.read_claim(DECISION).await.unwrap();
    let segment = store.read_segment(EVALUATION).await.unwrap();
    let unknown_claim = ClaimId::new(99);
    let unknown_segment = SegmentId::new(99);
    store.set_source_error(SourceReadError::Unavailable(PROPOSAL));
    store.set_source_error(SourceReadError::StorageFailure(FOLLOW_UP));
    store.set_claim_error(ClaimReadError::StorageFailure(REQUEST));
    store.set_segment_error(SegmentReadError::StorageFailure(DESIGN));

    assert_eq!(
        store
            .read_sources(&[REPLY, PROPOSAL, FOLLOW_UP, REPLY])
            .await,
        [
            Ok(source.clone()),
            Err(SourceReadError::Unavailable(PROPOSAL)),
            Err(SourceReadError::StorageFailure(FOLLOW_UP)),
            Ok(source),
        ]
    );
    assert_eq!(
        store
            .read_claims(&[DECISION, REQUEST, unknown_claim, DECISION])
            .await,
        [
            Ok(claim.clone()),
            Err(ClaimReadError::StorageFailure(REQUEST)),
            Err(ClaimReadError::Unavailable(unknown_claim)),
            Ok(claim),
        ]
    );
    assert_eq!(
        store
            .read_segments(&[EVALUATION, DESIGN, unknown_segment, EVALUATION])
            .await,
        [
            Ok(segment.clone()),
            Err(SegmentReadError::StorageFailure(DESIGN)),
            Err(SegmentReadError::Unavailable(unknown_segment)),
            Ok(segment),
        ]
    );
}

// 색인 생성 후 권한을 회수하면 기준 원문·주장의 역참조를 거부하고 대상 목록에서 열람 불가 항목을 제외한다.
#[tokio::test]
async fn reverse_reads_check_access_at_both_ends() {
    let mut store = fixture();
    store.set_source_error(SourceReadError::Unavailable(FOLLOW_UP));
    store.set_claim_error(ClaimReadError::Unavailable(REQUEST));
    store.set_segment_error(SegmentReadError::Unavailable(EVALUATION));

    assert_eq!(
        store.read_claim_ids_by_source(FOLLOW_UP).await,
        Err(SourceReadError::Unavailable(FOLLOW_UP))
    );
    assert_eq!(
        store.read_segment_ids_by_source(FOLLOW_UP).await,
        Err(SourceReadError::Unavailable(FOLLOW_UP))
    );
    assert_eq!(
        store.read_segment_ids_by_claim(REQUEST).await,
        Err(ClaimReadError::Unavailable(REQUEST))
    );
    assert_eq!(
        store.read_claim_ids_by_source(REPLY).await.unwrap(),
        [DECISION]
    );
    assert_eq!(
        store.read_segment_ids_by_source(REPLY).await.unwrap(),
        [DESIGN]
    );
    assert_eq!(
        store.read_segment_ids_by_claim(DECISION).await.unwrap(),
        [DESIGN]
    );
}

// 연결 대상의 조회 장애가 발생하면 일부 결과만 반환하지 않고 기준 원문이나 주장의 ID로 오류를 보고한다.
#[tokio::test]
async fn reverse_read_failures_identify_the_lookup_key() {
    let mut store = fixture();
    store.set_claim_error(ClaimReadError::StorageFailure(REQUEST));
    store.set_segment_error(SegmentReadError::StorageFailure(EVALUATION));

    assert_eq!(
        store.read_claim_ids_by_source(REPLY).await,
        Err(SourceReadError::StorageFailure(REPLY))
    );
    assert_eq!(
        store.read_segment_ids_by_source(REPLY).await,
        Err(SourceReadError::StorageFailure(REPLY))
    );
    assert_eq!(
        store.read_segment_ids_by_claim(DECISION).await,
        Err(ClaimReadError::StorageFailure(DECISION))
    );
}
