class_name LoadSaveScreen
extends SaveSlotScreen

var loaded_save := false


func open() -> void:
	loaded_save = false
	await super.open()


func _refresh_cards() -> void:
	if scenario == null:
		return

	var cards := _cards()
	if not cards.is_empty():
		_setup_card(cards[0], 0, "自动存档", scenario.autosave_path(), false)

	for index in range(1, cards.size()):
		_setup_card(cards[index], index, "存档 %d" % index, scenario.manual_save_path(index), false)


func _on_card_selected(card: SaveCard) -> void:
	if scenario == null:
		return

	if not scenario.load_runtime_state(card.save_path):
		loaded_save = false
		await close_without_free()
		return

	loaded_save = true
	await close_without_free()
