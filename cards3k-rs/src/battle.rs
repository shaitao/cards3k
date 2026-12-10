use crate::{Avatar, Event, GameSession, ScoreConfig};

pub const DEFAULT_BATTLE_DRAW_COUNT: usize = 20;

pub fn battle(a: Avatar, b: Avatar, seed: u64) -> GameSession {
    battle_with_draw_count(a, b, seed, DEFAULT_BATTLE_DRAW_COUNT)
}

pub fn battle_with_draw_count(a: Avatar, b: Avatar, seed: u64, draw_count: usize) -> GameSession {
    battle_with_draw_count_and_score_config(a, b, seed, draw_count, ScoreConfig::default())
}

pub fn battle_with_draw_count_and_score_config(
    a: Avatar,
    b: Avatar,
    seed: u64,
    draw_count: usize,
    score_config: ScoreConfig,
) -> GameSession {
    let mut session = GameSession::new_with_seed_and_initial_draw_count_and_score_config(
        [a, b],
        seed,
        draw_count,
        score_config,
    );
    session.push_front_event(Event::GameStarted);
    session
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, AvatarId, Event, Pool, SimpleAi, WaitingFor};

    #[test]
    fn battle_waits_for_game_started_to_deal_cards() {
        let [a, b] = two_avatars();
        let session = battle(a, b, 2026);

        assert!(session.avatars()[0].hand().cards().is_empty());
        assert!(session.avatars()[1].hand().cards().is_empty());
        assert_eq!(session.avatars()[0].pool().len(), 54);
        assert_eq!(session.avatars()[1].pool().len(), 54);
        assert_eq!(session.state(), WaitingFor::None);
        assert!(session.event_history().is_empty());
    }

    #[test]
    fn game_session_drains_events_in_batches() {
        let [a, b] = two_avatars();
        let mut session = battle(a, b, 2026);

        assert!(matches!(
            session.next_events(Action::Continue).as_slice(),
            [
                Event::GameStarted,
                Event::Parallel(events),
                Event::TurnStarted { avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id, .. }),
            ] if matches!(
                events.as_slice(),
                [
                    Event::CardsDealt {
                        avatar_id: first_id,
                        cards: first_cards,
                    },
                    Event::CardsDealt {
                        avatar_id: second_id,
                        cards: second_cards,
                    },
                ] if *first_id == AvatarId::new(1)
                    && first_cards.len() == DEFAULT_BATTLE_DRAW_COUNT
                    && *second_id == AvatarId::new(2)
                    && second_cards.len() == DEFAULT_BATTLE_DRAW_COUNT
            ) && *avatar_id == AvatarId::new(1) && *wait_avatar_id == AvatarId::new(1)
        ));
        assert_eq!(
            session.avatars()[0].hand().cards().len(),
            DEFAULT_BATTLE_DRAW_COUNT
        );
        assert_eq!(
            session.avatars()[0].pool().len(),
            54 - DEFAULT_BATTLE_DRAW_COUNT
        );
        assert_eq!(
            session.avatars()[1].hand().cards().len(),
            DEFAULT_BATTLE_DRAW_COUNT
        );
        assert_eq!(
            session.avatars()[1].pool().len(),
            54 - DEFAULT_BATTLE_DRAW_COUNT
        );

        assert!(matches!(
            session.event_history(),
            [
                Event::GameStarted,
                Event::Parallel(events),
                Event::TurnStarted { avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id, .. }),
            ] if matches!(
                events.as_slice(),
                [
                    Event::CardsDealt { avatar_id: first_id, .. },
                    Event::CardsDealt { avatar_id: second_id, .. },
                ] if *first_id == AvatarId::new(1) && *second_id == AvatarId::new(2)
            ) && *avatar_id == AvatarId::new(1) && *wait_avatar_id == AvatarId::new(1)
        ));
    }

    #[test]
    fn game_session_can_be_auto_driven_until_game_ends() {
        let [a, b] = two_avatars();
        let mut session = battle(a, b, 2026);

        while next_auto(&mut session).is_some() {}

        assert!(session.has_game_ended());
        assert!(matches!(
            session.event_history().last(),
            Some(Event::GameEnded { .. })
        ));
    }

    fn two_avatars() -> [Avatar; 2] {
        [
            Avatar::with_pool(AvatarId::new(1), Pool::standard()),
            Avatar::with_pool(AvatarId::new(2), Pool::standard()),
        ]
    }

    fn next_auto(session: &mut GameSession) -> Option<Vec<Event>> {
        if session.has_game_ended() {
            return None;
        }

        let action = match session.state() {
            WaitingFor::None => Action::Continue,
            WaitingFor::AvatarAction { avatar_id } => {
                let view = session.visible_state_for_avatar(avatar_id)?;
                SimpleAi::choose_action(view)
            }
        };

        Some(session.next_events(action))
    }
}
