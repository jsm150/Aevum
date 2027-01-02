use aevum_memory::{Embedding, EmbeddingError};

// 부호와 크기가 다른 성분을 전달하면 정규화 없이 순서, 값, 차원을 그대로 보존한다.
#[test]
fn embedding_preserves_values_and_dimensions() {
    let values = [3.0, 0.0, -4.0];
    let embedding = Embedding::new(values.to_vec()).unwrap();

    assert_eq!(embedding.values(), &values);
    assert_eq!(embedding.dimensions(), values.len());
}

// 성분이 하나도 없으면 빈 벡터 오류를 반환한다.
#[test]
fn empty_vector_is_rejected() {
    assert_eq!(Embedding::new(Vec::new()), Err(EmbeddingError::EmptyVector));
}

// 유효한 성분 사이에 NaN이나 양·음의 무한대가 있으면 첫 번째 잘못된 위치를 반환한다.
#[test]
fn non_finite_values_report_the_first_invalid_index() {
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            Embedding::new(vec![1.0, invalid, f32::NAN, 2.0]),
            Err(EmbeddingError::NonFiniteValue { index: 1 })
        );
    }
}

// 모든 성분이 양의 0 또는 음의 0이면 코사인 유사도를 계산할 수 없어 영벡터 오류를 반환한다.
#[test]
fn zero_vector_is_rejected_regardless_of_sign() {
    assert_eq!(
        Embedding::new(vec![0.0, -0.0]),
        Err(EmbeddingError::ZeroVector)
    );
}

// 0이 아닌 성분의 제곱이 f32에서 0으로 반올림되더라도 원래 벡터는 유효하다.
#[test]
fn small_nonzero_component_is_preserved() {
    let embedding = Embedding::new(vec![f32::MIN_POSITIVE]).unwrap();
    assert_eq!(embedding.values(), &[f32::MIN_POSITIVE]);
}
