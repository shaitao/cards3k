class_name AvatarFloatEffect
extends "res://scripts/effect/float_effect.gd"

const SCENE_PATH := "res://scenes/battle/effect/AvatarFloatEffect.tscn"
const CHARACTER_COLOR := "f6d37a"
const SKILL_COLOR := "90d8ff"

@export var avatar_id: int = CharacterKind.ZHANG_JUE
@export var message: String = ""
@export var character_name: String = ""
@export var skill_name: String = ""

@export var avatar_sprite: Sprite2D
@export var message_label: RichTextLabel


static func spawn(
    parent: Node,
    with_avatar_id: int,
    with_character_name: String,
    with_skill_name: String,
    at_screen_position: Vector2,
    with_move_vector: Vector2,
) -> AvatarFloatEffect:
    assert(parent != null, "AvatarFloatEffect.spawn parent must not be null")

    var scene := load(SCENE_PATH) as PackedScene
    if scene == null:
        return null

    var effect := scene.instantiate() as AvatarFloatEffect
    if effect == null:
        return null

    effect.avatar_id = with_avatar_id
    effect.character_name = with_character_name
    effect.skill_name = with_skill_name
    effect.screen_position = at_screen_position
    effect.move_vector = with_move_vector
    parent.add_child(effect)
    effect.play()
    return effect


func _apply_content() -> void:
    _apply_avatar_texture()
    _apply_message()


func _apply_avatar_texture() -> void:
    if avatar_sprite == null:
        return

    avatar_sprite.texture = Avatar.AVATARS.get(avatar_id)


func _apply_message() -> void:
    if message_label == null:
        return

    var message_text := _message_text()
    message_label.text = message_text
    message_label.visible = not message_text.is_empty()


func _message_text() -> String:
    if not character_name.is_empty() and not skill_name.is_empty():
        return "[center][color=#%s]%s[/color]使用了[color=#%s]%s[/color][/center]" % [
            CHARACTER_COLOR,
            character_name,
            SKILL_COLOR,
            skill_name,
        ]

    return message
