extends Control

const DUEL := preload("res://scenes/battle/ModelDuel.tscn")
const DuelController := preload("res://scripts/battle/model_duel.gd")

@onready var story: Button = %Story
@onready var ppo: Button = %PPO
@onready var grppo: Button = %GRPPO
@onready var grpo: Button = %GRPO
@onready var gspo: Button = %GSPO
@onready var status: Label = %Status


func _ready() -> void:
    if not GdGameSession.model_duels_available():
        _open_story.call_deferred()
        return
    story.pressed.connect(_open_story)
    _configure_duel_button(ppo, GdGameSession.MODEL_PPO)
    _configure_duel_button(grppo, GdGameSession.MODEL_GRPPO)
    _configure_duel_button(grpo, GdGameSession.MODEL_GRPO)
    _configure_duel_button(gspo, GdGameSession.MODEL_GSPO)
    story.grab_focus()


func _configure_duel_button(button: Button, model: int) -> void:
    var opponent_name := Avatar.display_name(DuelController.OPPONENT_AVATARS[model])
    button.text = "%s（%s）" % [opponent_name, button.name]
    button.pressed.connect(_open_duel.bind(model))


func _open_story() -> void:
    get_tree().change_scene_to_file("res://scenes/novel/Scenario.tscn")


func _open_duel(model: int) -> void:
    var duel := DUEL.instantiate() as DuelController
    if not duel.prepare(model):
        duel.free()
        status.text = "对手模型加载失败，请检查游戏安装。"
        status.show()
        return
    get_tree().change_scene_to_node(duel)
