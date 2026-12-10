use crate::listener::{
    ScoreConfig, ScoreListener, ScoreResult, StrategyPowerCostListener, StrategyPowerListener,
    StrategyPowerRules,
};
use crate::{
    Action, Amends, Avatar, AvatarId, AvatarPlayState, AvatarVisibleState, Card, Event, Listener,
    ScoreEffects, SkillKind,
};
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};
use std::collections::VecDeque;

/// 一场对局当前等待的外部输入。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitingFor {
    /// 当前没有等待外部输入。
    None,
    /// 等待指定出牌主体提交动作。
    AvatarAction { avatar_id: AvatarId },
}

/// 一场对局中需要持久化的核心状态。
pub(crate) struct GameSessionInner {
    avatars: [Avatar; 2],
    current_avatar: usize,
    event_queue: VecDeque<Event>,
    event_history: Vec<Event>,
    rng: ChaCha8Rng,
    initial_draw_count: usize,
    score_config: ScoreConfig,
    pub(crate) strategy_power_rules: StrategyPowerRules,
    pub(crate) state: WaitingFor,
}

impl GameSessionInner {
    #[cfg(test)]
    fn new(avatars: [Avatar; 2]) -> Self {
        Self::new_with_seed_and_initial_draw_count_and_score_config(
            avatars,
            0,
            0,
            ScoreConfig::default(),
        )
    }

    fn new_with_seed_and_initial_draw_count_and_score_config(
        avatars: [Avatar; 2],
        seed: u64,
        initial_draw_count: usize,
        score_config: ScoreConfig,
    ) -> Self {
        Self {
            avatars,
            current_avatar: 0,
            event_queue: VecDeque::new(),
            event_history: Vec::new(),
            rng: ChaCha8Rng::seed_from_u64(seed),
            initial_draw_count,
            score_config,
            strategy_power_rules: StrategyPowerRules::default(),
            state: WaitingFor::None,
        }
    }

    pub const fn avatars(&self) -> &[Avatar; 2] {
        &self.avatars
    }

    pub const fn current_avatar(&self) -> usize {
        self.current_avatar
    }

    pub fn visible_state_for_avatar(&self, avatar_id: AvatarId) -> Option<AvatarVisibleState<'_>> {
        let self_avatar = self
            .avatars
            .iter()
            .find(|avatar| avatar.id() == avatar_id)?;
        let opponent_avatar = self
            .avatars
            .iter()
            .find(|avatar| avatar.id() != avatar_id)?;
        let opponent_pattern = match opponent_avatar.play_state() {
            AvatarPlayState::Played(pattern) => Some(pattern),
            AvatarPlayState::Idle | AvatarPlayState::Passed => None,
        };

        Some(AvatarVisibleState::new(
            avatar_id,
            self_avatar.hand(),
            opponent_pattern,
            self.avatar_amends(avatar_id)?,
        ))
    }

    pub const fn event_queue(&self) -> &VecDeque<Event> {
        &self.event_queue
    }

    pub fn event_history(&self) -> &[Event] {
        &self.event_history
    }

    pub const fn state(&self) -> WaitingFor {
        self.state
    }

    pub fn has_game_ended(&self) -> bool {
        self.event_history
            .iter()
            .any(|event| matches!(event, Event::GameEnded { .. }))
    }

    /// 将事件追加到队尾，供特殊技能或延迟效果在主流程之后处理；主流程优先使用 `push_front_event`。
    #[allow(dead_code)]
    pub(crate) fn push_back_event(&mut self, event: Event) {
        self.event_queue.push_back(event);
    }

    /// 将事件插入队首，主流程默认使用栈式调度。
    pub(crate) fn push_front_event(&mut self, event: Event) {
        self.event_queue.push_front(event);
    }

    pub(crate) fn current_avatar_id(&self) -> AvatarId {
        self.avatars[self.current_avatar].id()
    }

    pub(crate) fn avatar_ids(&self) -> [AvatarId; 2] {
        [self.avatars[0].id(), self.avatars[1].id()]
    }

    pub(crate) const fn initial_draw_count(&self) -> usize {
        self.initial_draw_count
    }

    pub(crate) const fn score_config(&self) -> ScoreConfig {
        self.score_config
    }

    pub(crate) fn choose_avatar_cards(
        &mut self,
        avatar_id: AvatarId,
        count: usize,
    ) -> Vec<crate::Card> {
        let Some(mut pool) = self.avatar(avatar_id).map(|avatar| avatar.pool().clone()) else {
            return Vec::new();
        };

        pool.draw_cards(count, &mut self.rng)
    }

    pub(crate) fn set_current_avatar(&mut self, avatar_id: AvatarId) {
        if let Some(index) = self.avatar_index(avatar_id) {
            self.current_avatar = index;
        }
    }

    pub(crate) fn advance_current_avatar_after(&mut self, avatar_id: AvatarId) -> AvatarId {
        if let Some(index) = self.avatar_index(avatar_id) {
            self.current_avatar = (index + 1) % self.avatars.len();
        }

        self.current_avatar_id()
    }

    pub(crate) fn reset_avatar_play_state(&mut self, avatar_id: AvatarId) {
        if let Some(avatar) = self.avatar_mut(avatar_id) {
            avatar.reset_play_state();
        }
    }

    pub(crate) fn mark_avatar_passed(&mut self, avatar_id: AvatarId) {
        if let Some(avatar) = self.avatar_mut(avatar_id) {
            avatar.mark_passed();
        }
    }

    pub(crate) fn mark_avatar_played(&mut self, avatar_id: AvatarId, pattern: crate::Pattern) {
        if let Some(avatar) = self.avatar_mut(avatar_id) {
            avatar.mark_played(pattern);
        }
    }

    pub(crate) fn deal_avatar_cards(&mut self, avatar_id: AvatarId, cards: &[crate::Card]) {
        if let Some(avatar) = self.avatar_mut(avatar_id) {
            avatar.deal_cards(cards);
        }
    }

    pub(crate) fn reset_avatars_strategy_power(&mut self) {
        for avatar in &mut self.avatars {
            avatar.reset_strategy_power(self.strategy_power_rules);
        }
    }

    pub(crate) fn reset_avatars_strategy_power_cost(&mut self) {
        for avatar in &mut self.avatars {
            avatar.reset_strategy_power_cost();
        }
    }

    pub(crate) fn avatar_has_empty_hand(&self, avatar_id: AvatarId) -> bool {
        self.avatar(avatar_id).is_some_and(Avatar::has_empty_hand)
    }

    pub(crate) fn has_avatar(&self, avatar_id: AvatarId) -> bool {
        self.avatar(avatar_id).is_some()
    }

    pub(crate) fn avatar_has_cards(&self, avatar_id: AvatarId, cards: &[crate::Card]) -> bool {
        self.avatar(avatar_id)
            .is_some_and(|avatar| avatar.has_cards(cards))
    }

    pub(crate) fn avatar_has_skill(&self, avatar_id: AvatarId, skill: SkillKind) -> bool {
        self.avatar(avatar_id)
            .is_some_and(|avatar| avatar.skill(skill).is_some())
    }

    pub(crate) fn avatar_hand_cards(&self, avatar_id: AvatarId) -> Option<&[Card]> {
        Some(self.avatar(avatar_id)?.hand().cards())
    }

    pub(crate) fn avatar_current_strategy_power(&self, avatar_id: AvatarId) -> Option<i64> {
        Some(self.avatar(avatar_id)?.current_strategy_power())
    }

    pub(crate) fn avatar_strategy_power_cost(
        &self,
        avatar_id: AvatarId,
        skill: SkillKind,
    ) -> Option<i64> {
        Some(self.avatar(avatar_id)?.strategy_power_cost_for(skill))
    }

    pub(crate) fn avatar_amends(&self, avatar_id: AvatarId) -> Option<Amends> {
        Some(self.avatar(avatar_id)?.amends().clone())
    }

    pub(crate) fn avatar_score_effects(&self, avatar_id: AvatarId) -> Option<ScoreEffects> {
        Some(self.avatar(avatar_id)?.score_effects().clone())
    }

    pub(crate) fn change_avatar_card(&mut self, avatar_id: AvatarId, from: Card, to: Card) -> bool {
        self.avatar_mut(avatar_id)
            .is_some_and(|avatar| avatar.transform_card(from, to))
    }

    pub(crate) fn change_avatar_strategy_power(
        &mut self,
        avatar_id: AvatarId,
        amount: i64,
    ) -> Option<i64> {
        self.avatar_mut(avatar_id)
            .map(|avatar| avatar.add_strategy_power(amount))
    }

    pub(crate) fn change_avatar_strategy_power_cost_coefficient(
        &mut self,
        avatar_id: AvatarId,
        skill: Option<SkillKind>,
        delta_percent: i64,
    ) -> Option<i64> {
        self.avatar_mut(avatar_id)
            .map(|avatar| avatar.add_strategy_power_cost_coefficient(skill, delta_percent))
    }

    pub(crate) fn random_index(&mut self, upper: usize) -> usize {
        random_index(upper, &mut self.rng)
    }

    pub(crate) fn avatar_has_played_this_turn(&self, avatar_id: AvatarId) -> bool {
        self.avatar(avatar_id)
            .is_some_and(Avatar::has_played_this_turn)
    }

    pub(crate) fn previous_avatar_play_state(
        &self,
        avatar_id: AvatarId,
    ) -> Option<&AvatarPlayState> {
        let index = self.avatar_index(avatar_id)?;
        let previous_index = (index + self.avatars.len() - 1) % self.avatars.len();

        Some(self.avatars[previous_index].play_state())
    }

    pub(crate) fn end_game(&mut self) {
        self.state = WaitingFor::None;
    }

    pub(crate) fn set_wait_for(&mut self, waiting_for: WaitingFor) {
        self.state = waiting_for;
    }

    fn avatar_index(&self, avatar_id: AvatarId) -> Option<usize> {
        self.avatars
            .iter()
            .position(|avatar| avatar.id() == avatar_id)
    }

    fn avatar_mut(&mut self, avatar_id: AvatarId) -> Option<&mut Avatar> {
        self.avatars
            .iter_mut()
            .find(|avatar| avatar.id() == avatar_id)
    }

    fn avatar(&self, avatar_id: AvatarId) -> Option<&Avatar> {
        self.avatars.iter().find(|avatar| avatar.id() == avatar_id)
    }
}

/// 一场对局的规则运行入口。
pub struct GameSession {
    inner: GameSessionInner,
    listeners: Vec<Listener>,
}

impl GameSession {
    #[cfg(test)]
    pub fn new(avatars: [Avatar; 2]) -> Self {
        Self::new_with_inner(GameSessionInner::new(avatars))
    }

    pub fn new_with_seed_and_initial_draw_count(
        avatars: [Avatar; 2],
        seed: u64,
        initial_draw_count: usize,
    ) -> Self {
        Self::new_with_seed_and_initial_draw_count_and_score_config(
            avatars,
            seed,
            initial_draw_count,
            ScoreConfig::default(),
        )
    }

    pub fn new_with_seed_and_initial_draw_count_and_score_config(
        avatars: [Avatar; 2],
        seed: u64,
        initial_draw_count: usize,
        score_config: ScoreConfig,
    ) -> Self {
        let inner = GameSessionInner::new_with_seed_and_initial_draw_count_and_score_config(
            avatars,
            seed,
            initial_draw_count,
            score_config,
        );
        Self::new_with_inner(inner)
    }

    fn new_with_inner(inner: GameSessionInner) -> Self {
        let mut session = Self {
            inner,
            listeners: Vec::new(),
        };
        session.register_listener(ScoreListener::new());
        session.register_listener(StrategyPowerCostListener::new());
        session.register_listener(StrategyPowerListener::new());
        session
    }

    pub fn add_listener(mut self, listener: impl Into<Listener>) -> Self {
        self.register_listener(listener);
        self
    }

    /// 配置对局策力规则，开局前即可查询角色的初始策力和技能消耗。
    pub fn with_strategy_power_rules(mut self, rules: StrategyPowerRules) -> Self {
        self.inner.strategy_power_rules = rules;
        if self.inner.event_history.is_empty() {
            self.inner.reset_avatars_strategy_power();
        }
        self
    }

    fn register_listener(&mut self, listener: impl Into<Listener>) {
        let mut listener = listener.into();
        listener.on_registered(&mut self.inner);
        self.listeners.push(listener);
    }

    pub fn listeners(&self) -> &[Listener] {
        &self.listeners
    }

    pub fn score_result(&self, player_avatar_id: AvatarId) -> Option<&ScoreResult> {
        self.listeners
            .iter()
            .find_map(|listener| listener.score_result(player_avatar_id))
    }

    pub fn current_score(&self, avatar_id: AvatarId) -> Option<i64> {
        self.listeners
            .iter()
            .find_map(|listener| listener.current_score(avatar_id))
    }

    pub const fn avatars(&self) -> &[Avatar; 2] {
        self.inner.avatars()
    }

    pub fn avatar_mut(&mut self, avatar_id: AvatarId) -> Option<&mut Avatar> {
        self.inner.avatar_mut(avatar_id)
    }

    pub const fn current_avatar(&self) -> usize {
        self.inner.current_avatar()
    }

    pub fn visible_state_for_avatar(&self, avatar_id: AvatarId) -> Option<AvatarVisibleState<'_>> {
        self.inner.visible_state_for_avatar(avatar_id)
    }

    pub fn avatar_amends(&self, avatar_id: AvatarId) -> Option<Amends> {
        self.inner.avatar_amends(avatar_id)
    }

    pub fn avatar_score_effects(&self, avatar_id: AvatarId) -> Option<ScoreEffects> {
        self.inner.avatar_score_effects(avatar_id)
    }

    pub(crate) fn current_avatar_id(&self) -> AvatarId {
        self.inner.current_avatar_id()
    }

    pub(crate) fn avatar_ids(&self) -> [AvatarId; 2] {
        self.inner.avatar_ids()
    }

    pub(crate) const fn initial_draw_count(&self) -> usize {
        self.inner.initial_draw_count()
    }

    pub const fn score_config(&self) -> ScoreConfig {
        self.inner.score_config()
    }

    pub(crate) fn choose_avatar_cards(
        &mut self,
        avatar_id: AvatarId,
        count: usize,
    ) -> Vec<crate::Card> {
        self.inner.choose_avatar_cards(avatar_id, count)
    }

    pub(crate) fn set_current_avatar(&mut self, avatar_id: AvatarId) {
        self.inner.set_current_avatar(avatar_id);
    }

    pub(crate) fn advance_current_avatar_after(&mut self, avatar_id: AvatarId) -> AvatarId {
        self.inner.advance_current_avatar_after(avatar_id)
    }

    pub(crate) fn reset_avatar_play_state(&mut self, avatar_id: AvatarId) {
        self.inner.reset_avatar_play_state(avatar_id);
    }

    pub(crate) fn mark_avatar_passed(&mut self, avatar_id: AvatarId) {
        self.inner.mark_avatar_passed(avatar_id);
    }

    pub(crate) fn mark_avatar_played(&mut self, avatar_id: AvatarId, pattern: crate::Pattern) {
        self.inner.mark_avatar_played(avatar_id, pattern);
    }

    pub(crate) fn deal_avatar_cards(&mut self, avatar_id: AvatarId, cards: &[crate::Card]) {
        self.inner.deal_avatar_cards(avatar_id, cards);
    }

    pub(crate) fn reset_avatars_strategy_power(&mut self) {
        self.inner.reset_avatars_strategy_power();
    }

    pub(crate) fn avatar_has_empty_hand(&self, avatar_id: AvatarId) -> bool {
        self.inner.avatar_has_empty_hand(avatar_id)
    }

    pub(crate) fn has_avatar(&self, avatar_id: AvatarId) -> bool {
        self.inner.has_avatar(avatar_id)
    }

    pub(crate) fn avatar_has_cards(&self, avatar_id: AvatarId, cards: &[crate::Card]) -> bool {
        self.inner.avatar_has_cards(avatar_id, cards)
    }

    pub(crate) fn avatar_has_skill(&self, avatar_id: AvatarId, skill: SkillKind) -> bool {
        self.inner.avatar_has_skill(avatar_id, skill)
    }

    pub(crate) fn avatar_hand_cards(&self, avatar_id: AvatarId) -> Option<&[Card]> {
        self.inner.avatar_hand_cards(avatar_id)
    }

    pub(crate) fn avatar_current_strategy_power(&self, avatar_id: AvatarId) -> Option<i64> {
        self.inner.avatar_current_strategy_power(avatar_id)
    }

    pub fn avatar_strategy_power_cost(&self, avatar_id: AvatarId, skill: SkillKind) -> Option<i64> {
        self.inner.avatar_strategy_power_cost(avatar_id, skill)
    }

    pub(crate) fn change_avatar_card(&mut self, avatar_id: AvatarId, from: Card, to: Card) -> bool {
        self.inner.change_avatar_card(avatar_id, from, to)
    }

    pub(crate) fn change_avatar_strategy_power(
        &mut self,
        avatar_id: AvatarId,
        amount: i64,
    ) -> Option<i64> {
        self.inner.change_avatar_strategy_power(avatar_id, amount)
    }

    pub(crate) fn change_avatar_strategy_power_cost_coefficient(
        &mut self,
        avatar_id: AvatarId,
        skill: Option<SkillKind>,
        delta_percent: i64,
    ) -> Option<i64> {
        self.inner
            .change_avatar_strategy_power_cost_coefficient(avatar_id, skill, delta_percent)
    }

    pub(crate) fn random_index(&mut self, upper: usize) -> usize {
        self.inner.random_index(upper)
    }

    pub(crate) fn avatar_has_played_this_turn(&self, avatar_id: AvatarId) -> bool {
        self.inner.avatar_has_played_this_turn(avatar_id)
    }

    pub(crate) fn previous_avatar_play_state(
        &self,
        avatar_id: AvatarId,
    ) -> Option<&AvatarPlayState> {
        self.inner.previous_avatar_play_state(avatar_id)
    }

    pub(crate) fn end_game(&mut self) {
        self.inner.end_game();
    }

    pub const fn event_queue(&self) -> &VecDeque<Event> {
        self.inner.event_queue()
    }

    pub fn event_history(&self) -> &[Event] {
        self.inner.event_history()
    }

    pub const fn state(&self) -> WaitingFor {
        self.inner.state()
    }

    pub fn has_game_ended(&self) -> bool {
        self.inner.has_game_ended()
    }

    /// 将事件追加到队尾，供特殊技能或延迟效果在主流程之后处理；主流程优先使用 `push_front_event`。
    #[allow(dead_code)]
    pub fn push_back_event(&mut self, event: Event) {
        self.inner.push_back_event(event);
    }

    /// 将事件插入队首，主流程默认使用栈式调度。
    pub fn push_front_event(&mut self, event: Event) {
        self.inner.push_front_event(event);
    }

    /// 接收一个动作，并处理规则队列中由此动作触发出的所有事件。
    pub fn next_events(&mut self, input: Action) -> Vec<Event> {
        crate::ruler::handle_action(self, input);

        let mut events = Vec::new();
        while let Some(event) = self.pop_next_event() {
            events.push(event);
        }

        events
    }

    fn pop_next_event(&mut self) -> Option<Event> {
        let event = self.inner.event_queue.pop_front()?;
        crate::ruler::handle_event(self, &event);
        self.inner.event_history.push(event.clone());
        self.notify_listeners(&event);
        Some(event)
    }

    pub(crate) fn set_wait_for(&mut self, waiting_for: WaitingFor) {
        self.inner.set_wait_for(waiting_for);
    }

    pub(crate) fn set_state(&mut self, state: WaitingFor) {
        self.inner.state = state;
    }

    fn notify_listeners(&mut self, event: &Event) {
        for listener in &mut self.listeners {
            listener.on_event(&mut self.inner, event);
        }
    }
}

fn random_index<R: Rng + ?Sized>(upper: usize, rng: &mut R) -> usize {
    debug_assert!(upper > 0);

    let upper = upper as u64;
    let zone = u64::MAX - (u64::MAX % upper);

    loop {
        let value = rng.next_u64();

        if value < zone {
            return (value % upper) as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AvatarId, AvatarPlayState, Card, Pattern, Pool, Rank, RejectReason, STRATEGY_POWER_SCALE,
        SkillKind, StrategyPower, StrategyPowerCostEffect, StrategyPowerCostEffectType,
        StrategyPowerCostEffects, StrategyPowerEffect, StrategyPowerEffectType,
        StrategyPowerEffects, Suit,
    };

    const fn sp(points: i64) -> i64 {
        points * STRATEGY_POWER_SCALE
    }

    #[test]
    fn game_session_starts_with_avatars() {
        let session = GameSession::new(two_avatars());

        assert_eq!(session.avatars().len(), 2);
        assert_eq!(session.current_avatar(), 0);
        assert!(session.event_queue().is_empty());
        assert_eq!(session.state(), WaitingFor::None);
    }

    #[test]
    fn game_session_starts_with_score_listener() {
        let session = GameSession::new(two_avatars());

        assert!(
            session
                .listeners()
                .iter()
                .any(|listener| matches!(listener, Listener::Score(_)))
        );
    }

    #[test]
    fn next_applies_battle_start_strategy_power_effects() {
        let avatar_id = AvatarId::new(1);
        let mut avatars = two_avatars();
        avatars[0].set_strategy_power_effects(StrategyPowerEffects::from_effects([
            StrategyPowerEffect::new(
                19,
                StrategyPowerEffectType::BattleStartBonus { amount: sp(5) },
            ),
        ]));
        let mut session = GameSession::new(avatars);
        session.push_front_event(Event::GameStarted);

        let events = session.next_events(Action::Continue);

        assert!(matches!(
            events.as_slice(),
            [
                Event::GameStarted,
                Event::Parallel(strategy_events),
                Event::TurnStarted { avatar_id: turn_avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if matches!(
                strategy_events.as_slice(),
                [
                    Event::StrategyPowerChanged {
                        avatar_id: strategy_avatar_id,
                        source_id: 19,
                        amount,
                    },
                ] if *strategy_avatar_id == avatar_id && *amount == sp(5)
            ) && *turn_avatar_id == avatar_id && *wait_avatar_id == avatar_id
        ));
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(35));
    }

    #[test]
    fn game_started_resets_strategy_power_before_battle_start_effects() {
        let avatar_id = AvatarId::new(1);
        let mut avatars = [
            Avatar::with_pool_and_strategy_power(
                avatar_id,
                Pool::standard(),
                StrategyPower::new(sp(5), sp(12)),
            ),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
        ];
        avatars[0].set_strategy_power_effects(StrategyPowerEffects::from_effects([
            StrategyPowerEffect::new(
                19,
                StrategyPowerEffectType::BattleStartBonus { amount: sp(5) },
            ),
        ]));
        let mut session = GameSession::new(avatars);
        session.push_front_event(Event::GameStarted);

        let events = session.next_events(Action::Continue);

        assert!(matches!(
            events.as_slice(),
            [
                Event::GameStarted,
                Event::Parallel(strategy_events),
                Event::TurnStarted { avatar_id: turn_avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if matches!(
                strategy_events.as_slice(),
                [
                    Event::StrategyPowerChanged {
                        avatar_id: strategy_avatar_id,
                        source_id: 19,
                        amount,
                    },
                ] if *strategy_avatar_id == avatar_id && *amount == sp(5)
            ) && *turn_avatar_id == avatar_id && *wait_avatar_id == avatar_id
        ));
        assert_eq!(
            session.avatars()[0].strategy_power(),
            StrategyPower::new(sp(35), sp(50))
        );
    }

    #[test]
    fn next_applies_turn_start_strategy_power_effects() {
        let avatar_id = AvatarId::new(1);
        let mut avatars = two_avatars();
        avatars[0].set_strategy_power_effects(StrategyPowerEffects::from_effects([
            StrategyPowerEffect::new(
                21,
                StrategyPowerEffectType::TurnStartBonus { amount: sp(1) },
            ),
        ]));
        let mut session = GameSession::new(avatars);
        session.push_front_event(Event::TurnStarted { avatar_id });

        let first_turn_events = session.next_events(Action::Continue);

        assert!(matches!(
            first_turn_events.as_slice(),
            [
                Event::TurnStarted { avatar_id: turn_avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if *turn_avatar_id == avatar_id && *wait_avatar_id == avatar_id
        ));
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(30));

        session.set_state(WaitingFor::None);
        session.push_front_event(Event::TurnStarted { avatar_id });
        let events = session.next_events(Action::Continue);

        assert!(matches!(
            events.as_slice(),
            [
                Event::TurnStarted { avatar_id: turn_avatar_id },
                Event::Parallel(strategy_events),
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if matches!(
                strategy_events.as_slice(),
                [
                    Event::StrategyPowerChanged {
                        avatar_id: strategy_avatar_id,
                        source_id: 0,
                        amount: base_amount,
                    },
                    Event::StrategyPowerChanged {
                        avatar_id: equipment_avatar_id,
                        source_id: 21,
                        amount: equipment_amount,
                    },
                ] if *strategy_avatar_id == avatar_id
                    && *equipment_avatar_id == avatar_id
                    && *base_amount == sp(4)
                    && *equipment_amount == sp(1)
            ) && *turn_avatar_id == avatar_id && *wait_avatar_id == avatar_id
        ));
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(35));
    }

    #[test]
    fn game_started_applies_strategy_power_cost_effects_additively() {
        let avatar_id = AvatarId::new(1);
        let mut avatars = two_avatars();
        avatars[0].set_strategy_power_cost_effects(StrategyPowerCostEffects::from_effects([
            StrategyPowerCostEffect::new(
                22,
                StrategyPowerCostEffectType::BattleStartCoefficient { delta_percent: -20 },
            ),
            StrategyPowerCostEffect::new(
                22,
                StrategyPowerCostEffectType::BattleStartCoefficient { delta_percent: -20 },
            ),
        ]));
        let mut session = GameSession::new(avatars);
        session.push_front_event(Event::GameStarted);

        let events = session.next_events(Action::Continue);

        assert!(matches!(
            events.as_slice(),
            [
                Event::GameStarted,
                Event::Parallel(cost_events),
                Event::TurnStarted { avatar_id: turn_avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if matches!(
                cost_events.as_slice(),
                [
                    Event::StrategyPowerCostChanged {
                        avatar_id: first_avatar_id,
                        source_id: 22,
                        skill: None,
                        coefficient_delta_percent: -20,
                    },
                    Event::StrategyPowerCostChanged {
                        avatar_id: second_avatar_id,
                        source_id: 22,
                        skill: None,
                        coefficient_delta_percent: -20,
                    },
                ] if *first_avatar_id == avatar_id && *second_avatar_id == avatar_id
            ) && *turn_avatar_id == avatar_id && *wait_avatar_id == avatar_id
        ));
        assert_eq!(
            session.avatars()[0].strategy_power_cost_coefficient_percent_for(SkillKind::Illusion),
            60
        );
        assert_eq!(
            session.avatar_strategy_power_cost(avatar_id, SkillKind::Illusion),
            Some(sp(12))
        );
    }

    #[test]
    fn illusion_uses_current_strategy_power_cost_coefficient() {
        let avatar_id = AvatarId::new(1);
        let normal_card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let mut avatars = two_avatars();
        avatars[0].add_skill_mut(SkillKind::Illusion);
        avatars[0].receive_cards([normal_card]);
        avatars[0].set_strategy_power_cost_effects(StrategyPowerCostEffects::from_effects([
            StrategyPowerCostEffect::new(
                22,
                StrategyPowerCostEffectType::BattleStartCoefficient { delta_percent: -20 },
            ),
            StrategyPowerCostEffect::new(
                22,
                StrategyPowerCostEffectType::BattleStartCoefficient { delta_percent: -20 },
            ),
        ]));
        let mut session = GameSession::new(avatars);
        session.push_front_event(Event::GameStarted);
        session.next_events(Action::Continue);

        let transformed_card = normal_card.change_to(Suit::Wildcard, normal_card.rank());
        let action = Action::UseSkill {
            avatar_id,
            skill: SkillKind::Illusion,
        };

        assert_eq!(
            session.next_events(action.clone()),
            vec![
                Event::ActionAccepted { action },
                Event::StrategyPowerChanged {
                    avatar_id,
                    source_id: 0,
                    amount: -sp(12),
                },
                Event::CardTransformed {
                    avatar_id,
                    from: normal_card,
                    to: transformed_card
                },
                Event::Wait(WaitingFor::AvatarAction { avatar_id }),
            ]
        );
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(18));
    }

    #[test]
    fn successful_skill_use_applies_repeated_strategy_power_cost_effects_additively() {
        let avatar_id = AvatarId::new(1);
        let first_card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let second_card = Card::new_standard(Suit::Hearts, Rank::Four).expect("standard card");
        let mut avatars = [
            Avatar::with_pool_and_strategy_power(
                avatar_id,
                Pool::new(),
                StrategyPower::new(sp(50), sp(50)),
            )
            .add_skill(SkillKind::Illusion),
            Avatar::with_pool(AvatarId::new(2), Pool::new()),
        ];
        avatars[0].receive_cards([first_card, second_card]);
        avatars[0].set_strategy_power_cost_effects(StrategyPowerCostEffects::from_effects([
            StrategyPowerCostEffect::new(
                23,
                StrategyPowerCostEffectType::SkillUsedCoefficient { delta_percent: -10 },
            ),
            StrategyPowerCostEffect::new(
                23,
                StrategyPowerCostEffectType::SkillUsedCoefficient { delta_percent: -10 },
            ),
        ]));
        let mut session = GameSession::new(avatars);
        session.set_wait_for(WaitingFor::AvatarAction { avatar_id });

        let action = Action::UseSkill {
            avatar_id,
            skill: SkillKind::Illusion,
        };
        let first_events = session.next_events(action.clone());

        assert!(matches!(
            first_events.as_slice(),
            [
                Event::ActionAccepted { action: accepted_action },
                Event::Parallel(cost_events),
                Event::StrategyPowerChanged { amount: amount_units, .. },
                Event::CardTransformed { .. },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if *accepted_action == action
                && *amount_units == -sp(20)
                && matches!(
                    cost_events.as_slice(),
                    [
                        Event::StrategyPowerCostChanged {
                            avatar_id: first_avatar_id,
                            source_id: 23,
                            skill: Some(SkillKind::Illusion),
                            coefficient_delta_percent: -10,
                        },
                        Event::StrategyPowerCostChanged {
                            avatar_id: second_avatar_id,
                            source_id: 23,
                            skill: Some(SkillKind::Illusion),
                            coefficient_delta_percent: -10,
                        },
                    ] if *first_avatar_id == avatar_id && *second_avatar_id == avatar_id
                )
                && *wait_avatar_id == avatar_id
        ));
        assert_eq!(
            session.avatars()[0].strategy_power_cost_coefficient_percent_for(SkillKind::Illusion),
            80
        );
        assert_eq!(
            session.avatar_strategy_power_cost(avatar_id, SkillKind::Illusion),
            Some(sp(16))
        );
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(30));

        let second_events = session.next_events(action);

        assert!(matches!(
            second_events.as_slice(),
            [
                Event::ActionAccepted { .. },
                Event::Parallel(_),
                Event::StrategyPowerChanged { amount: amount_units, .. },
                Event::CardTransformed { .. },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if *wait_avatar_id == avatar_id && *amount_units == -sp(16)
        ));
        assert_eq!(
            session.avatars()[0].strategy_power_cost_coefficient_percent_for(SkillKind::Illusion),
            60
        );
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(14));
    }

    #[test]
    fn game_session_keeps_avatars() {
        let session = GameSession::new(two_avatars());

        assert_eq!(session.avatars().len(), 2);
        assert_eq!(session.avatars()[0].id(), AvatarId::new(1));
        assert_eq!(session.avatars()[1].id(), AvatarId::new(2));
    }

    #[test]
    fn next_runs_until_the_queue_is_empty() {
        let avatar_id = AvatarId::new(1);
        let mut session = GameSession::new(two_avatars());

        wait_for_avatar_action(&mut session, avatar_id);
        assert_eq!(
            session.next_events(Action::Continue),
            vec![Event::ActionRejected {
                action: Action::Continue,
                reason: RejectReason::WaitingForAvatarAction
            }]
        );
        assert!(session.event_queue().is_empty());
    }

    #[test]
    fn next_events_drains_the_queue() {
        let avatar_id = AvatarId::new(1);
        let mut session = GameSession::new(two_avatars());
        session.push_front_event(Event::GameStarted);

        assert_eq!(
            session.next_events(Action::Continue),
            vec![
                Event::GameStarted,
                Event::TurnStarted { avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id }),
            ]
        );
        assert!(session.event_queue().is_empty());
        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
    }

    #[test]
    fn next_rejects_an_action_before_waiting_for_a_player() {
        let avatar_id = AvatarId::new(1);
        let action = Action::Pass { avatar_id };
        let mut session = GameSession::new(two_avatars());

        assert_eq!(
            session.next_events(action.clone()),
            vec![Event::ActionRejected {
                action,
                reason: RejectReason::NotWaitingForAction
            }]
        );
        assert_eq!(session.state(), WaitingFor::None);
    }

    #[test]
    fn next_rejects_a_pass_action_without_previous_play() {
        let avatar_id = AvatarId::new(1);
        let mut session = GameSession::new(two_avatars());
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            session.next_events(Action::Pass { avatar_id }),
            vec![Event::ActionRejected {
                action: Action::Pass { avatar_id },
                reason: RejectReason::CannotPassWithoutOpponentPattern
            }]
        );
        assert_eq!(session.avatars()[0].play_state(), &AvatarPlayState::Idle);
        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
    }

    #[test]
    fn next_accepts_a_timeout_action() {
        let avatar_id = AvatarId::new(1);
        let mut session = GameSession::new(two_avatars());
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            session.next_events(Action::Timeout { avatar_id }),
            vec![
                Event::ActionAccepted {
                    action: Action::Timeout { avatar_id }
                },
                Event::TurnTimedOut { avatar_id },
                Event::TurnEnded { avatar_id },
                Event::TurnStarted {
                    avatar_id: AvatarId::new(2)
                },
                Event::Wait(WaitingFor::AvatarAction {
                    avatar_id: AvatarId::new(2)
                }),
            ]
        );
        assert_eq!(session.avatars()[0].play_state(), &AvatarPlayState::Passed);
        assert_eq!(session.current_avatar(), 1);
        assert_eq!(
            session.state(),
            WaitingFor::AvatarAction {
                avatar_id: AvatarId::new(2)
            }
        );
    }

    #[test]
    fn next_rejects_an_action_from_another_player() {
        let avatar_id = AvatarId::new(1);
        let other_avatar_id = AvatarId::new(2);
        let action = Action::Pass {
            avatar_id: other_avatar_id,
        };
        let mut session = GameSession::new(two_avatars());
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            session.next_events(action.clone()),
            vec![Event::ActionRejected {
                action,
                reason: RejectReason::NotCurrentPlayer
            }]
        );
        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
    }

    #[test]
    fn handle_action_only_queues_events() {
        let avatar_id = AvatarId::new(1);
        let card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let pattern = Pattern::new_single(card);
        let action = Action::PlayCards {
            avatar_id,
            skill: None,
            cards: pattern.cards().to_vec(),
        };
        let mut avatars = two_avatars();
        avatars[0].receive_cards([card]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, avatar_id);

        crate::ruler::handle_action(&mut session, action.clone());

        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
        assert_eq!(session.avatars()[0].play_state(), &AvatarPlayState::Idle);
        assert_eq!(session.avatars()[0].hand().cards(), &[card]);
        assert_eq!(
            session.inner.event_queue.pop_front(),
            Some(Event::ActionAccepted {
                action: action.clone()
            })
        );
        assert_eq!(
            session.inner.event_queue.front(),
            Some(&Event::CardsPlayed {
                avatar_id,
                pattern: pattern.clone()
            })
        );

        let event = Event::ActionAccepted {
            action: Action::PlayCards {
                avatar_id,
                skill: None,
                cards: pattern.cards().to_vec(),
            },
        };
        crate::ruler::handle_event(&mut session, &event);

        assert_eq!(session.state(), WaitingFor::None);
        assert_eq!(session.avatars()[0].play_state(), &AvatarPlayState::Idle);
        assert_eq!(session.avatars()[0].hand().cards(), &[card]);

        let event = Event::CardsPlayed { avatar_id, pattern };
        crate::ruler::handle_event(&mut session, &event);

        assert!(session.avatars()[0].hand().cards().is_empty());
        assert!(matches!(
            session.avatars()[0].play_state(),
            AvatarPlayState::Played(_)
        ));
    }

    #[test]
    fn check_action_accepts_play_cards_in_hand() {
        let avatar_id = AvatarId::new(1);
        let card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let pattern = Pattern::new_single(card);
        let mut avatars = two_avatars();
        avatars[0].receive_cards([card]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            crate::ruler::check_action(
                &session,
                &Action::PlayCards {
                    avatar_id,
                    skill: None,
                    cards: pattern.cards().to_vec()
                }
            ),
            None
        );
    }

    #[test]
    fn check_action_rejects_play_cards_not_in_hand() {
        let avatar_id = AvatarId::new(1);
        let card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let pattern = Pattern::new_single(card);
        let mut session = GameSession::new(two_avatars());
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            crate::ruler::check_action(
                &session,
                &Action::PlayCards {
                    avatar_id,
                    skill: None,
                    cards: pattern.cards().to_vec()
                }
            ),
            Some(RejectReason::CardsNotInHand)
        );
    }

    #[test]
    fn check_action_rejects_continue_while_waiting() {
        let avatar_id = AvatarId::new(1);
        let mut session = GameSession::new(two_avatars());
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            crate::ruler::check_action(&session, &Action::Continue),
            Some(RejectReason::WaitingForAvatarAction)
        );
    }

    #[test]
    fn illusion_transforms_a_non_joker_hand_card_to_wildcard() {
        let avatar_id = AvatarId::new(1);
        let normal_card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let joker = Card::new_big_joker();
        let mut avatars = [
            Avatar::new(avatar_id).add_skill(SkillKind::Illusion),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
        ];
        avatars[0].receive_cards([joker, normal_card]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, avatar_id);

        let transformed_card = normal_card.change_to(Suit::Wildcard, normal_card.rank());
        let action = Action::UseSkill {
            avatar_id,
            skill: SkillKind::Illusion,
        };

        assert_eq!(
            session.next_events(action.clone()),
            vec![
                Event::ActionAccepted { action },
                Event::StrategyPowerChanged {
                    avatar_id,
                    source_id: 0,
                    amount: -sp(20),
                },
                Event::CardTransformed {
                    avatar_id,
                    from: normal_card,
                    to: transformed_card
                },
                Event::Wait(WaitingFor::AvatarAction { avatar_id }),
            ]
        );
        assert_eq!(
            session.avatars()[0].hand().cards(),
            &[joker, transformed_card]
        );
        assert_eq!(session.avatars()[0].current_strategy_power(), sp(10));
        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
    }

    #[test]
    fn illusion_rejects_when_strategy_power_is_not_enough() {
        let avatar_id = AvatarId::new(1);
        let normal_card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let mut avatars = [
            Avatar::with_pool_and_strategy_power(
                avatar_id,
                Pool::new(),
                StrategyPower::new(199, sp(50)),
            )
            .add_skill(SkillKind::Illusion),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
        ];
        avatars[0].receive_cards([normal_card]);
        let mut session = GameSession::new(avatars);
        session.set_wait_for(WaitingFor::AvatarAction { avatar_id });

        let action = Action::UseSkill {
            avatar_id,
            skill: SkillKind::Illusion,
        };

        assert_eq!(
            session.next_events(action.clone()),
            vec![Event::ActionRejected {
                action,
                reason: RejectReason::InsufficientStrategyPower
            }]
        );
        assert_eq!(session.avatars()[0].current_strategy_power(), 199);
        assert_eq!(session.avatars()[0].hand().cards(), &[normal_card]);
    }

    #[test]
    fn illusion_rejects_when_no_non_joker_hand_card_exists() {
        let avatar_id = AvatarId::new(1);
        let mut avatars = [
            Avatar::new(avatar_id).add_skill(SkillKind::Illusion),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
        ];
        avatars[0].receive_cards([
            Card::new_big_joker(),
            Card::new_wildcard(Rank::Three).expect("wildcard"),
        ]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, avatar_id);

        let action = Action::UseSkill {
            avatar_id,
            skill: SkillKind::Illusion,
        };

        assert_eq!(
            session.next_events(action.clone()),
            vec![Event::ActionRejected {
                action,
                reason: RejectReason::SkillHasNoTarget
            }]
        );
        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
    }

    #[test]
    fn illusion_rejects_when_avatar_does_not_have_the_skill() {
        let avatar_id = AvatarId::new(1);
        let normal_card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let mut session = GameSession::new(two_avatars());
        session.inner.avatars[0].receive_cards([normal_card]);
        wait_for_avatar_action(&mut session, avatar_id);

        let action = Action::UseSkill {
            avatar_id,
            skill: SkillKind::Illusion,
        };

        assert_eq!(
            session.next_events(action.clone()),
            vec![Event::ActionRejected {
                action,
                reason: RejectReason::PlayerHasNoSkill
            }]
        );
    }

    #[test]
    fn check_pattern_rejects_cards_not_in_hand() {
        let avatar_id = AvatarId::new(1);
        let card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let pattern = Pattern::new_single(card);
        let session = GameSession::new(two_avatars());

        assert_eq!(
            crate::ruler::check_pattern(&session, avatar_id, None, pattern.cards()),
            Err(RejectReason::CardsNotInHand)
        );
    }

    #[test]
    fn check_pattern_rejects_pattern_that_cannot_beat_previous_play() {
        let first_avatar_id = AvatarId::new(1);
        let second_avatar_id = AvatarId::new(2);
        let seven = Card::new_standard(Suit::Spades, Rank::Seven).expect("standard card");
        let eight = Card::new_standard(Suit::Hearts, Rank::Eight).expect("standard card");
        let three = Card::new_standard(Suit::Clubs, Rank::Three).expect("standard card");
        let first_pattern = Pattern::new_single(seven);
        let second_pattern = Pattern::new_single(three);
        let mut avatars = two_avatars();
        avatars[0].receive_cards([seven, eight]);
        avatars[1].receive_cards([three]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, first_avatar_id);

        assert_eq!(
            session.next_events(Action::PlayCards {
                avatar_id: first_avatar_id,
                skill: None,
                cards: first_pattern.cards().to_vec(),
            }),
            vec![
                Event::ActionAccepted {
                    action: Action::PlayCards {
                        avatar_id: first_avatar_id,
                        skill: None,
                        cards: first_pattern.cards().to_vec(),
                    }
                },
                Event::CardsPlayed {
                    avatar_id: first_avatar_id,
                    pattern: first_pattern
                },
                Event::TurnEnded {
                    avatar_id: first_avatar_id
                },
                Event::TurnStarted {
                    avatar_id: second_avatar_id
                },
                Event::Wait(WaitingFor::AvatarAction {
                    avatar_id: second_avatar_id
                }),
            ]
        );

        assert_eq!(
            crate::ruler::check_pattern(&session, second_avatar_id, None, second_pattern.cards()),
            Err(RejectReason::PatternCannotBeatOpponent)
        );
    }

    #[test]
    fn check_pattern_accepts_pattern_that_beats_previous_play() {
        let first_avatar_id = AvatarId::new(1);
        let second_avatar_id = AvatarId::new(2);
        let seven = Card::new_standard(Suit::Spades, Rank::Seven).expect("standard card");
        let three = Card::new_standard(Suit::Clubs, Rank::Three).expect("standard card");
        let eight = Card::new_standard(Suit::Hearts, Rank::Eight).expect("standard card");
        let first_pattern = Pattern::new_single(seven);
        let second_pattern = Pattern::new_single(eight);
        let mut avatars = two_avatars();
        avatars[0].receive_cards([seven, three]);
        avatars[1].receive_cards([eight]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, first_avatar_id);

        assert_eq!(
            session.next_events(Action::PlayCards {
                avatar_id: first_avatar_id,
                skill: None,
                cards: first_pattern.cards().to_vec(),
            }),
            vec![
                Event::ActionAccepted {
                    action: Action::PlayCards {
                        avatar_id: first_avatar_id,
                        skill: None,
                        cards: first_pattern.cards().to_vec(),
                    }
                },
                Event::CardsPlayed {
                    avatar_id: first_avatar_id,
                    pattern: first_pattern
                },
                Event::TurnEnded {
                    avatar_id: first_avatar_id
                },
                Event::TurnStarted {
                    avatar_id: second_avatar_id
                },
                Event::Wait(WaitingFor::AvatarAction {
                    avatar_id: second_avatar_id
                }),
            ]
        );

        assert_eq!(
            crate::ruler::check_pattern(&session, second_avatar_id, None, second_pattern.cards()),
            Ok(second_pattern)
        );
    }

    #[test]
    fn next_accepts_a_play_cards_action() {
        let avatar_id = AvatarId::new(1);
        let card = Card::new_standard(Suit::Spades, Rank::Three).expect("standard card");
        let pattern = Pattern::new_single(card);
        let mut avatars = two_avatars();
        avatars[0].receive_cards([card]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, avatar_id);

        assert_eq!(
            session.next_events(Action::PlayCards {
                avatar_id,
                skill: None,
                cards: pattern.cards().to_vec(),
            }),
            vec![
                Event::ActionAccepted {
                    action: Action::PlayCards {
                        avatar_id,
                        skill: None,
                        cards: pattern.cards().to_vec()
                    }
                },
                Event::CardsPlayed {
                    avatar_id,
                    pattern: pattern.clone()
                },
                Event::TurnEnded { avatar_id },
                Event::GameEnded { winner: avatar_id },
            ]
        );
        assert_eq!(
            session.avatars()[0].play_state(),
            &AvatarPlayState::Played(pattern)
        );
        assert!(session.avatars()[0].hand().cards().is_empty());
        assert!(session.avatars()[0].discard_queue().is_empty());
        assert!(session.has_game_ended());
    }

    #[test]
    fn turn_start_moves_previous_played_cards_to_discard_queue() {
        let first_avatar_id = AvatarId::new(1);
        let second_avatar_id = AvatarId::new(2);
        let seven = Card::new_standard(Suit::Spades, Rank::Seven).expect("standard card");
        let eight = Card::new_standard(Suit::Hearts, Rank::Eight).expect("standard card");
        let first_pattern = Pattern::new_single(seven);
        let mut avatars = two_avatars();
        avatars[0].receive_cards([seven, eight]);
        let mut session = GameSession::new(avatars);
        wait_for_avatar_action(&mut session, first_avatar_id);

        assert_eq!(
            session.next_events(Action::PlayCards {
                avatar_id: first_avatar_id,
                skill: None,
                cards: first_pattern.cards().to_vec(),
            }),
            vec![
                Event::ActionAccepted {
                    action: Action::PlayCards {
                        avatar_id: first_avatar_id,
                        skill: None,
                        cards: first_pattern.cards().to_vec(),
                    }
                },
                Event::CardsPlayed {
                    avatar_id: first_avatar_id,
                    pattern: first_pattern.clone()
                },
                Event::TurnEnded {
                    avatar_id: first_avatar_id
                },
                Event::TurnStarted {
                    avatar_id: second_avatar_id
                },
                Event::Wait(WaitingFor::AvatarAction {
                    avatar_id: second_avatar_id
                }),
            ]
        );
        assert_eq!(
            session.avatars()[0].play_state(),
            &AvatarPlayState::Played(first_pattern)
        );
        assert_eq!(session.avatars()[0].hand().cards(), &[eight]);
        assert!(session.avatars()[0].discard_queue().is_empty());

        let pass_events = session.next_events(Action::Pass {
            avatar_id: second_avatar_id,
        });
        assert!(matches!(
            pass_events.as_slice(),
            [
                Event::ActionAccepted {
                    action: Action::Pass {
                        avatar_id: accepted_avatar_id
                    }
                },
                Event::TurnPassed {
                    avatar_id: passed_avatar_id
                },
                Event::TurnEnded {
                    avatar_id: ended_avatar_id
                },
                Event::TurnStarted {
                    avatar_id: started_avatar_id
                },
                Event::Parallel(strategy_events),
                Event::Wait(WaitingFor::AvatarAction {
                    avatar_id: wait_avatar_id
                }),
            ] if matches!(
                strategy_events.as_slice(),
                [
                    Event::StrategyPowerChanged {
                        avatar_id,
                        source_id: 0,
                        amount,
                    },
                ] if *avatar_id == *started_avatar_id && *amount == sp(4)
            )
                && *accepted_avatar_id == second_avatar_id
                && *passed_avatar_id == second_avatar_id
                && *ended_avatar_id == second_avatar_id
                && *started_avatar_id == first_avatar_id
                && *wait_avatar_id == first_avatar_id
        ));
        assert_eq!(session.avatars()[0].play_state(), &AvatarPlayState::Idle);
        assert_eq!(session.avatars()[0].discard_queue().front(), Some(&seven));
    }

    fn wait_for_avatar_action(session: &mut GameSession, avatar_id: AvatarId) {
        session.push_front_event(Event::GameStarted);
        assert_eq!(
            session.next_events(Action::Continue),
            vec![
                Event::GameStarted,
                Event::TurnStarted { avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id }),
            ]
        );
        assert_eq!(session.current_avatar_id(), avatar_id);
        assert_eq!(session.state(), WaitingFor::AvatarAction { avatar_id });
    }

    fn two_avatars() -> [Avatar; 2] {
        [
            Avatar::with_pool(AvatarId::new(1), Pool::standard()),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
        ]
    }
}
