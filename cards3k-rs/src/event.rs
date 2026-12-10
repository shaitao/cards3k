use crate::{
    Action, AvatarId, Card, Pattern, RejectReason, ScoreEffectType, SkillKind, WaitingFor,
};

/// 对局运行过程中产生的事件。
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// 多个事件在同一批次内发生，供表现层并行动画。
    Parallel(Vec<Event>),
    /// 一场对局开始。
    GameStarted,
    /// 一个出牌主体获得起手牌。
    CardsDealt {
        avatar_id: AvatarId,
        cards: Vec<Card>,
    },
    /// 一个出牌主体的手牌发生牌面变化，但物理卡牌身份不变。
    CardTransformed {
        avatar_id: AvatarId,
        from: Card,
        to: Card,
    },
    /// 一场对局结束。
    GameEnded { winner: AvatarId },
    /// 一个出牌主体的回合开始。
    TurnStarted { avatar_id: AvatarId },
    /// 一个出牌主体的回合结束。
    TurnEnded { avatar_id: AvatarId },
    /// 等待外部输入。
    Wait(WaitingFor),
    /// 一个出牌主体最终打出牌型。
    CardsPlayed {
        avatar_id: AvatarId,
        pattern: Pattern,
    },
    /// 一个出牌主体触发了计分装备效果。
    ScoreEffectTriggered {
        avatar_id: AvatarId,
        source_id: i64,
        effect_type: ScoreEffectType,
        score_bonus_units: i64,
        multiplier_bonus: i64,
    },
    /// 一个出牌主体的策力发生变化。
    StrategyPowerChanged {
        avatar_id: AvatarId,
        source_id: i64,
        amount: i64,
    },
    /// 一个出牌主体的技能策力消耗系数发生变化。
    StrategyPowerCostChanged {
        avatar_id: AvatarId,
        source_id: i64,
        skill: Option<SkillKind>,
        coefficient_delta_percent: i64,
    },
    /// 一个出牌主体最终选择不出。
    TurnPassed { avatar_id: AvatarId },
    /// 一个出牌主体最终超时。
    TurnTimedOut { avatar_id: AvatarId },
    /// 当前会话状态接受了玩家动作。
    ActionAccepted { action: Action },
    /// 当前会话状态拒绝了玩家动作。
    ActionRejected {
        action: Action,
        reason: RejectReason,
    },
}
