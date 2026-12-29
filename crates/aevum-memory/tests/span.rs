use aevum_memory::{InvalidSpanRange, SourceId, Span, SpanId, SpanKind};

// 한 원문의 일반 문장, 인용문, 코드를 각각 지정하면 원문 ID는 같고 각 구절의 ID, 유형, 위치가 보존된다.
#[test]
fn multiple_spans_refer_to_the_same_source() {
    let source_id = SourceId::new(101);
    let body = "예시를 보자. “값을 저장해.” save()";

    for (id, kind, text) in [
        (1, SpanKind::Text, "예시를 보자."),
        (2, SpanKind::Quote, "“값을 저장해.”"),
        (3, SpanKind::Code, "save()"),
    ] {
        let start = body.find(text).unwrap();
        let span = Span::new(SpanId::new(id), source_id, start, start + text.len(), kind).unwrap();

        assert_eq!(span.id(), SpanId::new(id));
        assert_eq!(span.source_id(), source_id);
        assert_eq!(span.kind(), kind);
        assert_eq!(body.get(span.byte_range()), Some(text));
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
