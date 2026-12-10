use crate::{Amends, AvatarId, Hand, Pattern};

/// 某个出牌主体当前可见的对局信息。
#[derive(Debug, Clone)]
pub struct AvatarVisibleState<'a> {
    avatar_id: AvatarId,
    hand: &'a Hand,
    opponent_pattern: Option<&'a Pattern>,
    amends: Amends,
}

impl<'a> AvatarVisibleState<'a> {
    pub fn new(
        avatar_id: AvatarId,
        hand: &'a Hand,
        opponent_pattern: Option<&'a Pattern>,
        amends: Amends,
    ) -> Self {
        Self {
            avatar_id,
            hand,
            opponent_pattern,
            amends,
        }
    }

    pub const fn avatar_id(&self) -> AvatarId {
        self.avatar_id
    }

    pub const fn hand(&self) -> &'a Hand {
        self.hand
    }

    pub const fn opponent_pattern(&self) -> Option<&'a Pattern> {
        self.opponent_pattern
    }

    pub const fn amends(&self) -> &Amends {
        &self.amends
    }
}
