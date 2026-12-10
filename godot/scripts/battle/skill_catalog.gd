class_name SkillCatalog
extends RefCounted

const KIND_IDS: Dictionary = {
	GdSkill.SKILL_ILLUSION: "illusion",
}

const DISPLAY_NAME_KEYS: Dictionary = {
	"illusion": "skill.illusion",
}

const DEFAULT_DISPLAY_NAMES: Dictionary = {
	"illusion": "幻术",
}


static func id_for_kind(skill_kind: int) -> String:
	return str(KIND_IDS.get(skill_kind, ""))


static func display_name_for_kind(skill_kind: int) -> String:
	var skill_id := id_for_kind(skill_kind)
	return display_name(skill_id, str(skill_kind))


static func display_name_for_skill(skill: GdSkill) -> String:
	if skill == null:
		return ""

	var fallback := display_name_for_kind(skill.kind())
	return display_name(str(skill.id()), fallback)


static func display_name(skill_id: String, fallback: String = "") -> String:
	if skill_id.is_empty():
		return fallback

	var key := str(DISPLAY_NAME_KEYS.get(skill_id, ""))
	if not key.is_empty():
		var translated := str(TranslationServer.translate(key))
		if translated != key:
			return translated

	return str(DEFAULT_DISPLAY_NAMES.get(skill_id, fallback))
