class_name WaitGroup
extends RefCounted

signal completed

var _pending := 0

func add(task: Callable) -> void:
	_pending += 1
	_run(task)


func wait() -> void:
	if _pending > 0:
		await completed


func _run(task: Callable) -> void:
	await task.call()
	_done()


func _done() -> void:
	_pending -= 1
	if _pending <= 0:
		completed.emit()
