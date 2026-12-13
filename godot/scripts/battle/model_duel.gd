class_name ModelDuel
extends BattleScene

const OPPONENT_AVATARS: Dictionary[int, int] = {
    GdGameSession.MODEL_PPO: Avatar.DuelPortrait.DRAGON,
    GdGameSession.MODEL_GRPPO: Avatar.DuelPortrait.DRAGON_WHALE,
    GdGameSession.MODEL_GRPO: Avatar.DuelPortrait.WHALE,
    GdGameSession.MODEL_GSPO: Avatar.DuelPortrait.QW,
}
# Scale close-up portraits about the top of the head to preserve Nanhua's table framing.
const PORTRAIT_SCALE := 0.75
const PORTRAIT_ANCHOR := Vector2(0.0, -420.0)

var duel_session := GdGameSession.new()


func prepare(model: int) -> bool:
    if not duel_session.setup_model_duel(model, _random_battle_seed()):
        return false
    set_opponent_avatar(OPPONENT_AVATARS[model])
    var portrait_layer: Node2D = $World/CharacterLayer
    portrait_layer.scale = Vector2.ONE * PORTRAIT_SCALE
    portrait_layer.position = PORTRAIT_ANCHOR * (1.0 - PORTRAIT_SCALE)
    return true


func _ready() -> void:
    super._ready()
    var back: Button = %Back
    back.pressed.connect(_return_to_menu)
    if not duel_session.has_session() and not prepare(GdGameSession.MODEL_PPO):
        push_error("无法加载对手模型")
        _return_to_menu.call_deferred()
        return
    var opponent_name: Label = %OpponentName
    opponent_name.text = Avatar.display_name(_opponent_avatar_id)
    finished.connect(_on_finished)
    battle.bind("model_duel").call_deferred()


func _init_session() -> GdGameSession:
    return duel_session


func _on_finished(_result: String) -> void:
    _return_to_menu()


func _return_to_menu() -> void:
    get_tree().change_scene_to_file("res://scenes/Entry.tscn")
