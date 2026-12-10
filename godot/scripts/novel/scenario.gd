class_name Scenario
extends Node2D

@export var initial_dialogue_id: String = "chapter_01_nanhua_trial"
@export var start_title: String = "start"
@export var auto_start: bool = true

@export var avatar_scene: PackedScene
@export var dialogue_transition_scene: PackedScene
@export var standard_battle_scene: PackedScene
@export var tutorial_battle_1_scene: PackedScene
@export var tutorial_battle_2_scene: PackedScene
@export var stage: Node2D
@export var stage_camera: Camera2D
@export var background_sprite: ScenarioBackground
@export var avatar_layer: Node2D
@export var item_display: ScenarioItemDisplay
@export var balloon: VisualNovelBalloon
@export var popouts_layer: CanvasLayer
@export var save_screen: SaveScreen
@export var load_save_screen: LoadSaveScreen

var avatar_height_ratio: float = 0.8
var avatar_bottom_offset: float = 32.0
var default_transition_seconds: float = 0.25

const SAVE_VERSION := 1
const SAVE_MAGIC := 0x43335356 # C3SV
const SAVE_BINARY_FORMAT_VERSION := 1
const SAVE_DIR := "user://saves"
const AUTOSAVE_PATH := "user://saves/autosave.sav"

const DIALOGUES: Dictionary = {
    "chapter_01_nanhua_trial": {
        "path": "res://dialogues/chapter_01_nanhua_trial.dialogue",
        "title": "第一章  南华试炼",
        "background": "01.01.昏臣醉宴",
        "background_variant": "scene",
    },
    "chapter_02_julu": {
        "path": "res://dialogues/chapter_02_julu.dialogue",
        "title": "第二章  巨鹿施粥",
        "background": "01.03.流民上山",
        "background_variant": "julu_outskirts",
    },
}

var last_battle_result: String = ""
var current_dialogue_title: String = ""
var current_dialogue_id: String = ""
var current_section_preview: String = ""
var dialogue_resource: DialogueResource
var runtime_state: Dictionary = {}
var flags: Dictionary = {}
var active_avatars: Dictionary = {}
var active_positions: Dictionary = {}
var _current_speaker_avatar_id: int = -1
var _section_preview_title: String = ""
var _pending_battle_transition: SceneTransition
var _autosave_thread: Thread
var _pending_autosave_path: String = ""
var _pending_autosave_state: Dictionary = {}


func _ready() -> void:
    if balloon != null and not balloon.speaker_changed.is_connected(_on_speaker_changed):
        balloon.speaker_changed.connect(_on_speaker_changed)
    if balloon != null and not balloon.dialogue_line_started.is_connected(_on_dialogue_line_started):
        balloon.dialogue_line_started.connect(_on_dialogue_line_started)
    if balloon != null and not balloon.save_requested.is_connected(_on_save_requested):
        balloon.save_requested.connect(_on_save_requested)
    if balloon != null and not balloon.load_requested.is_connected(_on_load_requested):
        balloon.load_requested.connect(_on_load_requested)

    if Engine.has_singleton("DialogueManager"):
        var dialogue_manager := Engine.get_singleton("DialogueManager")
        if not dialogue_manager.passed_title.is_connected(_on_dialogue_title_passed):
            dialogue_manager.passed_title.connect(_on_dialogue_title_passed)

    _refresh_runtime_state("")
    _layout_stage()
    get_viewport().size_changed.connect(_layout_stage)

    if auto_start:
        _auto_start_dialogue.call_deferred()


func _exit_tree() -> void:
    if _autosave_thread != null:
        _autosave_thread.wait_to_finish()
        _autosave_thread = null


func _auto_start_dialogue() -> void:
    await load_dialogue(initial_dialogue_id, start_title)


func load_dialogue(dialogue_id: String, title: String = start_title) -> bool:
    var config: Dictionary = DIALOGUES.get(dialogue_id, {})
    if config.is_empty():
        push_error("Unknown dialogue id: %s" % dialogue_id)
        return false

    _set_dialogue_ui_enabled(false)
    var dialogue_title := str(config.get("title", dialogue_id))
    var transition := _create_dialogue_transition()
    if transition == null:
        _set_dialogue_ui_enabled(true)
        return false
    var transition_time = 4 * default_transition_seconds
    await transition.show_text(dialogue_title, transition_time, 1.25)

    var loaded_dialogue := load(str(config.get("path", ""))) as DialogueResource
    if loaded_dialogue == null:
        push_error("Failed to load dialogue: %s" % str(config.get("path", "")))
        await transition.close(transition_time)
        _set_dialogue_ui_enabled(true)
        return false

    current_dialogue_id = dialogue_id
    dialogue_resource = loaded_dialogue
    current_section_preview = ""
    _section_preview_title = ""
    if balloon != null:
        balloon.title_text = dialogue_title

    _set_dialogue_initial_background(config)
    await transition.close(transition_time)
    _set_dialogue_ui_enabled(true)
    start_dialogue(title)
    return true


func _set_dialogue_ui_enabled(is_enabled: bool) -> void:
    if balloon == null:
        return

    if not is_enabled:
        balloon.set_auto_mode(false)
        balloon.visible = false

    balloon.set_save_load_enabled(is_enabled)


func _create_dialogue_transition() -> DialogueTransition:
    if popouts_layer == null:
        push_error("Scenario.popouts_layer is not assigned.")
        return null
    if dialogue_transition_scene == null:
        push_error("Scenario.dialogue_transition_scene is not assigned.")
        return null

    var transition := dialogue_transition_scene.instantiate() as DialogueTransition
    if transition == null:
        push_error("dialogue_transition_scene must instance a DialogueTransition root.")
        return null

    popouts_layer.add_child(transition)
    return transition


func _set_dialogue_initial_background(config: Dictionary) -> void:
    var background_id := str(config.get("background", ""))
    if background_id.is_empty():
        return

    _set_background(background_id, str(config.get("background_variant", "default")))


func start_dialogue(title: String = start_title) -> void:
    if balloon == null:
        push_error("Scenario.balloon is not assigned.")
        return
    if dialogue_resource == null:
        push_error("Scenario.dialogue_resource is not loaded.")
        return

    current_dialogue_title = title
    if balloon.title_label != null:
        balloon.title_label.text = balloon.title_text
    _mark_runtime_save_point(title)
    balloon.start(dialogue_resource, current_dialogue_title, [{"Scenario": self, "CharacterKind": CharacterKind}])


func show_avatar(avatar_id_value: int, x_position: float = 0.0, pose: String = "normal") -> void:
    x_position = clampf(x_position, -1.0, 1.0)
    var avatar := avatar_scene.instantiate() as Avatar
    if avatar == null:
        push_error("avatar_scene must instance an Avatar root.")
        return

    avatar.name = "Avatar_%s" % avatar_id_value
    avatar.fade_seconds = default_transition_seconds
    if not avatar.setup(avatar_id_value, x_position, pose, _avatar_target_height()):
        avatar.free()
        return

    var existing_at_position: Avatar = active_positions.get(x_position)
    if existing_at_position != null:
        await _remove_avatar(existing_at_position)

    var existing_avatar: Avatar = active_avatars.get(avatar_id_value)
    if existing_avatar != null and existing_avatar != existing_at_position:
        await _remove_avatar(existing_avatar)

    avatar_layer.add_child(avatar)
    avatar.global_position = _avatar_screen_position(x_position)
    active_avatars[avatar_id_value] = avatar
    active_positions[x_position] = avatar
    await avatar.fade_in(default_transition_seconds)
    _refresh_avatar_focus()


func hide_avatar(avatar_id_value: int) -> void:
    var avatar: Avatar = active_avatars.get(avatar_id_value)
    if avatar == null:
        return

    await _remove_avatar(avatar)


func hide_all_avatars() -> void:
    var avatars := active_avatars.values()
    for avatar in avatars:
        if avatar is Avatar and is_instance_valid(avatar):
            await _remove_avatar(avatar)


func show_item(id: String, variant: String = "default") -> void:
    if item_display == null:
        return

    var auto_dismiss := balloon != null and balloon.is_auto_mode
    await item_display.show_item(id, variant, default_transition_seconds, auto_dismiss)


func hide_item() -> void:
    if item_display == null:
        return

    await item_display.hide_item(default_transition_seconds)


func show_background(id: String, variant: String = "default") -> void:
    if background_sprite == null:
        return

    if _pending_battle_transition != null:
        await show_background_immediately(id, variant)
        return
    if background_sprite.background_id == id and background_sprite.variant_name == variant:
        background_sprite.modulate.a = 1.0
        return

    var transition: SceneTransition = await SceneTransition.fade_in(get_tree().get_root(), default_transition_seconds)
    _set_background(id, variant)

    await transition.fade_out(default_transition_seconds)


func show_background_immediately(id: String, variant: String = "default") -> void:
    if background_sprite != null and background_sprite.background_id == id and background_sprite.variant_name == variant:
        background_sprite.modulate.a = 1.0
        await _finish_pending_battle_transition()
        return

    _set_background(id, variant)
    await _finish_pending_battle_transition()


func start_battle(battle_id: String, opponent_avatar_id: int = -1) -> String:
    var battle_setup := _battle_setup_for_id(battle_id, opponent_avatar_id)
    var battle_packed_scene := battle_setup.get("scene") as PackedScene
    if battle_packed_scene == null:
        push_error("Scenario battle scene is not assigned for %s." % battle_id)
        return pass_battle()

    var battle := battle_packed_scene.instantiate() as BattleScene
    battle.set_opponent_kind(int(battle_setup.get("opponent_kind", CharacterKind.NANHUA_IMMORTAL)))
    battle.set_opponent_avatar(
        int(battle_setup.get("opponent_avatar", CharacterKind.NANHUA_IMMORTAL))
    )
    var transition: SceneTransition = await SceneTransition.fade_in(get_tree().get_root())
    _set_stage_visible(false)
    get_tree().get_root().add_child(battle)
    battle.activate_camera()
    await transition.fade_out()

    last_battle_result = await battle.battle(battle_id)
    transition = await SceneTransition.fade_in(get_tree().get_root())
    battle.queue_free()
    if stage_camera != null:
        stage_camera.make_current()
    _set_stage_visible(true)
    _pending_battle_transition = transition
    _finish_pending_battle_transition_deferred.call_deferred()
    _refresh_runtime_state()
    return last_battle_result


func _battle_setup_for_id(battle_id: String, opponent_avatar_id: int) -> Dictionary:
    match battle_id:
        "chapter_01_nanhua_basic":
            return _battle_setup(
                tutorial_battle_1_scene,
                CharacterKind.NANHUA_IMMORTAL,
                CharacterKind.NANHUA_IMMORTAL,
                opponent_avatar_id
            )
        "chapter_01_nanhua_illusion":
            return _battle_setup(
                tutorial_battle_2_scene,
                CharacterKind.NANHUA_IMMORTAL,
                CharacterKind.NANHUA_IMMORTAL,
                opponent_avatar_id
            )
        "chapter_01_refugee_riot":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.REFUGEE,
                CharacterKind.REFUGEE_A,
                opponent_avatar_id
            )
        "chapter_01_bandit_raid":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.BANDIT_LEADER,
                CharacterKind.BANDIT_LEADER,
                opponent_avatar_id
            )
        "chapter_01_nanhua_heart":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.NANHUA_IMMORTAL,
                CharacterKind.NANHUA_IMMORTAL,
                opponent_avatar_id
            )
        "chapter_02_official_thugs":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.OFFICER_LEADER,
                CharacterKind.BANDIT_LEADER,
                opponent_avatar_id
            )
        "chapter_02_zhao_patrol":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.ZHAO_PRIVATE_SOLDIER,
                CharacterKind.BANDIT_LEADER,
                opponent_avatar_id
            )
        "chapter_02_zhao_ambush":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.ZHAO_PRIVATE_SOLDIER,
                CharacterKind.BANDIT_LEADER,
                opponent_avatar_id
            )
        "chapter_02_su_ling_duel":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.ZHANG_JUE,
                CharacterKind.ZHANG_JUE,
                opponent_avatar_id
            )
        "chapter_02_zhao_yong":
            return _battle_setup(
                standard_battle_scene,
                CharacterKind.ZHAO_YONG,
                CharacterKind.BANDIT_LEADER,
                opponent_avatar_id
            )
        _:
            return {}


func _battle_setup(
    scene: PackedScene,
    opponent_kind: int,
    opponent_avatar_id: int,
    override_opponent_avatar_id: int
) -> Dictionary:
    if override_opponent_avatar_id >= 0:
        opponent_avatar_id = override_opponent_avatar_id

    return {
        "scene": scene,
        "opponent_kind": opponent_kind,
        "opponent_avatar": opponent_avatar_id,
    }


func _set_background(id: String, variant: String = "default") -> void:
    if background_sprite == null:
        return
    if background_sprite.setup(id, variant, get_viewport().get_visible_rect().size):
        background_sprite.modulate.a = 1.0


func _finish_pending_battle_transition_deferred() -> void:
    await get_tree().process_frame
    await _finish_pending_battle_transition()


func _finish_pending_battle_transition() -> void:
    var transition := _pending_battle_transition
    if transition == null or not is_instance_valid(transition):
        return

    _pending_battle_transition = null
    await transition.fade_out()


func _set_stage_visible(visible_state: bool) -> void:
    if stage != null:
        stage.visible = visible_state
    if item_display != null:
        item_display.visible = visible_state
    if balloon != null:
        balloon.visible = visible_state


func pass_battle() -> String:
    last_battle_result = "win"
    return last_battle_result


func set_flag(flag_name: String, value: Variant = true) -> void:
    flags[flag_name] = value
    _refresh_runtime_state()


func get_flag(flag_name: String, default_value: Variant = false) -> Variant:
    return flags.get(flag_name, default_value)


func auto_save() -> bool:
    _queue_async_runtime_state_write(AUTOSAVE_PATH, _runtime_state_for_write())
    return true


func manual_save(slot: int = 0) -> bool:
    return write_runtime_state(_manual_save_path(slot))


func autosave_path() -> String:
    return AUTOSAVE_PATH


func manual_save_path(slot: int) -> String:
    return _manual_save_path(slot)


func read_save_slot_state(save_path: String) -> Dictionary:
    var state := Scenario.read_runtime_state(save_path)
    if state.is_empty():
        return {}
    if not _is_displayable_runtime_state(state):
        return {}

    if str(state.get("display_title", "")).is_empty():
        state = state.duplicate(true)
        state["display_title"] = _display_title_from_state(state)
    return state


func write_runtime_state(save_path: String) -> bool:
    var save_error := Scenario._write_runtime_state_to_file(save_path, _runtime_state_for_write())
    if save_error != OK:
        push_error("Failed to write save file: %s" % error_string(save_error))
        return false

    return true


func load_runtime_state(save_path: String) -> bool:
    var state := Scenario.read_runtime_state(save_path)
    if state.is_empty():
        return false
    if int(state.get("version", 0)) != SAVE_VERSION:
        push_error("Unsupported save version: %s" % str(state.get("version", "")))
        return false

    var title := str(state.get("dialogue_title", ""))
    if title.is_empty():
        push_error("Save file has no dialogue title: %s" % save_path)
        return false

    var saved_dialogue_resource := _dialogue_resource_from_state(state, save_path)
    if saved_dialogue_resource == null:
        return false
    if not _restore_player_state_from_state(state, save_path):
        return false

    var saved_flags: Variant = state.get("flags", {})
    flags = {}
    if saved_flags is Dictionary:
        var saved_flags_dictionary := saved_flags as Dictionary
        flags = saved_flags_dictionary.duplicate(true)
    last_battle_result = str(state.get("last_battle_result", ""))
    current_dialogue_id = _dialogue_id_from_state(state, saved_dialogue_resource.resource_path)
    dialogue_resource = saved_dialogue_resource
    current_section_preview = str(state.get("section_preview", ""))
    _section_preview_title = title
    if balloon != null:
        var loaded_title := _dialogue_title_for_id(current_dialogue_id)
        if loaded_title.is_empty():
            loaded_title = _dialogue_title_for_resource_path(dialogue_resource.resource_path)
        if not loaded_title.is_empty():
            balloon.title_text = loaded_title
    runtime_state = state.duplicate(true)
    _current_speaker_avatar_id = int(state.get("current_speaker_avatar_id", -1))
    _restore_avatar_states(state.get("avatars", []))
    start_dialogue(title)
    return true


func _mark_runtime_save_point(title: String) -> void:
    if title.is_empty():
        return

    var previous_title: String = runtime_state.get("dialogue_title", "")
    current_dialogue_title = title
    if title != previous_title:
        current_section_preview = ""
        _section_preview_title = title
    elif _section_preview_title.is_empty():
        _section_preview_title = title
    _refresh_runtime_state(title)

    if title != previous_title:
        auto_save()


func _refresh_runtime_state(title: String = current_dialogue_title) -> void:
    runtime_state = {
        "version": SAVE_VERSION,
        "dialogue_id": current_dialogue_id,
        "dialogue_resource": _dialogue_resource_path(),
        "dialogue_title": title,
        "chapter_title": _dialogue_title_for_id(current_dialogue_id),
        "display_title": _save_display_title(title),
        "section_preview": _section_preview_for_title(title),
        "flags": flags.duplicate(true),
        "last_battle_result": last_battle_result,
        "avatars": _active_avatar_states(),
        "current_speaker_avatar_id": _current_speaker_avatar_id,
    }


func _runtime_state_for_write() -> Dictionary:
    _refresh_runtime_state()
    var state := runtime_state.duplicate(true)
    state["saved_at_unix"] = Time.get_unix_time_from_system()
    state["player_state"] = GdPlayer.load_player_state()
    runtime_state = state.duplicate(true)
    return state


func _queue_async_runtime_state_write(save_path: String, state: Dictionary) -> void:
    _pending_autosave_path = save_path
    _pending_autosave_state = state.duplicate(true)

    if _autosave_thread == null:
        _start_next_autosave.call_deferred()


func _start_next_autosave() -> void:
    if _autosave_thread != null or _pending_autosave_path.is_empty():
        return

    var save_path := _pending_autosave_path
    var state := _pending_autosave_state.duplicate(true)
    _pending_autosave_path = ""
    _pending_autosave_state = {}

    _autosave_thread = Thread.new()
    var start_error := _autosave_thread.start(func() -> int:
        return Scenario._write_runtime_state_to_file(save_path, state)
    )
    if start_error != OK:
        _autosave_thread = null
        push_error("Failed to start autosave thread: %s" % error_string(start_error))
        return

    _poll_autosave.call_deferred()


func _poll_autosave() -> void:
    if _autosave_thread == null:
        return

    if _autosave_thread.is_alive():
        _poll_autosave.call_deferred()
        return

    var save_error: int = _autosave_thread.wait_to_finish()
    _autosave_thread = null
    if save_error != OK:
        push_error("Autosave failed: %s" % error_string(save_error))

    if not _pending_autosave_path.is_empty():
        _start_next_autosave.call_deferred()


static func _write_runtime_state_to_file(save_path: String, state: Dictionary) -> int:
    var dir_error := DirAccess.make_dir_recursive_absolute(save_path.get_base_dir())
    if dir_error != OK:
        return dir_error

    var temporary_path := "%s.tmp" % save_path
    var file := FileAccess.open(temporary_path, FileAccess.WRITE)
    if file == null:
        return FileAccess.get_open_error()

    file.store_32(SAVE_MAGIC)
    file.store_16(SAVE_BINARY_FORMAT_VERSION)
    file.store_var(state, false)
    file.flush()
    file = null

    if FileAccess.file_exists(save_path):
        var remove_error := DirAccess.remove_absolute(save_path)
        if remove_error != OK:
            DirAccess.remove_absolute(temporary_path)
            return remove_error

    var rename_error := DirAccess.rename_absolute(temporary_path, save_path)
    if rename_error != OK:
        DirAccess.remove_absolute(temporary_path)

    return rename_error


static func read_runtime_state(save_path: String) -> Dictionary:
    if not FileAccess.file_exists(save_path):
        return {}

    var file := FileAccess.open(save_path, FileAccess.READ)
    if file == null:
        return {}

    if file.get_length() < 6:
        return {}
    if file.get_32() != SAVE_MAGIC:
        return {}
    if file.get_16() != SAVE_BINARY_FORMAT_VERSION:
        return {}

    var parsed: Variant = file.get_var(false)
    if parsed is Dictionary:
        return parsed

    return {}


func _dialogue_resource_path() -> String:
    if dialogue_resource == null:
        return ""

    return dialogue_resource.resource_path


func _save_display_title(fallback_title: String) -> String:
    var title := ""
    if balloon != null and balloon.title_label != null:
        title = balloon.title_label.text
    if title.is_empty():
        title = fallback_title

    return _normalize_display_title(title)


func _display_title_from_state(state: Dictionary) -> String:
    var title := str(state.get("chapter_title", ""))
    if title.is_empty():
        title = _dialogue_title_for_id(str(state.get("dialogue_id", "")))
    if title.is_empty():
        title = _dialogue_title_for_resource_path(str(state.get("dialogue_resource", "")))
    if title.is_empty():
        title = str(state.get("dialogue_title", ""))

    return _normalize_display_title(title)


func _section_preview_for_title(title: String) -> String:
    if title == _section_preview_title:
        return current_section_preview

    return ""


func _save_preview_from_dialogue_line(line: DialogueLine) -> String:
    if line == null:
        return ""

    var text := str(line.text)
    text = _normalize_save_preview_text(text)
    var speaker := Avatar.speaker_display_name(str(line.character))
    if not speaker.is_empty():
        text = "%s：%s" % [speaker, text]

    return text


func _normalize_save_preview_text(text: String) -> String:
    text = text.strip_edges().replace("\n", " ").replace("\t", " ")
    while text.contains("  "):
        text = text.replace("  ", " ")

    return text


func _normalize_display_title(title: String) -> String:
    title = title.strip_edges().replace("：", " ").replace(":", " ")
    while title.contains("  "):
        title = title.replace("  ", " ")

    return title


func _is_displayable_runtime_state(state: Dictionary) -> bool:
    if int(state.get("version", 0)) != SAVE_VERSION:
        return false
    if str(state.get("dialogue_resource", "")).is_empty():
        return false

    return not str(state.get("dialogue_title", "")).is_empty()


func _dialogue_resource_from_state(state: Dictionary, save_path: String) -> DialogueResource:
    var dialogue_resource_path := _dialogue_resource_path_from_state(state)
    if dialogue_resource_path.is_empty():
        push_error("Save file has no dialogue resource: %s" % save_path)
        return null

    var loaded_resource := load(dialogue_resource_path) as DialogueResource
    if loaded_resource == null:
        push_error("Failed to load saved dialogue resource: %s" % dialogue_resource_path)
        return null

    return loaded_resource


func _dialogue_resource_path_from_state(state: Dictionary) -> String:
    var dialogue_id := str(state.get("dialogue_id", ""))
    var config: Dictionary = DIALOGUES.get(dialogue_id, {})
    if not config.is_empty():
        return str(config.get("path", ""))

    return str(state.get("dialogue_resource", ""))


func _restore_player_state_from_state(state: Dictionary, save_path: String) -> bool:
    if not state.has("player_state"):
        push_error("Save file has no player state: %s" % save_path)
        return false

    var saved_player_state: Variant = state.get("player_state")
    if not (saved_player_state is PackedByteArray):
        push_error("Save file has invalid player state type: %s" % save_path)
        return false

    var player_state_bytes: PackedByteArray = saved_player_state
    if not GdPlayer.restore_player_state(player_state_bytes):
        push_error("Failed to restore player state: %s" % save_path)
        return false

    return true


func _dialogue_id_from_state(state: Dictionary, resource_path: String) -> String:
    var dialogue_id := str(state.get("dialogue_id", ""))
    if DIALOGUES.has(dialogue_id):
        return dialogue_id

    for id in DIALOGUES.keys():
        var config: Dictionary = DIALOGUES.get(id, {})
        if str(config.get("path", "")) == resource_path:
            return str(id)

    return ""


func _dialogue_title_for_id(dialogue_id: String) -> String:
    var config: Dictionary = DIALOGUES.get(dialogue_id, {})
    if config.is_empty():
        return ""

    return str(config.get("title", ""))


func _dialogue_title_for_resource_path(resource_path: String) -> String:
    for config in DIALOGUES.values():
        if str(config.get("path", "")) == resource_path:
            return str(config.get("title", ""))

    return ""


func _manual_save_path(slot: int) -> String:
    return "%s/manual_%d.sav" % [SAVE_DIR, max(slot, 0)]


func _active_avatar_states() -> Array:
    var result: Array = []
    for avatar in active_avatars.values():
        if avatar is Avatar and is_instance_valid(avatar):
            result.append({
                "avatar_id": avatar.avatar_id,
                "screen_x": avatar.screen_x,
                "pose": avatar.pose_name,
            })

    return result


func _restore_avatar_states(avatar_states: Variant) -> void:
    _clear_active_avatars_immediately()
    if avatar_scene == null or avatar_layer == null:
        return
    if not (avatar_states is Array):
        _refresh_avatar_focus()
        return

    var saved_avatars := avatar_states as Array
    for avatar_state: Variant in saved_avatars:
        if not (avatar_state is Dictionary):
            continue

        var avatar_dictionary := avatar_state as Dictionary
        var avatar_id := int(avatar_dictionary.get("avatar_id", -1))
        if avatar_id < 0:
            continue

        var screen_x := clampf(float(avatar_dictionary.get("screen_x", 0.0)), -1.0, 1.0)
        var pose := str(avatar_dictionary.get("pose", "normal"))
        var avatar := avatar_scene.instantiate() as Avatar
        if avatar == null:
            push_error("avatar_scene must instance an Avatar root.")
            continue

        avatar.name = "Avatar_%s" % avatar_id
        avatar.fade_seconds = default_transition_seconds
        if not avatar.setup(avatar_id, screen_x, pose, _avatar_target_height()):
            avatar.free()
            continue

        avatar_layer.add_child(avatar)
        avatar.global_position = _avatar_screen_position(screen_x)
        avatar.modulate.a = 1.0
        active_avatars[avatar_id] = avatar
        active_positions[screen_x] = avatar

    _refresh_avatar_focus()


func _clear_active_avatars_immediately() -> void:
    if avatar_layer != null:
        for child in avatar_layer.get_children():
            if child is Avatar:
                child.queue_free()

    active_avatars.clear()
    active_positions.clear()


func _remove_avatar(avatar: Avatar) -> void:
    if avatar == null or not is_instance_valid(avatar):
        return

    if active_avatars.get(avatar.avatar_id) == avatar:
        active_avatars.erase(avatar.avatar_id)
    if active_positions.get(avatar.screen_x) == avatar:
        active_positions.erase(avatar.screen_x)

    await avatar.fade_out(default_transition_seconds)
    avatar.queue_free()
    _refresh_avatar_focus()


func _on_speaker_changed(speaker_name: String) -> void:
    _current_speaker_avatar_id = Avatar.id_from_speaker_name(speaker_name)
    _refresh_avatar_focus()


func _on_dialogue_line_started(line: DialogueLine) -> void:
    if line == null or current_dialogue_title.is_empty():
        return
    if balloon == null or balloon.dialogue_resource != dialogue_resource:
        return
    if _section_preview_title == current_dialogue_title and not current_section_preview.is_empty():
        return

    var preview := _save_preview_from_dialogue_line(line)
    if preview.is_empty():
        return

    current_section_preview = preview
    _section_preview_title = current_dialogue_title
    _refresh_runtime_state(current_dialogue_title)
    auto_save()


func _on_dialogue_title_passed(title: String) -> void:
    if balloon == null or not balloon.visible:
        return
    if balloon.dialogue_resource != dialogue_resource:
        return

    _mark_runtime_save_point(title)


func _on_save_requested() -> void:
    var was_balloon_visible := _hide_balloon_for_popout()
    await save_screen.open()
    await _restore_balloon_after_popout(save_screen, was_balloon_visible)


func _on_load_requested() -> void:
    var was_balloon_visible := _hide_balloon_for_popout()
    await load_save_screen.open()
    await _restore_balloon_after_popout(load_save_screen, was_balloon_visible)


func _hide_balloon_for_popout() -> bool:
    var was_balloon_visible := balloon != null and balloon.visible
    if balloon != null:
        balloon.visible = false
    return was_balloon_visible


func _restore_balloon_after_popout(popout: PopoutContainer, was_balloon_visible: bool) -> void:
    if popout != null and popout.visible:
        await popout.closed

    if popout == load_save_screen and load_save_screen.loaded_save:
        return

    if balloon != null:
        balloon.visible = was_balloon_visible


func _refresh_avatar_focus() -> void:
    var has_active_speaker := _current_speaker_avatar_id >= 0 and active_avatars.has(_current_speaker_avatar_id)
    for avatar in active_avatars.values():
        if avatar is Avatar and is_instance_valid(avatar):
            avatar.set_speaking(not has_active_speaker or avatar.avatar_id == _current_speaker_avatar_id, default_transition_seconds)


func _layout_stage() -> void:
    var viewport_size := get_viewport().get_visible_rect().size

    if stage_camera != null:
        stage_camera.position = viewport_size * 0.5

    for x_position in active_positions.keys():
        var avatar: Avatar = active_positions.get(x_position)
        if avatar != null and is_instance_valid(avatar):
            avatar.global_position = _avatar_screen_position(avatar.screen_x)
            avatar.set_target_height(_avatar_target_height())

    _fit_background()


func _fit_background() -> void:
    if background_sprite == null:
        return

    background_sprite.fit_to_viewport(get_viewport().get_visible_rect().size)


func _avatar_target_height() -> float:
    return get_viewport().get_visible_rect().size.y * avatar_height_ratio


func _avatar_screen_position(x_position: float) -> Vector2:
    var viewport_size := get_viewport().get_visible_rect().size
    return Vector2(
        viewport_size.x * ((clampf(x_position, -1.0, 1.0) + 1.0) * 0.5),
        viewport_size.y + avatar_bottom_offset
    )
