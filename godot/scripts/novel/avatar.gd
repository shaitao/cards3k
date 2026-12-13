class_name Avatar
extends Node2D

@export var sprite: Sprite2D
@export var fade_seconds: float = 0.25

const NORMAL_TINT: Color = Color(1.0, 1.0, 1.0, 1.0)
const INACTIVE_TINT: Color = Color(0.65, 0.65, 0.65, 1.0)

# Duel-only portraits use negative IDs, separate from the engine's character kinds and -1 (unknown).
enum DuelPortrait { DRAGON = -2, WHALE = -3, QW = -4, DRAGON_WHALE = -5 }

const AVATARS: Dictionary = {
	DuelPortrait.DRAGON: preload("res://images/character/ppo_dragon.webp"),
	DuelPortrait.DRAGON_WHALE: preload("res://images/character/grppo_dragon_whale.webp"),
	DuelPortrait.WHALE: preload("res://images/character/grpo_whale.webp"),
	DuelPortrait.QW: preload("res://images/character/gspo_qw.webp"),
	CharacterKind.ZHANG_JUE: preload("res://images/character/zhang_jue.webp"),
	CharacterKind.NANHUA_IMMORTAL: preload("res://images/character/nanhua_immortal.webp"),
	CharacterKind.JUNIOR_SISTER: preload("res://images/character/junior_sister.webp"),
	CharacterKind.REFUGEE: preload("res://images/character/refugee.webp"),
	CharacterKind.BANDIT_LEADER: preload("res://images/character/bandit_leader.webp"),
	CharacterKind.REFUGEE_A: preload("res://images/character/refugee_a.webp"),
	CharacterKind.REFUGEE_B: preload("res://images/character/refugee_b.webp"),
	CharacterKind.SU_LING: preload("res://images/character/su_ling.webp"),
	CharacterKind.OFFICER_LEADER: preload("res://images/character/bandit_leader.webp"),
	CharacterKind.ZHAO_PRIVATE_SOLDIER: preload("res://images/character/bandit_leader.webp"),
	CharacterKind.STEWARD_LU: preload("res://images/character/bandit_leader.webp"),
	CharacterKind.ZHAO_YONG: preload("res://images/character/bandit_leader.webp"),
}

const DISPLAY_NAME_KEYS: Dictionary = {
	CharacterKind.ZHANG_JUE: "avatar.zhang_jue",
	CharacterKind.NANHUA_IMMORTAL: "avatar.nanhua_immortal",
	CharacterKind.JUNIOR_SISTER: "avatar.junior_sister",
	CharacterKind.REFUGEE: "avatar.refugee",
	CharacterKind.BANDIT_LEADER: "avatar.bandit_leader",
	CharacterKind.REFUGEE_A: "avatar.refugee_a",
	CharacterKind.REFUGEE_B: "avatar.refugee_b",
	CharacterKind.SU_LING: "avatar.su_ling",
	CharacterKind.OFFICER_LEADER: "speaker.officer_leader",
	CharacterKind.ZHAO_PRIVATE_SOLDIER: "speaker.zhao_private_soldier",
	CharacterKind.STEWARD_LU: "speaker.steward_lu",
	CharacterKind.ZHAO_YONG: "speaker.zhao_yong",
}

const DEFAULT_DISPLAY_NAMES: Dictionary = {
	DuelPortrait.DRAGON: "龙娘",
	DuelPortrait.DRAGON_WHALE: "龙鲸娘",
	DuelPortrait.WHALE: "鲸鱼娘",
	DuelPortrait.QW: "QW娘",
	CharacterKind.ZHANG_JUE: "张角",
	CharacterKind.NANHUA_IMMORTAL: "南华仙人",
	CharacterKind.JUNIOR_SISTER: "小师妹",
	CharacterKind.REFUGEE: "流民",
	CharacterKind.BANDIT_LEADER: "强盗首领",
	CharacterKind.REFUGEE_A: "饥民甲",
	CharacterKind.REFUGEE_B: "饥民乙",
	CharacterKind.SU_LING: "苏绫",
	CharacterKind.OFFICER_LEADER: "官差头目",
	CharacterKind.ZHAO_PRIVATE_SOLDIER: "赵府私兵",
	CharacterKind.STEWARD_LU: "鲁管事",
	CharacterKind.ZHAO_YONG: "赵庸",
	CharacterKind.DIAO_CHAN: "貂蝉",
	CharacterKind.LV_BU: "吕布",
}

const SPEAKER_ALIAS_IDS: Dictionary = {
	"饥民丙": CharacterKind.REFUGEE,
	"灾民老妇": CharacterKind.REFUGEE,
	"灾民甲": CharacterKind.REFUGEE_A,
	"灾民乙": CharacterKind.REFUGEE_B,
	"灾民妇人": CharacterKind.REFUGEE,
	"被关女子": CharacterKind.REFUGEE_B,
	"被救女子": CharacterKind.REFUGEE_B,
	"官差头目": CharacterKind.BANDIT_LEADER,
	"赵府私兵": CharacterKind.BANDIT_LEADER,
	"鲁管事": CharacterKind.BANDIT_LEADER,
	"赵庸": CharacterKind.BANDIT_LEADER,
}

const SPEAKER_ALIAS_KEYS: Dictionary = {
	"avatar.refugee_c": CharacterKind.REFUGEE,
	"speaker.refugee_old_woman": CharacterKind.REFUGEE,
	"speaker.disaster_refugee_a": CharacterKind.REFUGEE_A,
	"speaker.disaster_refugee_b": CharacterKind.REFUGEE_B,
	"speaker.refugee_woman": CharacterKind.REFUGEE,
	"speaker.captive_woman": CharacterKind.REFUGEE_B,
	"speaker.rescued_woman": CharacterKind.REFUGEE_B,
	"speaker.officer_leader": CharacterKind.BANDIT_LEADER,
	"speaker.zhao_private_soldier": CharacterKind.BANDIT_LEADER,
	"speaker.steward_lu": CharacterKind.BANDIT_LEADER,
	"speaker.zhao_yong": CharacterKind.BANDIT_LEADER,
}

const SPEAKER_NAME_KEYS: Dictionary = {
	"饥民丙": "avatar.refugee_c",
	"灾民老妇": "speaker.refugee_old_woman",
	"灾民甲": "speaker.disaster_refugee_a",
	"灾民乙": "speaker.disaster_refugee_b",
	"灾民妇人": "speaker.refugee_woman",
	"被关女子": "speaker.captive_woman",
	"被救女子": "speaker.rescued_woman",
	"官差头目": "speaker.officer_leader",
	"赵府私兵": "speaker.zhao_private_soldier",
	"鲁管事": "speaker.steward_lu",
	"赵庸": "speaker.zhao_yong",
}

const KIND_IDS: Dictionary = {
	"diao_chan": CharacterKind.DIAO_CHAN,
	"lv_bu": CharacterKind.LV_BU,
	"zhang_jue": CharacterKind.ZHANG_JUE,
	"nan_hua": CharacterKind.NANHUA_IMMORTAL,
	"junior_sister": CharacterKind.JUNIOR_SISTER,
	"refugee": CharacterKind.REFUGEE,
	"refugee_a": CharacterKind.REFUGEE_A,
	"refugee_b": CharacterKind.REFUGEE_B,
	"bandit_leader": CharacterKind.BANDIT_LEADER,
	"officer_leader": CharacterKind.OFFICER_LEADER,
	"zhao_private_soldier": CharacterKind.ZHAO_PRIVATE_SOLDIER,
	"steward_lu": CharacterKind.STEWARD_LU,
	"zhao_yong": CharacterKind.ZHAO_YONG,
	"su_ling": CharacterKind.SU_LING,
}

var avatar_id: int = CharacterKind.ZHANG_JUE
var screen_x: float = 0.0
var pose_name: String = "normal"
var _tone_tween: Tween
static var _speaker_lookup_locale: String = "<unset>"
static var _speaker_display_name_lookup: Dictionary = {}
static var _speaker_id_lookup: Dictionary = {}


func _ready() -> void:
	modulate.a = 0.0


static func display_name(id: int, fallback: String = "对手") -> String:
	var key := str(DISPLAY_NAME_KEYS.get(id, ""))
	if not key.is_empty():
		var translated := _translated_message(key)
		if translated != key:
			return translated

	return str(DEFAULT_DISPLAY_NAMES.get(id, fallback))


static func id_from_speaker_name(speaker_name: String, fallback: int = -1) -> int:
	if speaker_name.is_empty():
		return fallback

	_ensure_speaker_lookup()
	return int(_speaker_id_lookup.get(speaker_name, fallback))


static func speaker_display_name(speaker_name: String) -> String:
	if speaker_name.is_empty():
		return ""

	_ensure_speaker_lookup()
	var cached := str(_speaker_display_name_lookup.get(speaker_name, ""))
	if not cached.is_empty():
		return cached

	var key := str(SPEAKER_NAME_KEYS.get(speaker_name, ""))
	if not key.is_empty():
		var t := _translated_message(key)
		if t != key:
			return t

	var translated := _translated_message(speaker_name)
	return translated if translated != speaker_name else speaker_name


static func _ensure_speaker_lookup() -> void:
	var locale := TranslationServer.get_locale()
	if _speaker_lookup_locale == locale:
		return

	_speaker_lookup_locale = locale
	_speaker_display_name_lookup = {}
	_speaker_id_lookup = {}

	for id: int in DEFAULT_DISPLAY_NAMES.keys():
		var current_name := display_name(id)
		var default_name := str(DEFAULT_DISPLAY_NAMES.get(id, ""))
		var display_key := str(DISPLAY_NAME_KEYS.get(id, ""))
		_speaker_id_lookup[current_name] = id
		_speaker_display_name_lookup[current_name] = current_name
		if not display_key.is_empty():
			_speaker_id_lookup[display_key] = id
			_speaker_display_name_lookup[display_key] = current_name
		if not default_name.is_empty():
			_speaker_id_lookup[default_name] = id
			_speaker_display_name_lookup[default_name] = current_name

	for speaker_name: String in SPEAKER_NAME_KEYS.keys():
		var speaker_key := str(SPEAKER_NAME_KEYS[speaker_name])
		var translated_speaker_name := _translated_message(speaker_key)
		var resolved_speaker_name := translated_speaker_name if translated_speaker_name != speaker_key else speaker_name
		_speaker_display_name_lookup[speaker_name] = resolved_speaker_name
		_speaker_display_name_lookup[speaker_key] = resolved_speaker_name

	for alias_key: String in SPEAKER_ALIAS_KEYS.keys():
		var alias_id := int(SPEAKER_ALIAS_KEYS[alias_key])
		_speaker_id_lookup[alias_key] = alias_id
		_speaker_id_lookup[_translated_message(alias_key)] = alias_id

	for speaker_name: String in SPEAKER_ALIAS_IDS.keys():
		_speaker_id_lookup[speaker_name] = int(SPEAKER_ALIAS_IDS[speaker_name])


static func _translated_message(key: String) -> String:
	return str(TranslationServer.translate(key))


static func id_from_kind(kind: String, fallback: int = CharacterKind.ZHANG_JUE) -> int:
	return int(KIND_IDS.get(kind, fallback))


func setup(id: int, x_position: float = 0.0, pose: String = "normal", target_height: float = 700.0) -> bool:
	avatar_id = id
	screen_x = x_position
	pose_name = pose

	if sprite == null:
		push_error("Avatar.sprite is not assigned.")
		return false

	var texture: Texture2D = AVATARS.get(id)
	if texture == null:
		push_warning("Unknown avatar id: %s" % id)
		return false

	sprite.texture = texture
	_fit_to_height(target_height)
	return true


func fade_in(duration: float = fade_seconds) -> void:
	visible = true
	modulate.a = 0.0
	await _fade_to(1.0, duration)


func fade_out(duration: float = fade_seconds) -> void:
	await _fade_to(0.0, duration)


func set_target_height(target_height: float) -> void:
	_fit_to_height(target_height)


func set_speaking(is_speaking: bool, duration: float = fade_seconds) -> void:
	var target_color := NORMAL_TINT if is_speaking else INACTIVE_TINT
	if _tone_tween != null and _tone_tween.is_valid():
		_tone_tween.kill()
	_tone_tween = null

	if duration <= 0.0:
		modulate.r = target_color.r
		modulate.g = target_color.g
		modulate.b = target_color.b
		return

	_tone_tween = create_tween()
	_tone_tween.tween_property(self, "modulate:r", target_color.r, duration)
	_tone_tween.parallel().tween_property(self, "modulate:g", target_color.g, duration)
	_tone_tween.parallel().tween_property(self, "modulate:b", target_color.b, duration)
	_tone_tween.finished.connect(func() -> void:
		_tone_tween = null
	)


func _fit_to_height(target_height: float) -> void:
	if sprite == null or sprite.texture == null:
		return

	var texture_size := sprite.texture.get_size()
	if texture_size.y <= 0.0:
		return

	var scale_factor := target_height / texture_size.y
	sprite.centered = true
	sprite.scale = Vector2.ONE * scale_factor
	sprite.position = Vector2(0.0, -texture_size.y * scale_factor * 0.5)


func _fade_to(alpha: float, duration: float) -> void:
	if duration <= 0.0:
		modulate.a = alpha
		return

	var tween := create_tween()
	tween.tween_property(self, "modulate:a", alpha, duration)
	await tween.finished
