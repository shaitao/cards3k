use crate::error::Card3KError;
use crate::{Pattern, PatternKind, PatternStrength};
use std::cmp::Ordering;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

static NEXT_CARD_ID: AtomicU64 = AtomicU64::new(1);

/// 一张卡牌。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Card {
    id: CardId,
    rank: Rank,
    suit: Suit,
}

impl Card {
    pub fn new(suit: Suit, rank: Rank) -> Result<Self, Card3KError> {
        if rank.is_joker() {
            if !suit.is_none() {
                return Err(Card3KError::SpecialCardSuit);
            }

            return Ok(Self::new_with_id(CardId::next(), suit, rank));
        }

        if suit.is_wildcard() {
            return Ok(Self::new_with_id(CardId::next(), suit, rank));
        }

        Self::new_standard(suit, rank)
    }

    pub(crate) fn new_with_id(id: CardId, suit: Suit, rank: Rank) -> Self {
        id.reserve_next();
        Self { id, rank, suit }
    }

    pub fn new_big_joker() -> Self {
        Self::new(Suit::None, Rank::BigJoker).expect("valid big joker")
    }

    pub fn new_small_joker() -> Self {
        Self::new(Suit::None, Rank::SmallJoker).expect("valid small joker")
    }

    pub fn new_wildcard(rank: Rank) -> Result<Self, Card3KError> {
        if rank.is_joker() {
            return Err(Card3KError::JokerRank);
        }

        Ok(Self::new_with_id(CardId::next(), Suit::Wildcard, rank))
    }

    pub fn new_standard(suit: Suit, rank: Rank) -> Result<Self, Card3KError> {
        Self::new_standard_with_id(CardId::next(), suit, rank)
    }

    pub(crate) fn new_standard_with_id(
        id: CardId,
        suit: Suit,
        rank: Rank,
    ) -> Result<Self, Card3KError> {
        if !suit.is_standard() {
            return Err(Card3KError::MissingSuit);
        }

        if rank.is_joker() {
            return Err(Card3KError::JokerRank);
        }

        Ok(Self::new_with_id(id, suit, rank))
    }

    pub const fn id(self) -> CardId {
        self.id
    }

    pub const fn rank(self) -> Rank {
        self.rank
    }

    pub const fn suit(self) -> Suit {
        self.suit
    }

    pub const fn is_wildcard(self) -> bool {
        matches!(self.suit, Suit::Wildcard)
    }

    pub const fn is_joker(self) -> bool {
        matches!(self.rank, Rank::SmallJoker | Rank::BigJoker)
    }

    pub const fn can_become_wildcard(self) -> bool {
        !self.is_joker() && !self.is_wildcard()
    }

    pub(crate) fn change_to(self, suit: Suit, rank: Rank) -> Self {
        Self::new_with_id(self.id, suit, rank)
    }
}

/// 一张实际物理卡牌的稳定身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CardId(u64);

impl CardId {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    pub const fn value(self) -> u64 {
        self.0
    }

    fn next() -> Self {
        Self(NEXT_CARD_ID.fetch_add(1, AtomicOrdering::Relaxed))
    }

    fn reserve_next(self) {
        let mut current = NEXT_CARD_ID.load(AtomicOrdering::Relaxed);
        let reserved_next = self.0.saturating_add(1);

        while current < reserved_next {
            match NEXT_CARD_ID.compare_exchange_weak(
                current,
                reserved_next,
                AtomicOrdering::Relaxed,
                AtomicOrdering::Relaxed,
            ) {
                Ok(_) => return,
                Err(next_current) => current = next_current,
            }
        }
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.rank.is_joker() {
            return write!(f, "{}", self.rank);
        }

        if self.is_wildcard() {
            return write!(f, "万能{}", self.rank);
        }

        write!(f, "{}{}", self.suit, self.rank)
    }
}

/// 卡牌花色。
///
/// 默认点数比较不受花色影响。花色保留下来供技能和关卡规则读取或修改。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Suit {
    /// 无花色，供大小王使用。
    None,
    /// 梅花。
    Clubs,
    /// 方片。
    Diamonds,
    /// 红桃。
    Hearts,
    /// 黑桃。
    Spades,
    /// 万能牌标记。万能牌仍然保留普通点数。
    Wildcard,
}

impl Suit {
    const fn is_none(self) -> bool {
        matches!(self, Self::None)
    }

    const fn is_wildcard(self) -> bool {
        matches!(self, Self::Wildcard)
    }

    const fn is_standard(self) -> bool {
        matches!(
            self,
            Self::Clubs | Self::Diamonds | Self::Hearts | Self::Spades
        )
    }
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::None => "",
            Self::Clubs => "梅花",
            Self::Diamonds => "方片",
            Self::Hearts => "红桃",
            Self::Spades => "黑桃",
            Self::Wildcard => "万能",
        };

        f.write_str(value)
    }
}

/// 卡牌点数，枚举顺序即默认牌力顺序。
///
/// 默认顺序为 `3 < ... < A < 2 < 小王 < 大王`。
/// 具体牌型仍需额外判断点数能否参与组合，例如顺子不能包含 `Two` 和大小王。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rank {
    /// 点数 3，普通牌中最小。
    Three,
    /// 点数 4。
    Four,
    /// 点数 5。
    Five,
    /// 点数 6。
    Six,
    /// 点数 7。
    Seven,
    /// 点数 8。
    Eight,
    /// 点数 9。
    Nine,
    /// 点数 10。
    Ten,
    /// 点数 J。
    Jack,
    /// 点数 Q。
    Queen,
    /// 点数 K。
    King,
    /// 点数 A。
    Ace,
    /// 点数 2，大于 A，但不能进入顺子。
    Two,
    /// 小王。
    SmallJoker,
    /// 大王，默认点数最大。
    BigJoker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderRule {
    /// 默认顺序，牌力由点数决定，花色不影响牌力。
    Default,
}

impl OrderRule {
    /// 判断一个牌型能否压过另一个牌型。
    pub fn can_beat(self, pattern: &Pattern, other: &Pattern) -> bool {
        if matches!(pattern.kind(), PatternKind::JokerBomb) {
            return !matches!(other.kind(), PatternKind::JokerBomb);
        }

        if matches!(other.kind(), PatternKind::JokerBomb) {
            return false;
        }

        if matches!(pattern.kind(), PatternKind::Bomb { .. }) {
            return match other.kind() {
                PatternKind::Bomb { .. } => self.pattern_strength_beats(pattern, other),
                _ => true,
            };
        }

        if matches!(other.kind(), PatternKind::Bomb { .. }) {
            return false;
        }

        match (pattern.kind(), other.kind()) {
            (PatternKind::Single { .. }, PatternKind::Single { .. }) => {
                self.pattern_strength_beats(pattern, other)
            }
            (PatternKind::Pair { .. }, PatternKind::Pair { .. }) => {
                self.pattern_strength_beats(pattern, other)
            }
            (PatternKind::Triple { .. }, PatternKind::Triple { .. }) => {
                self.pattern_strength_beats(pattern, other)
            }
            (PatternKind::ThreeWithOne { .. }, PatternKind::ThreeWithOne { .. }) => {
                self.pattern_strength_beats(pattern, other)
            }
            (PatternKind::ThreeWithPair { .. }, PatternKind::ThreeWithPair { .. }) => {
                self.pattern_strength_beats(pattern, other)
            }
            (PatternKind::Straight { ranks }, PatternKind::Straight { ranks: other_ranks })
                if ranks.len() == other_ranks.len() =>
            {
                self.pattern_strength_beats(pattern, other)
            }
            (
                PatternKind::PairSequence { ranks },
                PatternKind::PairSequence { ranks: other_ranks },
            ) if ranks.len() == other_ranks.len() => self.pattern_strength_beats(pattern, other),
            (
                PatternKind::Airplane {
                    triple_ranks,
                    single_ranks,
                    pair_ranks,
                },
                PatternKind::Airplane {
                    triple_ranks: other_triple_ranks,
                    single_ranks: other_single_ranks,
                    pair_ranks: other_pair_ranks,
                },
            ) if triple_ranks.len() == other_triple_ranks.len()
                && single_ranks.len() == other_single_ranks.len()
                && pair_ranks.len() == other_pair_ranks.len() =>
            {
                self.pattern_strength_beats(pattern, other)
            }
            _ => false,
        }
    }

    fn pattern_strength_beats(self, pattern: &Pattern, other: &Pattern) -> bool {
        match (pattern.strength(), other.strength()) {
            (PatternStrength::Rank(rank), PatternStrength::Rank(other_rank)) => {
                self.rank_beats(rank, other_rank)
            }
            _ => false,
        }
    }

    fn rank_beats(self, rank: Rank, other_rank: Rank) -> bool {
        self.compare_rank(rank, other_rank) == Some(Ordering::Greater)
    }

    fn compare_rank(self, rank: Rank, other_rank: Rank) -> Option<Ordering> {
        match self {
            Self::Default => Some(
                rank.default_strength()?
                    .cmp(&other_rank.default_strength()?),
            ),
        }
    }
}

impl Rank {
    pub const fn sort_index(self) -> u8 {
        match self {
            Self::Three => 0,
            Self::Four => 1,
            Self::Five => 2,
            Self::Six => 3,
            Self::Seven => 4,
            Self::Eight => 5,
            Self::Nine => 6,
            Self::Ten => 7,
            Self::Jack => 8,
            Self::Queen => 9,
            Self::King => 10,
            Self::Ace => 11,
            Self::Two => 12,
            Self::SmallJoker => 13,
            Self::BigJoker => 14,
        }
    }

    pub const fn default_strength(self) -> Option<u8> {
        Some(self.sort_index())
    }

    /// 自然点数进入顺子的索引。
    ///
    /// 万能牌是否能组成顺子由规则器先替换成普通点数再识别，这里只描述未替换的牌面。
    pub const fn straight_index(self) -> Option<u8> {
        match self {
            Self::Two | Self::SmallJoker | Self::BigJoker => None,
            _ => Some(self.sort_index()),
        }
    }

    const fn is_joker(self) -> bool {
        matches!(self, Self::SmallJoker | Self::BigJoker)
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::Three => "3",
            Self::Four => "4",
            Self::Five => "5",
            Self::Six => "6",
            Self::Seven => "7",
            Self::Eight => "8",
            Self::Nine => "9",
            Self::Ten => "10",
            Self::Jack => "J",
            Self::Queen => "Q",
            Self::King => "K",
            Self::Ace => "A",
            Self::Two => "2",
            Self::SmallJoker => "小王",
            Self::BigJoker => "大王",
        };

        f.write_str(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_card_keeps_suit_and_rank() {
        let card = Card::new_standard(Suit::Hearts, Rank::Seven).expect("standard card");

        assert_eq!(card.suit(), Suit::Hearts);
        assert_eq!(card.rank(), Rank::Seven);
    }

    #[test]
    fn generated_cards_use_unique_ids() {
        let first = Card::new_standard(Suit::Hearts, Rank::Seven).expect("standard card");
        let second = Card::new_standard(Suit::Hearts, Rank::Seven).expect("standard card");
        let wildcard = Card::new_wildcard(Rank::Seven).expect("wildcard");

        assert_ne!(first.id(), second.id());
        assert_ne!(first.id(), wildcard.id());
        assert_ne!(second.id(), wildcard.id());
    }

    #[test]
    fn card_can_use_explicit_id() {
        let card = Card::new_standard_with_id(CardId::new(9001), Suit::Spades, Rank::Ace)
            .expect("standard card");

        assert_eq!(card.id().value(), 9001);
        assert_eq!(card.suit(), Suit::Spades);
        assert_eq!(card.rank(), Rank::Ace);
    }

    #[test]
    fn explicit_id_advances_the_generator() {
        let explicit_id = CardId::new(100_000);
        let imported = Card::new_standard_with_id(explicit_id, Suit::Spades, Rank::Ace)
            .expect("standard card");
        let generated = Card::new_standard(Suit::Spades, Rank::Ace).expect("standard card");

        assert_eq!(imported.id(), explicit_id);
        assert!(generated.id().value() > explicit_id.value());
    }

    #[test]
    fn standard_card_rejects_missing_suit() {
        assert_eq!(
            Card::new_standard(Suit::None, Rank::Seven),
            Err(Card3KError::MissingSuit)
        );
        assert_eq!(
            Card::new_standard(Suit::Wildcard, Rank::Seven),
            Err(Card3KError::MissingSuit)
        );
    }

    #[test]
    fn standard_card_rejects_joker_rank() {
        assert_eq!(
            Card::new_standard(Suit::Clubs, Rank::SmallJoker),
            Err(Card3KError::JokerRank)
        );
    }

    #[test]
    fn new_rejects_special_cards_with_suits() {
        assert_eq!(
            Card::new(Suit::Spades, Rank::BigJoker),
            Err(Card3KError::SpecialCardSuit)
        );
        assert_eq!(
            Card::new(Suit::Wildcard, Rank::BigJoker),
            Err(Card3KError::SpecialCardSuit)
        );
    }

    #[test]
    fn small_joker_uses_missing_suit() {
        let card = Card::new_small_joker();

        assert_eq!(card.suit(), Suit::None);
        assert_eq!(card.rank(), Rank::SmallJoker);
    }

    #[test]
    fn big_joker_uses_missing_suit() {
        let card = Card::new_big_joker();

        assert_eq!(card.suit(), Suit::None);
        assert_eq!(card.rank(), Rank::BigJoker);
    }

    #[test]
    fn wildcard_uses_wildcard_suit_and_standard_rank() {
        let card = Card::new_wildcard(Rank::Seven).expect("wildcard");

        assert_eq!(card.suit(), Suit::Wildcard);
        assert_eq!(card.rank(), Rank::Seven);
        assert!(card.is_wildcard());
    }

    #[test]
    fn wildcard_rejects_joker_rank() {
        assert_eq!(
            Card::new_wildcard(Rank::SmallJoker),
            Err(Card3KError::JokerRank)
        );
    }

    #[test]
    fn card_display_formats_standard_cards() {
        assert_eq!(
            Card::new_standard(Suit::Hearts, Rank::Three)
                .expect("standard card")
                .to_string(),
            "红桃3"
        );
        assert_eq!(
            Card::new_standard(Suit::Spades, Rank::Four)
                .expect("standard card")
                .to_string(),
            "黑桃4"
        );
        assert_eq!(
            Card::new_standard(Suit::Diamonds, Rank::Ace)
                .expect("standard card")
                .to_string(),
            "方片A"
        );
    }

    #[test]
    fn card_display_formats_jokers() {
        assert_eq!(Card::new_small_joker().to_string(), "小王");
        assert_eq!(Card::new_big_joker().to_string(), "大王");
    }

    #[test]
    fn card_display_formats_wildcard() {
        assert_eq!(
            Card::new_wildcard(Rank::Seven)
                .expect("wildcard")
                .to_string(),
            "万能7"
        );
    }
}
