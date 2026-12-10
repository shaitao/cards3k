use crate::{Card, Rank, Suit};
use rand_core::Rng;

/// 一个打牌主体可用于本局的卡池。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pool {
    cards: Vec<Card>,
}

impl Pool {
    pub const fn new() -> Self {
        Self { cards: Vec::new() }
    }

    pub fn from_cards(cards: Vec<Card>) -> Self {
        Self { cards }
    }

    pub fn standard() -> Self {
        let mut cards = Vec::with_capacity(54);

        for suit in [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades] {
            for rank in [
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
                Rank::Two,
            ] {
                cards.push(Card::new_standard(suit, rank).expect("standard card"));
            }
        }

        cards.push(Card::new_small_joker());
        cards.push(Card::new_big_joker());
        Self { cards }
    }

    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    pub const fn len(&self) -> usize {
        self.cards.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub(crate) fn draw_cards<R: Rng + ?Sized>(&mut self, count: usize, rng: &mut R) -> Vec<Card> {
        let draw_count = count.min(self.cards.len());
        let len = self.cards.len();

        for offset in 0..draw_count {
            let draw_index = len - 1 - offset;
            let swap_index = random_index(draw_index + 1, rng);

            self.cards.swap(swap_index, draw_index);
        }

        self.cards.drain(len - draw_count..).collect()
    }

    pub(crate) fn remove_cards(&mut self, cards: &[Card]) {
        for card in cards {
            if let Some(index) = self.cards.iter().position(|pool_card| pool_card == card) {
                self.cards.remove(index);
            }
        }
    }
}

fn random_index<R: Rng + ?Sized>(upper: usize, rng: &mut R) -> usize {
    debug_assert!(upper > 0);

    let upper = upper as u64;
    let zone = u64::MAX - (u64::MAX % upper);

    loop {
        let value = rng.next_u64();

        if value < zone {
            return (value % upper) as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_pool_contains_a_full_deck() {
        let pool = Pool::standard();

        assert_eq!(pool.len(), 54);
        assert_eq!(
            pool.cards()
                .iter()
                .filter(|card| card.rank() == Rank::SmallJoker)
                .count(),
            1
        );
        assert_eq!(
            pool.cards()
                .iter()
                .filter(|card| card.rank() == Rank::BigJoker)
                .count(),
            1
        );
        assert_eq!(
            pool.cards()
                .iter()
                .filter(|card| card.is_wildcard())
                .count(),
            0
        );

        for suit in [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades] {
            for rank in [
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
                Rank::Two,
            ] {
                assert!(
                    pool.cards()
                        .iter()
                        .any(|card| card.suit() == suit && card.rank() == rank)
                );
            }
        }
    }
}
