use super::super::score_thresholds;
use super::{enemy_cards, scoring_patterns, test_session};
use crate::{
    Action, AvatarId, Event, SCORE_SCALE, ScoreConfig, ScoreRank, ScoreThresholds, score_session,
};

#[test]
fn thresholds_follow_level_index() {
    assert_eq!(
        score_thresholds(2),
        ScoreThresholds {
            b_score_units: 0,
            a_score_units: 6_500,
            s_score_units: 13_000,
        }
    );
    assert_eq!(
        score_thresholds(5),
        ScoreThresholds {
            b_score_units: 0,
            a_score_units: 8_800,
            s_score_units: 17_500,
        }
    );
    assert_eq!(
        ScoreConfig::new(2, SCORE_SCALE).thresholds,
        score_thresholds(2)
    );
}

#[test]
fn score_session_returns_none_before_game_end() {
    let session = test_session(ScoreConfig::default());

    assert_eq!(score_session(&session, AvatarId::new(1)), None);
}

#[test]
fn score_session_returns_none_when_player_loses() {
    let mut session = test_session(ScoreConfig::default());
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(2),
    });
    session.next_events(Action::Continue);

    assert_eq!(score_session(&session, AvatarId::new(1)), None);
}

#[test]
fn score_session_scores_player_win_from_events_and_current_enemy_hand() {
    let mut session = test_session(ScoreConfig::new(0, SCORE_SCALE));
    session
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(10));

    for pattern in scoring_patterns() {
        session.push_back_event(Event::CardsPlayed {
            avatar_id: AvatarId::new(1),
            pattern,
        });
    }
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.rank, ScoreRank::S);
    assert_eq!(result.enemy_remain_card_count, 10);
    assert_eq!(result.enemy_remain_score_units, 4_000);
    assert_eq!(result.pattern_score_units, 6_900);
    assert_eq!(result.rating_score_units, 10_900);
    assert_eq!(result.settlement_score_units, 10_900);
    assert_eq!(result.rating_score(), 109);
    assert_eq!(result.settlement_score(), 109);
}

#[test]
fn bet_multiplier_changes_settlement_but_not_rank() {
    let mut session = test_session(ScoreConfig::new(2, 200));
    session
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(10));

    for pattern in scoring_patterns() {
        session.push_back_event(Event::CardsPlayed {
            avatar_id: AvatarId::new(1),
            pattern,
        });
    }
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.thresholds.a_score_units, 6_500);
    assert_eq!(result.thresholds.s_score_units, 13_000);
    assert_eq!(result.rating_score_units, 10_900);
    assert_eq!(result.rank, ScoreRank::A);
    assert_eq!(result.settlement_score_units, 21_800);
}

#[test]
fn score_session_uses_thresholds_from_config() {
    let mut session = test_session(ScoreConfig::with_thresholds(
        0,
        ScoreThresholds {
            b_score_units: 0,
            a_score_units: 100,
            s_score_units: 300,
        },
        SCORE_SCALE,
    ));
    session
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(1));
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.rating_score_units, 400);
    assert_eq!(result.rank, ScoreRank::S);
}
