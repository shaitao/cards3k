use crate::ruler::can_beat_with_amends;
use crate::{
    Action, Amends, AvatarId, AvatarVisibleState, Card, Pattern, PatternKind, PatternStrength,
    Rank, best_pattern,
};

/// 只根据可见信息行动的简单 AI。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SimpleAi;

impl SimpleAi {
    /// 选择一个动作：能出牌时选择最小可用牌型，否则选择不要。
    pub fn choose_action(view: AvatarVisibleState<'_>) -> Action {
        match choose_pattern(&view) {
            Some(pattern) => Action::PlayCards {
                avatar_id: view.avatar_id(),
                skill: None,
                cards: pattern.cards().to_vec(),
            },
            None => Action::Pass {
                avatar_id: view.avatar_id(),
            },
        }
    }
}

/// 更重视保留牌型结构和控制牌的困难 AI。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HardAi;

impl HardAi {
    /// 选择一个动作：主动出牌时避免过早打出高控制牌，跟牌时选择最低必要代价。
    pub fn choose_action(view: AvatarVisibleState<'_>) -> Action {
        action_from_pattern(view.avatar_id(), choose_hard_pattern(&view))
    }
}

fn choose_pattern(view: &AvatarVisibleState<'_>) -> Option<Pattern> {
    best_pattern(view.hand().cards(), view.opponent_pattern(), view.amends())
}

fn choose_hard_pattern(view: &AvatarVisibleState<'_>) -> Option<Pattern> {
    let cards = view.hand().cards();
    let patterns = crate::pattern::recognizer::rank_candidates(cards, view.amends());

    match view.opponent_pattern() {
        Some(opponent) => choose_hard_response_pattern(cards, patterns, opponent, view.amends()),
        None => choose_hard_lead_pattern(cards, patterns),
    }
}

fn choose_hard_lead_pattern(cards: &[Card], patterns: Vec<Pattern>) -> Option<Pattern> {
    if patterns.is_empty() {
        return None;
    }

    if let Some(pattern) = patterns
        .iter()
        .find(|pattern| pattern.cards().len() == cards.len())
        .cloned()
    {
        return Some(pattern);
    }

    let hand_counts = rank_counts(cards);
    let has_normal_pattern = patterns.iter().any(|pattern| !is_bomb_pattern(pattern));
    patterns
        .into_iter()
        .filter(|pattern| !has_normal_pattern || !is_bomb_pattern(pattern))
        .max_by_key(|pattern| hard_lead_pattern_key(&hand_counts, pattern))
}

fn choose_hard_response_pattern(
    cards: &[Card],
    patterns: Vec<Pattern>,
    opponent: &Pattern,
    amends: &Amends,
) -> Option<Pattern> {
    let candidates = patterns
        .into_iter()
        .filter(|pattern| can_beat_with_amends(pattern, opponent, amends))
        .collect::<Vec<_>>();

    if candidates.is_empty() {
        return None;
    }

    if let Some(pattern) = candidates
        .iter()
        .find(|pattern| pattern.cards().len() == cards.len())
        .cloned()
    {
        return Some(pattern);
    }

    let hand_counts = rank_counts(cards);
    candidates
        .into_iter()
        .min_by_key(|pattern| hard_response_pattern_key(&hand_counts, pattern, opponent))
}

fn action_from_pattern(avatar_id: AvatarId, pattern: Option<Pattern>) -> Action {
    match pattern {
        Some(pattern) => Action::PlayCards {
            avatar_id,
            skill: None,
            cards: pattern.cards().to_vec(),
        },
        None => Action::Pass { avatar_id },
    }
}

fn hard_lead_pattern_key(
    hand_counts: &[u8; RANK_COUNT],
    pattern: &Pattern,
) -> (bool, usize, u8, i16, u8) {
    let cost = split_cost(hand_counts, pattern);
    let intact_kickers = match pattern.kind() {
        PatternKind::ThreeWithOne { single_rank, .. } => {
            hand_counts[single_rank.sort_index() as usize] <= 1
        }
        PatternKind::ThreeWithPair { pair_rank, .. } => {
            hand_counts[pair_rank.sort_index() as usize] <= 2
        }
        PatternKind::Airplane {
            single_ranks,
            pair_ranks,
            ..
        } => {
            single_ranks
                .iter()
                .all(|rank| hand_counts[rank.sort_index() as usize] <= 1)
                && pair_ranks
                    .iter()
                    .all(|rank| hand_counts[rank.sort_index() as usize] <= 2)
        }
        _ => true,
    };
    (
        intact_kickers,
        pattern.cards().len(),
        hard_lead_kind_priority(pattern.kind()),
        -cost,
        Rank::BigJoker.sort_index() - pattern_strength(pattern),
    )
}

fn hard_response_pattern_key(
    hand_counts: &[u8; RANK_COUNT],
    pattern: &Pattern,
    opponent: &Pattern,
) -> (u8, i16, u8) {
    (
        response_bomb_penalty(pattern, opponent),
        split_cost(hand_counts, pattern),
        pattern_strength(pattern),
    )
}

fn hard_lead_kind_priority(kind: &PatternKind) -> u8 {
    match kind {
        PatternKind::Airplane { .. } => 8,
        PatternKind::PairSequence { .. } => 7,
        PatternKind::Straight { .. } => 6,
        PatternKind::ThreeWithPair { .. } => 5,
        PatternKind::ThreeWithOne { .. } => 4,
        PatternKind::Triple { .. } => 3,
        PatternKind::Pair { .. } => 2,
        PatternKind::Single { .. } => 1,
        PatternKind::Bomb { .. } => 1,
        PatternKind::JokerBomb => 0,
    }
}

fn response_bomb_penalty(pattern: &Pattern, opponent: &Pattern) -> u8 {
    if is_bomb_pattern(pattern) && !is_bomb_pattern(opponent) {
        1
    } else {
        0
    }
}

fn split_cost(hand_counts: &[u8; RANK_COUNT], pattern: &Pattern) -> i16 {
    let pattern_counts = rank_counts(pattern.cards());
    let mut cost = 0;

    for rank_index in 0..hand_counts.len() {
        let hand_count = hand_counts[rank_index];
        let used_count = pattern_counts[rank_index];
        if used_count == 0 || used_count == hand_count {
            continue;
        }

        cost += match hand_count {
            4..=u8::MAX => i16::from(used_count) * 12,
            3 => i16::from(used_count) * 8,
            2 => i16::from(used_count) * 4,
            _ => 0,
        };
    }

    cost
}

fn rank_counts(cards: &[Card]) -> [u8; RANK_COUNT] {
    let mut counts = [0; RANK_COUNT];
    for card in cards {
        counts[card.rank().sort_index() as usize] += 1;
    }
    counts
}

fn pattern_strength(pattern: &Pattern) -> u8 {
    match pattern.strength() {
        PatternStrength::Rank(rank) => rank.sort_index(),
        PatternStrength::JokerBomb => Rank::BigJoker.sort_index(),
    }
}

fn is_bomb_pattern(pattern: &Pattern) -> bool {
    matches!(
        pattern.kind(),
        PatternKind::Bomb { .. } | PatternKind::JokerBomb
    )
}

const RANK_COUNT: usize = 15;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Amends, AvatarId, Card, Hand, PatternKind, Rank, Suit};

    #[test]
    fn simple_ai_uses_best_pattern_when_leading() {
        let avatar_id = AvatarId::new(1);
        let three = standard(Suit::Spades, Rank::Three);
        let seven = standard(Suit::Clubs, Rank::Seven);
        let ace = standard(Suit::Hearts, Rank::Ace);
        let hand = Hand::from_cards(vec![ace, seven, three]);

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, None)),
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards: Pattern::new_single(ace).cards().to_vec(),
            }
        );
    }

    #[test]
    fn simple_ai_plays_pair_before_single_when_leading() {
        let avatar_id = AvatarId::new(1);
        let three = standard(Suit::Spades, Rank::Three);
        let four_club = standard(Suit::Clubs, Rank::Four);
        let four_heart = standard(Suit::Hearts, Rank::Four);
        let hand = Hand::from_cards(vec![three, four_heart, four_club]);
        let pair = Pattern::new_pair([four_club, four_heart]).expect("pair");

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, None)),
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards: pair.cards().to_vec(),
            }
        );
    }

    #[test]
    fn simple_ai_plays_straight_when_leading() {
        let avatar_id = AvatarId::new(1);
        let cards = vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Hearts, Rank::Ace),
        ];
        let hand = Hand::from_cards(cards.clone());
        let straight = Pattern::new_straight(cards[..5].to_vec()).expect("straight");

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, None)),
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards: straight.cards().to_vec(),
            }
        );
    }

    #[test]
    fn simple_ai_uses_wildcard_as_high_single_when_leading() {
        let avatar_id = AvatarId::new(1);
        let wildcard = Card::new_wildcard(Rank::Two).expect("wildcard");
        let hand = Hand::from_cards(vec![wildcard]);

        let Some(pattern) = choose_pattern(&visible_state(avatar_id, &hand, None)) else {
            panic!("wildcard should be playable");
        };

        assert_eq!(pattern.kind(), &PatternKind::Single { rank: Rank::Two });
        assert_eq!(pattern.cards(), &[wildcard]);
    }

    #[test]
    fn simple_ai_plays_smallest_pair_that_beats_opponent_pair() {
        let avatar_id = AvatarId::new(1);
        let seven_pair = [
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Hearts, Rank::Seven),
        ];
        let eight_pair = [
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Hearts, Rank::Eight),
        ];
        let king_pair = [
            standard(Suit::Clubs, Rank::King),
            standard(Suit::Hearts, Rank::King),
        ];
        let opponent_pattern = Pattern::new_pair(seven_pair).expect("opponent pair");
        let hand = Hand::from_cards(vec![
            king_pair[0],
            eight_pair[1],
            eight_pair[0],
            king_pair[1],
        ]);
        let expected = Pattern::new_pair(eight_pair).expect("pair");

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, Some(&opponent_pattern))),
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards: expected.cards().to_vec(),
            }
        );
    }

    #[test]
    fn simple_ai_uses_bomb_when_no_normal_pattern_can_beat() {
        let avatar_id = AvatarId::new(1);
        let opponent_pattern = Pattern::new_single(standard(Suit::Clubs, Rank::Ace));
        let bomb_cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Spades, Rank::Three),
        ];
        let hand = Hand::from_cards(bomb_cards.to_vec());
        let expected = Pattern::new_bomb(bomb_cards).expect("bomb");

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, Some(&opponent_pattern))),
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards: expected.cards().to_vec(),
            }
        );
    }

    #[test]
    fn simple_ai_uses_joker_bomb_to_beat_bomb() {
        let avatar_id = AvatarId::new(1);
        let opponent_bomb = Pattern::new_bomb([
            standard(Suit::Clubs, Rank::Two),
            standard(Suit::Diamonds, Rank::Two),
            standard(Suit::Hearts, Rank::Two),
            standard(Suit::Spades, Rank::Two),
        ])
        .expect("opponent bomb");
        let small_joker = Card::new_small_joker();
        let big_joker = Card::new_big_joker();
        let hand = Hand::from_cards(vec![small_joker, big_joker]);
        let expected = Pattern::new_joker_bomb([small_joker, big_joker]).expect("joker bomb");

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, Some(&opponent_bomb))),
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards: expected.cards().to_vec(),
            }
        );
    }

    #[test]
    fn simple_ai_passes_when_no_candidate_can_beat() {
        let avatar_id = AvatarId::new(1);
        let opponent_pattern = Pattern::new_single(standard(Suit::Clubs, Rank::Ace));
        let hand = Hand::from_cards(vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Hearts, Rank::Four),
        ]);

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, Some(&opponent_pattern))),
            Action::Pass { avatar_id }
        );
    }

    #[test]
    fn simple_ai_passes_without_cards() {
        let avatar_id = AvatarId::new(1);
        let hand = Hand::new();

        assert_eq!(
            SimpleAi::choose_action(visible_state(avatar_id, &hand, None)),
            Action::Pass { avatar_id }
        );
    }

    #[test]
    fn hard_ai_leads_with_low_three_with_one_to_preserve_control_triples() {
        let avatar_id = AvatarId::new(1);
        let three_cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Spades, Rank::Three),
        ];
        let ten_cards = [
            standard(Suit::Clubs, Rank::Ten),
            standard(Suit::Hearts, Rank::Ten),
            standard(Suit::Spades, Rank::Ten),
        ];
        let ace_cards = [
            standard(Suit::Clubs, Rank::Ace),
            standard(Suit::Hearts, Rank::Ace),
            standard(Suit::Spades, Rank::Ace),
        ];
        let four = standard(Suit::Clubs, Rank::Four);
        let hand = Hand::from_cards(
            three_cards
                .into_iter()
                .chain(ten_cards)
                .chain(ace_cards)
                .chain([four])
                .collect(),
        );
        let pattern = hard_ai_pattern(avatar_id, &hand, None);

        assert!(matches!(
            pattern.kind(),
            PatternKind::ThreeWithOne {
                triple_rank: Rank::Three,
                single_rank: Rank::Four,
            }
        ));
    }

    #[test]
    fn hard_ai_preserves_aces_in_scripted_opening() {
        let avatar_id = AvatarId::new(2);
        let mut cards = scripted_opening_cards();
        let hand = Hand::from_cards(cards.clone());
        let first_pattern = hard_ai_pattern(avatar_id, &hand, None);

        assert!(matches!(
            first_pattern.kind(),
            PatternKind::Airplane {
                triple_ranks,
                single_ranks,
                pair_ranks,
            } if triple_ranks == &vec![Rank::Five, Rank::Six]
                && single_ranks.is_empty()
                && pair_ranks.len() == 2
                && !pair_ranks.contains(&Rank::Ace)
        ));
        assert!(
            !first_pattern
                .cards()
                .iter()
                .any(|card| card.rank() == Rank::Ace)
        );

        remove_cards(&mut cards, first_pattern.cards());
        let hand = Hand::from_cards(cards);
        let second_pattern = hard_ai_pattern(avatar_id, &hand, None);

        match second_pattern.kind() {
            PatternKind::ThreeWithOne {
                triple_rank: Rank::Three,
                ..
            } => {}
            PatternKind::ThreeWithPair {
                triple_rank: Rank::Three,
                pair_rank,
            } => assert_ne!(*pair_rank, Rank::Ace),
            other => panic!("unexpected second pattern: {other:?}"),
        }
        assert!(
            !second_pattern
                .cards()
                .iter()
                .any(|card| card.rank() == Rank::Ace)
        );
    }

    fn standard(suit: Suit, rank: Rank) -> Card {
        Card::new_standard(suit, rank).expect("standard card")
    }

    fn visible_state<'a>(
        avatar_id: AvatarId,
        hand: &'a Hand,
        opponent_pattern: Option<&'a Pattern>,
    ) -> AvatarVisibleState<'a> {
        AvatarVisibleState::new(avatar_id, hand, opponent_pattern, Amends::empty())
    }

    fn hard_ai_pattern(
        avatar_id: AvatarId,
        hand: &Hand,
        opponent_pattern: Option<&Pattern>,
    ) -> Pattern {
        match HardAi::choose_action(visible_state(avatar_id, hand, opponent_pattern)) {
            Action::PlayCards { cards, .. } => {
                match crate::recognize_pattern(None, &cards, &Amends::empty()) {
                    crate::PatternRecognition::Recognized(pattern) => pattern,
                    crate::PatternRecognition::Invalid => panic!("hard ai chose invalid cards"),
                }
            }
            Action::Pass { .. } => panic!("hard ai should play cards"),
            Action::Continue | Action::UseSkill { .. } | Action::Timeout { .. } => {
                panic!("unexpected hard ai action")
            }
        }
    }

    fn remove_cards(cards: &mut Vec<Card>, played: &[Card]) {
        for card in played {
            let index = cards
                .iter()
                .position(|candidate| candidate == card)
                .expect("played card should be in hand");
            cards.remove(index);
        }
    }

    fn scripted_opening_cards() -> Vec<Card> {
        vec![
            Card::new_small_joker(),
            standard(Suit::Spades, Rank::Two),
            standard(Suit::Hearts, Rank::Two),
            standard(Suit::Spades, Rank::Ace),
            standard(Suit::Hearts, Rank::Ace),
            standard(Suit::Clubs, Rank::Ace),
            standard(Suit::Spades, Rank::Queen),
            standard(Suit::Hearts, Rank::Queen),
            standard(Suit::Spades, Rank::Ten),
            standard(Suit::Hearts, Rank::Ten),
            standard(Suit::Clubs, Rank::Ten),
            standard(Suit::Spades, Rank::Nine),
            standard(Suit::Spades, Rank::Eight),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Hearts, Rank::Six),
            standard(Suit::Clubs, Rank::Six),
            standard(Suit::Spades, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Spades, Rank::Four),
            standard(Suit::Spades, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Three),
        ]
    }
}
