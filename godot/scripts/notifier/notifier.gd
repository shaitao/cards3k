class_name Notifier
extends Control

const SCENE_PATH := "res://scenes/notifier/Notifier.tscn"

@export var panel: Control
@export var message_label: Label
@export var panel_fade: AsyncFade
@export var label_fade: AsyncFade
@export var expand_duration: float = 0.16
@export var label_fade_duration: float = 0.08
@export var visible_duration: float = 0.61
@export var fade_out_duration: float = 0.2

var _is_notifying := false


static func show_at(text: String, parent: Control) -> Notifier:
	if parent == null:
		return null

	var scene := load(SCENE_PATH) as PackedScene
	if scene == null:
		return null

	var notifier := scene.instantiate() as Notifier
	if notifier == null:
		return null

	parent.add_child(notifier)
	notifier.notify(text)
	return notifier


func _ready() -> void:
	_reset_view()


func notify(text: String) -> void:
	if _is_notifying:
		return

	_is_notifying = true
	if not is_node_ready():
		await ready

	if message_label != null:
		message_label.text = text

	await get_tree().process_frame
	_reset_view()
	await _expand()

	if label_fade != null:
		await label_fade.fade_in(label_fade_duration)

	if visible_duration > 0.0:
		await get_tree().create_timer(visible_duration).timeout

	if panel_fade != null:
		await panel_fade.fade_out(fade_out_duration)

	queue_free()


func _reset_view() -> void:
	if panel != null:
		panel.modulate.a = 1.0
		panel.scale = Vector2(0.05, 1.0)
		panel.pivot_offset = panel.size * 0.5
	if message_label != null:
		message_label.modulate.a = 0.0


func _expand() -> void:
	if panel == null:
		return

	var tween := create_tween()
	tween.set_trans(Tween.TRANS_BACK)
	tween.set_ease(Tween.EASE_OUT)
	tween.tween_property(panel, "scale:x", 1.0, expand_duration)
	await tween.finished
