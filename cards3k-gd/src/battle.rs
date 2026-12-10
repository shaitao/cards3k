use cards3k_rs::{
    Amends, Avatar, AvatarId, Card, Event, GameSession, Pool, Rank, ScoreEffect, ScoreEffects,
    SkillKind, StrategyPowerCostEffect, StrategyPowerCostEffects, StrategyPowerEffect,
    StrategyPowerEffects, Suit, battle,
};

use crate::{Character, CharacterKindValue, EquipmentKindValue, with_player_state};

const PLAYER_AVATAR_ID: AvatarId = AvatarId::new(1);
const OPPONENT_AVATAR_ID: AvatarId = AvatarId::new(2);

pub(crate) struct BattleSetup {
    pub(crate) session: GameSession,
    pub(crate) player_avatar_id: AvatarId,
    pub(crate) opponent_avatar_id: AvatarId,
    pub(crate) player_kind: CharacterKindValue,
    pub(crate) opponent_kind: CharacterKindValue,
}

pub(crate) fn tutorial_battle_1() -> BattleSetup {
    let mut battle = tutorial_battle_base();
    if let Some(avatar) = battle.session.avatar_mut(battle.player_avatar_id) {
        avatar.remove_skill_mut(SkillKind::Illusion);
    }
    battle
}

fn tutorial_battle_base() -> BattleSetup {
    let opponent_cards = vec![
        Card::new(Suit::None, Rank::SmallJoker).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Two).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Two).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Ace).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Ace).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::Ace).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Queen).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Queen).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Ten).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Ten).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::Ten).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Nine).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Eight).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Six).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Six).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::Six).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Five).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Five).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::Five).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Four).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Three).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Three).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::Three).expect("tutorial card"),
    ];
    let player_cards = vec![
        Card::new(Suit::None, Rank::BigJoker).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Two).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Ace).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::King).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::King).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::King).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Queen).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Jack).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Jack).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Nine).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Eight).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Eight).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Seven).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Six).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Four).expect("tutorial card"),
        Card::new(Suit::Hearts, Rank::Four).expect("tutorial card"),
        Card::new(Suit::Clubs, Rank::Four).expect("tutorial card"),
        Card::new(Suit::Spades, Rank::Three).expect("tutorial card"),
    ];
    let player_avatar_id = PLAYER_AVATAR_ID;
    let opponent_avatar_id = OPPONENT_AVATAR_ID;
    let player_character = current_player_character();
    let player = player_avatar_with_pool(
        player_avatar_id,
        &player_character,
        Pool::from_cards(player_cards.clone()),
    );
    let opponent = avatar_with_pool(
        opponent_avatar_id,
        CharacterKindValue::NanhuaImmortal,
        Pool::from_cards(opponent_cards.clone()),
    );
    let mut session = GameSession::new_with_seed_and_initial_draw_count([player, opponent], 0, 0);

    session.push_front_event(Event::TurnStarted {
        avatar_id: opponent_avatar_id,
    });
    session.push_front_event(Event::Parallel(vec![
        Event::CardsDealt {
            avatar_id: opponent_avatar_id,
            cards: opponent_cards,
        },
        Event::CardsDealt {
            avatar_id: player_avatar_id,
            cards: player_cards,
        },
    ]));
    BattleSetup {
        session,
        player_avatar_id,
        opponent_avatar_id,
        player_kind: player_character.kind(),
        opponent_kind: CharacterKindValue::NanhuaImmortal,
    }
}

pub(crate) fn tutorial_battle_2() -> BattleSetup {
    tutorial_battle_base()
}

pub(crate) fn standard_battle(opponent_kind: CharacterKindValue, seed: u64) -> BattleSetup {
    let player_character = current_player_character();
    let player_kind = player_character.kind();
    let player_avatar_id = PLAYER_AVATAR_ID;
    let opponent_avatar_id = OPPONENT_AVATAR_ID;
    let player = player_avatar_with_pool(player_avatar_id, &player_character, Pool::standard());
    let opponent = avatar_with_pool(opponent_avatar_id, opponent_kind, Pool::standard());
    let session = battle(player, opponent, seed);

    BattleSetup {
        session,
        player_avatar_id,
        opponent_avatar_id,
        player_kind,
        opponent_kind,
    }
}

fn avatar_with_pool(id: AvatarId, kind: CharacterKindValue, pool: Pool) -> Avatar {
    match kind {
        CharacterKindValue::ZhangJue => Avatar::with_pool(id, pool).add_skill(SkillKind::Illusion),
        _ => Avatar::with_pool(id, pool),
    }
}

fn current_player_character() -> Character {
    with_player_state(|state| {
        state
            .current_character()
            .cloned()
            .expect("current character must be owned")
    })
}

fn player_avatar_with_pool(id: AvatarId, character: &Character, pool: Pool) -> Avatar {
    let mut avatar = avatar_with_pool(id, character.kind(), pool);
    avatar.set_score_effects(character_score_effects(character));
    avatar.set_amends(character_rule_amends(character));
    avatar.set_strategy_power_effects(character_strategy_power_effects(character));
    avatar.set_strategy_power_cost_effects(character_strategy_power_cost_effects(character));
    avatar
}

fn character_score_effects(character: &Character) -> ScoreEffects {
    ScoreEffects::from_effects(
        character
            .equipment_slots()
            .into_iter()
            .filter_map(equipment_score_effect),
    )
}

fn equipment_score_effect(equipment: Option<EquipmentKindValue>) -> Option<ScoreEffect> {
    let equipment = equipment?;
    let effect_type = equipment.score_effect()?;
    Some(ScoreEffect::new(equipment.id(), effect_type))
}

fn character_rule_amends(character: &Character) -> Amends {
    Amends::from_types(
        character
            .equipment_slots()
            .into_iter()
            .filter_map(equipment_rule_amend),
    )
}

fn equipment_rule_amend(equipment: Option<EquipmentKindValue>) -> Option<cards3k_rs::AmendType> {
    equipment.and_then(EquipmentKindValue::rule_amend)
}

fn character_strategy_power_effects(character: &Character) -> StrategyPowerEffects {
    StrategyPowerEffects::from_effects(
        character
            .equipment_slots()
            .into_iter()
            .filter_map(equipment_strategy_power_effect),
    )
}

fn equipment_strategy_power_effect(
    equipment: Option<EquipmentKindValue>,
) -> Option<StrategyPowerEffect> {
    let equipment = equipment?;
    let effect_type = equipment.strategy_power_effect()?;
    Some(StrategyPowerEffect::new(equipment.id(), effect_type))
}

fn character_strategy_power_cost_effects(character: &Character) -> StrategyPowerCostEffects {
    StrategyPowerCostEffects::from_effects(
        character
            .equipment_slots()
            .into_iter()
            .filter_map(equipment_strategy_power_cost_effect),
    )
}

fn equipment_strategy_power_cost_effect(
    equipment: Option<EquipmentKindValue>,
) -> Option<StrategyPowerCostEffect> {
    let equipment = equipment?;
    let effect_type = equipment.strategy_power_cost_effect()?;
    Some(StrategyPowerCostEffect::new(equipment.id(), effect_type))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cards3k_rs::{Action, HardAi, SimpleAi, WaitingFor};

    #[test]
    fn tutorial_battle_1_deals_scripted_hands_and_starts_with_nanhua() {
        let battle = tutorial_battle_1();
        let player_id = battle.player_avatar_id;
        let opponent_id = battle.opponent_avatar_id;
        let mut session = battle.session;

        assert!(session.avatars()[0].hand().cards().is_empty());
        assert!(session.avatars()[1].hand().cards().is_empty());

        assert!(matches!(
            session.next_events(Action::Continue).as_slice(),
            [
                Event::Parallel(events),
                Event::TurnStarted { avatar_id },
                Event::Wait(WaitingFor::AvatarAction { avatar_id: wait_avatar_id }),
            ] if matches!(
                events.as_slice(),
                [
                    Event::CardsDealt {
                        avatar_id: dealt_opponent_id,
                        cards: opponent_cards,
                    },
                    Event::CardsDealt {
                        avatar_id: dealt_player_id,
                        cards: player_cards,
                    },
                ] if *dealt_opponent_id == opponent_id
                    && scripted_opponent_rank_count(opponent_cards)
                    && *dealt_player_id == player_id
                    && scripted_player_rank_count(player_cards)
            ) && *avatar_id == opponent_id && *wait_avatar_id == opponent_id
        ));

        assert_eq!(
            session.state(),
            WaitingFor::AvatarAction {
                avatar_id: opponent_id
            }
        );
        assert!(scripted_player_rank_count(
            session.avatars()[0].hand().cards()
        ));
        assert!(scripted_opponent_rank_count(
            session.avatars()[1].hand().cards()
        ));
    }

    #[test]
    fn tutorial_battle_2_adds_illusion_to_zhang_jue() {
        let battle = tutorial_battle_2();
        let session = battle.session;

        assert!(session.avatars()[0].skill(SkillKind::Illusion).is_some());
        assert!(session.avatars()[1].skill(SkillKind::Illusion).is_none());
    }

    #[test]
    fn tutorial_battle_1_hard_nanhua_beats_simple_zhangjue() {
        let battle = tutorial_battle_1();
        let opponent_id = battle.opponent_avatar_id;
        let mut session = battle.session;

        while !session.has_game_ended() {
            let action = match session.state() {
                WaitingFor::None => Action::Continue,
                WaitingFor::AvatarAction { avatar_id } if avatar_id == opponent_id => {
                    let view = session
                        .visible_state_for_avatar(avatar_id)
                        .expect("opponent view");
                    HardAi::choose_action(view)
                }
                WaitingFor::AvatarAction { avatar_id } => {
                    let view = session
                        .visible_state_for_avatar(avatar_id)
                        .expect("player view");
                    SimpleAi::choose_action(view)
                }
            };
            session.next_events(action);
        }

        assert!(matches!(
            session.event_history().last(),
            Some(Event::GameEnded { winner }) if *winner == opponent_id
        ));
    }

    #[test]
    fn standard_battle_uses_current_player_kind_and_requested_opponent_kind() {
        let battle = standard_battle(CharacterKindValue::ZhaoPrivateSoldier, 2026);

        assert_eq!(battle.session.avatars()[0].id(), battle.player_avatar_id);
        assert_eq!(battle.session.avatars()[1].id(), battle.opponent_avatar_id);
        assert_eq!(
            battle.player_kind,
            with_player_state(|state| state.current_character_kind())
        );
        assert_eq!(battle.opponent_kind, CharacterKindValue::ZhaoPrivateSoldier);
    }

    #[test]
    fn refugee_variants_can_be_used_as_opponent_battle_kinds() {
        let battle = standard_battle(CharacterKindValue::RefugeeB, 2026);

        assert_eq!(battle.opponent_kind, CharacterKindValue::RefugeeB);
    }

    fn scripted_opponent_rank_count(cards: &[Card]) -> bool {
        rank_count(cards, Rank::SmallJoker) == 1
            && rank_count(cards, Rank::Two) == 2
            && rank_count(cards, Rank::Ace) == 3
            && rank_count(cards, Rank::Queen) == 2
            && rank_count(cards, Rank::Ten) == 3
            && rank_count(cards, Rank::Nine) == 1
            && rank_count(cards, Rank::Eight) == 1
            && rank_count(cards, Rank::Six) == 3
            && rank_count(cards, Rank::Five) == 3
            && rank_count(cards, Rank::Four) == 1
            && rank_count(cards, Rank::Three) == 3
            && cards.len() == 23
    }

    fn scripted_player_rank_count(cards: &[Card]) -> bool {
        rank_count(cards, Rank::BigJoker) == 1
            && rank_count(cards, Rank::Two) == 1
            && rank_count(cards, Rank::Ace) == 1
            && rank_count(cards, Rank::King) == 3
            && rank_count(cards, Rank::Queen) == 1
            && rank_count(cards, Rank::Jack) == 2
            && rank_count(cards, Rank::Nine) == 1
            && rank_count(cards, Rank::Eight) == 2
            && rank_count(cards, Rank::Seven) == 1
            && rank_count(cards, Rank::Six) == 1
            && rank_count(cards, Rank::Four) == 3
            && rank_count(cards, Rank::Three) == 1
            && cards.len() == 18
    }

    fn rank_count(cards: &[Card], rank: Rank) -> usize {
        cards.iter().filter(|card| card.rank() == rank).count()
    }
}
