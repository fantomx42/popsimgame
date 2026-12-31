extends Control
## Ruins & Memory — read-only exhibit for a finished sim run.
##
## Loads data/exhibit.json, a compact deterministic extract of the 501 MB
## tools --json report for seed 42 (1,000 years). Renders the camp governance
## timeline, the causal chain behind each camp's fate, and the ruins /
## fading-lore record. Click a camp (or a timeline row) to read its chain.

const DATA_PATH := "res://data/exhibit.json"

const BG := Color("17130f")
const PANEL_BG := Color("211b15")
const BORDER := Color("3d342a")
const TEXT := Color("ddd4c4")
const DIM := Color("9a8d7a")
const FAINT := Color("6b6152")
const AMBER := Color("d9a441")
const RED := Color("d4574a")
const GREEN := Color("74c07c")

var _data: Dictionary = {}
var _chain_summary: Label
var _chain_detail: Label
var _camp_buttons: Dictionary = {}
var _selected: int = -1


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	DisplayServer.window_set_size(Vector2i(1440, 880))
	get_window().title = "Ruins & Memory - seed 42, 1000 years"
	var raw := FileAccess.get_file_as_string(DATA_PATH)
	if raw.is_empty():
		_fail("could not read " + DATA_PATH)
		return
	var parsed: Variant = JSON.parse_string(raw)
	if not (parsed is Dictionary):
		_fail("exhibit.json did not parse as a JSON object")
		return
	_data = parsed
	_build()


func _build() -> void:
	var meta: Dictionary = _data.get("meta", {})
	var verdict: Dictionary = _data.get("verdict", {})
	var summary: Dictionary = _data.get("summary", {})
	var timeline: Array = _data.get("timeline", [])
	var camps: Array = _data.get("camps", [])

	var bg := ColorRect.new()
	bg.color = BG
	bg.mouse_filter = Control.MOUSE_FILTER_IGNORE
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(bg)

	var margin := MarginContainer.new()
	margin.add_theme_constant_override("margin_left", 18)
	margin.add_theme_constant_override("margin_right", 18)
	margin.add_theme_constant_override("margin_top", 14)
	margin.add_theme_constant_override("margin_bottom", 10)
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(margin)

	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 10)
	margin.add_child(root)

	# ---- title row + verdict badge ----
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 14)
	root.add_child(head)

	var title_box := VBoxContainer.new()
	title_box.add_theme_constant_override("separation", 1)
	head.add_child(title_box)

	var title := Label.new()
	title.text = "RUINS & MEMORY"
	title.add_theme_font_size_override("font_size", 24)
	title.add_theme_color_override("font_color", AMBER)
	title_box.add_child(title)

	var subtitle := Label.new()
	subtitle.text = "a thousand years of 201,600 cells - seed %d - %s %s" % [int(meta.get("seed", 0)), String(meta.get("era", "?")), String(meta.get("era_bp", ""))]
	subtitle.add_theme_font_size_override("font_size", 12)
	subtitle.add_theme_color_override("font_color", DIM)
	title_box.add_child(subtitle)

	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(spacer)

	var badge := PanelContainer.new()
	var badge_sb := StyleBoxFlat.new()
	badge_sb.bg_color = Color("16301c")
	badge_sb.border_color = GREEN
	badge_sb.set_border_width_all(1)
	badge_sb.set_corner_radius_all(6)
	badge_sb.content_margin_left = 12.0
	badge_sb.content_margin_right = 12.0
	badge_sb.content_margin_top = 6.0
	badge_sb.content_margin_bottom = 6.0
	badge.add_theme_stylebox_override("panel", badge_sb)
	head.add_child(badge)

	var badge_label := Label.new()
	var bounded: bool = bool(verdict.get("bounded", false))
	var violations: int = int(verdict.get("violations", -1))
	if bounded and violations == 0:
		badge_label.text = "BOUNDED - 0 violations - %s days - pop %d" % [_num(int(meta.get("days", 0))), int(verdict.get("final_population", 0))]
		badge_label.add_theme_color_override("font_color", GREEN)
	else:
		badge_label.text = "UNBOUNDED - %d violations" % violations
		badge_label.add_theme_color_override("font_color", RED)
	badge_label.add_theme_font_size_override("font_size", 13)
	badge.add_child(badge_label)

	# ---- run stats strip ----
	var stats := Label.new()
	stats.text = "pop %s - births %s - marriages %s - quarrels %s - structures %s - footpaths %s - tracks %s - stone roads %s - piety %d - diplomacy %d" % [
		_num(int(summary.get("population", 0))), _num(int(summary.get("births", 0))),
		_num(int(summary.get("marriages", 0))), _num(int(summary.get("quarrels", 0))),
		_num(int(summary.get("structures", 0))), _num(int(summary.get("footpaths", 0))),
		_num(int(summary.get("tracks", 0))), _num(int(summary.get("stone_roads", 0))),
		int(summary.get("mean_piety", 0)), int(summary.get("mean_diplomacy", 0)),
	]
	stats.add_theme_font_size_override("font_size", 12)
	stats.add_theme_color_override("font_color", FAINT)
	root.add_child(stats)

	# ---- body: camps | timeline | memory ----
	var body := HBoxContainer.new()
	body.add_theme_constant_override("separation", 12)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	root.add_child(body)

	_build_camps(body, camps)
	_build_timeline(body, timeline)
	_build_memory(body)

	# ---- causal chain (bottom) ----
	var chain_panel := _make_panel()
	chain_panel.custom_minimum_size = Vector2(0, 96)
	root.add_child(chain_panel)

	var chain_box := VBoxContainer.new()
	chain_box.add_theme_constant_override("separation", 4)
	chain_panel.add_child(chain_box)

	_chain_summary = Label.new()
	_chain_summary.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_chain_summary.add_theme_font_size_override("font_size", 14)
	_chain_summary.add_theme_color_override("font_color", TEXT)
	chain_box.add_child(_chain_summary)

	_chain_detail = Label.new()
	_chain_detail.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_chain_detail.add_theme_font_size_override("font_size", 11)
	_chain_detail.add_theme_color_override("font_color", DIM)
	chain_box.add_child(_chain_detail)

	# ---- footer ----
	var footer := Label.new()
	footer.text = "source: %s (501 MB) -> data/exhibit.json via extract_exhibit.py - simulated %s hours at %s ticks/s - run took %s s" % [
		String(meta.get("source", "?")), _num(int(meta.get("hours", 0))),
		_num(int(meta.get("ticks_per_sec", 0))), _num(int(meta.get("elapsed_secs", 0))),
	]
	footer.add_theme_font_size_override("font_size", 11)
	footer.add_theme_color_override("font_color", FAINT)
	root.add_child(footer)

	# open on the camp that died, if any
	_selected = -1
	for c in camps:
		if bool(c.get("collapsed", false)):
			_selected = int(c.get("camp_id", 0))
			break
	if _selected == -1 and not camps.is_empty():
		_selected = int(camps[0].get("camp_id", 0))
	_select_camp(_selected)


func _build_camps(body: HBoxContainer, camps: Array) -> void:
	var panel := _make_panel()
	panel.custom_minimum_size = Vector2(292, 0)
	body.add_child(panel)

	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 6)
	panel.add_child(box)
	box.add_child(_header("THE FIVE CAMPS"))

	for c in camps:
		var cid := int(c.get("camp_id", 0))
		var collapsed: bool = bool(c.get("collapsed", false))
		var b := Button.new()
		b.flat = true
		if collapsed:
			b.text = "Camp %d - %s - FELL" % [cid, String(c.get("form", "?"))]
			b.add_theme_color_override("font_color", RED)
		else:
			b.text = "Camp %d - %s" % [cid, String(c.get("form", "?"))]
			b.add_theme_color_override("font_color", TEXT)
		b.add_theme_font_size_override("font_size", 12)
		b.add_theme_color_override("font_hover_color", AMBER)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.pressed.connect(_on_camp_pressed.bind(cid))
		_camp_buttons[cid] = b
		box.add_child(b)

	var note := Label.new()
	note.text = "click a camp to read its chain"
	note.add_theme_font_size_override("font_size", 11)
	note.add_theme_color_override("font_color", FAINT)
	box.add_child(note)


func _build_timeline(body: HBoxContainer, timeline: Array) -> void:
	var panel := _make_panel()
	panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.add_child(panel)

	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 4)
	panel.add_child(box)
	box.add_child(_header("GOVERNANCE TIMELINE - %d recorded shifts" % timeline.size()))

	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	box.add_child(scroll)

	var list := VBoxContainer.new()
	list.add_theme_constant_override("separation", 2)
	scroll.add_child(list)

	for t in timeline:
		var cid := int(t.get("camp_id", 0))
		var is_collapse: bool = String(t.get("kind", "")) == "collapse"
		var row := Button.new()
		row.flat = true
		row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_theme_font_size_override("font_size", 12 if is_collapse else 11)
		if is_collapse:
			row.text = "D%d h%d - CAMP %d COLLAPSED - %s" % [int(t.get("day", 0)), int(t.get("hour", 0)), cid, String(t.get("cause", ""))]
			row.add_theme_color_override("font_color", RED)
		else:
			row.text = "D%d h%d - Camp %d - %s - %s" % [int(t.get("day", 0)), int(t.get("hour", 0)), cid, String(t.get("text", "")), String(t.get("cause", ""))]
			row.add_theme_color_override("font_color", TEXT)
		row.add_theme_color_override("font_hover_color", AMBER)
		row.pressed.connect(_on_camp_pressed.bind(cid))
		list.add_child(row)


func _build_memory(body: HBoxContainer) -> void:
	var panel := _make_panel()
	panel.custom_minimum_size = Vector2(330, 0)
	body.add_child(panel)

	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 6)
	panel.add_child(box)
	box.add_child(_header("RUINS & MEMORY"))

	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	box.add_child(scroll)

	var list := VBoxContainer.new()
	list.add_theme_constant_override("separation", 6)
	scroll.add_child(list)

	# ruins
	list.add_child(_header("RUINS"))
	var ruins: Array = _data.get("ruins", [])
	list.add_child(_text("%d remain at report time" % ruins.size(), 12, TEXT))
	for r in ruins:
		list.add_child(_text("camp %d - integrity %.2f" % [int(r.get("camp_id", 0)), float(r.get("integrity", 0.0))], 12, TEXT))
	list.add_child(_text(String(_data.get("ruin_note", "")), 11, DIM))

	# fading lore
	var lore: Array = _data.get("forgotten_lore", [])
	var remembered: Array = _data.get("remembered_lore", [])
	list.add_child(_header("FADING LORE"))
	list.add_child(_text("%d remembered - %d lost" % [remembered.size(), lore.size()], 11, DIM))
	for e in lore:
		list.add_child(_text("[%s] camp %d - day %d" % [String(e.get("kind", "?")), int(e.get("camp_id", 0)), int(e.get("day", 0))], 11, AMBER))
		list.add_child(_text(String(e.get("text", "")), 12, TEXT))

	# forgotten recipes
	var recipes: Array = _data.get("forgotten_recipes", [])
	list.add_child(_header("FORGOTTEN RECIPES"))
	list.add_child(_text("%d events - %d recipes lost" % [int(_data.get("forgotten_recipe_events", 0)), recipes.size()], 11, DIM))
	for r in recipes:
		list.add_child(_text("%s  x%d" % [String(r.get("recipe", "?")), int(r.get("count", 0))], 12, TEXT))

	# whispers
	var whispers: Array = _data.get("whispers", [])
	list.add_child(_header("WHISPERS"))
	if whispers.is_empty():
		list.add_child(_text("none recorded in this run", 12, DIM))
	else:
		for w in whispers:
			list.add_child(_text(String(w), 12, TEXT))


func _select_camp(cid: int) -> void:
	_selected = cid
	_style_camp_buttons()
	_update_chain()


func _camp_label(cid: int, base: String) -> String:
	if int(cid) == _selected:
		return "» " + base
	return base


func _make_panel() -> PanelContainer:
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = PANEL_BG
	sb.border_color = BORDER
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(8)
	sb.content_margin_left = 12.0
	sb.content_margin_right = 12.0
	sb.content_margin_top = 10.0
	sb.content_margin_bottom = 10.0
	p.add_theme_stylebox_override("panel", sb)
	return p


func _header(text: String) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", 13)
	l.add_theme_color_override("font_color", AMBER)
	return l


func _text(text: String, size: int, color: Color) -> Label:
	var l := Label.new()
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	return l


func _num(n: int) -> String:
	var s := str(n)
	if s.length() <= 3:
		return s
	var out := s.substr(s.length() - 3, 3)
	var i := s.length() - 3
	while i > 0:
		var take := mini(3, i)
		out = s.substr(i - take, take) + "," + out
		i -= 3
	return out


func _on_camp_pressed(cid: int) -> void:
	_select_camp(cid)


func _style_camp_buttons() -> void:
	for cid in _camp_buttons:
		var b: Button = _camp_buttons[cid]
		var sel: bool = int(cid) == _selected
		var sb := StyleBoxFlat.new()
		if sel:
			sb.bg_color = Color("3a2c14")
			sb.border_color = AMBER
			sb.set_border_width_all(2)
		else:
			sb.bg_color = Color(0, 0, 0, 0)
			sb.set_border_width_all(0)
		sb.set_corner_radius_all(4)
		sb.content_margin_left = 8.0
		sb.content_margin_right = 8.0
		sb.content_margin_top = 4.0
		sb.content_margin_bottom = 4.0
		b.add_theme_stylebox_override("normal", sb)
		var base := String(b.text)
		if base.begins_with("» "):
			base = base.substr(2)
		b.text = _camp_label(cid, base)


func _update_chain() -> void:
	var camp: Dictionary = {}
	for c in _data.get("camps", []):
		if int(c.get("camp_id", -1)) == _selected:
			camp = c
			break
	if camp.is_empty():
		_chain_summary.text = "no such camp"
		_chain_detail.text = ""
		return

	var cid := int(camp.get("camp_id", 0))
	var changes: Array = camp.get("changes", [])
	var forms := []
	if not changes.is_empty():
		forms.append(String(changes[0].get("from", "?")))
	for ch in changes:
		forms.append(String(ch.get("to", "?")))

	var chain := ""
	for i in range(forms.size()):
		if i > 0:
			chain += " -> "
		chain += String(forms[i])

	var collapse_day := -1
	var collapse_cause := ""
	for t in _data.get("timeline", []):
		if String(t.get("kind", "")) == "collapse" and int(t.get("camp_id", -1)) == cid:
			collapse_day = int(t.get("day", -1))
			collapse_cause = String(t.get("cause", ""))

	var holder := String(camp.get("holder", "?"))
	var leg := float(camp.get("legitimacy", 0.0))
	var form := String(camp.get("form", "?"))
	var collapsed: bool = bool(camp.get("collapsed", false))

	if collapsed:
		_chain_summary.text = "%s -> FELL on day %d (%s): %s under %s, legitimacy %.1f after %d crisis-hours." % [chain, collapse_day, collapse_cause, form, holder, leg, int(camp.get("crisis_hours", 0))]
	else:
		_chain_summary.text = "%s -> survived the full run: %s under %s, legitimacy %.1f." % [chain, form, holder, leg]

	var detail := ""
	for i in range(changes.size()):
		var ch: Dictionary = changes[i]
		detail += "D%d h%d: %s -> %s (%s)" % [int(ch.get("day", 0)), int(ch.get("hour", 0)), String(ch.get("from", "?")), String(ch.get("to", "?")), String(ch.get("cause", "?"))]
		if i < changes.size() - 1:
			detail += "  |  "
	if collapsed and collapse_day >= 0:
		detail += "  |  D%d: COLLAPSED (%s)" % [collapse_day, collapse_cause]
	var reformed: String = ", reformed" if bool(camp.get("reformed", false)) else ""
	detail += "  |  final: %s, legitimacy %.1f, holder %s%s" % [form, leg, holder, reformed]
	_chain_detail.text = detail


func _fail(msg: String) -> void:
	push_error(msg)
	var l := Label.new()
	l.text = "EXHIBIT ERROR: " + msg
	l.add_theme_font_size_override("font_size", 16)
	l.add_theme_color_override("font_color", RED)
	l.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	add_child(l)