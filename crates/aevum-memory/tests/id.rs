use aevum_memory::{SegmentId, SourceId, SpanId};

// 원문, 근거 구절, 대화 구간의 식별자를 정수로 되돌리면 0과 최댓값을 포함한 입력값이 그대로 보존된다.
#[test]
fn identifiers_preserve_their_values() {
    for value in [0, 1, u64::MAX] {
        assert_eq!(u64::from(SourceId::new(value)), value);
        assert_eq!(u64::from(SpanId::new(value)), value);
        assert_eq!(u64::from(SegmentId::new(value)), value);
    }
}
