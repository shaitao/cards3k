use super::{bomb, enemy_cards, standard, test_session_with_player_effects};
use crate::{
    Action, AvatarId, Card, Event, Pattern, PatternKind, Rank, SCORE_SCALE, ScoreConfig,
    ScoreEffect, ScoreEffectType, ScoreEffects, ScoreRank, ScoreResult, ScoreThresholds, Suit,
    score_session,
};

#[test]
fn score_effects_keep_source_ids() {
    let effects = ScoreEffects::from_effects([
        ScoreEffect::new(5, ScoreEffectType::AcePatternMultiplier),
        ScoreEffect::new(44, ScoreEffectType::StraightPatternMultiplier200),
    ]);
    let entries = effects.iter_effects().collect::<Vec<_>>();

    assert_eq!(entries[0].source_id(), 5);
    assert_eq!(
        entries[0].effect_type(),
        ScoreEffectType::AcePatternMultiplier
    );
    assert_eq!(entries[1].source_id(), 44);
    assert_eq!(
        entries[1].effect_type(),
        ScoreEffectType::StraightPatternMultiplier200
    );
    assert_eq!(effects.count(ScoreEffectType::AcePatternMultiplier), 1);
}

#[test]
fn score_effects_emit_trigger_events_with_source_ids() {
    let mut session = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_effects([ScoreEffect::new(5, ScoreEffectType::AcePatternMultiplier)]),
    );

    let pattern = Pattern::new_straight(vec![
        standard(Suit::Diamonds, Rank::Ten),
        standard(Suit::Clubs, Rank::Jack),
        standard(Suit::Hearts, Rank::Queen),
        standard(Suit::Spades, Rank::King),
        standard(Suit::Hearts, Rank::Ace),
    ])
    .expect("straight");
    session.push_back_event(Event::CardsPlayed {
        avatar_id: AvatarId::new(1),
        pattern,
    });

    let events = session.next_events(Action::Continue);

    assert!(matches!(
        events.as_slice(),
        [
            Event::CardsPlayed { .. },
            Event::ScoreEffectTriggered {
                avatar_id,
                source_id: 5,
                effect_type: ScoreEffectType::AcePatternMultiplier,
                score_bonus_units: 0,
                multiplier_bonus: 50,
            },
        ] if *avatar_id == AvatarId::new(1)
    ));
}

#[test]
fn score_effects_add_fixed_bonus_before_pattern_multiplier() {
    let mut session = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_types([
            ScoreEffectType::SuitPatternBonus {
                suit: Suit::Diamonds,
            },
            ScoreEffectType::StraightBonus,
            ScoreEffectType::AcePatternMultiplier,
        ]),
    );
    session.push_back_event(Event::CardsPlayed {
        avatar_id: AvatarId::new(1),
        pattern: Pattern::new_straight(vec![
            standard(Suit::Diamonds, Rank::Ten),
            standard(Suit::Clubs, Rank::Jack),
            standard(Suit::Hearts, Rank::Queen),
            standard(Suit::Spades, Rank::King),
            standard(Suit::Hearts, Rank::Ace),
        ])
        .expect("straight"),
    });
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.pattern_score_units, 800);
    assert_eq!(result.skill_score_units, 1_150);
    assert_eq!(result.rating_score_units, 1_950);
}

#[test]
fn score_effects_trigger_first_bomb_bonus_once_and_bet_multiplier() {
    let mut session = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_types([
            ScoreEffectType::FirstBombBonus,
            ScoreEffectType::FirstBombBetMultiplierBonus,
        ]),
    );

    for rank in [Rank::King, Rank::Queen] {
        session.push_back_event(Event::CardsPlayed {
            avatar_id: AvatarId::new(1),
            pattern: bomb(rank),
        });
    }
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.pattern_score_units, 4_800);
    assert_eq!(result.skill_score_units, 1_200);
    assert_eq!(result.rating_score_units, 6_000);
    assert_eq!(result.bet_multiplier, 150);
    assert_eq!(result.settlement_score_units, 9_000);
}

#[test]
fn score_effects_can_double_straight_pattern_score() {
    let mut session = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_types([ScoreEffectType::StraightPatternMultiplier200]),
    );
    session.push_back_event(Event::CardsPlayed {
        avatar_id: AvatarId::new(1),
        pattern: Pattern::new_straight(vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
        ])
        .expect("straight"),
    });
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.pattern_score_units, 800);
    assert_eq!(result.skill_score_units, 800);
    assert_eq!(result.rating_score_units, 1_600);
}

#[test]
fn duplicate_pattern_multipliers_add_instead_of_multiply() {
    let duplicate_bronze_swords = score_single_play(
        high_straight(),
        [
            ScoreEffectType::AcePatternMultiplier,
            ScoreEffectType::AcePatternMultiplier,
        ],
    );

    assert_eq!(duplicate_bronze_swords.pattern_score_units, 800);
    assert_eq!(duplicate_bronze_swords.skill_score_units, 800);
    assert_eq!(duplicate_bronze_swords.rating_score_units, 1_600);

    let bronze_sword_and_taiping = score_single_play(
        high_straight(),
        [
            ScoreEffectType::AcePatternMultiplier,
            ScoreEffectType::StraightPatternMultiplier200,
        ],
    );

    assert_eq!(bronze_sword_and_taiping.pattern_score_units, 800);
    assert_eq!(bronze_sword_and_taiping.skill_score_units, 1_200);
    assert_eq!(bronze_sword_and_taiping.rating_score_units, 2_000);
}

#[test]
fn score_effects_can_use_settlement_score_for_rank() {
    let mut session = test_session_with_player_effects(
        ScoreConfig::with_thresholds(
            0,
            ScoreThresholds {
                b_score_units: 0,
                a_score_units: 4_500,
                s_score_units: 10_000,
            },
            SCORE_SCALE,
        ),
        ScoreEffects::from_types([ScoreEffectType::SettlementScoreMultiplier120]),
    );
    session
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(10));
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    let result = score_session(&session, AvatarId::new(1)).expect("score result");

    assert_eq!(result.rating_score_units, 4_000);
    assert_eq!(result.settlement_score_units, 4_800);
    assert_eq!(result.rank, ScoreRank::A);
}

#[test]
fn score_effects_add_final_win_bonuses() {
    let mut session = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_types([
            ScoreEffectType::CompleteSequenceSetBonus,
            ScoreEffectType::RedHareWinBonus,
        ]),
    );
    session
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(8));

    for pattern in [
        Pattern::new_straight(vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Seven),
        ])
        .expect("straight"),
        Pattern::new_pair_sequence(vec![
            standard(Suit::Clubs, Rank::Seven),
            standard(Suit::Diamonds, Rank::Seven),
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Diamonds, Rank::Eight),
            standard(Suit::Clubs, Rank::Nine),
            standard(Suit::Diamonds, Rank::Nine),
        ])
        .expect("pair sequence"),
        Pattern::new_airplane(vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Three),
            standard(Suit::Hearts, Rank::Three),
            standard(Suit::Clubs, Rank::Four),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Four),
        ])
        .expect("airplane"),
    ] {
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

    assert_eq!(result.enemy_remain_score_units, 3_200);
    assert_eq!(result.pattern_score_units, 4_000);
    assert_eq!(result.skill_score_units, 2_500);
    assert_eq!(result.rating_score_units, 9_700);
}

#[test]
fn score_effects_add_rank_and_basic_pattern_bonuses() {
    let low_rank = score_single_play(straight_5(), [ScoreEffectType::LowRankPatternBonus]);
    assert_eq!(low_rank.pattern_score_units, 800);
    assert_eq!(low_rank.skill_score_units, 500);

    let high_rank = score_single_play(
        pair_with_suits(Rank::Ten, Suit::Clubs, Suit::Diamonds),
        [ScoreEffectType::HighRankPatternBonus],
    );
    assert_eq!(high_rank.pattern_score_units, 0);
    assert_eq!(high_rank.skill_score_units, 200);

    let pair = score_single_play(
        pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds),
        [ScoreEffectType::PairBonus],
    );
    assert_eq!(pair.skill_score_units, 200);

    let triple_family = score_single_play(
        three_with_one(Rank::Seven, standard(Suit::Spades, Rank::Nine)),
        [ScoreEffectType::TripleFamilyBonus],
    );
    assert_eq!(triple_family.pattern_score_units, 400);
    assert_eq!(triple_family.skill_score_units, 300);

    let straight = score_single_play(straight_5(), [ScoreEffectType::StraightBonus]);
    assert_eq!(straight.skill_score_units, 400);

    let pair_sequence = score_single_play(pair_sequence_3(), [ScoreEffectType::PairSequenceBonus]);
    assert_eq!(pair_sequence.pattern_score_units, 1_600);
    assert_eq!(pair_sequence.skill_score_units, 400);

    let airplane = score_single_play(airplane_no_wings(), [ScoreEffectType::AirplaneBonus]);
    assert_eq!(airplane.pattern_score_units, 1_600);
    assert_eq!(airplane.skill_score_units, 500);
}

#[test]
fn score_effects_add_contextual_suppress_bonuses() {
    let previous = pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds);
    let current = pair_with_suits(Rank::Eight, Suit::Hearts, Suit::Spades);

    let result = score_single_play_with_context(
        current,
        [
            ScoreEffectType::SuppressBonus,
            ScoreEffectType::FirstSuppressBonus,
            ScoreEffectType::ChaseLargeEnemyHandBonus,
            ScoreEffectType::PrecisionSuppressBonus,
        ],
        Some(previous),
        8,
    );

    assert_eq!(result.pattern_score_units, 0);
    assert_eq!(result.skill_score_units, 1_400);
}

#[test]
fn score_effects_trigger_first_suppress_only_once() {
    let previous = pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds);
    let result = score_plays_with_context(
        [
            pair_with_suits(Rank::Eight, Suit::Hearts, Suit::Spades),
            pair_with_suits(Rank::Nine, Suit::Clubs, Suit::Diamonds),
        ],
        [ScoreEffectType::FirstSuppressBonus],
        Some(previous),
        0,
    );

    assert_eq!(result.skill_score_units, 600);
}

#[test]
fn score_effects_add_special_condition_bonuses() {
    let heart_pair = score_single_play(
        pair_with_suits(Rank::Seven, Suit::Hearts, Suit::Spades),
        [ScoreEffectType::HeartPairBonus],
    );
    assert_eq!(heart_pair.skill_score_units, 300);

    let wildcard = score_single_play(wildcard_single(), [ScoreEffectType::WildcardPatternBonus]);
    assert_eq!(wildcard.skill_score_units, 400);

    let twin_pair = score_single_play(
        pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds),
        [ScoreEffectType::TwinStrandSwords],
    );
    assert_eq!(twin_pair.skill_score_units, 200);

    let twin_pair_sequence =
        score_single_play(pair_sequence_3(), [ScoreEffectType::TwinStrandSwords]);
    assert_eq!(twin_pair_sequence.pattern_score_units, 1_600);
    assert_eq!(twin_pair_sequence.skill_score_units, 300);

    let zhangba = score_single_play(
        three_with_one(Rank::Seven, standard(Suit::Spades, Rank::Nine)),
        [ScoreEffectType::ZhangbaSnakeSpearBonus],
    );
    assert_eq!(zhangba.skill_score_units, 700);

    let yitian = score_single_play(high_straight(), [ScoreEffectType::YitianStraightBonus]);
    assert_eq!(yitian.skill_score_units, 600);

    let high_triple =
        score_single_play(triple(Rank::Jack), [ScoreEffectType::HighTripleFamilyBonus]);
    assert_eq!(high_triple.pattern_score_units, 400);
    assert_eq!(high_triple.skill_score_units, 600);

    let bomb_bonus = score_single_play(bomb(Rank::King), [ScoreEffectType::BombBonus]);
    assert_eq!(bomb_bonus.pattern_score_units, 2_400);
    assert_eq!(bomb_bonus.skill_score_units, 800);

    let high_single = score_single_play_with_context(
        Pattern::new_single(standard(Suit::Hearts, Rank::Ace)),
        [ScoreEffectType::HighSingleSuppressBonus],
        Some(Pattern::new_single(standard(Suit::Clubs, Rank::King))),
        0,
    );
    assert_eq!(high_single.skill_score_units, 800);
}

#[test]
fn score_effects_add_long_and_final_sequence_bonuses() {
    let long_straight = score_single_play(long_straight(), [ScoreEffectType::LongStraightBonus]);
    assert_eq!(long_straight.pattern_score_units, 1_200);
    assert_eq!(long_straight.skill_score_units, 800);

    let long_pair_sequence =
        score_single_play(pair_sequence_4(), [ScoreEffectType::LongPairSequenceBonus]);
    assert_eq!(long_pair_sequence.pattern_score_units, 2_000);
    assert_eq!(long_pair_sequence.skill_score_units, 800);

    let final_sequence = score_single_play(straight_5(), [ScoreEffectType::FinalSequenceWinBonus]);
    assert_eq!(final_sequence.pattern_score_units, 800);
    assert_eq!(final_sequence.skill_score_units, 800);
}

#[test]
fn score_effects_modify_base_scores_and_multipliers() {
    let airplane_wings = score_single_play(
        airplane_with_single_wings(),
        [ScoreEffectType::AirplaneWingBonus],
    );
    assert_eq!(airplane_wings.pattern_score_units, 1_800);
    assert_eq!(airplane_wings.skill_score_units, 0);

    let continuous = score_single_play(
        pair_sequence_3(),
        [ScoreEffectType::ContinuousPatternMultiplier],
    );
    assert_eq!(continuous.pattern_score_units, 1_600);
    assert_eq!(continuous.skill_score_units, 800);

    let mut enemy_remain = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_types([ScoreEffectType::EnemyRemainScoreMultiplier150]),
    );
    enemy_remain
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(10));
    enemy_remain.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    enemy_remain.next_events(Action::Continue);
    let enemy_remain_result = score_session(&enemy_remain, AvatarId::new(1)).expect("score result");
    assert_eq!(enemy_remain_result.enemy_remain_score_units, 6_000);
    assert_eq!(enemy_remain_result.rating_score_units, 6_000);

    let mut rescue = test_session_with_player_effects(
        ScoreConfig::with_thresholds(
            0,
            ScoreThresholds {
                b_score_units: 0,
                a_score_units: 4_000,
                s_score_units: 6_000,
            },
            SCORE_SCALE,
        ),
        ScoreEffects::from_types([ScoreEffectType::RescueRatingMultiplier140]),
    );
    rescue
        .avatar_mut(AvatarId::new(2))
        .expect("enemy")
        .receive_cards(enemy_cards(10));
    rescue.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    rescue.next_events(Action::Continue);
    let rescue_result = score_session(&rescue, AvatarId::new(1)).expect("score result");
    assert_eq!(rescue_result.rating_score_units, 5_600);
    assert_eq!(rescue_result.rank, ScoreRank::A);
}

#[test]
fn score_effects_track_first_each_pattern_kind_bonus() {
    let result = score_plays(
        [
            pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds),
            pair_with_suits(Rank::Eight, Suit::Hearts, Suit::Spades),
            triple(Rank::Nine),
            straight_5(),
        ],
        [ScoreEffectType::FirstEachPatternKindBonus],
    );

    assert_eq!(result.pattern_score_units, 1_200);
    assert_eq!(result.skill_score_units, 600);
}

fn score_single_play(
    pattern: Pattern,
    effect_types: impl IntoIterator<Item = ScoreEffectType>,
) -> ScoreResult {
    score_single_play_with_context(pattern, effect_types, None, 0)
}

fn score_single_play_with_context(
    pattern: Pattern,
    effect_types: impl IntoIterator<Item = ScoreEffectType>,
    previous_pattern: Option<Pattern>,
    enemy_card_count: usize,
) -> ScoreResult {
    score_plays_with_context([pattern], effect_types, previous_pattern, enemy_card_count)
}

fn score_plays(
    patterns: impl IntoIterator<Item = Pattern>,
    effect_types: impl IntoIterator<Item = ScoreEffectType>,
) -> ScoreResult {
    score_plays_with_context(patterns, effect_types, None, 0)
}

fn score_plays_with_context(
    patterns: impl IntoIterator<Item = Pattern>,
    effect_types: impl IntoIterator<Item = ScoreEffectType>,
    previous_pattern: Option<Pattern>,
    enemy_card_count: usize,
) -> ScoreResult {
    let mut session = test_session_with_player_effects(
        ScoreConfig::default(),
        ScoreEffects::from_types(effect_types),
    );

    if let Some(previous_pattern) = previous_pattern {
        session.mark_avatar_played(AvatarId::new(2), previous_pattern);
    }

    if enemy_card_count > 0 {
        session
            .avatar_mut(AvatarId::new(2))
            .expect("enemy")
            .receive_cards(enemy_cards(enemy_card_count));
    }

    for pattern in patterns {
        session.push_back_event(Event::CardsPlayed {
            avatar_id: AvatarId::new(1),
            pattern,
        });
    }
    session.push_back_event(Event::GameEnded {
        winner: AvatarId::new(1),
    });
    session.next_events(Action::Continue);

    score_session(&session, AvatarId::new(1)).expect("score result")
}

fn pair_with_suits(rank: Rank, first_suit: Suit, second_suit: Suit) -> Pattern {
    Pattern::new_pair([standard(first_suit, rank), standard(second_suit, rank)]).expect("pair")
}

fn triple(rank: Rank) -> Pattern {
    Pattern::new_triple([
        standard(Suit::Clubs, rank),
        standard(Suit::Diamonds, rank),
        standard(Suit::Hearts, rank),
    ])
    .expect("triple")
}

fn three_with_one(triple_rank: Rank, kicker: Card) -> Pattern {
    Pattern::new_three_with_one([
        standard(Suit::Clubs, triple_rank),
        standard(Suit::Diamonds, triple_rank),
        standard(Suit::Hearts, triple_rank),
        kicker,
    ])
    .expect("three with one")
}

fn straight_5() -> Pattern {
    Pattern::new_straight(vec![
        standard(Suit::Clubs, Rank::Three),
        standard(Suit::Diamonds, Rank::Four),
        standard(Suit::Hearts, Rank::Five),
        standard(Suit::Spades, Rank::Six),
        standard(Suit::Clubs, Rank::Seven),
    ])
    .expect("straight")
}

fn long_straight() -> Pattern {
    Pattern::new_straight(vec![
        standard(Suit::Clubs, Rank::Three),
        standard(Suit::Diamonds, Rank::Four),
        standard(Suit::Hearts, Rank::Five),
        standard(Suit::Spades, Rank::Six),
        standard(Suit::Clubs, Rank::Seven),
        standard(Suit::Diamonds, Rank::Eight),
        standard(Suit::Hearts, Rank::Nine),
    ])
    .expect("long straight")
}

fn high_straight() -> Pattern {
    Pattern::new_straight(vec![
        standard(Suit::Diamonds, Rank::Ten),
        standard(Suit::Clubs, Rank::Jack),
        standard(Suit::Hearts, Rank::Queen),
        standard(Suit::Spades, Rank::King),
        standard(Suit::Hearts, Rank::Ace),
    ])
    .expect("high straight")
}

fn pair_sequence_3() -> Pattern {
    Pattern::new_pair_sequence(vec![
        standard(Suit::Clubs, Rank::Seven),
        standard(Suit::Diamonds, Rank::Seven),
        standard(Suit::Clubs, Rank::Eight),
        standard(Suit::Diamonds, Rank::Eight),
        standard(Suit::Clubs, Rank::Nine),
        standard(Suit::Diamonds, Rank::Nine),
    ])
    .expect("pair sequence")
}

fn pair_sequence_4() -> Pattern {
    Pattern::new_pair_sequence(vec![
        standard(Suit::Clubs, Rank::Three),
        standard(Suit::Diamonds, Rank::Three),
        standard(Suit::Clubs, Rank::Four),
        standard(Suit::Diamonds, Rank::Four),
        standard(Suit::Clubs, Rank::Five),
        standard(Suit::Diamonds, Rank::Five),
        standard(Suit::Clubs, Rank::Six),
        standard(Suit::Diamonds, Rank::Six),
    ])
    .expect("long pair sequence")
}

fn airplane_no_wings() -> Pattern {
    Pattern::new_airplane(vec![
        standard(Suit::Clubs, Rank::Three),
        standard(Suit::Diamonds, Rank::Three),
        standard(Suit::Hearts, Rank::Three),
        standard(Suit::Clubs, Rank::Four),
        standard(Suit::Diamonds, Rank::Four),
        standard(Suit::Hearts, Rank::Four),
    ])
    .expect("airplane")
}

fn airplane_with_single_wings() -> Pattern {
    Pattern::new_airplane(vec![
        standard(Suit::Clubs, Rank::Three),
        standard(Suit::Diamonds, Rank::Three),
        standard(Suit::Hearts, Rank::Three),
        standard(Suit::Clubs, Rank::Four),
        standard(Suit::Diamonds, Rank::Four),
        standard(Suit::Hearts, Rank::Four),
        standard(Suit::Clubs, Rank::Seven),
        standard(Suit::Diamonds, Rank::Eight),
    ])
    .expect("airplane with single wings")
}

fn wildcard_single() -> Pattern {
    Pattern::from_parts(
        PatternKind::Single { rank: Rank::Three },
        vec![Card::new_wildcard(Rank::Three).expect("wildcard")],
    )
}
