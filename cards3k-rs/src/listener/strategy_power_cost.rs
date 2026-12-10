use crate::{Action, AvatarId, Event, SkillKind, game::GameSessionInner};

use super::EventListener;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StrategyPowerCostEffectType {
    BattleStartCoefficient { delta_percent: i64 },
    SkillUsedCoefficient { delta_percent: i64 },
}

impl StrategyPowerCostEffectType {
    const fn coefficient_delta_percent_for_trigger(
        self,
        trigger: StrategyPowerCostTrigger,
    ) -> Option<(Option<SkillKind>, i64)> {
        match (self, trigger) {
            (
                Self::BattleStartCoefficient { delta_percent },
                StrategyPowerCostTrigger::BattleStart,
            ) => Some((None, delta_percent)),
            (
                Self::SkillUsedCoefficient { delta_percent },
                StrategyPowerCostTrigger::SkillUsed { skill },
            ) => Some((Some(skill), delta_percent)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrategyPowerCostEffect {
    source_id: i64,
    effect_type: StrategyPowerCostEffectType,
}

impl StrategyPowerCostEffect {
    pub const fn new(source_id: i64, effect_type: StrategyPowerCostEffectType) -> Self {
        Self {
            source_id,
            effect_type,
        }
    }

    pub const fn source_id(self) -> i64 {
        self.source_id
    }

    pub const fn effect_type(self) -> StrategyPowerCostEffectType {
        self.effect_type
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StrategyPowerCostEffects {
    effects: Vec<StrategyPowerCostEffect>,
}

impl StrategyPowerCostEffects {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_effects(effects: impl IntoIterator<Item = StrategyPowerCostEffect>) -> Self {
        Self {
            effects: effects.into_iter().collect(),
        }
    }

    pub fn iter_effects(&self) -> impl Iterator<Item = StrategyPowerCostEffect> + '_ {
        self.effects.iter().copied()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StrategyPowerCostListener;

impl StrategyPowerCostListener {
    pub const fn new() -> Self {
        Self
    }
}

impl EventListener for StrategyPowerCostListener {
    fn on_event(&mut self, game: &mut GameSessionInner, event: &Event) {
        match event {
            Event::Parallel(events) => {
                for event in events {
                    self.on_event(game, event);
                }
            }
            Event::GameStarted => {
                game.reset_avatars_strategy_power_cost();

                let avatar_ids = game.avatar_ids();
                for avatar_id in avatar_ids.into_iter().rev() {
                    push_strategy_power_cost_events(
                        game,
                        avatar_id,
                        StrategyPowerCostTrigger::BattleStart,
                    );
                }
            }
            Event::ActionAccepted {
                action: Action::UseSkill { avatar_id, skill },
            } => {
                push_strategy_power_cost_events(
                    game,
                    *avatar_id,
                    StrategyPowerCostTrigger::SkillUsed { skill: *skill },
                );
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrategyPowerCostTrigger {
    BattleStart,
    SkillUsed { skill: SkillKind },
}

fn push_strategy_power_cost_events(
    game: &mut GameSessionInner,
    avatar_id: AvatarId,
    trigger: StrategyPowerCostTrigger,
) {
    let Some(avatar) = game
        .avatars()
        .iter()
        .find(|avatar| avatar.id() == avatar_id)
    else {
        return;
    };

    let events = avatar
        .strategy_power_cost_effects()
        .iter_effects()
        .filter_map(|effect| {
            let (skill, coefficient_delta_percent) = effect
                .effect_type()
                .coefficient_delta_percent_for_trigger(trigger)?;
            if coefficient_delta_percent == 0 {
                return None;
            }

            Some(Event::StrategyPowerCostChanged {
                avatar_id,
                source_id: effect.source_id(),
                skill,
                coefficient_delta_percent,
            })
        })
        .collect::<Vec<_>>();

    if events.is_empty() {
        return;
    }

    game.push_front_event(Event::Parallel(events));
}
