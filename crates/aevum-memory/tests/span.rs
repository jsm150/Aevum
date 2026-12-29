use std::time::UNIX_EPOCH;

use aevum_memory::{
    InvalidSpanRange, Source, SourceId, SourceMetadata, Span, SpanError, SpanId, SpanKind, Speaker,
};

fn source(body: &str) -> Source {
    Source::new(
        SourceId::new(101),
        Speaker::User,
        body,
        SourceMetadata {
            thread_id: "thread-1".into(),
            seq: 1,
            said_at: UNIX_EPOCH,
            reply_to: None,
        },
    )
}

// 한 원문에 일반 문장, 인용문, 코드를 지정하면 각 구절의 식별자와 유형, 위치가 유지되고 해당 본문을 읽을 수 있다.
#[test]
fn multiple_spans_refer_to_the_same_source() {
    let source = source("예시를 보자. “값을 저장해.” save()");

    for (id, kind, text) in [
        (1, SpanKind::Text, "예시를 보자."),
        (2, SpanKind::Quote, "“값을 저장해.”"),
        (3, SpanKind::Code, "save()"),
    ] {
        let start = source.body().find(text).unwrap();
        let end = start + text.len();
        let span = Span::new(SpanId::new(id), source.id(), start, end, kind).unwrap();

        assert_eq!(span.id(), SpanId::new(id));
        assert_eq!(span.source_id(), source.id());
        assert_eq!(span.kind(), kind);
        assert_eq!(span.byte_range(), start..end);
        assert_eq!(span.text(&source), Ok(text));
    }
}

// 한글 구절이나 원문 전체를 읽으면 지정한 바이트 범위의 문자열을 복사 없이 원문에서 빌려 온다.
#[test]
fn text_borrows_the_exact_range_from_the_source() {
    let source = source("A한B");

    for (start, end, expected) in [(0, 1, "A"), (1, 4, "한"), (4, 5, "B"), (0, 5, "A한B")] {
        let text = Span::new(SpanId::new(1), source.id(), start, end, SpanKind::Text)
            .unwrap()
            .text(&source)
            .unwrap();

        assert_eq!(text, expected);
        assert!(std::ptr::eq(text, &source.body()[start..end]));
    }
}

// 다른 원문을 전달하면 바이트 범위의 유효 여부와 관계없이 식별자 불일치 오류를 반환한다.
#[test]
fn text_rejects_a_different_source_before_checking_offsets() {
    let source = source("A한B");
    for end in [1, 6] {
        let span = Span::new(SpanId::new(1), SourceId::new(102), 0, end, SpanKind::Text).unwrap();
        assert_eq!(span.text(&source), Err(SpanError::SourceMismatch));
    }
}

// 구절이 원문 길이를 벗어나면 빈 원문이나 매우 큰 위치에서도 길이 초과 오류를 반환한다.
#[test]
fn text_rejects_out_of_bounds_ranges() {
    for (body, start, end) in [
        ("", 0, 1),
        ("A한B", 0, 6),
        ("A한B", 2, 6),
        ("A한B", 6, usize::MAX),
    ] {
        let source = source(body);
        let span = Span::new(SpanId::new(1), source.id(), start, end, SpanKind::Text).unwrap();

        assert_eq!(span.text(&source), Err(SpanError::OutOfBounds));
    }
}

// 시작이나 끝 위치가 한글 또는 이모지의 UTF-8 바이트 중간에 있으면 문자 경계 오류를 반환한다.
#[test]
fn text_rejects_partial_utf8_characters() {
    let source = source("A한🦀");
    for (start, end) in [(2, 4), (1, 3), (5, 8), (4, 7)] {
        let span = Span::new(SpanId::new(1), source.id(), start, end, SpanKind::Text).unwrap();

        assert_eq!(span.text(&source), Err(SpanError::InvalidCharBoundary));
    }
}

// 첫 바이트 하나를 지정하면 시작 위치 0을 포함하고 끝 위치 1을 제외한다.
#[test]
fn single_byte_span_starts_at_zero() {
    let span = Span::new(SpanId::new(1), SourceId::new(101), 0, 1, SpanKind::Text).unwrap();

    assert_eq!(span.byte_range(), 0..1);
}

// 시작 위치와 끝 위치가 같으면 빈 구절을 생성하지 않고 입력한 범위를 오류로 반환한다.
#[test]
fn rejects_empty_range() {
    let result = Span::new(SpanId::new(1), SourceId::new(101), 5, 5, SpanKind::Text);

    assert_eq!(
        result,
        Err(InvalidSpanRange {
            start_byte: 5,
            end_byte: 5,
        })
    );
}

// 시작 위치가 끝 위치보다 뒤에 있으면 두 위치를 바꾸지 않고 입력한 범위를 오류로 반환한다.
#[test]
fn rejects_reversed_range() {
    let result = Span::new(SpanId::new(1), SourceId::new(101), 9, 3, SpanKind::Code);

    assert_eq!(
        result,
        Err(InvalidSpanRange {
            start_byte: 9,
            end_byte: 3,
        })
    );
}

// 역순 범위 오류를 표준 오류로 출력하면 시작 위치와 끝 위치가 입력한 순서대로 표시된다.
#[test]
fn invalid_range_message_preserves_offsets() {
    let error = Span::new(SpanId::new(1), SourceId::new(101), 9, 3, SpanKind::Text).unwrap_err();
    let error: &dyn std::error::Error = &error;

    assert_eq!(
        error.to_string(),
        "근거 구절의 시작 위치(9)는 끝 위치(3)보다 앞서야 합니다."
    );
}
