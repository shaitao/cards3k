class_name AsyncMove
extends Node2D

@export var moved_node: Node2D
@export var default_duration: float = 0.2

var default_transition_type: Tween.TransitionType = Tween.TRANS_LINEAR
var default_ease_type: Tween.EaseType = Tween.EASE_IN_OUT


func move_to(
	target: Vector2,
	duration: float = -1.0,
	transition_type: int = default_transition_type,
	ease_type: int = default_ease_type
) -> void:
	var node := _moved_node()
	if node == null:
		return

	var move_duration := _duration(duration)
	if move_duration <= 0.0:
		node.position = target
		await get_tree().process_frame
		return

	var tween := _create_move_tween(transition_type, ease_type)
	tween.tween_property(node, "position", target, move_duration)
	await tween.finished


func move_to_global(
	target: Vector2,
	duration: float = -1.0,
	transition_type: int = default_transition_type,
	ease_type: int = default_ease_type
) -> void:
	var node := _moved_node()
	if node == null:
		return

	var move_duration := _duration(duration)
	if move_duration <= 0.0:
		node.global_position = target
		await get_tree().process_frame
		return

	var tween := _create_move_tween(transition_type, ease_type)
	tween.tween_property(node, "global_position", target, move_duration)
	await tween.finished


func _moved_node() -> Node2D:
	if moved_node != null:
		return moved_node
	return get_parent() as Node2D


func _duration(duration: float) -> float:
	if duration >= 0.0:
		return duration
	return default_duration


func _create_move_tween(transition_type: int, ease_type: int) -> Tween:
	var tween := create_tween()
	tween.set_trans(default_transition_type if transition_type < 0 else transition_type)
	tween.set_ease(default_ease_type if ease_type < 0 else ease_type)
	return tween
