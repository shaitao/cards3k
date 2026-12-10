class_name ShopShelf
extends PanelContainer

signal item_selected(shelf: ShopShelf, item: ShopItem)
signal item_added(item: ShopItem)
signal item_removed(equipment_kind: int)

@export var item_scene: PackedScene
@export var items_container: HBoxContainer


func _ready() -> void:
	for item: ShopItem in items():
		_connect_item(item)


func add_item(equipment_kind: int) -> ShopItem:
	var item := item_scene.instantiate() as ShopItem
	items_container.add_child(item)
	item.setup(equipment_kind)
	_connect_item(item)
	item_added.emit(item)
	return item


func remove_item(item: ShopItem) -> bool:
	if item == null:
		return false
	if item.get_parent() != items_container:
		return false

	var removed_kind := item.equipment_kind
	if item.selected.is_connected(_on_item_selected):
		item.selected.disconnect(_on_item_selected)
	items_container.remove_child(item)
	item.queue_free()
	item_removed.emit(removed_kind)
	return true


func remove_item_at(index: int) -> bool:
	var item_list := items()
	if index < 0 or index >= item_list.size():
		return false

	return remove_item(item_list[index] as ShopItem)


func delete_item(item: ShopItem) -> bool:
	return remove_item(item)


func delete_item_at(index: int) -> bool:
	return remove_item_at(index)


func clear_items() -> void:
	for item: ShopItem in items():
		remove_item(item)


func set_items(kinds: Array) -> void:
	clear_items()
	for equipment_kind in kinds:
		add_item(int(equipment_kind))


func items() -> Array:
	var result: Array = []
	if items_container == null:
		return result

	for child in items_container.get_children():
		if child is ShopItem:
			result.push_back(child)
	return result


func equipment_kinds() -> Array:
	var result: Array = []
	for item: ShopItem in items():
		result.push_back(item.equipment_kind)
	return result


func _connect_item(item: ShopItem) -> void:
	if item != null and not item.selected.is_connected(_on_item_selected):
		item.selected.connect(_on_item_selected)


func _on_item_selected(item: ShopItem) -> void:
	item_selected.emit(self, item)
