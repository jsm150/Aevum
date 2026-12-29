//! 여러 대화에서 언급되는 대상의 표준명과 별칭을 관리하고 원문 구절과 연결한다.

use thiserror::Error;

use super::span::SpanId;

/// 프로젝트나 사람처럼 기억에서 참조하는 대상의 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityId(u64);

impl EntityId {
    /// 엔티티 식별자를 생성한다.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<EntityId> for u64 {
    fn from(id: EntityId) -> Self {
        id.0
    }
}

/// 원문 구절에서 언급된 대상이 확인되면 해당 엔티티와 구절을 연결한다.
/// 구간을 분할하거나 병합해도 원문 구절에 대한 참조는 유지된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityMention {
    entity_id: EntityId,
    span_id: SpanId,
}

impl EntityMention {
    pub const fn new(entity_id: EntityId, span_id: SpanId) -> Self {
        Self { entity_id, span_id }
    }

    pub fn entity_id(&self) -> EntityId {
        self.entity_id
    }

    pub fn span_id(&self) -> SpanId {
        self.span_id
    }
}

/// 여러 구간에서 같은 식별자로 참조하는 대상. 표준명이 같은 대상도 별개일 수 있다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    id: EntityId,
    name: String,
    aliases: Vec<String>,
}

impl Entity {
    /// 표준명 양 끝의 공백을 제거하고 내부 공백과 대소문자는 보존한다.
    pub fn new(id: EntityId, name: impl AsRef<str>) -> Result<Self, EntityError> {
        let name = name.as_ref().trim();
        if name.is_empty() {
            return Err(EntityError::EmptyName);
        }

        Ok(Self {
            id,
            name: name.to_owned(),
            aliases: Vec::new(),
        })
    }

    pub fn id(&self) -> EntityId {
        self.id
    }

    /// 대상을 대표하는 표준명.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 등록한 순서대로 별칭을 반환한다.
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    /// 양 끝의 공백을 제거한 뒤 표준명이나 기존 별칭과 겹치지 않는 이름을 추가한다.
    pub fn add_alias(&mut self, alias: impl AsRef<str>) -> Result<(), EntityError> {
        let alias = alias.as_ref().trim();
        if alias.is_empty() {
            return Err(EntityError::EmptyAlias);
        }
        if alias == self.name {
            return Err(EntityError::AliasMatchesName);
        }
        if self.alias_index(alias).is_some() {
            return Err(EntityError::DuplicateAlias);
        }

        self.aliases.push(alias.to_owned());
        Ok(())
    }

    /// 등록된 별칭을 제거했으면 참을 반환한다. 표준명은 제거할 수 없다.
    pub fn remove_alias(&mut self, alias: &str) -> bool {
        let Some(index) = self.alias_index(alias.trim()) else {
            return false;
        };
        self.aliases.remove(index);
        true
    }

    /// 표준명이나 별칭과 일치하는지 확인한다. 다른 엔티티도 같은 이름에 일치할 수 있다.
    pub fn matches(&self, name: &str) -> bool {
        let name = name.trim();
        name == self.name || self.alias_index(name).is_some()
    }

    /// 같은 대상으로 확인된 다른 엔티티의 표준명과 별칭을 순서대로 흡수한다.
    /// 대표 엔티티의 식별자와 표준명은 유지하고 이미 등록된 이름은 건너뛴다.
    pub fn merge(&mut self, other: &Self) -> Result<(), EntityError> {
        if self.id == other.id {
            return Err(EntityError::SelfMerge);
        }

        for name in std::iter::once(&other.name).chain(&other.aliases) {
            if !self.matches(name) {
                self.aliases.push(name.clone());
            }
        }
        Ok(())
    }

    fn alias_index(&self, alias: &str) -> Option<usize> {
        self.aliases
            .iter()
            .position(|registered| registered == alias)
    }
}

/// 엔티티 생성, 별칭 추가 또는 병합에 실패한 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EntityError {
    #[error("엔티티 표준명은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyName,
    #[error("별칭은 비어 있거나 공백으로만 이루어질 수 없습니다.")]
    EmptyAlias,
    #[error("표준명과 같은 이름을 별칭으로 등록할 수 없습니다.")]
    AliasMatchesName,
    #[error("이 엔티티에 이미 등록된 별칭입니다.")]
    DuplicateAlias,
    #[error("식별자가 같은 엔티티끼리는 병합할 수 없습니다.")]
    SelfMerge,
}
