use crate::Card;

/// 一个打牌主体当前持有的手牌。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hand {
    cards: Vec<Card>,
}

impl Hand {
    pub const fn new() -> Self {
        Self { cards: Vec::new() }
    }

    pub fn from_cards(cards: Vec<Card>) -> Self {
        Self { cards }
    }

    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    pub(crate) fn extend(&mut self, cards: impl IntoIterator<Item = Card>) {
        self.cards.extend(cards);
    }

    pub(crate) fn contains_cards(&self, cards: &[Card]) -> bool {
        let mut remaining = self.cards.clone();

        for card in cards {
            let Some(index) = remaining.iter().position(|hand_card| hand_card == card) else {
                return false;
            };

            remaining.remove(index);
        }

        true
    }

    pub(crate) fn remove_cards(&mut self, cards: &[Card]) {
        for card in cards {
            if let Some(index) = self.cards.iter().position(|hand_card| hand_card == card) {
                self.cards.remove(index);
            }
        }
    }

    pub(crate) fn transform_card(&mut self, from: Card, to: Card) -> bool {
        let Some(index) = self.cards.iter().position(|hand_card| *hand_card == from) else {
            return false;
        };

        self.cards[index] = to;
        true
    }
}
