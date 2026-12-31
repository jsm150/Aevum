//! 대화 구간에서 오류가 발생한 작업과 세부 원인을 구분한다.

use thiserror::Error;

use super::{ClaimId, SegmentId, SegmentState, SourceId};

/// 대화 구간을 생성하거나 변경할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentError {
    #[error(transparent)]
    Content(#[from] SegmentContentError),
    #[error(transparent)]
    State(#[from] SegmentStateError),
    #[error(transparent)]
    Replacement(#[from] SegmentReplacementError),
}

/// 구간을 생성하거나 내용을 변경할 때 입력값이 잘못된 경우.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentContentError {
    /// 새 구간의 목표가 비어 있거나 공백뿐이다.
    #[error("대화 구간의 목표는 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyGoal,
    /// 같은 구간에 동일한 원문을 두 번 배정했다.
    #[error("원문 {0:?}은 이미 이 대화 구간에 포함되어 있습니다.")]
    DuplicateSource(SourceId),
    /// 같은 구간에 동일한 주장을 두 번 배정했다. 역할이 달라도 중복으로 본다.
    #[error("주장 {0:?}은 이미 이 대화 구간에 포함되어 있습니다.")]
    DuplicateClaim(ClaimId),
    /// [`Segment::update_progress`](super::Segment::update_progress)에 전달한 내용이 비어 있거나 공백뿐이다. 삭제할 때는 `None`을 사용한다.
    #[error("진행 상황은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyProgress,
    /// [`Segment::update_open_question`](super::Segment::update_open_question)에 전달한 질문이 비어 있거나 공백뿐이다. 삭제할 때는 `None`을 사용한다.
    #[error("남은 질문은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyOpenQuestion,
}

/// 구간의 변경 가능 여부와 상태 전이를 검사할 때 발생하는 오류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentStateError {
    /// 이미 닫힌 구간을 다시 닫으려고 했다.
    #[error("대화 구간을 {from:?} 상태에서 {to:?} 상태로 변경할 수 없습니다.")]
    InvalidTransition {
        from: SegmentState,
        to: SegmentState,
    },
    /// 닫힌 구간의 내용을 변경하려고 했다.
    #[error("{0:?} 상태에서는 대화 구간의 내용을 변경할 수 없습니다.")]
    NotEditable(SegmentState),
}

/// 분할이나 병합에 필요한 구간 수, 식별자, 원문과 주장을 검사할 때 발생하는 오류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentReplacementError {
    /// [`Segment::split`](super::Segment::split)에 전달한 후속 구간이 둘 미만이다.
    #[error("분할하려면 후속 구간이 둘 이상 필요합니다.")]
    TooFewSuccessors,
    /// [`Segment::merge`](super::Segment::merge)에 전달한 기존 구간이 둘 미만이다.
    #[error("병합하려면 이전 구간이 둘 이상 필요합니다.")]
    TooFewPredecessors,
    /// 같은 구간을 중복 지정하거나 후속 구간에 이미 사용 중인 식별자를 지정했다.
    #[error("분할이나 병합에 구간 식별자 {0:?}가 중복되었습니다.")]
    DuplicateSegment(SegmentId),
    /// 분할할 때 후속 구간에 원문을 하나도 배정하지 않았다.
    #[error("분할한 구간 {0:?}에 원문이 하나 이상 필요합니다.")]
    EmptyPartSources(SegmentId),
    /// 분할할 때 후속 구간에 주장을 하나도 배정하지 않았다.
    #[error("분할한 구간 {0:?}에 주장이 하나 이상 필요합니다.")]
    EmptyPartClaims(SegmentId),
    /// 분할 대상에 없는 원문을 배정했다.
    #[error("원문 {0:?}은 이전 구간에 속하지 않습니다.")]
    UnexpectedSource(SourceId),
    /// 분할 대상에 없는 주장을 배정하거나 병합 대상에 없는 주장의 역할을 지정했다.
    #[error("주장 {0:?}은 이전 구간에 속하지 않습니다.")]
    UnexpectedClaim(ClaimId),
    /// 기존 원문을 어느 분할 결과에도 배정하지 않았다.
    #[error("이전 구간의 원문 {0:?}이 후속 구간에서 누락되었습니다.")]
    MissingSource(SourceId),
    /// 기존 주장을 어느 분할 결과에도 배정하지 않았다.
    #[error("이전 구간의 주장 {0:?}이 후속 구간에서 누락되었습니다.")]
    MissingClaim(ClaimId),
    /// 병합 대상에서 같은 주장의 역할이 서로 다른데 병합 후의 역할을 지정하지 않았다.
    #[error("주장 {0:?}의 역할이 서로 달라 병합 후의 역할을 지정해야 합니다.")]
    ConflictingClaimRole(ClaimId),
}
