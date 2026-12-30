use aevum_memory::{
    SegmentId, SegmentRelation, SegmentRelationError, SegmentRelationEvidence, SegmentRelationKind,
    SpanId,
};

fn pair(from: u64, to: u64) -> SegmentRelationEvidence {
    SegmentRelationEvidence::new(SpanId::new(from), SpanId::new(to))
}

fn reference_with_evidence(first: SegmentRelationEvidence) -> SegmentRelation {
    SegmentRelation::new(
        SegmentId::new(3),
        SegmentId::new(1),
        SegmentRelationKind::References,
        first,
    )
    .unwrap()
}

// 논의를 이어가거나 참조하는 관계를 만들면 관계의 방향과 종류, 첫 구절 쌍의 방향이 유지된다.
#[test]
fn new_relation_preserves_direction_kind_and_first_evidence() {
    let from = SegmentId::new(3);
    let to = SegmentId::new(1);
    let evidence = pair(31, 11);

    for kind in [
        SegmentRelationKind::Continues,
        SegmentRelationKind::References,
    ] {
        let relation = SegmentRelation::new(from, to, kind, evidence).unwrap();

        assert_eq!(relation.from(), from);
        assert_eq!(relation.to(), to);
        assert_eq!(relation.kind(), kind);
        assert_eq!(relation.evidence(), &[evidence]);
        assert_eq!(relation.evidence()[0].from_span_id(), SpanId::new(31));
        assert_eq!(relation.evidence()[0].to_span_id(), SpanId::new(11));
    }
}

// 출발점과 도착점이 같으면 두 종류의 관계 모두 해당 구간의 자기 참조 오류를 반환한다.
#[test]
fn both_relation_kinds_reject_self_reference() {
    let id = SegmentId::new(5);

    for kind in [
        SegmentRelationKind::Continues,
        SegmentRelationKind::References,
    ] {
        assert_eq!(
            SegmentRelation::new(id, id, kind, pair(51, 52)),
            Err(SegmentRelationError::SelfReference(id))
        );
    }
}

// 서로 다른 구간이 같은 구절을 공유하면 양쪽에 같은 구절을 지정해도 관계가 생성된다.
#[test]
fn distinct_segments_can_share_the_same_span_at_both_ends() {
    let shared = pair(7, 7);
    let relation = reference_with_evidence(shared);

    assert_eq!(relation.evidence(), &[shared]);
}

// 같은 두 구간에서 근거만 달라지면 관계 키가 같고 방향이나 종류가 달라지면 키가 다르다.
#[test]
fn relation_key_distinguishes_direction_and_kind_but_ignores_evidence() {
    let from = SegmentId::new(3);
    let to = SegmentId::new(1);
    let kind = SegmentRelationKind::References;
    let evidence = pair(31, 11);
    let reference = SegmentRelation::new(from, to, kind, evidence).unwrap();
    let another = SegmentRelation::new(from, to, kind, pair(32, 12)).unwrap();
    let reverse = SegmentRelation::new(to, from, kind, pair(11, 31)).unwrap();
    let continuation =
        SegmentRelation::new(from, to, SegmentRelationKind::Continues, evidence).unwrap();

    assert_eq!(reference.key(), (from, to, kind));
    assert_eq!(reference.key(), another.key());
    assert_ne!(reference.key(), reverse.key());
    assert_ne!(reference.key(), continuation.key());
}

// 출발 구절이나 도착 구절을 공유하는 쌍을 추가하면 관계 키가 유지되고 각 쌍은 추가 순서대로 남는다.
#[test]
fn adding_evidence_preserves_key_and_insertion_order() {
    let first = pair(31, 11);
    let second = pair(31, 12);
    let third = pair(33, 12);
    let mut relation = reference_with_evidence(first);
    let key = relation.key();

    relation.add_evidence(second).unwrap();
    relation.add_evidence(third).unwrap();

    assert_eq!(relation.key(), key);
    assert_eq!(relation.evidence(), &[first, second, third]);
}

// 두 구절의 방향을 바꿔 추가하면 별개의 근거로 저장하고 지정한 방향의 쌍만 제거한다.
#[test]
fn evidence_distinguishes_reversed_pairs() {
    let forward = pair(31, 11);
    let reverse = pair(11, 31);
    let mut relation = reference_with_evidence(forward);

    relation.add_evidence(reverse).unwrap();
    assert_eq!(relation.evidence(), &[forward, reverse]);
    assert_eq!(relation.remove_evidence(reverse), Ok(true));
    assert_eq!(relation.evidence(), &[forward]);
}

// 첫 구절 쌍이나 나중에 추가한 쌍을 다시 연결하면 중복 오류를 반환하고 관계를 변경하지 않는다.
#[test]
fn duplicate_evidence_leaves_the_relation_unchanged() {
    let first = pair(31, 11);
    let second = pair(31, 12);
    let mut relation = reference_with_evidence(first);
    relation.add_evidence(second).unwrap();
    let before = relation.clone();

    for evidence in [first, second] {
        assert_eq!(
            relation.add_evidence(evidence),
            Err(SegmentRelationError::DuplicateEvidence(evidence))
        );
        assert_eq!(relation, before);
    }
}

// 이어짐과 참조 관계가 같은 구절 쌍을 공유해도 한쪽에서 제거한 쌍은 다른 쪽에 남는다.
#[test]
fn shared_evidence_is_managed_per_relation() {
    let first = pair(31, 11);
    let shared = pair(32, 12);
    let mut reference = reference_with_evidence(first);
    let mut continuation = SegmentRelation::new(
        reference.from(),
        reference.to(),
        SegmentRelationKind::Continues,
        pair(33, 13),
    )
    .unwrap();

    reference.add_evidence(shared).unwrap();
    continuation.add_evidence(shared).unwrap();
    assert_eq!(reference.remove_evidence(shared), Ok(true));

    assert_eq!(reference.evidence(), &[first]);
    assert_eq!(continuation.evidence(), &[pair(33, 13), shared]);
}

// 중간 쌍을 제거해도 한쪽 구절을 공유하는 쌍의 순서와 관계 키가 유지되고 제거한 쌍은 맨 뒤에 다시 추가할 수 있다.
#[test]
fn removing_evidence_preserves_order_and_allows_readding_it() {
    let first = pair(31, 11);
    let second = pair(31, 12);
    let third = pair(33, 12);
    let mut relation = reference_with_evidence(first);
    let key = relation.key();
    relation.add_evidence(second).unwrap();
    relation.add_evidence(third).unwrap();

    assert_eq!(relation.remove_evidence(second), Ok(true));
    assert_eq!(relation.evidence(), &[first, third]);
    assert_eq!(relation.key(), key);
    assert_eq!(relation.remove_evidence(second), Ok(false));

    relation.add_evidence(second).unwrap();
    assert_eq!(relation.evidence(), &[first, third, second]);
}

// 근거가 하나일 때 한쪽 구절만 일치하는 쌍을 제거하면 거짓을 반환하고 관계를 유지한다.
#[test]
fn removing_unrelated_evidence_is_a_no_op() {
    let mut relation = reference_with_evidence(pair(31, 11));
    let before = relation.clone();

    assert_eq!(relation.remove_evidence(pair(31, 12)), Ok(false));
    assert_eq!(relation.remove_evidence(pair(32, 11)), Ok(false));
    assert_eq!(relation, before);
}

// 첫 구절 쌍을 제거한 뒤 남은 쌍까지 제거하려 하면 마지막 근거 오류를 반환하고 관계를 유지한다.
#[test]
fn removing_the_last_evidence_is_rejected() {
    let first = pair(31, 11);
    let last = pair(32, 12);
    let mut relation = reference_with_evidence(first);
    relation.add_evidence(last).unwrap();
    assert_eq!(relation.remove_evidence(first), Ok(true));
    let before = relation.clone();

    assert_eq!(
        relation.remove_evidence(last),
        Err(SegmentRelationError::LastEvidence(last))
    );
    assert_eq!(relation, before);
    assert_eq!(relation.evidence(), &[last]);
}
