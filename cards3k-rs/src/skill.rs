use crate::{
    AvatarId, Event, GameSession, RejectReason, STRATEGY_POWER_SCALE, StrategyPowerEffect, Suit,
    WaitingFor,
};

/// 技能类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SkillKind {
    /// 幻术：将自己随机一张非王手牌变成万能牌。
    Illusion,
}

impl SkillKind {
    pub const fn strategy_power_cost(self) -> i64 {
        match self {
            Self::Illusion => 20 * STRATEGY_POWER_SCALE,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Illusion => "illusion",
        }
    }

    pub(crate) fn check_action(
        self,
        session: &GameSession,
        avatar_id: AvatarId,
    ) -> Option<RejectReason> {
        match self {
            Self::Illusion => {
                let Some(hand) = session.avatar_hand_cards(avatar_id) else {
                    return Some(RejectReason::PlayerHasNoAvatar);
                };

                if hand.iter().any(|card| card.can_become_wildcard()) {
                    self.check_strategy_power(session, avatar_id)
                } else {
                    Some(RejectReason::SkillHasNoTarget)
                }
            }
        }
    }

    pub(crate) fn events_for_action(
        self,
        session: &mut GameSession,
        avatar_id: AvatarId,
    ) -> Result<Vec<Event>, RejectReason> {
        match self {
            Self::Illusion => illusion_events(session, avatar_id),
        }
    }

    fn check_strategy_power(
        self,
        session: &GameSession,
        avatar_id: AvatarId,
    ) -> Option<RejectReason> {
        let Some(current) = session.avatar_current_strategy_power(avatar_id) else {
            return Some(RejectReason::PlayerHasNoAvatar);
        };
        let Some(cost) = session.avatar_strategy_power_cost(avatar_id, self) else {
            return Some(RejectReason::PlayerHasNoAvatar);
        };

        if current >= cost {
            None
        } else {
            Some(RejectReason::InsufficientStrategyPower)
        }
    }
}

/// 出牌主体拥有的技能实例。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    kind: SkillKind,
}

impl Skill {
    pub const fn new(kind: SkillKind) -> Self {
        Self { kind }
    }

    pub const fn kind(&self) -> SkillKind {
        self.kind
    }
}

fn illusion_events(
    session: &mut GameSession,
    avatar_id: AvatarId,
) -> Result<Vec<Event>, RejectReason> {
    let cost = session
        .avatar_strategy_power_cost(avatar_id, SkillKind::Illusion)
        .ok_or(RejectReason::PlayerHasNoAvatar)?;
    let current = session
        .avatar_current_strategy_power(avatar_id)
        .ok_or(RejectReason::PlayerHasNoAvatar)?;
    if current < cost {
        return Err(RejectReason::InsufficientStrategyPower);
    }

    let hand = session
        .avatar_hand_cards(avatar_id)
        .ok_or(RejectReason::PlayerHasNoAvatar)?;
    let candidates = hand
        .iter()
        .copied()
        .filter(|card| card.can_become_wildcard())
        .collect::<Vec<_>>();

    if candidates.is_empty() {
        return Err(RejectReason::SkillHasNoTarget);
    }

    let from = candidates[session.random_index(candidates.len())];
    let to = from.change_to(Suit::Wildcard, from.rank());

    Ok(vec![
        Event::StrategyPowerChanged {
            avatar_id,
            source_id: StrategyPowerEffect::NO_SOURCE_ID,
            amount: -cost,
        },
        Event::CardTransformed {
            avatar_id,
            from,
            to,
        },
        Event::Wait(WaitingFor::AvatarAction { avatar_id }),
    ])
}
