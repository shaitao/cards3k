use std::collections::BTreeMap;

use cards3k_rs::{
    Action, BASIC_ACTION_COUNT, BasicActionId, GameSession, Pattern, SkillKind, WaitingFor,
    check_pattern, ruler::check_action,
};

use crate::{encoding::legal_illusion, history::played_ranks};

pub const PASS: usize = 0;
pub const ILLUSION: usize = 1;
pub const POLICY_ACTION_COUNT: usize = BASIC_ACTION_COUNT + 1;

fn play_id(pattern: &Pattern) -> Option<usize> {
    BasicActionId::from_rank_counts(&played_ranks(pattern.kind())).map(|id| id.index() + 1)
}

/// Returns the fixed teacher label for a legal action in the current training decision.
pub fn policy_action_id(game: &GameSession, action: &Action) -> Option<usize> {
    let WaitingFor::AvatarAction { avatar_id } = game.state() else {
        return None;
    };
    if game.has_game_ended() || action.avatar_id() != Some(avatar_id) {
        return None;
    }
    match action {
        Action::PlayCards {
            skill: None, cards, ..
        } => play_id(&check_pattern(game, avatar_id, None, cards).ok()?),
        Action::Pass { .. } => check_action(game, action).is_none().then_some(PASS),
        Action::UseSkill {
            skill: SkillKind::Illusion,
            ..
        } => check_action(game, action).is_none().then_some(ILLUSION),
        _ => None,
    }
}

fn wildcard_count(action: &Action) -> usize {
    match action {
        Action::PlayCards { cards, .. } => cards.iter().filter(|card| card.is_wildcard()).count(),
        _ => 0,
    }
}

/// Mask and executable representatives for a single decision. Rebuild after every action.
pub struct LegalPolicyActions {
    by_id: BTreeMap<usize, Action>,
}

impl LegalPolicyActions {
    pub fn new(game: &GameSession) -> Self {
        let mut by_id = BTreeMap::new();
        if let WaitingFor::AvatarAction { avatar_id } = game.state()
            && !game.has_game_ended()
        {
            game.visit_legal_rank_plays(|action, pattern| {
                let Some(id) = play_id(pattern) else {
                    return;
                };
                // Keep the first in deterministic engine order when costs are equal.
                if by_id
                    .get(&id)
                    .is_none_or(|best| wildcard_count(&action) < wildcard_count(best))
                {
                    by_id.insert(id, action);
                }
            });
            let pass = Action::Pass { avatar_id };
            if check_action(game, &pass).is_none() {
                by_id.insert(PASS, pass);
            }
            if let Some(cast) = legal_illusion(game, avatar_id) {
                by_id.insert(ILLUSION, cast);
            }
        }
        Self { by_id }
    }

    pub fn mask(&self) -> Vec<bool> {
        let mut mask = vec![false; POLICY_ACTION_COUNT];
        for &id in self.by_id.keys() {
            mask[id] = true;
        }
        mask
    }

    pub fn get(&self, id: usize) -> Option<&Action> {
        self.by_id.get(&id)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (usize, &Action)> {
        self.by_id.iter().map(|(&id, action)| (id, action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cards3k_rs::{Avatar, AvatarId, Card, Pool, Rank, Suit, battle};

    #[test]
    fn fixed_ids_agree_with_the_rules_and_preserve_wildcards_when_possible() {
        let first = AvatarId::new(1);
        let second = AvatarId::new(2);
        let seven = Card::new_standard(Suit::Clubs, Rank::Seven).unwrap();
        let other_seven = Card::new_standard(Suit::Hearts, Rank::Seven).unwrap();
        let nine = Card::new_standard(Suit::Diamonds, Rank::Nine).unwrap();
        let wild = Card::new_wildcard(Rank::Three).unwrap();
        let hand = [seven, other_seven, nine, wild];
        let mut game = battle(
            Avatar::with_pool(first, Pool::from_cards(hand.to_vec()))
                .add_skill(SkillKind::Illusion),
            Avatar::with_pool(second, Pool::standard()),
            42,
        );
        assert!(LegalPolicyActions::new(&game).mask().iter().all(|&b| !b));
        game.next_events(Action::Continue);
        let choices = LegalPolicyActions::new(&game);
        let mask = choices.mask();
        assert_eq!(mask.len(), 12_668);
        assert!(!mask[0] && mask[1]);
        assert_eq!(
            choices.get(1),
            Some(&Action::UseSkill {
                avatar_id: first,
                skill: SkillKind::Illusion
            })
        );
        assert!(choices.get(POLICY_ACTION_COUNT).is_none());
        let play = |cards: Vec<Card>| Action::PlayCards {
            avatar_id: first,
            skill: None,
            cards,
        };
        let natural_pair = play(vec![seven, other_seven]);
        let pair_id = natural_pair.basic_id().unwrap().index() + 1;
        assert_eq!(
            policy_action_id(&game, &play(vec![wild, seven])),
            Some(pair_id)
        );
        assert_eq!(wildcard_count(choices.get(pair_id).unwrap()), 0);
        let wild_pair = play(vec![wild, nine]);
        let wild_id = policy_action_id(&game, &wild_pair).unwrap();
        assert_ne!(wild_id, pair_id);
        assert_eq!(wildcard_count(choices.get(wild_id).unwrap()), 1);
        // Compare the full mask to every playable subset of this hand.
        let mut expected = vec![false; POLICY_ACTION_COUNT];
        expected[ILLUSION] = true;
        for subset in 1..1 << hand.len() {
            let cards = hand
                .iter()
                .enumerate()
                .filter(|(i, _)| subset & (1 << i) != 0)
                .map(|(_, &c)| c)
                .collect();
            let action = play(cards);
            if check_action(&game, &action).is_none() {
                let id = policy_action_id(&game, &action).unwrap();
                expected[id] = true;
                let representative = choices.get(id).unwrap();
                assert_eq!(policy_action_id(&game, representative), Some(id));
                assert!(wildcard_count(representative) <= wildcard_count(&action));
            }
        }
        assert_eq!(mask, expected);
        game.next_events(choices.get(pair_id).unwrap().clone());
        let pass = Action::Pass { avatar_id: second };
        assert_eq!(policy_action_id(&game, &pass), Some(0));
        assert_eq!(LegalPolicyActions::new(&game).get(PASS), Some(&pass));
        assert_eq!(policy_action_id(&game, &natural_pair), None);
    }
}
