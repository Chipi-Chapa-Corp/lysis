extends Control
class_name Hud

const TITLE_SECONDS := 3.6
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
const BEACON_MARGIN := 52.0
const KING_GOLD := Color(1.0, 0.80, 0.24)
const FEAST_EMERALD := Color(0.45, 0.98, 0.62)
const CHEVRON: PackedVector2Array = [Vector2(30.0, 0.0), Vector2(19.0, -11.0), Vector2(22.0, 0.0), Vector2(19.0, 11.0)]
const DIAMOND: PackedVector2Array = [Vector2(8.0, 0.0), Vector2(0.0, -8.0), Vector2(-8.0, 0.0), Vector2(0.0, 8.0)]
const KEYS: Dictionary[int, String] = {
	CreatureVisual.Organ.NEEDLER: "Q",
	CreatureVisual.Organ.TOXIN: "E",
	CreatureVisual.Organ.SHOCK: "SHIFT",
	CreatureVisual.Organ.MANDIBLE: "RMB",
}

var camera_ref: Camera3D
var phase: int = 0
var winner_peer: int = 0
var workshop := Workshop.new()
var arsenal := Arsenal.new()

var _cell: CreatureVisual
var _alive: bool = true
var _energy: float = 1.0
var _dna: float = 0.0
var _dna_swell: float = 0.0
var _age: float = 0.0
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
var _jaws := Arsenal.Ability.new(CreatureVisual.Organ.MANDIBLE, KEYS[CreatureVisual.Organ.MANDIBLE], 0.0)
var _king_peer: int = 0
var _king_pos: Vector3
var _king_kills: int = 0
var _is_king: bool = false
var _feast_active: bool = false
var _feast_pos: Vector3
var _feast_left: float = 0.0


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
	for organ in KEYS:
		_pods[organ] = Pod.new()
		_pods[organ].hold(_icons, organ)
		_vigor[organ] = 0.0
		add_child(_pods[organ])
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
	arsenal.read(cell, body, _without_armor(organs), energy, _synergies, delta)
	if _owns_jaws(organs):
		_jaws.sync(clampf(body[Arsenal.Reading.PROBOSCIS], 0.0, 1.0), INF, minf(body[Arsenal.Reading.TONGUES], 1.0), delta)
		arsenal.abilities.append(_jaws)


func _without_armor(organs: PackedFloat32Array) -> PackedFloat32Array:
	var bare := PackedFloat32Array()
	for o in range(0, organs.size(), CreatureVisual.ORGAN_STRIDE):
		if int(organs[o]) != CreatureVisual.Organ.ARMOR:
			bare.append_array(organs.slice(o, o + CreatureVisual.ORGAN_STRIDE))
	return bare


func _owns_jaws(organs: PackedFloat32Array) -> bool:
	return range(0, organs.size(), CreatureVisual.ORGAN_STRIDE).any(func(o: int) -> bool: return int(organs[o]) == CreatureVisual.Organ.MANDIBLE)


func sync_genome(genome: PackedFloat32Array, prices: PackedFloat32Array) -> void:
	_synergies = int(genome[0])
	if int(genome[1]) != _offer:
		_offer = int(genome[1])
		if _offer >= 0:
			_bud.hold(_icons, _offer)
	_offer_left = genome[2]
	_genome.assign(Array(genome.slice(4)))
	workshop.sync_genome(_synergies, int(genome[3]), prices, _genome)


func sync_drama(drama: PackedFloat32Array, local_peer: int) -> void:
	if drama.size() < 8:
		return
	_king_peer = int(drama[0])
	_king_pos = Vector3(drama[1], 0.0, drama[2])
	_king_kills = int(drama[3])
	_is_king = _king_peer != 0 and _king_peer == local_peer
	_feast_active = drama[4] > 0.5
	_feast_pos = Vector3(drama[5], 0.0, drama[6])
	_feast_left = drama[7]


func announce(title: String) -> void:
	_titles.append(title)


func _process(delta: float) -> void:
	_age += delta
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
	var badges: Array[Arsenal.Ability] = []
	for organ in KEYS:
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
	_draw_dna()
	if _bud.visible:
		_draw_offer()
	if afloat > 0.01:
		_draw_title(afloat)
		if _alive:
			_draw_keys(afloat)
			if camera_ref != null:
				_draw_beacons(afloat)
	if winner_peer > 0:
		_proclaim("You crawled ashore" if winner_peer == multiplayer.get_unique_id() else "Another one crawled ashore")
	elif not _alive:
		_proclaim("Lysed")


func _proclaim(verdict: String) -> void:
	Optics.write(self, Vector2(size.x * 0.5, size.y * 0.30), verdict, 64, Optics.LIGHT, Optics.Align.CENTER, Optics.WIDE)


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
		Optics.write(self, _pod_center(i, badges.size()) + Vector2(0.0, POD + 15.0), KEYS[ability.organ], 13, Color(Optics.LIGHT, lerpf(0.28, 0.85, _vigor[ability.organ]) * opacity), Optics.Align.CENTER)


func _draw_beacons(opacity: float) -> void:
	if _king_peer != 0 and not _is_king and _is_offscreen(_king_pos):
		var gold := Color(KING_GOLD, opacity)
		_point_toward(_king_pos, 3.0, gold)
		_draw_facet(DIAMOND, gold)
	if _feast_active and _is_offscreen(_feast_pos):
		var emerald := Color(FEAST_EMERALD, opacity)
		_point_toward(_feast_pos, 1.8, emerald)
		draw_circle(Vector2.ZERO, 6.0, emerald, false, 2.0, true)
		draw_circle(Vector2.ZERO, 12.0, Color(emerald, 0.6 * opacity), false, 1.5, true)
	draw_set_transform(Vector2.ZERO)


func _is_offscreen(target: Vector3) -> bool:
	return camera_ref.is_position_behind(target) or not Rect2(Vector2.ZERO, size).grow(-BEACON_MARGIN).has_point(camera_ref.unproject_position(target))


func _point_toward(target: Vector3, tempo: float, color: Color) -> void:
	var seen := camera_ref.to_local(target)
	var heading := Vector2(seen.x, -seen.y)
	var reach := Vector2(size.x * 0.5 - BEACON_MARGIN, size.y * 0.5 - (170.0 if heading.y > 0.0 else BEACON_MARGIN))
	var overshoot := (heading / reach).abs()
	var pulse := 0.5 + 0.5 * sin(_age * tempo)
	draw_set_transform(size * 0.5 + heading / maxf(overshoot.x, overshoot.y), heading.angle(), Vector2.ONE * (1.0 + 0.08 * pulse))
	Optics.glow(self, Vector2.ZERO, 40.0, Color(color, color.a * (0.22 + 0.18 * pulse)))
	_draw_facet(CHEVRON, color)


func _draw_facet(outline: PackedVector2Array, color: Color) -> void:
	draw_colored_polygon(outline, color)
	draw_polyline(outline + outline.slice(0, 1), color, 1.0, true)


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
