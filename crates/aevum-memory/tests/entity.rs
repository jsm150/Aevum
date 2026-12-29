use std::collections::HashSet;
use std::time::UNIX_EPOCH;

use aevum_memory::{
    Entity, EntityError, EntityId, EntityMention, SegmentSpan, SegmentSpanRole, Source, SourceId,
    SourceMetadata, Span, SpanId, SpanKind, Speaker,
};

// 엔티티를 생성하면 지정한 식별자와 표준명을 조회할 수 있고 별칭은 비어 있다.
#[test]
fn entity_preserves_id_and_name() {
    let id = EntityId::new(17);
    let project = Entity::new(id, "Aevum").unwrap();

    assert_eq!(project.id(), id);
    assert_eq!(project.name(), "Aevum");
    assert!(project.aliases().is_empty());
}

// 표준명 앞뒤에 공백이 있으면 양 끝만 제거하고 내부 공백과 대소문자는 유지한다.
#[test]
fn name_trims_only_surrounding_whitespace() {
    let entity = Entity::new(EntityId::new(1), "\u{3000}Personalized  PageRank\t\n").unwrap();

    assert_eq!(entity.name(), "Personalized  PageRank");
}

// 표준명이 비어 있거나 공백뿐이면 빈 표준명 오류를 반환한다.
#[test]
fn blank_names_are_rejected() {
    for blank in ["", " ", "\t\n\u{3000}"] {
        assert_eq!(
            Entity::new(EntityId::new(1), blank),
            Err(EntityError::EmptyName)
        );
    }
}

// 표준명이 같은 두 대상도 식별자가 다르면 서로 다른 엔티티로 유지한다.
#[test]
fn entities_with_the_same_name_can_be_distinct() {
    let first = Entity::new(EntityId::new(1), "서버 A").unwrap();
    let second = Entity::new(EntityId::new(2), "서버 A").unwrap();

    assert_eq!(first.name(), second.name());
    assert_ne!(first.id(), second.id());
    assert_ne!(first, second);
}

// 약어와 한글 별칭을 등록하면 입력 순서가 유지되고 표준명과 각 별칭으로 일치 여부를 확인할 수 있다.
#[test]
fn matches_canonical_name_and_registered_aliases() {
    let mut entity = Entity::new(EntityId::new(1), "Personalized PageRank").unwrap();
    entity.add_alias("  PPR\t").unwrap();
    entity.add_alias("\u{3000}피피알\n").unwrap();

    assert_eq!(entity.aliases(), ["PPR", "피피알"]);
    assert!(entity.matches(" Personalized PageRank "));
    assert!(entity.matches("PPR"));
    assert!(entity.matches("\t피피알 "));
    assert!(!entity.matches("PageRank"));
    assert!(!entity.matches("PPR을"));
    assert!(!entity.matches("  "));
}

// 표준명과 별칭을 대조할 때 대소문자와 내부 공백이 다르면 별개의 이름으로 구분한다.
#[test]
fn name_matching_preserves_case_and_internal_whitespace() {
    let mut entity = Entity::new(EntityId::new(1), "Aevum").unwrap();
    entity.add_alias(" AI  비서 ").unwrap();

    assert!(!entity.matches("aevum"));
    assert!(!entity.matches("ai  비서"));
    assert!(!entity.matches("AI 비서"));
    assert!(entity.matches("AI  비서"));
}

// 양 끝 공백을 제거한 별칭이 비거나 표준명 또는 기존 별칭과 같으면 각각의 오류를 반환하고 엔티티를 보존한다.
#[test]
fn invalid_aliases_leave_the_entity_unchanged() {
    let mut entity = Entity::new(EntityId::new(1), " Personalized PageRank ").unwrap();
    entity.add_alias("PPR").unwrap();
    let before = entity.clone();

    for (alias, error) in [
        ("", EntityError::EmptyAlias),
        ("\t\n\u{3000}", EntityError::EmptyAlias),
        (" Personalized PageRank\n", EntityError::AliasMatchesName),
        ("PPR", EntityError::DuplicateAlias),
        ("\tPPR ", EntityError::DuplicateAlias),
    ] {
        assert_eq!(entity.add_alias(alias), Err(error));
        assert_eq!(entity, before);
    }
}

// 등록한 별칭을 제거하면 나머지 순서가 유지되고 제거한 별칭은 다시 등록할 수 있다.
#[test]
fn removing_an_alias_preserves_order_and_allows_registration_again() {
    let mut entity = Entity::new(EntityId::new(1), "Personalized PageRank").unwrap();
    for alias in ["PPR", "피피알", "개인화 페이지랭크"] {
        entity.add_alias(alias).unwrap();
    }

    assert!(entity.remove_alias(" 피피알\n"));
    assert_eq!(entity.aliases(), ["PPR", "개인화 페이지랭크"]);
    assert!(!entity.matches("피피알"));
    assert!(!entity.remove_alias("피피알"));

    entity.add_alias("피피알").unwrap();
    assert_eq!(entity.aliases(), ["PPR", "개인화 페이지랭크", "피피알"]);
}

// 표준명이나 등록되지 않은 이름을 별칭에서 제거하면 거짓을 반환하고 엔티티를 보존한다.
#[test]
fn removing_a_non_alias_does_nothing() {
    let mut entity = Entity::new(EntityId::new(1), "Personalized PageRank").unwrap();
    entity.add_alias("PPR").unwrap();
    let before = entity.clone();

    for name in ["Personalized PageRank", "ppr", "피피알", " "] {
        assert!(!entity.remove_alias(name));
        assert_eq!(entity, before);
    }
}

// 서로 다른 대상에 같은 별칭을 등록할 수 있고 한쪽에서 제거해도 다른 쪽에는 남는다.
#[test]
fn entities_manage_a_shared_alias_independently() {
    let mut first = Entity::new(EntityId::new(1), "개발 서버").unwrap();
    let mut second = Entity::new(EntityId::new(2), "운영 서버").unwrap();
    first.add_alias("서버 A").unwrap();
    second.add_alias("서버 A").unwrap();

    assert!(first.matches("서버 A"));
    assert!(second.matches("서버 A"));
    assert!(first.remove_alias("서버 A"));
    assert!(!first.matches("서버 A"));
    assert!(second.matches("서버 A"));
}

// 병합하면 대표 엔티티의 식별자와 표준명을 유지하고 기존 별칭 뒤에 상대의 표준명과 별칭을 순서대로 추가한다.
#[test]
fn merge_preserves_identity_and_appends_names_in_order() {
    let mut target = Entity::new(EntityId::new(1), "Personalized PageRank").unwrap();
    target.add_alias("개인화 페이지랭크").unwrap();
    let mut other = Entity::new(EntityId::new(2), "PPR").unwrap();
    other.add_alias("피피알").unwrap();
    other.add_alias("ppr").unwrap();

    target.merge(&other).unwrap();

    assert_eq!(target.id(), EntityId::new(1));
    assert_eq!(target.name(), "Personalized PageRank");
    assert_eq!(
        target.aliases(),
        ["개인화 페이지랭크", "PPR", "피피알", "ppr"]
    );
    assert!(target.matches("PPR"));
    assert!(target.matches("피피알"));
}

// 서로의 표준명이 별칭으로 등록되어 있고 공통 별칭도 있으면 병합을 반복해도 새 이름만 한 번 남는다.
#[test]
fn merge_skips_existing_names_and_shared_aliases() {
    let mut target = Entity::new(EntityId::new(1), "Personalized PageRank").unwrap();
    target.add_alias("PPR").unwrap();
    target.add_alias("피피알").unwrap();
    let mut other = Entity::new(EntityId::new(2), "PPR").unwrap();
    other.add_alias("Personalized PageRank").unwrap();
    other.add_alias("피피알").unwrap();
    other.add_alias("개인화 페이지랭크").unwrap();

    target.merge(&other).unwrap();
    target.merge(&other).unwrap();

    assert_eq!(target.aliases(), ["PPR", "피피알", "개인화 페이지랭크"]);
}

// 표준명이 같은 두 엔티티를 병합하면 표준명은 별칭에서 제외하고 상대의 별칭만 추가한다.
#[test]
fn merge_accepts_distinct_ids_with_the_same_name() {
    let mut target = Entity::new(EntityId::new(1), "Aevum").unwrap();
    let mut other = Entity::new(EntityId::new(2), "Aevum").unwrap();
    other.add_alias("에붐").unwrap();

    target.merge(&other).unwrap();

    assert_eq!(target.aliases(), ["에붐"]);
}

// 식별자가 같으면 이름이 달라도 자기 병합 오류를 반환하고 대표 엔티티를 변경하지 않는다.
#[test]
fn merge_rejects_the_same_id_without_changing_the_target() {
    let mut target = Entity::new(EntityId::new(1), "Personalized PageRank").unwrap();
    target.add_alias("PPR").unwrap();
    let other = Entity::new(target.id(), "피피알").unwrap();
    let before = target.clone();

    assert_eq!(target.merge(&other), Err(EntityError::SelfMerge));
    assert_eq!(target, before);
}

// 첫 요청에 쓰인 별칭을 제거해도 엔티티 언급과 구간은 첫 요청 전체를 같은 구절로 참조한다.
#[test]
fn removing_an_alias_preserves_the_original_mention() {
    let mut entity = Entity::new(EntityId::new(17), "Personalized PageRank").unwrap();
    entity.add_alias("피피알").unwrap();
    let request = "피피알의 비용을 비교해 줘.";
    let source = Source::new(
        SourceId::new(1),
        Speaker::User,
        format!("{request} Redis 설정도 확인해 줘."),
        SourceMetadata {
            thread_id: "search".into(),
            seq: 1,
            said_at: UNIX_EPOCH,
            reply_to: None,
        },
    );
    let span = Span::new(
        SpanId::new(42),
        source.id(),
        0,
        request.len(),
        SpanKind::Text,
    )
    .unwrap();
    let evidence = SegmentSpan::new(span.id(), SegmentSpanRole::Evidence);

    let extracted_name = "피피알";
    assert!(entity.matches(extracted_name));
    let mention = EntityMention::new(entity.id(), span.id());

    assert!(entity.remove_alias(extracted_name));
    assert!(!entity.matches(extracted_name));
    assert_eq!(mention.entity_id(), entity.id());
    assert_eq!(mention.span_id(), evidence.span_id());
    assert_eq!(span.text(&source), Ok(request));
}

// 한 구절에 여러 대상을 연결하거나 한 대상을 여러 구절에 연결해도 동일한 식별자 쌍만 중복으로 본다.
#[test]
fn mentions_are_distinguished_by_both_entity_and_span() {
    let project = EntityId::new(1);
    let technology = EntityId::new(2);
    let first = SpanId::new(10);
    let second = SpanId::new(11);
    let mut mentions = HashSet::new();

    assert!(mentions.insert(EntityMention::new(project, first)));
    assert!(mentions.insert(EntityMention::new(technology, first)));
    assert!(mentions.insert(EntityMention::new(technology, second)));
    assert!(!mentions.insert(EntityMention::new(technology, first)));
}
