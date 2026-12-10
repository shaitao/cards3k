@tool
class_name CardView
extends Node2D

const FREE_SCALE_FACTOR := 0.8
const SUIT_TEXTURE_PATHS: Dictionary = {
	GdCard.SUIT_SPADES: "res://images/card/suits/ui_suit_spades.webp",
	GdCard.SUIT_HEARTS: "res://images/card/suits/ui_suit_hearts.webp",
	GdCard.SUIT_CLUBS: "res://images/card/suits/ui_suit_clubs.webp",
	GdCard.SUIT_DIAMONDS: "res://images/card/suits/ui_suit_diamonds.webp",
}
const SUIT_RANK_COLORS: Dictionary = {
	GdCard.SUIT_SPADES: Color(0.29, 0.27, 0.27),
	GdCard.SUIT_HEARTS: Color(0.64, 0.24, 0.16),
	GdCard.SUIT_CLUBS: Color(0.32, 0.28, 0.23),
	GdCard.SUIT_DIAMONDS: Color(0.68, 0.23, 0.15),
	GdCard.SUIT_WILDCARD: Color(0.11, 0.61, 0.89),
}
const RANK_LABELS: Dictionary = {
	GdCard.RANK_ACE: "A",
	GdCard.RANK_TWO: "2",
	GdCard.RANK_THREE: "3",
	GdCard.RANK_FOUR: "4",
	GdCard.RANK_FIVE: "5",
	GdCard.RANK_SIX: "6",
	GdCard.RANK_SEVEN: "7",
	GdCard.RANK_EIGHT: "8",
	GdCard.RANK_NINE: "9",
	GdCard.RANK_TEN: "10",
	GdCard.RANK_JACK: "J",
	GdCard.RANK_QUEEN: "Q",
	GdCard.RANK_KING: "K",
}

@export var fade_duration: float = 0.16
@export var face_sprite: Sprite2D
@export var suit_sprite: Sprite2D
@export var back_sprite: Sprite2D
@export var rank_label: Label
@export var fade: AsyncFade


func apply_card_data(card_data: GdCard) -> void:
	if card_data == null:
		return

	var suit_value := int(card_data.suit())
	var rank_value := int(card_data.rank())
	_apply_rank_label(suit_value, rank_value)
	_apply_rank_color(suit_value)
	_apply_suit_icon(suit_value, rank_value)


func set_face_visible(is_face_visible: bool) -> void:
	if back_sprite != null:
		back_sprite.visible = not is_face_visible


func visual_width() -> float:
	return _visual_rect().size.x


func fade_in_visual(duration: float = -1.0, from_scale: float = 1.0) -> void:
	var show_duration := fade_duration if duration < 0.0 else duration
	if fade != null:
		await fade.fade_in(show_duration, 0.0, from_scale)
		return

	var target_scale := scale
	var start_scale := target_scale * from_scale
	if show_duration <= 0.0:
		await _fade_to(1.0, 0.0)
		scale = target_scale
		return

	scale = start_scale

	var group := WaitGroup.new()
	group.add(func():
		modulate.a = 0.0
		await _fade_to(1.0, show_duration)
	)
	group.add(func():
		await _scale_to(target_scale, show_duration)
	)
	await group.wait()


func fade_out_visual(duration: float = -1.0, target_scale_factor: float = FREE_SCALE_FACTOR) -> void:
	var hide_duration := fade_duration if duration < 0.0 else duration
	if fade != null:
		await fade.fade_out(hide_duration, target_scale_factor)
		return

	var start_scale := scale
	var target_scale := start_scale * target_scale_factor
	if hide_duration <= 0.0:
		await _fade_to(0.0, 0.0)
		scale = start_scale
		return

	var group := WaitGroup.new()
	group.add(func():
		modulate.a = 1.0
		await _fade_to(0.0, hide_duration)
	)
	group.add(func():
		await _scale_to(target_scale, hide_duration)
	)
	await group.wait()
	scale = start_scale


func _fade_to(alpha: float, duration: float) -> void:
	if duration <= 0.0:
		modulate.a = alpha
		await get_tree().process_frame
		return

	var tween := create_tween()
	tween.tween_property(self, "modulate:a", alpha, duration)
	await tween.finished


func _apply_rank_label(suit_value: int, rank_value: int) -> void:
	if rank_label == null:
		return

	if suit_value == GdCard.SUIT_SMALL_JOKER:
		rank_label.text = "小\n王"
		return
	if suit_value == GdCard.SUIT_BIG_JOKER:
		rank_label.text = "大\n王"
		return

	rank_label.text = str(RANK_LABELS.get(rank_value, ""))


func _apply_rank_color(suit_value: int) -> void:
	if rank_label == null:
		return

	var color: Color = SUIT_RANK_COLORS.get(suit_value, Color(0.29, 0.27, 0.27))
	rank_label.add_theme_color_override("font_color", color)


func _apply_suit_icon(suit_value: int, _rank_value: int) -> void:
	if suit_sprite == null:
		return

	if suit_value == GdCard.SUIT_WILDCARD:
		return

	var texture_path: String = SUIT_TEXTURE_PATHS.get(suit_value, "")
	if texture_path.is_empty():
		suit_sprite.texture = null
		return

	var texture := load(texture_path) as Texture2D
	if texture != null:
		suit_sprite.texture = texture


func _scale_to(target_scale: Vector2, duration: float) -> void:
	if duration <= 0.0:
		scale = target_scale
		await get_tree().process_frame
		return

	var tween := create_tween()
	tween.tween_property(self, "scale", target_scale, duration)
	await tween.finished


func _visual_rect() -> Rect2:
	var rect := Rect2()
	var has_rect := false
	for sprite: Sprite2D in [face_sprite, back_sprite]:
		if sprite == null or sprite.texture == null:
			continue
		var sprite_rect := _sprite_rect_in_view(sprite)
		if has_rect:
			rect = rect.merge(sprite_rect)
		else:
			rect = sprite_rect
			has_rect = true
	if not has_rect:
		return Rect2()
	return rect


func _sprite_rect_in_view(sprite: Sprite2D) -> Rect2:
	var size := Vector2(sprite.texture.get_width(), sprite.texture.get_height())
	var top_left := sprite.offset
	if sprite.centered:
		top_left -= size * 0.5

	var sprite_transform := sprite.transform
	var parent := sprite.get_parent()
	while parent != null and parent != self:
		if parent is Node2D:
			sprite_transform = (parent as Node2D).transform * sprite_transform
		parent = parent.get_parent()

	var points := [
		sprite_transform * top_left,
		sprite_transform * (top_left + Vector2(size.x, 0.0)),
		sprite_transform * (top_left + Vector2(0.0, size.y)),
		sprite_transform * (top_left + size),
	]
	var rect := Rect2(points[0], Vector2.ZERO)
	for index in range(1, points.size()):
		rect = rect.expand(points[index])
	return rect
