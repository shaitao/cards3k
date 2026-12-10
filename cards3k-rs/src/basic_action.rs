//! 标准 54 张牌的基础出牌动作。编号由点数组成决定，跨对局、花色和发牌顺序稳定。
//!
//! ```
//! use cards3k_rs::{Action, Avatar, AvatarId, BASIC_ACTION_COUNT, Pool, battle};
//! let mut game = battle(
//!     Avatar::with_pool(AvatarId::new(1), Pool::standard()),
//!     Avatar::with_pool(AvatarId::new(2), Pool::standard()), 42,
//! );
//! game.next_events(Action::Continue);
//! let mask = game.basic_action_mask();
//! assert_eq!(mask.len(), BASIC_ACTION_COUNT);
//! let id = game.legal_basic_action_ids()[0];
//! assert!(mask[id.index()]);
//! let action = game.action_for_basic_id(id).unwrap();
//! assert_eq!(action.basic_id(), Some(id));
//! game.next_events(action);
//! ```
use std::{collections::HashMap, sync::LazyLock};

use crate::pattern::natural::{Counts, FULL_DECK, NaturalHand, visit_plays};
use crate::ruler::{can_beat_with_amends, check_action, check_pattern};
use crate::{
    Action, AmendType, AvatarVisibleState, Card, GameSession, Pattern, PatternRecognition,
    RejectReason, WaitingFor,
};

pub const BASIC_ACTION_COUNT: usize = 12_667;

/// 0 为过牌。出牌先按张数升序，同张数按大王到 3 的各点数张数依次升序。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BasicActionId(u16);

struct Catalog {
    plays: Vec<Counts>,
    ids: HashMap<Counts, BasicActionId>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let mut plays = Vec::with_capacity(BASIC_ACTION_COUNT);
    plays.push([0; 15]);
    visit_plays(&FULL_DECK, false, |play| plays.push(play));
    plays.sort_unstable_by_key(|counts| {
        let mut high_to_low = *counts;
        high_to_low.reverse();
        (counts.iter().sum::<u8>(), high_to_low)
    });
    assert_eq!(plays.len(), BASIC_ACTION_COUNT);
    let ids = plays
        .iter()
        .enumerate()
        .map(|(i, &play)| (play, BasicActionId(i as u16)))
        .collect();
    Catalog { plays, ids }
});

impl BasicActionId {
    pub const PASS: Self = Self(0);

    /// 遍历完整动作表，包括过牌，无须创建对局或展开实体牌。
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..BASIC_ACTION_COUNT as u16).map(Self)
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        if index < BASIC_ACTION_COUNT {
            Some(Self(index as u16))
        } else {
            None
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// 槽位依次是 3 到 A、2、小王、大王。过牌为全零。
    pub fn rank_counts(self) -> &'static [u8; 15] {
        &CATALOG.plays[self.index()]
    }

    pub fn from_rank_counts(counts: &[u8; 15]) -> Option<Self> {
        CATALOG.ids.get(counts).copied()
    }

    /// 逐一访问该手牌中所有符合点数组成的实体牌选择。过牌对应一次空选择。
    pub fn for_each_card_choice(self, hand: &[Card], visit: impl FnMut(&[Card])) {
        NaturalHand::new(hand).visit_choices(self.rank_counts(), visit);
    }
}

impl Action {
    /// 将普通出牌或过牌编码为固定 ID。技能、万能牌和装备专属牌型返回 `None`。
    pub fn basic_id(&self) -> Option<BasicActionId> {
        match self {
            Self::Pass { .. } => Some(BasicActionId::PASS),
            Self::PlayCards {
                skill: None, cards, ..
            } if !cards.is_empty() => {
                let mut counts = [0; 15];
                for (i, card) in cards.iter().enumerate() {
                    let rank = card.rank().sort_index() as usize;
                    if card.is_wildcard()
                        || counts[rank] == FULL_DECK[rank]
                        || cards[..i].iter().any(|other| other.id() == card.id())
                    {
                        return None;
                    }
                    counts[rank] += 1;
                }
                BasicActionId::from_rank_counts(&counts)
            }
            _ => None,
        }
    }
}

impl GameSession {
    /// 当前可提交的出牌，每种普通牌和万能牌原点数组合保留一个实体牌选择。
    pub fn legal_rank_plays(&self) -> Vec<Action> {
        let mut plays = Vec::new();
        self.visit_legal_rank_plays(|action, _| plays.push(action));
        plays
    }

    /// 访问合法实体出牌以及按当前桌面实际结算的牌型。访问顺序只取决于牌面和实体 ID。
    pub fn visit_legal_rank_plays(&self, mut visit: impl FnMut(Action, &Pattern)) {
        let Ok(view) = self.basic_action_view() else {
            return;
        };
        let cards = view.hand().cards();
        let hand = NaturalHand::new(cards);
        let gaps = view.amends().contains(AmendType::GappedStraight);
        let mut add = |cards: Vec<Card>| {
            if let Ok(pattern) = check_pattern(self, view.avatar_id(), None, &cards) {
                visit(
                    Action::PlayCards {
                        avatar_id: view.avatar_id(),
                        skill: None,
                        cards,
                    },
                    &pattern,
                );
            }
        };
        visit_plays(&hand.counts, gaps, |counts| {
            add(hand
                .first_choice(&counts)
                .expect("play generated from hand"));
        });
        let mut wildcards: Vec<_> = cards
            .iter()
            .copied()
            .filter(|card| card.is_wildcard())
            .collect();
        if !wildcards.is_empty() {
            wildcards.sort_by_key(|card| (card.rank().sort_index(), card.id()));
            hand.visit_wild_selections(&wildcards, gaps, false, |selected| add(selected.to_vec()));
        }
    }

    fn basic_action_view(&self) -> Result<AvatarVisibleState<'_>, RejectReason> {
        if self.has_game_ended() {
            return Err(RejectReason::GameAlreadyEnded);
        }
        let WaitingFor::AvatarAction { avatar_id } = self.state() else {
            return Err(RejectReason::NotWaitingForAction);
        };
        self.visible_state_for_avatar(avatar_id)
            .ok_or(RejectReason::PlayerHasNoAvatar)
    }

    fn visit_legal_basic_ids(&self, mut visit: impl FnMut(BasicActionId)) {
        let Ok(view) = self.basic_action_view() else {
            return;
        };
        let hand = NaturalHand::new(view.hand().cards());
        let opponent = view.opponent_pattern();
        if opponent.is_some() {
            visit(BasicActionId::PASS);
        }
        let standard = std::array::from_fn(|i| hand.counts[i].min(FULL_DECK[i]));
        visit_plays(&standard, false, |counts| {
            if let Some(opponent) = opponent {
                let cards = hand
                    .first_choice(&counts)
                    .expect("play generated from hand");
                let PatternRecognition::Recognized(pattern) = Pattern::recognize(&cards) else {
                    unreachable!("basic play must match the recognizer");
                };
                if !can_beat_with_amends(&pattern, opponent, view.amends()) {
                    return;
                }
            }
            visit(CATALOG.ids[&counts]);
        });
    }

    /// 返回当前行动方可以提交的全部基础 ID，按编号升序排列。
    pub fn legal_basic_action_ids(&self) -> Vec<BasicActionId> {
        let mut ids = Vec::new();
        self.visit_legal_basic_ids(|id| ids.push(id));
        ids.sort_unstable();
        ids
    }

    /// 长度恒为 [`BASIC_ACTION_COUNT`]。未等待玩家行动时各位均为 false。
    pub fn basic_action_mask(&self) -> Vec<bool> {
        let mut mask = vec![false; BASIC_ACTION_COUNT];
        self.visit_legal_basic_ids(|id| mask[id.index()] = true);
        mask
    }

    /// 将合法 ID 还原为 [`GameSession::next_events`] 的输入。相同点数优先取梅花、
    /// 方片、红桃、黑桃，同花色再按实体 ID 选择。指定花色可用 [`BasicActionId::for_each_card_choice`]。
    pub fn action_for_basic_id(&self, id: BasicActionId) -> Result<Action, RejectReason> {
        let view = self.basic_action_view()?;
        let avatar_id = view.avatar_id();
        let action = if id == BasicActionId::PASS {
            Action::Pass { avatar_id }
        } else {
            let cards = NaturalHand::new(view.hand().cards())
                .first_choice(id.rank_counts())
                .ok_or(RejectReason::CardsNotInHand)?;
            Action::PlayCards {
                avatar_id,
                skill: None,
                cards,
            }
        };
        check_action(self, &action).map_or(Ok(action), Err)
    }
}
