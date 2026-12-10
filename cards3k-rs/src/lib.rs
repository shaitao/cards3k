pub mod action;
pub mod ai;
pub mod avatar;
pub mod basic_action;
pub mod battle;
pub mod card;
pub mod error;
pub mod event;
pub mod game;
pub mod hand;
pub mod listener;
pub mod pattern;
pub mod pool;
pub mod ruler;
pub mod skill;
pub mod view;

pub use action::Action;
pub use ai::{HardAi, SimpleAi};
pub use avatar::{
    Avatar, AvatarId, AvatarPlayState, DEFAULT_STRATEGY_POWER_COST_COEFFICIENT_PERCENT,
    DEFAULT_STRATEGY_POWER_INITIAL, DEFAULT_STRATEGY_POWER_MAX, MIN_STRATEGY_POWER_SKILL_COST,
    STRATEGY_POWER_SCALE, StrategyPower,
};
pub use basic_action::{BASIC_ACTION_COUNT, BasicActionId};
pub use battle::{
    DEFAULT_BATTLE_DRAW_COUNT, battle, battle_with_draw_count,
    battle_with_draw_count_and_score_config,
};
pub use card::{Card, CardId, OrderRule, Rank, Suit};
pub use error::Card3KError;
pub use event::Event;
pub use game::{GameSession, WaitingFor};
pub use hand::Hand;
pub use listener::{
    BASE_TURN_START_STRATEGY_POWER_RECOVERY, Listener, LogListener, SCORE_SCALE, ScoreConfig,
    ScoreEffect, ScoreEffectType, ScoreEffects, ScoreListener, ScoreRank, ScoreResult,
    ScoreThresholds, StrategyPowerCostEffect, StrategyPowerCostEffectType,
    StrategyPowerCostEffects, StrategyPowerCostListener, StrategyPowerEffect,
    StrategyPowerEffectType, StrategyPowerEffects, StrategyPowerListener, StrategyPowerRules,
    score_session,
};
pub use pattern::{AmendType, Amends, Pattern, PatternKind, PatternRecognition, PatternStrength};
pub use pool::Pool;
pub use ruler::{RejectReason, available_patterns, best_pattern, check_pattern, recognize_pattern};
pub use skill::{Skill, SkillKind};
pub use view::AvatarVisibleState;

pub const GAME_TITLE: &str = "Cards3K";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameConfig {}
