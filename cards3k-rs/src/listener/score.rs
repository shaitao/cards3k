use crate::{
    AvatarId, AvatarPlayState, Event, Pattern, PatternKind, Rank, Suit,
    game::{GameSession, GameSessionInner},
};
use std::collections::BTreeSet;

use super::EventListener;

/// Shared scale: 1 point = 100 units; multiplier/percent values use 100 as 1.0.
pub const SCORE_SCALE: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreConfig {
    pub level_index: i64,
    pub thresholds: ScoreThresholds,
    /// Bet multiplier, where 100 means 1x.
    pub bet_multiplier: i64,
}

impl ScoreConfig {
    pub const fn new(level_index: i64, bet_multiplier: i64) -> Self {
        Self {
            level_index,
            thresholds: score_thresholds(level_index),
            bet_multiplier,
        }
    }

    pub const fn with_thresholds(
        level_index: i64,
        thresholds: ScoreThresholds,
        bet_multiplier: i64,
    ) -> Self {
        Self {
            level_index,
            thresholds,
            bet_multiplier,
        }
    }
}

impl Default for ScoreConfig {
    fn default() -> Self {
        Self::new(0, SCORE_SCALE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreRank {
    B,
    A,
    S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreThresholds {
    pub b_score_units: i64,
    pub a_score_units: i64,
    pub s_score_units: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreResult {
    pub rank: ScoreRank,
    pub level_index: i64,
    pub bet_multiplier: i64,
    pub thresholds: ScoreThresholds,
    pub enemy_remain_card_count: i64,
    pub enemy_remain_score_units: i64,
    pub pattern_score_units: i64,
    pub skill_score_units: i64,
    pub rating_score_units: i64,
    pub settlement_score_units: i64,
}

impl ScoreResult {
    pub const fn rating_score(&self) -> i64 {
        round_score_units_to_points(self.rating_score_units)
    }

    pub const fn settlement_score(&self) -> i64 {
        round_score_units_to_points(self.settlement_score_units)
    }
}

/// 结算计分监听器。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScoreListener {
    scores: Vec<AvatarScore>,
}

impl ScoreListener {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn score_result(&self, player_avatar_id: AvatarId) -> Option<&ScoreResult> {
        self.avatar_score(player_avatar_id)?.result.as_ref()
    }

    pub fn current_score(&self, avatar_id: AvatarId) -> Option<i64> {
        self.avatar_score(avatar_id).map(AvatarScore::current_score)
    }

    fn reset_for(&mut self, game: &GameSessionInner) {
        self.scores = game
            .avatars()
            .iter()
            .map(|avatar| AvatarScore::new(avatar.id()))
            .collect();
    }

    fn add_play_score(
        &mut self,
        game: &mut GameSessionInner,
        avatar_id: AvatarId,
        pattern: &Pattern,
    ) {
        let Some(score_index) = self.score_index(avatar_id) else {
            return;
        };
        let Some(score_effects) = game.avatar_score_effects(avatar_id) else {
            return;
        };

        let previous_pattern = previous_played_pattern(game, avatar_id).cloned();
        let enemy_hand_card_count = enemy_hand_card_count(game, avatar_id).unwrap_or(0);
        let wins_with_play = game.avatar_has_empty_hand(avatar_id);
        let play_context = PlayScoreContext {
            previous_pattern: previous_pattern.as_ref(),
            enemy_hand_card_count,
            wins_with_play,
        };

        let change;
        {
            let score = &mut self.scores[score_index];
            change = score.apply_play_score(pattern, &score_effects, play_context);
        }

        push_score_effect_triggered_events(game, avatar_id, change.triggered_effects);
    }

    fn finalize_winner(&mut self, game: &GameSessionInner, winner: AvatarId) {
        let Some(score_index) = self.score_index(winner) else {
            return;
        };
        let Some(enemy_remain_card_count) = game
            .avatars()
            .iter()
            .find(|avatar| avatar.id() != winner)
            .map(|avatar| avatar.hand().cards().len() as i64)
        else {
            return;
        };

        let score = &self.scores[score_index];
        let Some(score_effects) = game.avatar_score_effects(winner) else {
            return;
        };
        let result = build_score_result(
            game.score_config(),
            enemy_remain_card_count,
            score,
            &score_effects,
        );
        self.scores[score_index].result = Some(result);
    }

    fn avatar_score(&self, avatar_id: AvatarId) -> Option<&AvatarScore> {
        self.scores
            .iter()
            .find(|score| score.avatar_id == avatar_id)
    }

    fn score_index(&self, avatar_id: AvatarId) -> Option<usize> {
        self.scores
            .iter()
            .position(|score| score.avatar_id == avatar_id)
    }
}

impl EventListener for ScoreListener {
    fn on_registered(&mut self, game: &mut GameSessionInner) {
        self.reset_for(game);
    }

    fn on_event(&mut self, game: &mut GameSessionInner, event: &Event) {
        match event {
            Event::Parallel(events) => {
                for event in events {
                    self.on_event(game, event);
                }
            }
            Event::GameStarted => self.reset_for(game),
            Event::CardsPlayed { avatar_id, pattern } => {
                self.add_play_score(game, *avatar_id, pattern);
            }
            Event::GameEnded { winner } => self.finalize_winner(game, *winner),
            _ => {}
        }
    }
}

pub fn score_session(session: &GameSession, player_avatar_id: AvatarId) -> Option<ScoreResult> {
    session.score_result(player_avatar_id).cloned()
}

pub const fn score_thresholds(level_index: i64) -> ScoreThresholds {
    ScoreThresholds {
        b_score_units: 0,
        a_score_units: threshold_score_units(50, level_index),
        s_score_units: threshold_score_units(100, level_index),
    }
}

pub const fn round_score_units_to_points(score_units: i64) -> i64 {
    (score_units + SCORE_SCALE / 2) / SCORE_SCALE
}

/// 计分效果类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScoreEffectType {
    /// 出牌中每张指定花色牌额外加分。
    SuitPatternBonus { suit: Suit },
    /// 出牌包含 A 时，本次牌型得分获得额外倍率。
    AcePatternMultiplier,
    /// 出牌中每张 3 到 9 额外加分。
    LowRankPatternBonus,
    /// 出牌中每张 10 到 2 额外加分。
    HighRankPatternBonus,
    /// 打出对子时额外加分。
    PairBonus,
    /// 打出三张、三带一或三带二时额外加分。
    TripleFamilyBonus,
    /// 打出顺子时额外加分。
    StraightBonus,
    /// 打出连对时额外加分。
    PairSequenceBonus,
    /// 打出飞机时额外加分。
    AirplaneBonus,
    /// 压制对方出牌时额外加分。
    SuppressBonus,
    /// 每局第一次压制对方出牌时额外加分。
    FirstSuppressBonus,
    /// 压制对方且对方剩余手牌较多时额外加分。
    ChaseLargeEnemyHandBonus,
    /// 打出含红桃的对子时额外加分。
    HeartPairBonus,
    /// 结算分获得额外倍率，并使用结算分判断评级。
    SettlementScoreMultiplier120,
    /// 对方剩余手牌分获得额外倍率。
    EnemyRemainScoreMultiplier150,
    /// 评级分处于 A 到 S 之间时获得额外倍率。
    RescueRatingMultiplier140,
    /// 打出的牌中包含万能牌时额外加分。
    WildcardPatternBonus,
    /// 飞机翅膀按更高分值计入基础牌型分。
    AirplaneWingBonus,
    /// 打出对子或连对时额外加分。
    TwinStrandSwords,
    /// 压制时如果出牌张数不多于对方，额外加分。
    PrecisionSuppressBonus,
    /// 以顺子、连对或飞机获胜时额外加分。
    FinalSequenceWinBonus,
    /// 每种牌型第一次打出时额外加分，最多记录六种。
    FirstEachPatternKindBonus,
    /// 打出四连以上连对时额外加分。
    LongPairSequenceBonus,
    /// 打出七张以上顺子时额外加分。
    LongStraightBonus,
    /// 打出三带一或三带二时额外加分，带黑桃再加分。
    ZhangbaSnakeSpearBonus,
    /// 打出包含 K 或 A 的顺子时额外加分。
    YitianStraightBonus,
    /// 获胜且对方剩余手牌较多时额外加分。
    RedHareWinBonus,
    /// 每局第一次打出炸弹时额外加分。
    FirstBombBonus,
    /// 每局第一次打出炸弹时额外提升结算倍率。
    FirstBombBetMultiplierBonus,
    /// 打出较高点数的三张、三带一或三带二时额外加分。
    HighTripleFamilyBonus,
    /// 打出炸弹时额外加分。
    BombBonus,
    /// 本局打出过顺子、连对和飞机后，获胜结算额外加分。
    CompleteSequenceSetBonus,
    /// 用较高单牌压制单牌时额外加分。
    HighSingleSuppressBonus,
    /// 打出连对或飞机时，本次牌型得分获得额外倍率。
    ContinuousPatternMultiplier,
    /// 打出顺子时，本次牌型得分获得额外倍率。
    StraightPatternMultiplier200,
}

/// A score effect with its original gameplay source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScoreEffect {
    source_id: i64,
    effect_type: ScoreEffectType,
}

impl ScoreEffect {
    pub const NO_SOURCE_ID: i64 = 0;

    pub const fn new(source_id: i64, effect_type: ScoreEffectType) -> Self {
        Self {
            source_id,
            effect_type,
        }
    }

    pub const fn without_source(effect_type: ScoreEffectType) -> Self {
        Self::new(Self::NO_SOURCE_ID, effect_type)
    }

    pub const fn source_id(self) -> i64 {
        self.source_id
    }

    pub const fn effect_type(self) -> ScoreEffectType {
        self.effect_type
    }
}

/// 一组当前生效的计分效果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreEffects {
    effects: Vec<ScoreEffect>,
}

impl ScoreEffects {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_types(types: impl IntoIterator<Item = ScoreEffectType>) -> Self {
        Self::from_effects(types.into_iter().map(ScoreEffect::without_source))
    }

    pub fn from_effects(effects: impl IntoIterator<Item = ScoreEffect>) -> Self {
        Self {
            effects: effects.into_iter().collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.effects.is_empty()
    }

    pub fn contains(&self, effect_type: ScoreEffectType) -> bool {
        self.effects
            .iter()
            .any(|effect| effect.effect_type == effect_type)
    }

    pub fn count(&self, effect_type: ScoreEffectType) -> i64 {
        self.effects
            .iter()
            .filter(|effect| effect.effect_type == effect_type)
            .count() as i64
    }

    pub fn insert(&mut self, effect_type: ScoreEffectType) -> bool {
        self.insert_effect(ScoreEffect::without_source(effect_type))
    }

    pub fn insert_effect(&mut self, effect: ScoreEffect) -> bool {
        self.effects.push(effect);
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = ScoreEffectType> + '_ {
        self.effects.iter().copied().map(ScoreEffect::effect_type)
    }

    pub fn iter_effects(&self) -> impl Iterator<Item = ScoreEffect> + '_ {
        self.effects.iter().copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AvatarScore {
    avatar_id: AvatarId,
    pattern_score_units: i64,
    skill_score_units: i64,
    bet_multiplier_bonus: i64,
    first_suppress_bonus_used: bool,
    first_bomb_bonus_used: bool,
    first_bomb_bet_multiplier_used: bool,
    first_pattern_kind_bonus_count: i64,
    played_pattern_kinds: BTreeSet<ScorePatternKind>,
    played_straight: bool,
    played_pair_sequence: bool,
    played_airplane: bool,
    result: Option<ScoreResult>,
}

impl AvatarScore {
    fn new(avatar_id: AvatarId) -> Self {
        Self {
            avatar_id,
            pattern_score_units: 0,
            skill_score_units: 0,
            bet_multiplier_bonus: 0,
            first_suppress_bonus_used: false,
            first_bomb_bonus_used: false,
            first_bomb_bet_multiplier_used: false,
            first_pattern_kind_bonus_count: 0,
            played_pattern_kinds: BTreeSet::new(),
            played_straight: false,
            played_pair_sequence: false,
            played_airplane: false,
            result: None,
        }
    }

    fn apply_play_score(
        &mut self,
        pattern: &Pattern,
        score_effects: &ScoreEffects,
        context: PlayScoreContext<'_>,
    ) -> PlayScoreChange {
        self.record_played_pattern(pattern);

        let mut change = PlayScoreChange::new(pattern);
        let first_suppress_available =
            context.previous_pattern.is_some() && !self.first_suppress_bonus_used;
        let first_bomb_available = is_bomb(pattern) && !self.first_bomb_bonus_used;
        let first_bomb_bet_multiplier_available =
            is_bomb(pattern) && !self.first_bomb_bet_multiplier_used;
        let pattern_kind = score_pattern_kind(pattern);
        let first_each_pattern_kind_available = self.first_pattern_kind_bonus_count < 6
            && !self.played_pattern_kinds.contains(&pattern_kind);

        let mut airplane_wing_bonus_applied = false;
        let mut first_suppress_triggered = false;
        let mut first_bomb_triggered = false;
        let mut first_bomb_bet_multiplier_triggered = false;
        let mut first_each_pattern_kind_triggered = false;

        for effect in score_effects.iter_effects() {
            match effect.effect_type() {
                ScoreEffectType::SuitPatternBonus { suit } => {
                    change.add_bonus_score(effect, count_cards_with_suit(pattern, suit));
                }
                ScoreEffectType::AcePatternMultiplier if contains_rank(pattern, Rank::Ace) => {
                    change.add_multiplier_bonus(effect, 50);
                }
                ScoreEffectType::LowRankPatternBonus => {
                    change.add_bonus_score(
                        effect,
                        count_cards_with_rank_between(pattern, Rank::Three, Rank::Nine),
                    );
                }
                ScoreEffectType::HighRankPatternBonus => {
                    change.add_bonus_score(
                        effect,
                        count_cards_with_rank_between(pattern, Rank::Ten, Rank::Two),
                    );
                }
                ScoreEffectType::PairBonus if is_pair(pattern) => {
                    change.add_bonus_score(effect, 2);
                }
                ScoreEffectType::TripleFamilyBonus if is_triple_family(pattern) => {
                    change.add_bonus_score(effect, 3);
                }
                ScoreEffectType::StraightBonus if is_straight(pattern) => {
                    change.add_bonus_score(effect, 4);
                }
                ScoreEffectType::PairSequenceBonus if is_pair_sequence(pattern) => {
                    change.add_bonus_score(effect, 4);
                }
                ScoreEffectType::AirplaneBonus if is_airplane(pattern) => {
                    change.add_bonus_score(effect, 5);
                }
                ScoreEffectType::SuppressBonus if context.previous_pattern.is_some() => {
                    change.add_bonus_score(effect, 2);
                }
                ScoreEffectType::FirstSuppressBonus if first_suppress_available => {
                    change.add_bonus_score(effect, 6);
                    first_suppress_triggered = true;
                }
                ScoreEffectType::ChaseLargeEnemyHandBonus
                    if context.previous_pattern.is_some() && context.enemy_hand_card_count >= 8 =>
                {
                    change.add_bonus_score(effect, 3);
                }
                ScoreEffectType::HeartPairBonus
                    if is_pair(pattern) && contains_suit(pattern, Suit::Hearts) =>
                {
                    change.add_bonus_score(effect, 3);
                }
                ScoreEffectType::WildcardPatternBonus if contains_wildcard(pattern) => {
                    change.add_bonus_score(effect, 4);
                }
                ScoreEffectType::AirplaneWingBonus => {
                    let wing_card_count = airplane_wing_card_count(pattern);
                    if wing_card_count > 0 {
                        if !airplane_wing_bonus_applied {
                            let bonus_score_units = wing_card_count * (SCORE_SCALE / 2);
                            change.base_score_units += bonus_score_units;
                            airplane_wing_bonus_applied = true;
                            change.trigger_with_score_bonus(effect, bonus_score_units);
                        } else {
                            change.trigger(effect);
                        }
                    }
                }
                ScoreEffectType::TwinStrandSwords => {
                    if is_pair(pattern) {
                        change.add_bonus_score(effect, 2);
                    } else if let PatternKind::PairSequence { ranks } = pattern.kind() {
                        change.add_bonus_score(effect, ranks.len() as i64);
                    }
                }
                ScoreEffectType::PrecisionSuppressBonus
                    if context.previous_pattern.is_some_and(|previous| {
                        pattern.cards().len() <= previous.cards().len()
                    }) =>
                {
                    change.add_bonus_score(effect, 3);
                }
                ScoreEffectType::FinalSequenceWinBonus
                    if context.wins_with_play && is_sequence_family(pattern) =>
                {
                    change.add_bonus_score(effect, 8);
                }
                ScoreEffectType::FirstEachPatternKindBonus if first_each_pattern_kind_available => {
                    change.add_bonus_score(effect, 2);
                    first_each_pattern_kind_triggered = true;
                }
                ScoreEffectType::LongPairSequenceBonus if matches!(pattern.kind(), PatternKind::PairSequence { ranks } if ranks.len() >= 4) =>
                {
                    change.add_bonus_score(effect, 8);
                }
                ScoreEffectType::LongStraightBonus if matches!(pattern.kind(), PatternKind::Straight { ranks } if ranks.len() >= 7) =>
                {
                    change.add_bonus_score(effect, 8);
                }
                ScoreEffectType::ZhangbaSnakeSpearBonus if is_three_with_kicker(pattern) => {
                    let mut bonus_score = 5;
                    if kicker_contains_suit(pattern, Suit::Spades) {
                        bonus_score += 2;
                    }
                    change.add_bonus_score(effect, bonus_score);
                }
                ScoreEffectType::YitianStraightBonus
                    if is_straight(pattern)
                        && (contains_rank(pattern, Rank::King)
                            || contains_rank(pattern, Rank::Ace)) =>
                {
                    change.add_bonus_score(effect, 6);
                }
                ScoreEffectType::FirstBombBonus if first_bomb_available => {
                    change.add_bonus_score(effect, 12);
                    first_bomb_triggered = true;
                }
                ScoreEffectType::FirstBombBetMultiplierBonus
                    if first_bomb_bet_multiplier_available =>
                {
                    self.bet_multiplier_bonus += SCORE_SCALE / 2;
                    change.trigger_with_multiplier_bonus(effect, SCORE_SCALE / 2);
                    first_bomb_bet_multiplier_triggered = true;
                }
                ScoreEffectType::HighTripleFamilyBonus if high_triple_family(pattern) => {
                    change.add_bonus_score(effect, 6);
                }
                ScoreEffectType::BombBonus if is_bomb(pattern) => {
                    change.add_bonus_score(effect, 8);
                }
                ScoreEffectType::HighSingleSuppressBonus
                    if high_single_suppresses_single(pattern, context) =>
                {
                    change.add_bonus_score(effect, 8);
                }
                ScoreEffectType::ContinuousPatternMultiplier
                    if is_pair_sequence(pattern) || is_airplane(pattern) =>
                {
                    change.add_multiplier_bonus(effect, 50);
                }
                ScoreEffectType::StraightPatternMultiplier200 if is_straight(pattern) => {
                    change.add_multiplier_bonus(effect, 100);
                }
                _ => {}
            }
        }

        if first_suppress_triggered {
            self.first_suppress_bonus_used = true;
        }
        if first_each_pattern_kind_triggered {
            self.played_pattern_kinds.insert(pattern_kind);
            self.first_pattern_kind_bonus_count += 1;
        }
        if first_bomb_triggered {
            self.first_bomb_bonus_used = true;
        }
        if first_bomb_bet_multiplier_triggered {
            self.first_bomb_bet_multiplier_used = true;
        }

        let play_score_units = apply_score_multiplier(
            change.base_score_units + change.bonus_score_units,
            change.pattern_multiplier,
        );
        self.pattern_score_units += change.base_score_units;
        self.skill_score_units += play_score_units - change.base_score_units;

        change
    }

    fn current_score(&self) -> i64 {
        round_score_units_to_points(self.pattern_score_units + self.skill_score_units)
    }

    fn final_bonus_score_units(
        &self,
        score_effects: &ScoreEffects,
        enemy_remain_card_count: i64,
    ) -> i64 {
        let mut bonus_score = 0;

        let red_hare_count = score_effects.count(ScoreEffectType::RedHareWinBonus);
        if red_hare_count > 0 && enemy_remain_card_count >= 8 {
            bonus_score += 10 * red_hare_count;
        }
        let complete_sequence_set_count =
            score_effects.count(ScoreEffectType::CompleteSequenceSetBonus);
        if complete_sequence_set_count > 0
            && self.played_straight
            && self.played_pair_sequence
            && self.played_airplane
        {
            bonus_score += 15 * complete_sequence_set_count;
        }

        bonus_score * SCORE_SCALE
    }

    fn record_played_pattern(&mut self, pattern: &Pattern) {
        match pattern.kind() {
            PatternKind::Straight { .. } => self.played_straight = true,
            PatternKind::PairSequence { .. } => self.played_pair_sequence = true,
            PatternKind::Airplane { .. } => self.played_airplane = true,
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PlayScoreContext<'a> {
    previous_pattern: Option<&'a Pattern>,
    enemy_hand_card_count: i64,
    wins_with_play: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlayScoreChange {
    base_score_units: i64,
    bonus_score_units: i64,
    pattern_multiplier: i64,
    triggered_effects: Vec<ScoreEffectTrigger>,
}

impl PlayScoreChange {
    fn new(pattern: &Pattern) -> Self {
        Self {
            base_score_units: base_pattern_score_units(pattern),
            bonus_score_units: 0,
            pattern_multiplier: SCORE_SCALE,
            triggered_effects: Vec::new(),
        }
    }

    fn add_bonus_score(&mut self, effect: ScoreEffect, bonus_score: i64) {
        if bonus_score <= 0 {
            return;
        }

        let score_bonus_units = bonus_score * SCORE_SCALE;
        self.bonus_score_units += score_bonus_units;
        self.trigger_with_score_bonus(effect, score_bonus_units);
    }

    fn add_multiplier_bonus(&mut self, effect: ScoreEffect, multiplier_bonus: i64) {
        if multiplier_bonus <= 0 {
            return;
        }

        self.pattern_multiplier += multiplier_bonus;
        self.trigger_with_multiplier_bonus(effect, multiplier_bonus);
    }

    fn trigger(&mut self, effect: ScoreEffect) {
        self.triggered_effects.push(ScoreEffectTrigger::new(effect));
    }

    fn trigger_with_score_bonus(&mut self, effect: ScoreEffect, score_bonus_units: i64) {
        self.triggered_effects
            .push(ScoreEffectTrigger::new(effect).with_score_bonus(score_bonus_units));
    }

    fn trigger_with_multiplier_bonus(&mut self, effect: ScoreEffect, multiplier_bonus: i64) {
        self.triggered_effects
            .push(ScoreEffectTrigger::new(effect).with_multiplier_bonus(multiplier_bonus));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScoreEffectTrigger {
    effect: ScoreEffect,
    score_bonus_units: i64,
    multiplier_bonus: i64,
}

impl ScoreEffectTrigger {
    const fn new(effect: ScoreEffect) -> Self {
        Self {
            effect,
            score_bonus_units: 0,
            multiplier_bonus: 0,
        }
    }

    const fn with_score_bonus(mut self, score_bonus_units: i64) -> Self {
        self.score_bonus_units = score_bonus_units;
        self
    }

    const fn with_multiplier_bonus(mut self, multiplier_bonus: i64) -> Self {
        self.multiplier_bonus = multiplier_bonus;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ScorePatternKind {
    Single,
    Pair,
    Triple,
    ThreeWithOne,
    ThreeWithPair,
    Straight,
    PairSequence,
    Airplane,
    Bomb,
    JokerBomb,
}

fn build_score_result(
    config: ScoreConfig,
    enemy_remain_card_count: i64,
    score: &AvatarScore,
    score_effects: &ScoreEffects,
) -> ScoreResult {
    let mut enemy_remain_score_units = enemy_remain_score_units(enemy_remain_card_count);
    let enemy_remain_multiplier = additive_multiplier(
        SCORE_SCALE,
        score_effects.count(ScoreEffectType::EnemyRemainScoreMultiplier150),
        50,
    );
    if enemy_remain_multiplier > SCORE_SCALE {
        enemy_remain_score_units =
            apply_score_multiplier(enemy_remain_score_units, enemy_remain_multiplier);
    }

    let pattern_score_units = score.pattern_score_units;
    let skill_score_units = score.skill_score_units
        + score.final_bonus_score_units(score_effects, enemy_remain_card_count);
    let thresholds = config.thresholds;
    let mut rating_score_units = enemy_remain_score_units + pattern_score_units + skill_score_units;

    let rescue_rating_multiplier = additive_multiplier(
        SCORE_SCALE,
        score_effects.count(ScoreEffectType::RescueRatingMultiplier140),
        40,
    );
    if rescue_rating_multiplier > SCORE_SCALE
        && rating_score_units >= thresholds.a_score_units
        && rating_score_units < thresholds.s_score_units
    {
        rating_score_units = apply_score_multiplier(rating_score_units, rescue_rating_multiplier);
    }

    let bet_multiplier = config.bet_multiplier + score.bet_multiplier_bonus;
    let mut settlement_score_units = apply_bet_multiplier(rating_score_units, bet_multiplier);
    let mut rank_uses_settlement_score = score.bet_multiplier_bonus > 0;
    let settlement_score_multiplier = additive_multiplier(
        SCORE_SCALE,
        score_effects.count(ScoreEffectType::SettlementScoreMultiplier120),
        20,
    );
    if settlement_score_multiplier > SCORE_SCALE {
        settlement_score_units =
            apply_score_multiplier(settlement_score_units, settlement_score_multiplier);
        rank_uses_settlement_score = true;
    }

    let rank_score_units = if rank_uses_settlement_score {
        settlement_score_units
    } else {
        rating_score_units
    };

    ScoreResult {
        rank: score_rank(rank_score_units, thresholds),
        level_index: config.level_index,
        bet_multiplier,
        thresholds,
        enemy_remain_card_count,
        enemy_remain_score_units,
        pattern_score_units,
        skill_score_units,
        rating_score_units,
        settlement_score_units,
    }
}

fn base_pattern_score_units(pattern: &Pattern) -> i64 {
    match pattern.kind() {
        PatternKind::Single { .. } | PatternKind::Pair { .. } => 0,
        PatternKind::Triple { .. }
        | PatternKind::ThreeWithOne { .. }
        | PatternKind::ThreeWithPair { .. } => 4 * SCORE_SCALE,
        PatternKind::Straight { ranks } => (8 + (ranks.len() as i64 - 5) * 2) * SCORE_SCALE,
        PatternKind::PairSequence { ranks } => (16 + (ranks.len() as i64 - 3) * 4) * SCORE_SCALE,
        PatternKind::Airplane {
            triple_ranks,
            single_ranks,
            pair_ranks,
        } => {
            let wing_card_count = single_ranks.len() as i64 + pair_ranks.len() as i64 * 2;
            let wing_score_units = wing_card_count * (SCORE_SCALE / 2);
            (16 * SCORE_SCALE)
                + (triple_ranks.len() as i64 - 2) * 5 * SCORE_SCALE
                + wing_score_units
        }
        PatternKind::Bomb { .. } | PatternKind::JokerBomb => 24 * SCORE_SCALE,
    }
}

fn push_score_effect_triggered_events(
    game: &mut GameSessionInner,
    avatar_id: AvatarId,
    effects: Vec<ScoreEffectTrigger>,
) {
    for trigger in effects.into_iter().rev() {
        game.push_front_event(Event::ScoreEffectTriggered {
            avatar_id,
            source_id: trigger.effect.source_id(),
            effect_type: trigger.effect.effect_type(),
            score_bonus_units: trigger.score_bonus_units,
            multiplier_bonus: trigger.multiplier_bonus,
        });
    }
}

const fn additive_multiplier(
    base_multiplier: i64,
    effect_count: i64,
    bonus_per_effect: i64,
) -> i64 {
    base_multiplier + effect_count * bonus_per_effect
}

fn previous_played_pattern(game: &GameSessionInner, avatar_id: AvatarId) -> Option<&Pattern> {
    match game.previous_avatar_play_state(avatar_id)? {
        AvatarPlayState::Played(pattern) => Some(pattern),
        AvatarPlayState::Idle | AvatarPlayState::Passed => None,
    }
}

fn enemy_hand_card_count(game: &GameSessionInner, avatar_id: AvatarId) -> Option<i64> {
    game.avatars()
        .iter()
        .find(|avatar| avatar.id() != avatar_id)
        .map(|avatar| avatar.hand().cards().len() as i64)
}

fn score_pattern_kind(pattern: &Pattern) -> ScorePatternKind {
    match pattern.kind() {
        PatternKind::Single { .. } => ScorePatternKind::Single,
        PatternKind::Pair { .. } => ScorePatternKind::Pair,
        PatternKind::Triple { .. } => ScorePatternKind::Triple,
        PatternKind::ThreeWithOne { .. } => ScorePatternKind::ThreeWithOne,
        PatternKind::ThreeWithPair { .. } => ScorePatternKind::ThreeWithPair,
        PatternKind::Straight { .. } => ScorePatternKind::Straight,
        PatternKind::PairSequence { .. } => ScorePatternKind::PairSequence,
        PatternKind::Airplane { .. } => ScorePatternKind::Airplane,
        PatternKind::Bomb { .. } => ScorePatternKind::Bomb,
        PatternKind::JokerBomb => ScorePatternKind::JokerBomb,
    }
}

fn is_pair(pattern: &Pattern) -> bool {
    matches!(pattern.kind(), PatternKind::Pair { .. })
}

fn is_triple_family(pattern: &Pattern) -> bool {
    matches!(
        pattern.kind(),
        PatternKind::Triple { .. }
            | PatternKind::ThreeWithOne { .. }
            | PatternKind::ThreeWithPair { .. }
    )
}

fn is_three_with_kicker(pattern: &Pattern) -> bool {
    matches!(
        pattern.kind(),
        PatternKind::ThreeWithOne { .. } | PatternKind::ThreeWithPair { .. }
    )
}

fn is_straight(pattern: &Pattern) -> bool {
    matches!(pattern.kind(), PatternKind::Straight { .. })
}

fn is_pair_sequence(pattern: &Pattern) -> bool {
    matches!(pattern.kind(), PatternKind::PairSequence { .. })
}

fn is_airplane(pattern: &Pattern) -> bool {
    matches!(pattern.kind(), PatternKind::Airplane { .. })
}

fn airplane_wing_card_count(pattern: &Pattern) -> i64 {
    match pattern.kind() {
        PatternKind::Airplane {
            single_ranks,
            pair_ranks,
            ..
        } => single_ranks.len() as i64 + pair_ranks.len() as i64 * 2,
        _ => 0,
    }
}

fn is_bomb(pattern: &Pattern) -> bool {
    matches!(
        pattern.kind(),
        PatternKind::Bomb { .. } | PatternKind::JokerBomb
    )
}

fn is_sequence_family(pattern: &Pattern) -> bool {
    is_straight(pattern) || is_pair_sequence(pattern) || is_airplane(pattern)
}

fn contains_suit(pattern: &Pattern, suit: Suit) -> bool {
    pattern.cards().iter().any(|card| card.suit() == suit)
}

fn contains_rank(pattern: &Pattern, rank: Rank) -> bool {
    pattern.cards().iter().any(|card| card.rank() == rank)
}

fn contains_wildcard(pattern: &Pattern) -> bool {
    pattern.cards().iter().any(|card| card.is_wildcard())
}

fn count_cards_with_suit(pattern: &Pattern, suit: Suit) -> i64 {
    pattern
        .cards()
        .iter()
        .filter(|card| card.suit() == suit)
        .count() as i64
}

fn count_cards_with_rank_between(pattern: &Pattern, min_rank: Rank, max_rank: Rank) -> i64 {
    let min_index = min_rank.sort_index();
    let max_index = max_rank.sort_index();

    pattern
        .cards()
        .iter()
        .filter(|card| {
            let index = card.rank().sort_index();
            index >= min_index && index <= max_index
        })
        .count() as i64
}

fn kicker_contains_suit(pattern: &Pattern, suit: Suit) -> bool {
    let Some(triple_rank) = triple_rank(pattern) else {
        return false;
    };

    pattern
        .cards()
        .iter()
        .any(|card| card.rank() != triple_rank && card.suit() == suit)
}

fn triple_rank(pattern: &Pattern) -> Option<Rank> {
    match pattern.kind() {
        PatternKind::Triple { rank } => Some(*rank),
        PatternKind::ThreeWithOne { triple_rank, .. }
        | PatternKind::ThreeWithPair { triple_rank, .. } => Some(*triple_rank),
        _ => None,
    }
}

fn high_triple_family(pattern: &Pattern) -> bool {
    triple_rank(pattern).is_some_and(|rank| rank.sort_index() >= Rank::Jack.sort_index())
}

fn high_single_suppresses_single(pattern: &Pattern, context: PlayScoreContext<'_>) -> bool {
    if !matches!(
        context.previous_pattern.map(Pattern::kind),
        Some(PatternKind::Single { .. })
    ) {
        return false;
    }

    matches!(
        pattern.kind(),
        PatternKind::Single {
            rank: Rank::Ace | Rank::Two | Rank::SmallJoker | Rank::BigJoker
        }
    )
}

fn enemy_remain_score_units(enemy_remain_card_count: i64) -> i64 {
    min_i64(enemy_remain_card_count, 10) * 4 * SCORE_SCALE
}

const fn threshold_score_units(base_score: i64, level_index: i64) -> i64 {
    let factor_percent = SCORE_SCALE + level_index * 15;
    round_div(base_score * factor_percent, SCORE_SCALE) * SCORE_SCALE
}

const fn apply_bet_multiplier(score_units: i64, bet_multiplier: i64) -> i64 {
    round_div(score_units * bet_multiplier, SCORE_SCALE)
}

const fn apply_score_multiplier(score_units: i64, multiplier: i64) -> i64 {
    round_div(score_units * multiplier, SCORE_SCALE)
}

const fn score_rank(score_units: i64, thresholds: ScoreThresholds) -> ScoreRank {
    if score_units >= thresholds.s_score_units {
        ScoreRank::S
    } else if score_units >= thresholds.a_score_units {
        ScoreRank::A
    } else {
        ScoreRank::B
    }
}

const fn round_div(numerator: i64, denominator: i64) -> i64 {
    (numerator + denominator / 2) / denominator
}

const fn min_i64(left: i64, right: i64) -> i64 {
    if left < right { left } else { right }
}

#[cfg(test)]
mod tests;
