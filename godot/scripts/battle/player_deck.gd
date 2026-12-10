@tool
class_name PlayerDeck
extends Deck

signal card_pending_changed(card: Card, is_open: bool, is_pending: bool)

const CARD_SCENE: PackedScene = preload("res://scenes/battle/Card.tscn")
const RANK_SORT_VALUES: Dictionary = {
	Card.Rank.THREE: 3,
	Card.Rank.FOUR: 4,
	Card.Rank.FIVE: 5,
	Card.Rank.SIX: 6,
	Card.Rank.SEVEN: 7,
	Card.Rank.EIGHT: 8,
	Card.Rank.NINE: 9,
	Card.Rank.TEN: 10,
	Card.Rank.JACK: 11,
	Card.Rank.QUEEN: 12,
	Card.Rank.KING: 13,
	Card.Rank.ACE: 14,
	Card.Rank.TWO: 15,
}

enum CardState {
	NORMAL,
	PENDING,
}

var pending_offset := Vector2(0.0, -40.0)
var pending_move_duration: float = 0.1
var play_cards_duration: float = 0.14

var _card_states: Dictionary = {}
var _card_base_positions: Dictionary = {}
var _card_move_versions: Dictionary = {}
var _is_busy := false
var _is_interactable := false


func _ready() -> void:
	super._ready()
	_connect_cards()


func _notification(what: int) -> void:
	super._notification(what)

	if what == NOTIFICATION_CHILD_ORDER_CHANGED:
		_connect_cards.call_deferred()


func relayout() -> void:
	if not Engine.is_editor_hint():
		return
	if _is_busy:
		return

	super.relayout()
	_store_base_positions()
	_apply_pending_positions()


func insert_card_data(card_data: GdCard) -> Card:
	if _is_busy:
		return null

	_is_busy = true
	suspend_turn_arrow_motion()

	var card := Card.instantiate_from_data(card_data, CARD_SCENE)

	var insert_index := _insert_index_for(card.card_suit(), card.card_rank())
	var final_positions := _layout_positions(_cards().size() + 1)
	var insert_position := final_positions[insert_index]

	card.modulate.a = 0.0
	card.position = insert_position + insert_start_offset
	add_child(card)
	_move_card_to_card_index(card, insert_index)
	_connect_card(card)

	var cards := _cards()
	final_positions = _layout_positions(cards.size())
	_store_final_base_positions(cards, final_positions)
	_start_cards_move(cards, final_positions)

	var group := WaitGroup.new()
	group.add(func():
		await card.fade_in(insert_fade_duration, insert_fade_from_scale)
	)
	group.add(func():
		await get_tree().create_timer(insert_move_duration).timeout
	)
	await group.wait()

	_layout_turn_arrow(cards)
	resume_turn_arrow_motion()
	_is_busy = false
	return card


func set_interactable(is_interactable: bool) -> void:
	_is_interactable = is_interactable


func click_card(card: Card) -> void:
	if _is_busy or not _is_interactable or card == null:
		return

	var is_pending := not is_card_pending(card)
	await set_card_pending(card, is_pending)


func play_pending_cards() -> void:
	if _is_busy:
		return

	var pending := pending_cards()
	if pending.is_empty():
		return

	_is_busy = true
	suspend_turn_arrow_motion()

	var remaining_cards: Array[Card] = []
	for card in _cards():
		if not pending.has(card):
			remaining_cards.append(card)

	var final_positions := _layout_positions(remaining_cards.size())
	_store_final_base_positions(remaining_cards, final_positions)

	var play_group := WaitGroup.new()
	for card in pending:
		_card_states.erase(card.card_id())
		_card_base_positions.erase(card.card_id())
		_card_move_versions.erase(card.card_id())
		play_group.add(func():
			await card.fade_free(play_cards_duration, 0.0)
		)

	for index in remaining_cards.size():
		var moving_card = remaining_cards[index]
		var target_position := final_positions[index]
		play_group.add(func():
			await moving_card.move_to(target_position, play_cards_duration)
		)

	await play_group.wait()
	await get_tree().process_frame
	_layout_turn_arrow(remaining_cards)
	resume_turn_arrow_motion()

	_is_busy = false


func set_card_pending(card: Card, is_pending: bool) -> void:
	if _is_busy or card == null:
		return

	await _set_card_pending_unchecked(card, is_pending)


func clear_pending_cards() -> void:
	if _is_busy:
		return

	var pending := pending_cards()
	if pending.is_empty():
		return

	var group := WaitGroup.new()
	for card in pending:
		var pending_card := card
		group.add(func():
			await _set_card_pending_unchecked(pending_card, false)
		)
	await group.wait()


func select_cards(card_contents) -> void:
	if _is_busy:
		return

	var id_lookup := {}
	for card_content: GdCard in card_contents:
		id_lookup[int(card_content.card_id())] = true

	var group := WaitGroup.new()
	for card in _cards():
		if id_lookup.has(card.card_id()):
			var selected_card := card
			group.add(func():
				await _set_card_pending_unchecked(selected_card, true)
			)
	await group.wait()


func transform_card_data(from_card: GdCard, to_card: GdCard) -> void:
	if from_card == null or to_card == null:
		return

	var card := card_by_id(int(from_card.card_id()))
	if card != null:
		await card.transform_to_data(to_card)


func pending_card_contents() -> Array[GdCard]:
	var card_contents: Array[GdCard] = []
	for card in pending_cards():
		card_contents.append(card.content)
	return card_contents


func _set_card_pending_unchecked(card: Card, is_pending: bool) -> void:
	if is_pending:
		_card_states[card.card_id()] = CardState.PENDING
	else:
		_card_states.erase(card.card_id())

	card_pending_changed.emit(card, card.is_open, is_pending)
	await _move_card_to_pending_state(card, is_pending)


func is_card_pending(card: Card) -> bool:
	return card != null and card_state(card) == CardState.PENDING


func card_state(card: Card) -> CardState:
	if card == null:
		return CardState.NORMAL
	return _card_states.get(card.card_id(), CardState.NORMAL)


func pending_cards() -> Array[Card]:
	var cards: Array[Card] = []
	for card in _cards():
		if is_card_pending(card):
			cards.append(card)
	return cards


func _connect_cards() -> void:
	for card in _cards():
		_connect_card(card)


func _connect_card(card: Card) -> void:
	if not card.card_clicked.is_connected(_on_card_clicked):
		card.card_clicked.connect(_on_card_clicked)


func _on_card_clicked(card: Card, _is_open: bool) -> void:
	if _is_busy or not _is_interactable:
		return

	await click_card(card)


func _store_base_positions() -> void:
	for card in _cards():
		if is_card_pending(card):
			continue
		_card_base_positions[card.card_id()] = card.position


func _apply_pending_positions() -> void:
	for card in _cards():
		if is_card_pending(card):
			card.position = _target_position(card, true)


func _move_card_to_pending_state(card: Card, is_pending: bool) -> void:
	if not _card_base_positions.has(card.card_id()):
		_card_base_positions[card.card_id()] = card.position

	var move_version := int(_card_move_versions.get(card.card_id(), 0)) + 1
	_card_move_versions[card.card_id()] = move_version

	await card.move_to(_target_position(card, is_pending), pending_move_duration)

	if int(_card_move_versions.get(card.card_id(), 0)) != move_version:
		return

	if not is_card_pending(card):
		_card_base_positions[card.card_id()] = card.position


func _target_position(card: Card, is_pending: bool) -> Vector2:
	var base_position: Vector2 = _card_base_positions.get(card.card_id(), card.position)
	if is_pending:
		return base_position + pending_offset
	return base_position


func _insert_index_for(suit: Card.Suit, rank: Card.Rank) -> int:
	var inserted_value := _sort_value(suit, rank)
	var cards := _cards()
	for index in cards.size():
		var card := cards[index]
		if inserted_value > _sort_value(card.card_suit(), card.card_rank()):
			return index
	return cards.size()


func _sort_value(suit: Card.Suit, rank: Card.Rank) -> int:
	if suit == Card.Suit.BIG_JOKER:
		return 1700
	if suit == Card.Suit.SMALL_JOKER:
		return 1600
	if suit == Card.Suit.WILDCARD:
		return int(RANK_SORT_VALUES.get(rank, 0)) * 100 + 50
	return int(RANK_SORT_VALUES.get(rank, 0)) * 100 + int(suit)


func _layout_positions(card_count: int) -> Array[Vector2]:
	var positions: Array[Vector2] = []
	var start_x := 0.0
	if centered:
		start_x = spacing * float(card_count - 1) * -0.5

	for index in card_count:
		positions.append(Vector2(start_x + spacing * float(index), 0.0))
	return positions


func _store_final_base_positions(cards: Array[Card], positions: Array[Vector2]) -> void:
	for index in cards.size():
		var card := cards[index]
		_card_base_positions[card.card_id()] = positions[index]
		card.z_index = index


func _start_cards_move(cards: Array[Card], base_positions: Array[Vector2]) -> void:
	for index in cards.size():
		var card := cards[index]
		var target := base_positions[index]
		if is_card_pending(card):
			target += pending_offset
		card.move_to(target, insert_move_duration)


func _move_card_to_card_index(card: Card, card_index: int) -> void:
	var seen_cards := 0
	for child_index in get_child_count():
		var child := get_child(child_index)
		if child == card:
			continue
		if child is Card:
			if seen_cards == card_index:
				move_child(card, child_index)
				return
			seen_cards += 1

	move_child(card, get_child_count() - 1)
