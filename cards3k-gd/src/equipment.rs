use cards3k_rs::{
    AmendType, STRATEGY_POWER_SCALE, ScoreEffectType, ScoreRank, StrategyPowerCostEffectType,
    StrategyPowerEffectType, Suit,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub(crate) enum EquipmentQualityValue {
    Common = 0,
    Fine = 1,
    Rare = 2,
}

impl EquipmentQualityValue {
    pub(crate) const fn id(self) -> i64 {
        self as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i64)]
pub enum EquipmentKindValue {
    /// 符箓
    Talisman = 1,
    /// 玄甲符
    XuanjiaTalisman = 2,
    /// 赤心符
    ChixinTalisman = 3,
    /// 青梅符
    QingmeiTalisman = 4,
    /// 青铜剑
    BronzeSword = 5,
    /// 小校印
    XiaoxiaoSeal = 6,
    /// 牙门旗
    YamenFlag = 7,
    /// 合牌绶
    HepaiRibbon = 8,
    /// 三才令
    SancaiToken = 9,
    /// 行军图
    MarchingMap = 10,
    /// 连营札
    LianyingTablet = 11,
    /// 飞羽佩
    FeiyuPendant = 12,
    /// 破阵鼓
    PozhenDrum = 13,
    /// 先锋令
    VanguardToken = 14,
    /// 追击牌
    PursuitTablet = 15,
    /// 同势令
    TongshiToken = 16,
    /// 酒爵
    WineGoblet = 17,
    /// 铜雀令
    TongqueToken = 18,
    /// 军令牌
    MilitaryToken = 19,
    /// 策士冠
    StrategistCrown = 20,
    /// 行军竹简
    MarchingBambooSlips = 21,
    /// 节用简
    FrugalitySlips = 22,
    /// 省役令
    ShengyiOrder = 23,
    /// 木牛流马
    WoodenOx = 24,
    /// 的卢
    DiluHorse = 25,
    /// 锦囊妙计
    StratagemBag = 26,
    /// 白羽扇
    WhiteFeatherFan = 27,
    /// 雌雄双股剑
    TwinStrandSwords = 28,
    /// 青釭剑
    QinggangSword = 29,
    /// 爪黄飞电
    ZhaohuangFeidian = 30,
    /// 孟德新书
    MengdeNewBook = 31,
    /// 铁索连环
    IronChainLink = 32,
    /// 火攻书
    FireAttackBook = 33,
    /// 丈八蛇矛
    ZhangbaSnakeSpear = 34,
    /// 倚天剑
    YitianSword = 35,
    /// 赤兔马
    RedHare = 36,
    /// 孙子兵法
    SunziArtOfWar = 37,
    /// 虎符
    TigerTally = 38,
    /// 青龙偃月刀
    GreenDragonCrescentBlade = 39,
    /// 七星宝刀
    SevenStarDagger = 40,
    /// 八卦阵图
    BaguaFormationMap = 41,
    /// 方天画戟
    FangtianHalberd = 42,
    /// 诸葛连弩
    ZhugeCrossbow = 43,
    /// 太平要术
    TaipingEssentials = 44,
    /// 玉玺
    ImperialSeal = 45,
}

impl EquipmentKindValue {
    pub(crate) const ALL: [Self; 45] = [
        Self::Talisman,
        Self::XuanjiaTalisman,
        Self::ChixinTalisman,
        Self::QingmeiTalisman,
        Self::BronzeSword,
        Self::XiaoxiaoSeal,
        Self::YamenFlag,
        Self::HepaiRibbon,
        Self::SancaiToken,
        Self::MarchingMap,
        Self::LianyingTablet,
        Self::FeiyuPendant,
        Self::PozhenDrum,
        Self::VanguardToken,
        Self::PursuitTablet,
        Self::TongshiToken,
        Self::WineGoblet,
        Self::TongqueToken,
        Self::MilitaryToken,
        Self::StrategistCrown,
        Self::MarchingBambooSlips,
        Self::FrugalitySlips,
        Self::ShengyiOrder,
        Self::WoodenOx,
        Self::DiluHorse,
        Self::StratagemBag,
        Self::WhiteFeatherFan,
        Self::TwinStrandSwords,
        Self::QinggangSword,
        Self::ZhaohuangFeidian,
        Self::MengdeNewBook,
        Self::IronChainLink,
        Self::FireAttackBook,
        Self::ZhangbaSnakeSpear,
        Self::YitianSword,
        Self::RedHare,
        Self::SunziArtOfWar,
        Self::TigerTally,
        Self::GreenDragonCrescentBlade,
        Self::SevenStarDagger,
        Self::BaguaFormationMap,
        Self::FangtianHalberd,
        Self::ZhugeCrossbow,
        Self::TaipingEssentials,
        Self::ImperialSeal,
    ];

    pub const fn id(self) -> i64 {
        self as i64
    }

    pub(crate) fn definition(self) -> &'static EquipmentDefinition {
        let index = (self.id() - 1) as usize;
        let definition = &EQUIPMENT_DEFINITIONS[index];
        debug_assert_eq!(definition.kind, self);
        definition
    }

    pub(crate) fn kind_name(self) -> &'static str {
        self.definition().kind_name
    }

    pub(crate) fn quality(self) -> EquipmentQualityValue {
        self.definition().quality
    }

    pub(crate) fn price(self) -> i64 {
        self.definition().price
    }

    pub(crate) const fn score_effect(self) -> Option<ScoreEffectType> {
        match self {
            Self::Talisman => Some(ScoreEffectType::SuitPatternBonus {
                suit: Suit::Diamonds,
            }),
            Self::XuanjiaTalisman => Some(ScoreEffectType::SuitPatternBonus { suit: Suit::Spades }),
            Self::ChixinTalisman => Some(ScoreEffectType::SuitPatternBonus { suit: Suit::Hearts }),
            Self::QingmeiTalisman => Some(ScoreEffectType::SuitPatternBonus { suit: Suit::Clubs }),
            Self::BronzeSword => Some(ScoreEffectType::AcePatternMultiplier),
            Self::XiaoxiaoSeal => Some(ScoreEffectType::LowRankPatternBonus),
            Self::YamenFlag => Some(ScoreEffectType::HighRankPatternBonus),
            Self::HepaiRibbon => Some(ScoreEffectType::PairBonus),
            Self::SancaiToken => Some(ScoreEffectType::TripleFamilyBonus),
            Self::MarchingMap => Some(ScoreEffectType::StraightBonus),
            Self::LianyingTablet => Some(ScoreEffectType::PairSequenceBonus),
            Self::FeiyuPendant => Some(ScoreEffectType::AirplaneBonus),
            Self::PozhenDrum => Some(ScoreEffectType::SuppressBonus),
            Self::VanguardToken => Some(ScoreEffectType::FirstSuppressBonus),
            Self::PursuitTablet => Some(ScoreEffectType::ChaseLargeEnemyHandBonus),
            Self::TongshiToken => None,
            Self::WineGoblet => Some(ScoreEffectType::HeartPairBonus),
            Self::TongqueToken => Some(ScoreEffectType::SettlementScoreMultiplier120),
            Self::MilitaryToken
            | Self::StrategistCrown
            | Self::MarchingBambooSlips
            | Self::FrugalitySlips
            | Self::ShengyiOrder => None,
            Self::WoodenOx => Some(ScoreEffectType::EnemyRemainScoreMultiplier150),
            Self::DiluHorse => Some(ScoreEffectType::RescueRatingMultiplier140),
            Self::StratagemBag => Some(ScoreEffectType::WildcardPatternBonus),
            Self::WhiteFeatherFan => Some(ScoreEffectType::AirplaneWingBonus),
            Self::TwinStrandSwords => Some(ScoreEffectType::TwinStrandSwords),
            Self::QinggangSword => Some(ScoreEffectType::PrecisionSuppressBonus),
            Self::ZhaohuangFeidian => Some(ScoreEffectType::FinalSequenceWinBonus),
            Self::MengdeNewBook => Some(ScoreEffectType::FirstEachPatternKindBonus),
            Self::IronChainLink => Some(ScoreEffectType::LongPairSequenceBonus),
            Self::FireAttackBook => Some(ScoreEffectType::LongStraightBonus),
            Self::ZhangbaSnakeSpear => Some(ScoreEffectType::ZhangbaSnakeSpearBonus),
            Self::YitianSword => Some(ScoreEffectType::YitianStraightBonus),
            Self::RedHare => Some(ScoreEffectType::RedHareWinBonus),
            Self::SunziArtOfWar => Some(ScoreEffectType::FirstBombBonus),
            Self::TigerTally => Some(ScoreEffectType::FirstBombBetMultiplierBonus),
            Self::GreenDragonCrescentBlade => Some(ScoreEffectType::HighTripleFamilyBonus),
            Self::SevenStarDagger => Some(ScoreEffectType::BombBonus),
            Self::BaguaFormationMap => Some(ScoreEffectType::CompleteSequenceSetBonus),
            Self::FangtianHalberd => Some(ScoreEffectType::HighSingleSuppressBonus),
            Self::ZhugeCrossbow => Some(ScoreEffectType::ContinuousPatternMultiplier),
            Self::TaipingEssentials => Some(ScoreEffectType::StraightPatternMultiplier200),
            Self::ImperialSeal => None,
        }
    }

    pub(crate) const fn rule_amend(self) -> Option<AmendType> {
        match self {
            Self::TongshiToken => Some(AmendType::EqualRankCanBeatNormal),
            Self::TaipingEssentials => Some(AmendType::GappedStraight),
            _ => None,
        }
    }

    pub(crate) const fn strategy_power_effect(self) -> Option<StrategyPowerEffectType> {
        match self {
            Self::MilitaryToken => Some(StrategyPowerEffectType::BattleStartBonus {
                amount: 5 * STRATEGY_POWER_SCALE,
            }),
            Self::StrategistCrown => Some(StrategyPowerEffectType::BattleStartBonus {
                amount: 8 * STRATEGY_POWER_SCALE,
            }),
            Self::MarchingBambooSlips => Some(StrategyPowerEffectType::TurnStartBonus {
                amount: STRATEGY_POWER_SCALE,
            }),
            _ => None,
        }
    }

    pub(crate) const fn strategy_power_cost_effect(self) -> Option<StrategyPowerCostEffectType> {
        match self {
            Self::FrugalitySlips => {
                Some(StrategyPowerCostEffectType::BattleStartCoefficient { delta_percent: -20 })
            }
            Self::ShengyiOrder => {
                Some(StrategyPowerCostEffectType::SkillUsedCoefficient { delta_percent: -10 })
            }
            _ => None,
        }
    }

    pub(crate) const fn settlement_money_bonus(self, rank: ScoreRank) -> i64 {
        match (self, rank) {
            (Self::ImperialSeal, ScoreRank::A) => 1,
            (Self::ImperialSeal, ScoreRank::S) => 2,
            _ => 0,
        }
    }
}

impl TryFrom<i64> for EquipmentKindValue {
    type Error = ();

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Talisman),
            2 => Ok(Self::XuanjiaTalisman),
            3 => Ok(Self::ChixinTalisman),
            4 => Ok(Self::QingmeiTalisman),
            5 => Ok(Self::BronzeSword),
            6 => Ok(Self::XiaoxiaoSeal),
            7 => Ok(Self::YamenFlag),
            8 => Ok(Self::HepaiRibbon),
            9 => Ok(Self::SancaiToken),
            10 => Ok(Self::MarchingMap),
            11 => Ok(Self::LianyingTablet),
            12 => Ok(Self::FeiyuPendant),
            13 => Ok(Self::PozhenDrum),
            14 => Ok(Self::VanguardToken),
            15 => Ok(Self::PursuitTablet),
            16 => Ok(Self::TongshiToken),
            17 => Ok(Self::WineGoblet),
            18 => Ok(Self::TongqueToken),
            19 => Ok(Self::MilitaryToken),
            20 => Ok(Self::StrategistCrown),
            21 => Ok(Self::MarchingBambooSlips),
            22 => Ok(Self::FrugalitySlips),
            23 => Ok(Self::ShengyiOrder),
            24 => Ok(Self::WoodenOx),
            25 => Ok(Self::DiluHorse),
            26 => Ok(Self::StratagemBag),
            27 => Ok(Self::WhiteFeatherFan),
            28 => Ok(Self::TwinStrandSwords),
            29 => Ok(Self::QinggangSword),
            30 => Ok(Self::ZhaohuangFeidian),
            31 => Ok(Self::MengdeNewBook),
            32 => Ok(Self::IronChainLink),
            33 => Ok(Self::FireAttackBook),
            34 => Ok(Self::ZhangbaSnakeSpear),
            35 => Ok(Self::YitianSword),
            36 => Ok(Self::RedHare),
            37 => Ok(Self::SunziArtOfWar),
            38 => Ok(Self::TigerTally),
            39 => Ok(Self::GreenDragonCrescentBlade),
            40 => Ok(Self::SevenStarDagger),
            41 => Ok(Self::BaguaFormationMap),
            42 => Ok(Self::FangtianHalberd),
            43 => Ok(Self::ZhugeCrossbow),
            44 => Ok(Self::TaipingEssentials),
            45 => Ok(Self::ImperialSeal),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EquipmentDefinition {
    kind: EquipmentKindValue,
    kind_name: &'static str,
    quality: EquipmentQualityValue,
    price: i64,
}

const EQUIPMENT_DEFINITIONS: [EquipmentDefinition; 45] = [
    EquipmentDefinition {
        kind: EquipmentKindValue::Talisman,
        kind_name: "talisman",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::XuanjiaTalisman,
        kind_name: "xuanjia_talisman",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::ChixinTalisman,
        kind_name: "chixin_talisman",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::QingmeiTalisman,
        kind_name: "qingmei_talisman",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::BronzeSword,
        kind_name: "bronze_sword",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::XiaoxiaoSeal,
        kind_name: "xiaoxiao_seal",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::YamenFlag,
        kind_name: "yamen_flag",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::HepaiRibbon,
        kind_name: "hepai_ribbon",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::SancaiToken,
        kind_name: "sancai_token",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::MarchingMap,
        kind_name: "marching_map",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::LianyingTablet,
        kind_name: "lianying_tablet",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::FeiyuPendant,
        kind_name: "feiyu_pendant",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::PozhenDrum,
        kind_name: "pozhen_drum",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::VanguardToken,
        kind_name: "vanguard_token",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::PursuitTablet,
        kind_name: "pursuit_tablet",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::TongshiToken,
        kind_name: "tongshi_token",
        quality: EquipmentQualityValue::Fine,
        price: 7,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::WineGoblet,
        kind_name: "wine_goblet",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::TongqueToken,
        kind_name: "tongque_token",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::MilitaryToken,
        kind_name: "military_token",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::StrategistCrown,
        kind_name: "strategist_crown",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::MarchingBambooSlips,
        kind_name: "marching_bamboo_slips",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::FrugalitySlips,
        kind_name: "frugality_slips",
        quality: EquipmentQualityValue::Common,
        price: 3,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::ShengyiOrder,
        kind_name: "shengyi_order",
        quality: EquipmentQualityValue::Common,
        price: 4,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::WoodenOx,
        kind_name: "wooden_ox",
        quality: EquipmentQualityValue::Fine,
        price: 5,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::DiluHorse,
        kind_name: "dilu_horse",
        quality: EquipmentQualityValue::Fine,
        price: 5,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::StratagemBag,
        kind_name: "stratagem_bag",
        quality: EquipmentQualityValue::Fine,
        price: 5,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::WhiteFeatherFan,
        kind_name: "white_feather_fan",
        quality: EquipmentQualityValue::Fine,
        price: 5,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::TwinStrandSwords,
        kind_name: "twin_strand_swords",
        quality: EquipmentQualityValue::Fine,
        price: 6,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::QinggangSword,
        kind_name: "qinggang_sword",
        quality: EquipmentQualityValue::Fine,
        price: 6,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::ZhaohuangFeidian,
        kind_name: "zhaohuang_feidian",
        quality: EquipmentQualityValue::Fine,
        price: 6,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::MengdeNewBook,
        kind_name: "mengde_new_book",
        quality: EquipmentQualityValue::Fine,
        price: 6,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::IronChainLink,
        kind_name: "iron_chain_link",
        quality: EquipmentQualityValue::Fine,
        price: 6,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::FireAttackBook,
        kind_name: "fire_attack_book",
        quality: EquipmentQualityValue::Fine,
        price: 6,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::ZhangbaSnakeSpear,
        kind_name: "zhangba_snake_spear",
        quality: EquipmentQualityValue::Fine,
        price: 7,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::YitianSword,
        kind_name: "yitian_sword",
        quality: EquipmentQualityValue::Fine,
        price: 7,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::RedHare,
        kind_name: "red_hare",
        quality: EquipmentQualityValue::Fine,
        price: 7,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::SunziArtOfWar,
        kind_name: "sunzi_art_of_war",
        quality: EquipmentQualityValue::Fine,
        price: 7,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::TigerTally,
        kind_name: "tiger_tally",
        quality: EquipmentQualityValue::Rare,
        price: 7,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::GreenDragonCrescentBlade,
        kind_name: "green_dragon_crescent_blade",
        quality: EquipmentQualityValue::Rare,
        price: 8,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::SevenStarDagger,
        kind_name: "seven_star_dagger",
        quality: EquipmentQualityValue::Rare,
        price: 8,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::BaguaFormationMap,
        kind_name: "bagua_formation_map",
        quality: EquipmentQualityValue::Rare,
        price: 8,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::FangtianHalberd,
        kind_name: "fangtian_halberd",
        quality: EquipmentQualityValue::Rare,
        price: 9,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::ZhugeCrossbow,
        kind_name: "zhuge_crossbow",
        quality: EquipmentQualityValue::Rare,
        price: 9,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::TaipingEssentials,
        kind_name: "taiping_essentials",
        quality: EquipmentQualityValue::Rare,
        price: 10,
    },
    EquipmentDefinition {
        kind: EquipmentKindValue::ImperialSeal,
        kind_name: "imperial_seal",
        quality: EquipmentQualityValue::Rare,
        price: 10,
    },
];

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct EquipmentQuality {
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for EquipmentQuality {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl EquipmentQuality {
    #[constant]
    pub const COMMON: i64 = EquipmentQualityValue::Common as i64;
    #[constant]
    pub const FINE: i64 = EquipmentQualityValue::Fine as i64;
    #[constant]
    pub const RARE: i64 = EquipmentQualityValue::Rare as i64;
}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct EquipmentKind {
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for EquipmentKind {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl EquipmentKind {
    #[constant]
    pub const TALISMAN: i64 = EquipmentKindValue::Talisman as i64;
    #[constant]
    pub const XUANJIA_TALISMAN: i64 = EquipmentKindValue::XuanjiaTalisman as i64;
    #[constant]
    pub const CHIXIN_TALISMAN: i64 = EquipmentKindValue::ChixinTalisman as i64;
    #[constant]
    pub const QINGMEI_TALISMAN: i64 = EquipmentKindValue::QingmeiTalisman as i64;
    #[constant]
    pub const BRONZE_SWORD: i64 = EquipmentKindValue::BronzeSword as i64;
    #[constant]
    pub const XIAOXIAO_SEAL: i64 = EquipmentKindValue::XiaoxiaoSeal as i64;
    #[constant]
    pub const YAMEN_FLAG: i64 = EquipmentKindValue::YamenFlag as i64;
    #[constant]
    pub const HEPAI_RIBBON: i64 = EquipmentKindValue::HepaiRibbon as i64;
    #[constant]
    pub const SANCAI_TOKEN: i64 = EquipmentKindValue::SancaiToken as i64;
    #[constant]
    pub const MARCHING_MAP: i64 = EquipmentKindValue::MarchingMap as i64;
    #[constant]
    pub const LIANYING_TABLET: i64 = EquipmentKindValue::LianyingTablet as i64;
    #[constant]
    pub const FEIYU_PENDANT: i64 = EquipmentKindValue::FeiyuPendant as i64;
    #[constant]
    pub const POZHEN_DRUM: i64 = EquipmentKindValue::PozhenDrum as i64;
    #[constant]
    pub const VANGUARD_TOKEN: i64 = EquipmentKindValue::VanguardToken as i64;
    #[constant]
    pub const PURSUIT_TABLET: i64 = EquipmentKindValue::PursuitTablet as i64;
    #[constant]
    pub const TONGSHI_TOKEN: i64 = EquipmentKindValue::TongshiToken as i64;
    #[constant]
    pub const WINE_GOBLET: i64 = EquipmentKindValue::WineGoblet as i64;
    #[constant]
    pub const TONGQUE_TOKEN: i64 = EquipmentKindValue::TongqueToken as i64;
    #[constant]
    pub const MILITARY_TOKEN: i64 = EquipmentKindValue::MilitaryToken as i64;
    #[constant]
    pub const STRATEGIST_CROWN: i64 = EquipmentKindValue::StrategistCrown as i64;
    #[constant]
    pub const MARCHING_BAMBOO_SLIPS: i64 = EquipmentKindValue::MarchingBambooSlips as i64;
    #[constant]
    pub const FRUGALITY_SLIPS: i64 = EquipmentKindValue::FrugalitySlips as i64;
    #[constant]
    pub const SHENGYI_ORDER: i64 = EquipmentKindValue::ShengyiOrder as i64;
    #[constant]
    pub const WOODEN_OX: i64 = EquipmentKindValue::WoodenOx as i64;
    #[constant]
    pub const DILU_HORSE: i64 = EquipmentKindValue::DiluHorse as i64;
    #[constant]
    pub const STRATAGEM_BAG: i64 = EquipmentKindValue::StratagemBag as i64;
    #[constant]
    pub const WHITE_FEATHER_FAN: i64 = EquipmentKindValue::WhiteFeatherFan as i64;
    #[constant]
    pub const TWIN_STRAND_SWORDS: i64 = EquipmentKindValue::TwinStrandSwords as i64;
    #[constant]
    pub const QINGGANG_SWORD: i64 = EquipmentKindValue::QinggangSword as i64;
    #[constant]
    pub const ZHAOHUANG_FEIDIAN: i64 = EquipmentKindValue::ZhaohuangFeidian as i64;
    #[constant]
    pub const MENGDE_NEW_BOOK: i64 = EquipmentKindValue::MengdeNewBook as i64;
    #[constant]
    pub const IRON_CHAIN_LINK: i64 = EquipmentKindValue::IronChainLink as i64;
    #[constant]
    pub const FIRE_ATTACK_BOOK: i64 = EquipmentKindValue::FireAttackBook as i64;
    #[constant]
    pub const ZHANGBA_SNAKE_SPEAR: i64 = EquipmentKindValue::ZhangbaSnakeSpear as i64;
    #[constant]
    pub const YITIAN_SWORD: i64 = EquipmentKindValue::YitianSword as i64;
    #[constant]
    pub const RED_HARE: i64 = EquipmentKindValue::RedHare as i64;
    #[constant]
    pub const SUNZI_ART_OF_WAR: i64 = EquipmentKindValue::SunziArtOfWar as i64;
    #[constant]
    pub const TIGER_TALLY: i64 = EquipmentKindValue::TigerTally as i64;
    #[constant]
    pub const GREEN_DRAGON_CRESCENT_BLADE: i64 =
        EquipmentKindValue::GreenDragonCrescentBlade as i64;
    #[constant]
    pub const SEVEN_STAR_DAGGER: i64 = EquipmentKindValue::SevenStarDagger as i64;
    #[constant]
    pub const BAGUA_FORMATION_MAP: i64 = EquipmentKindValue::BaguaFormationMap as i64;
    #[constant]
    pub const FANGTIAN_HALBERD: i64 = EquipmentKindValue::FangtianHalberd as i64;
    #[constant]
    pub const ZHUGE_CROSSBOW: i64 = EquipmentKindValue::ZhugeCrossbow as i64;
    #[constant]
    pub const TAIPING_ESSENTIALS: i64 = EquipmentKindValue::TaipingEssentials as i64;
    #[constant]
    pub const IMPERIAL_SEAL: i64 = EquipmentKindValue::ImperialSeal as i64;

    #[func]
    fn count() -> i64 {
        EquipmentKindValue::ALL.len() as i64
    }

    #[func]
    fn is_valid_kind(kind: i64) -> bool {
        Self::is_valid(kind)
    }

    #[func]
    fn kind_name_for(kind: i64) -> GString {
        Self::kind_name(kind).unwrap_or("").into()
    }

    #[func]
    fn quality_for(kind: i64) -> i64 {
        Self::quality(kind).unwrap_or(-1)
    }

    #[func]
    fn price_for(kind: i64) -> i64 {
        Self::price(kind).unwrap_or(0)
    }
}

impl EquipmentKind {
    pub(crate) fn is_valid(kind: i64) -> bool {
        EquipmentKindValue::try_from(kind).is_ok()
    }

    pub(crate) fn kind_name(kind: i64) -> Option<&'static str> {
        EquipmentKindValue::try_from(kind)
            .ok()
            .map(EquipmentKindValue::kind_name)
    }

    pub(crate) fn quality(kind: i64) -> Option<i64> {
        EquipmentKindValue::try_from(kind)
            .ok()
            .map(|kind| kind.quality().id())
    }

    pub(crate) fn price(kind: i64) -> Option<i64> {
        EquipmentKindValue::try_from(kind)
            .ok()
            .map(EquipmentKindValue::price)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use cards3k_rs::{
        Action, Amends, Avatar, AvatarId, Card, Event, GameSession, Pattern, PatternRecognition,
        Pool, Rank, SCORE_SCALE, ScoreConfig, ScoreEffects, ScoreResult, ScoreThresholds,
        available_patterns, best_pattern, recognize_pattern, score_session,
    };
    use rand_chacha::ChaCha8Rng;
    use rand_core::{Rng, SeedableRng};

    #[test]
    fn equipment_kind_constants_are_valid_stable_ids() {
        assert_eq!(EquipmentKindValue::ALL.len(), 45);
        assert_eq!(EquipmentKind::TALISMAN, 1);
        assert_eq!(EquipmentKind::IMPERIAL_SEAL, 45);
        assert!(!EquipmentKind::is_valid(0));
        assert!(!EquipmentKind::is_valid(46));

        for (index, kind) in EquipmentKindValue::ALL.iter().enumerate() {
            let id = (index + 1) as i64;
            assert_eq!(kind.id(), id);
            assert_eq!(EquipmentKindValue::try_from(id), Ok(*kind));
            assert!(EquipmentKind::is_valid(id));
        }
    }

    #[test]
    fn equipment_definitions_have_unique_keys_and_expected_data() {
        let mut keys = BTreeSet::new();

        for kind in EquipmentKindValue::ALL {
            let definition = kind.definition();
            assert_eq!(definition.kind, kind);
            assert_eq!(
                EquipmentKind::kind_name(kind.id()),
                Some(definition.kind_name)
            );
            assert_eq!(
                EquipmentKind::quality(kind.id()),
                Some(definition.quality.id())
            );
            assert_eq!(EquipmentKind::price(kind.id()), Some(definition.price));
            assert!(keys.insert(definition.kind_name));
        }

        assert_eq!(
            EquipmentKind::quality(EquipmentKind::TONGSHI_TOKEN),
            Some(EquipmentQuality::FINE)
        );
        assert_eq!(EquipmentKind::price(EquipmentKind::TONGSHI_TOKEN), Some(7));
        assert_eq!(
            EquipmentKind::quality(EquipmentKind::IMPERIAL_SEAL),
            Some(EquipmentQuality::RARE)
        );
        assert_eq!(EquipmentKind::price(EquipmentKind::IMPERIAL_SEAL), Some(10));
        assert_eq!(
            EquipmentKindValue::Talisman.score_effect(),
            Some(ScoreEffectType::SuitPatternBonus {
                suit: Suit::Diamonds
            })
        );
        assert_eq!(
            EquipmentKindValue::TigerTally.score_effect(),
            Some(ScoreEffectType::FirstBombBetMultiplierBonus)
        );
        assert_eq!(EquipmentKindValue::TongshiToken.score_effect(), None);
        assert_eq!(EquipmentKindValue::MilitaryToken.score_effect(), None);
        assert_eq!(
            EquipmentKindValue::TaipingEssentials.score_effect(),
            Some(ScoreEffectType::StraightPatternMultiplier200)
        );
        assert_eq!(EquipmentKindValue::ImperialSeal.score_effect(), None);
        assert_eq!(
            EquipmentKindValue::TongshiToken.rule_amend(),
            Some(AmendType::EqualRankCanBeatNormal)
        );
        assert_eq!(
            EquipmentKindValue::TaipingEssentials.rule_amend(),
            Some(AmendType::GappedStraight)
        );
        assert_eq!(EquipmentKindValue::Talisman.rule_amend(), None);
        assert_eq!(
            EquipmentKindValue::MilitaryToken.strategy_power_effect(),
            Some(StrategyPowerEffectType::BattleStartBonus {
                amount: 5 * STRATEGY_POWER_SCALE
            })
        );
        assert_eq!(
            EquipmentKindValue::StrategistCrown.strategy_power_effect(),
            Some(StrategyPowerEffectType::BattleStartBonus {
                amount: 8 * STRATEGY_POWER_SCALE
            })
        );
        assert_eq!(
            EquipmentKindValue::MarchingBambooSlips.strategy_power_effect(),
            Some(StrategyPowerEffectType::TurnStartBonus {
                amount: STRATEGY_POWER_SCALE
            })
        );
        assert_eq!(
            EquipmentKindValue::FrugalitySlips.strategy_power_cost_effect(),
            Some(StrategyPowerCostEffectType::BattleStartCoefficient { delta_percent: -20 })
        );
        assert_eq!(
            EquipmentKindValue::ShengyiOrder.strategy_power_cost_effect(),
            Some(StrategyPowerCostEffectType::SkillUsedCoefficient { delta_percent: -10 })
        );
        assert_eq!(
            EquipmentKindValue::ImperialSeal.settlement_money_bonus(ScoreRank::B),
            0
        );
        assert_eq!(
            EquipmentKindValue::ImperialSeal.settlement_money_bonus(ScoreRank::A),
            1
        );
        assert_eq!(
            EquipmentKindValue::ImperialSeal.settlement_money_bonus(ScoreRank::S),
            2
        );
        assert_eq!(
            EquipmentKindValue::Talisman.settlement_money_bonus(ScoreRank::S),
            0
        );
    }

    #[test]
    fn non_strategy_equipment_has_runtime_score_rule_or_money_effect() {
        let strategy_or_skill_equipment = [
            EquipmentKindValue::MilitaryToken,
            EquipmentKindValue::StrategistCrown,
            EquipmentKindValue::MarchingBambooSlips,
            EquipmentKindValue::FrugalitySlips,
            EquipmentKindValue::ShengyiOrder,
        ];

        for kind in EquipmentKindValue::ALL {
            let has_score_effect = kind.score_effect().is_some();
            let has_rule_amend = kind.rule_amend().is_some();
            let has_money_bonus = [ScoreRank::B, ScoreRank::A, ScoreRank::S]
                .into_iter()
                .any(|rank| kind.settlement_money_bonus(rank) != 0);
            let has_strategy_power_effect = kind.strategy_power_effect().is_some()
                || kind.strategy_power_cost_effect().is_some();
            let is_strategy_or_skill = strategy_or_skill_equipment.contains(&kind);

            if is_strategy_or_skill {
                assert!(!has_score_effect, "{kind:?} should not score directly");
                assert!(!has_rule_amend, "{kind:?} should not amend card rules");
                assert!(!has_money_bonus, "{kind:?} should not grant money directly");
                assert!(
                    has_strategy_power_effect,
                    "{kind:?} should define a strategy power or skill cost effect"
                );
            } else {
                assert!(
                    has_score_effect || has_rule_amend || has_money_bonus,
                    "{kind:?} should define a runtime score, rule, or money effect"
                );
            }
        }
    }

    #[test]
    fn all_runtime_equipment_slot_combinations_survive_score_rule_and_money_systems() {
        let equipments = runtime_equipment_kinds();
        let mut checked_count = 0;

        verify_equipment_combo(&[], checked_count as u64);
        checked_count += 1;

        for first_index in 0..equipments.len() {
            let one_slot_combo = [equipments[first_index]];
            verify_equipment_combo(&one_slot_combo, checked_count as u64);
            checked_count += 1;

            for second_index in first_index..equipments.len() {
                let two_slot_combo = [equipments[first_index], equipments[second_index]];
                verify_equipment_combo(&two_slot_combo, checked_count as u64);
                checked_count += 1;

                for third_index in second_index..equipments.len() {
                    let three_slot_combo = [
                        equipments[first_index],
                        equipments[second_index],
                        equipments[third_index],
                    ];
                    verify_equipment_combo(&three_slot_combo, checked_count as u64);
                    checked_count += 1;
                }
            }
        }

        assert_eq!(
            checked_count,
            slot_combination_count_with_repetition(equipments.len(), 3)
        );
    }

    #[test]
    fn seeded_random_equipment_combinations_survive_varied_scoring_scenarios() {
        let equipments = runtime_equipment_kinds();

        for seed in 0..8_192 {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let combo = (0..rng.next_u64() % ((crate::CHARACTER_EQUIPMENT_SLOT_COUNT + 1) as u64))
                .map(|_| random_equipment(&equipments, &mut rng))
                .collect::<Vec<_>>();
            let score_config = ScoreConfig::with_thresholds(
                (rng.next_u64() % 6) as i64,
                ScoreThresholds {
                    b_score_units: 0,
                    a_score_units: 3_000 + (rng.next_u64() % 5_000) as i64,
                    s_score_units: 8_000 + (rng.next_u64() % 8_000) as i64,
                },
                SCORE_SCALE + ((rng.next_u64() % 4) as i64) * 25,
            );

            let result = score_equipment_combo(&combo, seed, score_config, &mut rng);
            assert_score_result_invariants(result, &combo);
            assert_rule_amend_invariants(&combo);
            assert_money_bonus_invariants(&combo);
        }
    }

    #[test]
    fn full_equipment_slot_combo_survives_scoring_rules_and_money_systems() {
        let equipments = runtime_equipment_kinds();
        let combo = (0..crate::CHARACTER_EQUIPMENT_SLOT_COUNT)
            .map(|index| equipments[index % equipments.len()])
            .collect::<Vec<_>>();

        assert_eq!(combo.len(), crate::CHARACTER_EQUIPMENT_SLOT_COUNT);
        verify_equipment_combo(&combo, 99);
    }

    #[test]
    fn multi_equipment_multipliers_add_matching_multiplier_bonuses() {
        let combo = [
            EquipmentKindValue::BronzeSword,
            EquipmentKindValue::MarchingMap,
            EquipmentKindValue::TaipingEssentials,
        ];
        let result = score_equipment_combo_with_patterns(
            &combo,
            ScoreConfig::default(),
            vec![high_straight()],
            Some(Pattern::new_single(standard(Suit::Clubs, Rank::Nine))),
            0,
            0,
        );

        assert_eq!(result.pattern_score_units, 800);
        assert_eq!(result.skill_score_units, 2_200);
        assert_eq!(result.rating_score_units, 3_000);
    }

    fn verify_equipment_combo(combo: &[EquipmentKindValue], seed: u64) {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let result = score_equipment_combo(combo, seed, ScoreConfig::default(), &mut rng);
        assert_score_result_invariants(result, combo);
        assert_rule_amend_invariants(combo);
        assert_money_bonus_invariants(combo);
    }

    fn score_equipment_combo(
        combo: &[EquipmentKindValue],
        seed: u64,
        score_config: ScoreConfig,
        rng: &mut impl Rng,
    ) -> ScoreResult {
        let patterns = varied_player_patterns(rng);
        let opponent_pattern = match rng.next_u64() % 3 {
            0 => None,
            1 => Some(Pattern::new_single(standard(Suit::Clubs, Rank::King))),
            _ => Some(pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds)),
        };
        let enemy_card_count = (rng.next_u64() % 16) as usize;

        score_equipment_combo_with_patterns(
            combo,
            score_config,
            patterns,
            opponent_pattern,
            enemy_card_count,
            seed,
        )
    }

    fn score_equipment_combo_with_patterns(
        combo: &[EquipmentKindValue],
        score_config: ScoreConfig,
        patterns: Vec<Pattern>,
        opponent_pattern: Option<Pattern>,
        enemy_card_count: usize,
        seed: u64,
    ) -> ScoreResult {
        let mut player = Avatar::with_pool(AvatarId::new(1), Pool::new());
        player.set_score_effects(score_effects_for(combo));
        player.set_amends(rule_amends_for(combo));
        let opponent = Avatar::with_pool(AvatarId::new(2), Pool::new());
        let mut session = GameSession::new_with_seed_and_initial_draw_count_and_score_config(
            [player, opponent],
            seed,
            0,
            score_config,
        );

        if enemy_card_count > 0 {
            session
                .avatar_mut(AvatarId::new(2))
                .expect("enemy")
                .receive_cards(enemy_cards(enemy_card_count));
        }

        if let Some(pattern) = opponent_pattern {
            session.push_back_event(Event::CardsPlayed {
                avatar_id: AvatarId::new(2),
                pattern,
            });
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

    fn score_effects_for(combo: &[EquipmentKindValue]) -> ScoreEffects {
        ScoreEffects::from_types(
            combo
                .iter()
                .copied()
                .filter_map(EquipmentKindValue::score_effect),
        )
    }

    fn rule_amends_for(combo: &[EquipmentKindValue]) -> Amends {
        Amends::from_types(
            combo
                .iter()
                .copied()
                .filter_map(EquipmentKindValue::rule_amend),
        )
    }

    fn assert_score_result_invariants(result: ScoreResult, combo: &[EquipmentKindValue]) {
        assert!(result.pattern_score_units >= 0, "{combo:?}");
        assert!(result.skill_score_units >= 0, "{combo:?}");
        assert!(result.enemy_remain_score_units >= 0, "{combo:?}");
        assert!(
            result.rating_score_units
                >= result.pattern_score_units
                    + result.skill_score_units
                    + result.enemy_remain_score_units,
            "{combo:?}: {result:?}"
        );
        assert!(
            result.settlement_score_units >= result.rating_score_units,
            "{combo:?}: {result:?}"
        );
        assert!(
            result.bet_multiplier >= SCORE_SCALE,
            "{combo:?}: {result:?}"
        );
        assert!(
            result.settlement_score_units < 10_000_000,
            "{combo:?}: {result:?}"
        );
    }

    fn assert_rule_amend_invariants(combo: &[EquipmentKindValue]) {
        let amends = rule_amends_for(combo);
        let gapped_cards = [
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Eight),
        ];
        let gapped_result = recognize_pattern(None, &gapped_cards, &amends);
        assert_eq!(
            matches!(gapped_result, PatternRecognition::Recognized(_)),
            combo.contains(&EquipmentKindValue::TaipingEssentials),
            "{combo:?}"
        );

        let equal_pair_opponent = pair_with_suits(Rank::Seven, Suit::Clubs, Suit::Diamonds);
        let equal_pair_cards = [
            standard(Suit::Hearts, Rank::Seven),
            standard(Suit::Spades, Rank::Seven),
        ];
        assert_eq!(
            best_pattern(&equal_pair_cards, Some(&equal_pair_opponent), &amends).is_some(),
            combo.contains(&EquipmentKindValue::TongshiToken),
            "{combo:?}"
        );

        let patterns = available_patterns(&varied_hand(), &amends);
        assert!(!patterns.is_empty(), "{combo:?}");
    }

    fn assert_money_bonus_invariants(combo: &[EquipmentKindValue]) {
        let b_bonus = settlement_money_bonus_for(combo, ScoreRank::B);
        let a_bonus = settlement_money_bonus_for(combo, ScoreRank::A);
        let s_bonus = settlement_money_bonus_for(combo, ScoreRank::S);

        assert_eq!(b_bonus, 0, "{combo:?}");
        assert!(a_bonus >= b_bonus, "{combo:?}");
        assert!(s_bonus >= a_bonus, "{combo:?}");
        assert_eq!(
            a_bonus,
            combo
                .iter()
                .filter(|kind| **kind == EquipmentKindValue::ImperialSeal)
                .count() as i64,
            "{combo:?}"
        );
        assert_eq!(s_bonus, a_bonus * 2, "{combo:?}");
    }

    fn settlement_money_bonus_for(combo: &[EquipmentKindValue], rank: ScoreRank) -> i64 {
        combo
            .iter()
            .copied()
            .map(|kind| kind.settlement_money_bonus(rank))
            .sum()
    }

    fn runtime_equipment_kinds() -> Vec<EquipmentKindValue> {
        EquipmentKindValue::ALL
            .into_iter()
            .filter(|kind| !strategy_or_skill_equipment(*kind))
            .collect()
    }

    fn strategy_or_skill_equipment(kind: EquipmentKindValue) -> bool {
        matches!(
            kind,
            EquipmentKindValue::MilitaryToken
                | EquipmentKindValue::StrategistCrown
                | EquipmentKindValue::MarchingBambooSlips
                | EquipmentKindValue::FrugalitySlips
                | EquipmentKindValue::ShengyiOrder
        )
    }

    fn random_equipment(kinds: &[EquipmentKindValue], rng: &mut impl Rng) -> EquipmentKindValue {
        kinds[(rng.next_u64() as usize) % kinds.len()]
    }

    fn varied_player_patterns(rng: &mut impl Rng) -> Vec<Pattern> {
        let mut patterns = vec![
            pair_with_suits(Rank::Eight, Suit::Hearts, Suit::Spades),
            three_with_one(Rank::Seven, standard(Suit::Spades, Rank::Nine)),
            high_straight(),
            long_straight(),
            pair_sequence_4(),
            airplane_with_single_wings(),
            bomb(Rank::King),
            Pattern::new_single(Card::new_wildcard(Rank::Three).expect("wildcard")),
            Pattern::new_single(standard(Suit::Hearts, Rank::Ace)),
        ];

        for index in (1..patterns.len()).rev() {
            let swap_index = (rng.next_u64() as usize) % (index + 1);
            patterns.swap(index, swap_index);
        }
        patterns.truncate(3 + (rng.next_u64() as usize % 5));
        patterns
    }

    fn varied_hand() -> Vec<Card> {
        vec![
            standard(Suit::Clubs, Rank::Three),
            standard(Suit::Diamonds, Rank::Four),
            standard(Suit::Hearts, Rank::Five),
            standard(Suit::Spades, Rank::Six),
            standard(Suit::Clubs, Rank::Eight),
            standard(Suit::Hearts, Rank::Seven),
            standard(Suit::Spades, Rank::Seven),
            standard(Suit::Clubs, Rank::King),
            standard(Suit::Diamonds, Rank::King),
            standard(Suit::Hearts, Rank::King),
            standard(Suit::Spades, Rank::King),
        ]
    }

    fn pair_with_suits(rank: Rank, first_suit: Suit, second_suit: Suit) -> Pattern {
        Pattern::new_pair([standard(first_suit, rank), standard(second_suit, rank)]).expect("pair")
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

    fn bomb(rank: Rank) -> Pattern {
        Pattern::new_bomb([
            standard(Suit::Clubs, rank),
            standard(Suit::Diamonds, rank),
            standard(Suit::Hearts, rank),
            standard(Suit::Spades, rank),
        ])
        .expect("bomb")
    }

    fn enemy_cards(count: usize) -> Vec<Card> {
        (0..count)
            .map(|index| {
                let rank = match index % 8 {
                    0 => Rank::Three,
                    1 => Rank::Four,
                    2 => Rank::Five,
                    3 => Rank::Six,
                    4 => Rank::Seven,
                    5 => Rank::Eight,
                    6 => Rank::Nine,
                    _ => Rank::Ten,
                };
                standard(Suit::Spades, rank)
            })
            .collect()
    }

    fn standard(suit: Suit, rank: Rank) -> Card {
        Card::new_standard(suit, rank).expect("standard card")
    }

    fn slot_combination_count_with_repetition(item_count: usize, max_choose_count: usize) -> usize {
        (0..=max_choose_count)
            .map(|choose_count| combination_count_with_repetition(item_count, choose_count))
            .sum()
    }

    fn combination_count_with_repetition(item_count: usize, choose_count: usize) -> usize {
        match choose_count {
            0 => 1,
            _ => {
                (item_count..item_count + choose_count).product::<usize>() / factorial(choose_count)
            }
        }
    }

    fn factorial(value: usize) -> usize {
        (1..=value).product()
    }
}
