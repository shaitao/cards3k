class_name FloatEffect
extends Node2D

signal finished

var screen_position: Vector2 = Vector2.ZERO

var move_vector := Vector2(320.0, 0.0)
var move_transition_type: Tween.TransitionType = Tween.TRANS_CUBIC
var move_ease_type: Tween.EaseType = Tween.EASE_OUT
var fade_in_duration := 0.18
var hold_duration := 0.7
var fade_out_duration := 0.25

@export var mover: AsyncMove
@export var fade: AsyncFade


func _ready() -> void:
    _apply_content()


func play() -> void:
    if not is_node_ready():
        await ready

    _apply_content()

    var target_position := _screen_position(screen_position)
    position = target_position - move_vector
    modulate.a = 0.0

    var group := WaitGroup.new()
    group.add(func() -> void:
        if fade != null:
            await fade.fade_in(fade_in_duration, 0.0)
        if hold_duration > 0.0:
            await get_tree().create_timer(hold_duration).timeout
        if fade != null:
            await fade.fade_out(fade_out_duration)
    )
    group.add(func() -> void:
        var total_move_duration := fade_in_duration + hold_duration + fade_out_duration
        if mover != null:
            await mover.move_to(
                target_position,
                total_move_duration,
                move_transition_type,
                move_ease_type
            )
        else:
            position = target_position
    )
    await group.wait()

    finished.emit()
    queue_free()


func _apply_content() -> void:
    pass


func _screen_position(normalized_position: Vector2) -> Vector2:
    var clamped := Vector2(
        clampf(normalized_position.x, -1.0, 1.0),
        clampf(normalized_position.y, -1.0, 1.0)
    )
    var viewport_size := get_viewport().get_visible_rect().size
    return Vector2(
        viewport_size.x * ((clamped.x + 1.0) * 0.5),
        viewport_size.y * ((clamped.y + 1.0) * 0.5)
    )
