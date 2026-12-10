class_name DialogueTransition
extends Control

@export var fade_seconds: float = 0.25
@export var hold_seconds: float = 0.6
@export var mask: ColorRect
@export var title_label: Label
@export var mask_fade: AsyncFade
@export var title_fade: AsyncFade


func _ready() -> void:
	mask.modulate.a = 0.0
	title_label.modulate.a = 0.0


func show_text(text: String, duration: float = -1.0, hold_duration: float = -1.0) -> void:
	if not is_node_ready():
		await ready

	title_label.text = text
	mask.modulate.a = 0.0
	title_label.modulate.a = 0.0
	await mask_fade.fade_in(_duration(duration), 0.0)
	await title_fade.fade_in(_duration(duration), 0.0)
	var resolved_hold_duration := _hold_duration(hold_duration)
	if resolved_hold_duration > 0.0:
		await get_tree().create_timer(resolved_hold_duration).timeout


func close(duration: float = -1.0) -> void:
	if not is_node_ready():
		await ready

	await title_fade.fade_out(_duration(duration))
	await mask_fade.fade_out(_duration(duration))
	queue_free()
	await tree_exited


func _duration(duration: float) -> float:
	if duration >= 0.0:
		return duration

	return fade_seconds


func _hold_duration(duration: float) -> float:
	if duration >= 0.0:
		return duration

	return hold_seconds
