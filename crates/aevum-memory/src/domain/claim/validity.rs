//! 주장에 명시된 적용 기간과 경계 조건을 정의한다.

use std::time::SystemTime;

use thiserror::Error;

/// 종료 시각이 시작 시각과 같거나 더 이른 적용 기간.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("적용 시작 시각({from:?})은 종료 시각({to:?})보다 앞서야 합니다.")]
pub struct InvalidValidityRange {
    pub from: SystemTime,
    pub to: SystemTime,
}

/// 시작 시각을 포함하고 종료 시각을 제외하는 주장의 적용 기간.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Validity {
    from: SystemTime,
    to: Option<SystemTime>,
}

impl Validity {
    /// 종료 시각이 정해지지 않았으면 `to`에 `None`을 전달한다.
    pub fn new(from: SystemTime, to: Option<SystemTime>) -> Result<Self, InvalidValidityRange> {
        if let Some(to) = to
            && to <= from
        {
            return Err(InvalidValidityRange { from, to });
        }
        Ok(Self { from, to })
    }

    pub fn from(&self) -> SystemTime {
        self.from
    }

    pub fn to(&self) -> Option<SystemTime> {
        self.to
    }

    /// 지정한 시각이 이 기간 안에 있는지 확인한다.
    pub fn contains(&self, at: SystemTime) -> bool {
        self.from <= at && self.to.is_none_or(|to| at < to)
    }
}
