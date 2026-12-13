@tool
class_name Deck
extends Node2D

@export var spacing: float = 72.0:
	set(value):
		if is_equal_approx(spacing, value):
			return
		spacing = value
		_request_relayout()

@export var centered: bool = true:
	set(value):
		if centered == value:
			return
		centered = value
		_request_relayout()

@export var show_turn_arrow: bool = false:
	set(value):
		if show_turn_arrow == value:
			return
		show_turn_arrow = value
		_request_relayout()

@export var turn_arrow_padding: float = 84.0:
	set(value):
		if is_equal_approx(turn_arrow_padding, value):
			return
		turn_arrow_padding = value
		_request_relayout()

@export var turn_arrow: Node2D
@export var turn_arrow_sprite: Sprite2D
@export var turn_arrow_motion: BounceMotion

var insert_start_offset := Vector2(0.0, -120.0)
var insert_fade_duration: float = 0.1
var insert_fade_from_scale: float = 1.2
var insert_move_duration: float = 0.12

var _layout_queued := false
var _turn_arrow_motion_suspended := false


func _ready() -> void:
	if not Engine.is_editor_hint():
		return
	_request_relayout()


func _notification(what: int) -> void:
	if not Engine.is_editor_hint():
		return

	if what == NOTIFICATION_CHILD_ORDER_CHANGED:
		_request_relayout()


func relayout() -> void:
	var cards := _cards()
	var card_count := cards.size()
	if card_count == 0:
		_layout_turn_arrow(cards)
		return

	var start_x := 0.0
	if centered:
		start_x = spacing * float(card_count - 1) * -0.5

	for index in card_count:
		var card := cards[index]
		card.position = Vector2(start_x + spacing * float(index), 0.0)
		card.z_index = index

	_layout_turn_arrow(cards)


func set_turn_active(is_active: bool) -> void:
	show_turn_arrow = is_active
	_layout_turn_arrow(_cards())


func card_by_id(card_id: int) -> Card:
	for card in _cards():
		if card.card_id() == card_id:
			return card
	return null


func _cards() -> Array[Card]:
	var result: Array[Card] = []
	for child in get_children():
		if child is Card:
			result.append(child)
	return result


func _request_relayout() -> void:
	if not Engine.is_editor_hint() or not is_inside_tree() or _layout_queued:
		return

	_layout_queued = true
	_flush_relayout.call_deferred()


func _flush_relayout() -> void:
	_layout_queued = false
	relayout()


func _layout_turn_arrow(cards: Array[Card]) -> void:
	if turn_arrow == null:
		return

	turn_arrow.visible = show_turn_arrow and not cards.is_empty()
	if not turn_arrow.visible:
		_sync_turn_arrow_motion()
		return

	var first_card: Card = cards.front()
	var left_edge: float = first_card.position.x - first_card.visual_width() * 0.5
	var arrow_half_width: float = _sprite_width(turn_arrow_sprite) * 0.5
	turn_arrow.position = Vector2(left_edge - turn_arrow_padding - arrow_half_width, 0.0)
	_sync_turn_arrow_motion()


func suspend_turn_arrow_motion() -> void:
	_turn_arrow_motion_suspended = true
	_sync_turn_arrow_motion()


func resume_turn_arrow_motion() -> void:
	_turn_arrow_motion_suspended = false
	_sync_turn_arrow_motion()


func _sync_turn_arrow_motion() -> void:
	if Engine.is_editor_hint() or turn_arrow_motion == null:
		return

	if _turn_arrow_motion_suspended or turn_arrow == null or not turn_arrow.visible:
		turn_arrow_motion.pause_motion()
		return

	turn_arrow_motion.restart_motion()


func _sprite_width(sprite: Sprite2D) -> float:
	if sprite == null or sprite.texture == null:
		return 0.0
	return sprite.texture.get_width() * absf(sprite.scale.x)
