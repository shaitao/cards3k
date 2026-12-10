use crate::{AvatarId, Card, SkillKind};

/// 玩家向对局提交的动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// 不提交玩家动作，只推进对局事件队列。
    Continue,
    /// 使用技能打出一组卡牌，由规则器识别最终牌型。
    PlayCards {
        avatar_id: AvatarId,
        skill: Option<SkillKind>,
        cards: Vec<Card>,
    },
    /// 使用一个技能，但尚不提交出牌。
    UseSkill {
        avatar_id: AvatarId,
        skill: SkillKind,
    },
    /// 当前轮次要不起或选择不要。
    Pass { avatar_id: AvatarId },
    /// 当前轮次等待玩家输入超时。
    Timeout { avatar_id: AvatarId },
}

impl Action {
    pub const fn avatar_id(&self) -> Option<AvatarId> {
        match self {
            Self::PlayCards { avatar_id, .. }
            | Self::UseSkill { avatar_id, .. }
            | Self::Pass { avatar_id }
            | Self::Timeout { avatar_id } => Some(*avatar_id),
            Self::Continue => None,
        }
    }
}
