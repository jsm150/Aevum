//! 원문, 대화 문맥, 주장, 구간을 조회하는 인터페이스와 조회 오류를 정의한다.

use thiserror::Error;

use crate::domain::{
    claim::{Claim, ClaimId},
    segment::{Segment, SegmentId},
    source::{Source, SourceId},
};

/// 원문을 식별자로 조회한다.
pub trait SourceReader: Send + Sync {
    /// 지정한 원문의 화자, 본문, 메타데이터를 그대로 반환한다.
    /// 해당 원문이 없으면 [`SourceReadError::Unavailable`]로 처리한다.
    fn read_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Source, SourceReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 원문의 조회 결과를 개별적으로 반환한다.
    fn read_sources(
        &self,
        source_ids: &[SourceId],
    ) -> impl Future<Output = Vec<Result<Source, SourceReadError>>> + Send;
}

/// 분석 대상 원문을 기준으로 앞선 대화를 조회한다.
pub trait ConversationReader: SourceReader {
    /// 같은 스레드에서 `before`보다 `seq`가 작은 원문 중
    /// 최근 `limit`건을 `seq` 오름차순으로 반환한다. 저장소 장애는 기준 원문의 ID로 보고한다.
    fn read_recent_sources(
        &self,
        before: &Source,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Source>, SourceReadError>> + Send;
}

/// 원문 누락과 저장소 장애를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SourceReadError {
    #[error("식별자 {0:?}에 해당하는 원문이 없습니다.")]
    Unavailable(SourceId),
    #[error("저장소 오류로 원문 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(SourceId),
}

/// 주장과 그 주장이 근거로 삼은 원문의 연결을 조회한다.
pub trait ClaimReader: Send + Sync {
    /// 주장을 근거 원문의 식별자와 역할까지 그대로 반환한다.
    fn read_claim(
        &self,
        claim_id: ClaimId,
    ) -> impl Future<Output = Result<Claim, ClaimReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 주장의 조회 결과를 개별적으로 반환한다.
    fn read_claims(
        &self,
        claim_ids: &[ClaimId],
    ) -> impl Future<Output = Vec<Result<Claim, ClaimReadError>>> + Send;

    /// 원문의 역할에 관계없이 이 원문을 근거로 삼은 주장 ID를 반환한다.
    /// 연결이 없으면 빈 목록을, 기준 원문이 없거나 조회에 실패하면 기준 원문의 오류를 반환한다.
    fn read_claim_ids_by_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Vec<ClaimId>, SourceReadError>> + Send;
}

/// 주장 누락과 저장소 장애를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClaimReadError {
    #[error("식별자 {0:?}에 해당하는 주장이 없습니다.")]
    Unavailable(ClaimId),
    #[error("저장소 오류로 주장 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(ClaimId),
}

/// 완료 여부와 관계없이 대화 구간과 그 구간에 직접 연결된 원문·주장을 조회한다.
pub trait SegmentReader: Send + Sync {
    /// 구간을 소속 원문과 주장별 역할까지 그대로 반환한다.
    fn read_segment(
        &self,
        segment_id: SegmentId,
    ) -> impl Future<Output = Result<Segment, SegmentReadError>> + Send;

    /// 입력 순서와 중복을 유지하며 각 구간의 조회 결과를 개별적으로 반환한다.
    fn read_segments(
        &self,
        segment_ids: &[SegmentId],
    ) -> impl Future<Output = Vec<Result<Segment, SegmentReadError>>> + Send;

    /// 원문이 직접 소속된 구간 ID만 반환한다. 주장의 근거를 따라가지 않는다.
    /// 연결이 없으면 빈 목록을, 기준 원문이 없거나 조회에 실패하면 기준 원문의 오류를 반환한다.
    fn read_segment_ids_by_source(
        &self,
        source_id: SourceId,
    ) -> impl Future<Output = Result<Vec<SegmentId>, SourceReadError>> + Send;

    /// 주장에 부여된 역할에 관계없이 이 주장을 포함한 구간 ID를 반환한다.
    /// 연결이 없으면 빈 목록을, 기준 주장이 없거나 조회에 실패하면 기준 주장의 오류를 반환한다.
    fn read_segment_ids_by_claim(
        &self,
        claim_id: ClaimId,
    ) -> impl Future<Output = Result<Vec<SegmentId>, ClaimReadError>> + Send;
}

/// 구간 누락과 저장소 장애를 구분한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentReadError {
    #[error("식별자 {0:?}에 해당하는 구간이 없습니다.")]
    Unavailable(SegmentId),
    #[error("저장소 오류로 구간 {0:?}을 조회하지 못했습니다.")]
    StorageFailure(SegmentId),
}
