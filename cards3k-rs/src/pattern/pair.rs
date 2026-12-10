use crate::{Card, Pattern, PatternKind, PatternStrength, Rank};

use super::util::{CardsByRank, RankCounts, push_wildcard_repeated_patterns, sole_rank_with_count};

pub(super) fn recognize(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    sole_rank_with_count(rank_counts, 2)
        .map(|rank| Pattern::from_parts(PatternKind::Pair { rank }, cards.to_vec()))
}

pub(super) fn push_wildcards(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    push_wildcard_repeated_patterns(
        cards_by_rank,
        wildcards,
        2,
        |rank, cards| {
            let rank = strongest_pair_rank(rank, &cards);
            Pattern::from_parts_with_strength(
                PatternKind::Pair { rank },
                cards,
                PatternStrength::Rank(rank),
            )
        },
        patterns,
    );
}

fn strongest_pair_rank(default_rank: Rank, cards: &[Card]) -> Rank {
    cards
        .iter()
        .map(|card| card.rank())
        .max_by_key(|rank| rank.sort_index())
        .unwrap_or(default_rank)
}
