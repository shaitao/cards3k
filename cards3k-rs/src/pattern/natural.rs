use crate::{Card, Rank};
use std::collections::BTreeSet;

use super::sequence::gapped_straights;

pub(crate) type Counts = [u8; 15];
const RUN_RANKS: usize = Rank::Ace.sort_index() as usize + 1;
pub(crate) const FULL_DECK: Counts = [4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 1, 1];

/// 每种可出的点数组合只访问一次。
pub(crate) fn visit_plays(hand: &Counts, gaps: bool, mut visit: impl FnMut(Counts)) {
    let mut play = [0; 15];
    for (rank, &held) in hand.iter().enumerate() {
        for count in 1..=held.min(4) {
            play[rank] = count;
            visit(play);
            if count == 3 {
                visit_wings(hand, &mut play, 0, 1, 1, &mut visit);
                visit_wings(hand, &mut play, 0, 1, 2, &mut visit);
            }
        }
        play[rank] = 0;
    }
    if hand[13] > 0 && hand[14] > 0 {
        play[13..].fill(1);
        visit(play);
        play[13..].fill(0);
    }

    for (width, minimum) in [(1, 5), (2, 3), (3, 2)] {
        for start in 0..RUN_RANKS {
            for (end, &held) in hand.iter().enumerate().take(RUN_RANKS).skip(start) {
                if held < width {
                    break;
                }
                play[end] = width;
                let len = end - start + 1;
                if len >= minimum {
                    visit(play);
                    if width == 3 {
                        visit_wings(hand, &mut play, 0, len, 1, &mut visit);
                        visit_wings(hand, &mut play, 0, len, 2, &mut visit);
                    }
                }
            }
            play[start..RUN_RANKS].fill(0);
        }
    }
    if gaps {
        for ranks in gapped_straights() {
            if ranks.iter().all(|r| hand[r.sort_index() as usize] > 0) {
                let mut straight = [0; 15];
                for rank in ranks {
                    straight[rank.sort_index() as usize] = 1;
                }
                visit(straight);
            }
        }
    }
}

fn visit_wings(
    hand: &Counts,
    play: &mut Counts,
    start: usize,
    left: usize,
    width: u8,
    visit: &mut impl FnMut(Counts),
) {
    if left == 0 {
        visit(*play);
        return;
    }
    for rank in start..=hand.len() - left {
        if play[rank] == 0 && hand[rank] >= width {
            play[rank] = width;
            visit_wings(hand, play, rank + 1, left - 1, width, visit);
            play[rank] = 0;
        }
    }
}

pub(crate) struct NaturalHand {
    by_rank: [Vec<Card>; 15],
    pub(crate) counts: Counts,
}

impl NaturalHand {
    pub(crate) fn new(cards: &[Card]) -> Self {
        let mut by_rank: [Vec<Card>; 15] = Default::default();
        for &card in cards.iter().filter(|card| !card.is_wildcard()) {
            by_rank[card.rank().sort_index() as usize].push(card);
        }
        for group in &mut by_rank {
            group.sort_by_key(|card| (card.suit(), card.id()));
        }
        let counts = by_rank.each_ref().map(|group| group.len().min(4) as u8);
        Self { by_rank, counts }
    }

    pub(crate) fn first_choice(&self, play: &Counts) -> Option<Vec<Card>> {
        let mut cards = Vec::with_capacity(usize::from(play.iter().sum::<u8>()));
        for (group, &needed) in self.by_rank.iter().zip(play) {
            cards.extend_from_slice(group.get(..usize::from(needed))?);
        }
        Some(cards)
    }

    pub(crate) fn visit_choices(&self, play: &Counts, mut visit: impl FnMut(&[Card])) {
        self.choose_ranks(play, 0, &mut Vec::new(), &mut |cards| visit(cards));
    }

    fn choose_ranks(
        &self,
        play: &Counts,
        start: usize,
        selected: &mut Vec<Card>,
        visit: &mut impl FnMut(&mut Vec<Card>),
    ) {
        let Some(offset) = play[start..].iter().position(|&count| count != 0) else {
            visit(selected);
            return;
        };
        let rank = start + offset;
        append_combinations(
            &self.by_rank[rank],
            usize::from(play[rank]),
            false,
            selected,
            &mut |selected| {
                self.choose_ranks(play, rank + 1, selected, visit);
            },
        );
    }

    /// 同一组牌可以有多种万能牌解释，先按所需的普通点数和万能牌张数去重，再展开花色。
    pub(crate) fn visit_wild_selections(
        &self,
        wildcards: &[Card],
        gaps: bool,
        all_suits: bool,
        mut visit: impl FnMut(&[Card]),
    ) {
        let mut capacity = self.counts;
        for count in &mut capacity[..=Rank::Two.sort_index() as usize] {
            *count = (*count + wildcards.len().min(4) as u8).min(4);
        }
        let mut plans = BTreeSet::new();
        visit_plays(&capacity, gaps, |target| {
            let natural: Counts = std::array::from_fn(|i| target[i].min(self.counts[i]));
            let missing = target
                .iter()
                .zip(natural)
                .map(|(&needed, held)| usize::from(needed - held))
                .sum();
            if missing <= wildcards.len() {
                collect_substitutions(natural, missing, wildcards.len(), &mut plans);
            }
        });
        for (natural, used) in plans {
            if used == 0 {
                continue;
            }
            if all_suits {
                self.choose_ranks(&natural, 0, &mut Vec::new(), &mut |cards| {
                    append_combinations(wildcards, used, false, cards, &mut |set| visit(set));
                });
            } else {
                let mut cards = self.first_choice(&natural).expect("generated from hand");
                // Rank-equivalent choices use the first card of each sorted group.
                append_combinations(wildcards, used, true, &mut cards, &mut |set| visit(set));
            }
        }
    }
}

fn collect_substitutions(
    mut natural: Counts,
    used: usize,
    limit: usize,
    plans: &mut BTreeSet<(Counts, usize)>,
) {
    if !plans.insert((natural, used)) || used == limit {
        return;
    }
    for rank in 0..=Rank::Two.sort_index() as usize {
        if natural[rank] > 0 {
            natural[rank] -= 1;
            collect_substitutions(natural, used + 1, limit, plans);
            natural[rank] += 1;
        }
    }
}

fn append_combinations(
    cards: &[Card],
    count: usize,
    distinct_by_rank: bool,
    selected: &mut Vec<Card>,
    visit: &mut impl FnMut(&mut Vec<Card>),
) {
    if count == 0 {
        visit(selected);
        return;
    }
    let Some(last) = cards.len().checked_sub(count) else {
        return;
    };
    for (i, &card) in cards.iter().enumerate().take(last + 1) {
        if distinct_by_rank && i > 0 && cards[i - 1].rank() == card.rank() {
            continue;
        }
        selected.push(card);
        append_combinations(
            &cards[i + 1..],
            count - 1,
            distinct_by_rank,
            selected,
            visit,
        );
        selected.pop();
    }
}
