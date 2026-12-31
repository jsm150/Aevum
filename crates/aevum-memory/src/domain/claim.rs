//! 자연어 주장에 화자, 발화 유형, 원문 근거, 적용 기간과 기록 시각을 보존한다.

mod validity;

use std::collections::HashSet;
use std::time::SystemTime;

use thiserror::Error;

use super::source::{SourceId, Speaker};
pub use validity::{InvalidValidityRange, Validity};

/// 원문 근거를 바탕으로 기록한 주장의 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaimId(u64);

impl ClaimId {
    /// 주장 식별자를 생성한다.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<ClaimId> for u64 {
    fn from(id: ClaimId) -> Self {
        id.0
    }
}

/// 주장에 기록하는 발화의 유형. 화자는 [`Speaker`](crate::Speaker)로 별도 기록한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClaimAct {
    /// 정보나 판단을 묻는다.
    Question,
    /// 작업의 수행이나 검토를 요청한다.
    Request,
    /// 선택하거나 검토할 방안을 제시한다.
    Proposal,
    /// 앞선 발화에서 특정한 내용에 동의한다.
    Agreement,
    /// 적용할 방안이나 조건을 확정한다.
    Decision,
    /// 기존에 잘못 알려진 내용을 바로잡는다.
    Correction,
    /// 이전 주장이나 결정을 거둔다.
    Retraction,
    /// 확인한 상태나 실행 결과를 보고한다.
    Observation,
}

/// 하나의 주장을 뒷받침할 때 원문이 맡는 역할.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClaimSourceRole {
    /// 주장을 성립시키는 필수 근거. 여러 원문을 지정하면 모두 필요하다.
    Required,
    /// 같은 주장을 독립적으로 뒷받침하는 추가 근거.
    Corroborating,
    /// 발화의 배경을 설명하는 참고 원문. 독립적인 근거로 세지 않는다.
    Context,
}

/// 주장에 연결된 원문의 식별자와 대표 역할.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaimSource {
    source_id: SourceId,
    role: ClaimSourceRole,
}

impl ClaimSource {
    pub const fn new(source_id: SourceId, role: ClaimSourceRole) -> Self {
        Self { source_id, role }
    }

    pub fn source_id(&self) -> SourceId {
        self.source_id
    }

    pub fn role(&self) -> ClaimSourceRole {
        self.role
    }
}

/// 대상과 적용 조건을 포함해 독립적으로 이해할 수 있는 하나의 주장.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    id: ClaimId,
    speaker: Speaker,
    act: ClaimAct,
    content: String,
    evidence: Vec<ClaimSource>,
    validity: Option<Validity>,
    recorded_at: SystemTime,
}

impl Claim {
    /// 필수 근거가 하나 이상 있어야 하며 같은 원문은 역할이 달라도 한 번만 연결할 수 있다.
    /// 소급 적용과 예약 변경을 허용하므로 적용 시작과 기록 시각의 선후를 제한하지 않는다.
    pub fn new(
        id: ClaimId,
        speaker: Speaker,
        act: ClaimAct,
        content: impl Into<String>,
        evidence: Vec<ClaimSource>,
        validity: Option<Validity>,
        recorded_at: SystemTime,
    ) -> Result<Self, ClaimError> {
        let content = content.into();
        if content.trim().is_empty() {
            return Err(ClaimError::EmptyContent);
        }
        if !evidence
            .iter()
            .any(|source| source.role == ClaimSourceRole::Required)
        {
            return Err(ClaimError::MissingRequiredSource);
        }

        let mut seen = HashSet::with_capacity(evidence.len());
        for source in &evidence {
            if !seen.insert(source.source_id) {
                return Err(ClaimError::DuplicateSource(source.source_id));
            }
        }

        Ok(Self {
            id,
            speaker,
            act,
            content,
            evidence,
            validity,
            recorded_at,
        })
    }

    pub fn id(&self) -> ClaimId {
        self.id
    }

    pub fn speaker(&self) -> Speaker {
        self.speaker
    }

    pub fn act(&self) -> ClaimAct {
        self.act
    }

    /// 원문의 문맥을 반영해 자연어로 정리한 내용.
    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn evidence(&self) -> &[ClaimSource] {
        &self.evidence
    }

    /// 근거에서 확인한 적용 기간. 기간을 특정할 수 없거나 필요하지 않으면 `None`이다.
    pub fn validity(&self) -> Option<Validity> {
        self.validity
    }

    /// 시스템에 이 주장이 반영된 시각. 발화 시각은 원문에서 확인한다.
    pub fn recorded_at(&self) -> SystemTime {
        self.recorded_at
    }

    /// 기준 시각까지 이 주장이 기록되었는지 확인한다. 적용 기간과 후속 변경은 별도로 판단한다.
    pub fn was_recorded_by(&self, known_at: SystemTime) -> bool {
        self.recorded_at <= known_at
    }
}

/// 주장의 내용이나 원문 근거가 유효하지 않은 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClaimError {
    #[error("주장 내용은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyContent,
    #[error("주장에는 필수 근거 원문이 하나 이상 필요합니다.")]
    MissingRequiredSource,
    #[error("원문 {0:?}은 이미 이 주장에 연결되어 있습니다.")]
    DuplicateSource(SourceId),
}
