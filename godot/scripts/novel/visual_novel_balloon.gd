class_name VisualNovelBalloon
extends CanvasLayer

signal advance_requested
signal dialogue_finished
signal dialogue_line_started(dialogue_line: DialogueLine)
signal speaker_changed(speaker_name: String)
signal save_requested
signal load_requested

class AdvanceWaiter:
    signal finished

    var is_finished: bool = false

    func finish() -> void:
        if is_finished:
            return

        is_finished = true
        finished.emit()

@export var title_text: String = "第一章  南华试炼"
@export var next_action: StringName = &"ui_accept"
@export var skip_action: StringName = &"ui_cancel"

@export var title_label: Label
@export var mask: Control
@export var speaker_label: Label
@export var dialogue_label: DialogueLabel
@export var responses_box: VBoxContainer
@export var auto_button: Button
@export var save_button: Button
@export var load_button: Button
@export var progress_label: Label

var seconds_per_step: float = 0.035
var auto_advance_delay: float = 0.5
var save_load_enabled: bool = true

var dialogue_resource: DialogueResource
var temporary_game_states: Array = []
var is_auto_mode: bool = false

var _advance_token: int = 0

var dialogue_line: DialogueLine:
    set(value):
        dialogue_line = value
        if value == null:
            visible = false
            speaker_changed.emit("")
            dialogue_finished.emit()
        else:
            _apply_dialogue_line()
    get:
        return dialogue_line


func _ready() -> void:
    mask.mouse_filter = Control.MOUSE_FILTER_STOP
    if not mask.gui_input.is_connected(_on_mask_gui_input):
        mask.gui_input.connect(_on_mask_gui_input)
    if not save_button.pressed.is_connected(_on_save_button_pressed):
        save_button.pressed.connect(_on_save_button_pressed)
    if not load_button.pressed.is_connected(_on_load_button_pressed):
        load_button.pressed.connect(_on_load_button_pressed)

    _refresh_save_load_buttons()
    visible = false
    _clear_display()


func start(with_dialogue_resource: DialogueResource, title: String = "", extra_game_states: Array = []) -> void:
    if not is_node_ready():
        await ready

    title_label.text = title_text
    dialogue_label.seconds_per_step = seconds_per_step
    visible = true

    dialogue_resource = with_dialogue_resource
    temporary_game_states = [self] + extra_game_states
    _advance_token += 1
    var token := _advance_token
    var next_line := await dialogue_resource.get_next_dialogue_line(title, temporary_game_states)
    if token == _advance_token:
        dialogue_line = next_line


func _unhandled_input(event: InputEvent) -> void:
    if not visible:
        return

    if not is_instance_valid(dialogue_label):
        return

    var clicked: bool = event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.is_pressed()
    var next_pressed: bool = event.is_action_pressed(next_action)
    var skip_pressed: bool = event.is_action_pressed(skip_action)

    if not clicked and not next_pressed and not skip_pressed:
        return

    get_viewport().set_input_as_handled()

    if dialogue_label.is_typing:
        dialogue_label.skip_typing()
        return

    advance_requested.emit()


func _on_mask_gui_input(event: InputEvent) -> void:
    if not visible:
        return
    if not _is_left_click(event):
        return

    get_viewport().set_input_as_handled()
    _advance_or_skip()


func _apply_dialogue_line() -> void:
    _advance_token += 1
    var token := _advance_token
    _clear_responses()

    speaker_label.text = _speaker_display_name(dialogue_line.character)
    speaker_label.visible = not dialogue_line.character.is_empty()
    speaker_changed.emit(dialogue_line.character)
    dialogue_line_started.emit(dialogue_line)
    _set_progress_visible(false)

    dialogue_label.seconds_per_step = seconds_per_step
    dialogue_label.dialogue_line = dialogue_line
    dialogue_label.type_out()
    await dialogue_label.finished_typing

    if token != _advance_token or dialogue_line == null:
        return

    if not dialogue_line.responses.is_empty():
        _show_responses()
        return

    _set_progress_visible(true)
    await _wait_for_advance()

    if token == _advance_token and dialogue_line != null:
        _next(dialogue_line.next_id)


func _wait_for_advance() -> void:
    var waiter := AdvanceWaiter.new()
    var request_callable := func() -> void:
        waiter.finish()

    advance_requested.connect(request_callable)

    if is_auto_mode:
        var timer := get_tree().create_timer(auto_advance_delay)
        timer.timeout.connect(func() -> void:
            if is_auto_mode:
                waiter.finish()
        )

    await waiter.finished

    if advance_requested.is_connected(request_callable):
        advance_requested.disconnect(request_callable)


func _show_responses() -> void:
    _set_progress_visible(false)
    _clear_responses()
    responses_box.visible = true

    for response: DialogueResponse in dialogue_line.responses:
        if not response.is_allowed:
            continue

        var button := Button.new()
        button.text = response.text
        button.theme_type_variation = &"VNResponseButton"
        button.alignment = HORIZONTAL_ALIGNMENT_LEFT
        button.custom_minimum_size = Vector2(0, 38)
        button.pressed.connect(_on_response_pressed.bind(response))
        responses_box.add_child(button)


func _clear_responses() -> void:
    for child in responses_box.get_children():
        child.queue_free()


func _clear_display() -> void:
    title_label.text = ""
    speaker_label.text = ""
    speaker_label.visible = false
    dialogue_label.text = ""
    progress_label.visible = true
    _set_progress_visible(false)
    responses_box.visible = false
    _clear_responses()


func _speaker_display_name(speaker_name: String) -> String:
    return Avatar.speaker_display_name(speaker_name)


func _next(next_id: String) -> void:
    _advance_token += 1
    var token := _advance_token
    _clear_responses()
    var next_line := await dialogue_resource.get_next_dialogue_line(next_id, temporary_game_states)
    if token == _advance_token:
        dialogue_line = next_line


func _on_response_pressed(response: DialogueResponse) -> void:
    _next(response.next_id)


func _on_auto_button_pressed() -> void:
    set_auto_mode(auto_button.button_pressed)

    if is_auto_mode:
        advance_requested.emit()


func _on_save_button_pressed() -> void:
    if not save_load_enabled:
        return

    set_auto_mode(false)
    save_requested.emit()


func _on_load_button_pressed() -> void:
    if not save_load_enabled:
        return

    set_auto_mode(false)
    load_requested.emit()


func _is_left_click(event: InputEvent) -> bool:
    return event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.is_pressed()


func _advance_or_skip() -> void:
    if not is_instance_valid(dialogue_label):
        return

    if dialogue_label.is_typing:
        dialogue_label.skip_typing()
        return

    advance_requested.emit()


func _set_progress_visible(progress_is_visible: bool) -> void:
    progress_label.modulate.a = 1.0 if progress_is_visible else 0.0


func set_save_load_enabled(is_enabled: bool) -> void:
    save_load_enabled = is_enabled
    if is_node_ready():
        _refresh_save_load_buttons()


func set_auto_mode(is_enabled: bool) -> void:
    is_auto_mode = is_enabled
    auto_button.button_pressed = is_enabled
    auto_button.text = "自动：开" if is_auto_mode else "自动：关"


func _refresh_save_load_buttons() -> void:
    save_button.visible = save_load_enabled
    save_button.disabled = not save_load_enabled
    load_button.visible = save_load_enabled
    load_button.disabled = not save_load_enabled
