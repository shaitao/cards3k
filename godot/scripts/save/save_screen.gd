class_name SaveScreen
extends SaveSlotScreen


func _refresh_cards() -> void:
	if scenario == null:
		return

	var cards := _cards()
	for index in range(1, cards.size() + 1):
		var card := cards[index - 1]
		var save_path := scenario.manual_save_path(index)
		_setup_card(card, index, "存档 %d" % index, save_path, true)


func _on_card_selected(card: SaveCard) -> void:
	if scenario == null:
		return

	if not scenario.read_save_slot_state(card.save_path).is_empty():
		var box := ConfirmPopout.popout_with_text("覆盖这个存档？？", scenario.popouts_layer)
		var confirmed: bool = await box.answer
		if not confirmed:
			return

	if scenario.manual_save(card.slot_index):
		card.set_state(scenario.read_save_slot_state(card.save_path))
