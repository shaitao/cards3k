use crate::{
    Amends, Card, Hand, Pattern, Pool, ScoreEffects, Skill, SkillKind, StrategyPowerCostEffects,
    StrategyPowerEffects, StrategyPowerRules,
};
use rand_core::Rng;
use std::collections::{BTreeMap, VecDeque};

/// 对局中一个打牌主体的身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AvatarId(u64);

impl AvatarId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

/// 默认策力上限。
pub const DEFAULT_STRATEGY_POWER_MAX: i64 = 50 * STRATEGY_POWER_SCALE;
/// 默认开局策力。
pub const DEFAULT_STRATEGY_POWER_INITIAL: i64 = 30 * STRATEGY_POWER_SCALE;
/// 策力内部精度：1 点策力 = 10 个内部单位。
pub const STRATEGY_POWER_SCALE: i64 = 10;
/// 默认技能策力消耗系数。
pub const DEFAULT_STRATEGY_POWER_COST_COEFFICIENT_PERCENT: i64 = 100;
/// 技能最低策力消耗。
pub const MIN_STRATEGY_POWER_SKILL_COST: i64 = STRATEGY_POWER_SCALE;

/// 角色当前可用的策力、上限和技能策力消耗系数。
#[derive(Debug, Clone, PartialEq)]
pub struct StrategyPower {
    current: i64,
    max: i64,
    illusion_cost: i64,
    cost_coefficient_percent: i64,
    skill_cost_coefficient_percents: BTreeMap<SkillKind, i64>,
}

impl StrategyPower {
    pub fn new(current: i64, max: i64) -> Self {
        Self {
            current,
            max,
            illusion_cost: SkillKind::Illusion.strategy_power_cost(),
            cost_coefficient_percent: DEFAULT_STRATEGY_POWER_COST_COEFFICIENT_PERCENT,
            skill_cost_coefficient_percents: BTreeMap::new(),
        }
    }

    pub const fn current(&self) -> i64 {
        self.current
    }

    pub const fn max(&self) -> i64 {
        self.max
    }

    pub fn add(&mut self, amount: i64) -> i64 {
        let previous = self.current;
        self.current = (self.current + amount).clamp(0, self.max.max(0));
        self.current - previous
    }

    pub fn reset_cost(&mut self) {
        self.cost_coefficient_percent = DEFAULT_STRATEGY_POWER_COST_COEFFICIENT_PERCENT;
        self.skill_cost_coefficient_percents.clear();
    }

    pub fn coefficient_percent_for(&self, skill: SkillKind) -> i64 {
        (self.cost_coefficient_percent
            + self
                .skill_cost_coefficient_percents
                .get(&skill)
                .copied()
                .unwrap_or(0))
        .max(0)
    }

    pub fn cost_for(&self, skill: SkillKind) -> i64 {
        let base = match skill {
            SkillKind::Illusion => self.illusion_cost,
        };
        (base * self.coefficient_percent_for(skill) / 100).max(MIN_STRATEGY_POWER_SKILL_COST)
    }

    pub fn add_coefficient_percent(&mut self, skill: Option<SkillKind>, delta: i64) -> i64 {
        match skill {
            None => {
                self.cost_coefficient_percent += delta;
                delta
            }
            Some(skill) => {
                *self
                    .skill_cost_coefficient_percents
                    .entry(skill)
                    .or_insert(0) += delta;
                delta
            }
        }
    }
}

impl Default for StrategyPower {
    fn default() -> Self {
        Self::new(DEFAULT_STRATEGY_POWER_INITIAL, DEFAULT_STRATEGY_POWER_MAX)
    }
}

/// 对局主体当前轮次的出牌状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AvatarPlayState {
    /// 当前没有出牌动作。
    #[default]
    Idle,
    /// 当前已经打出了一个牌型。
    Played(Pattern),
    /// 当前选择不要或要不起。
    Passed,
}

/// 对局中实际出牌的主体。
#[derive(Debug, Clone, PartialEq)]
pub struct Avatar {
    id: AvatarId,
    hand: Hand,
    pool: Pool,
    skills: BTreeMap<SkillKind, Skill>,
    strategy_power: StrategyPower,
    amends: Amends,
    score_effects: ScoreEffects,
    strategy_power_effects: StrategyPowerEffects,
    strategy_power_cost_effects: StrategyPowerCostEffects,
    play_state: AvatarPlayState,
    discard_queue: VecDeque<Card>,
}

impl Avatar {
    pub fn new(id: AvatarId) -> Self {
        Self::with_pool(id, Pool::new())
    }

    pub fn with_pool(id: AvatarId, pool: Pool) -> Self {
        Self::with_pool_and_strategy_power(id, pool, StrategyPower::default())
    }

    pub fn with_pool_and_strategy_power(
        id: AvatarId,
        pool: Pool,
        strategy_power: StrategyPower,
    ) -> Self {
        Self {
            id,
            hand: Hand::new(),
            pool,
            skills: BTreeMap::new(),
            strategy_power,
            amends: Amends::empty(),
            score_effects: ScoreEffects::empty(),
            strategy_power_effects: StrategyPowerEffects::empty(),
            strategy_power_cost_effects: StrategyPowerCostEffects::empty(),
            play_state: AvatarPlayState::Idle,
            discard_queue: VecDeque::new(),
        }
    }

    pub fn add_skill(mut self, kind: SkillKind) -> Self {
        self.add_skill_mut(kind);
        self
    }

    pub fn add_skill_mut(&mut self, kind: SkillKind) {
        self.skills.insert(kind, Skill::new(kind));
    }

    pub fn remove_skill_mut(&mut self, kind: SkillKind) {
        self.skills.remove(&kind);
    }

    pub const fn id(&self) -> AvatarId {
        self.id
    }

    pub const fn hand(&self) -> &Hand {
        &self.hand
    }

    pub const fn pool(&self) -> &Pool {
        &self.pool
    }

    pub const fn skills(&self) -> &BTreeMap<SkillKind, Skill> {
        &self.skills
    }

    pub fn skill(&self, kind: SkillKind) -> Option<&Skill> {
        self.skills.get(&kind)
    }

    pub fn strategy_power(&self) -> StrategyPower {
        self.strategy_power.clone()
    }

    pub const fn amends(&self) -> &Amends {
        &self.amends
    }

    pub fn set_amends(&mut self, amends: Amends) {
        self.amends = amends;
    }

    pub const fn score_effects(&self) -> &ScoreEffects {
        &self.score_effects
    }

    pub fn set_score_effects(&mut self, score_effects: ScoreEffects) {
        self.score_effects = score_effects;
    }

    pub const fn strategy_power_effects(&self) -> &StrategyPowerEffects {
        &self.strategy_power_effects
    }

    pub fn set_strategy_power_effects(&mut self, strategy_power_effects: StrategyPowerEffects) {
        self.strategy_power_effects = strategy_power_effects;
    }

    pub const fn strategy_power_cost_effects(&self) -> &StrategyPowerCostEffects {
        &self.strategy_power_cost_effects
    }

    pub fn set_strategy_power_cost_effects(
        &mut self,
        strategy_power_cost_effects: StrategyPowerCostEffects,
    ) {
        self.strategy_power_cost_effects = strategy_power_cost_effects;
    }

    pub const fn current_strategy_power(&self) -> i64 {
        self.strategy_power.current()
    }

    pub const fn max_strategy_power(&self) -> i64 {
        self.strategy_power.max()
    }

    pub(crate) fn add_strategy_power(&mut self, amount: i64) -> i64 {
        self.strategy_power.add(amount)
    }

    pub fn strategy_power_cost_coefficient_percent_for(&self, skill: SkillKind) -> i64 {
        self.strategy_power.coefficient_percent_for(skill)
    }

    pub fn strategy_power_cost_for(&self, skill: SkillKind) -> i64 {
        self.strategy_power.cost_for(skill)
    }

    pub(crate) fn reset_strategy_power(&mut self, rules: StrategyPowerRules) {
        let max = rules.max.max(0);
        self.strategy_power = StrategyPower {
            illusion_cost: rules.illusion_cost,
            ..StrategyPower::new(rules.initial.clamp(0, max), max)
        };
    }

    pub(crate) fn reset_strategy_power_cost(&mut self) {
        self.strategy_power.reset_cost();
    }

    pub(crate) fn add_strategy_power_cost_coefficient(
        &mut self,
        skill: Option<SkillKind>,
        delta_percent: i64,
    ) -> i64 {
        self.strategy_power
            .add_coefficient_percent(skill, delta_percent)
    }

    pub const fn play_state(&self) -> &AvatarPlayState {
        &self.play_state
    }

    pub const fn discard_queue(&self) -> &VecDeque<Card> {
        &self.discard_queue
    }

    pub fn draw_cards<R: Rng + ?Sized>(&mut self, count: usize, rng: &mut R) -> Vec<Card> {
        self.pool.draw_cards(count, rng)
    }

    pub fn receive_cards(&mut self, cards: impl IntoIterator<Item = Card>) {
        self.hand.extend(cards);
    }

    pub(crate) fn deal_cards(&mut self, cards: &[Card]) {
        self.pool.remove_cards(cards);
        self.receive_cards(cards.iter().copied());
    }

    pub(crate) fn reset_play_state(&mut self) {
        if let AvatarPlayState::Played(pattern) = std::mem::take(&mut self.play_state) {
            self.discard_queue.extend(pattern.into_cards());
        }
    }

    pub(crate) fn has_cards(&self, cards: &[Card]) -> bool {
        self.hand.contains_cards(cards)
    }

    pub(crate) fn mark_passed(&mut self) {
        self.play_state = AvatarPlayState::Passed;
    }

    pub(crate) fn mark_played(&mut self, pattern: Pattern) {
        self.hand.remove_cards(pattern.cards());
        self.play_state = AvatarPlayState::Played(pattern);
    }

    pub(crate) fn transform_card(&mut self, from: Card, to: Card) -> bool {
        self.hand.transform_card(from, to)
    }

    pub(crate) fn has_empty_hand(&self) -> bool {
        self.hand.cards().is_empty()
    }

    pub(crate) fn has_played_this_turn(&self) -> bool {
        matches!(self.play_state, AvatarPlayState::Played(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_core::TryRng;
    use std::convert::Infallible;

    struct ScriptedRng {
        next: u64,
    }

    impl ScriptedRng {
        const fn new() -> Self {
            Self { next: 0 }
        }
    }

    impl TryRng for ScriptedRng {
        type Error = Infallible;

        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            Ok(self.try_next_u64()? as u32)
        }

        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            let value = self.next;
            self.next += 1;
            Ok(value)
        }

        fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
            for chunk in dst.chunks_mut(size_of::<u64>()) {
                let bytes = self.try_next_u64()?.to_le_bytes();

                chunk.copy_from_slice(&bytes[..chunk.len()]);
            }

            Ok(())
        }
    }

    #[test]
    fn avatar_keeps_identity() {
        let id = AvatarId::new(1);
        let avatar = Avatar::new(id);

        assert_eq!(avatar.id(), id);
        assert!(avatar.hand().cards().is_empty());
        assert!(avatar.pool().is_empty());
        assert_eq!(avatar.current_strategy_power(), 30 * STRATEGY_POWER_SCALE);
        assert_eq!(avatar.max_strategy_power(), 50 * STRATEGY_POWER_SCALE);
        assert_eq!(avatar.play_state(), &AvatarPlayState::Idle);
        assert!(avatar.discard_queue().is_empty());
    }

    #[test]
    fn avatar_can_configure_strategy_power() {
        let avatar = Avatar::with_pool_and_strategy_power(
            AvatarId::new(1),
            Pool::new(),
            StrategyPower::new(3 * STRATEGY_POWER_SCALE, 12 * STRATEGY_POWER_SCALE),
        );

        assert_eq!(
            avatar.strategy_power(),
            StrategyPower::new(3 * STRATEGY_POWER_SCALE, 12 * STRATEGY_POWER_SCALE)
        );
        assert_eq!(avatar.current_strategy_power(), 3 * STRATEGY_POWER_SCALE);
        assert_eq!(avatar.max_strategy_power(), 12 * STRATEGY_POWER_SCALE);
    }

    #[test]
    fn avatar_can_add_skill() {
        let avatar = Avatar::new(AvatarId::new(1)).add_skill(SkillKind::Illusion);

        assert!(avatar.skill(SkillKind::Illusion).is_some());
    }

    #[test]
    fn avatar_can_remove_skill() {
        let mut avatar = Avatar::new(AvatarId::new(1)).add_skill(SkillKind::Illusion);

        avatar.remove_skill_mut(SkillKind::Illusion);

        assert!(avatar.skill(SkillKind::Illusion).is_none());
    }

    #[test]
    fn draw_cards_moves_random_cards_out_of_pool() {
        let cards = vec![
            Card::new_standard(crate::Suit::Hearts, crate::Rank::Three).expect("card"),
            Card::new_standard(crate::Suit::Spades, crate::Rank::Four).expect("card"),
            Card::new_standard(crate::Suit::Clubs, crate::Rank::Five).expect("card"),
        ];
        let mut avatar = Avatar::with_pool(AvatarId::new(1), Pool::from_cards(cards.clone()));
        let mut rng = ScriptedRng::new();

        let drawn = avatar.draw_cards(2, &mut rng);

        assert_eq!(drawn.len(), 2);
        assert!(avatar.hand().cards().is_empty());
        assert_eq!(avatar.pool().cards().len(), 1);

        let mut remaining_and_drawn = drawn;
        remaining_and_drawn.extend_from_slice(avatar.pool().cards());
        remaining_and_drawn.sort_by_key(|card| (card.rank().sort_index(), card.suit()));

        let mut expected = cards;
        expected.sort_by_key(|card| (card.rank().sort_index(), card.suit()));

        assert_eq!(remaining_and_drawn, expected);
    }

    #[test]
    fn receive_cards_moves_resolved_cards_to_hand() {
        let cards = vec![
            Card::new_standard(crate::Suit::Hearts, crate::Rank::Three).expect("card"),
            Card::new_standard(crate::Suit::Spades, crate::Rank::Four).expect("card"),
        ];
        let mut avatar = Avatar::new(AvatarId::new(1));

        avatar.receive_cards(cards.clone());

        assert_eq!(avatar.hand().cards(), cards);
    }

    #[test]
    fn draw_cards_stops_when_pool_is_empty() {
        let cards =
            vec![Card::new_standard(crate::Suit::Hearts, crate::Rank::Three).expect("card")];
        let mut avatar = Avatar::with_pool(AvatarId::new(1), Pool::from_cards(cards));
        let mut rng = ScriptedRng::new();

        let drawn = avatar.draw_cards(20, &mut rng);

        assert_eq!(drawn.len(), 1);
        assert!(avatar.hand().cards().is_empty());
        assert!(avatar.pool().is_empty());
    }
}
