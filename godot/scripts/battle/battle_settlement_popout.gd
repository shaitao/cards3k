class_name BattleSettlementPopout
extends PopoutContainer

signal confirmed

@export var title_label: Label
@export var result_label: Label
@export var rank_label: Label
@export var score_label: Label
@export var progress_bar: Range
@export var b_threshold_label: Label
@export var a_threshold_label: Label
@export var s_threshold_label: Label
@export var b_rank_label: Label
@export var a_rank_label: Label
@export var s_rank_label: Label
@export var enemy_score_label: Label
@export var pattern_score_label: Label
@export var skill_score_label: Label
@export var multiplier_label: Label
@export var confirm_button: Button

const ACTIVE_RANK_COLOR := Color(1.0, 0.86, 0.48, 1.0)
const INACTIVE_RANK_COLOR := Color(0.62, 0.72, 0.68, 1.0)
const SCORE_ANIMATION_SECONDS := 0.75

var _battle_result := "win"
var _score_result: Dictionary = {}
var _confirmed := false
var _target_rating_score := 0
var _target_settlement_score := 0
var _progress_max_score := 1
var _animated_rating_score := 0.0:
    set(value):
        _animated_rating_score = value
        _refresh_animated_score()
var _animated_settlement_score := 0.0:
    set(value):
        _animated_settlement_score = value
        _refresh_animated_score()
var _score_tween: Tween


static func popout_with_result(
    battle_result: String,
    score_result: Dictionary,
    parent: Node
) -> BattleSettlementPopout:
    assert(parent != null, "BattleSettlementPopout.popout_with_result parent must not be null.")

    var scene := load("res://scenes/battle/BattleSettlementPopout.tscn") as PackedScene
    assert(scene != null, "BattleSettlementPopout scene must be loadable.")

    var popout := scene.instantiate() as BattleSettlementPopout
    assert(popout != null, "BattleSettlementPopout scene root must be BattleSettlementPopout.")
    popout.setup(battle_result, score_result)
    parent.add_child(popout)
    popout.open.call_deferred()
    return popout


func _ready() -> void:
    super._ready()
    if confirm_button != null and not confirm_button.pressed.is_connected(_on_confirm_pressed):
        confirm_button.pressed.connect(_on_confirm_pressed)
    _apply_result()


func open() -> void:
    await super.open()
    _play_score_animation()


func setup(battle_result: String, score_result: Dictionary = {}) -> void:
    _battle_result = battle_result
    _score_result = score_result.duplicate(true)
    _apply_result()


func _apply_result() -> void:
    if not is_node_ready():
        return

    var is_win := _battle_result == "win"
    var has_score := bool(_score_result.get("available", false))
    var rank := str(_score_result.get("rank", "B" if is_win else "-"))
    var rating_score := int(_score_result.get("rating_score", 0))
    var settlement_score := int(_score_result.get("settlement_score", rating_score))
    var b_score := int(_score_result.get("b_score", 0))
    var a_score := int(_score_result.get("a_score", 50))
    var s_score := int(_score_result.get("s_score", 100))
    _target_rating_score = rating_score if has_score else 0
    _target_settlement_score = settlement_score if has_score else 0
    _progress_max_score = max(max(s_score, _target_rating_score), 1)

    title_label.text = "胜局结算" if is_win else "败局结算"
    result_label.text = "胜利" if is_win else "失败"
    rank_label.text = rank if has_score else "-"
    score_label.text = "0"
    b_threshold_label.text = str(b_score)
    a_threshold_label.text = str(a_score)
    s_threshold_label.text = str(s_score)
    enemy_score_label.text = str(_score_result.get("enemy_remain_score", 0))
    pattern_score_label.text = str(_score_result.get("pattern_score", 0))
    skill_score_label.text = str(_score_result.get("skill_score", 0))
    multiplier_label.text = _multiplier_text(int(_score_result.get("bet_multiplier", 100)))
    _animated_rating_score = 0.0
    _animated_settlement_score = 0.0
    _set_progress(0, _progress_max_score)
    _highlight_rank(rank if has_score else "")


func _set_progress(value: int, max_value: int) -> void:
    if progress_bar == null:
        return

    progress_bar.min_value = 0
    progress_bar.max_value = max_value
    progress_bar.value = clampi(value, 0, max_value)


func _highlight_rank(rank: String) -> void:
    _set_rank_label_color(b_rank_label, rank == "B")
    _set_rank_label_color(a_rank_label, rank == "A")
    _set_rank_label_color(s_rank_label, rank == "S")


func _set_rank_label_color(label: Label, active: bool) -> void:
    if label == null:
        return

    label.add_theme_color_override("font_color", ACTIVE_RANK_COLOR if active else INACTIVE_RANK_COLOR)


func _play_score_animation() -> void:
    if not is_node_ready():
        return
    if _score_tween != null and _score_tween.is_valid():
        _score_tween.kill()

    _animated_rating_score = 0.0
    _animated_settlement_score = 0.0

    if _target_rating_score <= 0 and _target_settlement_score <= 0:
        _refresh_animated_score()
        return

    _score_tween = create_tween()
    _score_tween.set_parallel(true)
    _score_tween.set_trans(Tween.TRANS_CUBIC)
    _score_tween.set_ease(Tween.EASE_OUT)
    _score_tween.tween_property(self, "_animated_rating_score", float(_target_rating_score), SCORE_ANIMATION_SECONDS)
    _score_tween.tween_property(self, "_animated_settlement_score", float(_target_settlement_score), SCORE_ANIMATION_SECONDS)


func _refresh_animated_score() -> void:
    if not is_node_ready():
        return

    if score_label != null:
        score_label.text = str(roundi(_animated_settlement_score))
    _set_progress(roundi(_animated_rating_score), _progress_max_score)


func _multiplier_text(multiplier: int) -> String:
    if multiplier % 100 == 0:
        @warning_ignore("integer_division")
        return "x%d" % int(multiplier / 100)

    return "x%.2f" % (float(multiplier) / 100.0)


func _confirm() -> void:
    if _confirmed:
        return

    _confirmed = true
    await close_without_free()
    confirmed.emit()
    queue_free()


func _on_confirm_pressed() -> void:
    await _confirm()


func _on_close_button_pressed() -> void:
    await _confirm()
