use aevum_memory::{
    Segment, SegmentError, SegmentId, SegmentSpan, SegmentSpanRole, SegmentState, SpanId,
};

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

// 임시 또는 열린 구간을 만들면 식별자, 상태, 목표, 첫 구절이 유지되고 진행 상황과 남은 질문은 없다.
#[test]
fn new_segment_preserves_its_goal_and_first_span() {
    for (id, state, goal, role) in [
        (
            1,
            SegmentState::Pending,
            "선택 대상 확인",
            SegmentSpanRole::Context,
        ),
        (
            2,
            SegmentState::Open,
            "검색 방식 비교",
            SegmentSpanRole::Evidence,
        ),
    ] {
        let id = SegmentId::new(id);
        let first_span = SegmentSpan::new(SpanId::new(42), role);
        let segment = Segment::new(id, state, goal, first_span).unwrap();

        assert_eq!(segment.id(), id);
        assert_eq!(segment.state(), state);
        assert_eq!(segment.goal(), goal);
        assert_eq!(segment.spans(), &[first_span]);
        assert_eq!(segment.progress(), None);
        assert_eq!(segment.open_question(), None);
    }
}

// 목표가 비어 있거나 공백뿐이면 임시 구간과 열린 구간 모두 빈 목표 오류를 반환한다.
#[test]
fn new_segment_rejects_blank_goals() {
    let first_span = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);

    for state in [SegmentState::Pending, SegmentState::Open] {
        for goal in ["", " ", "\t\n\u{3000}"] {
            let result = Segment::new(SegmentId::new(1), state, goal, first_span);
            assert_eq!(result, Err(SegmentError::EmptyGoal));
        }
    }
}

// 닫히거나 교체된 상태로 구간을 시작하면 지정한 상태가 초기 상태 오류에 담긴다.
#[test]
fn new_segment_rejects_closed_and_superseded_states() {
    let first_span = SegmentSpan::new(SpanId::new(42), SegmentSpanRole::Evidence);

    for state in [SegmentState::Closed, SegmentState::Superseded] {
        let result = Segment::new(SegmentId::new(1), state, "검색 방식 비교", first_span);
        assert_eq!(result, Err(SegmentError::InvalidInitialState(state)));
    }
}
