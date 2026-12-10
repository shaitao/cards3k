use crate::{Card, Pattern, PatternKind, PatternStrength, Rank};

use super::util::{CardsByRank, RankCounts, push_wildcard_repeated_patterns, sole_rank_with_count};

pub(super) fn recognize_joker_bomb(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    is_joker_bomb(rank_counts).then(|| Pattern::from_parts(PatternKind::JokerBomb, cards.to_vec()))
}

pub(super) fn recognize_bomb(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    sole_rank_with_count(rank_counts, 4)
        .map(|rank| Pattern::from_parts(PatternKind::Bomb { rank }, cards.to_vec()))
}

pub(super) fn push_wildcards(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    push_wildcard_repeated_patterns(
        cards_by_rank,
        wildcards,
        4,
        |rank, cards| {
            Pattern::from_parts_with_strength(
                PatternKind::Bomb { rank },
                cards,
                PatternStrength::Rank(rank),
            )
        },
        patterns,
    );
}

fn is_joker_bomb(rank_counts: &RankCounts) -> bool {
    rank_counts.len() == 2
        && rank_counts
            .get(&Rank::SmallJoker.sort_index())
            .is_some_and(|&(_, count)| count == 1)
        && rank_counts
            .get(&Rank::BigJoker.sort_index())
            .is_some_and(|&(_, count)| count == 1)
}
