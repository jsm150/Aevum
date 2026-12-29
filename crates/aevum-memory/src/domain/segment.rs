//! 대화의 목표를 기준으로 구간의 시작, 이어짐, 종료와 재분할 규칙을 정의한다.

use thiserror::Error;

use super::id::{SegmentId, SpanId};

/// 논점의 해결 여부와 별개로 관리하는 대화 구간의 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentState {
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

/// 대화 구간을 생성하거나 변경할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SegmentError {
    #[error("대화 구간의 목표는 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyGoal,
    #[error("대화 구간을 {from:?} 상태에서 {to:?} 상태로 변경할 수 없습니다.")]
    InvalidTransition {
        from: SegmentState,
        to: SegmentState,
    },
    #[error("{0:?} 상태에서는 대화 구간의 내용을 변경할 수 없습니다.")]
    NotEditable(SegmentState),
    #[error("구절 {0:?}은 이미 이 대화 구간에 포함되어 있습니다.")]
    DuplicateSpan(SpanId),
    #[error("진행 상황은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyProgress,
    #[error("남은 질문은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyOpenQuestion,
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
    /// 목표와 첫 구절을 지정해 새 대화 구간을 연다.
    pub fn new(
        id: SegmentId,
        goal: impl Into<String>,
        first_span: SegmentSpan,
    ) -> Result<Self, SegmentError> {
        let goal = goal.into();
        if goal.trim().is_empty() {
            return Err(SegmentError::EmptyGoal);
        }

        Ok(Self {
            id,
            state: SegmentState::Open,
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

    /// 열린 구간을 종료한다. 진행 상황과 남은 질문은 그대로 보존한다.
    pub fn close(&mut self) -> Result<(), SegmentError> {
        self.transition_to(SegmentState::Closed)
    }

    /// 분할이나 병합으로 이 구간이 교체되었음을 표시한다. 이후에는 상태를 변경할 수 없다.
    pub fn supersede(&mut self) -> Result<(), SegmentError> {
        self.transition_to(SegmentState::Superseded)
    }

    /// 구절을 맨 뒤에 추가한다. 같은 구간에서는 역할이 달라도 구절 식별자가 중복될 수 없다.
    pub fn add_span(&mut self, span: SegmentSpan) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if self
            .spans
            .iter()
            .any(|existing| existing.span_id == span.span_id)
        {
            return Err(SegmentError::DuplicateSpan(span.span_id));
        }

        self.spans.push(span);
        Ok(())
    }

    /// 진행 상황을 갱신한다. `None`을 전달하면 기존 내용을 지운다.
    pub fn update_progress(&mut self, progress: Option<String>) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if progress.as_ref().is_some_and(|text| text.trim().is_empty()) {
            return Err(SegmentError::EmptyProgress);
        }

        self.progress = progress;
        Ok(())
    }

    /// 남은 질문을 갱신한다. `None`을 전달하면 기존 질문을 지운다.
    pub fn update_open_question(&mut self, question: Option<String>) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if question.as_ref().is_some_and(|text| text.trim().is_empty()) {
            return Err(SegmentError::EmptyOpenQuestion);
        }

        self.open_question = question;
        Ok(())
    }

    fn transition_to(&mut self, to: SegmentState) -> Result<(), SegmentError> {
        use SegmentState::{Closed, Open, Superseded};

        let from = self.state;
        match (from, to) {
            (Open, Closed) | (Open | Closed, Superseded) => {
                self.state = to;
                Ok(())
            }
            _ => Err(SegmentError::InvalidTransition { from, to }),
        }
    }

    fn ensure_editable(&self) -> Result<(), SegmentError> {
        match self.state {
            SegmentState::Open => Ok(()),
            SegmentState::Closed | SegmentState::Superseded => {
                Err(SegmentError::NotEditable(self.state))
            }
        }
    }
}
