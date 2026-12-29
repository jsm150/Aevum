use std::time::{Duration, UNIX_EPOCH};

use aevum_memory::{Source, SourceId, SourceMetadata, Speaker};

fn metadata(seq: u64) -> SourceMetadata {
    SourceMetadata {
        thread_id: "thread-12".into(),
        seq,
        said_at: UNIX_EPOCH + Duration::from_millis(1_800_000_000_123),
        reply_to: None,
    }
}

// 답글이 아닌 발화를 저장하면 원문 식별자와 스레드, 순서, 발화 시각이 유지되고 답글 대상은 없다.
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

// 본문에 공백, 줄바꿈, 한글, 결합 문자, 이모지가 섞여도 입력한 UTF-8 바이트가 그대로 유지된다.
#[test]
fn source_preserves_body_bytes() {
    let body = "  원문\r\n\tCafe\u{301} 🦀  \n";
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

// 정정 발화를 새 답글로 기록하면 기존 원문은 그대로 남고 답글은 기존 원문의 식별자를 가리킨다.
#[test]
fn correction_references_the_original_without_changing_it() {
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
        SourceMetadata {
            reply_to: Some(original.id()),
            ..metadata(8)
        },
    );

    assert_ne!(original.id(), correction.id());
    assert_eq!(original.body(), "PPR을 쓰자.");
    assert_eq!(correction.body(), "정정할게. PPR은 빼자.");
    assert_eq!(correction.metadata().reply_to, Some(original.id()));
}
