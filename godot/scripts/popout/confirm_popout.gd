class_name ConfirmPopout
extends PopoutContainer

signal answer(result: bool)

@export var message_label: Label
@export var confirm_button: Button
@export var cancel_button: Button

var _message := ""
var _answered := false


static func popout_with_text(
	text: String,
	parent: CanvasLayer,
	transparent_mask: bool = false
) -> ConfirmPopout:
	assert(parent != null, "ConfirmPopout.popout_with_text parent must not be null.")

	var scene := load("res://scenes/popout/ConfirmPopout.tscn") as PackedScene
	assert(scene != null, "ConfirmPopout scene must be loadable.")

	var box := scene.instantiate() as ConfirmPopout
	assert(box != null, "ConfirmPopout scene root must be ConfirmPopout.")
	box.set_mask_transparent(transparent_mask)
	box.setup(text)
	parent.add_child(box)
	box.open.call_deferred()
	return box


func _ready() -> void:
	super._ready()
	confirm_button.pressed.connect(_on_confirm_pressed)
	cancel_button.pressed.connect(_on_cancel_pressed)
	_apply_message()


func setup(text: String) -> void:
	_message = text
	_apply_message()


func _apply_message() -> void:
	if message_label != null:
		message_label.text = _message


func _answer(result: bool) -> void:
	if _answered:
		return

	_answered = true
	await close_without_free()
	answer.emit(result)
	queue_free()


func _on_confirm_pressed() -> void:
	await _answer(true)


func _on_cancel_pressed() -> void:
	await _answer(false)


func _on_close_button_pressed() -> void:
	await _answer(false)
