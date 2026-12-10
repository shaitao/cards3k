class_name ShopPurchaseConfirmPopout
extends PopoutContainer

signal purchase_accepted(equipment_kind: int, equipment_name: String, money: int)
signal purchase_rejected(equipment_kind: int, reason: String, money: int)

@export var icon_rect: TextureRect
@export var name_label: Label
@export var description_label: Label
@export var price_label: Label
@export var confirm_button: Button
@export var notification_anchor: Control

var _equipment_kind := 0
var _equipment_name := ""
var _description := ""
var _price := 0
var _icon: Texture2D
var _purchase_done := false


func _ready() -> void:
	super._ready()
	if confirm_button != null and not confirm_button.pressed.is_connected(_on_confirm_pressed):
		confirm_button.pressed.connect(_on_confirm_pressed)
	_apply_state()


func setup(
	equipment_kind: int,
	equipment_name: String,
	description: String,
	price: int,
	icon: Texture2D
) -> void:
	_equipment_kind = equipment_kind
	_equipment_name = equipment_name
	_description = description
	_price = price
	_icon = icon
	_apply_state()


func _apply_state() -> void:
	if icon_rect != null:
		icon_rect.texture = _icon
		if _icon != null:
			icon_rect.modulate = Color.WHITE
		else:
			icon_rect.modulate = Color(1.0, 1.0, 1.0, 0.25)
	if name_label != null:
		name_label.text = _equipment_name
	if description_label != null:
		description_label.text = _description
	if price_label != null:
		price_label.text = str(_price)


func _on_confirm_pressed() -> void:
	if _purchase_done:
		return

	var result: Dictionary = GdPlayer.purchase_equipment(_equipment_kind)
	var money := int(result.get("money", GdPlayer.money()))
	if bool(result.get("accepted", false)):
		_purchase_done = true
		purchase_accepted.emit(_equipment_kind, _equipment_name, money)
		await close_without_free()
		queue_free()
		return

	var reason := str(result.get("reason", "unknown"))
	purchase_rejected.emit(_equipment_kind, reason, money)
	_show_purchase_rejected(reason)


func _show_purchase_rejected(reason: String) -> void:
	var parent := notification_anchor
	if parent == null:
		parent = content
	Notifier.show_at(_purchase_rejected_text(reason), parent)


func _purchase_rejected_text(reason: String) -> String:
	match reason:
		"insufficient_money":
			return tr("铜币不足")
		"no_empty_slot":
			return tr("装备槽已满")
		"invalid_equipment_kind":
			return tr("装备无效")
		"equipment_already_purchased":
			return tr("本次商店已购买装备")
		_:
			return tr("购买失败")
