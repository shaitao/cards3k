use cards3k_rs::{
    Action, AvatarId, BasicActionId, Card, GameSession, SkillKind, WaitingFor, ruler::check_action,
};

use crate::history::{
    ActionToken, HISTORY_FEATURES, RANK_OFFSET, played_ranks, public_action_history,
    visit_public_actions,
};

pub(crate) const RANKS: usize = 15;
const WILD_RANKS: usize = 13;
/// Natural rank counts, followed by wildcard counts at their original ranks.
pub const HAND_FEATURES: i64 = (RANKS + WILD_RANKS) as i64;
/// Physical cards spent and a separate cast flag. Passing is all zeros.
pub const ACTION_FEATURES: i64 = HAND_FEATURES + 1;
const TABLE: usize = HAND_FEATURES as usize;
const OPPONENT_SIZE: usize = TABLE + RANKS;
const ENERGY: usize = OPPONENT_SIZE + 1;
const OPPONENT_PLAYS: usize = ENERGY + 1;
pub const STATE_FEATURES: i64 = (OPPONENT_PLAYS + RANKS) as i64;
pub const STEP_FEATURES: usize = STATE_FEATURES as usize + HISTORY_FEATURES;
pub type DecisionToken = [f32; STEP_FEATURES];

fn count_hand(cards: &[Card], counts: &mut [f32]) {
    for card in cards {
        let offset = if card.is_wildcard() { RANKS } else { 0 };
        counts[offset + usize::from(card.rank().sort_index())] += 1.0;
    }
}

pub struct DecisionInput {
    pub observation: [f32; STATE_FEATURES as usize],
    pub history: Vec<ActionToken>,
}

/// Encodes a decision using the acting player's hand, energy and public table information.
pub fn encode_decision(game: &GameSession) -> Option<DecisionInput> {
    let WaitingFor::AvatarAction { avatar_id } = game.state() else {
        return None;
    };
    if game.has_game_ended() {
        return None;
    }
    let history = public_action_history(avatar_id, game.event_history());
    let mut observation = observation_for(game, avatar_id)?;
    for token in &history {
        add_opponent_play(&mut observation[OPPONENT_PLAYS..], token);
    }
    Some(DecisionInput {
        observation,
        history,
    })
}

/// Snapshot before the pending decision, always from the specified player's seat.
fn observation_for(
    game: &GameSession,
    avatar_id: AvatarId,
) -> Option<[f32; STATE_FEATURES as usize]> {
    let view = game.visible_state_for_avatar(avatar_id)?;
    let opponent = game
        .avatars()
        .iter()
        .find(|player| player.id() != avatar_id)?;
    let mut observation = [0.0; STATE_FEATURES as usize];
    count_hand(view.hand().cards(), &mut observation[..TABLE]);
    if let Some(pattern) = view.opponent_pattern() {
        observation[TABLE..OPPONENT_SIZE]
            .copy_from_slice(&played_ranks(pattern.kind()).map(f32::from));
    }
    observation[OPPONENT_SIZE] = opponent.hand().cards().len() as f32;
    let actor = game.avatars().iter().find(|p| p.id() == avatar_id)?;
    observation[ENERGY] =
        actor.current_strategy_power() as f32 / actor.max_strategy_power().max(1) as f32;
    Some(observation)
}

fn add_opponent_play(totals: &mut [f32], token: &ActionToken) {
    if token[0] == 1.0 {
        for (total, count) in totals.iter_mut().zip(&token[RANK_OFFSET..]) {
            *total += count;
        }
    }
}

/// One observer in one episode. Each public event is processed once.
pub struct DecisionEncoder {
    observer: AvatarId,
    events_read: usize,
    previous: ActionToken,
    opponent_plays: [f32; RANKS],
}

impl DecisionEncoder {
    pub fn new(observer: AvatarId) -> Self {
        Self {
            observer,
            events_read: 0,
            previous: [0.; HISTORY_FEATURES],
            opponent_plays: [0.; RANKS],
        }
    }

    /// Record at every pre-action position, including the opponent's turns.
    pub fn token(&mut self, game: &GameSession) -> Option<DecisionToken> {
        if game.has_game_ended() || !matches!(game.state(), WaitingFor::AvatarAction { .. }) {
            return None;
        }
        let state = observation_for(game, self.observer)?;
        let events = game.event_history();
        visit_public_actions(
            self.observer,
            events.get(self.events_read..)?,
            &mut |action| {
                add_opponent_play(&mut self.opponent_plays, &action);
                self.previous = action;
            },
        );
        self.events_read = events.len();
        let mut token = [0.; STEP_FEATURES];
        token[..STATE_FEATURES as usize].copy_from_slice(&state);
        token[OPPONENT_PLAYS..STATE_FEATURES as usize].copy_from_slice(&self.opponent_plays);
        token[STATE_FEATURES as usize..].copy_from_slice(&self.previous);
        Some(token)
    }
}

pub fn candidate_features(id: BasicActionId) -> [f32; ACTION_FEATURES as usize] {
    let mut features = [0.0; ACTION_FEATURES as usize];
    features[..RANKS].copy_from_slice(&id.rank_counts().map(f32::from));
    features
}

/// Encodes a training action, keeping wildcards distinct from natural cards of the same rank.
pub fn action_features(action: &Action) -> Option<[f32; ACTION_FEATURES as usize]> {
    let mut features = [0.0; ACTION_FEATURES as usize];
    match action {
        Action::PlayCards {
            skill: None, cards, ..
        } if !cards.is_empty() => {
            count_hand(cards, &mut features[..HAND_FEATURES as usize]);
        }
        Action::UseSkill {
            skill: SkillKind::Illusion,
            ..
        } => features[HAND_FEATURES as usize] = 1.0,
        Action::Pass { .. } => {}
        _ => return None,
    }
    Some(features)
}

pub(crate) fn legal_illusion(game: &GameSession, avatar_id: AvatarId) -> Option<Action> {
    let cast = Action::UseSkill {
        avatar_id,
        skill: SkillKind::Illusion,
    };
    check_action(game, &cast).is_none().then_some(cast)
}

/// Lists legal physical actions, including distinct ways to spend wildcards.
pub fn legal_candidates(game: &GameSession) -> Vec<Action> {
    let WaitingFor::AvatarAction { avatar_id } = game.state() else {
        return Vec::new();
    };
    if game.has_game_ended() {
        return Vec::new();
    }
    let mut candidates = game.legal_rank_plays();
    let pass = Action::Pass { avatar_id };
    if check_action(game, &pass).is_none() {
        candidates.push(pass);
    }
    candidates.extend(legal_illusion(game, avatar_id));
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{ILLUSION, LegalPolicyActions};
    use cards3k_rs::{Action, Avatar, AvatarId, Card, Pool, Rank, Suit, battle};

    #[test]
    fn candidates_match_all_legal_subsets_by_spent_cards() {
        use std::collections::BTreeSet;
        let first = AvatarId::new(1);
        let second = AvatarId::new(2);
        let wild = |rank| Card::new_wildcard(rank).unwrap();
        let hand = vec![
            Card::new_standard(Suit::Clubs, Rank::Five).unwrap(),
            Card::new_standard(Suit::Spades, Rank::Five).unwrap(),
            Card::new_standard(Suit::Hearts, Rank::Six).unwrap(),
            wild(Rank::Five),
            wild(Rank::Five),
            wild(Rank::Queen),
        ];
        let lead = Card::new_standard(Suit::Diamonds, Rank::Six).unwrap();
        for responding in [false, true] {
            let player = Avatar::with_pool(second, Pool::from_cards(hand.clone()))
                .add_skill(SkillKind::Illusion);
            let rival =
                Avatar::with_pool(first, Pool::from_cards(vec![lead, Card::new_big_joker()]));
            let mut game = if responding {
                battle(rival, player, 17)
            } else {
                battle(player, rival, 17)
            };
            game.next_events(Action::Continue);
            if responding {
                game.next_events(Action::PlayCards {
                    avatar_id: first,
                    skill: None,
                    cards: vec![lead],
                });
            }
            let key = |a: &Action| action_features(a).unwrap().map(|v| v as u8);
            let mut expected = BTreeSet::new();
            for mask in 1..(1 << hand.len()) {
                let cards = hand
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, &card)| card)
                    .collect();
                let play = Action::PlayCards {
                    avatar_id: second,
                    skill: None,
                    cards,
                };
                if check_action(&game, &play).is_none() {
                    expected.insert(key(&play));
                }
            }
            expected.insert(key(&legal_illusion(&game, second).unwrap()));
            if responding {
                expected.insert(key(&Action::Pass { avatar_id: second }));
            }
            let choices = legal_candidates(&game);
            assert!(choices.iter().all(|a| check_action(&game, a).is_none()));
            let observed: BTreeSet<_> = choices.iter().map(key).collect();
            assert_eq!(choices.len(), observed.len());
            assert_eq!(observed, expected);
        }
    }

    #[test]
    fn energy_follows_completed_turns_and_casts_in_the_training_game() {
        use cards3k_rs::STRATEGY_POWER_SCALE;
        let mut game = crate::teacher::new_duel(42);
        for player in game.avatars() {
            assert_eq!(player.current_strategy_power(), 0);
            assert_eq!(player.max_strategy_power(), 10 * STRATEGY_POWER_SCALE);
            assert_eq!(
                player.strategy_power_cost_for(SkillKind::Illusion),
                4 * STRATEGY_POWER_SCALE
            );
        }
        game.next_events(Action::Continue);
        let first = game.avatars()[0].id();
        let second = game.avatars()[1].id();
        let charge = |game: &GameSession| {
            game.avatars().each_ref().map(|p| {
                assert_eq!(p.max_strategy_power(), 10 * STRATEGY_POWER_SCALE);
                assert_eq!(p.current_strategy_power() % STRATEGY_POWER_SCALE, 0);
                p.current_strategy_power() / STRATEGY_POWER_SCALE
            })
        };
        let cast = Action::UseSkill {
            avatar_id: first,
            skill: SkillKind::Illusion,
        };
        let rejected = game.next_events(cast.clone());
        assert!(rejected.iter().any(|event| matches!(
            event,
            cards3k_rs::Event::ActionRejected {
                reason: cards3k_rs::RejectReason::InsufficientStrategyPower,
                ..
            }
        )));
        assert!(encode_decision(&game).unwrap().history.is_empty());
        for completed in 0_i64..11 {
            let level = completed.min(10);
            assert_eq!(charge(&game), [level, level]);
            assert_eq!(
                encode_decision(&game).unwrap().observation[ENERGY],
                level as f32 / 10.0
            );
            assert_eq!(
                LegalPolicyActions::new(&game).get(ILLUSION).is_some(),
                completed >= 4
            );
            let card = game.avatars()[0].hand().cards()[0];
            game.next_events(Action::PlayCards {
                avatar_id: first,
                skill: None,
                cards: vec![card],
            });
            assert_eq!(charge(&game), [(completed + 1).min(10), level]);
            assert_eq!(
                encode_decision(&game).unwrap().observation[ENERGY],
                level as f32 / 10.0
            );
            assert_eq!(legal_illusion(&game, second).is_some(), completed >= 4);
            game.next_events(Action::Pass { avatar_id: second });
        }
        assert_eq!(charge(&game), [10, 10]);
        let before = encode_decision(&game).unwrap();
        let features = action_features(&cast).unwrap();
        assert!(features[..TABLE].iter().all(|&x| x == 0.0));
        assert_eq!(features[TABLE], 1.0);
        assert_eq!(LegalPolicyActions::new(&game).get(ILLUSION), Some(&cast));
        game.next_events(cast.clone());
        let after = encode_decision(&game).unwrap();
        assert_eq!(before.observation[ENERGY], 1.0);
        assert_eq!(after.observation[ENERGY], 0.6);
        assert_eq!(charge(&game), [6, 10]);
        assert_eq!(
            after.observation[..RANKS].iter().sum::<f32>(),
            before.observation[..RANKS].iter().sum::<f32>() - 1.0
        );
        assert_eq!(after.observation[RANKS..TABLE].iter().sum::<f32>(), 1.0);
        for rank in 0..WILD_RANKS {
            assert_eq!(
                before.observation[rank],
                after.observation[rank] + after.observation[RANKS + rank]
            );
        }
        assert_eq!(
            after.observation[TABLE..ENERGY],
            before.observation[TABLE..ENERGY]
        );
        assert_eq!(
            after.observation[OPPONENT_PLAYS..],
            before.observation[OPPONENT_PLAYS..]
        );
        assert_eq!(
            after.history.last().unwrap()[..RANK_OFFSET],
            [0.0, 0.0, 0.0, 1.0]
        );
        assert_eq!(LegalPolicyActions::new(&game).get(ILLUSION), Some(&cast));
        game.next_events(cast.clone());
        assert_eq!(charge(&game), [2, 10]);
        assert!(LegalPolicyActions::new(&game).get(ILLUSION).is_none());
    }

    #[test]
    fn sequence_tokens_match_full_event_replay_for_both_seats() {
        for seed in 0..16 {
            let mut game = crate::teacher::training_game(seed);
            let mut encoders = game
                .avatars()
                .each_ref()
                .map(|p| DecisionEncoder::new(p.id()));
            while let Some(action) = crate::teacher::teacher_action(&game) {
                let actor = game.current_avatar();
                let legacy = encode_decision(&game).unwrap();
                for (i, encoder) in encoders.iter_mut().enumerate() {
                    let token = encoder.token(&game).unwrap();
                    assert_eq!(
                        token,
                        DecisionEncoder::new(game.avatars()[i].id())
                            .token(&game)
                            .unwrap()
                    );
                    if i == actor {
                        assert_eq!(token[..STATE_FEATURES as usize], legacy.observation);
                        assert_eq!(
                            token[STATE_FEATURES as usize..],
                            *legacy.history.last().unwrap_or(&[0.; HISTORY_FEATURES])
                        );
                    }
                }
                game.next_events(action);
            }
        }
    }

    #[test]
    fn hidden_cards_do_not_change_inputs_and_a_pass_clears_only_the_table() {
        let first = AvatarId::new(1);
        let second = AvatarId::new(2);
        let card = |rank| Card::new_standard(Suit::Clubs, rank).unwrap();
        let three = card(Rank::Three);
        let joker = Card::new_small_joker();
        let deal = |hidden| {
            battle(
                Avatar::with_pool(first, Pool::from_cards(vec![three, card(Rank::Queen)])),
                Avatar::with_pool(second, Pool::from_cards(vec![joker, hidden]))
                    .add_skill(SkillKind::Illusion),
                42,
            )
        };
        let mut a = deal(card(Rank::Ace));
        let mut b = deal(card(Rank::King));
        assert!(encode_decision(&a).is_none());
        let mut off_turn_prefixes = Vec::new();
        for game in [&mut a, &mut b] {
            game.next_events(Action::Continue);
            let opening = encode_decision(game).unwrap();
            assert!(opening.history.is_empty());
            assert_eq!(opening.observation[0], 1.0);
            assert_eq!(
                opening.observation[usize::from(Rank::Queen.sort_index())],
                1.0
            );
            assert_eq!(opening.observation[OPPONENT_SIZE], 2.0);
            assert_eq!(opening.observation[ENERGY], 0.6);
            for (avatar_id, played) in [(first, three), (second, joker)] {
                if avatar_id == second {
                    off_turn_prefixes.push(DecisionEncoder::new(first).token(game).unwrap());
                    // Only the hidden ace or king is eligible for this cast.
                    let cast = legal_illusion(game, second).unwrap();
                    game.next_events(cast);
                    off_turn_prefixes.push(DecisionEncoder::new(first).token(game).unwrap());
                }
                game.next_events(Action::PlayCards {
                    avatar_id,
                    skill: None,
                    cards: vec![played],
                });
            }
        }
        assert_eq!(off_turn_prefixes[..2], off_turn_prefixes[2..]);
        let ours = encode_decision(&a).unwrap();
        let other_deal = encode_decision(&b).unwrap();
        assert_eq!(ours.observation, other_deal.observation);
        assert_eq!(ours.history, other_deal.history);
        assert_eq!(ours.history.len(), 3);
        assert_eq!(ours.history[1][..RANK_OFFSET], [1.0, 0.0, 0.0, 1.0]);
        let joker_slot = usize::from(Rank::SmallJoker.sort_index());
        assert_eq!(ours.observation[TABLE + joker_slot], 1.0);
        assert_eq!(ours.observation[OPPONENT_SIZE], 1.0);
        assert_eq!(ours.observation[OPPONENT_PLAYS + joker_slot], 1.0);

        a.next_events(Action::Pass { avatar_id: first });
        let next = encode_decision(&a).unwrap();
        assert!(
            next.observation[TABLE..OPPONENT_SIZE]
                .iter()
                .all(|&n| n == 0.0)
        );
        assert_eq!(next.observation[OPPONENT_PLAYS], 1.0); // first player's three
        assert_eq!(
            next.history.last().unwrap()[..RANK_OFFSET],
            [1.0, 0.0, 1.0, 0.0]
        );
        let last_play = crate::teacher::teacher_action(&a).unwrap();
        a.next_events(last_play);
        assert!(a.has_game_ended() && encode_decision(&a).is_none());
    }
}
