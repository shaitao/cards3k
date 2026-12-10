class_name ShopItem
extends MarginContainer

signal selected(item: ShopItem)

const ICON_PATH_FORMAT := "res://images/item/%s.webp"

var equipment_kind: int = EquipmentKind.TALISMAN:
    get:
        return _equipment_kind
    set(value):
        setup(value)

@export var name_label: Label
@export var price_label: Label
@export var icon_rect: TextureRect
@export var slot_panel: PanelContainer
@export var hit_button: Button
@export var normal_slot_style: StyleBox
@export var rare_slot_style: StyleBox

var _equipment_kind: int = EquipmentKind.TALISMAN
var _kind_name: String = ""
var _price: int = 0
var _quality: int = EquipmentQuality.COMMON
var _icon: Texture2D


func _ready() -> void:
    if hit_button != null and not hit_button.pressed.is_connected(_on_hit_button_pressed):
        hit_button.pressed.connect(_on_hit_button_pressed)
    setup(_equipment_kind)


func setup(kind: int) -> bool:
    if not EquipmentKind.is_valid_kind(kind):
        push_warning("Unknown equipment kind: %s" % kind)
        return false

    _equipment_kind = kind
    _kind_name = EquipmentKind.kind_name_for(kind)
    _price = EquipmentKind.price_for(kind)
    _quality = EquipmentKind.quality_for(kind)
    _icon = load(ICON_PATH_FORMAT % _kind_name) as Texture2D
    if _icon == null:
        push_warning("Missing equipment icon: %s" % (ICON_PATH_FORMAT % _kind_name))

    _apply_state()
    return true


func _apply_state() -> void:
    if name_label != null:
        name_label.text = display_name()
    if price_label != null:
        price_label.text = str(_price)
    if icon_rect != null:
        icon_rect.texture = _icon
        icon_rect.modulate = Color.WHITE if _icon != null else Color(1.0, 1.0, 1.0, 0.25)
    if slot_panel != null:
        var slot_style := rare_slot_style if _quality == EquipmentQuality.RARE else normal_slot_style
        if slot_style != null:
            slot_panel.add_theme_stylebox_override("panel", slot_style)


func display_name() -> String:
    return display_name_for_kind(_equipment_kind, _kind_name)


static func display_name_for_kind(kind: int, fallback: String = "") -> String:
    match kind:
        EquipmentKind.TALISMAN:
            return TranslationServer.translate("符箓")
        EquipmentKind.XUANJIA_TALISMAN:
            return TranslationServer.translate("玄甲符")
        EquipmentKind.CHIXIN_TALISMAN:
            return TranslationServer.translate("赤心符")
        EquipmentKind.QINGMEI_TALISMAN:
            return TranslationServer.translate("青梅符")
        EquipmentKind.BRONZE_SWORD:
            return TranslationServer.translate("青铜剑")
        EquipmentKind.XIAOXIAO_SEAL:
            return TranslationServer.translate("小校印")
        EquipmentKind.YAMEN_FLAG:
            return TranslationServer.translate("牙门旗")
        EquipmentKind.HEPAI_RIBBON:
            return TranslationServer.translate("合牌绶")
        EquipmentKind.SANCAI_TOKEN:
            return TranslationServer.translate("三才令")
        EquipmentKind.MARCHING_MAP:
            return TranslationServer.translate("行军图")
        EquipmentKind.LIANYING_TABLET:
            return TranslationServer.translate("连营札")
        EquipmentKind.FEIYU_PENDANT:
            return TranslationServer.translate("飞羽佩")
        EquipmentKind.POZHEN_DRUM:
            return TranslationServer.translate("破阵鼓")
        EquipmentKind.VANGUARD_TOKEN:
            return TranslationServer.translate("先锋令")
        EquipmentKind.PURSUIT_TABLET:
            return TranslationServer.translate("追击牌")
        EquipmentKind.TONGSHI_TOKEN:
            return TranslationServer.translate("同势令")
        EquipmentKind.WINE_GOBLET:
            return TranslationServer.translate("酒爵")
        EquipmentKind.TONGQUE_TOKEN:
            return TranslationServer.translate("铜雀令")
        EquipmentKind.MILITARY_TOKEN:
            return TranslationServer.translate("军令牌")
        EquipmentKind.STRATEGIST_CROWN:
            return TranslationServer.translate("策士冠")
        EquipmentKind.MARCHING_BAMBOO_SLIPS:
            return TranslationServer.translate("行军竹简")
        EquipmentKind.FRUGALITY_SLIPS:
            return TranslationServer.translate("节用简")
        EquipmentKind.SHENGYI_ORDER:
            return TranslationServer.translate("省役令")
        EquipmentKind.WOODEN_OX:
            return TranslationServer.translate("木牛流马")
        EquipmentKind.DILU_HORSE:
            return TranslationServer.translate("的卢")
        EquipmentKind.STRATAGEM_BAG:
            return TranslationServer.translate("锦囊妙计")
        EquipmentKind.WHITE_FEATHER_FAN:
            return TranslationServer.translate("白羽扇")
        EquipmentKind.TWIN_STRAND_SWORDS:
            return TranslationServer.translate("雌雄双股剑")
        EquipmentKind.QINGGANG_SWORD:
            return TranslationServer.translate("青釭剑")
        EquipmentKind.ZHAOHUANG_FEIDIAN:
            return TranslationServer.translate("爪黄飞电")
        EquipmentKind.MENGDE_NEW_BOOK:
            return TranslationServer.translate("孟德新书")
        EquipmentKind.IRON_CHAIN_LINK:
            return TranslationServer.translate("铁索连环")
        EquipmentKind.FIRE_ATTACK_BOOK:
            return TranslationServer.translate("火攻书")
        EquipmentKind.ZHANGBA_SNAKE_SPEAR:
            return TranslationServer.translate("丈八蛇矛")
        EquipmentKind.YITIAN_SWORD:
            return TranslationServer.translate("倚天剑")
        EquipmentKind.RED_HARE:
            return TranslationServer.translate("赤兔马")
        EquipmentKind.SUNZI_ART_OF_WAR:
            return TranslationServer.translate("孙子兵法")
        EquipmentKind.TIGER_TALLY:
            return TranslationServer.translate("虎符")
        EquipmentKind.GREEN_DRAGON_CRESCENT_BLADE:
            return TranslationServer.translate("青龙偃月刀")
        EquipmentKind.SEVEN_STAR_DAGGER:
            return TranslationServer.translate("七星宝刀")
        EquipmentKind.BAGUA_FORMATION_MAP:
            return TranslationServer.translate("八卦阵图")
        EquipmentKind.FANGTIAN_HALBERD:
            return TranslationServer.translate("方天画戟")
        EquipmentKind.ZHUGE_CROSSBOW:
            return TranslationServer.translate("诸葛连弩")
        EquipmentKind.TAIPING_ESSENTIALS:
            return TranslationServer.translate("太平要术")
        EquipmentKind.IMPERIAL_SEAL:
            return TranslationServer.translate("玉玺")
        _:
            return fallback


func description() -> String:
    match _equipment_kind:
        EquipmentKind.TALISMAN:
            return tr("打出方块花色牌时，每张方块使当前牌型得分额外 +1。")
        EquipmentKind.XUANJIA_TALISMAN:
            return tr("打出黑桃花色牌时，每张黑桃使当前牌型得分额外 +1。")
        EquipmentKind.CHIXIN_TALISMAN:
            return tr("打出红桃花色牌时，每张红桃使当前牌型得分额外 +1。")
        EquipmentKind.QINGMEI_TALISMAN:
            return tr("打出梅花花色牌时，每张梅花使当前牌型得分额外 +1。")
        EquipmentKind.BRONZE_SWORD:
            return tr("打出包含 A 的牌型时，当前牌型积分 x 1.5。重复装备时倍率增量相加。")
        EquipmentKind.XIAOXIAO_SEAL:
            return tr("打出包含 3~9 的牌型时，每张 3~9 使当前牌型额外 +1。")
        EquipmentKind.YAMEN_FLAG:
            return tr("打出包含 10~2 的牌型时，每张对应牌使当前牌型额外 +1。")
        EquipmentKind.HEPAI_RIBBON:
            return tr("打出对子时，当前牌型额外 +2。")
        EquipmentKind.SANCAI_TOKEN:
            return tr("打出三张、三带一、三带二时，当前牌型额外 +3。")
        EquipmentKind.MARCHING_MAP:
            return tr("打出顺子时，当前牌型额外 +4。")
        EquipmentKind.LIANYING_TABLET:
            return tr("打出连对时，当前牌型额外 +4。")
        EquipmentKind.FEIYU_PENDANT:
            return tr("打出飞机、飞机带单、飞机带双时，当前牌型额外 +5。")
        EquipmentKind.POZHEN_DRUM:
            return tr("成功压制敌方牌型时，本次额外 +2。")
        EquipmentKind.VANGUARD_TOKEN:
            return tr("玩家本局第一次成功压制敌方牌型时，额外 +6。")
        EquipmentKind.PURSUIT_TABLET:
            return tr("成功压制敌方牌型后，若敌方剩余手牌不少于 8 张，本次额外 +3。")
        EquipmentKind.TONGSHI_TOKEN:
            return tr("普通牌型点数相同时也可以压制敌方同牌型。")
        EquipmentKind.WINE_GOBLET:
            return tr("打出包含红桃的对子时，当前牌型额外 +3。")
        EquipmentKind.TONGQUE_TOKEN:
            return tr("胜利后结算积分 x 1.2，并参与评级判断。重复装备时倍率增量相加。")
        EquipmentKind.MILITARY_TOKEN:
            return tr("开局策力 +5。")
        EquipmentKind.STRATEGIST_CROWN:
            return tr("开局策力 +8。")
        EquipmentKind.MARCHING_BAMBOO_SLIPS:
            return tr("每回合开始时，策力恢复额外 +1。")
        EquipmentKind.FRUGALITY_SLIPS:
            return tr("所有技能策力消耗 -20%。")
        EquipmentKind.SHENGYI_ORDER:
            return tr("每使用一次技能时，该技能下次的策力消耗 -10%，最低为 1，对局结束后恢复。")
        EquipmentKind.WOODEN_OX:
            return tr("胜利后，敌方剩牌的得分 x 1.5。重复装备时倍率增量相加。")
        EquipmentKind.DILU_HORSE:
            return tr("若本局评级积分达到 A 但未达到 S，额外 x 1.4。重复装备时倍率增量相加。")
        EquipmentKind.STRATAGEM_BAG:
            return tr("万能牌参与组成合法牌型时，当前牌型额外 +4。")
        EquipmentKind.WHITE_FEATHER_FAN:
            return tr("本局每次打出飞机带单或飞机带双时，翅膀牌分从每张 0.5 提高到每张 1。")
        EquipmentKind.TWIN_STRAND_SWORDS:
            return tr("打出对子时额外 +2；打出连对时，每组对子额外 +1。")
        EquipmentKind.QINGGANG_SWORD:
            return tr("成功压制敌方牌型时，若本次牌数少于或等于敌方牌数，额外 +3。")
        EquipmentKind.ZHAOHUANG_FEIDIAN:
            return tr("最后一手打出顺子、连对或飞机并获胜时，额外 +8。")
        EquipmentKind.MENGDE_NEW_BOOK:
            return tr("本局每种不同牌型首次成功打出时，额外 +2，最高 +12。")
        EquipmentKind.IRON_CHAIN_LINK:
            return tr("打出连对时，若连对组数不少于 4 组，额外 +8。")
        EquipmentKind.FIRE_ATTACK_BOOK:
            return tr("打出顺子时，若顺子长度不少于 7 张，额外 +8。")
        EquipmentKind.ZHANGBA_SNAKE_SPEAR:
            return tr("打出三带一或三带二时，当前牌型额外 +5；若带牌中包含黑桃，再额外 +2。")
        EquipmentKind.YITIAN_SWORD:
            return tr("打出包含 K 或 A 的顺子时，当前顺子额外 +6。")
        EquipmentKind.RED_HARE:
            return tr("胜利时若敌方剩余手牌不少于 8 张，额外 +10。")
        EquipmentKind.SUNZI_ART_OF_WAR:
            return tr("玩家打出的第一个炸弹或王炸额外 +12；之后的炸弹不再触发。")
        EquipmentKind.TIGER_TALLY:
            return tr("本局首次打出炸弹后，结算倍率 +0.5。重复装备时倍率增量相加。")
        EquipmentKind.GREEN_DRAGON_CRESCENT_BLADE:
            return tr("打出三张、三带一、三带二时，若三张主体点数为 J 或以上，当前牌型额外 +6。")
        EquipmentKind.SEVEN_STAR_DAGGER:
            return tr("打出炸弹或王炸时，当前牌型额外 +8。")
        EquipmentKind.BAGUA_FORMATION_MAP:
            return tr("本局玩家若至少打出过顺子、连对、飞机各 1 次，赛后额外 +15。")
        EquipmentKind.FANGTIAN_HALBERD:
            return tr("打出单张 A、2、小王或大王压制敌方单张时，本次额外 +8。")
        EquipmentKind.ZHUGE_CROSSBOW:
            return tr("连对和飞机的基础牌型得分 x 1.5。重复装备时倍率增量相加。")
        EquipmentKind.TAIPING_ESSENTIALS:
            return tr("出顺子时，中间可以最多间隔一个数；所有顺子得分变为 2 倍。")
        EquipmentKind.IMPERIAL_SEAL:
            return tr("获得 S 评价时，额外获得 2 铜币；获得 A 评价时，额外获得 1 铜币。")
        _:
            return ""
func price() -> int:
    return _price


func icon_texture() -> Texture2D:
    return _icon


func _on_hit_button_pressed() -> void:
    selected.emit(self)
