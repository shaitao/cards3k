class_name ScenarioBackground
extends Sprite2D

const BACKGROUNDS: Dictionary = {
	"01.01.昏臣醉宴": preload("res://images/background/01/01.01.昏臣醉宴.webp"),
	"01.02.饥民求告": preload("res://images/background/01/01.02.饥民求告.webp"),
	"01.03.流民上山": preload("res://images/background/01/01.03.流民上山.webp"),
	"01.04.南华观远景": preload("res://images/background/01/01.04.南华观远景.webp"),
	"01.05.南华观山门": preload("res://images/background/01/01.05.南华观山门.webp"),
	"01.06.山谷修行": preload("res://images/background/01/01.06.山谷修行.webp"),
	"01.07.修行结束": preload("res://images/background/01/01.07.修行结束.webp"),
	"01.08.传授幻术": preload("res://images/background/01/01.08.传授幻术.webp"),
	"01.09.南华指山幻境": preload("res://images/background/01/01.09.南华指山幻境.webp"),
}

var background_id: String = ""
var variant_name: String = "default"


func _ready() -> void:
	modulate.a = 0.0


func setup(id: String, variant: String = "default", viewport_size: Vector2 = Vector2.ZERO) -> bool:
	background_id = id
	variant_name = variant

	var background_texture: Texture2D = BACKGROUNDS.get(id)
	if background_texture == null:
		push_warning("Unknown background id: %s" % id)
		return false

	modulate.a = 0.0
	texture = background_texture
	fit_to_viewport(viewport_size)
	return true


func fit_to_viewport(viewport_size: Vector2 = Vector2.ZERO) -> void:
	if texture == null:
		return

	if viewport_size == Vector2.ZERO:
		viewport_size = get_viewport().get_visible_rect().size

	var texture_size := texture.get_size()
	if texture_size.x <= 0.0 or texture_size.y <= 0.0:
		return

	var scale_factor = max(viewport_size.x / texture_size.x, viewport_size.y / texture_size.y)
	centered = true
	position = viewport_size * 0.5
	scale = Vector2.ONE * scale_factor
