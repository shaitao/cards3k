use crate::{Card, Pattern, PatternKind, PatternStrength, Rank};
use std::collections::BTreeMap;

pub(super) type CardsByRank = BTreeMap<u8, (Rank, Vec<Card>)>;
pub(super) type RankCounts = BTreeMap<u8, (Rank, usize)>;

pub(crate) const STRAIGHT_RANKS_LOW_TO_HIGH: [Rank; 12] = [
    Rank::Three,
    Rank::Four,
    Rank::Five,
    Rank::Six,
    Rank::Seven,
    Rank::Eight,
    Rank::Nine,
    Rank::Ten,
    Rank::Jack,
    Rank::Queen,
    Rank::King,
    Rank::Ace,
];

pub(super) const WILDCARD_TARGET_RANKS_HIGH_TO_LOW: [Rank; 13] = [
    Rank::Two,
    Rank::Ace,
    Rank::King,
    Rank::Queen,
    Rank::Jack,
    Rank::Ten,
    Rank::Nine,
    Rank::Eight,
    Rank::Seven,
    Rank::Six,
    Rank::Five,
    Rank::Four,
    Rank::Three,
];

pub(super) fn count_ranks(cards: &[Card]) -> RankCounts {
    let mut rank_counts = BTreeMap::new();

    for card in cards {
        rank_counts
            .entry(card.rank().sort_index())
            .and_modify(|(_, count)| *count += 1)
            .or_insert((card.rank(), 1));
    }

    rank_counts
}

pub(super) fn sole_rank_with_count(
    rank_counts: &RankCounts,
    expected_count: usize,
) -> Option<Rank> {
    if rank_counts.len() != 1 {
        return None;
    }

    rank_counts
        .values()
        .find_map(|&(rank, count)| (count == expected_count).then_some(rank))
}

pub(super) fn is_consecutive_run(ranks: &[Rank]) -> bool {
    ranks.iter().all(|rank| rank.straight_index().is_some())
        && ranks
            .windows(2)
            .all(|pair| pair[1].sort_index() == pair[0].sort_index() + 1)
}

pub(super) fn sorted_cards(cards: &[Card]) -> Vec<Card> {
    let mut cards = cards.to_vec();
    cards.sort_by_key(|card| (card.rank().sort_index(), card.suit()));
    cards
}

pub(super) fn cards_by_rank(cards: &[Card]) -> CardsByRank {
    let mut cards_by_rank = BTreeMap::new();

    for card in cards {
        cards_by_rank
            .entry(card.rank().sort_index())
            .and_modify(|(_, cards): &mut (Rank, Vec<Card>)| cards.push(*card))
            .or_insert((card.rank(), vec![*card]));
    }

    cards_by_rank
}

pub(super) fn can_enter_straight(rank: Rank) -> bool {
    rank.straight_index().is_some()
}

pub(super) fn rank_has_natural_cards(cards_by_rank: &CardsByRank, rank: Rank) -> bool {
    cards_by_rank.contains_key(&rank.sort_index())
}

pub(super) fn push_wildcard_repeated_patterns(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    count: usize,
    make_pattern: impl Fn(Rank, Vec<Card>) -> Pattern + Copy,
    patterns: &mut Vec<Pattern>,
) {
    for (rank, cards) in wildcard_sets_by_max_rank(wildcards, count) {
        push_unique_pattern(make_pattern(rank, cards), patterns);
    }

    for rank in WILDCARD_TARGET_RANKS_HIGH_TO_LOW {
        if !rank_has_natural_cards(cards_by_rank, rank) {
            continue;
        }
        let Some(cards) = cards_for_rank(cards_by_rank, wildcards, rank, count) else {
            continue;
        };

        push_unique_pattern(make_pattern(rank, cards), patterns);
    }
}

pub(super) fn wildcard_sets_by_max_rank(
    wildcards: &[Card],
    count: usize,
) -> Vec<(Rank, Vec<Card>)> {
    if count == 0 || wildcards.len() < count {
        return Vec::new();
    }

    let mut result = Vec::new();
    for (index, wildcard) in wildcards.iter().enumerate() {
        let rank = wildcard.rank();
        if result
            .iter()
            .any(|(existing_rank, _)| *existing_rank == rank)
        {
            continue;
        }

        let lower_count = wildcards[..index]
            .iter()
            .filter(|card| card.rank().sort_index() <= rank.sort_index())
            .count();
        if lower_count + 1 < count {
            continue;
        }

        let mut cards = wildcards[..index]
            .iter()
            .copied()
            .filter(|card| card.rank().sort_index() <= rank.sort_index())
            .take(count - 1)
            .collect::<Vec<_>>();
        cards.push(*wildcard);
        result.push((rank, cards));
    }

    result
}

pub(super) fn consecutive_ranks_ending_at(high_rank: Rank, len: usize) -> Option<Vec<Rank>> {
    if len == 0 || !can_enter_straight(high_rank) {
        return None;
    }

    let end = STRAIGHT_RANKS_LOW_TO_HIGH
        .iter()
        .position(|rank| *rank == high_rank)?;
    let start = end.checked_add(1)?.checked_sub(len)?;
    Some(STRAIGHT_RANKS_LOW_TO_HIGH[start..=end].to_vec())
}

pub(super) fn remaining_wildcards_after(wildcards: &[Card], used_cards: &[Card]) -> Vec<Card> {
    wildcards
        .iter()
        .copied()
        .filter(|wildcard| !used_cards.iter().any(|card| card.id() == wildcard.id()))
        .collect()
}

pub(super) fn cards_for_rank(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    rank: Rank,
    count: usize,
) -> Option<Vec<Card>> {
    cards_for_rank_with_usage(cards_by_rank, wildcards, rank, count).map(|(cards, _)| cards)
}

pub(super) fn cards_for_rank_with_usage(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    rank: Rank,
    count: usize,
) -> Option<(Vec<Card>, usize)> {
    let natural_cards = cards_by_rank
        .get(&rank.sort_index())
        .map(|(_, cards)| cards.as_slice())
        .unwrap_or(&[]);
    let natural_count = natural_cards.len().min(count);
    let wildcard_count = count - natural_count;
    if wildcard_count > wildcards.len() {
        return None;
    }

    let mut cards = natural_cards[..natural_count].to_vec();
    cards.extend_from_slice(&wildcards[..wildcard_count]);
    Some((cards, wildcard_count))
}

pub(super) fn cards_for_rank_sequence(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    ranks: &[Rank],
    count_per_rank: usize,
) -> Option<Vec<Card>> {
    cards_for_rank_sequence_with_usage(cards_by_rank, wildcards, ranks, count_per_rank)
        .map(|(cards, _)| cards)
}

pub(super) fn cards_for_rank_sequence_with_usage(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    ranks: &[Rank],
    count_per_rank: usize,
) -> Option<(Vec<Card>, usize)> {
    let mut cards = Vec::with_capacity(ranks.len() * count_per_rank);
    let mut used_wildcards = 0;

    for rank in ranks {
        let natural_cards = cards_by_rank
            .get(&rank.sort_index())
            .map(|(_, cards)| cards.as_slice())
            .unwrap_or(&[]);
        let natural_count = natural_cards.len().min(count_per_rank);
        let wildcard_count = count_per_rank - natural_count;
        if used_wildcards + wildcard_count > wildcards.len() {
            return None;
        }

        cards.extend_from_slice(&natural_cards[..natural_count]);
        cards.extend_from_slice(&wildcards[used_wildcards..used_wildcards + wildcard_count]);
        used_wildcards += wildcard_count;
    }

    Some((cards, used_wildcards))
}

pub(super) fn same_card_set(left: &[Card], right: &[Card]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    let mut left_ids: Vec<_> = left.iter().map(|card| card.id()).collect();
    let mut right_ids: Vec<_> = right.iter().map(|card| card.id()).collect();
    left_ids.sort();
    right_ids.sort();
    left_ids == right_ids
}

pub(super) fn push_unique_pattern(pattern: Pattern, patterns: &mut Vec<Pattern>) {
    if patterns
        .iter()
        .any(|existing| same_pattern_identity(existing, &pattern))
    {
        return;
    }

    patterns.push(pattern);
}

fn same_pattern_identity(left: &Pattern, right: &Pattern) -> bool {
    left.kind() == right.kind()
        && left.strength() == right.strength()
        && left.cards().len() == right.cards().len()
        && left
            .cards()
            .iter()
            .zip(right.cards())
            .all(|(left, right)| left.id() == right.id())
}

pub(crate) fn wildcard_pattern_key(pattern: &Pattern) -> (u8, u8) {
    (
        pattern_kind_priority(pattern.kind()),
        pattern_strength(pattern),
    )
}

fn pattern_kind_priority(kind: &PatternKind) -> u8 {
    match kind {
        PatternKind::Single { .. } => 1,
        PatternKind::Pair { .. } => 2,
        PatternKind::Triple { .. } => 3,
        PatternKind::ThreeWithOne { .. } => 4,
        PatternKind::ThreeWithPair { .. } => 5,
        PatternKind::Straight { .. } => 6,
        PatternKind::PairSequence { .. } => 7,
        PatternKind::Airplane { .. } => 8,
        PatternKind::Bomb { .. } => 9,
        PatternKind::JokerBomb => 10,
    }
}

fn pattern_strength(pattern: &Pattern) -> u8 {
    match pattern.strength() {
        PatternStrength::Rank(rank) => rank.sort_index(),
        PatternStrength::JokerBomb => Rank::BigJoker.sort_index(),
    }
}

pub(crate) fn lead_pattern_key(pattern: &Pattern) -> (usize, u8, u8) {
    (
        pattern.cards().len(),
        lead_pattern_kind_priority(pattern.kind()),
        pattern_strength(pattern),
    )
}

fn lead_pattern_kind_priority(kind: &PatternKind) -> u8 {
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

pub(crate) fn response_pattern_key(pattern: &Pattern) -> (u8, usize, u8) {
    (
        if is_bomb_pattern(pattern) { 1 } else { 0 },
        pattern.cards().len(),
        pattern_strength(pattern),
    )
}

pub(crate) fn is_bomb_pattern(pattern: &Pattern) -> bool {
    matches!(
        pattern.kind(),
        PatternKind::Bomb { .. } | PatternKind::JokerBomb
    )
}

pub(super) fn choose_single_kicker(
    natural_cards: &[Card],
    wildcards: &[Card],
    excluded_ranks: &[Rank],
    used_single_ranks: &[Rank],
) -> Option<(Card, Rank)> {
    for preferred_rank_count in [1, 2, 3, 4] {
        for card in natural_cards {
            let rank = card.rank();
            if excluded_ranks.contains(&rank) || used_single_ranks.contains(&rank) {
                continue;
            }
            if natural_cards
                .iter()
                .filter(|candidate| candidate.rank() == rank)
                .count()
                != preferred_rank_count
            {
                continue;
            }

            return Some((*card, rank));
        }
    }

    let wildcard = wildcards.first()?;
    let rank = WILDCARD_TARGET_RANKS_HIGH_TO_LOW
        .into_iter()
        .find(|rank| !excluded_ranks.contains(rank) && !used_single_ranks.contains(rank))?;

    Some((*wildcard, rank))
}

pub(super) fn choose_single_kickers(
    natural_cards: &[Card],
    wildcards: &[Card],
    excluded_ranks: &[Rank],
    count: usize,
) -> Option<(Vec<Card>, Vec<Rank>)> {
    let mut cards = Vec::with_capacity(count);
    let mut ranks = Vec::with_capacity(count);
    let mut wildcard_index = 0;

    while cards.len() < count {
        match choose_single_kicker(
            natural_cards,
            &wildcards[wildcard_index..],
            excluded_ranks,
            &ranks,
        ) {
            Some((card, rank)) if card.is_wildcard() => {
                cards.push(card);
                ranks.push(rank);
                wildcard_index += 1;
            }
            Some((card, rank)) => {
                cards.push(card);
                ranks.push(rank);
            }
            None => return None,
        }
    }

    Some((cards, ranks))
}

pub(super) fn choose_pair_kicker(
    natural_cards: &[Card],
    wildcards: &[Card],
    excluded_ranks: &[Rank],
    used_pair_ranks: &[Rank],
) -> Option<(Vec<Card>, Rank, usize)> {
    for preferred_rank_count in [2, 1, 3, 4] {
        for card in natural_cards {
            let rank = card.rank();
            if excluded_ranks.contains(&rank) || used_pair_ranks.contains(&rank) {
                continue;
            }

            let rank_cards = natural_cards
                .iter()
                .copied()
                .filter(|candidate| candidate.rank() == rank)
                .collect::<Vec<_>>();
            if rank_cards.len() != preferred_rank_count {
                continue;
            }

            if preferred_rank_count == 1 {
                if card.is_joker() || wildcards.is_empty() {
                    continue;
                }
                return Some((vec![rank_cards[0], wildcards[0]], rank, 1));
            }

            return Some((vec![rank_cards[0], rank_cards[1]], rank, 0));
        }
    }

    let pair_rank = WILDCARD_TARGET_RANKS_HIGH_TO_LOW
        .into_iter()
        .find(|rank| !excluded_ranks.contains(rank) && !used_pair_ranks.contains(rank))?;
    let pair_cards = wildcards.get(..2)?.to_vec();

    Some((pair_cards, pair_rank, 2))
}

pub(super) fn choose_pair_kickers(
    natural_cards: &[Card],
    wildcards: &[Card],
    excluded_ranks: &[Rank],
    count: usize,
) -> Option<(Vec<Card>, Vec<Rank>)> {
    let mut cards = Vec::with_capacity(count * 2);
    let mut ranks = Vec::with_capacity(count);
    let mut wildcard_index = 0;

    while ranks.len() < count {
        let (pair_cards, pair_rank, used_wildcards) = choose_pair_kicker(
            natural_cards,
            &wildcards[wildcard_index..],
            excluded_ranks,
            &ranks,
        )?;
        cards.extend(pair_cards);
        ranks.push(pair_rank);
        wildcard_index += used_wildcards;
    }

    Some((cards, ranks))
}
