use cards3k_rs::{
    Action, Avatar, AvatarId, Card, Event, Pattern, PatternKind, Rank, RejectReason,
    STRATEGY_POWER_SCALE, ScoreEffectType, SkillKind, Suit, WaitingFor,
};
use godot::builtin::{Array, GString, VarDictionary, Variant};
use godot::prelude::*;

use crate::{CharacterKindValue, GdCard, GdSkill};

fn event_to_dictionary(event: &Event) -> VarDictionary {
    let mut dict = VarDictionary::new();

    match event {
        Event::Parallel(events) => {
            dict.set("type", "parallel");
            dict.set("events", &events_to_array(events).to_variant());
        }
        Event::GameStarted => {
            dict.set("type", "game_started");
        }
        Event::CardsDealt { avatar_id, cards } => {
            dict.set("type", "cards_dealt");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("cards", &cards_to_array(cards).to_variant());
        }
        Event::CardTransformed {
            avatar_id,
            from,
            to,
        } => {
            dict.set("type", "card_transformed");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("from", &card_to_gd(*from).to_variant());
            dict.set("to", &card_to_gd(*to).to_variant());
        }
        Event::GameEnded { winner } => {
            dict.set("type", "game_ended");
            dict.set("winner", id_to_i64(winner.value()));
        }
        Event::TurnStarted { avatar_id } => {
            dict.set("type", "turn_started");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
        Event::TurnEnded { avatar_id } => {
            dict.set("type", "turn_ended");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
        Event::Wait(WaitingFor::AvatarAction { avatar_id }) => {
            dict.set("type", "wait");
            dict.set("wait_for", "avatar_action");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
        Event::Wait(WaitingFor::None) => {
            dict.set("type", "wait");
            dict.set("wait_for", "none");
        }
        Event::CardsPlayed { avatar_id, pattern } => {
            dict.set("type", "cards_played");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("pattern", &pattern_to_dictionary(pattern).to_variant());
        }
        Event::ScoreEffectTriggered {
            avatar_id,
            source_id,
            effect_type,
            score_bonus_units,
            multiplier_bonus,
        } => {
            dict.set("type", "score_effect_triggered");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("source_id", *source_id);
            dict.set("effect", score_effect_type_key(*effect_type));
            dict.set(
                "score_bonus",
                *score_bonus_units as f64 / cards3k_rs::SCORE_SCALE as f64,
            );
            dict.set(
                "multiplier_bonus",
                *multiplier_bonus as f64 / cards3k_rs::SCORE_SCALE as f64,
            );
        }
        Event::StrategyPowerChanged {
            avatar_id,
            source_id,
            amount,
        } => {
            dict.set("type", "strategy_power_changed");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("source_id", *source_id);
            dict.set(
                "strategy_power_bonus",
                strategy_power_units_to_display(*amount),
            );
        }
        Event::StrategyPowerCostChanged {
            avatar_id,
            source_id,
            skill,
            coefficient_delta_percent,
        } => {
            dict.set("type", "strategy_power_cost_changed");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("source_id", *source_id);
            set_optional_skill(&mut dict, *skill);
            dict.set(
                "strategy_power_cost_coefficient_delta",
                *coefficient_delta_percent as f64 / 100.0,
            );
        }
        Event::TurnPassed { avatar_id } => {
            dict.set("type", "turn_passed");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
        Event::TurnTimedOut { avatar_id } => {
            dict.set("type", "turn_timed_out");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
        Event::ActionAccepted { action } => {
            dict.set("type", "action_accepted");
            dict.set("action", &action_to_dictionary(action).to_variant());
        }
        Event::ActionRejected { action, reason } => {
            dict.set("type", "action_rejected");
            dict.set("action", &action_to_dictionary(action).to_variant());
            dict.set("reason", reject_reason_type(*reason));
        }
    }

    dict
}

pub(crate) fn card_to_gd(card: Card) -> Gd<GdCard> {
    GdCard::from_values(
        id_to_i64(card.id().value()),
        godot_suit(card),
        godot_rank(card),
    )
}

pub(crate) fn avatar_to_dictionary(avatar: &Avatar, kind: CharacterKindValue) -> VarDictionary {
    let mut dict = VarDictionary::new();
    let strategy_power = avatar.strategy_power();

    dict.set("type", "avatar");
    dict.set("avatar_id", id_to_i64(avatar.id().value()));
    dict.set("kind", character_kind_to_string(kind));
    dict.set(
        "strategy_power",
        strategy_power_units_to_display(strategy_power.current()),
    );
    dict.set(
        "max_strategy_power",
        strategy_power_units_to_display(strategy_power.max()),
    );
    dict.set("skills", &skills_to_array(avatar).to_variant());

    dict
}

fn strategy_power_units_to_display(units: i64) -> f64 {
    units as f64 / STRATEGY_POWER_SCALE as f64
}

pub(crate) fn invalid_action_dictionary(reason: &str) -> VarDictionary {
    error_dictionary("invalid_action", reason)
}

pub(crate) fn invalid_pattern_dictionary(reason: &str) -> VarDictionary {
    error_dictionary("invalid_pattern", reason)
}

pub(crate) fn invalid_avatar_dictionary(reason: &str) -> VarDictionary {
    error_dictionary("invalid_avatar", reason)
}

fn error_dictionary(error_type: &str, reason: &str) -> VarDictionary {
    let mut dict = VarDictionary::new();
    dict.set("type", error_type);
    dict.set("reason", reason);
    dict
}

pub(crate) fn action_from_dictionary(dict: &VarDictionary) -> Result<Action, VarDictionary> {
    if dict.is_empty() {
        return Ok(Action::Continue);
    }
    let action_type = dictionary_string(dict, "type")?;

    match action_type.as_str() {
        "continue" => Ok(Action::Continue),
        "pass" => Ok(Action::Pass {
            avatar_id: AvatarId::new(dictionary_id(dict, "avatar_id")?),
        }),
        "timeout" => Ok(Action::Timeout {
            avatar_id: AvatarId::new(dictionary_id(dict, "avatar_id")?),
        }),
        "play_cards" => Err(invalid_action_dictionary("play_cards_requires_cards")),
        "use_skill" => Ok(Action::UseSkill {
            avatar_id: AvatarId::new(dictionary_id(dict, "avatar_id")?),
            skill: required_skill_from_dictionary(dict)?,
        }),
        _ => Err(invalid_action_dictionary("unknown_action_type")),
    }
}

fn cards_to_array(cards: &[Card]) -> Array<Gd<GdCard>> {
    let mut array = Array::<Gd<GdCard>>::new();

    for card in cards {
        array.push(&card_to_gd(*card));
    }

    array
}

pub(crate) fn pattern_to_dictionary(pattern: &Pattern) -> VarDictionary {
    let mut dict = VarDictionary::new();
    dict.set("cards", &cards_to_array(pattern.cards()).to_variant());

    match pattern.kind() {
        PatternKind::Single { rank } => {
            dict.set("type", "single");
            dict.set("rank", godot_rank_from_rank(*rank));
        }
        PatternKind::Pair { rank } => {
            dict.set("type", "pair");
            dict.set("rank", godot_rank_from_rank(*rank));
        }
        PatternKind::Triple { rank } => {
            dict.set("type", "triple");
            dict.set("rank", godot_rank_from_rank(*rank));
        }
        PatternKind::ThreeWithOne {
            triple_rank,
            single_rank,
        } => {
            dict.set("type", "three_with_one");
            dict.set("triple_rank", godot_rank_from_rank(*triple_rank));
            dict.set("single_rank", godot_rank_from_rank(*single_rank));
        }
        PatternKind::ThreeWithPair {
            triple_rank,
            pair_rank,
        } => {
            dict.set("type", "three_with_pair");
            dict.set("triple_rank", godot_rank_from_rank(*triple_rank));
            dict.set("pair_rank", godot_rank_from_rank(*pair_rank));
        }
        PatternKind::Straight { ranks } => {
            dict.set("type", "straight");
            dict.set("ranks", &ranks_to_array(ranks).to_variant());
        }
        PatternKind::PairSequence { ranks } => {
            dict.set("type", "pair_sequence");
            dict.set("ranks", &ranks_to_array(ranks).to_variant());
        }
        PatternKind::Airplane {
            triple_ranks,
            single_ranks,
            pair_ranks,
        } => {
            dict.set("type", "airplane");
            dict.set("triple_ranks", &ranks_to_array(triple_ranks).to_variant());
            dict.set("single_ranks", &ranks_to_array(single_ranks).to_variant());
            dict.set("pair_ranks", &ranks_to_array(pair_ranks).to_variant());
        }
        PatternKind::Bomb { rank } => {
            dict.set("type", "bomb");
            dict.set("rank", godot_rank_from_rank(*rank));
        }
        PatternKind::JokerBomb => {
            dict.set("type", "joker_bomb");
        }
    }

    dict
}

pub(crate) fn reject_reason_type(reason: RejectReason) -> &'static str {
    match reason {
        RejectReason::NotWaitingForAction => "not_waiting_for_action",
        RejectReason::GameAlreadyEnded => "game_already_ended",
        RejectReason::NotCurrentPlayer => "not_current_player",
        RejectReason::WaitingForAvatarAction => "waiting_for_avatar_action",
        RejectReason::PlayerHasNoAvatar => "player_has_no_avatar",
        RejectReason::PlayerHasNoSkill => "player_has_no_skill",
        RejectReason::CardsNotInHand => "cards_not_in_hand",
        RejectReason::PatternCannotBeatOpponent => "pattern_cannot_beat_opponent",
        RejectReason::CannotPassWithoutOpponentPattern => "cannot_pass_without_opponent_pattern",
        RejectReason::UnrecognizedPattern => "unrecognized_pattern",
        RejectReason::SkillHasNoTarget => "skill_has_no_target",
        RejectReason::InsufficientStrategyPower => "insufficient_strategy_power",
    }
}

fn score_effect_type_key(effect_type: ScoreEffectType) -> &'static str {
    match effect_type {
        ScoreEffectType::SuitPatternBonus {
            suit: Suit::Diamonds,
        } => "diamond_pattern_bonus",
        ScoreEffectType::SuitPatternBonus { suit: Suit::Spades } => "spade_pattern_bonus",
        ScoreEffectType::SuitPatternBonus { suit: Suit::Hearts } => "heart_pattern_bonus",
        ScoreEffectType::SuitPatternBonus { suit: Suit::Clubs } => "club_pattern_bonus",
        ScoreEffectType::SuitPatternBonus { .. } => "suit_pattern_bonus",
        ScoreEffectType::AcePatternMultiplier => "ace_pattern_multiplier",
        ScoreEffectType::LowRankPatternBonus => "low_rank_pattern_bonus",
        ScoreEffectType::HighRankPatternBonus => "high_rank_pattern_bonus",
        ScoreEffectType::PairBonus => "pair_bonus",
        ScoreEffectType::TripleFamilyBonus => "triple_family_bonus",
        ScoreEffectType::StraightBonus => "straight_bonus",
        ScoreEffectType::PairSequenceBonus => "pair_sequence_bonus",
        ScoreEffectType::AirplaneBonus => "airplane_bonus",
        ScoreEffectType::SuppressBonus => "suppress_bonus",
        ScoreEffectType::FirstSuppressBonus => "first_suppress_bonus",
        ScoreEffectType::ChaseLargeEnemyHandBonus => "chase_large_enemy_hand_bonus",
        ScoreEffectType::HeartPairBonus => "heart_pair_bonus",
        ScoreEffectType::SettlementScoreMultiplier120 => "settlement_score_multiplier_120",
        ScoreEffectType::EnemyRemainScoreMultiplier150 => "enemy_remain_score_multiplier_150",
        ScoreEffectType::RescueRatingMultiplier140 => "rescue_rating_multiplier_140",
        ScoreEffectType::WildcardPatternBonus => "wildcard_pattern_bonus",
        ScoreEffectType::AirplaneWingBonus => "airplane_wing_bonus",
        ScoreEffectType::TwinStrandSwords => "twin_strand_swords",
        ScoreEffectType::PrecisionSuppressBonus => "precision_suppress_bonus",
        ScoreEffectType::FinalSequenceWinBonus => "final_sequence_win_bonus",
        ScoreEffectType::FirstEachPatternKindBonus => "first_each_pattern_kind_bonus",
        ScoreEffectType::LongPairSequenceBonus => "long_pair_sequence_bonus",
        ScoreEffectType::LongStraightBonus => "long_straight_bonus",
        ScoreEffectType::ZhangbaSnakeSpearBonus => "zhangba_snake_spear_bonus",
        ScoreEffectType::YitianStraightBonus => "yitian_straight_bonus",
        ScoreEffectType::RedHareWinBonus => "red_hare_win_bonus",
        ScoreEffectType::FirstBombBonus => "first_bomb_bonus",
        ScoreEffectType::FirstBombBetMultiplierBonus => "first_bomb_bet_multiplier_bonus",
        ScoreEffectType::HighTripleFamilyBonus => "high_triple_family_bonus",
        ScoreEffectType::BombBonus => "bomb_bonus",
        ScoreEffectType::CompleteSequenceSetBonus => "complete_sequence_set_bonus",
        ScoreEffectType::HighSingleSuppressBonus => "high_single_suppress_bonus",
        ScoreEffectType::ContinuousPatternMultiplier => "continuous_pattern_multiplier",
        ScoreEffectType::StraightPatternMultiplier200 => "straight_pattern_multiplier_200",
    }
}

pub(crate) fn id_to_i64(id: u64) -> i64 {
    i64::try_from(id).unwrap_or(i64::MAX)
}

fn godot_suit(card: Card) -> i64 {
    if card.is_wildcard() {
        return GdCard::SUIT_WILDCARD;
    }

    match card.rank() {
        Rank::SmallJoker => GdCard::SUIT_SMALL_JOKER,
        Rank::BigJoker => GdCard::SUIT_BIG_JOKER,
        _ => match card.suit() {
            Suit::Spades => GdCard::SUIT_SPADES,
            Suit::Hearts => GdCard::SUIT_HEARTS,
            Suit::Clubs => GdCard::SUIT_CLUBS,
            Suit::Diamonds => GdCard::SUIT_DIAMONDS,
            Suit::None | Suit::Wildcard => GdCard::SUIT_NONE,
        },
    }
}

fn godot_rank(card: Card) -> i64 {
    godot_rank_from_rank(card.rank())
}

pub(crate) fn events_to_array(events: &[Event]) -> Array<VarDictionary> {
    let mut array = Array::<VarDictionary>::new();

    for event in events {
        array.push(&event_to_dictionary(event));
    }

    array
}

fn dictionary_string(dict: &VarDictionary, key: &str) -> Result<String, VarDictionary> {
    let value = dict.get_or_nil(key);

    if value.is_nil() {
        return Err(invalid_action_dictionary("missing_string_field"));
    }

    value
        .try_to::<GString>()
        .map(|value| value.to_string())
        .map_err(|_| invalid_action_dictionary("invalid_string_field"))
}

fn dictionary_id(dict: &VarDictionary, key: &str) -> Result<u64, VarDictionary> {
    let id = dictionary_i64(dict, key)?;
    u64::try_from(id).map_err(|_| invalid_action_dictionary("negative_id_field"))
}

fn dictionary_i64(dict: &VarDictionary, key: &str) -> Result<i64, VarDictionary> {
    let value = dict.get_or_nil(key);

    if value.is_nil() {
        return Err(invalid_action_dictionary("missing_integer_field"));
    }

    value
        .try_to_relaxed::<i64>()
        .map_err(|_| invalid_action_dictionary("invalid_integer_field"))
}

pub(crate) fn action_to_dictionary(action: &Action) -> VarDictionary {
    let mut dict = VarDictionary::new();

    match action {
        Action::Continue => {
            dict.set("type", "continue");
        }
        Action::PlayCards {
            avatar_id,
            skill,
            cards,
        } => {
            dict.set("type", "play_cards");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            set_optional_skill(&mut dict, *skill);
            dict.set("cards", &cards_to_array(cards).to_variant());
        }
        Action::UseSkill { avatar_id, skill } => {
            dict.set("type", "use_skill");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
            dict.set("skill", skill_to_id(*skill));
        }
        Action::Pass { avatar_id } => {
            dict.set("type", "pass");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
        Action::Timeout { avatar_id } => {
            dict.set("type", "timeout");
            dict.set("avatar_id", id_to_i64(avatar_id.value()));
        }
    }

    dict
}

pub(crate) fn optional_skill_from_dictionary(
    dict: &VarDictionary,
) -> Result<Option<SkillKind>, VarDictionary> {
    let value = dict.get_or_nil("skill");
    if value.is_nil() {
        return Ok(None);
    }

    let id = value
        .try_to_relaxed::<i64>()
        .map_err(|_| invalid_action_dictionary("invalid_skill"))?;

    optional_skill_from_id(id)
}

pub(crate) fn optional_skill_from_id(id: i64) -> Result<Option<SkillKind>, VarDictionary> {
    if id == GdSkill::SKILL_NONE {
        return Ok(None);
    }

    skill_from_id(id).map(Some)
}

fn required_skill_from_dictionary(dict: &VarDictionary) -> Result<SkillKind, VarDictionary> {
    let value = dict.get_or_nil("skill");
    if value.is_nil() {
        return Err(invalid_action_dictionary("missing_skill"));
    }

    let id = value
        .try_to_relaxed::<i64>()
        .map_err(|_| invalid_action_dictionary("invalid_skill"))?;

    skill_from_id(id)
}

fn set_optional_skill(dict: &mut VarDictionary, skill: Option<SkillKind>) {
    match skill {
        None => dict.set("skill", &Variant::nil()),
        Some(skill) => dict.set("skill", skill_to_id(skill)),
    }
}

fn skill_to_id(skill: SkillKind) -> i64 {
    match skill {
        SkillKind::Illusion => GdSkill::SKILL_ILLUSION,
    }
}

fn skills_to_array(avatar: &Avatar) -> Array<Gd<GdSkill>> {
    let mut array = Array::<Gd<GdSkill>>::new();

    for skill in avatar.skills().values() {
        array.push(&skill_to_gd(skill.kind()));
    }

    array
}

fn skill_to_gd(kind: SkillKind) -> Gd<GdSkill> {
    GdSkill::from_values(skill_to_id(kind), kind.id())
}

fn skill_from_id(id: i64) -> Result<SkillKind, VarDictionary> {
    match id {
        GdSkill::SKILL_ILLUSION => Ok(SkillKind::Illusion),
        _ => Err(invalid_action_dictionary("unknown_skill")),
    }
}

fn character_kind_to_string(kind: CharacterKindValue) -> &'static str {
    kind.kind_name()
}

fn ranks_to_array(ranks: &[Rank]) -> Array<i64> {
    let mut array = Array::<i64>::new();

    for rank in ranks {
        array.push(godot_rank_from_rank(*rank));
    }

    array
}

fn godot_rank_from_rank(rank: Rank) -> i64 {
    match rank {
        Rank::Ace => GdCard::RANK_ACE,
        Rank::Two => GdCard::RANK_TWO,
        Rank::Three => GdCard::RANK_THREE,
        Rank::Four => GdCard::RANK_FOUR,
        Rank::Five => GdCard::RANK_FIVE,
        Rank::Six => GdCard::RANK_SIX,
        Rank::Seven => GdCard::RANK_SEVEN,
        Rank::Eight => GdCard::RANK_EIGHT,
        Rank::Nine => GdCard::RANK_NINE,
        Rank::Ten => GdCard::RANK_TEN,
        Rank::Jack => GdCard::RANK_JACK,
        Rank::Queen => GdCard::RANK_QUEEN,
        Rank::King => GdCard::RANK_KING,
        Rank::SmallJoker | Rank::BigJoker => GdCard::RANK_NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_standard_card_to_godot_values() {
        let card = Card::new_standard(Suit::Hearts, Rank::Ace).expect("card");

        assert_eq!(godot_suit(card), GdCard::SUIT_HEARTS);
        assert_eq!(godot_rank(card), GdCard::RANK_ACE);
    }

    #[test]
    fn maps_joker_to_godot_values() {
        let card = Card::new_big_joker();

        assert_eq!(godot_suit(card), GdCard::SUIT_BIG_JOKER);
        assert_eq!(godot_rank(card), GdCard::RANK_NONE);
    }

    #[test]
    fn maps_wildcard_to_godot_values() {
        let card = Card::new_wildcard(Rank::Seven).expect("wildcard");

        assert_eq!(godot_suit(card), GdCard::SUIT_WILDCARD);
        assert_eq!(godot_rank(card), GdCard::RANK_SEVEN);
    }

    #[test]
    #[ignore = "VarDictionary needs a running Godot engine"]
    fn use_skill_action_rejects_missing_skill() {
        let mut dict = VarDictionary::new();
        dict.set("type", "use_skill");
        dict.set("avatar_id", 1);
        dict.set("skill", &Variant::nil());

        let error = match action_from_dictionary(&dict) {
            Ok(_) => panic!("missing skill should reject"),
            Err(error) => error,
        };
        let error_type = error.get_or_nil("type").try_to::<GString>().expect("type");
        assert_eq!(error_type.to_string(), "invalid_action");
    }
}
