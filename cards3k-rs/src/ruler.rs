use crate::pattern::recognizer::{
    available_patterns as recognize_available_patterns, best_recognized_pattern, is_bomb,
    lead_pattern_sort_key, recognize_pattern as recognize_normal_pattern,
    recognize_patterns as recognize_normal_patterns, response_pattern_sort_key,
};
use crate::pattern::{AmendType, Amends};
use crate::{
    Action, AvatarId, AvatarPlayState, Card, Event, GameSession, OrderRule, Pattern, PatternKind,
    PatternRecognition, SkillKind, WaitingFor,
};

/// 玩家动作被拒绝的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// 当前会话没有在等待玩家动作。
    NotWaitingForAction,
    /// 对局已经结束。
    GameAlreadyEnded,
    /// 当前等待的不是这个玩家。
    NotCurrentPlayer,
    /// 当前正在等待玩家动作，不能继续推进事件队列。
    WaitingForAvatarAction,
    /// 找不到该玩家控制的出牌主体。
    PlayerHasNoAvatar,
    /// 该玩家没有这个技能。
    PlayerHasNoSkill,
    /// 玩家试图打出的牌不在手牌中。
    CardsNotInHand,
    /// 玩家打出的牌型无法压过对手当前牌型。
    PatternCannotBeatOpponent,
    /// 牌桌上没有需要压过的牌，玩家不能不出。
    CannotPassWithoutOpponentPattern,
    /// 玩家试图打出的卡牌无法识别为该技能支持的牌型。
    UnrecognizedPattern,
    /// 技能当前没有可选目标。
    SkillHasNoTarget,
    /// 当前策力不足以使用技能。
    InsufficientStrategyPower,
}

pub fn check_action(session: &GameSession, action: &Action) -> Option<RejectReason> {
    if matches!(action, Action::Continue) {
        return check_continue(session);
    }

    if let Some(reason) = check_waiting_player(session, action) {
        return Some(reason);
    }

    let avatar_id = action.avatar_id()?;

    if !session.has_avatar(avatar_id) {
        return Some(RejectReason::PlayerHasNoAvatar);
    }

    match action {
        Action::UseSkill { skill, .. } => {
            if !session.avatar_has_skill(avatar_id, *skill) {
                return Some(RejectReason::PlayerHasNoSkill);
            }

            skill.check_action(session, avatar_id)
        }
        Action::PlayCards { skill, cards, .. } => {
            check_pattern(session, avatar_id, *skill, cards).err()
        }
        Action::Pass { .. } => match session.previous_avatar_play_state(avatar_id) {
            Some(AvatarPlayState::Played(_)) => None,
            _ => Some(RejectReason::CannotPassWithoutOpponentPattern),
        },
        Action::Continue | Action::Timeout { .. } => None,
    }
}

pub fn check_pattern(
    session: &GameSession,
    avatar_id: AvatarId,
    skill: Option<SkillKind>,
    cards: &[Card],
) -> Result<Pattern, RejectReason> {
    if let Some(skill) = skill
        && !session.avatar_has_skill(avatar_id, skill)
    {
        return Err(RejectReason::PlayerHasNoSkill);
    }

    if !session.avatar_has_cards(avatar_id, cards) {
        return Err(RejectReason::CardsNotInHand);
    }

    let Some(amends) = session.avatar_amends(avatar_id) else {
        return Err(RejectReason::PlayerHasNoAvatar);
    };
    let candidates = recognize_patterns(skill, cards, &amends);
    if candidates.is_empty() {
        return Err(RejectReason::UnrecognizedPattern);
    }

    select_pattern_for_order(session, avatar_id, candidates, &amends)
}

/// 返回可选牌型及其实体牌组合。同一组万能牌可能对应多种牌型。
/// 整副牌的点数表使用 [`crate::BasicActionId::all`]，训练用的当前候选使用 [`GameSession::legal_basic_action_ids`]。
pub fn available_patterns(cards: &[Card], amends: &Amends) -> Vec<Pattern> {
    recognize_available_patterns(cards, amends)
}

pub fn best_pattern(
    cards: &[Card],
    opponent_pattern: Option<&Pattern>,
    amends: &Amends,
) -> Option<Pattern> {
    let patterns = crate::pattern::recognizer::rank_candidates(cards, amends);
    best_pattern_from_candidates(patterns, opponent_pattern, amends)
}

fn best_pattern_from_candidates(
    patterns: Vec<Pattern>,
    opponent_pattern: Option<&Pattern>,
    amends: &Amends,
) -> Option<Pattern> {
    match opponent_pattern {
        Some(opponent) => patterns
            .into_iter()
            .filter(|pattern| can_beat_with_amends(pattern, opponent, amends))
            .min_by_key(response_pattern_sort_key),
        None => best_lead_pattern(patterns),
    }
}

pub fn recognize_pattern(
    skill: Option<SkillKind>,
    cards: &[Card],
    amends: &Amends,
) -> PatternRecognition {
    match skill {
        None => recognize_normal_pattern(cards, amends),
        Some(SkillKind::Illusion) => PatternRecognition::Invalid,
    }
}

pub(crate) fn handle_action(session: &mut GameSession, action: Action) {
    if let Some(reason) = check_action(session, &action) {
        session.push_front_event(Event::ActionRejected { action, reason });
        return;
    }

    if matches!(action, Action::Continue) {
        return;
    }

    match &action {
        Action::UseSkill { avatar_id, skill } => {
            match skill.events_for_action(session, *avatar_id) {
                Ok(events) => push_front_events(session, events),
                Err(reason) => {
                    session.push_front_event(Event::ActionRejected {
                        action: action.clone(),
                        reason,
                    });
                    return;
                }
            }
        }
        Action::PlayCards {
            avatar_id,
            skill,
            cards,
        } => {
            if let Ok(pattern) = check_pattern(session, *avatar_id, *skill, cards) {
                session.push_front_event(Event::TurnEnded {
                    avatar_id: *avatar_id,
                });
                session.push_front_event(Event::CardsPlayed {
                    avatar_id: *avatar_id,
                    pattern,
                });
            }
        }
        Action::Pass { avatar_id } => {
            session.push_front_event(Event::TurnEnded {
                avatar_id: *avatar_id,
            });
            session.push_front_event(Event::TurnPassed {
                avatar_id: *avatar_id,
            });
        }
        Action::Timeout { avatar_id } => {
            session.push_front_event(Event::TurnEnded {
                avatar_id: *avatar_id,
            });
            session.push_front_event(Event::TurnTimedOut {
                avatar_id: *avatar_id,
            });
        }
        Action::Continue => {}
    }

    session.push_front_event(Event::ActionAccepted { action });
}

pub(crate) fn handle_event(session: &mut GameSession, event: &Event) {
    match event {
        Event::Parallel(events) => {
            for event in events {
                handle_event(session, event);
            }
        }
        Event::CardsDealt { avatar_id, cards } => {
            session.deal_avatar_cards(*avatar_id, cards);
        }
        Event::CardTransformed {
            avatar_id,
            from,
            to,
        } => {
            session.change_avatar_card(*avatar_id, *from, *to);
        }
        Event::GameStarted => {
            session.reset_avatars_strategy_power();

            let draw_count = session.initial_draw_count();
            let deal_events = session
                .avatar_ids()
                .into_iter()
                .filter_map(|avatar_id| {
                    let cards = session.choose_avatar_cards(avatar_id, draw_count);

                    if cards.is_empty() {
                        None
                    } else {
                        Some(Event::CardsDealt { avatar_id, cards })
                    }
                })
                .collect::<Vec<_>>();

            session.push_front_event(Event::TurnStarted {
                avatar_id: session.current_avatar_id(),
            });

            if !deal_events.is_empty() {
                session.push_front_event(Event::Parallel(deal_events));
            }
        }
        Event::TurnStarted { avatar_id } => {
            session.set_current_avatar(*avatar_id);
            session.reset_avatar_play_state(*avatar_id);
            session.push_front_event(Event::Wait(WaitingFor::AvatarAction {
                avatar_id: *avatar_id,
            }));
        }
        Event::TurnEnded { avatar_id } => {
            if session.avatar_has_played_this_turn(*avatar_id)
                && session.avatar_has_empty_hand(*avatar_id)
            {
                session.push_front_event(Event::GameEnded { winner: *avatar_id });
                return;
            }

            let next_avatar_id = session.advance_current_avatar_after(*avatar_id);
            session.push_front_event(Event::TurnStarted {
                avatar_id: next_avatar_id,
            });
        }
        Event::GameEnded { .. } => {
            session.end_game();
        }
        Event::CardsPlayed { avatar_id, pattern } => {
            session.mark_avatar_played(*avatar_id, pattern.clone());
        }
        Event::ScoreEffectTriggered { .. } => {}
        Event::StrategyPowerChanged {
            avatar_id, amount, ..
        } => {
            session.change_avatar_strategy_power(*avatar_id, *amount);
        }
        Event::StrategyPowerCostChanged {
            avatar_id,
            skill,
            coefficient_delta_percent,
            ..
        } => {
            session.change_avatar_strategy_power_cost_coefficient(
                *avatar_id,
                *skill,
                *coefficient_delta_percent,
            );
        }
        Event::TurnPassed { avatar_id } | Event::TurnTimedOut { avatar_id } => {
            session.mark_avatar_passed(*avatar_id);
        }
        Event::ActionRejected { .. } => {}
        Event::ActionAccepted { .. } => {
            session.set_state(WaitingFor::None);
        }
        Event::Wait(waiting_for) => {
            session.set_wait_for(*waiting_for);
        }
    }
}

fn push_front_events(session: &mut GameSession, events: Vec<Event>) {
    for event in events.into_iter().rev() {
        session.push_front_event(event);
    }
}

fn recognize_patterns(skill: Option<SkillKind>, cards: &[Card], amends: &Amends) -> Vec<Pattern> {
    match skill {
        None => recognize_normal_patterns(cards, amends),
        Some(SkillKind::Illusion) => Vec::new(),
    }
}

fn best_lead_pattern(patterns: Vec<Pattern>) -> Option<Pattern> {
    let mut fallback_bomb: Option<Pattern> = None;
    let mut best_normal: Option<Pattern> = None;

    for pattern in patterns {
        if is_bomb(&pattern) {
            if fallback_bomb
                .as_ref()
                .is_none_or(|best| lead_pattern_sort_key(&pattern) > lead_pattern_sort_key(best))
            {
                fallback_bomb = Some(pattern);
            }
            continue;
        }

        if best_normal
            .as_ref()
            .is_none_or(|best| lead_pattern_sort_key(&pattern) > lead_pattern_sort_key(best))
        {
            best_normal = Some(pattern);
        }
    }

    best_normal.or(fallback_bomb)
}

fn select_pattern_for_order(
    session: &GameSession,
    avatar_id: AvatarId,
    candidates: Vec<Pattern>,
    amends: &Amends,
) -> Result<Pattern, RejectReason> {
    match session.previous_avatar_play_state(avatar_id) {
        Some(AvatarPlayState::Played(opponent_pattern)) => candidates
            .into_iter()
            .filter(|pattern| can_beat_with_amends(pattern, opponent_pattern, amends))
            .min_by_key(response_pattern_sort_key)
            .ok_or(RejectReason::PatternCannotBeatOpponent),
        _ => best_recognized_pattern(candidates).ok_or(RejectReason::UnrecognizedPattern),
    }
}

pub(crate) fn can_beat_with_amends(pattern: &Pattern, other: &Pattern, amends: &Amends) -> bool {
    OrderRule::Default.can_beat(pattern, other)
        || (amends.contains(AmendType::EqualRankCanBeatNormal)
            && equal_rank_can_beat_normal(pattern, other))
}

fn equal_rank_can_beat_normal(pattern: &Pattern, other: &Pattern) -> bool {
    if !same_normal_pattern_shape(pattern.kind(), other.kind()) {
        return false;
    }

    pattern.strength().rank().is_some() && pattern.strength().rank() == other.strength().rank()
}

fn same_normal_pattern_shape(kind: &PatternKind, other_kind: &PatternKind) -> bool {
    match (kind, other_kind) {
        (PatternKind::Single { .. }, PatternKind::Single { .. })
        | (PatternKind::Pair { .. }, PatternKind::Pair { .. })
        | (PatternKind::Triple { .. }, PatternKind::Triple { .. })
        | (PatternKind::ThreeWithOne { .. }, PatternKind::ThreeWithOne { .. })
        | (PatternKind::ThreeWithPair { .. }, PatternKind::ThreeWithPair { .. }) => true,
        (PatternKind::Straight { ranks }, PatternKind::Straight { ranks: other_ranks }) => {
            ranks.len() == other_ranks.len()
        }
        (PatternKind::PairSequence { ranks }, PatternKind::PairSequence { ranks: other_ranks }) => {
            ranks.len() == other_ranks.len()
        }
        (
            PatternKind::Airplane {
                triple_ranks,
                single_ranks,
                pair_ranks,
            },
            PatternKind::Airplane {
                triple_ranks: other_triple_ranks,
                single_ranks: other_single_ranks,
                pair_ranks: other_pair_ranks,
            },
        ) => {
            triple_ranks.len() == other_triple_ranks.len()
                && single_ranks.len() == other_single_ranks.len()
                && pair_ranks.len() == other_pair_ranks.len()
        }
        (PatternKind::Bomb { .. }, _)
        | (PatternKind::JokerBomb, _)
        | (_, PatternKind::Bomb { .. })
        | (_, PatternKind::JokerBomb) => false,
        _ => false,
    }
}

fn check_waiting_player(session: &GameSession, action: &Action) -> Option<RejectReason> {
    let action_avatar_id = action.avatar_id()?;

    if session.has_game_ended() {
        return Some(RejectReason::GameAlreadyEnded);
    }

    match session.state() {
        WaitingFor::None => Some(RejectReason::NotWaitingForAction),
        WaitingFor::AvatarAction { avatar_id } if avatar_id == action_avatar_id => None,
        WaitingFor::AvatarAction { .. } => Some(RejectReason::NotCurrentPlayer),
    }
}

fn check_continue(session: &GameSession) -> Option<RejectReason> {
    if session.has_game_ended() {
        return Some(RejectReason::GameAlreadyEnded);
    }

    match session.state() {
        WaitingFor::None => None,
        WaitingFor::AvatarAction { .. } => Some(RejectReason::WaitingForAvatarAction),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::recognizer::STRAIGHT_RANKS_LOW_TO_HIGH;
    use crate::{AmendType, PatternKind, PatternStrength, Rank, Suit};

    #[test]
    fn normal_pattern_uses_wildcard_as_a_standard_card() {
        let wildcard = wildcard(100, Rank::Seven);
        let seven = standard(Suit::Hearts, Rank::Seven);

        let pattern = match recognize_pattern(None, &[wildcard, seven], &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should form a pair"),
        };

        assert_eq!(pattern.kind(), &PatternKind::Pair { rank: Rank::Seven });
        assert_eq!(pattern.cards(), &[wildcard, seven]);
    }

    #[test]
    fn wildcard_pair_with_natural_card_uses_highest_selected_rank() {
        let wildcard_two = wildcard(100, Rank::Two);
        let ace = standard(Suit::Spades, Rank::Ace);
        let pair_ace = Pattern::new_pair([
            standard(Suit::Clubs, Rank::Ace),
            standard(Suit::Diamonds, Rank::Ace),
        ])
        .expect("pair ace");

        let pattern = match recognize_pattern(None, &[wildcard_two, ace], &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should form a pair"),
        };
        let response = best_pattern(&[wildcard_two, ace], Some(&pair_ace), &Amends::empty())
            .expect("wildcard pair should beat pair ace");

        assert_eq!(pattern.kind(), &PatternKind::Pair { rank: Rank::Two });
        assert_eq!(pattern.strength(), PatternStrength::Rank(Rank::Two));
        assert_eq!(pattern.cards(), &[wildcard_two, ace]);
        assert_eq!(response.kind(), &PatternKind::Pair { rank: Rank::Two });
        assert!(OrderRule::Default.can_beat(&pattern, &pair_ace));
    }

    #[test]
    fn normal_pattern_uses_wildcard_in_straights() {
        let wildcard = wildcard(100, Rank::Seven);
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            wildcard,
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should form a straight"),
        };

        assert_eq!(
            pattern.kind(),
            &PatternKind::Straight {
                ranks: vec![Rank::Three, Rank::Four, Rank::Five, Rank::Six, Rank::Seven,],
            }
        );
        assert_eq!(pattern.cards(), &cards);
    }

    #[test]
    fn normal_pattern_orders_wildcard_straight_by_effective_ranks() {
        let wildcard = wildcard(100, Rank::Five);
        let three = standard(Suit::Clubs, Rank::Three);
        let four = standard(Suit::Diamonds, Rank::Four);
        let six = standard(Suit::Spades, Rank::Six);
        let seven = standard(Suit::Hearts, Rank::Seven);
        let selected_cards = [wildcard, seven, six, four, three];

        let pattern = match recognize_pattern(None, &selected_cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should form a straight"),
        };

        assert_eq!(
            pattern.kind(),
            &PatternKind::Straight {
                ranks: vec![Rank::Three, Rank::Four, Rank::Five, Rank::Six, Rank::Seven,],
            }
        );
        assert_eq!(pattern.cards(), &[three, four, wildcard, six, seven]);
    }

    #[test]
    fn normal_pattern_prefers_high_wildcard_straight() {
        let wildcard = wildcard(100, Rank::Ace);
        let cards = [
            standard(Suit::Clubs, Rank::Ten),
            standard(Suit::Diamonds, Rank::Jack),
            standard(Suit::Hearts, Rank::Queen),
            standard(Suit::Spades, Rank::King),
            wildcard,
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should form a high straight"),
        };

        assert_eq!(
            pattern.kind(),
            &PatternKind::Straight {
                ranks: vec![Rank::Ten, Rank::Jack, Rank::Queen, Rank::King, Rank::Ace,],
            }
        );
        assert_eq!(pattern.cards(), &cards);
    }

    #[test]
    fn normal_pattern_uses_wildcard_in_bombs() {
        let wildcard = wildcard(100, Rank::Nine);
        let cards = [
            standard(Suit::Clubs, Rank::Nine),
            standard(Suit::Diamonds, Rank::Nine),
            standard(Suit::Hearts, Rank::Nine),
            wildcard,
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should form a bomb"),
        };

        assert_eq!(pattern.kind(), &PatternKind::Bomb { rank: Rank::Nine });
        assert_eq!(pattern.cards(), &cards);
    }

    #[test]
    fn wildcard_does_not_kick_natural_triple_as_three_with_one() {
        let wildcard = wildcard(100, Rank::Nine);
        let cards = [
            standard(Suit::Clubs, Rank::Nine),
            standard(Suit::Diamonds, Rank::Nine),
            standard(Suit::Hearts, Rank::Nine),
            wildcard,
        ];
        let patterns = available_patterns(&cards, &Amends::empty());

        assert!(
            patterns
                .iter()
                .any(|pattern| pattern.kind() == &PatternKind::Bomb { rank: Rank::Nine })
        );
        assert!(
            !patterns
                .iter()
                .any(|pattern| matches!(pattern.kind(), PatternKind::ThreeWithOne { .. }))
        );
    }

    #[test]
    fn normal_pattern_uses_wildcard_to_complete_three_with_pair() {
        let wildcard = wildcard(100, Rank::Ten);
        let cards = [
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Nine),
            wildcard,
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should complete a pair wing"),
        };

        assert!(matches!(
            pattern.kind(),
            PatternKind::ThreeWithPair {
                triple_rank: Rank::Five,
                pair_rank: Rank::Nine,
            }
        ));
        assert_eq!(pattern.cards(), &cards);
    }

    #[test]
    fn normal_pattern_uses_wildcards_in_airplanes() {
        let first_wildcard = wildcard(100, Rank::Three);
        let second_wildcard = wildcard(101, Rank::Four);
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            first_wildcard,
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Spades, Rank::Four),
            second_wildcard,
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcards should form an airplane"),
        };

        assert_eq!(
            pattern.kind(),
            &PatternKind::Airplane {
                triple_ranks: vec![Rank::Three, Rank::Four],
                single_ranks: Vec::new(),
                pair_ranks: Vec::new(),
            }
        );
        assert_eq!(pattern.cards(), &cards);
    }

    #[test]
    fn normal_pattern_uses_wildcard_to_complete_airplane_pair_wings() {
        let wildcard = wildcard(100, Rank::Eight);
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
            wildcard,
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcard should complete airplane pair wings"),
        };

        assert!(matches!(
            pattern.kind(),
            PatternKind::Airplane {
                triple_ranks,
                single_ranks,
                pair_ranks,
            } if triple_ranks == &vec![Rank::Three, Rank::Four]
                && single_ranks.is_empty()
                && pair_ranks == &vec![Rank::Seven, Rank::Eight]
        ));
        assert_eq!(pattern.cards(), &cards);
    }

    #[test]
    fn wildcard_does_not_replace_jokers() {
        let wildcard = wildcard(100, Rank::Three);

        assert_eq!(
            recognize_pattern(None, &[wildcard, Card::new_small_joker()], &Amends::empty()),
            PatternRecognition::Invalid
        );
    }

    #[test]
    fn wildcard_pair_strength_uses_highest_selected_wildcard_rank() {
        let wildcard_three = wildcard(100, Rank::Three);
        let wildcard_four = wildcard(101, Rank::Four);
        let wildcard_six = wildcard(102, Rank::Six);

        let weaker =
            match recognize_pattern(None, &[wildcard_three, wildcard_four], &Amends::empty()) {
                PatternRecognition::Recognized(pattern) => pattern,
                PatternRecognition::Invalid => panic!("wildcards should form a pair"),
            };
        let stronger =
            match recognize_pattern(None, &[wildcard_three, wildcard_six], &Amends::empty()) {
                PatternRecognition::Recognized(pattern) => pattern,
                PatternRecognition::Invalid => panic!("wildcards should form a pair"),
            };

        assert_eq!(weaker.kind(), &PatternKind::Pair { rank: Rank::Four });
        assert_eq!(weaker.strength(), PatternStrength::Rank(Rank::Four));
        assert_eq!(stronger.kind(), &PatternKind::Pair { rank: Rank::Six });
        assert_eq!(stronger.strength(), PatternStrength::Rank(Rank::Six));
        assert!(OrderRule::Default.can_beat(&stronger, &weaker));
        assert!(!OrderRule::Default.can_beat(&weaker, &stronger));
    }

    #[test]
    fn six_wildcards_can_be_recognized_as_an_airplane() {
        let cards = [
            wildcard(100, Rank::Three),
            wildcard(101, Rank::Four),
            wildcard(102, Rank::Five),
            wildcard(103, Rank::Six),
            wildcard(104, Rank::Seven),
            wildcard(105, Rank::Eight),
        ];

        let pattern = match recognize_pattern(None, &cards, &Amends::empty()) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("wildcards should form an airplane"),
        };

        assert_eq!(pattern.strength(), PatternStrength::Rank(Rank::Eight));
        assert!(matches!(
            pattern.kind(),
            PatternKind::Airplane {
                triple_ranks,
                single_ranks,
                pair_ranks,
            } if triple_ranks == &vec![Rank::Seven, Rank::Eight]
                && single_ranks.is_empty()
                && pair_ranks.is_empty()
        ));
    }

    #[test]
    fn available_patterns_include_wildcard_substitutions() {
        let wildcard = wildcard(100, Rank::Seven);
        let three = standard(Suit::Hearts, Rank::Three);
        let four = standard(Suit::Clubs, Rank::Four);
        let five = standard(Suit::Diamonds, Rank::Five);
        let six = standard(Suit::Spades, Rank::Six);
        let patterns = available_patterns(&[three, four, five, six, wildcard], &Amends::empty());

        assert!(patterns.iter().any(|pattern| matches!(
            pattern.kind(),
            PatternKind::Straight { ranks }
                if ranks == &vec![
                    Rank::Three,
                    Rank::Four,
                    Rank::Five,
                    Rank::Six,
                    Rank::Seven,
                ] && pattern.cards().contains(&wildcard)
        )));
    }

    #[test]
    fn gapped_straight_requires_amend() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Six),
            standard(Suit::Spades, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
        ];
        let amends = Amends::from_types([AmendType::GappedStraight]);

        assert_eq!(
            recognize_pattern(None, &cards, &Amends::empty()),
            PatternRecognition::Invalid
        );

        let pattern = match recognize_pattern(None, &cards, &amends) {
            PatternRecognition::Recognized(pattern) => pattern,
            PatternRecognition::Invalid => panic!("gapped straight should be recognized"),
        };

        assert_eq!(
            pattern.kind(),
            &PatternKind::Straight {
                ranks: vec![Rank::Three, Rank::Four, Rank::Six, Rank::Seven, Rank::Eight,],
            }
        );
        assert!(
            available_patterns(&cards, &amends)
                .iter()
                .any(|pattern| matches!(
                    pattern.kind(),
                    PatternKind::Straight { ranks }
                        if ranks == &vec![
                            Rank::Three,
                            Rank::Four,
                            Rank::Six,
                            Rank::Seven,
                            Rank::Eight,
                        ]
                ))
        );
    }

    #[test]
    fn equal_rank_amend_can_beat_normal_patterns_only() {
        let opponent = Pattern::new_pair([
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
        ])
        .expect("pair");
        let cards = [
            standard(Suit::Hearts, Rank::Seven),
            standard(Suit::Spades, Rank::Seven),
        ];
        let amends = Amends::from_types([AmendType::EqualRankCanBeatNormal]);

        assert!(best_pattern(&cards, Some(&opponent), &Amends::empty()).is_none());
        assert_eq!(
            best_pattern(&cards, Some(&opponent), &amends)
                .expect("equal pair can beat")
                .kind(),
            &PatternKind::Pair { rank: Rank::Seven }
        );

        let bomb = Pattern::new_bomb([
            standard(Suit::Clubs, Rank::King),
            standard(Suit::Diamonds, Rank::King),
            standard(Suit::Hearts, Rank::King),
            standard(Suit::Spades, Rank::King),
        ])
        .expect("bomb");
        assert!(!can_beat_with_amends(&bomb, &bomb, &amends));
    }

    #[test]
    fn available_patterns_uses_distinct_airplane_kicker_ranks() {
        let cards = vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Clubs, Rank::Six),
            standard(Suit::Diamonds, Rank::Six),
            standard(Suit::Hearts, Rank::Six),
        ];
        let patterns = available_patterns(&cards, &Amends::empty());

        assert!(patterns.iter().any(|pattern| matches!(
            pattern.kind(),
            PatternKind::Airplane {
                triple_ranks,
                single_ranks,
                pair_ranks,
            } if triple_ranks == &vec![Rank::Five, Rank::Six]
                && single_ranks == &vec![Rank::Three, Rank::Four]
                && pair_ranks.is_empty()
        )));
    }

    #[test]
    fn best_pattern_leads_with_airplane_single_wings_when_available() {
        let cards = vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Clubs, Rank::Six),
            standard(Suit::Diamonds, Rank::Six),
            standard(Suit::Hearts, Rank::Six),
        ];

        let Some(pattern) = best_pattern(&cards, None, &Amends::empty()) else {
            panic!("best pattern should exist");
        };

        assert_eq!(pattern.cards().len(), 8);
        assert!(matches!(
            pattern.kind(),
            PatternKind::Airplane {
                triple_ranks,
                single_ranks,
                pair_ranks,
            } if triple_ranks == &vec![Rank::Five, Rank::Six]
                && single_ranks == &vec![Rank::Three, Rank::Four]
                && pair_ranks.is_empty()
        ));
    }

    #[test]
    fn available_patterns_with_many_wildcards_stays_bounded() {
        let cards: Vec<_> = (0..8)
            .map(|index| wildcard(200 + index, STRAIGHT_RANKS_LOW_TO_HIGH[index]))
            .collect();

        let patterns = available_patterns(&cards, &Amends::empty());

        assert!(!patterns.is_empty());
        assert!(patterns.len() < 1_000);
    }

    #[test]
    fn normal_pattern_recognizes_many_wildcards_without_cartesian_expansion() {
        let cards: Vec<_> = (0..8)
            .map(|index| wildcard(300 + index, STRAIGHT_RANKS_LOW_TO_HIGH[index]))
            .collect();

        assert!(matches!(
            recognize_pattern(None, &cards, &Amends::empty()),
            PatternRecognition::Recognized(_)
        ));
    }

    #[test]
    fn best_pattern_leads_with_most_cards_without_using_bombs() {
        let cards = vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Clubs, Rank::Ace),
            standard(Suit::Diamonds, Rank::Ace),
            standard(Suit::Hearts, Rank::Ace),
            standard(Suit::Spades, Rank::Ace),
        ];

        let Some(pattern) = best_pattern(&cards, None, &Amends::empty()) else {
            panic!("best pattern should exist");
        };

        assert!(matches!(pattern.kind(), PatternKind::Straight { ranks } if ranks.len() == 5));
    }

    #[test]
    fn best_pattern_avoids_bomb_when_cards_can_be_played_as_triple() {
        let cards = vec![
            standard(Suit::Clubs, Rank::Ace),
            standard(Suit::Diamonds, Rank::Ace),
            standard(Suit::Hearts, Rank::Ace),
            standard(Suit::Spades, Rank::Ace),
        ];

        let Some(pattern) = best_pattern(&cards, None, &Amends::empty()) else {
            panic!("best pattern should exist");
        };

        assert_eq!(pattern.kind(), &PatternKind::Triple { rank: Rank::Ace });
    }

    #[test]
    fn best_pattern_with_many_wildcards_stays_bounded() {
        let cards: Vec<_> = (0..8)
            .map(|index| wildcard(400 + index, STRAIGHT_RANKS_LOW_TO_HIGH[index]))
            .collect();

        let Some(pattern) = best_pattern(&cards, None, &Amends::empty()) else {
            panic!("best pattern should exist");
        };

        assert_eq!(pattern.cards().len(), 8);
        assert!(!matches!(
            pattern.kind(),
            PatternKind::Bomb { .. } | PatternKind::JokerBomb
        ));
    }

    fn standard(suit: Suit, rank: Rank) -> Card {
        Card::new_standard(suit, rank).expect("standard card")
    }

    fn wildcard(id: usize, rank: Rank) -> Card {
        Card::new_with_id(crate::CardId::new(id as u64), Suit::Wildcard, rank)
    }
}
