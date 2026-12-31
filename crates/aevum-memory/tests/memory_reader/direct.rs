//! 직접 참조 검색이 읽는 ID와 원문, 주장, 구간의 결과를 검증한다.

use std::time::{Duration, UNIX_EPOCH};

use aevum_memory::{
    ClaimAct, ClaimId, ClaimReadError, DirectSearchError, SearchFilter, SearchHit, SegmentId,
    SegmentReadError, SegmentState, SourceId, SourceReadError, Speaker, search_claims_by_id,
    search_segments_by_id, search_sources_by_id,
};

use super::{
    DECISION, DESIGN, EVALUATION, FOLLOW_UP, PROPOSAL, REPLY, REQUEST, fixture, store::Batch,
};

const CURRENT: SourceId = SourceId::new(100);

fn ids<Id: Copy>(hits: &[SearchHit<Id>]) -> Vec<Id> {
    hits.iter().map(|hit| hit.id).collect()
}

// 원문을 반복 참조해도 현재 발화와 중복을 조회 전에 빼고 첫 등장 순서로 점수 없이 순위를 매긴다.
#[tokio::test]
async fn sources_follow_reference_order_without_reading_the_current_source() {
    let mut store = fixture();
    store.set_source_error(SourceReadError::StorageFailure(FOLLOW_UP));
    let filter = SearchFilter::new(FOLLOW_UP);
    let hits = search_sources_by_id(
        &store,
        &[FOLLOW_UP, REPLY, REPLY, PROPOSAL, FOLLOW_UP],
        &filter,
        2,
    )
    .await
    .unwrap();

    assert_eq!(
        store.take_batches(),
        [Batch::Sources(vec![REPLY, PROPOSAL])]
    );
    assert_eq!(ids(&hits), [REPLY, PROPOSAL]);
    assert_eq!(hits[0].rank.get(), 1);
    assert_eq!(hits[1].rank.get(), 2);
    assert!(hits.iter().all(|hit| hit.score.is_none()));
}

// 화자 조건과 일치하지 않는 원문을 제외한 뒤 입력 순서대로 결과 한도를 적용한다.
#[tokio::test]
async fn source_limit_applies_after_filtering() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.speaker = Some(Speaker::User);

    let hits = search_sources_by_id(&store, &[PROPOSAL, FOLLOW_UP, REPLY], &filter, 1)
        .await
        .unwrap();

    assert_eq!(ids(&hits), [FOLLOW_UP]);
    assert_eq!(hits[0].rank.get(), 1);
}

// 직접 참조한 ID가 하나라도 누락되면 먼저 찾은 결과가 한도에 도달했어도 누락된 ID의 오류를 반환한다.
#[tokio::test]
async fn missing_direct_references_fail_the_entire_search() {
    let store = fixture();
    let filter = SearchFilter::new(CURRENT);
    let source = SourceId::new(77);
    let claim = ClaimId::new(77);
    let segment = SegmentId::new(77);

    assert_eq!(
        search_sources_by_id(&store, &[REPLY, source], &filter, 1).await,
        Err(DirectSearchError::Source(SourceReadError::Unavailable(
            source
        )))
    );
    assert_eq!(
        search_claims_by_id(&store, &[REQUEST, claim], &filter, 1).await,
        Err(DirectSearchError::Claim(ClaimReadError::Unavailable(claim)))
    );
    assert_eq!(
        search_segments_by_id(&store, &[DESIGN, segment], &filter, 1).await,
        Err(DirectSearchError::Segment(SegmentReadError::Unavailable(
            segment
        )))
    );
}

// 주장과 구간을 반복 참조해도 요청한 ID만 첫 등장 순서로 한 번씩 조회하고 반환한다.
#[tokio::test]
async fn direct_claims_and_segments_keep_the_first_occurrence() {
    let store = fixture();
    let filter = SearchFilter::new(CURRENT);

    let claims = search_claims_by_id(&store, &[REQUEST, DECISION, REQUEST], &filter, 2)
        .await
        .unwrap();
    let segments = search_segments_by_id(&store, &[EVALUATION, DESIGN, DESIGN], &filter, 2)
        .await
        .unwrap();

    assert_eq!(ids(&claims), [REQUEST, DECISION]);
    assert_eq!(ids(&segments), [EVALUATION, DESIGN]);
    assert_eq!(
        store.take_batches(),
        [
            Batch::Claims(vec![REQUEST, DECISION]),
            Batch::Segments(vec![EVALUATION, DESIGN]),
        ]
    );
}

// 주장 자체의 화자와 유형만 제한하면 근거 원문을 읽지 않고 조건에 맞는 주장부터 순위를 매긴다.
#[tokio::test]
async fn claim_fields_do_not_require_source_reads() {
    let mut store = fixture();
    store.set_source_error(SourceReadError::StorageFailure(PROPOSAL));
    let mut filter = SearchFilter::new(CURRENT);
    filter.speaker = Some(Speaker::User);
    filter.claim_acts = vec![ClaimAct::Decision];

    let hits = search_claims_by_id(&store, &[REQUEST, DECISION], &filter, 1)
        .await
        .unwrap();
    assert_eq!(ids(&hits), [DECISION]);
    assert_eq!(hits[0].rank.get(), 1);
    assert_eq!(hits[0].score, None);
    assert_eq!(
        store.take_batches(),
        [Batch::Claims(vec![REQUEST, DECISION])]
    );
}

// 두 주장이 근거를 공유하면 원문을 한 번에 중복 없이 읽고 발화 시각이 일치하는 주장만 남긴다.
#[tokio::test]
async fn claim_scope_reads_shared_evidence_once() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.said_at = Some(UNIX_EPOCH..UNIX_EPOCH + Duration::from_secs(2));
    filter.speaker = Some(Speaker::User);
    let hits = search_claims_by_id(&store, &[REQUEST, DECISION], &filter, 2)
        .await
        .unwrap();

    assert_eq!(ids(&hits), [DECISION]);
    assert_eq!(
        store.take_batches(),
        [
            Batch::Claims(vec![REQUEST, DECISION]),
            Batch::Sources(vec![FOLLOW_UP, REPLY, PROPOSAL]),
        ]
    );
}

// 완료 여부를 지정하지 않으면 두 상태를 입력 순서로 반환하고 지정하면 해당 구간의 소속 원문만 조회한다.
#[tokio::test]
async fn segment_scope_uses_members_of_eligible_segments_only() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    let requested = [DESIGN, EVALUATION];
    let hits = search_segments_by_id(&store, &requested, &filter, 2)
        .await
        .unwrap();
    assert_eq!(ids(&hits), requested);
    assert!(hits.iter().all(|hit| hit.score.is_none()));
    assert_eq!(store.take_batches(), [Batch::Segments(requested.to_vec())]);

    filter.segment_state = Some(SegmentState::Closed);
    filter.speaker = Some(Speaker::Assistant);
    let hits = search_segments_by_id(&store, &requested, &filter, 2)
        .await
        .unwrap();
    assert!(hits.is_empty());
    assert_eq!(
        store.take_batches(),
        [
            Batch::Segments(requested.to_vec()),
            Batch::Sources(vec![REPLY]),
        ]
    );
}

// 현재 발화와 자체 조건에서 탈락한 주장의 근거를 빼고 범위를 확인할 원문만 조회한다.
#[tokio::test]
async fn claim_scope_skips_excluded_evidence_before_loading() {
    let store = fixture();
    let mut filter = SearchFilter::new(REPLY);
    filter.thread_id = Some("search".into());
    filter.claim_acts = vec![ClaimAct::Request];
    let hits = search_claims_by_id(&store, &[DECISION, REQUEST], &filter, 1)
        .await
        .unwrap();
    assert_eq!(ids(&hits), [REQUEST]);
    assert_eq!(
        store.take_batches(),
        [
            Batch::Claims(vec![DECISION, REQUEST]),
            Batch::Sources(vec![FOLLOW_UP]),
        ]
    );
}

// 필터에 필요한 근거나 소속 원문이 누락되면 다른 연결이 조건을 충족해도 원문 ID와 함께 실패한다.
#[tokio::test]
async fn missing_linked_sources_fail_the_entire_search() {
    let mut store = fixture();
    let error = SourceReadError::Unavailable(REPLY);
    store.set_source_error(error);
    let mut filter = SearchFilter::new(CURRENT);
    filter.thread_id = Some("search".into());

    assert_eq!(
        search_claims_by_id(&store, &[DECISION], &filter, 1).await,
        Err(DirectSearchError::Source(error))
    );
    assert_eq!(
        search_segments_by_id(&store, &[EVALUATION], &filter, 1).await,
        Err(DirectSearchError::Source(error))
    );
}

// 직접 참조한 대상의 조회에 장애가 발생하면 이미 찾은 후보가 있어도 해당 모델과 ID의 오류를 반환한다.
#[tokio::test]
async fn direct_storage_failures_abort_the_search() {
    let mut store = fixture();
    let filter = SearchFilter::new(CURRENT);
    let source_error = SourceReadError::StorageFailure(REPLY);
    let claim_error = ClaimReadError::StorageFailure(REQUEST);
    let segment_error = SegmentReadError::StorageFailure(EVALUATION);
    store.set_source_error(source_error);
    store.set_claim_error(claim_error);
    store.set_segment_error(segment_error);

    assert_eq!(
        search_sources_by_id(&store, &[PROPOSAL, REPLY], &filter, 2).await,
        Err(DirectSearchError::Source(source_error))
    );
    assert_eq!(
        search_claims_by_id(&store, &[DECISION, REQUEST], &filter, 2).await,
        Err(DirectSearchError::Claim(claim_error))
    );
    assert_eq!(
        search_segments_by_id(&store, &[DESIGN, EVALUATION], &filter, 2).await,
        Err(DirectSearchError::Segment(segment_error))
    );
}

// 주장과 구간의 범위 판정에 필요한 원문을 조회하다 장애가 발생하면 원문 ID를 포함한 오류를 반환한다.
#[tokio::test]
async fn linked_source_failures_preserve_the_source_id() {
    let mut store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.thread_id = Some("search".into());
    let error = SourceReadError::StorageFailure(REPLY);
    store.set_source_error(error);

    assert_eq!(
        search_claims_by_id(&store, &[DECISION], &filter, 1).await,
        Err(DirectSearchError::Source(error))
    );
    assert_eq!(
        search_segments_by_id(&store, &[DESIGN], &filter, 1).await,
        Err(DirectSearchError::Source(error))
    );
}

// 빈 입력, 현재 발화만 있는 원문 목록, 0건 제한은 저장소에 요청하지 않고 빈 결과를 반환한다.
#[tokio::test]
async fn empty_searches_skip_storage() {
    let store = fixture();
    let filter = SearchFilter::new(CURRENT);
    for (sources, claims, segments, limit) in [
        (vec![], vec![], vec![], 3),
        (
            vec![REPLY],
            vec![ClaimId::new(90)],
            vec![SegmentId::new(91)],
            0,
        ),
        (vec![CURRENT], vec![], vec![], 1),
    ] {
        let sources = search_sources_by_id(&store, &sources, &filter, limit)
            .await
            .unwrap();
        let claims = search_claims_by_id(&store, &claims, &filter, limit)
            .await
            .unwrap();
        let segments = search_segments_by_id(&store, &segments, &filter, limit)
            .await
            .unwrap();
        assert!(sources.is_empty());
        assert!(claims.is_empty());
        assert!(segments.is_empty());
    }
    assert!(store.take_batches().is_empty());
}
