class_name BattleScene
extends Node2D

signal finished(result: String)

@export var auto_finish: bool = false
@export var open_shop_after_battle: bool = true
@export var ai_action_delay: float = 0.35
@export var battle_camera: Camera2D
@export var balloon: VisualNovelBalloon
@export var player_deck: PlayerDeck
@export var opponent_deck: OpponentDeck
@export var opponent_avatar_sprite: Sprite2D
@export var open_area: OpenArea
@export var pattern_label: Label
@export var confirm_button: Button
@export var pass_button: Button
@export var hint_button: Button
@export var skill_group: Control
@export var score_label: Label
@export var skill_panel: SkillPanelView
@export var center_notification: Control
@export var world_effect: Node
@export var shop_popout: ShopPopout

var battle_id: String = ""

const IMMEDIATE_SKILLS := [
    GdSkill.SKILL_ILLUSION,
]

var _session: GdGameSession
var _is_player_turn := false
var _is_advancing := false
var _is_paused := false
var _is_confirming_skill := false
var _continue_input: Dictionary = {}
var _pending_skill := GdSkill.SKILL_NONE
var _skill_panel_enabled := true
var _opponent_avatar_id: int = CharacterKind.NANHUA_IMMORTAL
var _opponent_character_kind: int = CharacterKind.NANHUA_IMMORTAL


func _ready() -> void:
    if balloon != null:
        balloon.visible = false
        balloon.set_save_load_enabled(false)

    _apply_opponent_avatar()
    _connect_ui()
    _set_player_turn(false)
    _set_action_bar_pattern({})


func battle(with_battle_id: String) -> String:
    battle_id = with_battle_id
    activate_camera()

    if auto_finish:
        await get_tree().process_frame
        return "win"

    await _setup_battle()

    var result: String = await finished
    return result


func activate_camera() -> void:
    if battle_camera != null:
        battle_camera.make_current()


func set_opponent_avatar(avatar_id: int) -> void:
    _opponent_avatar_id = avatar_id
    _apply_opponent_avatar()


func set_opponent_kind(opponent_kind: int) -> void:
    _opponent_character_kind = opponent_kind


func finish(result: String = "win") -> void:
    finished.emit(result)


func disable_skill_panel() -> void:
    _skill_panel_enabled = false
    _set_skill_panel_visible(false)


func enable_skill_panel() -> void:
    _skill_panel_enabled = true
    _bind_skill_panel()
    _refresh_skill_panel()
    _refresh_score_label()
    _set_skill_panel_visible(_is_player_turn)


func _connect_ui() -> void:
    if confirm_button != null and not confirm_button.pressed.is_connected(_on_confirm_button_pressed):
        confirm_button.pressed.connect(_on_confirm_button_pressed)
    if pass_button != null and not pass_button.pressed.is_connected(_on_pass_button_pressed):
        pass_button.pressed.connect(_on_pass_button_pressed)
    if hint_button != null and not hint_button.pressed.is_connected(_on_hint_button_pressed):
        hint_button.pressed.connect(_on_hint_button_pressed)
    if skill_panel != null and not skill_panel.skill_pressed.is_connected(_on_skill_pressed):
        skill_panel.skill_pressed.connect(_on_skill_pressed)
    if (
        player_deck != null
        and not player_deck.card_pending_changed.is_connected(_on_player_card_pending_changed)
    ):
        player_deck.card_pending_changed.connect(_on_player_card_pending_changed)


func _apply_opponent_avatar() -> void:
    if opponent_avatar_sprite == null:
        return

    var texture: Texture2D = Avatar.AVATARS.get(_opponent_avatar_id)
    if texture == null:
        push_warning("Unknown opponent avatar id: %s" % _opponent_avatar_id)
        return

    var target_size := Vector2.ZERO
    if opponent_avatar_sprite.texture != null:
        target_size = opponent_avatar_sprite.texture.get_size() * opponent_avatar_sprite.scale

    opponent_avatar_sprite.texture = texture
    if target_size.x <= 0.0 or target_size.y <= 0.0:
        return

    var texture_size := texture.get_size()
    if texture_size.x <= 0.0 or texture_size.y <= 0.0:
        return

    opponent_avatar_sprite.scale = Vector2(
        target_size.x / texture_size.x,
        target_size.y / texture_size.y
    )


func _init_session() -> GdGameSession:
    var session := GdGameSession.new()
    session.setup_standard_battle(
        _opponent_character_kind,
        _random_battle_seed()
    )
    return session


func _random_battle_seed() -> int:
    return randi()


func _setup_battle() -> void:
    _session = _init_session()
    _is_paused = false
    _continue_input = {}
    _set_pending_skill(GdSkill.SKILL_NONE)
    _clear_card_views(player_deck)
    _clear_card_views(opponent_deck)
    await open_area.clear_cards()
    _set_player_turn(false)
    _set_action_bar_pattern({})
    _bind_skill_panel()
    _refresh_score_label()
    await continue_battle()


func pause_battle() -> void:
    _is_paused = true


func continue_battle(input: Dictionary = {}) -> void:
    _continue_input = input
    _is_paused = false

    if _session == null or _is_advancing:
        return

    await _advance()


func _advance() -> void:
    if _session == null or _is_advancing:
        return

    _is_advancing = true

    while not _is_paused:
        var events: Array[Dictionary] = _session.next(_continue_input)
        _continue_input = {}

        if events.is_empty():
            break

        await _handle_events(events)
        if _is_paused:
            break

    _is_advancing = false


func _handle_event(event: Dictionary) -> void:
    match str(event.get("type", "")):
        "parallel":
            await _handle_parallel_event(event)
        "game_started":
            pass
        "cards_dealt":
            await _handle_cards_dealt(event)
        "card_transformed":
            await _handle_card_transformed(event)
        "turn_started":
            _handle_turn_started(event)
        "turn_ended":
            pass
        "wait":
            await _handle_wait(event)
        "cards_played":
            await _handle_cards_played(event)
        "score_effect_triggered":
            await _handle_score_effect_triggered(event)
        "strategy_power_changed":
            await _handle_strategy_power_changed(event)
        "strategy_power_cost_changed":
            await _handle_strategy_power_cost_changed(event)
        "turn_passed":
            await _handle_turn_passed(event)
        "turn_timed_out":
            _set_action_bar_pattern({
                "type": "timeout",
            })
        "invalid_action":
            _handle_invalid_action(event)
        "action_accepted":
            await _handle_action_accepted(event)
        "action_rejected":
            _handle_action_rejected(event)
        "game_ended":
            await _handle_game_ended(event)

    _refresh_skill_panel()
    _refresh_score_label()


func _handle_events(events: Array[Dictionary]) -> void:
    for child_event: Dictionary in events:
        await _handle_event(child_event)
        if _is_paused:
            return


func _handle_wait(event: Dictionary) -> void:
    match str(event.get("wait_for", "")):
        "avatar_action":
            await _handle_waiting_for_avatar_action(event)
        "none":
            pass


func _handle_parallel_event(event: Dictionary) -> void:
    var events: Array[Dictionary] = event.get("events", [])
    var group := WaitGroup.new()
    for child_event: Dictionary in events:
        var handled_event := child_event
        group.add(func():
            await _handle_event(handled_event)
        )
    await group.wait()


func _handle_cards_dealt(event: Dictionary) -> void:
    var avatar_id := int(event.avatar_id)
    var cards: Array = event.get("cards", [])

    if avatar_id == _session.player_avatar_id():
        for card: GdCard in cards:
            await player_deck.insert_card_data(card)
    elif avatar_id == _session.opponent_avatar_id():
        for card: GdCard in cards:
            await opponent_deck.insert_card_data(card)


func _handle_card_transformed(event: Dictionary) -> void:
    var avatar_id := int(event.get("avatar_id", 0))
    var from_card := event.get("from") as GdCard
    var to_card := event.get("to") as GdCard
    if from_card == null or to_card == null:
        return

    if avatar_id != _session.player_avatar_id() or player_deck == null:
        return

    await player_deck.transform_card_data(from_card, to_card)


func _handle_action_accepted(event: Dictionary) -> void:
    var action: Dictionary = event.get("action", {})
    if str(action.get("type", "")) != "use_skill":
        return

    if open_area != null:
        await open_area.clear_pass()

    await _show_avatar_skill_effect(
        int(action.get("avatar_id", 0)),
        _skill_name(int(action.get("skill", GdSkill.SKILL_NONE)))
    )


func _handle_turn_started(event: Dictionary) -> void:
    var avatar_id := int(event.avatar_id)
    _set_pending_skill(GdSkill.SKILL_NONE)
    player_deck.set_turn_active(avatar_id == _session.player_avatar_id())
    opponent_deck.set_turn_active(avatar_id == _session.opponent_avatar_id())
    _set_player_turn(false)
    _set_action_bar_pattern({})


func _handle_waiting_for_avatar_action(event: Dictionary) -> void:
    var avatar_id := int(event.get("avatar_id", 0))

    if avatar_id == _session.player_avatar_id():
        _set_player_turn(true)
        _update_action_bar_check_result()
        pause_battle()
        return

    _set_player_turn(false)
    if ai_action_delay > 0.0:
        await get_tree().create_timer(ai_action_delay).timeout

    var ai_action: Dictionary = _session.ai_action(avatar_id, GdGameSession.AI_DIFFICULTY_HARD)
    continue_battle(ai_action)


func _handle_cards_played(event: Dictionary) -> void:
    var avatar_id := int(event.get("avatar_id", 0))
    var cards: Array[GdCard] = _cards_from_event_pattern(event)
    var group := WaitGroup.new()

    if avatar_id == _session.player_avatar_id():
        group.add(func():
            await player_deck.play_pending_cards()
        )
    elif avatar_id == _session.opponent_avatar_id():
        group.add(func():
            await opponent_deck.remove_cards(cards.size())
        )

    group.add(func():
        await open_area.clear_cards()
    )
    await group.wait()

    if not cards.is_empty():
        await open_area.show_cards(cards)

    _set_pending_skill(GdSkill.SKILL_NONE)
    _set_action_bar_pattern({})


func _handle_score_effect_triggered(event: Dictionary) -> void:
    var equipment_kind := int(event.get("source_id", 0))
    if not EquipmentKind.is_valid_kind(equipment_kind):
        return

    var effect := EquipmentFloatEffect.spawn(
        world_effect,
        _equipment_effect_name(equipment_kind),
        _equipment_effect_screen_position(int(event.get("avatar_id", 0))),
        _equipment_effect_move_vector(int(event.get("avatar_id", 0))),
        _equipment_effect_icon(equipment_kind),
        _score_effect_detail(event)
    )
    assert(effect != null, "EquipmentFloatEffect.spawn must return an effect instance")
    await effect.finished


func _handle_strategy_power_changed(event: Dictionary) -> void:
    _refresh_skill_panel()

    var equipment_kind := int(event.get("source_id", 0))
    if not EquipmentKind.is_valid_kind(equipment_kind):
        return

    var effect := EquipmentFloatEffect.spawn(
        world_effect,
        _equipment_effect_name(equipment_kind),
        _equipment_effect_screen_position(int(event.get("avatar_id", 0))),
        _equipment_effect_move_vector(int(event.get("avatar_id", 0))),
        _equipment_effect_icon(equipment_kind),
        _strategy_power_effect_detail(event)
    )
    assert(effect != null, "EquipmentFloatEffect.spawn must return an effect instance")
    await effect.finished


func _handle_strategy_power_cost_changed(event: Dictionary) -> void:
    _refresh_skill_panel()

    var equipment_kind := int(event.get("source_id", 0))
    if not EquipmentKind.is_valid_kind(equipment_kind):
        return

    var effect := EquipmentFloatEffect.spawn(
        world_effect,
        _equipment_effect_name(equipment_kind),
        _equipment_effect_screen_position(int(event.get("avatar_id", 0))),
        _equipment_effect_move_vector(int(event.get("avatar_id", 0))),
        _equipment_effect_icon(equipment_kind),
        _strategy_power_cost_effect_detail(event)
    )
    assert(effect != null, "EquipmentFloatEffect.spawn must return an effect instance")
    await effect.finished


func _handle_turn_passed(event: Dictionary) -> void:
    var avatar_id := int(event.get("avatar_id", 0))
    if avatar_id == _session.opponent_avatar_id() and open_area != null:
        await open_area.show_pass()

    _set_action_bar_pattern({
        "type": "pass",
    })


func play_dialogue(dialogue: DialogueResource, title: String) -> void:
    var finished_signal: Signal = balloon.dialogue_finished
    balloon.start(dialogue, title)
    await finished_signal


func _handle_invalid_action(event: Dictionary) -> void:
    var reason := str(event.get("reason", "invalid_action"))
    _show_reject_message(reason)


func _handle_action_rejected(event: Dictionary) -> void:
    var reason := str(event.get("reason", ""))
    _show_reject_message(reason)

    var action: Dictionary = event.get("action", {})
    if _session != null and int(action.get("avatar_id", 0)) == _session.player_avatar_id():
        _set_player_turn(true)
        pause_battle()


func _handle_game_ended(event: Dictionary) -> void:
    pause_battle()
    _set_player_turn(false)
    var winner := int(event.get("winner", 0))
    var result := "win" if winner == _session.player_avatar_id() else "lose"
    await _show_settlement(result)
    if open_shop_after_battle:
        await _show_shop()
    finish(result)


func _on_player_card_pending_changed(_card: Card, _is_open: bool, _is_pending: bool) -> void:
    _update_action_bar_check_result()


func _show_settlement(result: String) -> void:
    var score_result: Dictionary = {}
    if _session != null:
        score_result = _session.score_result(_session.player_avatar_id())

    var popout := BattleSettlementPopout.popout_with_result(
        result,
        score_result,
        _settlement_parent()
    )
    await popout.confirmed


func _show_shop() -> void:
    var confirmed_signal: Signal = shop_popout.confirmed
    await shop_popout.open()
    await confirmed_signal


func _settlement_parent() -> Node:
    if center_notification != null and center_notification.get_parent() != null:
        return center_notification.get_parent()

    return self


func _on_confirm_button_pressed() -> void:
    if not _is_player_turn or _is_advancing:
        return

    var pattern := _check_selected_pattern()
    if not _is_playable_pattern(pattern):
        return

    _set_player_turn(false)
    var skill = null
    if _pending_skill != GdSkill.SKILL_NONE:
        skill = _pending_skill
    await continue_battle({
        "type": "play_cards",
        "avatar_id": _session.player_avatar_id(),
        "skill": skill,
        "cards": player_deck.pending_card_contents(),
    })


func _on_pass_button_pressed() -> void:
    if not _is_player_turn or _is_advancing or not _can_player_pass():
        return

    _set_player_turn(false)
    _set_pending_skill(GdSkill.SKILL_NONE)
    await player_deck.clear_pending_cards()
    _set_action_bar_pattern({})
    await continue_battle({
        "type": "pass",
        "avatar_id": _session.player_avatar_id(),
    })


func _on_hint_button_pressed() -> void:
    if not _is_player_turn or _is_advancing:
        return

    _set_pending_skill(GdSkill.SKILL_NONE)
    await player_deck.clear_pending_cards()

    var cards: Array[GdCard] = _session.hint_cards(_session.player_avatar_id())
    if cards.is_empty():
        _set_action_bar_pattern({})
        if pattern_label != null:
            pattern_label.text = "无可出牌"
        return

    await player_deck.select_cards(cards)


func _on_skill_pressed(skill_kind: int) -> void:
    if skill_kind == GdSkill.SKILL_NONE or not _is_player_turn or _is_advancing or _is_confirming_skill:
        return

    if not _is_immediate_skill(skill_kind):
        _set_pending_skill(GdSkill.SKILL_NONE if _pending_skill == skill_kind else skill_kind)
        _update_action_bar_check_result()
        return

    if not _can_use_skill_now(skill_kind):
        _show_reject_message("insufficient_strategy_power")
        return

    _is_confirming_skill = true
    var confirmed: bool = await _confirm_skill_use(skill_kind)
    _is_confirming_skill = false
    if not confirmed:
        _update_action_bar_check_result()
        return

    _set_player_turn(false)
    await continue_battle({
        "type": "use_skill",
        "avatar_id": _session.player_avatar_id(),
        "skill": skill_kind,
    })


func _can_use_skill_now(skill_kind: int) -> bool:
    if _session == null or not _session.has_session():
        return false

    var avatar := _session.avatar_view(_session.player_avatar_id())
    if str(avatar.get("type", "")) != "avatar":
        return false

    return float(avatar.get("strategy_power", 0.0)) >= _session.skill_strategy_power_cost(
        _session.player_avatar_id(),
        skill_kind
    )


func _confirm_skill_use(skill_kind: int) -> bool:
    var parent := _confirm_popout_parent()
    if parent == null:
        return true

    var box := ConfirmPopout.popout_with_text(_skill_confirm_text(skill_kind), parent, true)
    return await box.answer


func _confirm_popout_parent() -> CanvasLayer:
    if center_notification == null:
        return null

    return center_notification.get_parent() as CanvasLayer


func _skill_confirm_text(skill_kind: int) -> String:
    var note := _skill_note(skill_kind)
    var note_text := "" if note.is_empty() else "\n%s" % note
    return "策力消耗：%s，效果：%s%s\n是否使用「%s」？" % [
        _skill_strategy_power_cost_text(skill_kind),
        _skill_description(skill_kind),
        note_text,
        _skill_name(skill_kind),
    ]


func _skill_strategy_power_cost_text(skill_kind: int) -> String:
    if _session == null or not _session.has_session():
        return "0"

    return _plain_number_text(
        _session.skill_strategy_power_cost(_session.player_avatar_id(), skill_kind)
    )


func _skill_description(skill_kind: int) -> String:
    match skill_kind:
        GdSkill.SKILL_ILLUSION:
            return "将自己随机一张非王手牌变成万能牌。"
        _:
            return ""


func _skill_note(skill_kind: int) -> String:
    match skill_kind:
        GdSkill.SKILL_ILLUSION:
            return "【万能牌】：与其他牌一起打出时，可以替代任意非王点数。"
        _:
            return ""


func _is_immediate_skill(skill_kind: int) -> bool:
    return skill_kind in IMMEDIATE_SKILLS


func _update_action_bar_check_result() -> void:
    if _session == null or not _is_player_turn:
        _set_action_bar_pattern({})
        return

    _set_action_bar_pattern(_check_selected_pattern())


func _check_selected_pattern() -> Dictionary:
    var selected_cards := player_deck.pending_card_contents()
    if selected_cards.is_empty():
        if _pending_skill != GdSkill.SKILL_NONE:
            return {
                "type": "pending_skill",
                "skill": _pending_skill,
            }
        return {}

    return _session.selected_pattern_for_avatar(
        _session.player_avatar_id(),
        selected_cards,
        _pending_skill
    )


func _set_action_bar_pattern(pattern: Dictionary) -> void:
    var pattern_type := str(pattern.get("type", ""))
    var is_playable := _is_playable_pattern(pattern)

    if confirm_button != null:
        confirm_button.visible = is_playable
        confirm_button.disabled = not is_playable or not _is_player_turn

    if pattern_label == null:
        return

    if pattern.is_empty():
        pattern_label.text = ""
    elif pattern_type == "invalid_pattern":
        pattern_label.text = "牌型无效"
    elif pattern_type == "pattern_checked":
        pattern_label.text = _reject_reason_text(str(pattern.get("reason", "")))
    elif pattern_type == "pending_skill":
        pattern_label.text = "已选择：%s" % _skill_name(int(pattern.get("skill", GdSkill.SKILL_NONE)))
    elif pattern_type == "pass":
        pattern_label.text = "不出"
    elif pattern_type == "timeout":
        pattern_label.text = "超时"
    else:
        pattern_label.text = _pattern_type_text(pattern_type, pattern)


func _set_player_turn(is_player_turn: bool) -> void:
    _is_player_turn = is_player_turn
    if player_deck != null:
        player_deck.set_interactable(is_player_turn)
    _set_skill_panel_visible(is_player_turn)
    if pass_button != null:
        pass_button.visible = is_player_turn
        pass_button.disabled = not is_player_turn or not _can_player_pass()
    if hint_button != null:
        hint_button.visible = is_player_turn
        hint_button.disabled = not is_player_turn
    if confirm_button != null:
        confirm_button.disabled = not is_player_turn or not confirm_button.visible


func _can_player_pass() -> bool:
    return _session != null and _session.can_pass(_session.player_avatar_id())


func _bind_skill_panel() -> void:
    if skill_panel != null:
        skill_panel.bind_avatar(_session, _session.player_avatar_id())


func _refresh_skill_panel() -> void:
    if skill_panel != null:
        skill_panel.refresh()


func _refresh_score_label() -> void:
    if score_label == null:
        return

    score_label.text = "得分：%d" % _current_player_score()


func _current_player_score() -> int:
    if _session == null or not _session.has_session():
        return 0

    return _session.current_score(_session.player_avatar_id())


func _set_skill_panel_visible(panel_is_visible: bool) -> void:
    if skill_group != null:
        skill_group.visible = _skill_panel_enabled and panel_is_visible


func _set_pending_skill(skill_kind: int) -> void:
    _pending_skill = skill_kind
    if skill_panel != null:
        skill_panel.set_pending_skill(_pending_skill)


func _show_reject_message(reason: String) -> void:
    if center_notification == null:
        return

    Notifier.show_at(_reject_reason_text(reason), center_notification)


func _show_avatar_skill_effect(avatar_id: int, skill_display_name: String) -> void:
    var effect := AvatarFloatEffect.spawn(
        world_effect,
        _avatar_effect_id(avatar_id),
        _avatar_effect_name(avatar_id),
        skill_display_name,
        _avatar_effect_screen_position(avatar_id),
        _avatar_effect_move_vector(avatar_id)
    )
    assert(effect != null, "AvatarFloatEffect.spawn must return an effect instance")
    await effect.finished


func _skill_name(skill_kind: int) -> String:
    return SkillCatalog.display_name_for_kind(skill_kind)


func _avatar_effect_move_vector(avatar_id: int) -> Vector2:
    var player_move_vector := Vector2(-260.0, 0.0)
    if _session != null and avatar_id == _session.player_avatar_id():
        return player_move_vector

    return Vector2(-player_move_vector.x, player_move_vector.y)


func _avatar_effect_screen_position(avatar_id: int) -> Vector2:
    var player_screen_position := Vector2(0.5, 0.3)
    if _session != null and avatar_id == _session.player_avatar_id():
        return player_screen_position

    return Vector2(
        - player_screen_position.x,
        player_screen_position.y
    )


func _avatar_effect_id(avatar_id: int) -> int:
    if _session == null:
        return CharacterKind.ZHANG_JUE

    if avatar_id == _session.opponent_avatar_id():
        return _opponent_avatar_id

    var avatar := _session.avatar_view(avatar_id)
    return Avatar.id_from_kind(str(avatar.get("kind", "")))


func _avatar_effect_name(avatar_id: int) -> String:
    return Avatar.display_name(_avatar_effect_id(avatar_id))


func _equipment_effect_screen_position(_avatar_id: int) -> Vector2:
    return Vector2(0.6, -0.3)


func _equipment_effect_move_vector(_avatar_id: int) -> Vector2:
    return Vector2(-100.0, 0.0)


func _equipment_effect_name(equipment_kind: int) -> String:
    var fallback := EquipmentKind.kind_name_for(equipment_kind)
    return ShopItem.display_name_for_kind(equipment_kind, fallback)


func _equipment_effect_icon(equipment_kind: int) -> Texture2D:
    var kind_name := EquipmentKind.kind_name_for(equipment_kind)
    if kind_name.is_empty():
        return null

    return load(ShopItem.ICON_PATH_FORMAT % kind_name) as Texture2D


func _score_effect_detail(event: Dictionary) -> String:
    var details: Array[String] = []
    var score_bonus := float(event.get("score_bonus", 0.0))
    var multiplier_bonus := float(event.get("multiplier_bonus", 0.0))
    if not is_zero_approx(score_bonus):
        details.append("积分 %s" % _signed_number_text(score_bonus))
    if not is_zero_approx(multiplier_bonus):
        details.append("倍率 %s" % _signed_decimal_text(multiplier_bonus))

    return "  ".join(PackedStringArray(details))


func _strategy_power_effect_detail(event: Dictionary) -> String:
    var strategy_power_bonus := float(event.get("strategy_power_bonus", 0.0))
    if is_zero_approx(strategy_power_bonus):
        return ""

    return "策力 %s" % _signed_number_text(strategy_power_bonus)


func _strategy_power_cost_effect_detail(event: Dictionary) -> String:
    var coefficient_delta := float(event.get("strategy_power_cost_coefficient_delta", 0.0))
    if is_zero_approx(coefficient_delta):
        return ""

    var label := "技能"
    var skill_variant = event.get("skill", null)
    if skill_variant != null:
        var skill_kind := int(skill_variant)
        if skill_kind != GdSkill.SKILL_NONE:
            label = _skill_name(skill_kind)

    return "%s消耗 %s" % [
        label,
        _signed_percent_text(coefficient_delta)
    ]


func _signed_number_text(value: float) -> String:
    if is_equal_approx(value, roundf(value)):
        var int_value := roundi(value)
        return "+%d" % int_value if int_value > 0 else "%d" % int_value

    return _signed_decimal_text(value)


func _plain_number_text(value: float) -> String:
    if is_equal_approx(value, roundf(value)):
        return "%d" % roundi(value)

    return "%.1f" % value


func _signed_decimal_text(value: float) -> String:
    return "+%.1f" % value if value > 0.0 else "%.1f" % value


func _signed_percent_text(value: float) -> String:
    var percent := value * 100.0
    if is_equal_approx(percent, roundf(percent)):
        var int_percent := roundi(percent)
        return "+%d%%" % int_percent if int_percent > 0 else "%d%%" % int_percent

    return "+%.1f%%" % percent if percent > 0.0 else "%.1f%%" % percent


func _is_playable_pattern(pattern: Dictionary) -> bool:
    if pattern.is_empty():
        return false

    return str(pattern.get("type", "")) not in [
        "invalid_pattern",
        "pattern_checked",
        "pending_skill",
        "pass",
        "timeout",
    ]


func _cards_from_event_pattern(event: Dictionary) -> Array[GdCard]:
    var pattern: Dictionary = event.get("pattern", {})
    var raw_cards: Array = pattern.get("cards", [])
    var cards: Array[GdCard] = []
    for card: GdCard in raw_cards:
        cards.append(card)
    return cards


func _clear_card_views(node: Node) -> void:
    if node == null:
        return

    for child in node.get_children():
        if child is Card:
            child.free()


func _pattern_type_text(pattern_type: String, pattern: Dictionary = {}) -> String:
    match pattern_type:
        "single":
            return "单牌"
        "pair":
            return "对子"
        "triple":
            return "三张"
        "three_with_one":
            return "三带一"
        "three_with_pair":
            return "三带二"
        "straight":
            return "顺子"
        "pair_sequence":
            return "连对"
        "airplane":
            return _airplane_type_text(pattern)
        "bomb":
            return "炸弹"
        "joker_bomb":
            return "王炸"
        _:
            return pattern_type


func _airplane_type_text(pattern: Dictionary = {}) -> String:
    var pair_ranks: Array = pattern.get("pair_ranks", [])
    if not pair_ranks.is_empty():
        return "飞机带双"

    var single_ranks: Array = pattern.get("single_ranks", [])
    if not single_ranks.is_empty():
        return "飞机带单"

    return "飞机"


func _reject_reason_text(reason: String) -> String:
    match reason:
        "cards_not_in_hand":
            return "牌不在手牌中"
        "player_has_no_skill":
            return "没有这个技能"
        "skill_has_no_target":
            return "没有可选目标"
        "insufficient_strategy_power":
            return "策力不足"
        "unrecognized_pattern":
            return "牌型无效"
        "pattern_cannot_beat_opponent":
            return "压不过上家"
        "cannot_pass_without_opponent_pattern":
            return "牌桌为空，必须出牌"
        "not_current_player":
            return "还没到你"
        "waiting_for_avatar_action":
            return "等待玩家出牌"
        "game_already_ended":
            return "战斗已结束"
        "not_waiting_for_action":
            return "现在不能出牌"
        _:
            return reason
