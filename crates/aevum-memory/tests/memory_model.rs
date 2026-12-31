//! 공개 도메인 타입을 연결해 구간의 소속 원문과 주장의 근거 원문을 구분한다.

use std::collections::HashMap;
use std::time::{Duration, UNIX_EPOCH};

use aevum_memory::{
    Claim, ClaimAct, ClaimId, ClaimSource, ClaimSourceRole, MergeSpec, Segment, SegmentClaim,
    SegmentClaimRole, SegmentId, SegmentReplacementError, Source, SourceId, SourceMetadata,
    Speaker, SplitPart,
};

fn source(seq: u64, speaker: Speaker, body: &str) -> Source {
    Source::new(
        SourceId::new(seq),
        speaker,
        body,
        SourceMetadata {
            thread_id: "aevum".into(),
            seq,
            said_at: UNIX_EPOCH + Duration::from_secs(seq),
        },
    )
}

fn claim(
    id: u64,
    speaker: Speaker,
    act: ClaimAct,
    content: &str,
    evidence: Vec<ClaimSource>,
) -> Claim {
    Claim::new(
        ClaimId::new(id),
        speaker,
        act,
        content,
        evidence,
        None,
        UNIX_EPOCH + Duration::from_secs(100),
    )
    .unwrap()
}

fn required(source: &Source) -> ClaimSource {
    ClaimSource::new(source.id(), ClaimSourceRole::Required)
}

// 내용이 같은 제안과 결정을 한 구간에서 조회하면 각 주장의 화자와 유형, 근거 발화 전체를 구별할 수 있다.
#[test]
fn segment_references_lead_to_the_original_proposal_and_acceptance() {
    let proposal_text = "설정에 다음 값을 넣을까요?\r\n  search = \"hybrid\"\n";
    let proposal = source(1, Speaker::Assistant, proposal_text);
    let reply = source(2, Speaker::User, "그걸로 하자.");
    let content = "검색 설정을 hybrid로 지정한다.";
    let proposed = claim(
        11,
        proposal.speaker(),
        ClaimAct::Proposal,
        content,
        vec![required(&proposal)],
    );
    let decided = claim(
        12,
        reply.speaker(),
        ClaimAct::Decision,
        content,
        vec![required(&proposal), required(&reply)],
    );
    let mut segment = Segment::new(
        SegmentId::new(1),
        "검색 방식 결정",
        proposal.id(),
        SegmentClaim::new(proposed.id(), SegmentClaimRole::Context),
    )
    .unwrap();
    segment.add_source(reply.id()).unwrap();
    segment
        .add_claim(SegmentClaim::new(decided.id(), SegmentClaimRole::Evidence))
        .unwrap();

    let claims = HashMap::from([(proposed.id(), proposed), (decided.id(), decided)]);
    let sources = HashMap::from([(proposal.id(), &proposal), (reply.id(), &reply)]);
    let first = &claims[&segment.claims()[0].claim_id()];
    let second = &claims[&segment.claims()[1].claim_id()];
    assert_eq!(first.content(), second.content());
    assert_eq!(
        (first.speaker(), first.act()),
        (Speaker::Assistant, ClaimAct::Proposal)
    );
    assert_eq!(
        (second.speaker(), second.act()),
        (Speaker::User, ClaimAct::Decision)
    );
    assert_eq!(first.evidence(), &[required(&proposal)]);
    let originals: Vec<_> = second
        .evidence()
        .iter()
        .map(|link| sources[&link.source_id()].body())
        .collect();
    assert_eq!(originals, [proposal_text, "그걸로 하자."]);
}

// 한 발화의 결정과 요청을 분할·병합해도 두 주장은 구별되고 구간 밖의 필수 근거는 소속 원문에 섞이지 않는다.
#[test]
fn split_and_merge_keep_distinct_claims_with_shared_external_evidence() {
    let topic = source(51, Speaker::Assistant, "Aevum의 검색 전략은 어떻게 할까요?");
    let input = source(
        52,
        Speaker::User,
        "v1에서는 PPR을 빼고 임베딩만 쓰자. 다음 버전에서는 다시 검토해.",
    );
    let evidence = [required(&topic), required(&input)];
    let decision = claim(
        17,
        input.speaker(),
        ClaimAct::Decision,
        "Aevum v1에서는 임베딩 검색만 사용한다.",
        evidence.to_vec(),
    );
    let request = claim(
        18,
        input.speaker(),
        ClaimAct::Request,
        "Aevum의 다음 버전에서 PPR 도입을 다시 검토한다.",
        evidence.to_vec(),
    );
    let current = SegmentClaim::new(decision.id(), SegmentClaimRole::Evidence);
    let next = SegmentClaim::new(request.id(), SegmentClaimRole::Evidence);
    let mut original =
        Segment::new(SegmentId::new(1), "검색 전략 검토", input.id(), current).unwrap();
    original.add_claim(next).unwrap();

    let parts = original
        .split(vec![
            SplitPart {
                id: SegmentId::new(2),
                goal: "v1 검색 전략 결정".into(),
                sources: vec![input.id()],
                claims: vec![current],
            },
            SplitPart {
                id: SegmentId::new(3),
                goal: "다음 버전의 검색 전략 검토".into(),
                sources: vec![input.id()],
                claims: vec![next],
            },
        ])
        .unwrap();
    let merged = Segment::merge(
        &parts,
        MergeSpec {
            id: SegmentId::new(4),
            goal: "버전별 검색 전략".into(),
            role_overrides: HashMap::new(),
        },
    )
    .unwrap();

    let claims = HashMap::from([(decision.id(), decision), (request.id(), request)]);
    for (segment, expected) in [
        (&parts[0], &[ClaimAct::Decision][..]),
        (&parts[1], &[ClaimAct::Request][..]),
        (&merged, &[ClaimAct::Decision, ClaimAct::Request][..]),
    ] {
        assert_eq!(segment.sources(), &[input.id()]);
        let mut acts = Vec::new();
        for link in segment.claims() {
            let claim = &claims[&link.claim_id()];
            assert_eq!(claim.evidence(), &evidence);
            acts.push(claim.act());
        }
        assert_eq!(acts, expected);
    }
}

// 구간을 병합하며 주장의 역할을 바꿔도 같은 원문이 한 주장의 문맥이자 다른 주장의 필수 근거로 남는다.
#[test]
fn merging_shared_claims_changes_only_the_segment_role() {
    let background = source(1, Speaker::User, "검색 비용이 너무 높아.");
    let choice = source(2, Speaker::User, "Aevum v1은 키워드 검색만 쓰자.");
    let confirmation = source(3, Speaker::User, "Aevum v1은 키워드 검색만 쓰는 게 맞아.");
    let evidence = [
        ClaimSource::new(background.id(), ClaimSourceRole::Context),
        required(&choice),
        ClaimSource::new(confirmation.id(), ClaimSourceRole::Corroborating),
    ];
    let decision = claim(
        11,
        choice.speaker(),
        ClaimAct::Decision,
        "Aevum v1은 키워드 검색만 사용한다.",
        evidence.to_vec(),
    );
    let cost = claim(
        12,
        background.speaker(),
        ClaimAct::Observation,
        "현재 검색 비용이 너무 높다.",
        vec![required(&background)],
    );
    let id = decision.id();
    let strategy = Segment::new(
        SegmentId::new(1),
        "v1 검색 방식 결정",
        choice.id(),
        SegmentClaim::new(id, SegmentClaimRole::Evidence),
    )
    .unwrap();
    let cost_link = SegmentClaim::new(cost.id(), SegmentClaimRole::Evidence);
    let mut review = Segment::new(
        SegmentId::new(2),
        "검색 비용 검토",
        background.id(),
        cost_link,
    )
    .unwrap();
    review
        .add_claim(SegmentClaim::new(id, SegmentClaimRole::Context))
        .unwrap();
    let inputs = [strategy, review];
    let mut spec = MergeSpec {
        id: SegmentId::new(3),
        goal: "v1 검색 비용 검토".into(),
        role_overrides: HashMap::new(),
    };
    assert_eq!(
        Segment::merge(&inputs, spec.clone()),
        Err(SegmentReplacementError::ConflictingClaimRole(id).into())
    );
    spec.role_overrides.insert(id, SegmentClaimRole::Context);
    let merged = Segment::merge(&inputs, spec).unwrap();

    assert_eq!(merged.sources(), &[choice.id(), background.id()]);
    assert_eq!(
        merged.claims(),
        &[SegmentClaim::new(id, SegmentClaimRole::Context), cost_link]
    );
    assert_eq!(inputs[0].claims()[0].role(), SegmentClaimRole::Evidence);
    let claims = HashMap::from([(id, decision), (cost.id(), cost)]);
    assert_eq!(claims[&merged.claims()[0].claim_id()].evidence(), &evidence);
    assert_eq!(
        claims[&merged.claims()[1].claim_id()].evidence(),
        &[required(&background)]
    );
}

// 모호한 응답은 원문만 추가하고 사용자가 대상을 밝힌 뒤 선택지, 응답, 확인 발화를 함께 결정의 근거로 연결할 수 있다.
#[test]
fn clarification_can_supply_evidence_for_a_deferred_decision() {
    let options = source(
        1,
        Speaker::Assistant,
        "키워드 검색과 벡터 검색 중 어느 쪽을 쓸까요?",
    );
    let question = claim(
        11,
        options.speaker(),
        ClaimAct::Question,
        "키워드 검색과 벡터 검색 중 선택을 묻는다.",
        vec![required(&options)],
    );
    let initial = SegmentClaim::new(question.id(), SegmentClaimRole::Context);
    let mut segment =
        Segment::new(SegmentId::new(1), "검색 방식 선택", options.id(), initial).unwrap();

    let reply = source(2, Speaker::User, "그걸로 하자.");
    segment.add_source(reply.id()).unwrap();
    assert_eq!(segment.sources(), &[options.id(), reply.id()]);
    assert_eq!(segment.claims(), &[initial]);

    let clarification = source(3, Speaker::User, "앞에서 말한 첫 번째 방식이야.");
    let decision = claim(
        12,
        reply.speaker(),
        ClaimAct::Decision,
        "키워드 검색을 사용한다.",
        vec![
            required(&options),
            required(&reply),
            required(&clarification),
        ],
    );
    let resolved = SegmentClaim::new(decision.id(), SegmentClaimRole::Evidence);
    segment.add_source(clarification.id()).unwrap();
    segment.add_claim(resolved).unwrap();

    assert_eq!(segment.claims(), &[initial, resolved]);
    assert_eq!(
        segment.sources(),
        &[options.id(), reply.id(), clarification.id()]
    );
    let expected: Vec<_> = segment
        .sources()
        .iter()
        .map(|&id| ClaimSource::new(id, ClaimSourceRole::Required))
        .collect();
    assert_eq!(decision.evidence(), expected);
}
