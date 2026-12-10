@tool
class_name OpponentDeck
extends Deck

const CARD_SCENE: PackedScene = preload("res://scenes/battle/Card.tscn")

var remove_fade_duration: float = 0.12
var layout_move_duration: float = 0.12

var _is_busy := false


func insert_card_data(card_data: GdCard) -> Card:
	if _is_busy:
		return null

	_is_busy = true
	suspend_turn_arrow_motion()

	var cards := _cards()
	var final_positions := _layout_positions(cards.size() + 1)
	var card := Card.instantiate_from_data(card_data, CARD_SCENE)
	card.close()
	card.modulate.a = 0.0
	card.position = final_positions.back() + insert_start_offset
	card.z_index = cards.size()
	add_child(card)

	cards.append(card)
	_store_z_indexes(cards)

	var group := WaitGroup.new()
	for index in cards.size():
		var moving_card := cards[index]
		var target_position := final_positions[index]
		group.add(func():
			await moving_card.move_to(target_position, insert_move_duration)
		)
	group.add(func():
		await card.fade_in(insert_fade_duration, insert_fade_from_scale)
	)

	await group.wait()
	_layout_turn_arrow(cards)
	resume_turn_arrow_motion()
	_is_busy = false
	return card


func remove_card() -> void:
	if _is_busy:
		return

	var cards := _cards()
	if cards.is_empty():
		return

	_is_busy = true
	suspend_turn_arrow_motion()

	var removed_card: Card = cards.pop_back()
	var final_positions := _layout_positions(cards.size())
	_store_z_indexes(cards)

	var group := WaitGroup.new()
	group.add(func():
		await removed_card.fade_free(remove_fade_duration, 0.0)
	)
	for index in cards.size():
		var moving_card := cards[index]
		var target_position := final_positions[index]
		group.add(func():
			await moving_card.move_to(target_position, layout_move_duration)
		)

	await group.wait()
	await get_tree().process_frame
	_layout_turn_arrow(cards)
	resume_turn_arrow_motion()
	_is_busy = false


func remove_cards(count: int) -> void:
	for index in count:
		await remove_card()


func _layout_positions(card_count: int) -> Array[Vector2]:
	var positions: Array[Vector2] = []
	var start_x := 0.0
	if centered:
		start_x = spacing * float(card_count - 1) * -0.5

	for index in card_count:
		positions.append(Vector2(start_x + spacing * float(index), 0.0))
	return positions


func _store_z_indexes(cards: Array[Card]) -> void:
	for index in cards.size():
		cards[index].z_index = index
