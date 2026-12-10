class_name BounceMotion
extends Node2D

const POSITION_EPSILON := 0.0001

@export var enabled: bool = true:
	set(value):
		enabled = value
		if not is_inside_tree():
			return
		if not enabled:
			_clear_offset()
		set_process(enabled)
@export var amplitude: Vector2 = Vector2(0.0, 10.0)
@export var cycle_seconds: float = 0.8
@export var phase_offset: float = 0.0
@export var only_when_visible: bool = true

var _elapsed_seconds: float = 0.0
var _base_position: Vector2 = Vector2.ZERO
var _last_offset: Vector2 = Vector2.ZERO
var _has_base_position: bool = false


func _ready() -> void:
	_capture_base_position()
	set_process(enabled)


func pause_motion() -> void:
	_clear_offset()
	set_process(false)


func restart_motion() -> void:
	_clear_offset()
	_elapsed_seconds = 0.0
	set_process(enabled)


func _process(delta: float) -> void:
	if only_when_visible and not is_visible_in_tree():
		_clear_offset()
		return

	_sync_base_position()
	_elapsed_seconds += delta

	var offset := _offset_at(_elapsed_seconds)
	position = _base_position + offset
	_last_offset = offset


func set_base_position(value: Vector2) -> void:
	_base_position = value
	_has_base_position = true
	position = _base_position + _last_offset


func _offset_at(elapsed_seconds: float) -> Vector2:
	var safe_cycle_seconds := maxf(cycle_seconds, 0.001)
	var phase := elapsed_seconds / safe_cycle_seconds + phase_offset
	var wave := sin(phase * TAU)
	return amplitude * wave


func _capture_base_position() -> void:
	_base_position = position
	_last_offset = Vector2.ZERO
	_has_base_position = true


func _sync_base_position() -> void:
	if not _has_base_position:
		_capture_base_position()
		return

	var expected_position := _base_position + _last_offset
	if position.distance_squared_to(expected_position) > POSITION_EPSILON:
		_base_position = position
		_last_offset = Vector2.ZERO
		_has_base_position = true


func _clear_offset() -> void:
	if _last_offset != Vector2.ZERO:
		position -= _last_offset
		_last_offset = Vector2.ZERO
	_base_position = position
	_has_base_position = true
