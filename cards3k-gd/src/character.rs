use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_big_array::BigArray;

use crate::EquipmentKindValue;

pub const CHARACTER_EQUIPMENT_SLOT_COUNT: usize = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(i64)]
pub enum CharacterKindValue {
    ZhangJue = 0,
    NanhuaImmortal = 1,
    JuniorSister = 2,
    Refugee = 3,
    BanditLeader = 4,
    RefugeeA = 5,
    RefugeeB = 6,
    SuLing = 7,
    OfficerLeader = 8,
    ZhaoPrivateSoldier = 9,
    StewardLu = 10,
    ZhaoYong = 11,
    DiaoChan = 12,
    LvBu = 13,
}

impl CharacterKindValue {
    pub const ALL: [Self; 14] = [
        Self::ZhangJue,
        Self::NanhuaImmortal,
        Self::JuniorSister,
        Self::Refugee,
        Self::BanditLeader,
        Self::RefugeeA,
        Self::RefugeeB,
        Self::SuLing,
        Self::OfficerLeader,
        Self::ZhaoPrivateSoldier,
        Self::StewardLu,
        Self::ZhaoYong,
        Self::DiaoChan,
        Self::LvBu,
    ];

    pub const fn id(self) -> i64 {
        self as i64
    }

    pub const fn kind_name(self) -> &'static str {
        match self {
            Self::ZhangJue => "zhang_jue",
            Self::NanhuaImmortal => "nan_hua",
            Self::JuniorSister => "junior_sister",
            Self::Refugee => "refugee",
            Self::BanditLeader => "bandit_leader",
            Self::RefugeeA => "refugee_a",
            Self::RefugeeB => "refugee_b",
            Self::SuLing => "su_ling",
            Self::OfficerLeader => "officer_leader",
            Self::ZhaoPrivateSoldier => "zhao_private_soldier",
            Self::StewardLu => "steward_lu",
            Self::ZhaoYong => "zhao_yong",
            Self::DiaoChan => "diao_chan",
            Self::LvBu => "lv_bu",
        }
    }
}

impl TryFrom<i64> for CharacterKindValue {
    type Error = ();

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::ZhangJue),
            1 => Ok(Self::NanhuaImmortal),
            2 => Ok(Self::JuniorSister),
            3 => Ok(Self::Refugee),
            4 => Ok(Self::BanditLeader),
            5 => Ok(Self::RefugeeA),
            6 => Ok(Self::RefugeeB),
            7 => Ok(Self::SuLing),
            8 => Ok(Self::OfficerLeader),
            9 => Ok(Self::ZhaoPrivateSoldier),
            10 => Ok(Self::StewardLu),
            11 => Ok(Self::ZhaoYong),
            12 => Ok(Self::DiaoChan),
            13 => Ok(Self::LvBu),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    kind: CharacterKindValue,
    #[serde(with = "BigArray")]
    equipment_slots: [Option<EquipmentKindValue>; CHARACTER_EQUIPMENT_SLOT_COUNT],
}

impl Character {
    pub fn new(kind: CharacterKindValue) -> Self {
        Self {
            kind,
            equipment_slots: [None; CHARACTER_EQUIPMENT_SLOT_COUNT],
        }
    }

    pub const fn kind(&self) -> CharacterKindValue {
        self.kind
    }

    pub const fn equipment_slots(
        &self,
    ) -> [Option<EquipmentKindValue>; CHARACTER_EQUIPMENT_SLOT_COUNT] {
        self.equipment_slots
    }

    pub fn equipment_at(&self, slot_index: usize) -> Option<EquipmentKindValue> {
        self.equipment_slots.get(slot_index).copied().flatten()
    }

    pub fn equip(&mut self, slot_index: usize, equipment_kind: EquipmentKindValue) -> bool {
        let Some(slot) = self.equipment_slots.get_mut(slot_index) else {
            return false;
        };

        *slot = Some(equipment_kind);
        true
    }

    pub fn unequip(&mut self, slot_index: usize) -> Option<EquipmentKindValue> {
        self.equipment_slots
            .get_mut(slot_index)
            .and_then(Option::take)
    }
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct CharacterKind {
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for CharacterKind {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl CharacterKind {
    #[constant]
    pub const ZHANG_JUE: i64 = CharacterKindValue::ZhangJue as i64;
    #[constant]
    pub const NANHUA_IMMORTAL: i64 = CharacterKindValue::NanhuaImmortal as i64;
    #[constant]
    pub const JUNIOR_SISTER: i64 = CharacterKindValue::JuniorSister as i64;
    #[constant]
    pub const REFUGEE: i64 = CharacterKindValue::Refugee as i64;
    #[constant]
    pub const BANDIT_LEADER: i64 = CharacterKindValue::BanditLeader as i64;
    #[constant]
    pub const REFUGEE_A: i64 = CharacterKindValue::RefugeeA as i64;
    #[constant]
    pub const REFUGEE_B: i64 = CharacterKindValue::RefugeeB as i64;
    #[constant]
    pub const SU_LING: i64 = CharacterKindValue::SuLing as i64;
    #[constant]
    pub const OFFICER_LEADER: i64 = CharacterKindValue::OfficerLeader as i64;
    #[constant]
    pub const ZHAO_PRIVATE_SOLDIER: i64 = CharacterKindValue::ZhaoPrivateSoldier as i64;
    #[constant]
    pub const STEWARD_LU: i64 = CharacterKindValue::StewardLu as i64;
    #[constant]
    pub const ZHAO_YONG: i64 = CharacterKindValue::ZhaoYong as i64;
    #[constant]
    pub const DIAO_CHAN: i64 = CharacterKindValue::DiaoChan as i64;
    #[constant]
    pub const LV_BU: i64 = CharacterKindValue::LvBu as i64;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_kind_constants_are_valid_stable_ids() {
        let kinds = [
            CharacterKindValue::ZhangJue,
            CharacterKindValue::NanhuaImmortal,
            CharacterKindValue::JuniorSister,
            CharacterKindValue::Refugee,
            CharacterKindValue::BanditLeader,
            CharacterKindValue::RefugeeA,
            CharacterKindValue::RefugeeB,
            CharacterKindValue::SuLing,
            CharacterKindValue::OfficerLeader,
            CharacterKindValue::ZhaoPrivateSoldier,
            CharacterKindValue::StewardLu,
            CharacterKindValue::ZhaoYong,
            CharacterKindValue::DiaoChan,
            CharacterKindValue::LvBu,
        ];

        for kind in kinds {
            assert_eq!(CharacterKindValue::try_from(kind.id()), Ok(kind));
        }
        assert_eq!(CharacterKind::ZHANG_JUE, 0);
        assert_eq!(CharacterKind::NANHUA_IMMORTAL, 1);
        assert_eq!(CharacterKind::REFUGEE_A, 5);
        assert_eq!(CharacterKind::REFUGEE_B, 6);
        assert!(CharacterKindValue::try_from(14).is_err());
    }

    #[test]
    fn character_keeps_kind_and_empty_equipment_slots() {
        let character = Character::new(CharacterKindValue::ZhangJue);

        assert_eq!(character.kind(), CharacterKindValue::ZhangJue);
        assert_eq!(
            character.equipment_slots().len(),
            CHARACTER_EQUIPMENT_SLOT_COUNT
        );
        assert!(
            character
                .equipment_slots()
                .into_iter()
                .all(|slot| slot.is_none())
        );
        assert_eq!(character.equipment_at(0), None);
    }

    #[test]
    fn character_equips_valid_equipment_by_slot() {
        let mut character = Character::new(CharacterKindValue::ZhangJue);

        assert!(character.equip(0, EquipmentKindValue::Talisman));
        assert_eq!(
            character.equipment_at(0),
            Some(EquipmentKindValue::Talisman)
        );
        assert_eq!(character.unequip(0), Some(EquipmentKindValue::Talisman));
        assert_eq!(character.equipment_at(0), None);
        assert!(!character.equip(CHARACTER_EQUIPMENT_SLOT_COUNT, EquipmentKindValue::Talisman));
    }
}
