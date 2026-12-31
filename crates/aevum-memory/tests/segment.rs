use std::time::SystemTime;

use aevum_memory::{
    Claim, ClaimAct, ClaimId, ClaimSource, ClaimSourceRole, Segment, SegmentClaim,
    SegmentClaimRole, SegmentContentError, SegmentError, SegmentId, SegmentState,
    SegmentStateError, SourceId, Speaker,
};

fn open_segment() -> Segment {
    Segment::new(
        SegmentId::new(1),
        "검색 방식 비교",
        SourceId::new(1),
        SegmentClaim::new(ClaimId::new(1), SegmentClaimRole::Evidence),
    )
    .unwrap()
}

fn segment_with_progress_and_question() -> Segment {
    let mut segment = open_segment();
    segment
        .update_progress(Some("품질을 비교함".into()))
        .unwrap();
    segment
        .update_open_question(Some("비용은 얼마인가?".into()))
        .unwrap();
    segment
}

// 목표와 첫 원문, 첫 주장을 지정하면 진행 상황과 남은 질문이 없는 열린 구간이 생성된다.
#[test]
fn new_segment_starts_open_with_its_goal_source_and_claim() {
    let id = SegmentId::new(1);
    let source = SourceId::new(42);
    let claim = SegmentClaim::new(ClaimId::new(7), SegmentClaimRole::Context);
    let segment = Segment::new(id, "검색 방식 비교", source, claim).unwrap();

    assert_eq!(segment.id(), id);
    assert_eq!(segment.state(), SegmentState::Open);
    assert_eq!(segment.goal(), "검색 방식 비교");
    assert_eq!(segment.sources(), &[source]);
    assert_eq!(segment.claims(), &[claim]);
    assert_eq!(segment.claims()[0].claim_id(), ClaimId::new(7));
    assert_eq!(segment.claims()[0].role(), SegmentClaimRole::Context);
    assert_eq!(segment.progress(), None);
    assert_eq!(segment.open_question(), None);
}

// 목표가 비어 있거나 공백뿐이면 구간 생성이 실패하고 내용 오류 중 빈 목표로 분류된다.
#[test]
fn new_segment_rejects_blank_goals() {
    let claim = SegmentClaim::new(ClaimId::new(42), SegmentClaimRole::Evidence);

    for goal in ["", " ", "\t\n\u{3000}"] {
        let result = Segment::new(SegmentId::new(1), goal, SourceId::new(1), claim);
        assert_eq!(
            result,
            Err(SegmentError::Content(SegmentContentError::EmptyGoal))
        );
    }
}

// 여러 구간이 원문과 주장을 공유해도 각 구간별 원문 순서와 주장 순서, 역할이 유지된다.
#[test]
fn segments_share_sources_and_claims_with_independent_order_and_roles() {
    let mut comparison = open_segment();
    let shared_source = SourceId::new(7);
    let shared_claim = ClaimId::new(18);
    let context = SegmentClaim::new(shared_claim, SegmentClaimRole::Context);
    let counterexample = SegmentClaim::new(shared_claim, SegmentClaimRole::Counterexample);
    let mut cost = Segment::new(
        SegmentId::new(2),
        "검색 비용 검토",
        shared_source,
        counterexample,
    )
    .unwrap();
    let first = comparison.claims()[0];

    comparison.add_claim(context).unwrap();
    comparison.add_source(shared_source).unwrap();
    cost.add_source(SourceId::new(1)).unwrap();
    cost.add_claim(first).unwrap();

    assert_eq!(comparison.sources(), &[SourceId::new(1), shared_source]);
    assert_eq!(cost.sources(), &[shared_source, SourceId::new(1)]);
    assert_eq!(comparison.claims(), &[first, context]);
    assert_eq!(cost.claims(), &[counterexample, first]);
    assert_eq!(comparison.claims()[1].role(), SegmentClaimRole::Context);
    assert_eq!(cost.claims()[0].role(), SegmentClaimRole::Counterexample);
}

// 구간 밖의 원문을 근거로 삼은 주장을 추가해도 해당 원문은 직접 추가할 때만 구간에 속한다.
#[test]
fn adding_a_claim_does_not_add_its_evidence_sources() {
    let mut segment = open_segment();
    let external = SourceId::new(42);
    let claim = Claim::new(
        ClaimId::new(2),
        Speaker::User,
        ClaimAct::Decision,
        "검색 비용도 비교한다.",
        vec![ClaimSource::new(external, ClaimSourceRole::Required)],
        None,
        SystemTime::UNIX_EPOCH,
    )
    .unwrap();
    let reference = SegmentClaim::new(claim.id(), SegmentClaimRole::Evidence);
    let first = segment.claims()[0];

    segment.add_claim(reference).unwrap();
    assert_eq!(segment.claims(), &[first, reference]);
    assert_eq!(segment.sources(), &[SourceId::new(1)]);

    segment.add_source(external).unwrap();
    assert_eq!(segment.sources(), &[SourceId::new(1), external]);
    assert_eq!(segment.claims(), &[first, reference]);
}

// 같은 원문을 다시 추가하면 원문 식별자를 담은 중복 오류를 반환하고 구간을 보존한다.
#[test]
fn duplicate_source_ids_leave_the_segment_unchanged() {
    let mut segment = open_segment();
    let source = SourceId::new(7);
    segment.add_source(source).unwrap();
    let before = segment.clone();

    assert_eq!(
        segment.add_source(source),
        Err(SegmentContentError::DuplicateSource(source).into())
    );
    assert_eq!(segment, before);
}

// 같은 주장을 다시 추가하면 역할에 관계없이 중복 식별자를 담은 내용 오류를 반환하고 구간을 보존한다.
#[test]
fn duplicate_claim_ids_leave_the_segment_unchanged() {
    let mut segment = open_segment();
    let second = SegmentClaim::new(ClaimId::new(7), SegmentClaimRole::Context);
    segment.add_claim(second).unwrap();
    let before = segment.clone();

    for duplicate in [
        segment.claims()[0],
        SegmentClaim::new(second.claim_id(), SegmentClaimRole::Evidence),
    ] {
        assert_eq!(
            segment.add_claim(duplicate),
            Err(SegmentError::Content(SegmentContentError::DuplicateClaim(
                duplicate.claim_id()
            )))
        );
        assert_eq!(segment, before);
    }
}

// 진행 상황과 남은 질문을 독립적으로 갱신한 뒤 모두 지우면 구간이 초기 상태로 돌아간다.
#[test]
fn progress_and_open_question_can_be_replaced_and_cleared_independently() {
    let mut segment = open_segment();
    let initial = segment.clone();
    segment
        .update_progress(Some("비교 기준을 정함".into()))
        .unwrap();
    segment
        .update_open_question(Some("검색 품질은 어떤가?".into()))
        .unwrap();
    assert_eq!(segment.progress(), Some("비교 기준을 정함"));

    segment
        .update_progress(Some("검색 품질을 비교함".into()))
        .unwrap();
    assert_eq!(segment.open_question(), Some("검색 품질은 어떤가?"));
    segment
        .update_open_question(Some("검색 비용은 얼마인가?".into()))
        .unwrap();
    assert_eq!(segment.progress(), Some("검색 품질을 비교함"));
    assert_eq!(segment.open_question(), Some("검색 비용은 얼마인가?"));

    let mut resolved = segment.clone();
    resolved.update_open_question(None).unwrap();
    assert_eq!(resolved.open_question(), None);
    assert_eq!(resolved.progress(), Some("검색 품질을 비교함"));

    segment.update_progress(None).unwrap();
    assert_eq!(segment.progress(), None);
    assert_eq!(segment.open_question(), Some("검색 비용은 얼마인가?"));
    segment.update_open_question(None).unwrap();
    assert_eq!(segment, initial);
}

// 같은 진행 상황과 남은 질문을 다시 기록하면 구간 전체가 그대로 유지된다.
#[test]
fn repeated_updates_leave_the_segment_unchanged() {
    let mut segment = segment_with_progress_and_question();
    let before = segment.clone();

    segment
        .update_progress(before.progress().map(str::to_owned))
        .unwrap();
    segment
        .update_open_question(before.open_question().map(str::to_owned))
        .unwrap();

    assert_eq!(segment, before);
}

// 진행 상황이나 남은 질문이 비어 있거나 공백뿐이면 항목별 내용 오류를 반환하고 이전 내용을 보존한다.
#[test]
fn blank_updates_leave_the_segment_unchanged() {
    let mut segment = open_segment();
    segment
        .update_progress(Some("검색 품질을 비교함".into()))
        .unwrap();
    segment
        .update_open_question(Some("검색 비용은 얼마인가?".into()))
        .unwrap();
    let before = segment.clone();

    for text in ["", " ", "\t\n\u{3000}"] {
        assert_eq!(
            segment.update_progress(Some(text.into())),
            Err(SegmentError::Content(SegmentContentError::EmptyProgress))
        );
        assert_eq!(segment, before);
        assert_eq!(
            segment.update_open_question(Some(text.into())),
            Err(SegmentError::Content(
                SegmentContentError::EmptyOpenQuestion
            ))
        );
        assert_eq!(segment, before);
    }
}

// 열린 구간에 확인 발화의 원문만 추가해도 기존 주장과 열린 상태가 유지되고 진행 상황을 갱신할 수 있다.
#[test]
fn adding_a_source_alone_keeps_the_segment_open() {
    let mut segment = open_segment();
    let original = segment.claims()[0];
    let clarification = SourceId::new(2);

    segment.add_source(clarification).unwrap();

    assert_eq!(segment.state(), SegmentState::Open);
    assert_eq!(segment.sources(), &[SourceId::new(1), clarification]);
    assert_eq!(segment.claims(), &[original]);
    segment
        .update_progress(Some("비교 대상을 확인함".into()))
        .unwrap();
    assert_eq!(segment.progress(), Some("비교 대상을 확인함"));
}

// 질문이 남은 열린 구간을 닫으면 상태만 닫힘으로 바뀌고 진행 상황과 질문, 원문과 주장은 유지된다.
#[test]
fn closing_preserves_progress_and_the_open_question() {
    let mut segment = segment_with_progress_and_question();
    let before = segment.clone();

    segment.close().unwrap();

    assert_eq!(segment.state(), SegmentState::Closed);
    assert_eq!(segment.progress(), before.progress());
    assert_eq!(segment.open_question(), before.open_question());
    assert_eq!(segment.sources(), before.sources());
    assert_eq!(segment.claims(), before.claims());
}

// 닫힌 구간을 다시 닫으면 상태 전이 오류가 발생하고 구간이 그대로 유지된다.
#[test]
fn closing_a_closed_segment_preserves_the_segment() {
    let mut segment = segment_with_progress_and_question();
    segment.close().unwrap();
    let before = segment.clone();

    assert_eq!(
        segment.close(),
        Err(SegmentError::State(SegmentStateError::InvalidTransition {
            from: SegmentState::Closed,
            to: SegmentState::Closed,
        }))
    );
    assert_eq!(segment, before);
}

// 닫힌 구간에 원문이나 주장을 추가하거나 내용을 갱신하면 편집 불가 오류를 반환하고 기존 내용을 보존한다.
#[test]
fn closed_segments_reject_content_changes() {
    let mut segment = segment_with_progress_and_question();
    segment.close().unwrap();
    let before = segment.clone();
    let error = Err(SegmentError::State(SegmentStateError::NotEditable(
        SegmentState::Closed,
    )));
    let claim = SegmentClaim::new(ClaimId::new(2), SegmentClaimRole::Context);

    assert_eq!(segment.add_source(SourceId::new(2)), error);
    assert_eq!(segment.add_claim(claim), error);
    assert_eq!(segment.update_progress(Some("비용을 확인함".into())), error);
    assert_eq!(segment.update_open_question(None), error);
    assert_eq!(segment, before);
}
