class_name ScenarioItemDisplay
extends CanvasLayer

signal dismiss_requested

class DismissWaiter:
	signal finished

	var is_finished: bool = false

	func finish() -> void:
		if is_finished:
			return

		is_finished = true
		finished.emit()

const ITEMS: Dictionary = {
	"taiping_essentials": preload("res://images/item/taiping_essentials.webp"),
}

@export var root: Control
@export var overlay: ColorRect
@export var item_rect: TextureRect
@export var max_width_ratio: float = 0.42
@export var max_height_ratio: float = 0.52
@export var auto_dismiss_delay: float = 2.0

var item_id: String = ""
var variant_name: String = "default"


func _ready() -> void:
	root.visible = false
	root.modulate.a = 0.0
	root.mouse_filter = Control.MOUSE_FILTER_STOP
	root.gui_input.connect(_on_dismiss_gui_input)
	overlay.mouse_filter = Control.MOUSE_FILTER_STOP
	overlay.gui_input.connect(_on_dismiss_gui_input)
	item_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	get_viewport().size_changed.connect(_fit_item)


func show_item(id: String, variant: String = "default", duration: float = 0.25, auto_dismiss: bool = false) -> bool:
	if not is_node_ready():
		await ready

	var item_texture: Texture2D = ITEMS.get(id)
	if item_texture == null:
		push_warning("Unknown item id: %s" % id)
		return false

	item_id = id
	variant_name = variant
	item_rect.texture = item_texture
	_fit_item()

	var waiter := DismissWaiter.new()
	var dismiss_callable := func() -> void:
		waiter.finish()
	dismiss_requested.connect(dismiss_callable)

	root.visible = true
	root.modulate.a = 0.0
	await _fade_to(1.0, duration)

	if auto_dismiss and not waiter.is_finished:
		var timer := get_tree().create_timer(auto_dismiss_delay)
		timer.timeout.connect(func() -> void:
			waiter.finish()
		)

	if not waiter.is_finished:
		await waiter.finished

	if dismiss_requested.is_connected(dismiss_callable):
		dismiss_requested.disconnect(dismiss_callable)

	await hide_item(duration)
	return true


func hide_item(duration: float = 0.25) -> void:
	if root == null or not root.visible:
		return

	await _fade_to(0.0, duration)
	root.visible = false
	item_rect.texture = null
	item_id = ""
	variant_name = "default"


func _fit_item() -> void:
	if item_rect == null or item_rect.texture == null:
		return

	var viewport_size := get_viewport().get_visible_rect().size
	var texture_size := item_rect.texture.get_size()
	if texture_size.x <= 0.0 or texture_size.y <= 0.0:
		return

	var max_size := Vector2(
		viewport_size.x * max_width_ratio,
		viewport_size.y * max_height_ratio
	)
	var scale_factor = min(max_size.x / texture_size.x, max_size.y / texture_size.y)
	item_rect.custom_minimum_size = texture_size * scale_factor


func _fade_to(alpha: float, duration: float) -> void:
	if duration <= 0.0:
		root.modulate.a = alpha
		return

	var tween := create_tween()
	tween.tween_property(root, "modulate:a", alpha, duration)
	await tween.finished


func _on_dismiss_gui_input(event: InputEvent) -> void:
	if not _is_showing():
		return

	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.is_pressed():
		get_viewport().set_input_as_handled()
		dismiss_requested.emit()


func _unhandled_input(event: InputEvent) -> void:
	if not _is_showing():
		return

	var clicked: bool = event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.is_pressed()
	if clicked or event.is_action_pressed(&"ui_accept"):
		get_viewport().set_input_as_handled()
		dismiss_requested.emit()


func _is_showing() -> bool:
	return root != null and root.visible
