@tool
extends PanelContainer
class_name SkillSlotView

signal skill_pressed(skill_kind: int)

const EMPTY_SKILL_NAME := "空"

@export var skill_kind: int = GdSkill.SKILL_NONE:
	set(value):
		skill_kind = value
		_sync_view()

@export var skill_name: String = "":
	set(value):
		skill_name = value.strip_edges()
		_sync_view()

@export var is_selected: bool = false:
	set(value):
		is_selected = value
		_sync_view()

@export var icon: TextureRect
@export var name_label: Label
@export var name_button: Button


func _ready() -> void:
	if name_button != null and not name_button.button_up.is_connected(_on_name_button_released):
		name_button.button_up.connect(_on_name_button_released)
	_sync_view()


func set_skill(kind: int, display_name: String) -> void:
	skill_kind = kind
	skill_name = display_name


func clear_skill() -> void:
	skill_kind = GdSkill.SKILL_NONE
	skill_name = ""
	is_selected = false


func has_skill() -> bool:
	return skill_kind != GdSkill.SKILL_NONE


func _sync_view() -> void:
	if not is_node_ready():
		return
	if icon == null or name_label == null or name_button == null:
		return

	var display_name := skill_name.strip_edges()
	var skill_exists := has_skill()
	if skill_exists and display_name.is_empty():
		display_name = str(skill_kind)
	icon.visible = skill_exists
	name_label.text = display_name if skill_exists else EMPTY_SKILL_NAME
	name_button.text = ""
	name_button.disabled = not skill_exists
	name_button.toggle_mode = false
	name_button.button_pressed = false


func _on_name_button_released() -> void:
	if not has_skill():
		return

	skill_pressed.emit(skill_kind)
