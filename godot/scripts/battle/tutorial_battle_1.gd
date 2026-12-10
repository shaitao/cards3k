class_name TutorialBattle1
extends BattleScene

const TUTORIAL_DIALOGUE: DialogueResource = preload("res://dialogues/battle_tutorial_01.dialogue")

@export var debug_auto_start_on_ready: bool = true
@export var debug_battle_id: String = "tutorial_01_debug"

var _has_played_deal_dialogue := false

func _ready() -> void:
    super._ready()
    disable_skill_panel()

    if debug_auto_start_on_ready and get_tree().current_scene == self:
        battle.call_deferred(debug_battle_id)

func _setup_battle() -> void:
    _has_played_deal_dialogue = false
    await super._setup_battle()


func _init_session() -> GdGameSession:
    var session := GdGameSession.new()
    session.setup_tutorial_battle_1()
    return session


func _handle_parallel_event(event: Dictionary) -> void:
    var has_cards_dealt := _event_has_cards_dealt(event)
    await super._handle_parallel_event(event)

    if has_cards_dealt and not _has_played_deal_dialogue:
        _has_played_deal_dialogue = true
        await _play_tutorial_dialogue("after_deal")


func _handle_game_ended(event: Dictionary) -> void:
    pause_battle()
    _set_player_turn(false)
    await super._handle_game_ended(event)


func _play_tutorial_dialogue(title: String) -> void:
    await play_dialogue(TUTORIAL_DIALOGUE, title)


func _event_has_cards_dealt(event: Dictionary) -> bool:
    for child_event in event.get("events", []):
        if str(child_event.get("type", "")) == "cards_dealt":
            return true

    return false
