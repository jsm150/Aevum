use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aevum_memory::{
    Claim, ClaimAct, ClaimError, ClaimId, ClaimSource, ClaimSourceRole, InvalidValidityRange,
    SourceId, Speaker, Validity,
};

fn decision(content: &str, evidence: Vec<ClaimSource>) -> Result<Claim, ClaimError> {
    Claim::new(
        ClaimId::new(1),
        Speaker::User,
        ClaimAct::Decision,
        content,
        evidence,
        None,
        UNIX_EPOCH,
    )
}

// 조건과 부정 표현을 포함한 문장을 저장하면 공백을 포함한 본문과 발화 정보, 근거가 그대로 남는다.
#[test]
fn claim_preserves_natural_language_and_attribution() {
    let text = "  Aevum v1에서는 PPR을 쓰지 않고 임베딩 검색만 사용한다.\n";
    let source = ClaimSource::new(SourceId::new(201), ClaimSourceRole::Required);
    let claim = decision(text, vec![source]).unwrap();

    assert_eq!(claim.id(), ClaimId::new(1));
    assert_eq!(claim.speaker(), Speaker::User);
    assert_eq!(claim.act(), ClaimAct::Decision);
    assert_eq!(claim.content(), text);
    assert_eq!(claim.evidence(), &[source]);
    assert_eq!(claim.evidence()[0].source_id(), SourceId::new(201));
    assert_eq!(claim.evidence()[0].role(), ClaimSourceRole::Required);
}

// 같은 내용의 비서 제안과 사용자 결정이 원문을 공유해도 각 주장의 화자, 발화 유형과 근거를 구분한다.
#[test]
fn proposal_and_decision_can_share_a_source() {
    let text = "Aevum의 식별자 타입은 해당 도메인 모듈에 정의한다.";
    let proposal_source = ClaimSource::new(SourceId::new(7), ClaimSourceRole::Required);
    let decision_source = ClaimSource::new(SourceId::new(8), ClaimSourceRole::Required);
    let proposal = Claim::new(
        ClaimId::new(2),
        Speaker::Assistant,
        ClaimAct::Proposal,
        text,
        vec![proposal_source],
        None,
        UNIX_EPOCH,
    )
    .unwrap();
    let adopted = decision(text, vec![proposal_source, decision_source]).unwrap();

    assert_eq!(proposal.content(), adopted.content());
    assert_eq!(proposal.speaker(), Speaker::Assistant);
    assert_eq!(proposal.act(), ClaimAct::Proposal);
    assert_eq!(proposal.evidence(), &[proposal_source]);
    assert_eq!(adopted.speaker(), Speaker::User);
    assert_eq!(adopted.act(), ClaimAct::Decision);
    assert_eq!(adopted.evidence(), &[proposal_source, decision_source]);
}

// 문맥과 보강 근거 사이에 필수 근거를 지정해도 모든 원문의 순서와 역할을 유지한다.
#[test]
fn evidence_preserves_order_and_roles() {
    let evidence = [
        ClaimSource::new(SourceId::new(5), ClaimSourceRole::Context),
        ClaimSource::new(SourceId::new(2), ClaimSourceRole::Required),
        ClaimSource::new(SourceId::new(9), ClaimSourceRole::Corroborating),
    ];
    let claim = decision("Aevum은 메시지 편집을 지원하지 않는다.", evidence.to_vec()).unwrap();

    assert_eq!(claim.evidence(), &evidence);
}

// 필수 근거가 있어도 본문이 비어 있거나 공백뿐이면 빈 내용 오류를 반환한다.
#[test]
fn blank_content_is_rejected() {
    let source = ClaimSource::new(SourceId::new(2), ClaimSourceRole::Required);
    for blank in ["", " ", "\t\n\u{3000}"] {
        assert_eq!(decision(blank, vec![source]), Err(ClaimError::EmptyContent));
    }
}

// 근거가 없거나 보강 근거와 문맥만 있으면 필수 근거 누락 오류를 반환한다.
#[test]
fn a_required_source_is_mandatory() {
    let context = ClaimSource::new(SourceId::new(1), ClaimSourceRole::Context);
    let extra = ClaimSource::new(SourceId::new(2), ClaimSourceRole::Corroborating);
    for evidence in [vec![], vec![context], vec![extra], vec![context, extra]] {
        assert_eq!(
            decision("Aevum은 메시지 편집을 지원하지 않는다.", evidence),
            Err(ClaimError::MissingRequiredSource)
        );
    }
}

// 한 주장에 같은 원문을 두 번 연결하면 역할의 조합과 관계없이 중복된 원문 식별자를 반환한다.
#[test]
fn duplicate_source_ids_are_rejected_regardless_of_role() {
    let id = SourceId::new(7);
    let required = ClaimSource::new(SourceId::new(8), ClaimSourceRole::Required);
    let roles = [
        ClaimSourceRole::Required,
        ClaimSourceRole::Corroborating,
        ClaimSourceRole::Context,
    ];
    for first in roles {
        for second in roles {
            let evidence = vec![
                ClaimSource::new(id, first),
                required,
                ClaimSource::new(id, second),
            ];
            assert_eq!(
                decision("대체된 대화 구간은 삭제한다.", evidence),
                Err(ClaimError::DuplicateSource(id))
            );
        }
    }
}

fn day(n: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(n * 86_400)
}

// 종료 시각이 있는 적용 기간은 시작 시각을 포함하고 종료 시각과 범위 밖의 시각을 제외한다.
#[test]
fn validity_includes_start_and_excludes_end() {
    let validity = Validity::new(day(5), Some(day(8))).unwrap();

    assert_eq!(validity.from(), day(5));
    assert_eq!(validity.to(), Some(day(8)));
    assert!(!validity.contains(day(4)));
    assert!(validity.contains(day(5)));
    assert!(validity.contains(day(7)));
    assert!(!validity.contains(day(8)));
    assert!(!validity.contains(day(9)));
}

// 종료 시각을 지정하지 않으면 시작 시각부터 이후의 모든 시각을 포함한다.
#[test]
fn open_ended_validity_starts_at_the_given_time() {
    let validity = Validity::new(day(5), None).unwrap();

    assert_eq!(validity.to(), None);
    assert!(!validity.contains(day(4)));
    assert!(validity.contains(day(5)));
    assert!(validity.contains(day(365)));
}

// 종료 시각이 시작 시각과 같거나 더 이르면 두 시각을 담은 범위 오류를 반환한다.
#[test]
fn empty_and_reversed_validity_ranges_are_rejected() {
    let from = day(5);
    for to in [day(5), day(4)] {
        assert_eq!(
            Validity::new(from, Some(to)),
            Err(InvalidValidityRange { from, to })
        );
    }
}

// 적용 기간을 지정하지 않은 결정은 기록 시각을 보존하고 적용 시작을 임의로 정하지 않는다.
#[test]
fn missing_validity_is_not_inferred_from_recording_time() {
    let source = ClaimSource::new(SourceId::new(1), ClaimSourceRole::Required);
    let claim = decision("Aevum v1은 임베딩 검색을 사용한다.", vec![source]).unwrap();

    assert_eq!(claim.validity(), None);
    assert_eq!(claim.recorded_at(), UNIX_EPOCH);
}

// 5일부터 적용된 결정을 8일에 기록하면 5일은 적용 기간에 속하고 기록 여부는 8일부터 참이다.
#[test]
fn retroactive_decision_is_known_only_from_the_recording_time() {
    let validity = Validity::new(day(5), None).unwrap();
    let claim = Claim::new(
        ClaimId::new(2),
        Speaker::User,
        ClaimAct::Decision,
        "Aevum은 5일부터 PPR을 사용한다.",
        vec![ClaimSource::new(
            SourceId::new(2),
            ClaimSourceRole::Required,
        )],
        Some(validity),
        day(8),
    )
    .unwrap();

    assert_eq!(claim.recorded_at(), day(8));
    assert_eq!(claim.validity(), Some(validity));
    assert!(claim.validity().unwrap().contains(day(5)));
    assert!(!claim.was_recorded_by(day(7)));
    assert!(claim.was_recorded_by(day(8)));
    assert!(claim.was_recorded_by(day(9)));
}

// 미래에 적용할 결정을 미리 기록하면 기록 시점에는 적용되지 않고 지정한 기간에만 적용된다.
#[test]
fn scheduled_decision_is_recorded_before_its_start() {
    let claim = Claim::new(
        ClaimId::new(3),
        Speaker::User,
        ClaimAct::Decision,
        "5일부터 7일까지 알림을 끈다.",
        vec![ClaimSource::new(
            SourceId::new(3),
            ClaimSourceRole::Required,
        )],
        Some(Validity::new(day(5), Some(day(8))).unwrap()),
        day(1),
    )
    .unwrap();

    let validity = claim.validity().unwrap();
    assert!(claim.was_recorded_by(day(1)));
    assert!(!validity.contains(day(1)));
    assert!(validity.contains(day(5)));
    assert!(!validity.contains(day(8)));
}
