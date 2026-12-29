use aevum_memory::{
    Claim, ClaimAct, ClaimError, ClaimId, ClaimSpan, ClaimSpanRole, SpanId, Speaker,
};

fn decision(content: &str, evidence: Vec<ClaimSpan>) -> Result<Claim, ClaimError> {
    Claim::new(
        ClaimId::new(1),
        Speaker::User,
        ClaimAct::Decision,
        content,
        evidence,
    )
}

// 조건과 부정 표현을 포함한 문장을 저장하면 공백을 포함한 본문과 발화 정보, 근거가 그대로 남는다.
#[test]
fn claim_preserves_natural_language_and_attribution() {
    let text = "  Aevum v1에서는 PPR을 쓰지 않고 임베딩 검색만 사용한다.\n";
    let span = ClaimSpan::new(SpanId::new(201), ClaimSpanRole::Required);
    let claim = decision(text, vec![span]).unwrap();

    assert_eq!(claim.id(), ClaimId::new(1));
    assert_eq!(claim.speaker(), Speaker::User);
    assert_eq!(claim.act(), ClaimAct::Decision);
    assert_eq!(claim.content(), text);
    assert_eq!(claim.evidence(), &[span]);
    assert_eq!(claim.evidence()[0].span_id(), SpanId::new(201));
    assert_eq!(claim.evidence()[0].role(), ClaimSpanRole::Required);
}

// 같은 내용의 비서 제안과 사용자 결정이 구절을 공유해도 각 주장의 화자, 발화 유형과 근거를 구분한다.
#[test]
fn proposal_and_decision_can_share_a_span() {
    let text = "Aevum의 식별자 타입은 해당 도메인 모듈에 정의한다.";
    let proposal_span = ClaimSpan::new(SpanId::new(7), ClaimSpanRole::Required);
    let reply = ClaimSpan::new(SpanId::new(8), ClaimSpanRole::Required);
    let proposal = Claim::new(
        ClaimId::new(2),
        Speaker::Assistant,
        ClaimAct::Proposal,
        text,
        vec![proposal_span],
    )
    .unwrap();
    let adopted = decision(text, vec![proposal_span, reply]).unwrap();

    assert_eq!(proposal.content(), adopted.content());
    assert_eq!(proposal.speaker(), Speaker::Assistant);
    assert_eq!(proposal.act(), ClaimAct::Proposal);
    assert_eq!(proposal.evidence(), &[proposal_span]);
    assert_eq!(adopted.speaker(), Speaker::User);
    assert_eq!(adopted.act(), ClaimAct::Decision);
    assert_eq!(adopted.evidence(), &[proposal_span, reply]);
}

// 문맥과 보강 근거 사이에 필수 근거를 지정해도 모든 구절의 순서와 역할을 유지한다.
#[test]
fn evidence_preserves_order_and_roles() {
    let evidence = [
        ClaimSpan::new(SpanId::new(5), ClaimSpanRole::Context),
        ClaimSpan::new(SpanId::new(2), ClaimSpanRole::Required),
        ClaimSpan::new(SpanId::new(9), ClaimSpanRole::Corroborating),
    ];
    let claim = decision("Aevum은 메시지 편집을 지원하지 않는다.", evidence.to_vec()).unwrap();

    assert_eq!(claim.evidence(), &evidence);
}

// 필수 근거가 있어도 본문이 비어 있거나 공백뿐이면 빈 내용 오류를 반환한다.
#[test]
fn blank_content_is_rejected() {
    let span = ClaimSpan::new(SpanId::new(2), ClaimSpanRole::Required);
    for blank in ["", " ", "\t\n\u{3000}"] {
        assert_eq!(decision(blank, vec![span]), Err(ClaimError::EmptyContent));
    }
}

// 근거가 없거나 보강 근거와 문맥만 있으면 필수 근거 누락 오류를 반환한다.
#[test]
fn a_required_span_is_mandatory() {
    let context = ClaimSpan::new(SpanId::new(1), ClaimSpanRole::Context);
    let extra = ClaimSpan::new(SpanId::new(2), ClaimSpanRole::Corroborating);
    for evidence in [vec![], vec![context], vec![extra], vec![context, extra]] {
        assert_eq!(
            decision("Aevum은 메시지 편집을 지원하지 않는다.", evidence),
            Err(ClaimError::MissingRequiredSpan)
        );
    }
}

// 한 주장에 같은 구절을 두 번 연결하면 역할이 달라도 중복된 구절 식별자를 반환한다.
#[test]
fn duplicate_span_ids_are_rejected_regardless_of_role() {
    let id = SpanId::new(7);
    let required = ClaimSpan::new(id, ClaimSpanRole::Required);
    for role in [
        ClaimSpanRole::Required,
        ClaimSpanRole::Corroborating,
        ClaimSpanRole::Context,
    ] {
        let evidence = vec![required, ClaimSpan::new(id, role)];
        assert_eq!(
            decision("대체된 대화 구간은 삭제한다.", evidence),
            Err(ClaimError::DuplicateSpan(id))
        );
    }
}
