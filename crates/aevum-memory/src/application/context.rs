//! 기억을 해석하거나 조회할 때 필요한 원문 근거, 기존 상태, 관련 구간을 수집한다.

use super::ports::{ConversationReader, SourceReadError};
use crate::domain::source::{Source, SourceId};

/// 분석 대상 원문과 같은 스레드의 최근 발화.
#[derive(Debug, PartialEq, Eq)]
pub struct ConversationContext {
    source: Source,
    recent_sources: Vec<Source>,
}

impl ConversationContext {
    /// 분석 대상 원문을 읽고 그보다 앞선 발화를 최대 `recent_limit`건 가져온다.
    pub async fn load(
        reader: &impl ConversationReader,
        source_id: SourceId,
        recent_limit: usize,
    ) -> Result<Self, SourceReadError> {
        let source = reader.read_source(source_id).await?;
        let recent_sources = if recent_limit == 0 {
            Vec::new()
        } else {
            reader.read_recent_sources(&source, recent_limit).await?
        };

        Ok(Self {
            source,
            recent_sources,
        })
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// 같은 스레드에서 열람할 수 있는 선행 발화를 대화 순서대로 반환한다.
    pub fn recent_sources(&self) -> &[Source] {
        &self.recent_sources
    }
}
