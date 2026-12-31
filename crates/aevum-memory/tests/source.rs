use std::time::{Duration, UNIX_EPOCH};

use aevum_memory::{Source, SourceId, SourceMetadata, Speaker};

fn metadata(seq: u64) -> SourceMetadata {
    SourceMetadata {
        thread_id: "thread-12".into(),
        seq,
        said_at: UNIX_EPOCH + Duration::from_millis(1_800_000_000_123),
    }
}

// 발화를 저장하면 원문 식별자와 스레드, 순서, 발화 시각이 유지된다.
#[test]
fn source_preserves_identity_and_metadata() {
    let id = SourceId::new(101);
    let metadata = metadata(7);
    let source = Source::new(
        id,
        Speaker::User,
        "기억 저장 방식을 검토하자.",
        metadata.clone(),
    );

    assert_eq!(source.id(), id);
    assert_eq!(source.metadata(), &metadata);
}

// 한 발화에 문장, 인용문, 코드가 섞여도 공백과 줄바꿈, 결합 문자, 이모지를 포함한 본문 전체가 그대로 유지된다.
#[test]
fn source_preserves_body_bytes() {
    let body = "  예시를 보자. “값을 저장해.”\r\n\tsave(\"Cafe\u{301} 🦀\")  \n";
    let source = Source::new(SourceId::new(102), Speaker::User, body, metadata(8));

    assert_eq!(source.body().as_bytes(), body.as_bytes());
}

// 같은 문장을 서로 다른 주체가 작성하면 각 원문에서 실제 발화자를 구별할 수 있다.
#[test]
fn identical_text_preserves_each_speaker() {
    for (seq, speaker) in [
        (1, Speaker::User),
        (2, Speaker::Assistant),
        (3, Speaker::Tool),
        (4, Speaker::External),
    ] {
        let source = Source::new(SourceId::new(seq), speaker, "저장 완료", metadata(seq));
        assert_eq!(source.speaker(), speaker);
    }
}

// 정정 발화를 같은 스레드의 다음 원문으로 기록하면 기존 발화와 정정 발화의 ID와 본문이 구분된다.
#[test]
fn correction_preserves_the_original_as_a_separate_source() {
    let original = Source::new(
        SourceId::new(101),
        Speaker::User,
        "PPR을 쓰자.",
        metadata(7),
    );
    let correction = Source::new(
        SourceId::new(102),
        Speaker::User,
        "정정할게. PPR은 빼자.",
        metadata(8),
    );

    assert_ne!(original.id(), correction.id());
    assert_eq!(original.body(), "PPR을 쓰자.");
    assert_eq!(correction.body(), "정정할게. PPR은 빼자.");
}
