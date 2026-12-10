use crate::{Card, Pattern, PatternKind, PatternStrength};

use super::util::{
    CardsByRank, RankCounts, WILDCARD_TARGET_RANKS_HIGH_TO_LOW, cards_for_rank_with_usage,
    choose_pair_kicker, choose_single_kicker, push_unique_pattern, push_wildcard_repeated_patterns,
    rank_has_natural_cards, remaining_wildcards_after, sole_rank_with_count,
    wildcard_sets_by_max_rank,
};

pub(super) fn recognize_triple(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    sole_rank_with_count(rank_counts, 3)
        .map(|rank| Pattern::from_parts(PatternKind::Triple { rank }, cards.to_vec()))
}

pub(super) fn recognize_three_with_one(
    rank_counts: &RankCounts,
    cards: &[Card],
) -> Option<Pattern> {
    if rank_counts.len() != 2 {
        return None;
    }

    let triple_rank = rank_counts
        .values()
        .find_map(|&(rank, count)| (count == 3).then_some(rank))?;
    let single_rank = rank_counts
        .values()
        .find_map(|&(rank, count)| (count == 1).then_some(rank))?;

    Some(Pattern::from_parts(
        PatternKind::ThreeWithOne {
            triple_rank,
            single_rank,
        },
        cards.to_vec(),
    ))
}

pub(super) fn recognize_three_with_pair(
    rank_counts: &RankCounts,
    cards: &[Card],
) -> Option<Pattern> {
    if rank_counts.len() != 2 {
        return None;
    }

    let triple_rank = rank_counts
        .values()
        .find_map(|&(rank, count)| (count == 3).then_some(rank))?;
    let pair_rank = rank_counts
        .values()
        .find_map(|&(rank, count)| (count == 2).then_some(rank))?;

    Some(Pattern::from_parts(
        PatternKind::ThreeWithPair {
            triple_rank,
            pair_rank,
        },
        cards.to_vec(),
    ))
}

pub(super) fn push_wildcard_triples(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    push_wildcard_repeated_patterns(
        cards_by_rank,
        wildcards,
        3,
        |rank, cards| {
            Pattern::from_parts_with_strength(
                PatternKind::Triple { rank },
                cards,
                PatternStrength::Rank(rank),
            )
        },
        patterns,
    );
}

pub(super) fn push_wildcard_three_with_one(
    natural_cards: &[Card],
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    for triple_rank in WILDCARD_TARGET_RANKS_HIGH_TO_LOW {
        if !rank_has_natural_cards(cards_by_rank, triple_rank) {
            continue;
        }
        let Some((mut cards, used_wildcards)) =
            cards_for_rank_with_usage(cards_by_rank, wildcards, triple_rank, 3)
        else {
            continue;
        };
        let Some((kicker, single_rank)) = choose_single_kicker(
            natural_cards,
            &wildcards[used_wildcards..],
            &[triple_rank],
            &[],
        ) else {
            continue;
        };
        if used_wildcards == 0 && kicker.is_wildcard() {
            continue;
        }

        cards.push(kicker);
        push_unique_pattern(
            Pattern::from_parts(
                PatternKind::ThreeWithOne {
                    triple_rank,
                    single_rank,
                },
                cards,
            ),
            patterns,
        );
    }
}

pub(super) fn push_wildcard_three_with_pair(
    natural_cards: &[Card],
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    for triple_rank in WILDCARD_TARGET_RANKS_HIGH_TO_LOW {
        if !rank_has_natural_cards(cards_by_rank, triple_rank) {
            continue;
        }
        let Some((mut cards, used_wildcards)) =
            cards_for_rank_with_usage(cards_by_rank, wildcards, triple_rank, 3)
        else {
            continue;
        };
        let Some((pair_cards, pair_rank, _)) = choose_pair_kicker(
            natural_cards,
            &wildcards[used_wildcards..],
            &[triple_rank],
            &[],
        ) else {
            continue;
        };

        cards.extend(pair_cards);
        push_unique_pattern(
            Pattern::from_parts(
                PatternKind::ThreeWithPair {
                    triple_rank,
                    pair_rank,
                },
                cards,
            ),
            patterns,
        );
    }

    for (triple_rank, triple_cards) in wildcard_sets_by_max_rank(wildcards, 3) {
        let remaining_wildcards = remaining_wildcards_after(wildcards, &triple_cards);
        let Some((pair_cards, pair_rank, _)) =
            choose_pair_kicker(natural_cards, &remaining_wildcards, &[triple_rank], &[])
        else {
            continue;
        };

        let mut cards = triple_cards;
        cards.extend(pair_cards);
        push_unique_pattern(
            Pattern::from_parts_with_strength(
                PatternKind::ThreeWithPair {
                    triple_rank,
                    pair_rank,
                },
                cards,
                PatternStrength::Rank(triple_rank),
            ),
            patterns,
        );
    }
}
