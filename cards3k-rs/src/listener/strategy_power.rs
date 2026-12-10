use crate::{
    AvatarId, DEFAULT_STRATEGY_POWER_INITIAL, DEFAULT_STRATEGY_POWER_MAX, Event,
    STRATEGY_POWER_SCALE, SkillKind, game::GameSessionInner,
};

use super::EventListener;

pub const BASE_TURN_START_STRATEGY_POWER_RECOVERY: i64 = 4 * STRATEGY_POWER_SCALE;

/// 对局基础策力规则，数值使用策力的内部定点单位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrategyPowerRules {
    pub initial: i64,
    pub max: i64,
    pub illusion_cost: i64,
    /// 同一角色从第二个回合开始生效。
    pub turn_start_recovery: i64,
    /// 回合结束时发给刚行动的角色。
    pub turn_end_recovery: i64,
}

impl Default for StrategyPowerRules {
    fn default() -> Self {
        Self {
            initial: DEFAULT_STRATEGY_POWER_INITIAL,
            max: DEFAULT_STRATEGY_POWER_MAX,
            illusion_cost: SkillKind::Illusion.strategy_power_cost(),
            turn_start_recovery: BASE_TURN_START_STRATEGY_POWER_RECOVERY,
            turn_end_recovery: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StrategyPowerEffectType {
    BattleStartBonus { amount: i64 },
    TurnStartBonus { amount: i64 },
}

impl StrategyPowerEffectType {
    const fn amount_for_trigger(self, trigger: StrategyPowerTrigger) -> Option<i64> {
        match (self, trigger) {
            (Self::BattleStartBonus { amount }, StrategyPowerTrigger::BattleStart)
            | (Self::TurnStartBonus { amount }, StrategyPowerTrigger::TurnStart) => Some(amount),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrategyPowerEffect {
    source_id: i64,
    effect_type: StrategyPowerEffectType,
}

impl StrategyPowerEffect {
    pub const NO_SOURCE_ID: i64 = 0;

    pub const fn new(source_id: i64, effect_type: StrategyPowerEffectType) -> Self {
        Self {
            source_id,
            effect_type,
        }
    }

    pub const fn without_source(effect_type: StrategyPowerEffectType) -> Self {
        Self::new(Self::NO_SOURCE_ID, effect_type)
    }

    pub const fn source_id(self) -> i64 {
        self.source_id
    }

    pub const fn effect_type(self) -> StrategyPowerEffectType {
        self.effect_type
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StrategyPowerEffects {
    effects: Vec<StrategyPowerEffect>,
}

impl StrategyPowerEffects {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_types(types: impl IntoIterator<Item = StrategyPowerEffectType>) -> Self {
        Self::from_effects(types.into_iter().map(StrategyPowerEffect::without_source))
    }

    pub fn from_effects(effects: impl IntoIterator<Item = StrategyPowerEffect>) -> Self {
        Self {
            effects: effects.into_iter().collect(),
        }
    }

    pub fn iter_effects(&self) -> impl Iterator<Item = StrategyPowerEffect> + '_ {
        self.effects.iter().copied()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StrategyPowerListener;

impl StrategyPowerListener {
    pub const fn new() -> Self {
        Self
    }
}

impl EventListener for StrategyPowerListener {
    fn on_event(&mut self, game: &mut GameSessionInner, event: &Event) {
        match event {
            Event::Parallel(events) => {
                for event in events {
                    self.on_event(game, event);
                }
            }
            Event::GameStarted => {
                let avatar_ids = game.avatar_ids();
                for avatar_id in avatar_ids.into_iter().rev() {
                    push_strategy_power_events(game, avatar_id, StrategyPowerTrigger::BattleStart);
                }
            }
            Event::TurnStarted { avatar_id } => {
                push_strategy_power_events(game, *avatar_id, StrategyPowerTrigger::TurnStart);
            }
            Event::TurnEnded { avatar_id } if game.strategy_power_rules.turn_end_recovery != 0 => {
                push_strategy_power_events(game, *avatar_id, StrategyPowerTrigger::TurnEnd);
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrategyPowerTrigger {
    BattleStart,
    TurnStart,
    TurnEnd,
}

fn push_strategy_power_events(
    game: &mut GameSessionInner,
    avatar_id: AvatarId,
    trigger: StrategyPowerTrigger,
) {
    if trigger == StrategyPowerTrigger::TurnStart && !has_started_turn_before(game, avatar_id) {
        return;
    }

    let Some(avatar) = game
        .avatars()
        .iter()
        .find(|avatar| avatar.id() == avatar_id)
    else {
        return;
    };

    let mut current = avatar.current_strategy_power();
    let max = avatar.max_strategy_power().max(0);
    let base = match trigger {
        StrategyPowerTrigger::BattleStart => 0,
        StrategyPowerTrigger::TurnStart => game.strategy_power_rules.turn_start_recovery,
        StrategyPowerTrigger::TurnEnd => game.strategy_power_rules.turn_end_recovery,
    };
    let bonuses = avatar
        .strategy_power_effects()
        .iter_effects()
        .filter_map(|effect| {
            Some((
                effect.source_id(),
                effect.effect_type().amount_for_trigger(trigger)?,
            ))
        });
    let events = std::iter::once((StrategyPowerEffect::NO_SOURCE_ID, base))
        .chain(bonuses)
        .filter_map(|(source_id, amount)| {
            let applied = (current + amount).clamp(0, max) - current;
            if applied == 0 {
                return None;
            }

            current += applied;
            Some(Event::StrategyPowerChanged {
                avatar_id,
                source_id,
                amount: applied,
            })
        })
        .collect::<Vec<_>>();

    if events.is_empty() {
        return;
    }

    game.push_front_event(Event::Parallel(events));
}

fn has_started_turn_before(game: &GameSessionInner, avatar_id: AvatarId) -> bool {
    game.event_history()
        .iter()
        .filter(|event| matches!(event, Event::TurnStarted { avatar_id: id } if *id == avatar_id))
        .count()
        > 1
}
