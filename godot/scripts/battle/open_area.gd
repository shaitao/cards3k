class_name OpenArea
extends Node2D

const CARD_SCENE: PackedScene = preload("res://scenes/battle/Card.tscn")

var spacing: float = 72.0 + 36
var clear_fade_duration: float = 0.12
var show_fade_duration: float = 0.12
var show_from_scale: float = 1.5

@export var pass_fade: AsyncFade

var _is_busy := false
var _is_pass_visible := false


func show_cards(card_data: Array[GdCard]) -> void:
	if _is_busy:
		return

	_is_busy = true
	await _hide_pass()
	_add_cards(card_data)
	await _fade_in_cards()
	_is_busy = false


func clear_cards() -> void:
	if _is_busy:
		return

	_is_busy = true
	await _clear_cards()
	await _hide_pass()
	_is_busy = false


func clear_pass() -> void:
	if _is_busy:
		return

	_is_busy = true
	await _hide_pass()
	_is_busy = false


func show_pass() -> void:
	if _is_busy:
		return

	_is_busy = true
	await _clear_cards()
	await _show_pass()
	_is_busy = false


func replace_cards(card_data: Array[GdCard]) -> void:
	if _is_busy:
		return

	_is_busy = true
	await _clear_cards()
	await _hide_pass()
	_add_cards(card_data)
	await _fade_in_cards()
	_is_busy = false


func _clear_cards() -> void:
	var cards := _cards()
	if cards.is_empty():
		return

	var group := WaitGroup.new()
	for card in cards:
		var fading_card := card
		group.add(func():
			await fading_card.fade_free(clear_fade_duration)
		)
	await group.wait()
	await get_tree().process_frame


func _show_pass() -> void:
	if pass_fade == null:
		return
	if _is_pass_visible:
		return

	await pass_fade.fade_in(show_fade_duration, 0.0, 1.3)
	_is_pass_visible = true


func _hide_pass() -> void:
	if pass_fade == null:
		return
	if not _is_pass_visible:
		return

	await pass_fade.fade_out(clear_fade_duration, 0.7)
	_is_pass_visible = false


func _add_cards(card_data: Array[GdCard]) -> void:
	var positions := _layout_positions(card_data.size())
	for index in card_data.size():
		var data := card_data[index]
		var card := Card.instantiate_from_data(data, CARD_SCENE)
		card.modulate.a = 0.0
		card.position = positions[index]
		card.z_index = index
		add_child(card)


func _fade_in_cards() -> void:
	var cards := _cards()
	if cards.is_empty():
		return

	var group := WaitGroup.new()
	for card in cards:
		var fading_card := card
		group.add(func():
			await fading_card.fade_in(show_fade_duration, show_from_scale)
		)
	await group.wait()


func _cards() -> Array[Card]:
	var result: Array[Card] = []
	for child in get_children():
		if child is Card:
			result.append(child)
	return result


func _layout_positions(card_count: int) -> Array[Vector2]:
	var positions: Array[Vector2] = []
	var start_x := spacing * float(card_count - 1) * -0.5
	for index in card_count:
		positions.append(Vector2(start_x + spacing * float(index), 0.0))
	return positions
