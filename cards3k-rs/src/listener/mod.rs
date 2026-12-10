mod log;
mod score;
mod strategy_power;
mod strategy_power_cost;

use crate::{AvatarId, Event, game::GameSessionInner};

pub use log::LogListener;
pub use score::{
    SCORE_SCALE, ScoreConfig, ScoreEffect, ScoreEffectType, ScoreEffects, ScoreListener, ScoreRank,
    ScoreResult, ScoreThresholds, score_session,
};
pub use strategy_power::{
    BASE_TURN_START_STRATEGY_POWER_RECOVERY, StrategyPowerEffect, StrategyPowerEffectType,
    StrategyPowerEffects, StrategyPowerListener, StrategyPowerRules,
};
pub use strategy_power_cost::{
    StrategyPowerCostEffect, StrategyPowerCostEffectType, StrategyPowerCostEffects,
    StrategyPowerCostListener,
};

/// 运行时事件监听器。
pub(crate) trait EventListener {
    fn on_registered(&mut self, _game: &mut GameSessionInner) {}

    fn on_event(&mut self, game: &mut GameSessionInner, event: &Event);
}

/// 对局内置监听器集合。
#[derive(Debug, Clone)]
pub enum Listener {
    Log(LogListener),
    Score(ScoreListener),
    StrategyPowerCost(StrategyPowerCostListener),
    StrategyPower(StrategyPowerListener),
}

impl Listener {
    pub(crate) fn on_registered(&mut self, game: &mut GameSessionInner) {
        match self {
            Self::Log(listener) => listener.on_registered(game),
            Self::Score(listener) => listener.on_registered(game),
            Self::StrategyPowerCost(listener) => listener.on_registered(game),
            Self::StrategyPower(listener) => listener.on_registered(game),
        }
    }

    pub(crate) fn on_event(&mut self, game: &mut GameSessionInner, event: &Event) {
        match self {
            Self::Log(listener) => listener.on_event(game, event),
            Self::Score(listener) => listener.on_event(game, event),
            Self::StrategyPowerCost(listener) => listener.on_event(game, event),
            Self::StrategyPower(listener) => listener.on_event(game, event),
        }
    }

    pub fn score_result(&self, player_avatar_id: AvatarId) -> Option<&ScoreResult> {
        match self {
            Self::Score(listener) => listener.score_result(player_avatar_id),
            _ => None,
        }
    }

    pub fn current_score(&self, avatar_id: AvatarId) -> Option<i64> {
        match self {
            Self::Score(listener) => listener.current_score(avatar_id),
            _ => None,
        }
    }
}

impl From<LogListener> for Listener {
    fn from(listener: LogListener) -> Self {
        Self::Log(listener)
    }
}

impl From<ScoreListener> for Listener {
    fn from(listener: ScoreListener) -> Self {
        Self::Score(listener)
    }
}

impl From<StrategyPowerListener> for Listener {
    fn from(listener: StrategyPowerListener) -> Self {
        Self::StrategyPower(listener)
    }
}

impl From<StrategyPowerCostListener> for Listener {
    fn from(listener: StrategyPowerCostListener) -> Self {
        Self::StrategyPowerCost(listener)
    }
}
