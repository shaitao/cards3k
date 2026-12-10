use std::fmt;

use crate::{Card, Rank};

mod airplane;
mod amend;
mod bomb;
pub(crate) mod natural;
mod pair;
pub(crate) mod recognizer;
mod sequence;
mod triple;
mod util;

pub use amend::{AmendType, Amends};

/// 一次出牌识别出的牌型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    kind: PatternKind,
    cards: Vec<Card>,
    strength: PatternStrength,
}

/// 牌型的结构描述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternKind {
    /// 单牌。
    Single { rank: Rank },
    /// 对子。
    Pair {
        /// 对子的点数。
        rank: Rank,
    },
    /// 三张。
    Triple {
        /// 三张相同牌的点数。
        rank: Rank,
    },
    /// 三带一。
    ThreeWithOne {
        /// 三张相同牌的点数。
        triple_rank: Rank,
        /// 被带出的单牌点数。
        single_rank: Rank,
    },
    /// 三带二。
    ThreeWithPair {
        /// 三张相同牌的点数。
        triple_rank: Rank,
        /// 被带出的对子点数。
        pair_rank: Rank,
    },
    /// 顺子，点数按从小到大排列。
    Straight {
        /// 顺子的点数，按从小到大排列。
        ranks: Vec<Rank>,
    },
    /// 连对，点数按从小到大排列。
    PairSequence {
        /// 连续对子组合的点数，按从小到大排列。
        ranks: Vec<Rank>,
    },
    /// 飞机。
    Airplane {
        /// 连续三张组合的点数，按从小到大排列。
        triple_ranks: Vec<Rank>,
        /// 带出的单牌点数，按从小到大排列；为空表示不带单牌。
        single_ranks: Vec<Rank>,
        /// 带出的对子点数，按从小到大排列；为空表示不带对子。
        pair_ranks: Vec<Rank>,
    },
    /// 炸弹。
    Bomb {
        /// 炸弹的点数。
        rank: Rank,
    },
    /// 王炸。
    JokerBomb,
}

/// 牌型用于压制比较的强度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternStrength {
    Rank(Rank),
    JokerBomb,
}

/// 牌型识别结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternRecognition {
    /// 已识别出合法牌型。
    Recognized(Pattern),
    /// 当前卡牌组合不属于已支持的牌型。
    Invalid,
}

impl Pattern {
    /// 返回组成该牌型的实际卡牌。
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// 消耗该牌型并取回其中的实际卡牌。
    pub fn into_cards(self) -> Vec<Card> {
        self.cards
    }

    /// 返回该牌型的结构描述。
    pub fn kind(&self) -> &PatternKind {
        &self.kind
    }

    /// 返回该牌型用于压制比较的强度。
    pub const fn strength(&self) -> PatternStrength {
        self.strength
    }

    /// 构造单牌牌型。
    pub fn new_single(card: Card) -> Self {
        Self::from_parts(PatternKind::Single { rank: card.rank() }, vec![card])
    }

    /// 构造对子牌型，卡牌不满足对子时返回 `None`。
    pub fn new_pair(cards: [Card; 2]) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| matches!(kind, PatternKind::Pair { .. }))
    }

    /// 构造三张牌型，卡牌不满足三张时返回 `None`。
    pub fn new_triple(cards: [Card; 3]) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| matches!(kind, PatternKind::Triple { .. }))
    }

    /// 构造三带一牌型，卡牌不满足三带一时返回 `None`。
    pub fn new_three_with_one(cards: [Card; 4]) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| {
            matches!(kind, PatternKind::ThreeWithOne { .. })
        })
    }

    /// 构造三带二牌型，卡牌不满足三带二时返回 `None`。
    pub fn new_three_with_pair(cards: [Card; 5]) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| {
            matches!(kind, PatternKind::ThreeWithPair { .. })
        })
    }

    /// 构造顺子牌型，卡牌不满足顺子时返回 `None`。
    pub fn new_straight(cards: Vec<Card>) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| matches!(kind, PatternKind::Straight { .. }))
    }

    /// 构造连对牌型，卡牌不满足连对时返回 `None`。
    pub fn new_pair_sequence(cards: Vec<Card>) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| {
            matches!(kind, PatternKind::PairSequence { .. })
        })
    }

    /// 构造飞机牌型，卡牌不满足飞机时返回 `None`。
    pub fn new_airplane(cards: Vec<Card>) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| matches!(kind, PatternKind::Airplane { .. }))
    }

    /// 构造炸弹牌型，卡牌不满足炸弹时返回 `None`。
    pub fn new_bomb(cards: [Card; 4]) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| matches!(kind, PatternKind::Bomb { .. }))
    }

    /// 构造王炸牌型，卡牌不满足王炸时返回 `None`。
    pub fn new_joker_bomb(cards: [Card; 2]) -> Option<Self> {
        recognizer::recognize_as(&cards, |kind| matches!(kind, PatternKind::JokerBomb))
    }

    /// 识别一组卡牌对应的牌型。
    pub fn recognize(cards: &[Card]) -> PatternRecognition {
        recognizer::recognize_without_wildcards(cards)
    }

    pub(crate) fn from_parts(kind: PatternKind, cards: Vec<Card>) -> Self {
        let strength = PatternStrength::from_kind(&kind);
        Self {
            kind,
            cards,
            strength,
        }
    }

    pub(crate) fn from_parts_with_strength(
        kind: PatternKind,
        cards: Vec<Card>,
        strength: PatternStrength,
    ) -> Self {
        Self {
            kind,
            cards,
            strength,
        }
    }
}

impl PatternStrength {
    pub const fn rank(self) -> Option<Rank> {
        match self {
            Self::Rank(rank) => Some(rank),
            Self::JokerBomb => None,
        }
    }

    fn from_kind(kind: &PatternKind) -> Self {
        match kind {
            PatternKind::Single { rank }
            | PatternKind::Pair { rank }
            | PatternKind::Triple { rank }
            | PatternKind::Bomb { rank } => Self::Rank(*rank),
            PatternKind::ThreeWithOne { triple_rank, .. } => Self::Rank(*triple_rank),
            PatternKind::ThreeWithPair { triple_rank, .. } => Self::Rank(*triple_rank),
            PatternKind::Straight { ranks } => {
                Self::Rank(*ranks.last().expect("straight should have ranks"))
            }
            PatternKind::PairSequence { ranks } => {
                Self::Rank(*ranks.last().expect("pair sequence should have ranks"))
            }
            PatternKind::Airplane { triple_ranks, .. } => {
                Self::Rank(*triple_ranks.last().expect("airplane should have ranks"))
            }
            PatternKind::JokerBomb => Self::JokerBomb,
        }
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.kind, format_cards(&self.cards))
    }
}

impl fmt::Display for PatternKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Single { .. } => f.write_str("单牌"),
            Self::Pair { .. } => f.write_str("对子"),
            Self::Triple { .. } => f.write_str("三张"),
            Self::ThreeWithOne { .. } => f.write_str("三带一"),
            Self::ThreeWithPair { .. } => f.write_str("三带二"),
            Self::Straight { .. } => f.write_str("顺子"),
            Self::PairSequence { .. } => f.write_str("连对"),
            Self::Airplane {
                single_ranks,
                pair_ranks,
                ..
            } if single_ranks.is_empty() && pair_ranks.is_empty() => f.write_str("飞机"),
            Self::Airplane { pair_ranks, .. } if pair_ranks.is_empty() => f.write_str("飞机带单"),
            Self::Airplane { .. } => f.write_str("飞机带双"),
            Self::Bomb { .. } => f.write_str("炸弹"),
            Self::JokerBomb => f.write_str("王炸"),
        }
    }
}

fn format_cards(cards: &[Card]) -> String {
    cards
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("、")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Suit;

    #[test]
    fn recognizes_single_and_pair() {
        let single = [standard(Suit::Spades, Rank::Seven)];
        let pair = [
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Hearts, Rank::Eight),
        ];

        assert_eq!(
            Pattern::recognize(&single),
            PatternRecognition::Recognized(Pattern::new_single(single[0]))
        );
        assert_eq!(
            Pattern::recognize(&pair),
            PatternRecognition::Recognized(Pattern::new_pair(pair).expect("pair"))
        );
    }

    #[test]
    fn recognizes_triples_three_with_kickers_and_bomb() {
        let triple = [
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
        ];
        let three_with_one = [
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Nine),
        ];
        let three_with_pair = [
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Nine),
            standard(Suit::Clubs, Rank::Nine),
        ];
        let bomb = [
            standard(Suit::Clubs, Rank::Six),
            standard(Suit::Diamonds, Rank::Six),
            standard(Suit::Hearts, Rank::Six),
            standard(Suit::Spades, Rank::Six),
        ];

        assert_eq!(
            Pattern::recognize(&triple),
            PatternRecognition::Recognized(Pattern::new_triple(triple).expect("triple"))
        );
        assert_eq!(
            Pattern::recognize(&three_with_one),
            PatternRecognition::Recognized(
                Pattern::new_three_with_one(three_with_one).expect("three with one")
            )
        );
        assert_eq!(
            Pattern::recognize(&three_with_pair),
            PatternRecognition::Recognized(
                Pattern::new_three_with_pair(three_with_pair).expect("three with pair")
            )
        );
        assert_eq!(
            Pattern::recognize(&bomb),
            PatternRecognition::Recognized(Pattern::new_bomb(bomb).expect("bomb"))
        );
    }

    #[test]
    fn rejects_three_with_pair_without_a_real_pair() {
        let cards = [
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Nine),
            standard(Suit::Clubs, Rank::Ten),
        ];

        assert_eq!(Pattern::recognize(&cards), PatternRecognition::Invalid);
    }

    #[test]
    fn recognizes_joker_bomb() {
        let cards = [Card::new_small_joker(), Card::new_big_joker()];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(Pattern::new_joker_bomb(cards).expect("joker bomb"))
        );
    }

    #[test]
    fn raw_pattern_recognition_rejects_wildcard() {
        let cards = [
            Card::new_wildcard(Rank::Seven).expect("wildcard"),
            standard(Suit::Hearts, Rank::Seven),
        ];

        assert_eq!(Pattern::recognize(&cards), PatternRecognition::Invalid);
    }

    #[test]
    fn recognizes_straight_without_two_or_jokers() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
        ];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(
                Pattern::new_straight(cards.to_vec()).expect("straight")
            )
        );
    }

    #[test]
    fn recognizes_pair_sequence() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
        ];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(
                Pattern::new_pair_sequence(cards.to_vec()).expect("pair sequence")
            )
        );
    }

    #[test]
    fn rejects_straight_with_two() {
        let cards = [
            standard(Suit::Clubs, Rank::Ten),
            standard(Suit::Diamonds, Rank::Jack),
            standard(Suit::Hearts, Rank::Queen),
            standard(Suit::Spades, Rank::King),
            standard(Suit::Clubs, Rank::Ace),
            standard(Suit::Diamonds, Rank::Two),
        ];

        assert_eq!(Pattern::recognize(&cards), PatternRecognition::Invalid);
    }

    #[test]
    fn recognizes_airplane_with_single_wings() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Spades, Rank::Seven),
            standard(Suit::Spades, Rank::Eight),
        ];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(
                Pattern::new_airplane(cards.to_vec()).expect("airplane")
            )
        );
    }

    #[test]
    fn rejects_airplane_with_incomplete_pair_wings() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
        ];

        assert_eq!(Pattern::recognize(&cards), PatternRecognition::Invalid);
    }

    #[test]
    fn recognizes_airplane_with_pair_wings() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Diamonds, Rank::Eight),
        ];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(
                Pattern::new_airplane(cards.to_vec()).expect("airplane with pair wings")
            )
        );
    }

    #[test]
    fn recognizes_three_airplane_with_three_pair_wings() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Diamonds, Rank::Eight),
            standard(Suit::Clubs, Rank::Nine),
            standard(Suit::Diamonds, Rank::Nine),
        ];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(
                Pattern::new_airplane(cards.to_vec()).expect("airplane with pair wings")
            )
        );
    }

    #[test]
    fn recognizes_four_airplane_with_four_pair_wings() {
        let cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Clubs, Rank::Six),
            standard(Suit::Diamonds, Rank::Six),
            standard(Suit::Hearts, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Diamonds, Rank::Eight),
            standard(Suit::Clubs, Rank::Nine),
            standard(Suit::Diamonds, Rank::Nine),
            standard(Suit::Clubs, Rank::Ten),
            standard(Suit::Diamonds, Rank::Ten),
        ];

        assert_eq!(
            Pattern::recognize(&cards),
            PatternRecognition::Recognized(
                Pattern::new_airplane(cards.to_vec()).expect("airplane with pair wings")
            )
        );
    }

    #[test]
    fn pattern_display_formats_common_patterns() {
        let single = Pattern::new_single(standard(Suit::Hearts, Rank::Three));
        let pair = Pattern::new_pair([
            standard(Suit::Diamonds, Rank::Nine),
            standard(Suit::Spades, Rank::Nine),
        ])
        .expect("pair");
        let joker_bomb = Pattern::new_joker_bomb([Card::new_small_joker(), Card::new_big_joker()])
            .expect("joker bomb");

        assert_eq!(single.to_string(), "单牌 红桃3");
        assert_eq!(pair.to_string(), "对子 方片9、黑桃9");
        assert_eq!(joker_bomb.to_string(), "王炸 小王、大王");
    }

    fn standard(suit: Suit, rank: Rank) -> Card {
        Card::new_standard(suit, rank).expect("standard card")
    }
}
