class_name ShopPopout
extends PopoutContainer

signal confirmed
signal refresh_requested
signal item_purchased(equipment_kind: int)
signal purchase_rejected(equipment_kind: int, reason: String)

@export var refresh_button: Button
@export var confirm_button: Button
@export var money_label: Label
@export var today_shelf: ShopShelf
@export var premium_shelf: ShopShelf
@export var notification_anchor: Control
@export var purchase_confirm_scene: PackedScene
@export var player_money := 0:
	set(value):
		player_money = value
		_refresh_money_label()


static func popout(parent: Node) -> ShopPopout:
	assert(parent != null, "ShopPopout.popout parent must not be null.")

	var scene := load("res://scenes/shop/ShopPopout.tscn") as PackedScene
	assert(scene != null, "ShopPopout scene must be loadable.")

	var shop_popout := scene.instantiate() as ShopPopout
	assert(shop_popout != null, "ShopPopout scene root must be ShopPopout.")
	parent.add_child(shop_popout)
	shop_popout.open.call_deferred()
	return shop_popout


func _ready() -> void:
	super._ready()
	player_money = GdPlayer.money()
	_refresh_money_label()
	if refresh_button != null:
		if not refresh_button.pressed.is_connected(_on_refresh_pressed):
			refresh_button.pressed.connect(_on_refresh_pressed)
	if confirm_button != null and not confirm_button.pressed.is_connected(_on_confirm_pressed):
		confirm_button.pressed.connect(_on_confirm_pressed)
	_bind_shelf(today_shelf)
	_bind_shelf(premium_shelf)
	refresh_shelves()


func open() -> void:
	player_money = GdPlayer.money()
	await super.open()


func refresh_shelves() -> void:
	if today_shelf != null:
		today_shelf.set_items(GdPlayer.sample_common_equipments())
	if premium_shelf != null:
		premium_shelf.set_items(GdPlayer.sample_premium_equipments())


func _on_refresh_pressed() -> void:
	var result: Dictionary = GdPlayer.refresh_shop()
	player_money = int(result.get("money", GdPlayer.money()))
	if not bool(result.get("accepted", false)):
		_show_refresh_rejected(str(result.get("reason", "unknown")))
		return

	refresh_shelves()
	refresh_requested.emit()


func _on_confirm_pressed() -> void:
	await close_without_free()
	confirmed.emit()
	queue_free()


func _refresh_money_label() -> void:
	if money_label != null:
		money_label.text = str(player_money)


func _bind_shelf(shelf: ShopShelf) -> void:
	if shelf != null and not shelf.item_selected.is_connected(_on_shelf_item_selected):
		shelf.item_selected.connect(_on_shelf_item_selected)


func _on_shelf_item_selected(shelf: ShopShelf, item: ShopItem) -> void:
	if shelf == null or item == null:
		return

	assert(purchase_confirm_scene != null, "ShopPurchaseConfirmPopout scene must be assigned.")

	var detail_box := purchase_confirm_scene.instantiate() as PopoutContainer
	assert(detail_box != null, "ShopPurchaseConfirmPopout scene root must be PopoutContainer.")
	detail_box.call(
		"setup",
		item.equipment_kind,
		item.display_name(),
		item.description(),
		item.price(),
		item.icon_texture()
	)
	Signal(detail_box, "purchase_accepted").connect(_on_purchase_accepted.bind(shelf, item))
	Signal(detail_box, "purchase_rejected").connect(_on_purchase_rejected)
	add_child(detail_box)
	detail_box.open.call_deferred()


func _on_purchase_accepted(
	equipment_kind: int,
	equipment_name: String,
	money: int,
	shelf: ShopShelf,
	item: ShopItem
) -> void:
	player_money = money
	if is_instance_valid(shelf) and is_instance_valid(item):
		shelf.remove_item(item)
	item_purchased.emit(equipment_kind)
	_show_purchase_accepted(equipment_name)


func _on_purchase_rejected(equipment_kind: int, reason: String, money: int) -> void:
	player_money = money
	purchase_rejected.emit(equipment_kind, reason)


func _show_purchase_accepted(equipment_name: String) -> void:
	Notifier.show_at(_purchase_accepted_text(equipment_name), _notification_parent())


func _purchase_accepted_text(equipment_name: String) -> String:
	return tr("购买「%s」成功") % equipment_name


func _show_refresh_rejected(reason: String) -> void:
	Notifier.show_at(_refresh_rejected_text(reason), _notification_parent())


func _refresh_rejected_text(reason: String) -> String:
	match reason:
		"insufficient_money":
			return tr("钱不够")
		_:
			return tr("刷新失败")


func _notification_parent() -> Control:
	if notification_anchor != null:
		return notification_anchor

	return content
