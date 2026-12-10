use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use godot::builtin::{Array, PackedByteArray, VarDictionary};
use godot::prelude::*;
use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;
use serde::{Deserialize, Serialize};

use cards3k_rs::ScoreRank;

use crate::equipment::EquipmentQualityValue;
use crate::{CHARACTER_EQUIPMENT_SLOT_COUNT, Character, CharacterKindValue, EquipmentKindValue};

static PLAYER_STATE: LazyLock<Mutex<PlayerState>> =
    LazyLock::new(|| Mutex::new(PlayerState::default()));
static EQUIPMENT_SAMPLE_COUNTER: AtomicU64 = AtomicU64::new(0);

const DEFAULT_COMMON_SHOP_CANDIDATE_COUNT: usize = 2;
const DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT: usize = 0;
const SHOP_REFRESH_MONEY_COST: i64 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    characters: BTreeMap<CharacterKindValue, Character>,
    current_character_kind: CharacterKindValue,
    money: i64,
    settlement_equipment_purchased: bool,
    common_shop_candidate_count: usize,
    premium_shop_candidate_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurchaseEquipmentError {
    AlreadyPurchased,
    NoEmptySlot,
    InsufficientMoney,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshShopError {
    InsufficientMoney,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self::with_initial_character()
    }
}

impl PlayerState {
    pub fn empty() -> Self {
        Self {
            characters: BTreeMap::new(),
            current_character_kind: CharacterKindValue::ZhangJue,
            money: 0,
            settlement_equipment_purchased: false,
            common_shop_candidate_count: DEFAULT_COMMON_SHOP_CANDIDATE_COUNT,
            premium_shop_candidate_count: DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT,
        }
    }

    pub fn with_initial_character() -> Self {
        let mut characters = BTreeMap::new();
        characters.insert(
            CharacterKindValue::ZhangJue,
            Character::new(CharacterKindValue::ZhangJue),
        );
        characters.insert(
            CharacterKindValue::SuLing,
            Character::new(CharacterKindValue::SuLing),
        );

        Self {
            characters,
            current_character_kind: CharacterKindValue::ZhangJue,
            money: 0,
            settlement_equipment_purchased: false,
            common_shop_candidate_count: DEFAULT_COMMON_SHOP_CANDIDATE_COUNT,
            premium_shop_candidate_count: DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT,
        }
    }

    pub fn money(&self) -> i64 {
        self.money
    }

    pub fn set_money(&mut self, money: i64) {
        self.money = money;
    }

    pub fn add_money(&mut self, amount: i64) -> i64 {
        self.money += amount;
        self.money
    }

    pub fn common_shop_candidate_count(&self) -> usize {
        self.common_shop_candidate_count
    }

    pub fn premium_shop_candidate_count(&self) -> usize {
        self.premium_shop_candidate_count
    }

    fn grant_settlement_money(&mut self, rank: ScoreRank) -> i64 {
        let reward = settlement_money_reward(rank) + self.settlement_money_bonus(rank);
        self.clear_settlement_equipment_purchase();
        self.add_money(reward);
        reward
    }

    fn settlement_money_bonus(&self, rank: ScoreRank) -> i64 {
        self.current_character()
            .map(|character| {
                character
                    .equipment_slots()
                    .into_iter()
                    .flatten()
                    .map(|equipment| equipment.settlement_money_bonus(rank))
                    .sum()
            })
            .unwrap_or(0)
    }

    pub fn clear_settlement_equipment_purchase(&mut self) {
        self.settlement_equipment_purchased = false;
    }

    pub fn character_count(&self) -> usize {
        self.characters.len()
    }

    pub fn character_kinds(&self) -> impl Iterator<Item = CharacterKindValue> + '_ {
        self.characters.keys().copied()
    }

    pub fn characters(&self) -> impl Iterator<Item = &Character> {
        self.characters.values()
    }

    pub fn character(&self, kind: CharacterKindValue) -> Option<&Character> {
        self.characters.get(&kind)
    }

    pub fn character_mut(&mut self, kind: CharacterKindValue) -> Option<&mut Character> {
        self.characters.get_mut(&kind)
    }

    pub fn has_character(&self, kind: CharacterKindValue) -> bool {
        self.characters.contains_key(&kind)
    }

    pub fn add_character(&mut self, kind: CharacterKindValue) -> bool {
        if self.has_character(kind) {
            return false;
        }
        let character = Character::new(kind);

        self.characters.insert(kind, character);
        true
    }

    pub fn current_character_kind(&self) -> CharacterKindValue {
        self.current_character_kind
    }

    pub fn current_character(&self) -> Option<&Character> {
        self.character(self.current_character_kind)
    }

    pub fn set_current_character(&mut self, kind: CharacterKindValue) -> bool {
        if !self.has_character(kind) {
            return false;
        }

        self.current_character_kind = kind;
        true
    }

    pub fn purchase_equipment(
        &mut self,
        equipment_kind: EquipmentKindValue,
    ) -> Result<usize, PurchaseEquipmentError> {
        if self.settlement_equipment_purchased {
            return Err(PurchaseEquipmentError::AlreadyPurchased);
        }

        let character = self
            .current_character()
            .expect("current character must be owned");
        let Some(slot_index) = (0..CHARACTER_EQUIPMENT_SLOT_COUNT)
            .rev()
            .find(|slot_index| character.equipment_at(*slot_index).is_none())
        else {
            return Err(PurchaseEquipmentError::NoEmptySlot);
        };

        let price = equipment_kind.price();
        if self.money < price {
            return Err(PurchaseEquipmentError::InsufficientMoney);
        }

        self.money -= price;
        let character = self
            .character_mut(self.current_character_kind)
            .expect("current character must be owned");
        let equipped = character.equip(slot_index, equipment_kind);
        debug_assert!(equipped);
        self.settlement_equipment_purchased = true;
        Ok(slot_index)
    }

    pub fn refresh_shop(&mut self) -> Result<(), RefreshShopError> {
        if self.money < SHOP_REFRESH_MONEY_COST {
            return Err(RefreshShopError::InsufficientMoney);
        }

        self.money -= SHOP_REFRESH_MONEY_COST;
        Ok(())
    }

    fn to_msgpack_bytes(&self) -> Result<Vec<u8>, rmp_serde::encode::Error> {
        rmp_serde::to_vec_named(self)
    }

    fn from_msgpack_bytes(bytes: &[u8]) -> Result<Self, rmp_serde::decode::Error> {
        rmp_serde::from_slice(bytes)
    }
}

pub fn with_player_state<R>(f: impl FnOnce(&PlayerState) -> R) -> R {
    let state = PLAYER_STATE.lock().expect("player state lock poisoned");
    f(&state)
}

pub fn with_player_state_mut<R>(f: impl FnOnce(&mut PlayerState) -> R) -> R {
    let mut state = PLAYER_STATE.lock().expect("player state lock poisoned");
    f(&mut state)
}

pub(crate) fn grant_settlement_money(rank: ScoreRank) -> i64 {
    with_player_state_mut(|state| state.grant_settlement_money(rank))
}

fn settlement_money_reward(rank: ScoreRank) -> i64 {
    match rank {
        ScoreRank::B => 1,
        ScoreRank::A => 3,
        ScoreRank::S => 5,
    }
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct GdPlayer {
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for GdPlayer {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl GdPlayer {
    #[constant]
    pub const EQUIPMENT_SLOT_COUNT: i64 = CHARACTER_EQUIPMENT_SLOT_COUNT as i64;
    #[constant]
    pub const SHOP_REFRESH_COST: i64 = SHOP_REFRESH_MONEY_COST;

    #[func]
    fn money() -> i64 {
        with_player_state(PlayerState::money)
    }

    #[func]
    fn current_character_kind() -> i64 {
        with_player_state(|state| state.current_character_kind().id())
    }

    #[func]
    fn set_current_character(kind: i64) -> bool {
        let Ok(kind) = CharacterKindValue::try_from(kind) else {
            return false;
        };

        with_player_state_mut(|state| state.set_current_character(kind))
    }

    #[func]
    fn current_character_equipment_slots() -> Array<i64> {
        with_player_state(|state| {
            let mut slots = Array::<i64>::new();
            let Some(character) = state.current_character() else {
                return slots;
            };

            for equipment in character.equipment_slots() {
                slots.push(equipment.map_or(0, EquipmentKindValue::id));
            }
            slots
        })
    }

    #[func]
    fn load_player_state() -> PackedByteArray {
        match with_player_state(PlayerState::to_msgpack_bytes) {
            Ok(bytes) => PackedByteArray::from(bytes),
            Err(error) => {
                godot_error!("Failed to encode player state: {}", error);
                PackedByteArray::new()
            }
        }
    }

    #[func]
    fn restore_player_state(bytes: PackedByteArray) -> bool {
        let restored_state = match PlayerState::from_msgpack_bytes(bytes.as_slice()) {
            Ok(state) => state,
            Err(error) => {
                godot_error!("Failed to decode player state: {:?}", error);
                return false;
            }
        };

        with_player_state_mut(|state| {
            *state = restored_state;
        });
        true
    }

    #[func]
    fn purchase_equipment(equipment_kind: i64) -> VarDictionary {
        let Ok(equipment_kind) = EquipmentKindValue::try_from(equipment_kind) else {
            return purchase_result_dictionary(false, "invalid_equipment_kind", Self::money());
        };

        let result = with_player_state_mut(|state| {
            let result = state.purchase_equipment(equipment_kind);
            (result, state.money())
        });

        match result {
            (Ok(_slot_index), money) => purchase_result_dictionary(true, "", money),
            (Err(reason), money) => {
                purchase_result_dictionary(false, purchase_error_reason(reason), money)
            }
        }
    }

    #[func]
    fn refresh_shop() -> VarDictionary {
        let result = with_player_state_mut(|state| {
            let result = state.refresh_shop();
            (result, state.money())
        });

        match result {
            (Ok(()), money) => shop_refresh_result_dictionary(true, "", money),
            (Err(reason), money) => {
                shop_refresh_result_dictionary(false, refresh_shop_error_reason(reason), money)
            }
        }
    }

    #[func]
    fn sample_common_equipments() -> Array<i64> {
        let count = with_player_state(PlayerState::common_shop_candidate_count);
        equipment_sample_to_array(sample_equipment_kinds(
            |kind| kind.quality() == EquipmentQualityValue::Common,
            count,
            equipment_sample_seed(),
        ))
    }

    #[func]
    fn sample_premium_equipments() -> Array<i64> {
        let count = with_player_state(PlayerState::premium_shop_candidate_count);
        equipment_sample_to_array(sample_equipment_kinds(
            |kind| kind.quality() != EquipmentQualityValue::Common,
            count,
            equipment_sample_seed(),
        ))
    }
}

fn purchase_result_dictionary(accepted: bool, reason: &str, money: i64) -> VarDictionary {
    let mut dict = VarDictionary::new();
    dict.set("type", "equipment_purchase");
    dict.set("accepted", accepted);
    dict.set("reason", reason);
    dict.set("money", money);
    dict
}

fn shop_refresh_result_dictionary(accepted: bool, reason: &str, money: i64) -> VarDictionary {
    let mut dict = VarDictionary::new();
    dict.set("type", "shop_refresh");
    dict.set("accepted", accepted);
    dict.set("reason", reason);
    dict.set("money", money);
    dict
}

fn purchase_error_reason(reason: PurchaseEquipmentError) -> &'static str {
    match reason {
        PurchaseEquipmentError::AlreadyPurchased => "equipment_already_purchased",
        PurchaseEquipmentError::NoEmptySlot => "no_empty_slot",
        PurchaseEquipmentError::InsufficientMoney => "insufficient_money",
    }
}

fn refresh_shop_error_reason(reason: RefreshShopError) -> &'static str {
    match reason {
        RefreshShopError::InsufficientMoney => "insufficient_money",
    }
}

fn equipment_sample_to_array(kinds: Vec<EquipmentKindValue>) -> Array<i64> {
    let mut result = Array::<i64>::new();
    for kind in kinds {
        result.push(kind.id());
    }
    result
}

fn sample_equipment_kinds(
    filter: impl Fn(EquipmentKindValue) -> bool,
    count: usize,
    seed: u64,
) -> Vec<EquipmentKindValue> {
    if count == 0 {
        return Vec::new();
    }

    let mut kinds = EquipmentKindValue::ALL
        .into_iter()
        .filter(|kind| filter(*kind))
        .collect::<Vec<_>>();
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    kinds.shuffle(&mut rng);
    kinds.truncate(count);
    kinds
}

fn equipment_sample_seed() -> u64 {
    let time_seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let counter_seed = EQUIPMENT_SAMPLE_COUNTER.fetch_add(1, Ordering::Relaxed);
    time_seed ^ counter_seed
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn default_player_state_has_initial_characters_and_zhang_jue_current() {
        let state = PlayerState::default();

        assert_eq!(state.character_count(), 2);
        assert_eq!(state.money(), 0);
        assert_eq!(
            state.common_shop_candidate_count(),
            DEFAULT_COMMON_SHOP_CANDIDATE_COUNT
        );
        assert_eq!(
            state.premium_shop_candidate_count(),
            DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT
        );
        assert!(state.has_character(CharacterKindValue::ZhangJue));
        assert!(state.has_character(CharacterKindValue::SuLing));
        assert_eq!(state.current_character_kind(), CharacterKindValue::ZhangJue);
        assert_eq!(
            state.current_character().map(Character::kind),
            Some(CharacterKindValue::ZhangJue)
        );
    }

    #[test]
    fn player_state_tracks_money() {
        let mut state = PlayerState::empty();

        assert_eq!(state.money(), 0);
        state.set_money(100);
        assert_eq!(state.money(), 100);
        assert_eq!(state.add_money(25), 125);
        assert_eq!(state.add_money(-50), 75);
        assert_eq!(state.money(), 75);
    }

    #[test]
    fn player_state_tracks_owned_characters_and_current_character() {
        let mut state = PlayerState::empty();

        assert_eq!(state.current_character_kind(), CharacterKindValue::ZhangJue);
        assert_eq!(state.current_character(), None);
        assert!(state.add_character(CharacterKindValue::ZhangJue));
        assert!(state.add_character(CharacterKindValue::SuLing));
        assert!(!state.add_character(CharacterKindValue::SuLing));
        assert_eq!(
            state.character_kinds().collect::<Vec<_>>(),
            vec![CharacterKindValue::ZhangJue, CharacterKindValue::SuLing]
        );

        assert!(state.set_current_character(CharacterKindValue::SuLing));
        assert_eq!(state.current_character_kind(), CharacterKindValue::SuLing);
    }

    #[test]
    fn player_state_rejects_invalid_or_unowned_current_character() {
        let mut state = PlayerState::empty();

        assert!(!state.set_current_character(CharacterKindValue::SuLing));
        assert_eq!(state.current_character_kind(), CharacterKindValue::ZhangJue);
    }

    #[test]
    fn player_state_purchases_equipment_for_current_character() {
        let mut state = PlayerState::default();
        state.set_money(10);

        assert_eq!(
            state.purchase_equipment(EquipmentKindValue::Talisman),
            Ok(CHARACTER_EQUIPMENT_SLOT_COUNT - 1)
        );
        assert_eq!(state.money(), 7);
        assert_eq!(
            state
                .current_character()
                .expect("current character")
                .equipment_at(CHARACTER_EQUIPMENT_SLOT_COUNT - 1),
            Some(EquipmentKindValue::Talisman)
        );
    }

    #[test]
    fn player_state_rejects_invalid_equipment_purchases_without_spending_money() {
        let mut state = PlayerState::default();

        state.set_money(0);
        assert_eq!(
            state.purchase_equipment(EquipmentKindValue::Talisman),
            Err(PurchaseEquipmentError::InsufficientMoney)
        );
        assert_eq!(state.money(), 0);

        state.set_money(10);
        assert_eq!(
            state.purchase_equipment(EquipmentKindValue::Talisman),
            Ok(CHARACTER_EQUIPMENT_SLOT_COUNT - 1)
        );
        assert_eq!(
            state.purchase_equipment(EquipmentKindValue::XuanjiaTalisman),
            Err(PurchaseEquipmentError::AlreadyPurchased)
        );
        assert_eq!(state.money(), 7);

        state.set_money(
            (CHARACTER_EQUIPMENT_SLOT_COUNT as i64) * EquipmentKindValue::Talisman.price(),
        );
        for slot_index in (0..CHARACTER_EQUIPMENT_SLOT_COUNT - 1).rev() {
            state.clear_settlement_equipment_purchase();
            assert_eq!(
                state.purchase_equipment(EquipmentKindValue::Talisman),
                Ok(slot_index)
            );
        }

        state.clear_settlement_equipment_purchase();
        assert_eq!(
            state.purchase_equipment(EquipmentKindValue::QingmeiTalisman),
            Err(PurchaseEquipmentError::NoEmptySlot)
        );
        assert_eq!(state.money(), EquipmentKindValue::Talisman.price());
    }

    #[test]
    fn player_state_refresh_shop_spends_money() {
        let mut state = PlayerState::default();

        assert_eq!(
            state.refresh_shop(),
            Err(RefreshShopError::InsufficientMoney)
        );
        assert_eq!(state.money(), 0);

        state.set_money(SHOP_REFRESH_MONEY_COST);
        assert_eq!(state.refresh_shop(), Ok(()));
        assert_eq!(state.money(), 0);

        state.set_money(SHOP_REFRESH_MONEY_COST + 3);
        assert_eq!(state.refresh_shop(), Ok(()));
        assert_eq!(state.money(), 3);
    }

    #[test]
    fn player_state_msgpack_round_trip_preserves_state() {
        let mut state = PlayerState::default();
        state.set_money(42);
        assert!(state.set_current_character(CharacterKindValue::SuLing));
        assert!(
            state
                .character_mut(CharacterKindValue::ZhangJue)
                .expect("zhang jue")
                .equip(0, EquipmentKindValue::Talisman)
        );
        assert!(
            state
                .character_mut(CharacterKindValue::SuLing)
                .expect("su ling")
                .equip(2, EquipmentKindValue::RedHare)
        );

        let bytes = state.to_msgpack_bytes().expect("encode player state");
        let restored = PlayerState::from_msgpack_bytes(&bytes).expect("decode player state");

        assert_eq!(restored, state);
    }

    #[test]
    fn settlement_money_reward_follows_rank() {
        assert_eq!(settlement_money_reward(ScoreRank::B), 1);
        assert_eq!(settlement_money_reward(ScoreRank::A), 3);
        assert_eq!(settlement_money_reward(ScoreRank::S), 5);
    }

    #[test]
    fn settlement_money_includes_current_character_equipment_bonus() {
        let mut state = PlayerState::default();
        assert!(
            state
                .character_mut(CharacterKindValue::ZhangJue)
                .expect("zhang jue")
                .equip(0, EquipmentKindValue::ImperialSeal)
        );

        assert_eq!(state.grant_settlement_money(ScoreRank::A), 4);
        assert_eq!(state.money(), 4);
        assert_eq!(state.grant_settlement_money(ScoreRank::S), 7);
        assert_eq!(state.money(), 11);
    }

    #[test]
    fn samples_common_equipment_without_duplicates() {
        let sample = sample_equipment_kinds(
            |kind| kind.quality() == EquipmentQualityValue::Common,
            DEFAULT_COMMON_SHOP_CANDIDATE_COUNT,
            1,
        );

        assert_eq!(sample.len(), DEFAULT_COMMON_SHOP_CANDIDATE_COUNT);
        let unique = sample.iter().map(|kind| kind.id()).collect::<BTreeSet<_>>();
        assert_eq!(unique.len(), sample.len());
        assert!(
            sample
                .iter()
                .all(|kind| kind.quality() == EquipmentQualityValue::Common)
        );
    }

    #[test]
    fn samples_premium_equipment_without_duplicates() {
        let sample = sample_equipment_kinds(
            |kind| kind.quality() != EquipmentQualityValue::Common,
            DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT,
            2,
        );

        assert_eq!(sample.len(), DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT);
        let unique = sample.iter().map(|kind| kind.id()).collect::<BTreeSet<_>>();
        assert_eq!(unique.len(), sample.len());
        assert!(
            sample
                .iter()
                .all(|kind| kind.quality() != EquipmentQualityValue::Common)
        );
    }

    #[test]
    fn default_shop_candidates_use_player_state_counts() {
        let state = PlayerState::default();
        let common = sample_equipment_kinds(
            |kind| kind.quality() == EquipmentQualityValue::Common,
            state.common_shop_candidate_count(),
            10,
        );
        let premium = sample_equipment_kinds(
            |kind| kind.quality() != EquipmentQualityValue::Common,
            state.premium_shop_candidate_count(),
            11,
        );

        assert_eq!(common.len(), DEFAULT_COMMON_SHOP_CANDIDATE_COUNT);
        assert_eq!(premium.len(), DEFAULT_PREMIUM_SHOP_CANDIDATE_COUNT);
        assert!(
            common
                .iter()
                .all(|kind| kind.quality() == EquipmentQualityValue::Common)
        );
        assert!(
            premium
                .iter()
                .all(|kind| kind.quality() != EquipmentQualityValue::Common)
        );
    }
}
