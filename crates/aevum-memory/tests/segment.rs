use aevum_memory::{
    Segment, SegmentError, SegmentId, SegmentSpan, SegmentSpanRole, SegmentState, SpanId,
};

fn segment_with_span(span: SegmentSpan) -> Segment {
    Segment::new(SegmentId::new(1), "검색 방식 비교", span).unwrap()
}

fn segment_with_progress_and_question() -> Segment {
    let first = SegmentSpan::new(SpanId::new(1), SegmentSpanRole::Evidence);
    let mut segment = segment_with_span(first);
    segment
        .update_progress(Some("품질을 비교함".into()))
        .unwrap();
    segment
        .update_open_question(Some("비용은 얼마인가?".into()))
        .unwrap();
    segment
}

// 같은 구절을 여러 역할로 참조하면 각 참조에 구절 식별자와 지정한 역할이 그대로 남는다.
#[test]
fn segment_spans_preserve_their_roles_for_a_shared_span() {
    let span_id = SpanId::new(42);
    let evidence = SegmentSpan::new(span_id, SegmentSpanRole::Evidence);
    let context = SegmentSpan::new(span_id, SegmentSpanRole::Context);
    let counterexample = SegmentSpan::new(span_id, SegmentSpanRole::Counterexample);

    for reference in [evidence, context, counterexample] {
        assert_eq!(reference.span_id(), span_id);
    }
    assert_eq!(evidence.role(), SegmentSpanRole::Evidence);
    assert_eq!(context.role(), SegmentSpanRole::Context);
    assert_eq!(counterexample.role(), SegmentSpanRole::Counterexample);
}

// 목표와 첫 구절로 구간을 만들면 열린 상태로 시작하고 진행 상황과 남은 질문은 없다.
#[test]
fn new_segment_starts_open_with_its_goal_and_first_span() {
    let id = SegmentId::new(1);
    let first_span = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);
    let segment = Segment::new(id, "검색 방식 비교", first_span).unwrap();

    assert_eq!(segment.id(), id);
    assert_eq!(segment.state(), SegmentState::Open);
    assert_eq!(segment.goal(), "검색 방식 비교");
    assert_eq!(segment.spans(), &[first_span]);
    assert_eq!(segment.progress(), None);
    assert_eq!(segment.open_question(), None);
}

// 목표가 비어 있거나 공백뿐이면 구간을 생성하지 않고 빈 목표 오류를 반환한다.
#[test]
fn new_segment_rejects_blank_goals() {
    let first_span = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);

    for goal in ["", " ", "\t\n\u{3000}"] {
        let result = Segment::new(SegmentId::new(1), goal, first_span);
        assert_eq!(result, Err(SegmentError::EmptyGoal));
    }
}

// 서로 다른 구간에 같은 구절을 다른 역할로 추가하면 각 구간의 추가 순서와 역할이 유지된다.
#[test]
fn segments_preserve_span_order_and_assign_roles_independently() {
    let first = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);
    let mut comparison = segment_with_span(first);
    let mut cost = Segment::new(SegmentId::new(2), "검색 비용 검토", first).unwrap();
    let shared_id = SpanId::new(7);
    let context = SegmentSpan::new(shared_id, SegmentSpanRole::Context);
    let counterexample = SegmentSpan::new(shared_id, SegmentSpanRole::Counterexample);
    let evidence = SegmentSpan::new(SpanId::new(18), SegmentSpanRole::Evidence);

    comparison.add_span(context).unwrap();
    cost.add_span(evidence).unwrap();
    cost.add_span(counterexample).unwrap();

    assert_eq!(comparison.spans(), &[first, context]);
    assert_eq!(cost.spans(), &[first, evidence, counterexample]);
}

// 첫 구절이나 나중에 추가한 구절을 다시 넣으면 역할에 관계없이 중복 오류가 발생하고 구간이 유지된다.
#[test]
fn duplicate_span_ids_leave_the_segment_unchanged() {
    let first = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);
    let second = SegmentSpan::new(SpanId::new(7), SegmentSpanRole::Context);
    let mut segment = segment_with_span(first);
    segment.add_span(second).unwrap();
    let before = segment.clone();

    for duplicate in [
        first,
        SegmentSpan::new(second.span_id(), SegmentSpanRole::Evidence),
    ] {
        assert_eq!(
            segment.add_span(duplicate),
            Err(SegmentError::DuplicateSpan(duplicate.span_id()))
        );
        assert_eq!(segment, before);
    }
}

// 열린 구간에서 진행 상황과 남은 질문은 독립적으로 갱신되며 두 항목을 모두 지우면 초기 내용으로 돌아간다.
#[test]
fn progress_and_open_question_can_be_replaced_and_cleared_independently() {
    let first = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);
    let mut segment = segment_with_span(first);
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

// 진행 상황이나 남은 질문에 빈 문자열 또는 공백만 전달하면 해당 항목의 오류를 반환하고 이전 내용을 보존한다.
#[test]
fn blank_updates_leave_the_segment_unchanged() {
    let first = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);
    let mut segment = segment_with_span(first);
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
            Err(SegmentError::EmptyProgress)
        );
        assert_eq!(segment, before);
        assert_eq!(
            segment.update_open_question(Some(text.into())),
            Err(SegmentError::EmptyOpenQuestion)
        );
        assert_eq!(segment, before);
    }
}

// 열린 구간에 대상을 명확히 하는 후속 구절을 추가하면 두 구절이 보존되고 열린 상태가 유지된다.
#[test]
fn adding_clarification_keeps_the_segment_open() {
    let original = SegmentSpan::new(SpanId::new(1), SegmentSpanRole::Context);
    let clarification = SegmentSpan::new(SpanId::new(2), SegmentSpanRole::Evidence);
    let mut segment = segment_with_span(original);

    segment.add_span(clarification).unwrap();

    assert_eq!(segment.state(), SegmentState::Open);
    assert_eq!(segment.spans(), &[original, clarification]);
    segment
        .update_progress(Some("비교 대상을 확인함".into()))
        .unwrap();
    assert_eq!(segment.progress(), Some("비교 대상을 확인함"));
}

// 질문이 남은 열린 구간을 닫으면 상태만 닫힘으로 바뀌고 진행 상황과 질문, 근거 구절은 유지된다.
#[test]
fn closing_preserves_progress_and_the_open_question() {
    let mut segment = segment_with_progress_and_question();
    let before = segment.clone();

    segment.close().unwrap();

    assert_eq!(segment.state(), SegmentState::Closed);
    assert_eq!(segment.progress(), before.progress());
    assert_eq!(segment.open_question(), before.open_question());
    assert_eq!(segment.spans(), before.spans());
}

// 열리거나 닫힌 구간을 교체하면 기존 식별자와 목표, 진행 상황, 질문, 근거 구절이 보존된다.
#[test]
fn superseding_preserves_the_original_segment() {
    let open = segment_with_progress_and_question();
    let mut closed = open.clone();
    closed.close().unwrap();

    for mut segment in [open, closed] {
        let before = segment.clone();
        segment.supersede().unwrap();

        assert_eq!(segment.state(), SegmentState::Superseded);
        assert_eq!(segment.id(), before.id());
        assert_eq!(segment.goal(), before.goal());
        assert_eq!(segment.progress(), before.progress());
        assert_eq!(segment.open_question(), before.open_question());
        assert_eq!(segment.spans(), before.spans());
    }
}

// 이미 닫힌 구간을 다시 닫거나 교체된 구간의 상태를 바꾸면 전이 오류를 반환하고 구간 전체가 유지된다.
#[test]
fn invalid_transitions_report_both_states_and_preserve_the_segment() {
    use SegmentState::{Closed, Superseded};

    let mut closed = segment_with_progress_and_question();
    closed.close().unwrap();
    let mut superseded = closed.clone();
    superseded.supersede().unwrap();

    for mut segment in [closed, superseded] {
        let before = segment.clone();
        let from = segment.state();
        let invalid = |to| Err(SegmentError::InvalidTransition { from, to });

        assert_eq!(segment.close(), invalid(Closed));
        if from == Superseded {
            assert_eq!(segment.supersede(), invalid(Superseded));
        }
        assert_eq!(segment, before);
    }
}

// 구간을 닫거나 교체한 뒤 구절 추가, 진행 상황 갱신, 질문 삭제를 시도하면 모두 거부되고 내용이 유지된다.
#[test]
fn closed_and_superseded_segments_reject_content_changes() {
    let mut closed = segment_with_progress_and_question();
    closed.close().unwrap();
    let mut superseded = closed.clone();
    superseded.supersede().unwrap();

    for mut segment in [closed, superseded] {
        let before = segment.clone();
        let error = Err(SegmentError::NotEditable(segment.state()));
        let span = SegmentSpan::new(SpanId::new(2), SegmentSpanRole::Context);

        assert_eq!(segment.add_span(span), error);
        assert_eq!(segment.update_progress(Some("비용을 확인함".into())), error);
        assert_eq!(segment.update_open_question(None), error);
        assert_eq!(segment, before);
    }
}
