class_name SaveCard
extends Button

signal selected(card: SaveCard)

@export var slot_label: Label
@export var title_label: Label
@export var preview_label: Label
@export var time_label: Label

var slot_index: int = -1
var save_path: String = ""


func _ready() -> void:
	pressed.connect(_on_pressed)


func setup(index: int, slot_text: String, path: String, state: Dictionary, can_click: bool) -> void:
	slot_index = index
	save_path = path
	slot_label.text = slot_text
	disabled = not can_click
	set_state(state)


func set_state(state: Dictionary) -> void:
	if state.is_empty():
		title_label.text = "空"
		preview_label.text = ""
		time_label.text = ""
		return

	title_label.text = str(state.get("display_title", state.get("dialogue_title", "空")))
	preview_label.text = str(state.get("section_preview", ""))
	time_label.text = _time_text(int(state.get("saved_at_unix", 0)))


func _time_text(unix_time: int) -> String:
	if unix_time <= 0:
		return ""

	var datetime := Time.get_datetime_dict_from_unix_time(unix_time)
	return "%04d-%02d-%02d %02d:%02d" % [
		datetime.year,
		datetime.month,
		datetime.day,
		datetime.hour,
		datetime.minute,
	]


func _on_pressed() -> void:
	selected.emit(self)
