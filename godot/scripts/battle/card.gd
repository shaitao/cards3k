@tool
class_name Card
extends Node2D

signal card_clicked(card: Card, is_open: bool)
signal card_opened(card: Card)
signal card_hidden(card: Card)

enum Suit {
	NONE = -1,
	SPADES = 0,
	HEARTS = 1,
	CLUBS = 2,
	DIAMONDS = 3,
	SMALL_JOKER = 4,
	BIG_JOKER = 5,
	WILDCARD = 6,
}

enum Rank {
	NONE,
	ACE,
	TWO,
	THREE,
	FOUR,
	FIVE,
	SIX,
	SEVEN,
	EIGHT,
	NINE,
	TEN,
	JACK,
	QUEEN,
	KING,
}

const CARD_VIEW_SCENE_DIR := "res://scenes/battle/cards"
const STANDARD_CARD_VIEW_SCENE := "res://scenes/battle/cards/CardStandard.tscn"
const UNBOUND_CARD_ID := GdCard.UNBOUND_CARD_ID
const FREE_SCALE_FACTOR := 0.8

var content: GdCard
@export var is_open: bool = true
@export var free_duration: float = 0.2
@export var fade_duration: float = 0.16

@export var view: CardView
@export var hit_button: Button
@export var mover: AsyncMove

var suit: Suit:
	get:
		return card_suit()

var rank: Rank:
	get:
		return card_rank()


static func instantiate_from_data(card_data: GdCard, fallback_scene: PackedScene) -> Card:
	var card := fallback_scene.instantiate() as Card
	card.bind_card_data(card_data)
	return card


static func view_scene_path_for_data(card_data: GdCard) -> String:
	if card_data == null:
		return ""

	var suit_value := int(card_data.suit())
	var rank_value := int(card_data.rank())

	match suit_value:
		Suit.SMALL_JOKER:
			return "%s/none/CardSmallJoker.tscn" % CARD_VIEW_SCENE_DIR
		Suit.BIG_JOKER:
			return "%s/none/CardBigJoker.tscn" % CARD_VIEW_SCENE_DIR
		Suit.WILDCARD:
			if _is_standard_rank(rank_value):
				return "%s/none/CardWildcard.tscn" % CARD_VIEW_SCENE_DIR
			return ""
		Suit.NONE:
			return ""

	if not _is_standard_suit(suit_value) or not _is_standard_rank(rank_value):
		return ""

	return STANDARD_CARD_VIEW_SCENE


static func _is_standard_suit(suit_value: int) -> bool:
	match suit_value:
		Suit.SPADES, Suit.HEARTS, Suit.CLUBS, Suit.DIAMONDS:
			return true
		_:
			return false


static func _is_standard_rank(rank_value: int) -> bool:
	match rank_value:
		Rank.ACE, Rank.TWO, Rank.THREE, Rank.FOUR, Rank.FIVE, Rank.SIX, Rank.SEVEN, Rank.EIGHT, Rank.NINE, Rank.TEN, Rank.JACK, Rank.QUEEN, Rank.KING:
			return true
		_:
			return false


func _ready() -> void:
	if hit_button != null and not hit_button.pressed.is_connected(_on_hit_button_pressed):
		hit_button.pressed.connect(_on_hit_button_pressed)
	_set_face_visible(is_open)


func bind_card_data(card_data: GdCard) -> void:
	bind_content(card_data)


func bind_content(new_content: GdCard) -> void:
	content = new_content
	_set_view_from_data(content)
	_set_face_visible(is_open)


func card_id() -> int:
	return int(content.card_id()) if content != null else UNBOUND_CARD_ID


func card_suit() -> Suit:
	if content == null:
		return Suit.SPADES
	return int(content.suit()) as Suit


func card_rank() -> Rank:
	if content == null:
		return Rank.NONE
	return int(content.rank()) as Rank


func visual_width() -> float:
	if view == null:
		return 0.0
	return view.visual_width()


func open() -> void:
	_set_face_visible(true)


func close() -> void:
	_set_face_visible(false)


func fade_free(duration: float = -1.0, target_scale_factor: float = FREE_SCALE_FACTOR) -> void:
	var hide_duration := free_duration if duration < 0.0 else duration
	modulate.a = 1.0
	if view != null:
		await view.fade_out_visual(hide_duration, target_scale_factor)
	else:
		await get_tree().process_frame
	queue_free()


func fade_in(duration: float = -1.0, from_scale: float = 1.0) -> void:
	var show_duration := fade_duration if duration < 0.0 else duration
	modulate.a = 1.0
	if view != null:
		await view.fade_in_visual(show_duration, from_scale)


func transform_to_data(new_content: GdCard, duration: float = -1.0) -> void:
	var new_view := _create_view_from_data(new_content)
	if new_view == null:
		return

	var old_view := view
	var target_index := 0
	var change_duration := fade_duration if duration < 0.0 else duration

	if old_view != null and old_view.get_parent() == self:
		target_index = old_view.get_index()
		await old_view.fade_out_visual(change_duration, 1.0)
		_queue_free_old_view(old_view)

	content = new_content

	new_view.name = "View"
	add_child(new_view)
	move_child(new_view, target_index)
	view = new_view
	_set_face_visible(is_open)
	await new_view.fade_in_visual(change_duration)


func move_to(target: Vector2, duration: float = -1.0) -> void:
	if mover == null:
		position = target
		return

	await mover.move_to(target, duration)


func move_to_global(target: Vector2, duration: float = -1.0) -> void:
	if mover == null:
		global_position = target
		return

	await mover.move_to_global(target, duration)


func _set_view_from_data(card_data: GdCard) -> void:
	var new_view := _create_view_from_data(card_data)
	if new_view == null:
		return

	_set_view(new_view)


func _create_view_from_data(card_data: GdCard) -> CardView:
	var scene_path := view_scene_path_for_data(card_data)
	if scene_path.is_empty() or not ResourceLoader.exists(scene_path):
		return null

	var loaded_scene := load(scene_path) as PackedScene
	if loaded_scene == null:
		return null

	var new_view := loaded_scene.instantiate() as CardView
	if new_view != null:
		new_view.apply_card_data(card_data)
	return new_view


func _set_view(new_view: CardView) -> void:
	var old_view := view
	var target_index := 0
	if old_view != null and old_view.get_parent() == self:
		target_index = old_view.get_index()
		_queue_free_old_view(old_view)

	new_view.name = "View"
	add_child(new_view)
	move_child(new_view, target_index)
	view = new_view


func _queue_free_old_view(old_view: CardView) -> void:
	old_view.name = "OldView"
	old_view.queue_free()


func _set_face_visible(is_face_visible: bool) -> void:
	var was_open := is_open
	is_open = is_face_visible
	if view != null:
		view.set_face_visible(is_face_visible)

	if was_open == is_face_visible:
		return

	if is_face_visible:
		card_opened.emit(self)
	else:
		card_hidden.emit(self)


func _on_hit_button_pressed() -> void:
	card_clicked.emit(self, is_open)
