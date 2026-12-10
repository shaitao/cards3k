use crate::encoding::legal_illusion;
use cards3k_rs::{
    Action, Avatar, AvatarId, GameSession, HardAi, Pool, STRATEGY_POWER_SCALE, SkillKind,
    StrategyPowerRules, WaitingFor, battle,
};

/// Deals each player 20 random cards from their own standard deck and equips both with Illusion.
/// Supply a fresh seed for each episode. Reuse it to replay that deal.
pub fn training_game(seed: u64) -> GameSession {
    let mut game = new_duel(seed);
    game.next_events(Action::Continue);
    game
}

/// Leaves the opening deal queued so the game UI can display the opening events.
pub fn new_duel(seed: u64) -> GameSession {
    let player =
        |id| Avatar::with_pool(AvatarId::new(id), Pool::standard()).add_skill(SkillKind::Illusion);
    battle(player(1), player(2), seed).with_strategy_power_rules(StrategyPowerRules {
        initial: 0,
        max: 10 * STRATEGY_POWER_SCALE,
        illusion_cost: 4 * STRATEGY_POWER_SCALE,
        turn_start_recovery: 0,
        turn_end_recovery: STRATEGY_POWER_SCALE,
    })
}

/// Win immediately if possible. Otherwise cast Illusion whenever legal, then reconsider the hand.
pub fn teacher_action(session: &GameSession) -> Option<Action> {
    let WaitingFor::AvatarAction { avatar_id } = session.state() else {
        return None;
    };
    if session.has_game_ended() {
        return None;
    }
    let view = session.visible_state_for_avatar(avatar_id)?;
    let hand_size = view.hand().cards().len();
    let ordinary = HardAi::choose_action(view);
    if matches!(&ordinary, Action::PlayCards { cards, .. } if cards.len() == hand_size) {
        return Some(ordinary);
    }
    Some(legal_illusion(session, avatar_id).unwrap_or(ordinary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        history::public_action_history,
        policy::{ILLUSION, LegalPolicyActions, PASS, policy_action_id},
    };
    use cards3k_rs::{DEFAULT_BATTLE_DRAW_COUNT, Event};

    #[test]
    fn teacher_takes_a_winning_play_even_with_a_legal_cast() {
        use cards3k_rs::{Card, Rank, Suit};
        let first = AvatarId::new(1);
        let pair =
            [Suit::Hearts, Suit::Clubs].map(|suit| Card::new_standard(suit, Rank::Ace).unwrap());
        let mut game = battle(
            Avatar::with_pool(first, Pool::from_cards(pair.to_vec()))
                .add_skill(SkillKind::Illusion),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
            17,
        );
        game.next_events(Action::Continue);
        assert!(legal_illusion(&game, first).is_some());
        let play = teacher_action(&game).unwrap();
        assert!(matches!(&play, Action::PlayCards { cards, .. } if cards.len() == 2));
        game.next_events(play);
        assert!(game.has_game_ended());
    }

    #[test]
    fn teacher_completes_random_games_with_illusion() {
        const GAMES: usize = 1024;
        // At most 39 plays, each non-final play can be followed by one pass.
        const MAX_TURNS: usize = (2 * DEFAULT_BATTLE_DRAW_COUNT - 1) * 2 - 1;
        const MAX_CASTS: usize = (MAX_TURNS - 1) / 4;
        let (mut wins, mut plays, mut passes, mut casts, mut wild_plays) = (0, 0, 0, 0, 0);
        for _ in 0..GAMES {
            let seed = rand::random();
            let mut game = training_game(seed);
            for player in game.avatars() {
                assert!(player.skill(SkillKind::Illusion).is_some());
                assert_eq!(player.hand().cards().len(), DEFAULT_BATTLE_DRAW_COUNT);
            }
            let mut decisions = 0;
            while let Some(action) = teacher_action(&game) {
                decisions += 1;
                assert!(decisions <= MAX_TURNS + MAX_CASTS, "seed {seed}");
                let id = policy_action_id(&game, &action)
                    .expect("teacher must choose a fixed policy ID");
                let choices = LegalPolicyActions::new(&game);
                let action = choices
                    .get(id)
                    .unwrap_or_else(|| panic!("seed {seed}, missing teacher label {id}"))
                    .clone();
                assert_eq!(policy_action_id(&game, &action), Some(id), "seed {seed}");
                match &action {
                    Action::PlayCards { cards, .. } => {
                        assert!(id >= 2);
                        plays += 1;
                        wild_plays += usize::from(cards.iter().any(|card| card.is_wildcard()));
                    }
                    Action::Pass { .. } => {
                        assert_eq!(id, PASS);
                        passes += 1;
                    }
                    Action::UseSkill {
                        skill: SkillKind::Illusion,
                        ..
                    } => {
                        assert_eq!(id, ILLUSION);
                        casts += 1;
                    }
                    _ => unreachable!(),
                }
                let events = game.next_events(action);
                assert!(
                    !events
                        .iter()
                        .any(|e| matches!(e, Event::ActionRejected { .. })),
                    "seed {seed}"
                );
            }
            let winner = game
                .event_history()
                .iter()
                .find_map(|event| match event {
                    Event::GameEnded { winner } => Some(*winner),
                    _ => None,
                })
                .expect("completed game must identify the winner");
            wins += usize::from(winner == AvatarId::new(1));
            assert_eq!(
                public_action_history(AvatarId::new(1), game.event_history()).len(),
                decisions,
                "seed {seed}"
            );
        }
        assert!(plays > 0 && passes > 0 && casts > 0 && wild_plays > 0);
        println!(
            "{GAMES} completed games: {wins} first-player wins, {plays} plays ({wild_plays} with wildcards), {passes} passes, {casts} Illusion casts"
        );
    }
}
