//! 식별자, 유형, 별칭과 주변 관계를 대조해 같은 대상을 가리키는지 판정한다.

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
