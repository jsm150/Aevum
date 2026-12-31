//! 대화의 목표를 기준으로 구간의 생성, 갱신, 종료와 분할·병합 규칙을 정의한다.

mod error;
mod merge;
mod split;

use super::{claim::ClaimId, source::SourceId};
pub use error::{SegmentContentError, SegmentError, SegmentReplacementError, SegmentStateError};
pub use merge::MergeSpec;
pub use split::SplitPart;

/// 하나의 목표를 중심으로 묶은 대화 구간의 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegmentId(u64);

impl SegmentId {
    /// 대화 구간 식별자를 생성한다.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<SegmentId> for u64 {
    fn from(id: SegmentId) -> Self {
        id.0
    }
}

/// 구간 목표의 완료 여부. 현재 대화와의 관련성이나 논점의 해결 여부는 별도로 판단한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentState {
    /// 아직 목표를 완료하지 않은 구간.
    Open,
    /// 목표를 완료한 구간. 이후에도 검색하거나 새 구간에서 참조할 수 있다.
    Closed,
}

/// 대화 구간에서 주장이 맡는 역할.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentClaimRole {
    /// 핵심 근거.
    Evidence,
    /// 근거를 해석하는 데 필요한 보조 문맥.
    Context,
    /// 논의 중인 주장을 반박하는 반례.
    Counterexample,
}

/// 주장에 대한 참조. 같은 주장도 대화 구간마다 역할이 다를 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegmentClaim {
    claim_id: ClaimId,
    role: SegmentClaimRole,
}

impl SegmentClaim {
    pub const fn new(claim_id: ClaimId, role: SegmentClaimRole) -> Self {
        Self { claim_id, role }
    }

    pub fn claim_id(&self) -> ClaimId {
        self.claim_id
    }

    pub fn role(&self) -> SegmentClaimRole {
        self.role
    }
}

/// 하나의 목표를 중심으로 대화의 진행 상황과 원문, 주장을 묶은 구간.
/// 구간에 속한 원문과 각 주장의 근거 원문은 독립적으로 관리한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    id: SegmentId,
    state: SegmentState,
    goal: String,
    progress: Option<String>,
    open_question: Option<String>,
    sources: Vec<SourceId>,
    claims: Vec<SegmentClaim>,
}

impl Segment {
    /// 목표와 첫 원문, 첫 주장을 지정해 새 대화 구간을 연다.
    pub fn new(
        id: SegmentId,
        goal: impl Into<String>,
        first_source: SourceId,
        first_claim: SegmentClaim,
    ) -> Result<Self, SegmentError> {
        let goal = goal.into();
        Self::validate_goal(&goal)?;
        Ok(Self::from_validated_parts(
            id,
            goal,
            vec![first_source],
            vec![first_claim],
        ))
    }

    fn validate_goal(goal: &str) -> Result<(), SegmentContentError> {
        if goal.trim().is_empty() {
            return Err(SegmentContentError::EmptyGoal);
        }
        Ok(())
    }

    /// 일반 생성과 분할·병합 모두 새 목표에 맞춰 진행 상황과 남은 질문을 비운다.
    fn from_validated_parts(
        id: SegmentId,
        goal: String,
        sources: Vec<SourceId>,
        claims: Vec<SegmentClaim>,
    ) -> Self {
        Self {
            id,
            state: SegmentState::Open,
            goal,
            progress: None,
            open_question: None,
            sources,
            claims,
        }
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

    pub fn sources(&self) -> &[SourceId] {
        &self.sources
    }

    pub fn claims(&self) -> &[SegmentClaim] {
        &self.claims
    }

    /// 구간을 완료 처리한다. 진행 상황과 남은 질문은 그대로 보존한다.
    pub fn close(&mut self) -> Result<(), SegmentError> {
        if self.state == SegmentState::Closed {
            return Err(SegmentStateError::InvalidTransition {
                from: self.state,
                to: SegmentState::Closed,
            }
            .into());
        }
        self.state = SegmentState::Closed;
        Ok(())
    }

    /// 구간에 직접 소속될 원문을 맨 뒤에 추가한다.
    pub fn add_source(&mut self, source_id: SourceId) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if self.sources.contains(&source_id) {
            return Err(SegmentContentError::DuplicateSource(source_id).into());
        }

        self.sources.push(source_id);
        Ok(())
    }

    /// 주장과 역할을 맨 뒤에 추가한다. 역할이 달라도 같은 주장은 한 번만 연결할 수 있다.
    pub fn add_claim(&mut self, claim: SegmentClaim) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if self
            .claims
            .iter()
            .any(|existing| existing.claim_id == claim.claim_id)
        {
            return Err(SegmentContentError::DuplicateClaim(claim.claim_id).into());
        }

        self.claims.push(claim);
        Ok(())
    }

    /// 진행 상황을 갱신한다. `None`을 전달하면 기존 내용을 지운다.
    pub fn update_progress(&mut self, progress: Option<String>) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if progress.as_ref().is_some_and(|text| text.trim().is_empty()) {
            return Err(SegmentContentError::EmptyProgress.into());
        }

        self.progress = progress;
        Ok(())
    }

    /// 남은 질문을 갱신한다. `None`을 전달하면 기존 질문을 지운다.
    pub fn update_open_question(&mut self, question: Option<String>) -> Result<(), SegmentError> {
        self.ensure_editable()?;
        if question.as_ref().is_some_and(|text| text.trim().is_empty()) {
            return Err(SegmentContentError::EmptyOpenQuestion.into());
        }

        self.open_question = question;
        Ok(())
    }

    fn ensure_editable(&self) -> Result<(), SegmentStateError> {
        match self.state {
            SegmentState::Open => Ok(()),
            SegmentState::Closed => Err(SegmentStateError::NotEditable(self.state)),
        }
    }
}
