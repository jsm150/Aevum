use aevum_memory::{
    EntityId, EntityMention, MergeSpec, Segment, SegmentContentError, SegmentError, SegmentId,
    SegmentReplacementError, SegmentSpan, SegmentSpanRole, SegmentState, SpanId, SplitPart,
};

fn evidence(id: u64) -> SegmentSpan {
    SegmentSpan::new(SpanId::new(id), SegmentSpanRole::Evidence)
}

fn segment(id: u64, spans: &[u64]) -> Segment {
    let mut result =
        Segment::new(SegmentId::new(id), "검색 방식 검토", evidence(spans[0])).unwrap();
    for &id in &spans[1..] {
        result.add_span(evidence(id)).unwrap();
    }
    result
}

fn part(id: u64, spans: &[u64]) -> SplitPart {
    SplitPart {
        id: SegmentId::new(id),
        goal: "검색 품질 검토".into(),
        spans: spans.iter().copied().map(evidence).collect(),
    }
}

fn merge_spec(id: u64) -> MergeSpec {
    MergeSpec {
        id: SegmentId::new(id),
        goal: "검색 방식 비교".into(),
        role_overrides: Default::default(),
    }
}

// 구간을 분할하고 다시 병합해도 기존 엔티티 언급은 해당 구절을 포함한 구간에서만 찾을 수 있다.
#[test]
fn entity_mention_follows_its_span_through_split_and_merge() {
    let original = segment(1, &[11, 12]);
    let mention = EntityMention::new(EntityId::new(7), SpanId::new(12));
    let contains_mention = |segment: &Segment| {
        segment
            .spans()
            .iter()
            .any(|span| span.span_id() == mention.span_id())
    };

    let parts = original
        .split(vec![part(2, &[11]), part(3, &[12])])
        .unwrap();
    assert!(!contains_mention(&parts[0]));
    assert!(contains_mention(&parts[1]));

    let merged = Segment::merge(&parts, merge_spec(4)).unwrap();
    assert!(contains_mention(&merged));
}

// 열린 구간이나 닫힌 구간을 분할하면 원본은 유지되고 지정한 순서와 역할로 새 구간들이 열린다.
#[test]
fn split_creates_open_segments_in_part_order_without_inheriting_progress() {
    let mut open = segment(1, &[11, 12, 13]);
    open.update_progress(Some("품질 비교 완료".into())).unwrap();
    open.update_open_question(Some("비용은?".into())).unwrap();
    let mut closed = open.clone();
    closed.close().unwrap();
    let shared = SegmentSpan::new(SpanId::new(11), SegmentSpanRole::Context);
    let parts = vec![
        part(3, &[12, 11]),
        SplitPart {
            id: SegmentId::new(2),
            goal: "검색 비용 검토".into(),
            spans: vec![shared, evidence(13)],
        },
    ];

    for original in [open, closed] {
        let before = original.clone();
        let results = original.split(parts.clone()).unwrap();

        assert_eq!(original, before);
        assert_eq!(results.len(), parts.len());
        for (result, part) in results.iter().zip(&parts) {
            assert_eq!(result.id(), part.id);
            assert_eq!(result.goal(), part.goal);
            assert_eq!(result.spans(), part.spans);
            assert_eq!(result.state(), SegmentState::Open);
            assert_eq!(result.progress(), None);
            assert_eq!(result.open_question(), None);
        }
    }
}

// 세 구간으로 분할한 뒤 병합하면 공유 구절은 처음 나타난 위치에 한 번만 남고 진행 상황과 질문은 초기화된다.
#[test]
fn merge_collects_unique_spans_in_first_seen_order_and_preserves_the_inputs() {
    let original = segment(1, &[11, 12, 13, 14]);
    let mut parts = original
        .split(vec![
            part(3, &[13, 11]),
            part(2, &[12, 13]),
            part(4, &[14, 11]),
        ])
        .unwrap();
    parts[1]
        .update_progress(Some("품질 비교 완료".into()))
        .unwrap();
    parts[1]
        .update_open_question(Some("비용은?".into()))
        .unwrap();
    parts[1].close().unwrap();
    let before = parts.clone();

    let merged = Segment::merge(&parts, merge_spec(5)).unwrap();

    assert_eq!(parts, before);
    assert_eq!(merged.id(), SegmentId::new(5));
    assert_eq!(merged.goal(), "검색 방식 비교");
    assert_eq!(
        merged.spans(),
        &[evidence(13), evidence(11), evidence(12), evidence(14)]
    );
    assert_eq!(merged.state(), SegmentState::Open);
    assert_eq!(merged.progress(), None);
    assert_eq!(merged.open_question(), None);
}

// 분할 결과가 둘 미만이거나 병합 대상이 둘 미만이면 각 작업에 해당하는 구간 수 오류를 반환한다.
#[test]
fn split_and_merge_require_multiple_parts() {
    let original = segment(1, &[11]);
    for count in 0..=1 {
        assert_eq!(
            original.split(vec![part(2, &[11]); count]),
            Err(SegmentError::Replacement(
                SegmentReplacementError::TooFewSuccessors
            ))
        );
        assert_eq!(
            Segment::merge(&std::slice::from_ref(&original)[..count], merge_spec(2)),
            Err(SegmentError::Replacement(
                SegmentReplacementError::TooFewPredecessors
            ))
        );
    }
}

// 분할 결과끼리 ID가 겹치거나 기존 ID를 재사용하면 중복된 구간 ID를 반환한다.
#[test]
fn split_rejects_duplicate_and_reused_ids() {
    let original = segment(1, &[11]);
    for id in [1, 2] {
        assert_eq!(
            original.split(vec![part(2, &[11]), part(id, &[11])]),
            Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(id)).into())
        );
    }
}

// 같은 구간을 두 번 병합하거나 입력 구간의 ID를 결과에 재사용하면 중복된 구간 ID를 반환한다.
#[test]
fn merge_rejects_duplicate_and_reused_ids() {
    let sources = [segment(1, &[11]), segment(2, &[12])];
    assert_eq!(
        Segment::merge(&sources, merge_spec(2)),
        Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(2)).into())
    );
    assert_eq!(
        Segment::merge(&[segment(1, &[11]), segment(1, &[12])], merge_spec(3)),
        Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(1)).into())
    );
}

// 후속 목표가 공백뿐이면 분할과 병합 모두 일반 구간 생성과 같은 빈 목표 오류를 반환한다.
#[test]
fn split_and_merge_reject_blank_goals() {
    let sources = [segment(1, &[11]), segment(2, &[12])];
    let mut invalid = part(4, &[11]);
    invalid.goal = " \t".into();
    assert_eq!(
        sources[0].split(vec![part(3, &[11]), invalid]),
        Err(SegmentContentError::EmptyGoal.into())
    );

    let mut spec = merge_spec(3);
    spec.goal.clear();
    assert_eq!(
        Segment::merge(&sources, spec),
        Err(SegmentContentError::EmptyGoal.into())
    );
}

// 원래 구절을 모두 배정해도 구절이 하나도 없는 분할 결과가 있으면 해당 구간 ID와 함께 거부한다.
#[test]
fn split_rejects_an_empty_part() {
    let original = segment(1, &[11]);
    assert_eq!(
        original.split(vec![part(2, &[11]), part(3, &[])]),
        Err(SegmentReplacementError::EmptyPart(SegmentId::new(3)).into())
    );
}

// 하나의 분할 결과에 같은 구절을 두 번 배정하면 역할이 달라도 구절 중복 오류를 반환한다.
#[test]
fn split_rejects_duplicate_spans_within_a_part() {
    let original = segment(1, &[11, 12]);
    let mut duplicate = part(3, &[12]);
    duplicate
        .spans
        .push(SegmentSpan::new(SpanId::new(12), SegmentSpanRole::Context));
    assert_eq!(
        original.split(vec![part(2, &[11]), duplicate]),
        Err(SegmentContentError::DuplicateSpan(SpanId::new(12)).into())
    );
}

// 기존 구절이 빠지거나 외부 구절이 섞이면 해당 구절 ID를 반환하고 원본 구간을 보존한다.
#[test]
fn split_requires_the_original_set_of_spans() {
    let original = segment(1, &[11, 13, 12]);
    let before = original.clone();
    for (second, error) in [
        (
            part(3, &[11]),
            SegmentReplacementError::MissingSpan(SpanId::new(13)),
        ),
        (
            part(3, &[12, 13, 14]),
            SegmentReplacementError::UnexpectedSpan(SpanId::new(14)),
        ),
    ] {
        assert_eq!(
            original.split(vec![part(2, &[11]), second]),
            Err(SegmentError::Replacement(error))
        );
        assert_eq!(original, before);
    }
}

// 구절 역할이 충돌하면 병합을 거부하고, 역할을 지정하면 해당 구절만 지정한 역할로 한 번 포함한다.
#[test]
fn merge_requires_an_explicit_role_for_conflicting_spans() {
    let mut other = segment(2, &[12]);
    let shared = SpanId::new(11);
    other
        .add_span(SegmentSpan::new(shared, SegmentSpanRole::Context))
        .unwrap();
    let sources = [segment(1, &[11]), other, segment(3, &[11])];
    let before = sources.clone();

    assert_eq!(
        Segment::merge(&sources, merge_spec(4)),
        Err(SegmentReplacementError::ConflictingSpanRole(shared).into())
    );
    let mut spec = merge_spec(4);
    spec.role_overrides
        .insert(shared, SegmentSpanRole::Counterexample);
    let merged = Segment::merge(&sources, spec).unwrap();

    assert_eq!(
        merged.spans(),
        &[
            SegmentSpan::new(shared, SegmentSpanRole::Counterexample),
            evidence(12)
        ]
    );
    assert_eq!(sources, before);
}

// 병합 대상에 없는 구절의 역할을 지정하면 해당 구절 ID를 담은 오류를 반환한다.
#[test]
fn merge_rejects_role_overrides_for_unknown_spans() {
    let mut spec = merge_spec(3);
    spec.role_overrides
        .insert(SpanId::new(13), SegmentSpanRole::Context);
    assert_eq!(
        Segment::merge(&[segment(1, &[11]), segment(2, &[12])], spec),
        Err(SegmentReplacementError::UnexpectedSpan(SpanId::new(13)).into())
    );
}
