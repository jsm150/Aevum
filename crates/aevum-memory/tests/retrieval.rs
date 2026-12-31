//! 결과 목록별 순위와 원문, 주장, 구간의 공통 필터를 검증한다.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aevum_memory::{
    Claim, ClaimAct, ClaimId, ClaimSource, ClaimSourceRole, SearchFilter, Segment, SegmentClaim,
    SegmentClaimRole, SegmentId, SegmentState, Source, SourceId, SourceMetadata, Speaker, Validity,
    rank_claims, rank_segments, rank_sources,
};

const CURRENT: SourceId = SourceId::new(10);

fn time(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn source(seq: u64, thread: &str, speaker: Speaker) -> Source {
    Source::new(
        SourceId::new(seq),
        speaker,
        "검색 방식",
        SourceMetadata {
            thread_id: thread.into(),
            seq,
            said_at: time(seq),
        },
    )
}

fn claim(
    id: u64,
    evidence: SourceId,
    speaker: Speaker,
    act: ClaimAct,
    validity: Option<Validity>,
) -> Claim {
    Claim::new(
        ClaimId::new(id),
        speaker,
        act,
        "혼합 검색 사용",
        vec![ClaimSource::new(evidence, ClaimSourceRole::Required)],
        validity,
        time(8),
    )
    .unwrap()
}

fn segment(id: u64, member: SourceId) -> Segment {
    Segment::new(
        SegmentId::new(id),
        "검색 방식 결정",
        member,
        SegmentClaim::new(ClaimId::new(1), SegmentClaimRole::Evidence),
    )
    .unwrap()
}

// 같은 원문이 여러 결과 목록에 있으면 목록마다 순위와 원점수를 독립적으로 유지한다.
#[test]
fn each_list_has_its_own_order_and_scores() {
    let first = source(1, "a", Speaker::User);
    let second = source(2, "a", Speaker::User);
    let filter = SearchFilter::new(CURRENT);
    let left = rank_sources([(&first, Some(5.0)), (&second, Some(4.0))], &filter, 2);
    let right = rank_sources([(&second, Some(0.7)), (&first, Some(0.4))], &filter, 2);

    assert_eq!(left[0].id, first.id());
    assert_eq!(right[1].id, first.id());
    assert_eq!((left[0].rank.get(), left[0].score), (1, Some(5.0)));
    assert_eq!((right[1].rank.get(), right[1].score), (2, Some(0.4)));
}

// 현재 발화와 중복을 먼저 빼고 첫 등장 순서대로 한도만큼 빈 순위 없이 반환한다.
#[test]
fn filtering_and_deduplication_precede_the_result_limit() {
    let current = source(10, "a", Speaker::User);
    let a = source(1, "a", Speaker::User);
    let b = source(2, "b", Speaker::Assistant);
    let c = source(3, "a", Speaker::User);
    let candidates = [
        (&current, Some(1.0)),
        (&b, Some(0.9)),
        (&b, Some(0.8)),
        (&a, Some(0.7)),
        (&c, Some(0.6)),
    ];
    let hits = rank_sources(candidates, &SearchFilter::new(CURRENT), 2);

    assert_eq!(hits.len(), 2);
    assert_eq!(
        (hits[0].id, hits[0].rank.get(), hits[0].score),
        (b.id(), 1, Some(0.9))
    );
    assert_eq!(
        (hits[1].id, hits[1].rank.get(), hits[1].score),
        (a.id(), 2, Some(0.7))
    );
}

// 빈 후보 목록이나 0건 제한은 결과가 없고 원점수가 없는 후보끼리는 입력 순서를 유지한다.
#[test]
fn empty_limits_and_unscored_candidates_preserve_list_semantics() {
    let a = source(1, "a", Speaker::User);
    let b = source(2, "a", Speaker::User);
    let filter = SearchFilter::new(CURRENT);
    let candidates = [(&b, None), (&a, None)];
    assert!(rank_sources(candidates, &filter, 0).is_empty());
    assert!(rank_sources([], &filter, 2).is_empty());
    let hits = rank_sources(candidates, &filter, 2);
    assert_eq!(
        hits.iter().map(|hit| hit.id).collect::<Vec<_>>(),
        [b.id(), a.id()]
    );
    assert!(hits.iter().all(|hit| hit.score.is_none()));
}

// 스레드와 화자를 제한하면 발화 구간의 시작은 포함하고 끝과 지식 기준 시각 이후의 발화는 제외한다.
#[test]
fn source_filters_combine_thread_speaker_and_time_boundaries() {
    let mut filter = SearchFilter::new(CURRENT);
    filter.thread_id = Some("a".into());
    filter.speaker = Some(Speaker::User);
    filter.said_at = Some(time(2)..time(6));
    assert!(!filter.matches_source(&source(1, "a", Speaker::User)));
    assert!(filter.matches_source(&source(2, "a", Speaker::User)));
    assert!(!filter.matches_source(&source(3, "b", Speaker::User)));
    assert!(!filter.matches_source(&source(3, "a", Speaker::Assistant)));
    assert!(!filter.matches_source(&source(6, "a", Speaker::User)));
    filter.known_at = Some(time(4));
    assert!(filter.matches_source(&source(4, "a", Speaker::User)));
    assert!(!filter.matches_source(&source(5, "a", Speaker::User)));
}

// 주장의 화자와 발화 유형을 판정하고 스레드 범위는 근거 원문에서 확인해 같은 근거를 쓴 주장도 구별한다.
#[test]
fn claims_use_their_own_speaker_and_act_and_the_evidence_thread() {
    let original = source(1, "a", Speaker::Assistant);
    let decision = claim(1, original.id(), Speaker::User, ClaimAct::Decision, None);
    let proposal = claim(2, original.id(), Speaker::User, ClaimAct::Proposal, None);
    let other = claim(
        3,
        original.id(),
        Speaker::Assistant,
        ClaimAct::Decision,
        None,
    );
    let correction = claim(4, original.id(), Speaker::User, ClaimAct::Correction, None);
    let mut filter = SearchFilter::new(CURRENT);
    filter.speaker = Some(Speaker::User);
    filter.claim_acts = vec![ClaimAct::Decision, ClaimAct::Correction];
    filter.thread_id = Some("a".into());
    let candidates = [
        (&proposal, None),
        (&other, None),
        (&decision, None),
        (&correction, None),
    ];
    let lookup = |id| (id == original.id()).then_some(&original);

    let hits = rank_claims(candidates, lookup, &filter, 3);
    assert_eq!(
        hits.iter().map(|hit| hit.id).collect::<Vec<_>>(),
        [decision.id(), correction.id()]
    );
    assert_eq!(hits[0].rank.get(), 1);
    assert!(rank_claims(candidates, |_| None, &filter, 3).is_empty());
    filter.thread_id = Some("b".into());
    assert!(rank_claims(candidates, lookup, &filter, 3).is_empty());
}

// 소급 적용된 주장은 기록 시각부터 검색할 수 있고 적용 기간의 시작은 포함하되 끝은 제외한다.
#[test]
fn claim_recording_cutoff_is_independent_of_effective_time() {
    let original = source(3, "a", Speaker::User);
    let period = Validity::new(time(5), Some(time(12))).unwrap();
    let decision = claim(
        1,
        original.id(),
        Speaker::User,
        ClaimAct::Decision,
        Some(period),
    );
    let mut filter = SearchFilter::new(CURRENT);
    for (at, known_at, expected) in [
        (5, 7, false),
        (5, 8, true),
        (4, 8, false),
        (11, 8, true),
        (12, 8, false),
    ] {
        filter.at = Some(time(at));
        filter.known_at = Some(time(known_at));
        assert_eq!(
            filter.matches_claim(&decision, |_| Some(&original)),
            expected
        );
    }
}

// 적용 기간이 알려지지 않은 주장은 시점 검증 후보로 남기고 원문 발화 시각을 적용 시작으로 간주하지 않는다.
#[test]
fn unknown_validity_keeps_the_claim_as_a_candidate() {
    let original = source(3, "a", Speaker::User);
    let decision = claim(1, original.id(), Speaker::User, ClaimAct::Decision, None);
    let mut filter = SearchFilter::new(CURRENT);
    filter.at = Some(time(1));
    assert!(filter.matches_claim(&decision, |_| None));
}

// 구간의 완료 여부를 지정하지 않으면 두 상태의 입력 순서를 보존하고 지정한 경우에만 제한한다.
#[test]
fn completion_is_an_explicit_filter_and_never_a_ranking_signal() {
    let mut completed = segment(1, SourceId::new(1));
    completed.close().unwrap();
    let pending = segment(2, SourceId::new(1));
    let candidates = [(&completed, None), (&pending, None)];
    let mut filter = SearchFilter::new(CURRENT);
    let hits = rank_segments(candidates, |_| None, &filter, 2);
    assert_eq!(
        hits.iter().map(|hit| hit.id).collect::<Vec<_>>(),
        [completed.id(), pending.id()]
    );

    for (state, expected) in [
        (SegmentState::Open, pending.id()),
        (SegmentState::Closed, completed.id()),
    ] {
        filter.segment_state = Some(state);
        let hits = rank_segments(candidates, |_| None, &filter, 2);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].id, hits[0].rank.get()), (expected, 1));
    }
}

// 구간의 서로 다른 원문이 각각 조건 하나만 충족하거나 구간 밖 근거만 일치하면 해당 구간을 제외한다.
#[test]
fn segment_scope_requires_a_single_matching_member_source() {
    let assistant = source(1, "a", Speaker::Assistant);
    let other_thread = source(2, "b", Speaker::User);
    let external = source(3, "a", Speaker::User);
    let decision = claim(1, external.id(), Speaker::User, ClaimAct::Decision, None);
    let originals = [&assistant, &other_thread, &external];
    let lookup = |id| originals.iter().copied().find(|s| s.id() == id);
    let mut group = segment(1, assistant.id());
    group.add_source(other_thread.id()).unwrap();
    let mut filter = SearchFilter::new(CURRENT);
    filter.thread_id = Some("a".into());
    filter.speaker = Some(Speaker::User);

    assert!(filter.matches_claim(&decision, lookup));
    assert!(!filter.matches_segment(&group, lookup));
    group.add_source(external.id()).unwrap();
    assert!(filter.matches_segment(&group, lookup));
    filter.said_at = Some(time(1)..time(3));
    assert!(!filter.matches_segment(&group, lookup));
}

// 현재 발화만 가리키는 주장과 구간은 제외하고 별도 소속 원문이 있는 구간은 유지한다.
#[test]
fn current_source_cannot_be_the_only_link_for_a_search_candidate() {
    let decision = claim(1, CURRENT, Speaker::User, ClaimAct::Decision, None);
    let mut group = segment(1, CURRENT);
    let filter = SearchFilter::new(CURRENT);
    assert!(!filter.matches_claim(&decision, |_| None));
    assert!(!filter.matches_segment(&group, |_| None));
    group.add_source(SourceId::new(2)).unwrap();
    assert!(filter.matches_segment(&group, |_| None));
}
