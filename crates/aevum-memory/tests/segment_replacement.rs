use aevum_memory::{
    ClaimId, MergeSpec, Segment, SegmentClaim, SegmentClaimRole, SegmentContentError, SegmentError,
    SegmentId, SegmentReplacementError, SegmentState, SourceId, SplitPart,
};

fn evidence(id: u64) -> SegmentClaim {
    SegmentClaim::new(ClaimId::new(id), SegmentClaimRole::Evidence)
}

fn segment(id: u64, sources: &[u64], claims: &[u64]) -> Segment {
    let mut result = Segment::new(
        SegmentId::new(id),
        "검색 방식 검토",
        SourceId::new(sources[0]),
        evidence(claims[0]),
    )
    .unwrap();
    for &id in &sources[1..] {
        result.add_source(SourceId::new(id)).unwrap();
    }
    for &id in &claims[1..] {
        result.add_claim(evidence(id)).unwrap();
    }
    result
}

fn part(id: u64, sources: &[u64], claims: &[u64]) -> SplitPart {
    SplitPart {
        id: SegmentId::new(id),
        goal: "검색 품질 검토".into(),
        sources: sources.iter().copied().map(SourceId::new).collect(),
        claims: claims.iter().copied().map(evidence).collect(),
    }
}

fn merge_spec(id: u64) -> MergeSpec {
    MergeSpec {
        id: SegmentId::new(id),
        goal: "검색 방식 비교".into(),
        role_overrides: Default::default(),
    }
}

// 원문과 주장을 서로 다른 개수로 나누어 분할한 뒤 순서대로 병합하면 두 목록이 모두 복원된다.
#[test]
fn merging_disjoint_parts_in_order_restores_the_original_sources_and_claims() {
    let original = segment(1, &[11, 12, 13], &[21, 22, 23]);

    let parts = original
        .split(vec![part(2, &[11], &[21, 22]), part(3, &[12, 13], &[23])])
        .unwrap();
    assert_eq!(parts[0].sources(), &[SourceId::new(11)]);
    assert_eq!(parts[0].claims(), &[evidence(21), evidence(22)]);
    assert_eq!(parts[1].sources(), &[SourceId::new(12), SourceId::new(13)]);
    assert_eq!(parts[1].claims(), &[evidence(23)]);

    let merged = Segment::merge(&parts, merge_spec(4)).unwrap();
    assert_eq!(merged.sources(), original.sources());
    assert_eq!(merged.claims(), original.claims());
}

// 한 발화의 두 주장을 별도 구간에 배정하면 원문만 공유하고 병합 시 각 주장과 원문이 한 번씩 남는다.
#[test]
fn split_can_share_a_single_source_without_sharing_its_claims() {
    let original = segment(1, &[52], &[17, 18]);
    let parts = original
        .split(vec![part(2, &[52], &[17]), part(3, &[52], &[18])])
        .unwrap();

    assert_eq!(parts[0].sources(), original.sources());
    assert_eq!(parts[1].sources(), original.sources());
    assert_eq!(parts[0].claims(), &[evidence(17)]);
    assert_eq!(parts[1].claims(), &[evidence(18)]);

    let merged = Segment::merge(&parts, merge_spec(4)).unwrap();
    assert_eq!(merged.sources(), original.sources());
    assert_eq!(merged.claims(), original.claims());
}

// 열린 구간이나 닫힌 구간을 분할하면 원본은 유지되고 원문과 공유 주장이 지정한 순서와 역할로 배정된다.
#[test]
fn split_creates_open_segments_in_part_order_without_inheriting_progress() {
    let mut open = segment(1, &[11, 12], &[21, 22, 23]);
    open.update_progress(Some("품질 비교 완료".into())).unwrap();
    open.update_open_question(Some("비용은?".into())).unwrap();
    let mut closed = open.clone();
    closed.close().unwrap();
    let shared = SegmentClaim::new(ClaimId::new(21), SegmentClaimRole::Context);
    let parts = vec![
        part(3, &[12], &[22, 21]),
        SplitPart {
            id: SegmentId::new(2),
            goal: "검색 비용 검토".into(),
            sources: vec![SourceId::new(11)],
            claims: vec![shared, evidence(23)],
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
            assert_eq!(result.sources(), part.sources);
            assert_eq!(result.claims(), part.claims);
            assert_eq!(result.state(), SegmentState::Open);
            assert_eq!(result.progress(), None);
            assert_eq!(result.open_question(), None);
        }
    }
}

// 세 구간을 병합하면 원문과 주장은 각각 처음 나타난 위치에 한 번만 남고 진행 상황과 질문은 초기화된다.
#[test]
fn merge_keeps_first_seen_order_for_each_list_and_preserves_the_inputs() {
    let original = segment(1, &[11, 12, 13], &[21, 22, 23, 24]);
    let mut parts = original
        .split(vec![
            part(3, &[13, 12], &[23, 21]),
            part(2, &[13], &[22, 23]),
            part(4, &[11, 12], &[24, 21]),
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
        merged.sources(),
        &[SourceId::new(13), SourceId::new(12), SourceId::new(11)]
    );
    assert_eq!(
        merged.claims(),
        &[evidence(23), evidence(21), evidence(22), evidence(24)]
    );
    assert_eq!(merged.state(), SegmentState::Open);
    assert_eq!(merged.progress(), None);
    assert_eq!(merged.open_question(), None);
}

// 분할 결과가 둘 미만이거나 병합 대상이 둘 미만이면 각 작업에 해당하는 구간 수 오류를 반환한다.
#[test]
fn split_and_merge_require_multiple_parts() {
    let original = segment(1, &[11], &[21]);
    for count in 0..=1 {
        assert_eq!(
            original.split(vec![part(2, &[11], &[21]); count]),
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
    let original = segment(1, &[11], &[21]);
    for id in [1, 2] {
        assert_eq!(
            original.split(vec![part(2, &[11], &[21]), part(id, &[11], &[21])]),
            Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(id)).into())
        );
    }
}

// 같은 구간을 두 번 병합하거나 입력 구간의 ID를 결과에 재사용하면 중복된 구간 ID를 반환한다.
#[test]
fn merge_rejects_duplicate_and_reused_ids() {
    let inputs = [segment(1, &[11], &[21]), segment(2, &[12], &[22])];
    assert_eq!(
        Segment::merge(&inputs, merge_spec(2)),
        Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(2)).into())
    );
    assert_eq!(
        Segment::merge(
            &[segment(1, &[11], &[21]), segment(1, &[12], &[22])],
            merge_spec(3)
        ),
        Err(SegmentReplacementError::DuplicateSegment(SegmentId::new(1)).into())
    );
}

// 후속 목표가 공백뿐이면 분할과 병합 모두 일반 구간 생성과 같은 빈 목표 오류를 반환한다.
#[test]
fn split_and_merge_reject_blank_goals() {
    let inputs = [segment(1, &[11], &[21]), segment(2, &[12], &[22])];
    let mut invalid = part(4, &[11], &[21]);
    invalid.goal = " \t".into();
    assert_eq!(
        inputs[0].split(vec![part(3, &[11], &[21]), invalid]),
        Err(SegmentContentError::EmptyGoal.into())
    );

    let mut spec = merge_spec(3);
    spec.goal.clear();
    assert_eq!(
        Segment::merge(&inputs, spec),
        Err(SegmentContentError::EmptyGoal.into())
    );
}

// 원문이나 주장이 하나도 없는 분할 결과가 있으면 비어 있는 목록과 해당 구간 ID를 구분해 거부한다.
#[test]
fn split_requires_a_source_and_a_claim_in_every_part() {
    let original = segment(1, &[11], &[21]);
    let id = SegmentId::new(3);
    for (invalid, error) in [
        (
            part(3, &[], &[21]),
            SegmentReplacementError::EmptyPartSources(id),
        ),
        (
            part(3, &[11], &[]),
            SegmentReplacementError::EmptyPartClaims(id),
        ),
    ] {
        assert_eq!(
            original.split(vec![part(2, &[11], &[21]), invalid]),
            Err(SegmentError::Replacement(error))
        );
    }
}

// 하나의 분할 결과에 같은 원문을 두 번 배정하면 원문 중복 오류를 반환한다.
#[test]
fn split_rejects_duplicate_sources_within_a_part() {
    let original = segment(1, &[11, 12], &[21]);
    assert_eq!(
        original.split(vec![part(2, &[11], &[21]), part(3, &[12, 12], &[21])]),
        Err(SegmentContentError::DuplicateSource(SourceId::new(12)).into())
    );
}

// 하나의 분할 결과에 같은 주장을 두 번 배정하면 역할이 달라도 주장 중복 오류를 반환한다.
#[test]
fn split_rejects_duplicate_claims_within_a_part() {
    let original = segment(1, &[11], &[21, 22]);
    let mut duplicate = part(3, &[11], &[22]);
    duplicate.claims.push(SegmentClaim::new(
        ClaimId::new(22),
        SegmentClaimRole::Context,
    ));
    assert_eq!(
        original.split(vec![part(2, &[11], &[21]), duplicate]),
        Err(SegmentContentError::DuplicateClaim(ClaimId::new(22)).into())
    );
}

// 원문과 주장 중 하나라도 누락되거나 외부 항목이 섞이면 해당 식별자를 반환하고 원본을 보존한다.
#[test]
fn split_requires_the_original_sets_of_sources_and_claims_independently() {
    let original = segment(1, &[11, 13, 12], &[21, 23, 22]);
    let before = original.clone();
    for (second, error) in [
        (
            part(3, &[11], &[22, 23]),
            SegmentReplacementError::MissingSource(SourceId::new(13)),
        ),
        (
            part(3, &[12, 13, 14], &[22, 23]),
            SegmentReplacementError::UnexpectedSource(SourceId::new(14)),
        ),
        (
            part(3, &[12, 13], &[21]),
            SegmentReplacementError::MissingClaim(ClaimId::new(23)),
        ),
        (
            part(3, &[12, 13], &[22, 23, 24]),
            SegmentReplacementError::UnexpectedClaim(ClaimId::new(24)),
        ),
    ] {
        assert_eq!(
            original.split(vec![part(2, &[11], &[21]), second]),
            Err(SegmentError::Replacement(error))
        );
        assert_eq!(original, before);
    }
}

// 주장 역할이 충돌하면 병합을 거부하고, 역할을 지정하면 해당 주장만 지정한 역할로 한 번 포함한다.
#[test]
fn merge_requires_an_explicit_role_for_conflicting_claims() {
    let mut other = segment(2, &[12], &[22]);
    let shared = ClaimId::new(21);
    other
        .add_claim(SegmentClaim::new(shared, SegmentClaimRole::Context))
        .unwrap();
    let inputs = [segment(1, &[11], &[21]), other, segment(3, &[11], &[21])];
    let before = inputs.clone();

    assert_eq!(
        Segment::merge(&inputs, merge_spec(4)),
        Err(SegmentReplacementError::ConflictingClaimRole(shared).into())
    );
    let mut spec = merge_spec(4);
    spec.role_overrides
        .insert(shared, SegmentClaimRole::Counterexample);
    let merged = Segment::merge(&inputs, spec).unwrap();

    assert_eq!(merged.sources(), &[SourceId::new(11), SourceId::new(12)]);
    assert_eq!(
        merged.claims(),
        &[
            SegmentClaim::new(shared, SegmentClaimRole::Counterexample),
            evidence(22)
        ]
    );
    assert_eq!(inputs, before);
}

// 병합 대상에 없는 주장의 역할을 지정하면 해당 주장 ID를 담은 오류를 반환한다.
#[test]
fn merge_rejects_role_overrides_for_unknown_claims() {
    let inputs = [segment(1, &[11], &[21]), segment(2, &[12], &[22])];
    let mut spec = merge_spec(3);
    spec.role_overrides
        .insert(ClaimId::new(23), SegmentClaimRole::Context);
    assert_eq!(
        Segment::merge(&inputs, spec),
        Err(SegmentReplacementError::UnexpectedClaim(ClaimId::new(23)).into())
    );
}
