use aevum_memory::{
    MergeSpec, Segment, SegmentId, SegmentRelation, SegmentRelationEvidence, SegmentRelationKind,
    SegmentRelationKind::{Continues, References},
    SegmentRelationReconnectError, SegmentReplacementError, SegmentSpan, SegmentSpanRole, SpanId,
    SplitPart,
};

fn span(id: u64) -> SegmentSpan {
    SegmentSpan::new(SpanId::new(id), SegmentSpanRole::Evidence)
}

fn segment(id: u64, spans: &[u64]) -> Segment {
    let mut segment = Segment::new(SegmentId::new(id), "성능 분석", span(spans[0])).unwrap();
    for &id in &spans[1..] {
        segment.add_span(span(id)).unwrap();
    }
    segment
}

fn part(id: u64, spans: &[u64]) -> SplitPart {
    SplitPart {
        id: SegmentId::new(id),
        goal: "측정 결과 검토".into(),
        spans: spans.iter().copied().map(span).collect(),
    }
}

fn merge(id: u64, originals: &[Segment]) -> Segment {
    Segment::merge(
        originals,
        MergeSpec {
            id: SegmentId::new(id),
            goal: "종합 평가".into(),
            role_overrides: Default::default(),
        },
    )
    .unwrap()
}

fn relation(
    from: u64,
    to: u64,
    kind: SegmentRelationKind,
    pairs: &[(u64, u64)],
) -> SegmentRelation {
    let mut evidence = pairs
        .iter()
        .map(|&(a, b)| SegmentRelationEvidence::new(SpanId::new(a), SpanId::new(b)));
    let mut relation = SegmentRelation::new(
        SegmentId::new(from),
        SegmentId::new(to),
        kind,
        evidence.next().unwrap(),
    )
    .unwrap();
    for pair in evidence {
        relation.add_evidence(pair).unwrap();
    }
    relation
}

// 구간을 분할하고 다시 병합하면 들어오고 나가는 관계가 각 끝의 구절을 따라 이동하고 무관한 관계는 유지된다.
#[test]
fn split_and_merge_follow_the_span_at_the_replaced_end() {
    let original = segment(1, &[11, 12]);
    let parts = original
        .split(vec![part(3, &[11]), part(4, &[12])])
        .unwrap();
    let incoming = [(21, 11), (21, 12), (23, 12)];
    let outgoing = [(12, 11), (11, 12)];
    let relations = [
        relation(2, 1, References, &incoming),
        relation(1, 5, Continues, &outgoing),
        relation(5, 2, References, &[(11, 21)]),
    ];
    let before = relations.clone();

    let split = SegmentRelation::reconnect_after_split(&relations, &original, &parts, |_, _, _| {
        panic!("후속 구간이 하나인 구절은 자동으로 연결해야 한다")
    })
    .unwrap();
    assert_eq!(
        split,
        [
            relation(2, 3, References, &[(21, 11)]),
            relation(2, 4, References, &[(21, 12), (23, 12)]),
            relation(4, 5, Continues, &[(12, 11)]),
            relation(3, 5, Continues, &[(11, 12)]),
            relations[2].clone(),
        ]
    );
    assert_eq!(relations, before);

    let merged = merge(6, &parts);
    let result = SegmentRelation::reconnect_after_merge(&split, &parts, &merged).unwrap();
    assert_eq!(
        result,
        [
            relation(2, 6, References, &incoming),
            relation(6, 5, Continues, &outgoing),
            relations[2].clone(),
        ]
    );
}

// 병합 시 같은 방향과 종류의 근거만 첫 등장 순서로 합치고 중복 쌍과 병합 구간 사이의 관계는 제거한다.
#[test]
fn merge_deduplicates_pairs_per_key_and_removes_internal_relations() {
    let originals = [segment(3, &[11, 12]), segment(4, &[12, 13])];
    let merged = merge(5, &originals);
    let relations = [
        relation(3, 4, References, &[(11, 13)]),
        relation(2, 3, References, &[(21, 12), (21, 11)]),
        relation(4, 2, References, &[(12, 21)]),
        relation(2, 4, References, &[(21, 12), (23, 13)]),
        relation(2, 3, Continues, &[(21, 12)]),
        relation(4, 3, Continues, &[(12, 12)]),
    ];
    let before = relations.clone();

    let result = SegmentRelation::reconnect_after_merge(&relations, &originals, &merged).unwrap();

    assert_eq!(
        result,
        [
            relation(2, 5, References, &[(21, 12), (21, 11), (23, 13)]),
            relation(5, 2, References, &[(12, 21)]),
            relation(2, 5, Continues, &[(21, 12)]),
        ]
    );
    assert_eq!(relations, before);
}

// 병합 대상 사이의 관계만 있으면 마지막 근거를 따로 제거할 필요 없이 빈 관계 목록을 반환한다.
#[test]
fn merging_only_internal_relations_returns_an_empty_list() {
    let originals = [segment(1, &[11]), segment(2, &[21])];
    let relations = [relation(2, 1, Continues, &[(21, 11)])];
    let merged = merge(3, &originals);

    let result = SegmentRelation::reconnect_after_merge(&relations, &originals, &merged).unwrap();

    assert!(result.is_empty());
}

// 후속 구간이 구절을 공유하면 해당 구절을 포함하는 후보만 제시하고 근거 쌍마다 선택한 구간으로 연결한다.
#[test]
fn split_resolves_a_shared_span_separately_for_each_pair() {
    let original = segment(1, &[11, 12]);
    let parts = original
        .split(vec![part(4, &[11]), part(5, &[12]), part(3, &[11])])
        .unwrap();
    let relations = [relation(2, 1, References, &[(21, 11), (22, 11), (22, 12)])];
    let mut calls = 0;

    let result = SegmentRelation::reconnect_after_split(
        &relations,
        &original,
        &parts,
        |r, pair, candidates| {
            calls += 1;
            assert_eq!(r, &relations[0]);
            assert_eq!(pair.to_span_id(), SpanId::new(11));
            assert_eq!(candidates, &[SegmentId::new(4), SegmentId::new(3)]);
            Some(if pair.from_span_id() == SpanId::new(21) {
                candidates[1]
            } else {
                candidates[0]
            })
        },
    )
    .unwrap();

    assert_eq!(calls, 2);
    assert_eq!(
        result,
        [
            relation(2, 3, References, &[(21, 11)]),
            relation(2, 4, References, &[(22, 11)]),
            relation(2, 5, References, &[(22, 12)]),
        ]
    );
}

// 출발 구절의 후보를 고르지 않거나 구절이 없는 구간을 선택하면 오류를 반환하고 기존 관계 전체를 보존한다.
#[test]
fn split_rejects_unresolved_and_invalid_choices_without_partial_changes() {
    let original = segment(1, &[11, 12]);
    let parts = original
        .split(vec![part(3, &[11]), part(4, &[11]), part(5, &[12])])
        .unwrap();
    let relations = [relation(1, 2, Continues, &[(12, 21), (11, 22)])];
    let before = relations.clone();

    let reconnect = |choice| {
        SegmentRelation::reconnect_after_split(&relations, &original, &parts, |_, _, _| choice)
    };
    assert_eq!(
        reconnect(None),
        Err(SegmentRelationReconnectError::AmbiguousSuccessor(
            SpanId::new(11)
        ))
    );
    assert_eq!(
        reconnect(Some(parts[2].id())),
        Err(SegmentRelationReconnectError::InvalidSuccessor {
            segment_id: parts[2].id(),
            span_id: SpanId::new(11),
        })
    );
    assert_eq!(relations, before);
}

// 후속 구간에 근거 구절이 누락되면 분할과 병합 모두 해당 구절을 담은 오류를 반환한다.
#[test]
fn missing_successor_rejects_the_whole_reconnection() {
    let originals = [segment(1, &[11, 12]), segment(3, &[31])];
    let parts = [segment(4, &[11]), segment(5, &[11])];
    let relations = [relation(2, 1, References, &[(21, 12)])];
    let error = SegmentRelationReconnectError::MissingSuccessor(SpanId::new(12));
    assert_eq!(
        SegmentRelation::reconnect_after_split(&relations, &originals[0], &parts, |_, _, _| None),
        Err(error)
    );
    assert_eq!(
        SegmentRelation::reconnect_after_merge(&relations, &originals, &segment(6, &[11, 31])),
        Err(error)
    );
}

// 근거가 병합 대상 중 엉뚱한 구간에 속하면 병합 결과에 그 구절이 있어도 기존 구간과 구절을 담은 오류를 반환한다.
#[test]
fn merge_checks_original_membership_before_removing_internal_relations() {
    let originals = [segment(1, &[11]), segment(2, &[21])];
    let relations = [relation(1, 2, References, &[(11, 11)])];
    assert_eq!(
        SegmentRelation::reconnect_after_merge(&relations, &originals, &merge(3, &originals)),
        Err(SegmentRelationReconnectError::MissingOriginalSpan {
            segment_id: SegmentId::new(2),
            span_id: SpanId::new(11),
        })
    );
}

// 후속 ID가 기존 출발점이나 도착점 또는 다른 후속 ID와 같으면 관계를 삭제하지 않고 중복 오류를 반환한다.
#[test]
fn reconnect_rejects_id_collisions_instead_of_dropping_edges() {
    let original = segment(1, &[11, 12]);
    let relations = [relation(2, 1, References, &[(21, 11)])];
    for id in [1, 2, 3] {
        let parts = [segment(3, &[12]), segment(id, &[11])];
        assert_eq!(
            SegmentRelation::reconnect_after_split(&relations, &original, &parts, |_, _, _| None),
            Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(id)).into())
        );
    }
}

// 분할 결과나 병합 입력의 수가 부족하거나 병합 입력의 ID가 겹치면 관계가 없어도 교체 오류를 반환한다.
#[test]
fn reconnect_validates_replacement_inputs_even_without_relations() {
    let originals = [segment(1, &[11]), segment(1, &[11])];
    let successors = [segment(2, &[11])];
    assert_eq!(
        SegmentRelation::reconnect_after_split(&[], &originals[0], &successors, |_, _, _| None),
        Err(SegmentReplacementError::TooFewSuccessors.into())
    );
    assert_eq!(
        SegmentRelation::reconnect_after_merge(&[], &originals[..1], &successors[0]),
        Err(SegmentReplacementError::TooFewPredecessors.into())
    );
    assert_eq!(
        SegmentRelation::reconnect_after_merge(&[], &originals, &successors[0]),
        Err(SegmentReplacementError::DuplicateSegment(originals[0].id()).into())
    );
}
