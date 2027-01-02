//! 질의와 문서의 임베딩 생성 인터페이스를 정의한다.

use crate::application::embedding::{Embedding, EmbeddingError};

/// 활성 색인과 같은 모델을 사용하되 질의와 문서에 각각 맞는 전처리를 적용한다.
/// 한 요청의 질의 생성과 벡터 검색에는 같은 모델과 색인 설정을 유지한다.
/// 입력이 비었거나 공백뿐이면 모델을 호출하지 않고 [`EmbeddingError::EmptyInput`]을 반환한다.
pub trait Embedder: Send + Sync {
    /// 검색에 사용할 질의 텍스트를 임베딩한다.
    fn embed_query(
        &self,
        text: &str,
    ) -> impl Future<Output = Result<Embedding, EmbeddingError>> + Send;

    /// 원문 본문, 주장 본문, 구간 목표 또는 남은 질문 중 한 필드를 임베딩한다.
    fn embed_document(
        &self,
        text: &str,
    ) -> impl Future<Output = Result<Embedding, EmbeddingError>> + Send;
}
