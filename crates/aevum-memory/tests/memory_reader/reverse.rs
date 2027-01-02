//! 여러 원문이나 주장에서 한 단계 역참조한 결과와 각 후보의 입력 경로를 검증한다.

use std::{
    num::NonZeroUsize,
    time::{Duration, UNIX_EPOCH},
};

use aevum_memory::{
    ClaimAct, ClaimId, ClaimReadError, ClaimReader, ReverseSearchError, ReverseSearchHit,
    SearchFilter, SearchHit, SegmentReadError, SegmentState, SourceId, SourceReadError,
    SourceReader, Speaker, search_claims_by_sources, search_segments_by_claims,
    search_segments_by_sources,
};

use super::{
    DECISION, DESIGN, EVALUATION, FOLLOW_UP, PROPOSAL, REPLY, REQUEST, fixture,
    store::{Batch, InMemoryStore},
};

const CURRENT: SourceId = SourceId::new(100);

fn expected<Id, InputId>(
    id: Id,
    rank: usize,
    input_ids: Vec<InputId>,
) -> ReverseSearchHit<Id, InputId> {
    ReverseSearchHit {
        hit: SearchHit {
            id,
            rank: NonZeroUsize::new(rank).unwrap(),
            score: None,
        },
        input_ids,
    }
}

// 원문을 중복 입력해도 주장은 첫 발견 순서로 한 번만 조회하고 필수 근거와 참고 원문을 입력 순서대로 남긴다.
#[tokio::test]
async fn claims_preserve_all_distinct_input_sources() {
    let store = fixture();
    let filter = SearchFilter::new(CURRENT);
    let inputs = [FOLLOW_UP, REPLY, REPLY, PROPOSAL, FOLLOW_UP];
    let hits = search_claims_by_sources(&store, &inputs, &filter, 10)
        .await
        .unwrap();
    assert_eq!(
        hits,
        [
            expected(REQUEST, 1, vec![FOLLOW_UP, REPLY]),
            expected(DECISION, 2, vec![REPLY, PROPOSAL]),
        ]
    );
    assert_eq!(
        store.take_batches(),
        [Batch::Claims(vec![REQUEST, DECISION])]
    );
}

// 원문 하나에 연결된 주장을 저장소가 역순으로 반환해도 ID 오름차순으로 정렬한 뒤 한도를 적용한다.
#[tokio::test]
async fn targets_of_one_input_are_ordered_by_id_before_limit() {
    let original = fixture();
    let store = InMemoryStore::new(
        [
            original.read_source(PROPOSAL).await.unwrap(),
            original.read_source(REPLY).await.unwrap(),
            original.read_source(FOLLOW_UP).await.unwrap(),
        ],
        [
            original.read_claim(REQUEST).await.unwrap(),
            original.read_claim(DECISION).await.unwrap(),
        ],
        [],
    );
    let filter = SearchFilter::new(CURRENT);
    let hits = search_claims_by_sources(&store, &[REPLY, PROPOSAL], &filter, 1)
        .await
        .unwrap();
    assert_eq!(hits, [expected(DECISION, 1, vec![REPLY, PROPOSAL])]);
}

// 구간 밖의 비서 원문이 사용자 결정의 근거라면 사용자 주장 검색에 포함하고 구간 검색에서는 제외한다.
#[tokio::test]
async fn claim_speaker_and_segment_membership_are_independent() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.speaker = Some(Speaker::User);
    let claims = search_claims_by_sources(&store, &[PROPOSAL], &filter, 3)
        .await
        .unwrap();
    assert_eq!(claims, [expected(DECISION, 1, vec![PROPOSAL])]);

    filter.speaker = None;
    let segments = search_segments_by_sources(&store, &[PROPOSAL], &filter, 3)
        .await
        .unwrap();
    assert!(segments.is_empty());
    assert_eq!(store.take_batches(), [Batch::Claims(vec![DECISION])]);
}

// 주장 유형과 기록 시각을 통과한 후보부터 순위를 매기고 한도가 1이어도 뒤쪽 원문의 경로를 보존한다.
#[tokio::test]
async fn claim_filters_precede_limit_without_truncating_paths() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.claim_acts = vec![ClaimAct::Request];
    let inputs = [REPLY, FOLLOW_UP];
    let hits = search_claims_by_sources(&store, &inputs, &filter, 1)
        .await
        .unwrap();
    assert_eq!(hits, [expected(REQUEST, 1, inputs.to_vec())]);

    filter.known_at = Some(UNIX_EPOCH + Duration::from_secs(2));
    let hits = search_claims_by_sources(&store, &inputs, &filter, 1)
        .await
        .unwrap();
    assert!(hits.is_empty());
}

// 두 구간이 원문을 공유하면 직접 소속된 원문만 경로에 남기고 완료 구간도 기본 결과에 포함한다.
#[tokio::test]
async fn segments_preserve_only_direct_input_sources_in_both_states() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    let inputs = [PROPOSAL, REPLY, FOLLOW_UP, REPLY];
    let hits = search_segments_by_sources(&store, &inputs, &filter, 3)
        .await
        .unwrap();
    assert_eq!(
        hits,
        [
            expected(DESIGN, 1, vec![REPLY]),
            expected(EVALUATION, 2, vec![REPLY, FOLLOW_UP]),
        ]
    );
    assert_eq!(
        store.take_batches(),
        [Batch::Segments(vec![DESIGN, EVALUATION])]
    );

    filter.segment_state = Some(SegmentState::Open);
    let hits = search_segments_by_sources(&store, &inputs, &filter, 1)
        .await
        .unwrap();
    assert_eq!(hits, [expected(EVALUATION, 1, vec![REPLY, FOLLOW_UP])]);
}

// 구간에 같은 주장이 서로 다른 역할로 연결돼도 역할에 관계없이 모든 입력 주장을 한 번씩 보존한다.
#[tokio::test]
async fn segments_preserve_shared_claims_in_input_order() {
    let store = fixture();
    let filter = SearchFilter::new(CURRENT);
    let inputs = [REQUEST, REQUEST, DECISION];
    let hits = search_segments_by_claims(&store, &inputs, &filter, 3)
        .await
        .unwrap();
    assert_eq!(
        hits,
        [
            expected(EVALUATION, 1, vec![REQUEST, DECISION]),
            expected(DESIGN, 2, vec![DECISION]),
        ]
    );
    assert_eq!(
        store.take_batches(),
        [Batch::Segments(vec![EVALUATION, DESIGN])]
    );
}

// 주장으로 구간을 찾을 때 구간 밖의 근거만 화자 조건을 만족하면 제외하고 직접 소속된 원문이 맞으면 포함한다.
#[tokio::test]
async fn segments_by_claims_check_their_own_members() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.speaker = Some(Speaker::Assistant);
    let hits = search_segments_by_claims(&store, &[DECISION], &filter, 2)
        .await
        .unwrap();
    assert!(hits.is_empty());
    assert_eq!(
        store.take_batches(),
        [
            Batch::Segments(vec![DESIGN, EVALUATION]),
            Batch::Sources(vec![REPLY, FOLLOW_UP]),
        ]
    );

    filter.speaker = Some(Speaker::User);
    filter.segment_state = Some(SegmentState::Closed);
    let hits = search_segments_by_claims(&store, &[REQUEST, DECISION], &filter, 1)
        .await
        .unwrap();
    assert_eq!(hits, [expected(DESIGN, 1, vec![DECISION])]);
}

// 입력 범위를 벗어난 원문과 현재 발화는 경로에서 제외하고 조건에 맞는 다른 입력이 없는 후보는 반환하지 않는다.
#[tokio::test]
async fn source_scope_filters_paths_before_expansion() {
    let mut store = fixture();
    store.set_source_error(SourceReadError::StorageFailure(PROPOSAL));
    let mut filter = SearchFilter::new(PROPOSAL);
    filter.said_at = Some(UNIX_EPOCH + Duration::from_secs(3)..UNIX_EPOCH + Duration::from_secs(4));
    let inputs = [PROPOSAL, REPLY, FOLLOW_UP, REPLY];
    let claims = search_claims_by_sources(&store, &inputs, &filter, 2)
        .await
        .unwrap();
    let segments = search_segments_by_sources(&store, &inputs, &filter, 2)
        .await
        .unwrap();
    assert_eq!(claims, [expected(REQUEST, 1, vec![FOLLOW_UP])]);
    assert_eq!(segments, [expected(EVALUATION, 1, vec![FOLLOW_UP])]);
    assert_eq!(
        store.take_batches(),
        [
            Batch::Sources(vec![REPLY, FOLLOW_UP]),
            Batch::Claims(vec![REQUEST]),
            Batch::Sources(vec![REPLY, FOLLOW_UP]),
            Batch::Segments(vec![EVALUATION]),
        ]
    );
}

// 입력하지 않은 원문만 시각 조건에 맞으면 해당 원문을 공유하는 주장과 구간도 후보에 넣지 않는다.
#[tokio::test]
async fn other_sources_cannot_qualify_an_input_path() {
    let store = fixture();
    let mut filter = SearchFilter::new(CURRENT);
    filter.said_at = Some(UNIX_EPOCH + Duration::from_secs(2)..UNIX_EPOCH + Duration::from_secs(3));
    let claims = search_claims_by_sources(&store, &[FOLLOW_UP], &filter, 2)
        .await
        .unwrap();
    let segments = search_segments_by_sources(&store, &[FOLLOW_UP], &filter, 2)
        .await
        .unwrap();
    assert!(claims.is_empty());
    assert!(segments.is_empty());
    assert_eq!(
        store.take_batches(),
        [
            Batch::Sources(vec![FOLLOW_UP]),
            Batch::Sources(vec![FOLLOW_UP]),
        ]
    );
}

// 빈 입력과 현재 원문만 있는 입력, 0건 제한은 역참조나 일괄 조회 없이 빈 목록을 반환한다.
#[tokio::test]
async fn empty_inputs_and_zero_limits_skip_reads() {
    let store = InMemoryStore::default();
    let mut filter = SearchFilter::new(CURRENT);
    filter.thread_id = Some("search".into());
    for (sources, claims, limit) in [
        (vec![], vec![], 3),
        (vec![CURRENT], vec![], 3),
        (vec![REPLY], vec![REQUEST], 0),
    ] {
        assert!(
            search_claims_by_sources(&store, &sources, &filter, limit)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            search_segments_by_sources(&store, &sources, &filter, limit)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            search_segments_by_claims(&store, &claims, &filter, limit)
                .await
                .unwrap()
                .is_empty()
        );
    }
    assert!(store.take_batches().is_empty());
}

// 한도를 채운 뒤에도 남은 입력이 누락되거나 조회에 실패하면 해당 ID의 오류를 반환하고 부분 결과를 버린다.
#[tokio::test]
async fn later_input_errors_abort_all_three_searches() {
    let mut store = fixture();
    let filter = SearchFilter::new(CURRENT);
    let missing = ClaimId::new(99);
    let error = SourceReadError::StorageFailure(FOLLOW_UP);
    store.set_source_error(error);
    assert_eq!(
        search_claims_by_sources(&store, &[REPLY, FOLLOW_UP], &filter, 1).await,
        Err(ReverseSearchError::Source(error))
    );
    assert_eq!(
        search_segments_by_sources(&store, &[REPLY, FOLLOW_UP], &filter, 1).await,
        Err(ReverseSearchError::Source(error))
    );
    assert_eq!(
        search_segments_by_claims(&store, &[DECISION, missing], &filter, 1).await,
        Err(ReverseSearchError::Claim(ClaimReadError::Unavailable(
            missing
        )))
    );
    assert!(store.take_batches().is_empty());
}

// 역참조 색인이 누락된 구간을 가리키면 기준 원문이나 주장의 ID를 담은 저장소 오류가 전달된다.
#[tokio::test]
async fn broken_segment_links_preserve_the_lookup_key() {
    let mut store = fixture();
    store.set_segment_error(SegmentReadError::Unavailable(EVALUATION));
    let filter = SearchFilter::new(CURRENT);
    assert_eq!(
        search_segments_by_sources(&store, &[REPLY], &filter, 1).await,
        Err(ReverseSearchError::Source(SourceReadError::StorageFailure(
            REPLY
        )))
    );
    assert_eq!(
        search_segments_by_claims(&store, &[DECISION], &filter, 1).await,
        Err(ReverseSearchError::Claim(ClaimReadError::StorageFailure(
            DECISION
        )))
    );
}
