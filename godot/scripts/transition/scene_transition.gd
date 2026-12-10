class_name SceneTransition
extends CanvasLayer

@export var fade_seconds: float = 0.25
@export var rect: ColorRect


static func fade_in(parent: Node, duration: float = -1.0) -> SceneTransition:
	var transition := SceneTransition.new()
	parent.add_child.call_deferred(transition)
	if not transition.is_node_ready():
		await transition.ready

	await transition._fade_to(1.0, duration)
	return transition


func _ready() -> void:
	_ensure_rect()
	rect.modulate.a = 0.0


func fade_out(duration: float = -1.0) -> void:
	await _fade_to(0.0, duration)
	queue_free()


func _ensure_rect() -> void:
	if rect != null:
		return

	rect = ColorRect.new()
	rect.name = "ColorRect"
	rect.color = Color.BLACK
	rect.mouse_filter = Control.MOUSE_FILTER_STOP
	rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(rect)


func _fade_to(alpha: float, duration: float) -> void:
	_ensure_rect()

	var seconds := fade_seconds if duration < 0.0 else duration
	if seconds <= 0.0:
		rect.modulate.a = alpha
		return

	var tween := create_tween()
	tween.tween_property(rect, "modulate:a", alpha, seconds)
	await tween.finished
