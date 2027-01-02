//! 질의와 기억의 의미를 표현하는 벡터와 생성 오류를 정의한다.

use thiserror::Error;

/// 코사인 유사도 검색에 사용할 벡터. 모델과 차원 설정은 검색 색인 단위로 관리한다.
#[derive(Debug, Clone, PartialEq)]
pub struct Embedding {
    values: Vec<f32>,
}

impl Embedding {
    /// 빈 벡터, 유한하지 않은 성분이 있는 벡터, 영벡터를 거부한다.
    /// 유효한 성분은 정규화하지 않고 입력 순서와 값을 그대로 보존한다.
    pub fn new(values: Vec<f32>) -> Result<Self, EmbeddingError> {
        if values.is_empty() {
            return Err(EmbeddingError::EmptyVector);
        }
        if let Some(index) = values.iter().position(|value| !value.is_finite()) {
            return Err(EmbeddingError::NonFiniteValue { index });
        }
        if values.iter().all(|&value| value == 0.0) {
            return Err(EmbeddingError::ZeroVector);
        }
        Ok(Self { values })
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }

    pub fn dimensions(&self) -> usize {
        self.values.len()
    }
}

/// 입력 텍스트, 모델 호출 또는 생성한 벡터에 문제가 있어 임베딩을 만들 수 없는 경우.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EmbeddingError {
    #[error("임베딩할 텍스트가 비어 있거나 공백뿐입니다.")]
    EmptyInput,
    #[error("임베딩 모델 호출에 실패했습니다.")]
    ModelFailure,
    #[error("임베딩 벡터가 비어 있습니다.")]
    EmptyVector,
    #[error("임베딩 벡터의 인덱스 {index}에 유한하지 않은 값이 있습니다.")]
    NonFiniteValue { index: usize },
    #[error("영벡터는 코사인 유사도 검색에 사용할 수 없습니다.")]
    ZeroVector,
}
