class_name SaveSlotScreen
extends PopoutContainer

@export var scenario: Scenario
@export var scroll_container: ScrollContainer
@export var cards_container: VBoxContainer


func _ready() -> void:
	super._ready()
	if scroll_container != null:
		scroll_container.get_v_scroll_bar().theme_type_variation = &"SaverVScrollBar"
	_connect_cards()
	_refresh_cards()


func open() -> void:
	_refresh_cards()
	await super.open()


func _connect_cards() -> void:
	if cards_container == null:
		return

	for card in _cards():
		if not card.selected.is_connected(_on_card_selected):
			card.selected.connect(_on_card_selected)


func _cards() -> Array[SaveCard]:
	var result: Array[SaveCard] = []
	if cards_container == null:
		return result

	for child in cards_container.get_children():
		var card := child as SaveCard
		if card != null:
			result.append(card)

	return result


func _setup_card(card: SaveCard, index: int, slot_text: String, save_path: String, allow_empty_selection: bool) -> void:
	if card == null or scenario == null:
		return

	var state := scenario.read_save_slot_state(save_path)
	card.setup(index, slot_text, save_path, state, allow_empty_selection or not state.is_empty())


func _refresh_cards() -> void:
	pass


func _on_card_selected(_card: SaveCard) -> void:
	pass
