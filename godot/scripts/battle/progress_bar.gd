@tool
extends MarginContainer
class_name ProgressBarView

@export var label_text: String = "进度":
	set(value):
		label_text = value
		_refresh_text()
@export var current_value: float = 0.0:
	set(value):
		current_value = value
		_refresh()
@export var max_value: float = 0.0:
	set(value):
		max_value = value
		_refresh()
@export var bar: TextureProgressBar
@export var value_label: Label


func _ready() -> void:
	_refresh()


func set_value(current: float, maximum: float) -> void:
	current_value = current
	max_value = maximum
	_refresh()


func _refresh() -> void:
	var safe_max_value := maxf(max_value, 0.0)
	var safe_current_value := clampf(current_value, 0.0, safe_max_value)

	if bar != null:
		bar.min_value = 0
		bar.max_value = maxf(safe_max_value, 1.0)
		bar.value = safe_current_value

	_refresh_text()


func _refresh_text() -> void:
	if value_label == null:
		return

	var safe_max_value := maxf(max_value, 0.0)
	var safe_current_value := clampf(current_value, 0.0, safe_max_value)
	value_label.text = "%s：%s / %s" % [
		label_text,
		_number_text(safe_current_value),
		_number_text(safe_max_value),
	]


func _number_text(value: float) -> String:
	if is_equal_approx(value, roundf(value)):
		return "%d" % roundi(value)

	return "%.1f" % value
