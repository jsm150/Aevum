//! 대화의 목표를 기준으로 구간의 시작, 이어짐, 종료와 재분할 규칙을 정의한다.

use thiserror::Error;

use super::id::{SegmentId, SpanId};

/// 논점의 해결 여부와 별개로 관리하는 대화 구간의 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentState {
    /// 발화가 가리키는 대상이 불분명해 확인을 기다리는 구간.
    Pending,
    /// 같은 목표에 관한 대화를 이어갈 수 있는 구간.
    Open,
    /// 종료된 구간. 같은 목표를 재개하면 새 구간에서 이 구간을 참조한다.
    Closed,
    /// 분할이나 병합으로 대체된 이전 구간.
    Superseded,
}

/// 대화 구간에서 구절이 맡는 역할.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentSpanRole {
    /// 핵심 근거.
    Evidence,
    /// 근거를 해석하는 데 필요한 보조 문맥.
    Context,
    /// 논의 중인 주장을 반박하는 반례.
    Counterexample,
}

/// 구절에 대한 참조. 같은 구절도 대화 구간마다 역할이 다를 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegmentSpan {
    span_id: SpanId,
    role: SegmentSpanRole,
}

impl SegmentSpan {
    pub const fn new(span_id: SpanId, role: SegmentSpanRole) -> Self {
        Self { span_id, role }
    }

    pub fn span_id(&self) -> SpanId {
        self.span_id
    }

    pub fn role(&self) -> SegmentSpanRole {
        self.role
    }
}

/// 대화 구간을 생성할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentError {
    #[error("대화 구간의 목표는 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyGoal,
    #[error("{0:?} 상태로는 대화 구간을 시작할 수 없습니다.")]
    InvalidInitialState(SegmentState),
}

/// 하나의 목표를 중심으로 대화의 진행 상황과 근거 구절을 묶은 구간.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    id: SegmentId,
    state: SegmentState,
    goal: String,
    progress: Option<String>,
    open_question: Option<String>,
    spans: Vec<SegmentSpan>,
}

impl Segment {
    /// 목표와 첫 구절을 지정해 임시 또는 열린 상태로 대화 구간을 시작한다.
    pub fn new(
        id: SegmentId,
        state: SegmentState,
        goal: impl Into<String>,
        first_span: SegmentSpan,
    ) -> Result<Self, SegmentError> {
        if !matches!(state, SegmentState::Pending | SegmentState::Open) {
            return Err(SegmentError::InvalidInitialState(state));
        }

        let goal = goal.into();
        if goal.trim().is_empty() {
            return Err(SegmentError::EmptyGoal);
        }

        Ok(Self {
            id,
            state,
            goal,
            progress: None,
            open_question: None,
            spans: vec![first_span],
        })
    }

    pub fn id(&self) -> SegmentId {
        self.id
    }

    pub fn state(&self) -> SegmentState {
        self.state
    }

    pub fn goal(&self) -> &str {
        &self.goal
    }

    pub fn progress(&self) -> Option<&str> {
        self.progress.as_deref()
    }

    pub fn open_question(&self) -> Option<&str> {
        self.open_question.as_deref()
    }

    pub fn spans(&self) -> &[SegmentSpan] {
        &self.spans
    }
}
