class_name TutorialBattle2
extends BattleScene

@export var debug_auto_start_on_ready: bool = true
@export var debug_battle_id: String = "tutorial_02_debug"


func _ready() -> void:
    super._ready()

    if debug_auto_start_on_ready and get_tree().current_scene == self:
        battle.call_deferred(debug_battle_id)


func _init_session() -> GdGameSession:
    var session := GdGameSession.new()
    session.setup_tutorial_battle_2()
    return session
