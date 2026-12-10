use crate::{Card, Pattern, PatternKind, PatternStrength, Rank};

use super::util::{
    CardsByRank, RankCounts, STRAIGHT_RANKS_LOW_TO_HIGH, cards_for_rank_sequence_with_usage,
    choose_pair_kickers, choose_single_kickers, consecutive_ranks_ending_at, is_consecutive_run,
    push_unique_pattern, rank_has_natural_cards, wildcard_sets_by_max_rank,
};

pub(super) fn recognize(rank_counts: &RankCounts, cards: &[Card]) -> Option<Pattern> {
    let card_count = cards.len();
    let triple_ranks: Vec<_> = rank_counts
        .values()
        .filter_map(|&(rank, count)| (count == 3).then_some(rank))
        .collect();

    if triple_ranks.len() < 2 || !is_consecutive_run(&triple_ranks) {
        return None;
    }

    let triple_count = triple_ranks.len();
    let (single_ranks, pair_ranks) =
        if card_count == triple_count * 3 && rank_counts.len() == triple_count {
            (Vec::new(), Vec::new())
        } else if card_count == triple_count * 4
            && rank_counts
                .values()
                .all(|&(_, count)| count == 1 || count == 3)
            && rank_counts
                .values()
                .filter(|&&(_, count)| count == 1)
                .count()
                == triple_count
        {
            (
                rank_counts
                    .values()
                    .filter_map(|&(rank, count)| (count == 1).then_some(rank))
                    .collect(),
                Vec::new(),
            )
        } else if card_count == triple_count * 5
            && rank_counts
                .values()
                .all(|&(_, count)| count == 2 || count == 3)
            && rank_counts
                .values()
                .filter(|&&(_, count)| count == 2)
                .count()
                == triple_count
        {
            (
                Vec::new(),
                rank_counts
                    .values()
                    .filter_map(|&(rank, count)| (count == 2).then_some(rank))
                    .collect(),
            )
        } else {
            return None;
        };

    Some(Pattern::from_parts(
        PatternKind::Airplane {
            triple_ranks,
            single_ranks,
            pair_ranks,
        },
        cards.to_vec(),
    ))
}

pub(super) fn push_wildcards(
    natural_cards: &[Card],
    cards_by_rank: &CardsByRank,
    wildcards: &[Card],
    patterns: &mut Vec<Pattern>,
) {
    push_pure_wildcards(wildcards, patterns);

    for start in 0..STRAIGHT_RANKS_LOW_TO_HIGH.len() {
        for end in start + 2..=STRAIGHT_RANKS_LOW_TO_HIGH.len() {
            let triple_ranks = &STRAIGHT_RANKS_LOW_TO_HIGH[start..end];
            if !triple_ranks
                .iter()
                .any(|rank| rank_has_natural_cards(cards_by_rank, *rank))
            {
                continue;
            }
            let Some((triple_cards, used_wildcards)) =
                cards_for_rank_sequence_with_usage(cards_by_rank, wildcards, triple_ranks, 3)
            else {
                continue;
            };

            push_unique_pattern(
                Pattern::from_parts(
                    PatternKind::Airplane {
                        triple_ranks: triple_ranks.to_vec(),
                        single_ranks: Vec::new(),
                        pair_ranks: Vec::new(),
                    },
                    triple_cards.clone(),
                ),
                patterns,
            );

            let Some((kickers, single_ranks)) = choose_single_kickers(
                natural_cards,
                &wildcards[used_wildcards..],
                triple_ranks,
                triple_ranks.len(),
            ) else {
                continue;
            };

            let mut cards = triple_cards.clone();
            cards.extend(kickers);
            push_unique_pattern(
                Pattern::from_parts(
                    PatternKind::Airplane {
                        triple_ranks: triple_ranks.to_vec(),
                        single_ranks,
                        pair_ranks: Vec::new(),
                    },
                    cards,
                ),
                patterns,
            );

            let Some((pair_kickers, pair_ranks)) = choose_pair_kickers(
                natural_cards,
                &wildcards[used_wildcards..],
                triple_ranks,
                triple_ranks.len(),
            ) else {
                continue;
            };

            let mut cards = triple_cards;
            cards.extend(pair_kickers);
            push_unique_pattern(
                Pattern::from_parts(
                    PatternKind::Airplane {
                        triple_ranks: triple_ranks.to_vec(),
                        single_ranks: Vec::new(),
                        pair_ranks,
                    },
                    cards,
                ),
                patterns,
            );
        }
    }
}

fn push_pure_wildcards(wildcards: &[Card], patterns: &mut Vec<Pattern>) {
    for triple_count in 2..=STRAIGHT_RANKS_LOW_TO_HIGH.len().min(wildcards.len() / 3) {
        for (rank, cards) in wildcard_sets_by_max_rank(wildcards, triple_count * 3) {
            let Some(triple_ranks) = consecutive_ranks_ending_at(rank, triple_count) else {
                continue;
            };

            push_unique_pattern(
                Pattern::from_parts_with_strength(
                    PatternKind::Airplane {
                        triple_ranks,
                        single_ranks: Vec::new(),
                        pair_ranks: Vec::new(),
                    },
                    cards,
                    PatternStrength::Rank(rank),
                ),
                patterns,
            );
        }

        let single_wing_card_count = triple_count * 4;
        if single_wing_card_count > wildcards.len() {
            continue;
        }

        for (rank, cards) in wildcard_sets_by_max_rank(wildcards, single_wing_card_count) {
            let Some(triple_ranks) = consecutive_ranks_ending_at(rank, triple_count) else {
                continue;
            };
            let single_ranks = single_ranks_for_wildcard_airplane(&triple_ranks, triple_count);

            push_unique_pattern(
                Pattern::from_parts_with_strength(
                    PatternKind::Airplane {
                        triple_ranks,
                        single_ranks,
                        pair_ranks: Vec::new(),
                    },
                    cards,
                    PatternStrength::Rank(rank),
                ),
                patterns,
            );
        }

        let pair_wing_card_count = triple_count * 5;
        if pair_wing_card_count > wildcards.len() {
            continue;
        }

        for (rank, cards) in wildcard_sets_by_max_rank(wildcards, pair_wing_card_count) {
            let Some(triple_ranks) = consecutive_ranks_ending_at(rank, triple_count) else {
                continue;
            };
            let pair_ranks = single_ranks_for_wildcard_airplane(&triple_ranks, triple_count);

            push_unique_pattern(
                Pattern::from_parts_with_strength(
                    PatternKind::Airplane {
                        triple_ranks,
                        single_ranks: Vec::new(),
                        pair_ranks,
                    },
                    cards,
                    PatternStrength::Rank(rank),
                ),
                patterns,
            );
        }
    }
}

fn single_ranks_for_wildcard_airplane(triple_ranks: &[Rank], count: usize) -> Vec<Rank> {
    STRAIGHT_RANKS_LOW_TO_HIGH
        .into_iter()
        .filter(|rank| !triple_ranks.contains(rank))
        .take(count)
        .collect()
}
