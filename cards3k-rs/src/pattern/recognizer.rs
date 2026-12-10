use crate::{Card, Pattern, PatternKind, PatternRecognition};

use super::{
    AmendType, Amends, airplane, bomb,
    natural::{NaturalHand, visit_plays},
    pair, sequence, triple,
    util::{
        cards_by_rank, count_ranks, is_bomb_pattern, lead_pattern_key, response_pattern_key,
        same_card_set, sorted_cards, wildcard_pattern_key,
    },
};

pub(crate) use super::util::STRAIGHT_RANKS_LOW_TO_HIGH;

pub(crate) fn available_patterns(cards: &[Card], amends: &Amends) -> Vec<Pattern> {
    patterns_for_hand(cards, amends, true)
}

/// 内置 AI 按点数决策，同一普通牌点数组合只需一种实体牌选择。
pub(crate) fn rank_candidates(cards: &[Card], amends: &Amends) -> Vec<Pattern> {
    patterns_for_hand(cards, amends, false)
}

fn patterns_for_hand(cards: &[Card], amends: &Amends, all_suits: bool) -> Vec<Pattern> {
    let hand = NaturalHand::new(cards);
    let gaps = amends.contains(AmendType::GappedStraight);
    let mut patterns = Vec::new();
    visit_plays(&hand.counts, gaps, |counts| {
        let first = hand
            .first_choice(&counts)
            .expect("play generated from hand");
        let PatternRecognition::Recognized(pattern) =
            recognize_without_wildcards_with_amends(&first, amends)
        else {
            unreachable!("generated natural play must be recognizable");
        };
        if all_suits {
            hand.visit_choices(&counts, |cards| {
                patterns.push(Pattern::from_parts(pattern.kind().clone(), cards.to_vec()));
            });
        } else {
            patterns.push(pattern);
        }
    });
    if cards.iter().any(|card| card.is_wildcard()) {
        if all_suits {
            let wildcards = cards
                .iter()
                .copied()
                .filter(|c| c.is_wildcard())
                .collect::<Vec<_>>();
            hand.visit_wild_selections(&wildcards, gaps, true, |selected| {
                patterns.extend(recognize_patterns(selected, amends));
            });
        } else {
            patterns.extend(
                wildcard_patterns(cards, amends, 1)
                    .into_iter()
                    .filter(|p| p.cards().iter().any(|card| card.is_wildcard())),
            );
        }
    }
    patterns
}

pub(crate) fn best_recognized_pattern(patterns: Vec<Pattern>) -> Option<Pattern> {
    patterns.into_iter().max_by_key(wildcard_pattern_key)
}

pub(crate) fn is_bomb(pattern: &Pattern) -> bool {
    is_bomb_pattern(pattern)
}

pub(crate) fn lead_pattern_sort_key(pattern: &Pattern) -> (usize, u8, u8) {
    lead_pattern_key(pattern)
}

pub(crate) fn response_pattern_sort_key(pattern: &Pattern) -> (u8, usize, u8) {
    response_pattern_key(pattern)
}

pub(crate) fn recognize_pattern(cards: &[Card], amends: &Amends) -> PatternRecognition {
    let patterns = recognize_patterns(cards, amends);
    match best_recognized_pattern(patterns) {
        Some(pattern) => PatternRecognition::Recognized(pattern),
        None => PatternRecognition::Invalid,
    }
}

pub(crate) fn recognize_patterns(cards: &[Card], amends: &Amends) -> Vec<Pattern> {
    if !cards.iter().any(|card| card.is_wildcard()) {
        return match recognize_without_wildcards_with_amends(cards, amends) {
            PatternRecognition::Recognized(pattern) => vec![pattern],
            PatternRecognition::Invalid => Vec::new(),
        };
    }

    wildcard_patterns(cards, amends, cards.len())
        .into_iter()
        .filter(|pattern| same_card_set(pattern.cards(), cards))
        .map(|pattern| pattern_with_selected_card_order(pattern, cards))
        .collect()
}

pub(super) fn recognize_as(
    cards: &[Card],
    matches_kind: impl FnOnce(&PatternKind) -> bool,
) -> Option<Pattern> {
    match recognize_without_wildcards(cards) {
        PatternRecognition::Recognized(pattern) if matches_kind(pattern.kind()) => Some(pattern),
        _ => None,
    }
}

pub(super) fn recognize_without_wildcards(cards: &[Card]) -> PatternRecognition {
    if cards.is_empty() {
        return PatternRecognition::Invalid;
    }
    if cards.iter().any(|card| card.is_wildcard()) {
        return PatternRecognition::Invalid;
    }

    let rank_counts = count_ranks(cards);
    let pattern = match cards.len() {
        1 => Some(Pattern::new_single(cards[0])),
        2 => bomb::recognize_joker_bomb(&rank_counts, cards)
            .or_else(|| pair::recognize(&rank_counts, cards)),
        3 => triple::recognize_triple(&rank_counts, cards),
        4 => bomb::recognize_bomb(&rank_counts, cards)
            .or_else(|| triple::recognize_three_with_one(&rank_counts, cards)),
        5 => sequence::recognize_straight(&rank_counts, cards)
            .or_else(|| triple::recognize_three_with_pair(&rank_counts, cards)),
        _ => sequence::recognize_straight(&rank_counts, cards)
            .or_else(|| sequence::recognize_pair_sequence(&rank_counts, cards))
            .or_else(|| airplane::recognize(&rank_counts, cards)),
    };

    match pattern {
        Some(pattern) => PatternRecognition::Recognized(pattern),
        None => PatternRecognition::Invalid,
    }
}

fn recognize_without_wildcards_with_amends(cards: &[Card], amends: &Amends) -> PatternRecognition {
    match recognize_without_wildcards(cards) {
        PatternRecognition::Recognized(pattern) => PatternRecognition::Recognized(pattern),
        PatternRecognition::Invalid if amends.contains(AmendType::GappedStraight) => {
            let rank_counts = count_ranks(cards);
            match sequence::recognize_gapped_straight(&rank_counts, cards) {
                Some(pattern) => PatternRecognition::Recognized(pattern),
                None => PatternRecognition::Invalid,
            }
        }
        PatternRecognition::Invalid => PatternRecognition::Invalid,
    }
}

fn wildcard_patterns(cards: &[Card], amends: &Amends, min_len: usize) -> Vec<Pattern> {
    let hand_len = cards.len();
    let lengths = min_len..=hand_len;
    let cards = sorted_cards(cards);
    let (wildcards, natural_cards): (Vec<_>, Vec<_>) =
        cards.into_iter().partition(|card| card.is_wildcard());
    let cards_by_rank = cards_by_rank(&natural_cards);
    let mut patterns = Vec::new();

    if lengths.contains(&1) {
        patterns.extend(wildcards.iter().copied().map(Pattern::new_single));
    }
    if lengths.contains(&2) {
        pair::push_wildcards(&cards_by_rank, &wildcards, &mut patterns);
    }
    if lengths.contains(&3) {
        triple::push_wildcard_triples(&cards_by_rank, &wildcards, &mut patterns);
    }
    if lengths.contains(&4) {
        bomb::push_wildcards(&cards_by_rank, &wildcards, &mut patterns);
        triple::push_wildcard_three_with_one(
            &natural_cards,
            &cards_by_rank,
            &wildcards,
            &mut patterns,
        );
    }
    if lengths.contains(&5) {
        triple::push_wildcard_three_with_pair(
            &natural_cards,
            &cards_by_rank,
            &wildcards,
            &mut patterns,
        );
    }
    if hand_len >= 6 {
        airplane::push_wildcards(&natural_cards, &cards_by_rank, &wildcards, &mut patterns);
        sequence::push_wildcard_pair_sequences(&cards_by_rank, &wildcards, &mut patterns);
    }
    if hand_len >= 5 && min_len <= STRAIGHT_RANKS_LOW_TO_HIGH.len() {
        sequence::push_wildcard_straights(
            &cards_by_rank,
            &wildcards,
            amends.contains(AmendType::GappedStraight),
            &mut patterns,
        );
    }
    patterns
}

pub(super) fn pattern_with_selected_card_order(
    pattern: Pattern,
    selected_cards: &[Card],
) -> Pattern {
    if matches!(pattern.kind(), PatternKind::Straight { .. }) {
        return pattern;
    }

    Pattern::from_parts_with_strength(
        pattern.kind().clone(),
        selected_cards.to_vec(),
        pattern.strength(),
    )
}
