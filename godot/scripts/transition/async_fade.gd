class_name AsyncFade
extends Node

@export var faded_node: CanvasItem
@export var scaled_node: CanvasItem
@export var default_duration: float = 0.2


func fade_to(alpha: float, duration: float = -1.0, target_scale: Variant = null) -> void:
	var node := _faded_node()
	if node == null:
		return

	var scale_node := _scaled_node()
	var should_scale := scale_node != null and typeof(target_scale) == TYPE_VECTOR2
	var fade_duration := _duration(duration)
	if fade_duration <= 0.0:
		node.modulate.a = alpha
		if should_scale:
			scale_node.set("scale", target_scale)
		await get_tree().process_frame
		return

	var tween := create_tween()
	tween.tween_property(node, "modulate:a", alpha, fade_duration)
	if should_scale:
		tween.parallel().tween_property(scale_node, "scale", target_scale, fade_duration)
	await tween.finished


func fade_in(
	duration: float = -1.0,
	from_alpha: float = 0.0,
	from_scale_factor: float = 1.0,
) -> void:
	var node := _faded_node()
	if node == null:
		return

	var target_scale: Variant = null
	var scale_node := _scaled_node()
	if scale_node != null and not is_equal_approx(from_scale_factor, 1.0):
		var current_scale: Vector2 = scale_node.get("scale")
		target_scale = current_scale
		scale_node.set("scale", current_scale * from_scale_factor)

	node.modulate.a = from_alpha
	await fade_to(1.0, duration, target_scale)


func fade_out(duration: float = -1.0, target_scale_factor: float = 1.0) -> void:
	var target_scale: Variant = null
	var scale_node := _scaled_node()
	var original_scale: Variant = null
	if scale_node != null and not is_equal_approx(target_scale_factor, 1.0):
		var current_scale: Vector2 = scale_node.get("scale")
		original_scale = current_scale
		target_scale = current_scale * target_scale_factor

	await fade_to(0.0, duration, target_scale)
	if typeof(original_scale) == TYPE_VECTOR2:
		scale_node.set("scale", original_scale)


func _faded_node() -> CanvasItem:
	if faded_node != null:
		return faded_node
	return get_parent() as CanvasItem


func _scaled_node() -> CanvasItem:
	if scaled_node != null:
		return scaled_node
	return _faded_node()


func _duration(duration: float) -> float:
	if duration >= 0.0:
		return duration
	return default_duration
