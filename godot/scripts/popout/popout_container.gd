class_name PopoutContainer
extends Control

signal closed

@export var mask: Control
@export var content: Control
@export var close_button: Button
@export var content_fade: AsyncFade
@export var popout_duration: float = 0.18
@export var close_duration: float = 0.12
@export var start_scale: float = 0.8
@export var free_on_close: bool = true

var mask_is_transparent := false
var _is_animating := false
var _close_requested := false
var _close_should_free := true
var _base_mask_color := Color(0.0, 0.0, 0.0, 0.55)


func set_mask_transparent(is_transparent: bool) -> void:
	mask_is_transparent = is_transparent
	if is_node_ready():
		_apply_mask_transparency()


func open() -> void:
	visible = false
	await _play_popout()


func _ready() -> void:
	_capture_base_mask_color()
	_apply_mask_transparency()
	close_button.pressed.connect(_on_close_button_pressed)
	_reset_hidden()


func _play_popout() -> void:
	if _is_animating:
		return

	_is_animating = true
	if not is_node_ready():
		await ready

	visible = true
	mask.visible = true
	content.visible = true
	content.modulate.a = 0.0
	content.scale = Vector2.ONE * start_scale
	await _update_content_pivot()

	var wait_group := WaitGroup.new()
	wait_group.add(func():
		await content_fade.fade_in(popout_duration, 0.0)
	)
	wait_group.add(func():
		await _scale_content(Vector2.ONE, popout_duration, Tween.EASE_OUT)
	)
	await wait_group.wait()
	_is_animating = false
	if _close_requested:
		var should_free := _close_should_free
		_close_requested = false
		_close_should_free = true
		if should_free:
			await close_free()
		else:
			await close_without_free()


func close_free() -> void:
	if _is_animating:
		_close_requested = true
		_close_should_free = true
		await tree_exited
		return

	await close_without_free()
	queue_free()


func close_without_free() -> void:
	if _is_animating:
		_close_requested = true
		_close_should_free = false
		await closed
		return

	_is_animating = true
	if not is_node_ready():
		await ready

	await _update_content_pivot()
	var wait_group := WaitGroup.new()
	wait_group.add(func():
		await content_fade.fade_out(close_duration)
	)
	wait_group.add(func():
		await _scale_content(Vector2.ONE * start_scale, close_duration, Tween.EASE_IN)
	)
	await wait_group.wait()

	_reset_hidden()
	_is_animating = false
	closed.emit()


func _reset_hidden() -> void:
	visible = false
	mask.visible = false
	content.visible = false
	content.modulate.a = 0.0
	content.scale = Vector2.ONE * start_scale


func _capture_base_mask_color() -> void:
	var mask_rect := mask as ColorRect
	if mask_rect != null:
		_base_mask_color = mask_rect.color


func _apply_mask_transparency() -> void:
	var mask_rect := mask as ColorRect
	if mask_rect == null:
		return

	var color := _base_mask_color
	if mask_is_transparent:
		color.a = 0.0
	mask_rect.color = color


func _scale_content(target_scale: Vector2, duration: float, ease_type: Tween.EaseType) -> void:
	if duration <= 0.0:
		content.scale = target_scale
		await get_tree().process_frame
		return

	var tween := create_tween()
	tween.set_trans(Tween.TRANS_QUAD)
	tween.set_ease(ease_type)
	tween.tween_property(content, "scale", target_scale, duration)
	await tween.finished


func _update_content_pivot() -> void:
	await get_tree().process_frame
	content.pivot_offset = content.size * 0.5


func _on_close_button_pressed() -> void:
	if free_on_close:
		close_free()
	else:
		close_without_free()
