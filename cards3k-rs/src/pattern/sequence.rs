use crate::{Card, Pattern, PatternKind, PatternStrength, Rank};

use super::util::{
    CardsByRank, RankCounts, STRAIGHT_RANKS_LOW_TO_HIGH, cards_for_rank_sequence,
    consecutive_ranks_ending_at, is_consecutive_run, push_unique_pattern, rank_has_natural_cards,
    wildcard_sets_by_max_rank,
};

pub(super) fn recognize_straight(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    let card_count = cards.len();
    if card_count < 5 || rank_counts.len() != card_count {
        return None;
    }

    let ranks: Vec<_> = rank_counts.values().map(|&(rank, _)| rank).collect();
    if !is_consecutive_run(&ranks) {
        return None;
    }

    Some(Pattern::from_parts(
        PatternKind::Straight { ranks },
        cards.to_vec(),
    ))
}

pub(super) fn recognize_gapped_straight(
    rank_counts: &RankCounts,
    cards: &[Card],
) -> Option<Pattern> {
    let card_count = cards.len();
    if card_count < 5 || rank_counts.len() != card_count {
        return None;
    }

    let ranks: Vec<_> = rank_counts.values().map(|&(rank, _)| rank).collect();
    if !ranks.iter().all(|rank| rank.straight_index().is_some())
        || missing_straight_rank_count(&ranks) != Some(1)
    {
        return None;
    }

    Some(Pattern::from_parts(
        PatternKind::Straight { ranks },
        cards.to_vec(),
    ))
}

pub(super) fn recognize_pair_sequence(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    let card_count = cards.len();
    if card_count < 6 || !card_count.is_multiple_of(2) || rank_counts.len() != card_count / 2 {
        return None;
    }

    if !rank_counts.values().all(|&(_, count)| count == 2) {
        return None;
    }

    let ranks: Vec<_> = rank_counts.values().map(|&(rank, _)| rank).collect();
    if !is_consecutive_run(&ranks) {
        return None;
    }

    Some(Pattern::from_parts(
        PatternKind::PairSequence { ranks },
        cards.to_vec(),
    ))
}

pub(super) fn gapped_straights() -> &'static [Vec<Rank>] {
    static RUNS: std::sync::LazyLock<Vec<Vec<Rank>>> = std::sync::LazyLock::new(|| {
        let mut runs = Vec::new();
        for len in 6..=STRAIGHT_RANKS_LOW_TO_HIGH.len() {
            for span in STRAIGHT_RANKS_LOW_TO_HIGH.windows(len) {
                for gap in 1..len - 1 {
                    let mut ranks = span.to_vec();
                    ranks.remove(gap);
                    runs.push(ranks);
                }
            }
        }
        runs
    });
    &RUNS
}

fn missing_straight_rank_count(ranks: &[Rank]) -> Option<u8> {
    let mut missing = 0;

    for pair in ranks.windows(2) {
        let lower = pair[0].sort_index();
        let upper = pair[1].sort_index();
        if upper <= lower {
            return None;
        }

        let gap = upper - lower - 1;
        if gap > 1 {
            return None;
        }
        missing += gap;
    }

    Some(missing)
}

pub(super) fn push_wildcard_straights(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    gaps: bool,
    patterns: &mut Vec<Pattern>,
) {
    push_pure_wildcard_straights(wildcards, patterns);
    let mut push_mixed = |ranks: &[Rank]| {
        let missing = ranks
            .iter()
            .filter(|rank| !rank_has_natural_cards(cards_by_rank, **rank))
            .count();
        if missing == ranks.len() || missing > wildcards.len() {
            return;
        }
        if missing > 0
            && let Some(cards) = cards_for_rank_sequence(cards_by_rank, wildcards, ranks, 1)
        {
            patterns.push(Pattern::from_parts(
                PatternKind::Straight {
                    ranks: ranks.to_vec(),
                },
                cards,
            ));
        }
    };
    for len in 5..=STRAIGHT_RANKS_LOW_TO_HIGH.len() {
        for ranks in STRAIGHT_RANKS_LOW_TO_HIGH.windows(len) {
            push_mixed(ranks);
        }
    }
    if gaps {
        for ranks in gapped_straights() {
            push_mixed(ranks);
        }
        for len in 5..=wildcards.len().min(11) {
            for (high, cards) in wildcard_sets_by_max_rank(wildcards, len) {
                for ranks in gapped_straights()
                    .iter()
                    .filter(|r| r.len() == len && r.last() == Some(&high))
                {
                    push_unique_pattern(
                        Pattern::from_parts(
                            PatternKind::Straight {
                                ranks: ranks.clone(),
                            },
                            cards.clone(),
                        ),
                        patterns,
                    );
                }
            }
        }
    }
}

pub(super) fn push_wildcard_pair_sequences(
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    push_pure_wildcard_pair_sequences(wildcards, patterns);

    for start in 0..STRAIGHT_RANKS_LOW_TO_HIGH.len() {
        for end in start + 3..=STRAIGHT_RANKS_LOW_TO_HIGH.len() {
            let ranks = &STRAIGHT_RANKS_LOW_TO_HIGH[start..end];
            if !ranks
                .iter()
                .any(|rank| rank_has_natural_cards(cards_by_rank, *rank))
            {
                continue;
            }
            let Some(cards) = cards_for_rank_sequence(cards_by_rank, wildcards, ranks, 2) else {
                continue;
            };

            push_unique_pattern(
                Pattern::from_parts(
                    PatternKind::PairSequence {
                        ranks: ranks.to_vec(),
                    },
                    cards,
                ),
                patterns,
            );
        }
    }
}

fn push_pure_wildcard_straights(wildcards: &[Card], patterns: &mut Vec<Pattern>) {
    for length in 5..=STRAIGHT_RANKS_LOW_TO_HIGH.len().min(wildcards.len()) {
        for (rank, cards) in wildcard_sets_by_max_rank(wildcards, length) {
            let Some(ranks) = consecutive_ranks_ending_at(rank, length) else {
                continue;
            };

            push_unique_pattern(
                Pattern::from_parts_with_strength(
                    PatternKind::Straight { ranks },
                    cards,
                    PatternStrength::Rank(rank),
                ),
                patterns,
            );
        }
    }
}

fn push_pure_wildcard_pair_sequences(wildcards: &[Card], patterns: &mut Vec<Pattern>) {
    for pair_count in 3..=STRAIGHT_RANKS_LOW_TO_HIGH.len().min(wildcards.len() / 2) {
        for (rank, cards) in wildcard_sets_by_max_rank(wildcards, pair_count * 2) {
            let Some(ranks) = consecutive_ranks_ending_at(rank, pair_count) else {
                continue;
            };

            push_unique_pattern(
                Pattern::from_parts_with_strength(
                    PatternKind::PairSequence { ranks },
                    cards,
                    PatternStrength::Rank(rank),
                ),
                patterns,
            );
        }
    }
}
