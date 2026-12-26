extends Control
class_name Hud

const TITLE_SECONDS := 3.6
const GUIDE_SECONDS := 2.6
const OFFER_SECONDS := 26.0
const FULL_GENOME := 3
const MARGIN := 64.0
const VITALS_LIFT := 40.0
const DNA_ASIDE := 215.0
const HELIX := 30.0
const POD := 25.0
const POD_STEP := 66.0
const POD_LIFT := 80.0
const POD_EASE := 10.0
const BUD := 40.0
const LIFT_REACH := 170.0
const BOUT_WINS := 4
const PIP := 5.0
const PIP_STEP := 21.0
const PIP_ASIDE := 24.0
const PIP_TOP := 44.0
const DUEL_KEYS: Dictionary[int, String] = {
	CreatureVisual.Organ.NEEDLER: "Q",
	CreatureVisual.Organ.TOXIN: "E",
	CreatureVisual.Organ.SHOCK: "SHIFT",
}

var camera_ref: Camera3D
var phase: int = 0
var winner_peer: int = 0
var upwelling: Vector3 = Vector3.ZERO
var workshop := Workshop.new()
var arsenal := Arsenal.new()

var _cell: CreatureVisual
var _alive: bool = true
var _energy: float = 1.0
var _dna: float = 0.0
var _dna_swell: float = 0.0
var _age: float = 0.0
var _guide: float = 0.0
var _synergies: int = 0
var _offer: int = -1
var _offer_left: float = 0.0
var _genome: Array[int] = []
var _titles: Array[String] = []
var _title_age: float = 0.0
var _lens := ShaderMaterial.new()
var _icons := OrganIcons.new()
var _breath := Filament.new()
var _pods: Dictionary[int, Pod] = {}
var _vigor: Dictionary[int, float] = {}
var _bud := Pod.new()
var _dueling: bool = false
var _bout_scores: Array[int] = [0, 0]
var _bout_winner: int = 0
var _duel_organs: Array[int] = []


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_lens.shader = preload("res://shaders/lens.gdshader")
	var lens := ColorRect.new()
	lens.material = _lens
	lens.show_behind_parent = true
	lens.mouse_filter = Control.MOUSE_FILTER_IGNORE
	lens.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(lens)
	add_child(_icons)
	add_child(_breath)
	for binding: Array in Arsenal.KEYS:
		_pods[binding[0]] = Pod.new()
		_pods[binding[0]].hold(_icons, binding[0])
		_vigor[binding[0]] = 0.0
		add_child(_pods[binding[0]])
	add_child(_bud)
	workshop.camera_ref = camera_ref
	workshop.icons = _icons
	add_child(workshop)
	workshop.visibility_changed.connect(func() -> void: _icons.animate(workshop.visible))
	Optics.aim_with_droplet()


func sync_local(cell: CreatureVisual, body: PackedFloat32Array, organs: PackedFloat32Array, alive: bool, health: float, energy: float, energy_limit: float, dna: float, hurt: float, open: bool, delta: float) -> void:
	_cell = cell
	_alive = alive
	_dna_swell = 1.0 if dna > _dna + 0.5 else _dna_swell
	_energy = energy / energy_limit
	_dna = dna
	_lens.set_shader_parameter("hurt", hurt)
	_lens.set_shader_parameter("frail", smoothstep(0.35, 0.05, health))
	_lens.set_shader_parameter("stopped", workshop.shown)
	_lens.set_shader_parameter("lurking", cell.lurking)
	workshop.sync_local(cell, organs, dna, open and alive)
	arsenal.read(cell, body, organs, energy, _synergies, delta)


func sync_genome(genome: PackedFloat32Array, prices: PackedFloat32Array) -> void:
	_synergies = int(genome[0])
	if int(genome[1]) != _offer:
		_offer = int(genome[1])
		if _offer >= 0:
			_bud.hold(_icons, _offer)
	_offer_left = genome[2]
	_genome.assign(Array(genome.slice(4)))
	workshop.sync_genome(_synergies, int(genome[3]), prices, _genome)


func sync_bout(state: PackedInt32Array, organs: PackedFloat32Array, dueling: bool) -> void:
	_dueling = dueling
	_duel_organs.clear()
	if state.size() < 7:
		return
	_bout_scores = [state[0], state[1]]
	_bout_winner = state[6]
	if state[2] == 0:
		var owned := range(0, organs.size(), CreatureVisual.ORGAN_STRIDE).map(func(o: int) -> int: return int(organs[o]))
		_duel_organs.assign(DUEL_KEYS.keys().filter(func(organ: int) -> bool: return organ in owned))


func announce(title: String) -> void:
	_titles.append(title)


func seek_upwelling() -> void:
	if not _cell.in_upwelling:
		_guide = GUIDE_SECONDS


func _process(delta: float) -> void:
	_age += delta
	_guide = maxf(0.0, _guide - delta)
	_dna_swell = maxf(0.0, _dna_swell - delta * 3.0)
	arsenal.forget_unseen()
	if not _titles.is_empty() and not workshop.open:
		_title_age += delta
		if _title_age > TITLE_SECONDS:
			_title_age = 0.0
			_titles.pop_front()
	if _cell != null:
		var afloat := 1.0 - workshop.shown
		_breath.flow(_hearth(), _energy, afloat, delta)
		_place_pods(afloat if _alive else 0.0, delta)
		_place_bud()
	queue_redraw()


func _hearth() -> Vector2:
	return Vector2(size.x * 0.5, size.y - VITALS_LIFT)


func _place_pods(opacity: float, delta: float) -> void:
	for pod: Pod in _pods.values():
		pod.visible = false
	var badges := _badges()
	for i in badges.size():
		var ability := badges[i]
		var pod := _pods[ability.organ]
		var spent := clampf(ability.ready, 0.0, 1.0)
		var vigor := lerpf(_vigor[ability.organ], 1.0 if spent >= 1.0 else 0.30 * spent, 1.0 - exp(-delta * POD_EASE))
		_vigor[ability.organ] = vigor
		var warmth := maxf(ability.active, ability.flash * 0.7)
		pod.visible = opacity > 0.01
		pod.float_at(_pod_center(i, badges.size()), POD * (1.0 + 0.10 * ability.flash + 0.06 * ability.active), opacity * lerpf(0.62, 0.92, vigor))
		pod.breathe(Optics.ENERGY.lerp(Optics.EMBER, ability.active), spent if spent < 1.0 else 0.0, vigor, warmth)


func _badges() -> Array[Arsenal.Ability]:
	if not _dueling:
		return arsenal.abilities
	var badges: Array[Arsenal.Ability] = []
	for organ in _duel_organs:
		badges.append_array(arsenal.abilities.filter(func(ability: Arsenal.Ability) -> bool: return ability.organ == organ))
	return badges


func _pod_center(slot: int, count: int) -> Vector2:
	var aside := (slot - (count - 1) * 0.5) * POD_STEP
	return _hearth() + Vector2(aside, -POD_LIFT + 3.0 * sin(_age * 0.9 + slot * 1.7) - aside * aside * 0.00022)


func _bud_center() -> Vector2:
	return Vector2(size.x - MARGIN - BUD, MARGIN + BUD + 4.0 * sin(_age * 0.8))


func _place_bud() -> void:
	_bud.visible = _offer >= 0 and _alive
	var pulse := 0.5 + 0.5 * sin(_age * 2.4)
	_bud.float_at(_bud_center(), BUD * (1.0 + 0.03 * pulse), 1.0)
	_bud.breathe(Optics.GENE, _offer_left / OFFER_SECONDS, 1.0, 0.45 + 0.35 * pulse)


func _draw() -> void:
	if _cell == null:
		return
	var afloat := 1.0 - workshop.shown
	if _dueling:
		_draw_pips()
	else:
		_draw_dna()
	if _bud.visible:
		_draw_offer()
	if afloat > 0.01:
		_draw_title(afloat)
		if _alive:
			_draw_keys(afloat)
			if not _dueling:
				_draw_guide(afloat)
	if _dueling and _bout_winner != 0:
		_draw_verdict()
	elif winner_peer > 0:
		_proclaim("You crawled ashore" if winner_peer == multiplayer.get_unique_id() else "Another one crawled ashore")
	elif not _alive:
		_proclaim("Lysed")


func _proclaim(verdict: String) -> void:
	Optics.write(self, Vector2(size.x * 0.5, size.y * 0.30), verdict, 64, Optics.LIGHT, Optics.Align.CENTER, Optics.WIDE)


func _draw_verdict() -> void:
	var at := Vector2(size.x * 0.5, size.y * 0.30)
	Optics.write(self, at, "VICTORY" if _bout_scores[0] == BOUT_WINS else "DEFEAT", 44, Color(Optics.LIGHT, 0.9), Optics.Align.CENTER, Optics.WIDE)
	Optics.write(self, at + Vector2(0.0, 38.0), "R", 20, Color(Optics.LIGHT, 0.5), Optics.Align.CENTER)


func _draw_pips() -> void:
	for side in 2:
		var tint: Color = CreatureVisual.COATS[side]["plasma"]
		for i in BOUT_WINS:
			var at := Vector2(size.x * 0.5 + (side * 2 - 1) * (PIP_ASIDE + i * PIP_STEP), PIP_TOP + 1.2 * sin(_age * 1.1 + i * 1.3 + side))
			if i < _bout_scores[side]:
				Optics.spark(self, at, PIP * 2.8, tint)
			else:
				draw_arc(at, PIP, 0.0, TAU, 24, Color(Optics.LIGHT, 0.28), 1.2, true)


func _draw_dna() -> void:
	var at := _hearth() + Vector2(lerpf(-DNA_ASIDE, HELIX, workshop.shown), 0.0)
	var points := 26 + int(6.0 * _dna_swell)
	Optics.glow(self, at, 46.0 + 18.0 * _dna_swell, Color(Optics.GENE, 0.10 + 0.30 * _dna_swell))
	var width := Optics.write(self, at + Vector2(0.0, points * 0.36), str(int(_dna)), points, Optics.LIGHT.lerp(Optics.GENE, 0.25 + 0.75 * _dna_swell), Optics.Align.RIGHT)
	var helix := at - Vector2(width + 8.0 + HELIX * 0.5, 0.0)
	draw_texture_rect(OrganIcons.glyph(OrganIcons.Glyph.HELIX), Rect2(helix - Vector2.ONE * HELIX * 0.5, Vector2.ONE * HELIX), false, Optics.GENE)


func _draw_keys(opacity: float) -> void:
	var badges := _badges()
	for i in badges.size():
		var ability := badges[i]
		var key := DUEL_KEYS[ability.organ] if _dueling else ability.key
		Optics.write(self, _pod_center(i, badges.size()) + Vector2(0.0, POD + 15.0), key, 13, Color(Optics.LIGHT, lerpf(0.28, 0.85, _vigor[ability.organ]) * opacity), Optics.Align.CENTER)


func _draw_offer() -> void:
	var right := _bud_center() - Vector2(BUD + 26.0, 0.0)
	var width := Optics.write(self, right + Vector2(0.0, 9.0), Lexicon.MUTATIONS[_offer][0], 26, Optics.LIGHT, Optics.Align.RIGHT)
	Optics.write(self, right + Vector2(-width - 14.0, 9.0), "G", 26, Optics.GENE, Optics.Align.RIGHT)
	if workshop.shown > 0.01:
		var line: String = Lexicon.MUTATIONS[_offer][1]
		if _genome.size() == FULL_GENOME:
			line = "%s Replaces %s." % [line, Lexicon.MUTATIONS[_genome[0]][0]]
		Optics.write(self, right + Vector2(0.0, 36.0), line, 17, Color(Optics.LIGHT, 0.75 * workshop.shown), Optics.Align.RIGHT)


func _draw_title(opacity: float) -> void:
	if _titles.is_empty():
		return
	var seen := smoothstep(0.0, 0.8, _title_age) * smoothstep(TITLE_SECONDS, TITLE_SECONDS - 1.0, _title_age) * opacity
	Optics.write(self, Vector2(size.x * 0.5, 96.0), _titles[0], 34, Color(Optics.LIGHT, 0.85 * seen), Optics.Align.CENTER, Optics.WIDE)


func _draw_guide(opacity: float) -> void:
	var here := camera_ref.unproject_position(_cell.position)
	if _cell.in_upwelling:
		if _cell.can_rise:
			_draw_lift(here, -1.0, "Q", opacity)
		if _cell.can_sink:
			_draw_lift(here, 1.0, "E", opacity)
	elif _guide > 0.0:
		var out := Vector2(upwelling.x - _cell.position.x, upwelling.z - _cell.position.z).normalized()
		Optics.stream(self, here + out * 110.0, here + out * 190.0 + out.orthogonal() * 18.0, here + out * 270.0, _age * 2.0, Color(Optics.ENERGY, smoothstep(0.0, 0.5, _guide) * opacity))


func _draw_lift(here: Vector2, way: float, key: String, opacity: float) -> void:
	var foot := here + Vector2(0.0, way * (LIFT_REACH - 60.0))
	var peak := here + Vector2(0.0, way * (LIFT_REACH + 40.0))
	Optics.stream(self, foot, (foot + peak) * 0.5 + Vector2(14.0, 0.0), peak, _age * 1.6, Color(Optics.ENERGY, 0.8 * opacity))
	Optics.write(self, peak + Vector2(0.0, way * 18.0 + 8.0), key, 22, Color(Optics.LIGHT, 0.8 * opacity), Optics.Align.CENTER)
