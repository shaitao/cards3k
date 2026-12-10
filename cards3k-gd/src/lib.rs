mod battle;
mod character;
mod equipment;
mod gd_convert;
#[cfg(feature = "model-duels")]
mod model_duel;
mod player;
mod session;

pub use character::{CHARACTER_EQUIPMENT_SLOT_COUNT, Character, CharacterKind, CharacterKindValue};
pub use equipment::{EquipmentKind, EquipmentKindValue, EquipmentQuality};
pub use player::{
    GdPlayer, PlayerState, PurchaseEquipmentError, with_player_state, with_player_state_mut,
};

use godot::prelude::*;

struct Cards3kGdExtension;

#[gdextension]
unsafe impl ExtensionLibrary for Cards3kGdExtension {}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct GdCard {
    card_id: i64,
    suit: i64,
    rank: i64,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for GdCard {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            card_id: Self::UNBOUND_CARD_ID,
            suit: Self::SUIT_NONE,
            rank: Self::RANK_NONE,
            base,
        }
    }
}

#[godot_api]
impl GdCard {
    #[constant]
    pub const UNBOUND_CARD_ID: i64 = 0;

    #[constant]
    pub const SUIT_NONE: i64 = -1;
    #[constant]
    pub const SUIT_SPADES: i64 = 0;
    #[constant]
    pub const SUIT_HEARTS: i64 = 1;
    #[constant]
    pub const SUIT_CLUBS: i64 = 2;
    #[constant]
    pub const SUIT_DIAMONDS: i64 = 3;
    #[constant]
    pub const SUIT_SMALL_JOKER: i64 = 4;
    #[constant]
    pub const SUIT_BIG_JOKER: i64 = 5;
    #[constant]
    pub const SUIT_WILDCARD: i64 = 6;

    #[constant]
    pub const RANK_NONE: i64 = 0;
    #[constant]
    pub const RANK_ACE: i64 = 1;
    #[constant]
    pub const RANK_TWO: i64 = 2;
    #[constant]
    pub const RANK_THREE: i64 = 3;
    #[constant]
    pub const RANK_FOUR: i64 = 4;
    #[constant]
    pub const RANK_FIVE: i64 = 5;
    #[constant]
    pub const RANK_SIX: i64 = 6;
    #[constant]
    pub const RANK_SEVEN: i64 = 7;
    #[constant]
    pub const RANK_EIGHT: i64 = 8;
    #[constant]
    pub const RANK_NINE: i64 = 9;
    #[constant]
    pub const RANK_TEN: i64 = 10;
    #[constant]
    pub const RANK_JACK: i64 = 11;
    #[constant]
    pub const RANK_QUEEN: i64 = 12;
    #[constant]
    pub const RANK_KING: i64 = 13;

    #[func]
    fn card_id(&self) -> i64 {
        self.card_id
    }

    #[func]
    fn suit(&self) -> i64 {
        self.suit
    }

    #[func]
    fn rank(&self) -> i64 {
        self.rank
    }
}

impl GdCard {
    pub(crate) fn from_values(card_id: i64, suit: i64, rank: i64) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            card_id,
            suit,
            rank,
            base,
        })
    }

    pub(crate) const fn rust_card_id(&self) -> i64 {
        self.card_id
    }
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct GdSkill {
    kind: i64,
    id: GString,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for GdSkill {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            kind: Self::SKILL_NONE,
            id: GString::new(),
            base,
        }
    }
}

#[godot_api]
impl GdSkill {
    #[constant]
    pub const SKILL_NONE: i64 = 0;
    #[constant]
    pub const SKILL_ILLUSION: i64 = 1;

    #[func]
    fn kind(&self) -> i64 {
        self.kind
    }

    #[func]
    fn id(&self) -> GString {
        self.id.clone()
    }
}

impl GdSkill {
    pub(crate) fn from_values(kind: i64, id: &str) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            kind,
            id: GString::from(id),
            base,
        })
    }
}
