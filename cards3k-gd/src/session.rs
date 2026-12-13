use crate::battle::{BattleSetup, standard_battle, tutorial_battle_1, tutorial_battle_2};
use crate::gd_convert::{
    action_from_dictionary, action_to_dictionary, avatar_to_dictionary, card_to_gd,
    events_to_array, id_to_i64, invalid_action_dictionary, invalid_avatar_dictionary,
    invalid_pattern_dictionary, optional_skill_from_dictionary, optional_skill_from_id,
    pattern_to_dictionary, reject_reason_type,
};
use crate::player::grant_settlement_money;
use cards3k_rs::{
    Action, AvatarId, Card, GameSession, HardAi, Pattern, SCORE_SCALE, STRATEGY_POWER_SCALE,
    ScoreRank, ScoreResult, SimpleAi, best_pattern, check_pattern, score_session,
};

use crate::{CharacterKindValue, GdCard};

use godot::builtin::{Array, GString, VarDictionary};
use godot::prelude::*;
#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct GdGameSession {
    session: Option<GameSession>,
    player_avatar_id: i64,
    opponent_avatar_id: i64,
    player_character_kind: CharacterKindValue,
    opponent_character_kind: CharacterKindValue,
    settlement_money_granted: bool,
    #[cfg(feature = "model-duels")]
    model: Option<crate::model_duel::ModelOpponent>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for GdGameSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            session: None,
            player_avatar_id: 0,
            opponent_avatar_id: 0,
            player_character_kind: CharacterKindValue::ZhangJue,
            opponent_character_kind: CharacterKindValue::NanhuaImmortal,
            settlement_money_granted: false,
            #[cfg(feature = "model-duels")]
            model: None,
            base,
        }
    }
}

#[godot_api]
impl GdGameSession {
    #[constant]
    pub const AI_DIFFICULTY_HARD: i64 = 0;
    #[constant]
    pub const AI_DIFFICULTY_SIMPLE: i64 = 1;

    #[constant]
    pub const MODEL_PPO: i64 = 2;
    #[constant]
    pub const MODEL_GRPO: i64 = 3;
    #[constant]
    pub const MODEL_GSPO: i64 = 4;
    #[constant]
    pub const MODEL_GRPPO: i64 = 5;

    #[func]
    fn model_duels_available() -> bool {
        cfg!(feature = "model-duels")
    }

    #[func]
    fn setup_model_duel(&mut self, model: i64, seed: i64) -> bool {
        #[cfg(feature = "model-duels")]
        {
            let session = training::teacher::new_duel(seed as u64);
            let [player_avatar_id, opponent_avatar_id] =
                session.avatars().each_ref().map(|a| a.id());
            let opponent = match crate::model_duel::ModelOpponent::load(model, opponent_avatar_id) {
                Ok(opponent) => opponent,
                Err(error) => {
                    godot_error!("Could not load duel model: {error}");
                    return false;
                }
            };
            self.apply_battle(BattleSetup {
                session,
                player_avatar_id,
                opponent_avatar_id,
                player_kind: CharacterKindValue::ZhangJue,
                opponent_kind: CharacterKindValue::NanhuaImmortal,
            });
            self.model = Some(opponent);
            true
        }
        #[cfg(not(feature = "model-duels"))]
        {
            let _ = (model, seed);
            false
        }
    }

    #[func]
    fn setup_battle(&mut self, seed: i64) {
        self.apply_battle(standard_battle(
            CharacterKindValue::NanhuaImmortal,
            seed as u64,
        ));
    }

    #[func]
    fn setup_standard_battle(&mut self, opponent_kind: i64, seed: i64) {
        let Ok(opponent_kind) = CharacterKindValue::try_from(opponent_kind) else {
            godot_error!("Invalid opponent avatar kind: {}", opponent_kind);
            return;
        };

        self.apply_battle(standard_battle(opponent_kind, seed as u64));
    }

    #[func]
    fn setup_tutorial_battle_1(&mut self) {
        self.apply_battle(tutorial_battle_1());
    }

    #[func]
    fn setup_tutorial_battle_2(&mut self) {
        self.apply_battle(tutorial_battle_2());
    }

    #[func]
    fn next(&mut self, input: VarDictionary) -> Array<VarDictionary> {
        let action = match self.action_from_input(&input) {
            Ok(action) => action,
            Err(error) => return single_event_array(error),
        };
        let Some(session) = self.session.as_mut() else {
            return Array::<VarDictionary>::new();
        };

        let events = session.next_events(action);
        #[cfg(feature = "model-duels")]
        if let Some(model) = &mut self.model {
            model.observe(session, &events);
        }
        events_to_array(&events)
    }

    #[func]
    fn has_session(&self) -> bool {
        self.session.is_some()
    }

    #[func]
    fn player_avatar_id(&self) -> i64 {
        self.player_avatar_id
    }

    #[func]
    fn opponent_avatar_id(&self) -> i64 {
        self.opponent_avatar_id
    }

    #[func]
    fn avatar_view(&self, avatar_id: i64) -> VarDictionary {
        let Some(session) = self.session.as_ref() else {
            return invalid_avatar_dictionary("missing_session");
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return invalid_avatar_dictionary("invalid_avatar_id");
        };
        let avatar_id = AvatarId::new(avatar_id);

        let Some(avatar) = session
            .avatars()
            .iter()
            .find(|avatar| avatar.id() == avatar_id)
        else {
            return invalid_avatar_dictionary("invalid_avatar_id");
        };
        let Some(kind) = self.avatar_kind_for_id(avatar.id()) else {
            return invalid_avatar_dictionary("invalid_avatar_kind");
        };

        avatar_to_dictionary(avatar, kind)
    }

    #[func]
    fn selected_pattern_for_avatar(
        &self,
        avatar_id: i64,
        cards: Array<Gd<GdCard>>,
        skill: i64,
    ) -> VarDictionary {
        let Some(session) = self.session.as_ref() else {
            return invalid_pattern_dictionary("missing_session");
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return invalid_pattern_dictionary("invalid_avatar_id");
        };
        let avatar_id = AvatarId::new(avatar_id);
        let Some(view) = session.visible_state_for_avatar(avatar_id) else {
            return invalid_pattern_dictionary("missing_avatar_view");
        };
        let Ok(cards) = cards_from_hand_gd_cards(view.hand().cards(), &cards) else {
            return invalid_pattern_dictionary("invalid_cards");
        };
        let Ok(skill) = optional_skill_from_id(skill) else {
            return invalid_pattern_dictionary("invalid_skill");
        };

        match check_pattern(session, avatar_id, skill, &cards) {
            Ok(pattern) => pattern_to_dictionary(&pattern),
            Err(reason) => {
                let mut dict = VarDictionary::new();
                dict.set("type", "pattern_checked");
                dict.set("accepted", false);
                dict.set("reason", reject_reason_type(reason));
                dict
            }
        }
    }

    #[func]
    fn check_pattern(&self, avatar_id: i64, cards: Array<Gd<GdCard>>) -> VarDictionary {
        let Some(session) = self.session.as_ref() else {
            return invalid_pattern_dictionary("missing_session");
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return invalid_pattern_dictionary("invalid_avatar_id");
        };
        let avatar_id = AvatarId::new(avatar_id);
        if !session
            .avatars()
            .iter()
            .any(|avatar| avatar.id() == avatar_id)
        {
            return invalid_pattern_dictionary("invalid_avatar_id");
        }
        let Some(avatar) = session
            .avatars()
            .iter()
            .find(|avatar| avatar.id() == avatar_id)
        else {
            return invalid_pattern_dictionary("invalid_avatar_id");
        };
        let Ok(cards) = cards_from_hand_gd_cards(avatar.hand().cards(), &cards) else {
            return invalid_pattern_dictionary("invalid_cards");
        };

        let mut dict = VarDictionary::new();
        dict.set("type", "pattern_checked");

        match check_pattern(session, avatar_id, None, &cards) {
            Ok(pattern) => {
                dict.set("accepted", true);
                dict.set("pattern", &pattern_to_dictionary(&pattern).to_variant());
            }
            Err(reason) => {
                dict.set("accepted", false);
                dict.set("reason", reject_reason_type(reason));
            }
        }

        dict
    }

    #[func]
    fn hint_cards(&self, avatar_id: i64) -> Array<Gd<GdCard>> {
        let Some(session) = self.session.as_ref() else {
            return Array::<Gd<GdCard>>::new();
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return Array::<Gd<GdCard>>::new();
        };
        let Some(view) = session.visible_state_for_avatar(AvatarId::new(avatar_id)) else {
            return Array::<Gd<GdCard>>::new();
        };
        let Some(pattern) = hint_pattern_for_view(view) else {
            return Array::<Gd<GdCard>>::new();
        };

        let mut cards = Array::<Gd<GdCard>>::new();
        for card in pattern.cards() {
            cards.push(&card_to_gd(*card));
        }
        cards
    }

    #[func]
    fn can_pass(&self, avatar_id: i64) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return false;
        };

        session
            .visible_state_for_avatar(AvatarId::new(avatar_id))
            .is_some_and(|view| view.opponent_pattern().is_some())
    }

    #[func]
    fn score_result(&mut self, avatar_id: i64) -> VarDictionary {
        let Some(session) = self.session.as_ref() else {
            return score_unavailable_dictionary("missing_session");
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return score_unavailable_dictionary("invalid_avatar_id");
        };
        let avatar_id = AvatarId::new(avatar_id);

        let Some(score) = score_session(session, avatar_id) else {
            return score_unavailable_dictionary("score_unavailable");
        };

        #[cfg(feature = "model-duels")]
        if self.model.is_some() {
            return score_result_dictionary(&score);
        }
        if id_to_i64(avatar_id.value()) == self.player_avatar_id && !self.settlement_money_granted {
            grant_settlement_money(score.rank);
            self.settlement_money_granted = true;
        }

        score_result_dictionary(&score)
    }

    #[func]
    fn current_score(&self, avatar_id: i64) -> i64 {
        let Some(session) = self.session.as_ref() else {
            return 0;
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return 0;
        };

        session.current_score(AvatarId::new(avatar_id)).unwrap_or(0)
    }

    #[func]
    fn skill_strategy_power_cost(&self, avatar_id: i64, skill_id: i64) -> f64 {
        let Some(session) = self.session.as_ref() else {
            return 0.0;
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return 0.0;
        };
        let Ok(Some(skill)) = optional_skill_from_id(skill_id) else {
            return 0.0;
        };

        session
            .avatar_strategy_power_cost(AvatarId::new(avatar_id), skill)
            .map(strategy_power_units_to_display)
            .unwrap_or(0.0)
    }

    #[func]
    fn ai_action(&self, avatar_id: i64, difficulty: i64) -> VarDictionary {
        let Some(session) = self.session.as_ref() else {
            return invalid_action_dictionary("missing_session");
        };
        let Ok(avatar_id) = u64::try_from(avatar_id) else {
            return invalid_action_dictionary("invalid_avatar_id");
        };
        #[cfg(feature = "model-duels")]
        if let Some(model) = &self.model {
            return match model.choose(session, AvatarId::new(avatar_id)) {
                Some(action) => action_to_dictionary(&action),
                None => invalid_action_dictionary("model_not_waiting_for_action"),
            };
        }
        let Some(view) = session.visible_state_for_avatar(AvatarId::new(avatar_id)) else {
            return invalid_action_dictionary("missing_avatar_view");
        };

        let action = match difficulty {
            Self::AI_DIFFICULTY_SIMPLE => SimpleAi::choose_action(view),
            Self::AI_DIFFICULTY_HARD => HardAi::choose_action(view),
            _ => HardAi::choose_action(view),
        };
        action_to_dictionary(&action)
    }

    fn action_from_input(&self, input: &VarDictionary) -> Result<Action, VarDictionary> {
        if dictionary_type(input).as_deref() != Some("play_cards") {
            return action_from_dictionary(input);
        }

        let Some(session) = self.session.as_ref() else {
            return Err(invalid_action_dictionary("missing_session"));
        };
        let avatar_id = dictionary_i64(input, "avatar_id")?;
        let Ok(avatar_id_u64) = u64::try_from(avatar_id) else {
            return Err(invalid_action_dictionary("invalid_avatar_id"));
        };
        let Some(view) = session.visible_state_for_avatar(AvatarId::new(avatar_id_u64)) else {
            return Err(invalid_action_dictionary("missing_avatar_view"));
        };
        let card_inputs = dictionary_gd_card_array(input, "cards")?;
        let cards = cards_from_hand_gd_cards(view.hand().cards(), &card_inputs)
            .map_err(|_| invalid_action_dictionary("invalid_cards"))?;

        Ok(Action::PlayCards {
            avatar_id: AvatarId::new(avatar_id_u64),
            skill: optional_skill_from_dictionary(input)?,
            cards,
        })
    }

    fn apply_battle(&mut self, battle: BattleSetup) {
        #[cfg(feature = "model-duels")]
        {
            self.model = None;
        }
        self.player_avatar_id = id_to_i64(battle.player_avatar_id.value());
        self.opponent_avatar_id = id_to_i64(battle.opponent_avatar_id.value());
        self.player_character_kind = battle.player_kind;
        self.opponent_character_kind = battle.opponent_kind;
        self.settlement_money_granted = false;
        self.session = Some(battle.session);
    }

    fn avatar_kind_for_id(&self, avatar_id: AvatarId) -> Option<CharacterKindValue> {
        let avatar_id = id_to_i64(avatar_id.value());
        if avatar_id == self.player_avatar_id {
            return Some(self.player_character_kind);
        }
        if avatar_id == self.opponent_avatar_id {
            return Some(self.opponent_character_kind);
        }

        None
    }
}

fn dictionary_type(dict: &VarDictionary) -> Option<String> {
    dict.get_or_nil("type")
        .try_to::<GString>()
        .ok()
        .map(|value| value.to_string())
}

fn dictionary_i64(dict: &VarDictionary, key: &str) -> Result<i64, VarDictionary> {
    dict.get_or_nil(key)
        .try_to_relaxed::<i64>()
        .map_err(|_| invalid_action_dictionary("invalid_integer_field"))
}

fn dictionary_gd_card_array(
    dict: &VarDictionary,
    key: &str,
) -> Result<Array<Gd<GdCard>>, VarDictionary> {
    dict.get_or_nil(key)
        .try_to::<Array<Gd<GdCard>>>()
        .map_err(|_| invalid_action_dictionary("invalid_cards_field"))
}

fn single_event_array(event: VarDictionary) -> Array<VarDictionary> {
    let mut events = Array::<VarDictionary>::new();
    events.push(&event);
    events
}

fn score_result_dictionary(score: &ScoreResult) -> VarDictionary {
    let mut dict = VarDictionary::new();
    dict.set("type", "score_result");
    dict.set("available", true);
    dict.set("rank", score_rank_text(score.rank));
    dict.set("level_index", score.level_index);
    dict.set("bet_multiplier", score.bet_multiplier);
    dict.set(
        "b_score",
        score_units_to_points(score.thresholds.b_score_units),
    );
    dict.set(
        "a_score",
        score_units_to_points(score.thresholds.a_score_units),
    );
    dict.set(
        "s_score",
        score_units_to_points(score.thresholds.s_score_units),
    );
    dict.set("enemy_remain_card_count", score.enemy_remain_card_count);
    dict.set(
        "enemy_remain_score",
        score_units_to_points(score.enemy_remain_score_units),
    );
    dict.set(
        "pattern_score",
        score_units_to_points(score.pattern_score_units),
    );
    dict.set(
        "skill_score",
        score_units_to_points(score.skill_score_units),
    );
    dict.set("rating_score", score.rating_score());
    dict.set("settlement_score", score.settlement_score());
    dict
}

fn score_unavailable_dictionary(reason: &str) -> VarDictionary {
    let mut dict = VarDictionary::new();
    dict.set("type", "score_result");
    dict.set("available", false);
    dict.set("reason", reason);
    dict
}

fn score_rank_text(rank: ScoreRank) -> &'static str {
    match rank {
        ScoreRank::B => "B",
        ScoreRank::A => "A",
        ScoreRank::S => "S",
    }
}

fn score_units_to_points(score_units: i64) -> i64 {
    (score_units + SCORE_SCALE / 2) / SCORE_SCALE
}

fn strategy_power_units_to_display(units: i64) -> f64 {
    units as f64 / STRATEGY_POWER_SCALE as f64
}

fn hint_pattern_for_view(view: cards3k_rs::AvatarVisibleState<'_>) -> Option<Pattern> {
    best_pattern(view.hand().cards(), view.opponent_pattern(), view.amends())
}

fn cards_from_hand_gd_cards(cards: &[Card], gd_cards: &Array<Gd<GdCard>>) -> Result<Vec<Card>, ()> {
    let mut selected = Vec::with_capacity(gd_cards.len());

    for index in 0..gd_cards.len() {
        let gd_card = gd_cards.at(index);
        let card_id = gd_card.bind().rust_card_id();
        let card_id = u64::try_from(card_id).map_err(|_| ())?;
        let Some(card) = cards
            .iter()
            .copied()
            .find(|card| card.id().value() == card_id)
        else {
            return Err(());
        };
        selected.push(card);
    }

    Ok(selected)
}
