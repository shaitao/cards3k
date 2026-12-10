use std::collections::BTreeSet;

/// 牌型规则修正类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmendType {
    /// 普通同牌型点数相同时也可以压制，不影响炸弹和王炸。
    EqualRankCanBeatNormal,
    /// 顺子允许最多跳过一个中间点数。
    GappedStraight,
}

/// 一组当前生效的牌型规则修正。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Amends {
    types: BTreeSet<AmendType>,
}

impl Amends {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_types(types: impl IntoIterator<Item = AmendType>) -> Self {
        Self {
            types: types.into_iter().collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn contains(&self, amend_type: AmendType) -> bool {
        self.types.contains(&amend_type)
    }

    pub fn insert(&mut self, amend_type: AmendType) -> bool {
        self.types.insert(amend_type)
    }

    pub fn iter(&self) -> impl Iterator<Item = AmendType> + '_ {
        self.types.iter().copied()
    }
}
