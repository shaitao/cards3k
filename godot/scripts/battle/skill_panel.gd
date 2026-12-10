@tool
extends PanelContainer
class_name SkillPanelView

signal skill_pressed(skill_kind: int)

const MAX_SKILL_SLOTS := 3

@export var skill_slots_container: Container
@export var power_bar: ProgressBarView
@export var target_avatar_id: int = 0

var _session: GdGameSession


func _ready() -> void:
    _connect_skill_slots()
    refresh()


func bind_avatar(session: GdGameSession, avatar_id: int) -> void:
    _session = session
    target_avatar_id = avatar_id
    refresh()


func clear() -> void:
    for slot in _skill_slots():
        slot.clear_skill()
    _set_power(0, 0)


func refresh() -> void:
    if not is_node_ready():
        return
    if _session == null or not _session.has_session():
        clear()
        return

    _apply_avatar_view(_session.avatar_view(target_avatar_id))


func _apply_avatar_view(avatar: Dictionary) -> void:
    if str(avatar.get("type", "")) != "avatar":
        clear()
        return

    _set_power(
        float(avatar.get("strategy_power", 0.0)),
        float(avatar.get("max_strategy_power", 0.0))
    )
    _apply_skills(avatar.get("skills", []))


func _apply_skills(skills: Array) -> void:
    var slots := _skill_slots()
    for index in range(slots.size()):
        var slot := slots[index]
        if index >= MAX_SKILL_SLOTS or index >= skills.size():
            slot.clear_skill()
            continue

        var skill := skills[index] as GdSkill
        if skill == null:
            slot.clear_skill()
            continue

        var skill_kind := skill.kind()
        slot.set_skill(skill_kind, _skill_display_name(skill, skill_kind))


func set_pending_skill(skill_kind: int) -> void:
    for slot in _skill_slots():
        slot.is_selected = skill_kind != GdSkill.SKILL_NONE and slot.skill_kind == skill_kind


func _set_power(current_power: float, max_power: float) -> void:
    if power_bar != null:
        power_bar.set_value(current_power, max_power)


func _skill_display_name(skill: GdSkill, skill_kind: int) -> String:
    return "%s(%s)" % [
        SkillCatalog.display_name_for_skill(skill),
        _number_text(_session.skill_strategy_power_cost(target_avatar_id, skill_kind)),
    ]


func _number_text(value: float) -> String:
    if is_equal_approx(value, roundf(value)):
        return "%d" % roundi(value)

    return "%.1f" % value


func _skill_slots() -> Array[SkillSlotView]:
    var slots: Array[SkillSlotView] = []
    if skill_slots_container == null:
        return slots

    for child in skill_slots_container.get_children():
        var slot := child as SkillSlotView
        if slot != null:
            slots.append(slot)

    return slots


func _connect_skill_slots() -> void:
    for slot in _skill_slots():
        if not slot.skill_pressed.is_connected(_on_skill_slot_pressed):
            slot.skill_pressed.connect(_on_skill_slot_pressed)


func _on_skill_slot_pressed(skill_kind: int) -> void:
    skill_pressed.emit(skill_kind)
