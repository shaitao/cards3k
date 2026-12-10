class_name EquipmentFloatEffect
extends "res://scripts/effect/float_effect.gd"

const SCENE_PATH := "res://scenes/battle/effect/EquipmentFloatEffect.tscn"
const EQUIPMENT_COLOR := "f6d37a"
const DETAIL_COLOR := "d7f6d2"

@export var icon_texture: Texture2D
@export var message: String = ""
@export var detail: String = ""

@export var icon_rect: TextureRect
@export var message_label: RichTextLabel


func _init() -> void:
    move_vector = Vector2(-100.0, 0.0)
    screen_position = Vector2(0.6, -0.3)
    fade_in_duration = 0.1
    hold_duration = 0.35
    fade_out_duration = 0.25


static func spawn(
    parent: Node,
    with_message: String,
    at_screen_position: Vector2,
    with_move_vector: Vector2,
    with_icon_texture: Texture2D = null,
    with_detail: String = "",
) -> EquipmentFloatEffect:
    assert(parent != null, "EquipmentFloatEffect.spawn parent must not be null")

    var scene := load(SCENE_PATH) as PackedScene
    if scene == null:
        return null

    var effect := scene.instantiate() as EquipmentFloatEffect
    if effect == null:
        return null

    effect.message = with_message
    effect.detail = with_detail
    effect.screen_position = at_screen_position
    effect.move_vector = with_move_vector
    if with_icon_texture != null:
        effect.icon_texture = with_icon_texture
    parent.add_child(effect)
    effect.play()
    return effect


func _apply_content() -> void:
    _apply_icon_texture()
    _apply_message()


func _apply_icon_texture() -> void:
    if icon_rect == null or icon_texture == null:
        return

    icon_rect.texture = icon_texture


func _apply_message() -> void:
    if message_label == null:
        return

    var message_text := _message_text()
    message_label.text = message_text
    message_label.visible = not message_text.is_empty()


func _message_text() -> String:
    if message.is_empty():
        return ""

    var detail_text := ""
    if not detail.is_empty():
        detail_text = "\n[color=#%s]%s[/color]" % [
            DETAIL_COLOR,
            detail,
        ]

    return "[color=#%s]%s[/color]%s" % [
        EQUIPMENT_COLOR,
        message,
        detail_text,
    ]
