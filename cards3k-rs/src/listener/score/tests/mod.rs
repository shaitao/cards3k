mod base;
mod effects;

use super::{ScoreConfig, ScoreEffects};
use crate::{Avatar, AvatarId, Card, GameSession, Pattern, Pool, Rank, Suit};

fn test_session(score_config: ScoreConfig) -> GameSession {
    GameSession::new_with_seed_and_initial_draw_count_and_score_config(
        [
            Avatar::with_pool(AvatarId::new(1), Pool::new()),
            Avatar::with_pool(AvatarId::new(2), Pool::new()),
        ],
        0,
        0,
        score_config,
    )
}

fn test_session_with_player_effects(
    score_config: ScoreConfig,
    score_effects: ScoreEffects,
) -> GameSession {
    let mut session = test_session(score_config);
    session
        .avatar_mut(AvatarId::new(1))
        .expect("player")
        .set_score_effects(score_effects);
    session
}

fn scoring_patterns() -> Vec<Pattern> {
    vec![
        Pattern::new_airplane(vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
            standard(Suit::Clubs, Rank::Five),
            standard(Suit::Diamonds, Rank::Five),
            standard(Suit::Hearts, Rank::Five),
        ])
        .expect("airplane"),
        Pattern::new_pair_sequence(vec![
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Diamonds, Rank::Eight),
            standard(Suit::Clubs, Rank::Nine),
            standard(Suit::Diamonds, Rank::Nine),
        ])
        .expect("pair sequence"),
        Pattern::new_bomb([
            standard(Suit::Clubs, Rank::King),
            standard(Suit::Diamonds, Rank::King),
            standard(Suit::Hearts, Rank::King),
            standard(Suit::Spades, Rank::King),
        ])
        .expect("bomb"),
        Pattern::new_straight(vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
        ])
        .expect("straight"),
    ]
}

fn enemy_cards(count: usize) -> Vec<Card> {
    (0..count)
        .map(|index| {
            let rank = match index % 4 {
                0 => Rank::Three,
                1 => Rank::Four,
                2 => Rank::Five,
                _ => Rank::Six,
            };
            standard(Suit::Spades, rank)
        })
        .collect()
}

fn standard(suit: Suit, rank: Rank) -> Card {
    Card::new_standard(suit, rank).expect("standard card")
}

fn bomb(rank: Rank) -> Pattern {
    Pattern::new_bomb([
        standard(Suit::Clubs, rank),
        standard(Suit::Diamonds, rank),
        standard(Suit::Hearts, rank),
        standard(Suit::Spades, rank),
    ])
    .expect("bomb")
}
