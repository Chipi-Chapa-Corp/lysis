extends Control
class_name Workshop

signal organ_purchase_requested(organ_kind: int, angle_offset: float)
signal organ_move_requested(slot_idx: int, new_angle: float)
signal organ_remove_requested(slot_idx: int)
signal shape_requested(stretch: float)
signal bout_graft_requested(offer_idx: int, angle_offset: float)

const TURRET := [
	CreatureVisual.Organ.SPIKE, CreatureVisual.Organ.MANDIBLE, CreatureVisual.Organ.LIMB, CreatureVisual.Organ.SUCKER,
	CreatureVisual.Organ.NEEDLER, CreatureVisual.Organ.SHOCK, CreatureVisual.Organ.TOXIN, CreatureVisual.Organ.VACUOLE,
	CreatureVisual.Organ.REFLEXOR, CreatureVisual.Organ.ARMOR, CreatureVisual.Organ.PLASTID, CreatureVisual.Organ.OCELLUS,
	CreatureVisual.Organ.FLAGELLUM, CreatureVisual.Organ.JET,
]
const STRIDE := CreatureVisual.ORGAN_STRIDE
const TURRET_CENTER := Vector2(0.5, 0.468)
const TURRET_REACH := Vector2(600.0, 392.0)
const POD := 47.0
const HELD_POD := 34.0
const PILL_POD := 21.0
const PILL_STEP := 62.0
const PILL_LIMIT := 5
const BUD := 24.0
const BUD_STEP := 62.0
const MARGIN := 64.0
const CARD_WIDTH := 540.0
const CARD_TEXT := 19
const CARD_LINE := 23.0
const MIRROR_DEADZONE := 0.22
const WHEEL_STRETCH := 1.035
const GRAB_BAND := Vector2(0.62, 1.25)
const SLOT_REACH := 76.0
const DRAFT_POD := 62.0
const DRAFT_REACH := Vector2(520.0, 310.0)
const DRAFT_STEP := 0.80
const DRAFT_CAPTION := 0.80
const ROOTED := [CreatureVisual.Organ.LIMB, CreatureVisual.Organ.FLAGELLUM]
const CARRY_ARC := 0.26
const STALK_LENGTH := 1.0
const STALK_GIRTH := 40.0
const COPIES := ["first", "second", "third", "fourth", "fifth", "sixth"]

var camera_ref: Camera3D
var icons: OrganIcons
var quote: Callable
var bare_prices: PackedFloat32Array
var symmetry_enabled: bool = true
var held_kind: int = -1
var open: bool = false
var shown: float = 0.0

var _cell: CreatureVisual
var _organs := PackedFloat32Array()
var _dna: float = 0.0
var _prices := PackedFloat32Array()
var _sale: int = -1
var _synergies: int = 0
var _genome: Array[int] = []
var _dragged: int = -1
var _dragged_twin: int = -1
var _shaping: bool = false
var _grab: Vector2 = Vector2.ZERO
var _grab_stretch: float = 1.0
var _hovered_part: int = -1
var _hovered_slot: int = -1
var _mouse: Vector2 = Vector2.ZERO
var _age: float = 0.0
var _pods: Dictionary[int, Pod] = {}
var _warmth: Dictionary[int, float] = {}
var _held := Pod.new()
var _held_shape: int = -1
var _pills: Array[Pod] = []
var _buds: Array[Pod] = []
var _draft_mode: bool = false
var _draft_look: bool = false
var _draft_offer: Array[int] = []


func _ready() -> void:
	visible = false
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	for kind: int in TURRET:
		_pods[kind] = Pod.new()
		_pods[kind].hold(icons, kind)
		_warmth[kind] = 0.0
		add_child(_pods[kind])
	for i in PILL_LIMIT * 2:
		_pills.append(Pod.new())
		add_child(_pills[i])
	add_child(_held)


func sync_local(cell: CreatureVisual, organs: PackedFloat32Array, dna: float, active: bool) -> void:
	_cell = cell
	_organs = organs
	_dna = dna
	open = active
	cell.sprouts = _sprouts()


func sync_bout_draft(cell: CreatureVisual, organs: PackedFloat32Array, offer_kinds: PackedInt32Array, active: bool) -> void:
	_draft_mode = active
	if active:
		_draft_offer.assign(Array(offer_kinds))
	sync_local(cell, organs, 0.0, active)


func sync_genome(synergies: int, sale: int, prices: PackedFloat32Array, genome: Array[int]) -> void:
	_synergies = synergies
	_sale = sale
	_prices = prices
	if genome != _genome:
		_genome = genome.duplicate()
		for bud in _buds:
			bud.queue_free()
		_buds.clear()
		for mutation in genome:
			var bud := Pod.new()
			bud.hold(icons, mutation)
			_buds.append(bud)
			add_child(bud)


func _process(delta: float) -> void:
	_age += delta
	shown = lerpf(shown, 1.0 if open else 0.0, 1.0 - exp(-delta * 9.0))
	mouse_filter = Control.MOUSE_FILTER_STOP if open else Control.MOUSE_FILTER_IGNORE
	if open:
		_draft_look = _draft_mode
	else:
		held_kind = -1
		_dragged = -1
		_shaping = false
		_hovered_part = -1
	_hovered_slot = _slot_at(_mouse) if open and not _draft_mode and _dragged < 0 and _hovered_part < 0 and held_kind < 0 else -1
	visible = shown > 0.01
	if visible:
		_place_pods(delta)
		queue_redraw()


func _focus_slot() -> int:
	return _dragged if _dragged >= 0 else _hovered_slot


func _focus() -> int:
	if held_kind >= 0:
		return held_kind
	if _hovered_part >= 0:
		return _hovered_part
	return int(_organs[_focus_slot() * STRIDE]) if _focus_slot() >= 0 else -1


func _shelf() -> Array:
	return _draft_offer if _draft_look else TURRET


func _pod_radius(kind: int) -> float:
	return (DRAFT_POD if _draft_look else POD) * (1.0 + 0.16 * _warmth[kind])


func _place_pods(delta: float) -> void:
	var focus := _focus()
	var partners := _partners(focus)
	for kind: int in TURRET:
		_pods[kind].visible = kind in _shelf()
	for kind: int in _shelf():
		var goal := 1.0 if kind == focus else (0.45 if kind in partners else 0.0)
		_warmth[kind] = lerpf(_warmth[kind], goal, 1.0 - exp(-delta * 12.0))
		var affordable := _draft_look or _dna >= _prices[kind]
		var discounted := kind == _sale and not _draft_look
		var tint := Optics.GENE if discounted else Optics.ENERGY.lerp(Optics.EMBER, _warmth[kind])
		_pods[kind].float_at(part_center(kind), _pod_radius(kind), shown * (1.0 if affordable else 0.72))
		_pods[kind].breathe(tint, 0.0, 1.0 if affordable else 0.34, maxf(_warmth[kind], 0.4 if discounted else 0.0))

	_held.visible = held_kind >= 0 and _hovered_part < 0
	if _held.visible:
		if _held_shape != held_kind:
			_held_shape = held_kind
			_held.hold(icons, held_kind)
		_held.float_at(_mouse, HELD_POD, shown)
		_held.breathe(Optics.EMBER, 0.0, 1.0, 0.6)

	var relevant := _synergies_of(focus)
	for i in PILL_LIMIT:
		for k in 2:
			var pill := _pills[i * 2 + k]
			pill.visible = i < relevant.size()
			if pill.visible:
				var wired := Lexicon.wired(_synergies, relevant[i])
				pill.hold(icons, Lexicon.pair(relevant[i])[k])
				pill.float_at(_pill_center(i) + Vector2(k * PILL_POD * 1.7, 0.0), PILL_POD, shown * (1.0 if wired else 0.75))
				pill.breathe(Optics.GENE if wired else Optics.ENERGY, 0.0, 1.0 if wired else 0.55, 0.7 if wired else 0.0)

	for i in _buds.size():
		_buds[i].visible = not _draft_look
		_buds[i].float_at(_bud_center(i), BUD, shown)
		_buds[i].breathe(Optics.GENE, 0.0, 1.0, 0.7 if i == _bud_at(_mouse) else 0.2)


func _sprouts() -> Array[Vector2]:
	var sprouts: Array[Vector2] = []
	if open and held_kind >= 0 and _part_at(_mouse) < 0 and _free_stalk_at(_mouse) < 0:
		for mount in _grafts():
			sprouts.append(Vector2(held_kind, mount))
	return sprouts


func _grafts() -> Array[float]:
	var stalk := _free_stalk_at(_mouse)
	if stalk >= 0:
		return [_organs[stalk * STRIDE + 2]]
	var mount := _mount_under(_mouse)
	if not _draft_mode and symmetry_enabled and absf(sin(mount)) > MIRROR_DEADZONE:
		return [mount, -mount]
	return [mount]


func _free_stalk_at(at: Vector2) -> int:
	if not _draft_mode or held_kind in ROOTED:
		return -1
	return range(_organs.size() / STRIDE).reduce(func(best: int, slot: int) -> int: return slot if _is_free_stalk(slot) and _is_on_stalk(slot, at) else best, -1)


func _is_free_stalk(slot: int) -> bool:
	return int(_organs[slot * STRIDE]) == CreatureVisual.Organ.LIMB and not range(0, _organs.size(), STRIDE).any(func(o: int) -> bool:
		return _organs[o + 6] > 0.5 and absf(angle_difference(_organs[o + 2], _organs[slot * STRIDE + 2])) < CARRY_ARC)


func _is_on_stalk(slot: int, at: Vector2) -> bool:
	var nearest := Geometry2D.get_closest_point_to_segment(at, _slot_position(slot), _stalk_tip(slot))
	return nearest.distance_to(at) < STALK_GIRTH or absf(angle_difference(_mount_under(at), _organs[slot * STRIDE + 2])) < CARRY_ARC


func _stalk_tip(slot: int) -> Vector2:
	return camera_ref.unproject_position(_cell.perimeter_world(_organs[slot * STRIDE + 2], STALK_LENGTH / _cell.size))


func part_center(kind: int) -> Vector2:
	var place := _shelf().find(kind)
	var turn := (place - 1) * DRAFT_STEP - PI * 0.5 if _draft_look else TAU * place / TURRET.size() - PI * 0.5
	var drift := Vector2(sin(_age * 0.55 + place * 2.1), cos(_age * 0.70 + place * 1.3)) * 4.0
	return size * TURRET_CENTER + Vector2.from_angle(turn) * (DRAFT_REACH if _draft_look else TURRET_REACH) * (1.0 + 0.35 * (1.0 - shown)) + drift


func _pill_center(row: int) -> Vector2:
	return Vector2(MARGIN + PILL_POD, size.y - MARGIN - row * PILL_STEP)


func _bud_center(place: int) -> Vector2:
	return Vector2(size.x - MARGIN - BUD - place * BUD_STEP, size.y - MARGIN + 3.0 * sin(_age * 0.9 + place * 2.0))


func _bud_at(at: Vector2) -> int:
	return range(_buds.size()).reduce(func(best: int, i: int) -> int: return i if _bud_center(i).distance_to(at) < BUD * 1.3 else best, -1)


func _part_at(at: Vector2) -> int:
	var reach := (DRAFT_POD if _draft_look else POD) * 1.15
	return _shelf().reduce(func(best: int, kind: int) -> int: return kind if part_center(kind).distance_to(at) < reach else best, -1)


func _world_under(at: Vector2) -> Vector3:
	var origin := camera_ref.project_ray_origin(at)
	var ray := camera_ref.project_ray_normal(at)
	return origin + ray * ((_cell.position.y - origin.y) / ray.y)


func _mount_under(at: Vector2) -> float:
	return _cell.world_to_mount(_world_under(at))


func _flesh_under(at: Vector2) -> Vector2:
	var q := _cell.global_transform.affine_inverse() * _world_under(at)
	return Vector2(q.x, q.z)


func _on_membrane(at: Vector2) -> bool:
	var q := _flesh_under(at)
	var reach := (q / Vector2(CreatureVisual.HALF_LENGTH * _cell.stretch, CreatureVisual.HALF_WIDTH / _cell.stretch)).length()
	return reach > GRAB_BAND.x and reach < GRAB_BAND.y


func _knead(at: Vector2) -> void:
	var q := _flesh_under(at).abs()
	var lengthwise := _grab.x / CreatureVisual.HALF_LENGTH > _grab.y / CreatureVisual.HALF_WIDTH
	shape_requested.emit(_grab_stretch * (q.x / _grab.x if lengthwise else _grab.y / maxf(q.y, 0.05)))


func _slot_position(slot: int) -> Vector2:
	return camera_ref.unproject_position(_cell.perimeter_world(_organs[slot * STRIDE + 2], 0.16))


func _slot_at(at: Vector2) -> int:
	var best := -1
	var reach := SLOT_REACH
	for slot in _organs.size() / STRIDE:
		var distance := _slot_position(slot).distance_to(at)
		if distance < reach:
			reach = distance
			best = slot
	return best


func _copies(kind: int) -> int:
	return range(0, _organs.size(), STRIDE).filter(func(o: int) -> bool: return int(_organs[o]) == kind).size()


func _point_at(at: Vector2) -> void:
	_mouse = at
	_hovered_part = _part_at(at)


func _unhandled_key_input(event: InputEvent) -> void:
	if not _draft_mode or not event.pressed or event.echo:
		return
	var pick: int = event.keycode - KEY_1
	if pick in range(_draft_offer.size()):
		_point_at(get_local_mouse_position())
		held_kind = _draft_offer[pick]
		get_viewport().set_input_as_handled()


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_point_at(event.position)
		if _shaping:
			_knead(_mouse)
		elif _dragged >= 0:
			var mount := _mount_under(_mouse)
			organ_move_requested.emit(_dragged, mount)
			if _dragged_twin >= 0:
				organ_move_requested.emit(_dragged_twin, -mount)
	elif event is InputEventMouseButton:
		_mouse = event.position
		if event.button_index == MOUSE_BUTTON_LEFT:
			_press() if event.pressed else _release()
		elif event.pressed and not _draft_mode and event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
			shape_requested.emit(_cell.stretch * (WHEEL_STRETCH if event.button_index == MOUSE_BUTTON_WHEEL_UP else 1.0 / WHEEL_STRETCH))
		elif event.button_index == MOUSE_BUTTON_RIGHT and event.pressed:
			if held_kind >= 0:
				held_kind = -1
			elif not _draft_mode and _slot_at(_mouse) >= 0:
				_remove(_slot_at(_mouse))


func _press() -> void:
	var part := _part_at(_mouse)
	if part >= 0:
		held_kind = -1 if held_kind == part else part
	elif held_kind < 0 and not _draft_mode:
		_dragged = _slot_at(_mouse)
		_dragged_twin = _twin_of(_dragged) if _dragged >= 0 else -1
		if _dragged < 0 and _on_membrane(_mouse):
			_shaping = true
			_grab = _flesh_under(_mouse).abs().maxf(0.05)
			_grab_stretch = _cell.stretch


func _remove(slot: int) -> void:
	var twin := _twin_of(slot)
	_dragged = -1
	organ_remove_requested.emit(maxi(slot, twin))
	if twin >= 0:
		organ_remove_requested.emit(mini(slot, twin))


func _twin_of(slot: int) -> int:
	if not symmetry_enabled:
		return -1
	for other in _organs.size() / STRIDE:
		if other != slot and _organs[other * STRIDE] == _organs[slot * STRIDE] and absf(wrapf(_organs[other * STRIDE + 2] + _organs[slot * STRIDE + 2], -PI, PI)) < 0.05:
			return other
	return -1


func _release() -> void:
	if held_kind >= 0 and _part_at(_mouse) < 0:
		for mount in _grafts():
			if _draft_mode:
				bout_graft_requested.emit(_draft_offer.find(held_kind), mount)
			else:
				organ_purchase_requested.emit(held_kind, mount)
		held_kind = -1
	_dragged = -1
	_shaping = false


func _draw() -> void:
	var focus := _focus()
	if _draft_look:
		_draw_draft(focus)
		return
	_draw_prices(focus)
	_draw_threads(focus)
	if _focus_slot() >= 0:
		var at := _slot_position(_focus_slot())
		Optics.glow(self, at, 92.0 + 6.0 * sin(_age * 3.0), Color(Optics.EMBER, 0.42 * shown))
	if focus >= 0:
		_draw_specimen_card(focus)
		_draw_synergies(focus)
	elif _bud_at(_mouse) >= 0:
		_draw_card(Lexicon.MUTATIONS[_genome[_bud_at(_mouse)]])
	if _held.visible:
		_draw_graft()


func _draw_draft(focus: int) -> void:
	for i in _draft_offer.size():
		var kind := _draft_offer[i]
		Optics.write(self, part_center(kind) + Vector2(0.0, _pod_radius(kind) + 24.0), str(i + 1), 17, Color(Optics.LIGHT, lerpf(0.45, 0.95, _warmth[kind]) * shown), Optics.Align.CENTER)
	if focus >= 0:
		var caption := Vector2(size.x * 0.5, size.y * DRAFT_CAPTION)
		Optics.write(self, caption, Lexicon.ORGANS[focus][0], 40, Color(Optics.LIGHT, shown), Optics.Align.CENTER, Optics.WIDE)
		Optics.write(self, caption + Vector2(0.0, 34.0), Lexicon.ORGANS[focus][1], CARD_TEXT, Color(Optics.LIGHT, 0.78 * shown), Optics.Align.CENTER)
	if _held.visible:
		var stalk := _free_stalk_at(_mouse)
		if stalk >= 0:
			Optics.glow(self, _stalk_tip(stalk), 92.0 + 6.0 * sin(_age * 3.0), Color(Optics.EMBER, 0.42 * shown))
			_draw_feeding(_stalk_tip(stalk))
		else:
			_draw_feeding(_socket(_mount_under(_mouse)))


func _socket(mount: float) -> Vector2:
	return camera_ref.unproject_position(_cell.perimeter_world(mount))


func _draw_feeding(socket: Vector2) -> void:
	Optics.stream(self, _mouse.move_toward(socket, HELD_POD), (_mouse + socket) * 0.5, socket, _age * 1.6, Color(Optics.EMBER, 0.8 * shown))


func _draw_prices(focus: int) -> void:
	for kind: int in TURRET:
		var center := part_center(kind)
		var radius := _pod_radius(kind)
		var strength := (0.92 if _dna >= _prices[kind] else 0.40) * shown
		Optics.write(self, center + Vector2(0.0, radius + 24.0), str(int(_prices[kind])), 19 if kind != focus else 23, Color(_price_tint(kind), strength), Optics.Align.CENTER)
		var copies := _copies(kind)
		for k in copies:
			var at := center + Vector2.from_angle(-PI * 0.5 + (k - (copies - 1) * 0.5) * 0.26) * (radius + 9.0)
			Optics.spark(self, at, 6.0, Color(Optics.EMBER, 0.9 * shown))


func _price_tint(kind: int) -> Color:
	if _prices[kind] < bare_prices[kind]:
		return Optics.GENE
	return Optics.PLASMA.lerp(Optics.LIGHT, 0.35) if _prices[kind] > bare_prices[kind] else Optics.LIGHT


func _partners(focus: int) -> Array:
	return _synergies_of(focus).map(func(synergy: int) -> int:
		var recipe := Lexicon.pair(synergy)
		return recipe[1] if recipe[0] == focus else recipe[0])


func _synergies_of(focus: int) -> Array:
	return range(Lexicon.SYNERGIES.size()).filter(func(synergy: int) -> bool: return not _draft_look and focus in Lexicon.pair(synergy))


func _draw_threads(focus: int) -> void:
	for partner: int in _partners(focus):
		if partner == focus:
			continue
		var from := part_center(focus)
		var to := part_center(partner)
		var bend := (from + to) * 0.5
		bend += (size * TURRET_CENTER - bend) * 0.30
		Optics.stream(self, from.move_toward(bend, POD), bend, to.move_toward(bend, POD), _age, Color(Optics.EMBER, 0.55 * shown))


func _draw_card(entry: Array, key: String = "") -> float:
	var at := Vector2(MARGIN, 108.0)
	var width := Optics.write(self, at, entry[0], 40, Color(Optics.LIGHT, shown), Optics.Align.LEFT, Optics.WIDE)
	Optics.write(self, at + Vector2(width + 22.0, 0.0), key, 26, Color(Optics.EMBER, shown))
	var story: String = entry[1]
	var paragraph := TextParagraph.new()
	paragraph.width = CARD_WIDTH
	paragraph.add_string(story, Optics.FACE, CARD_TEXT)
	at.y += 34.0
	for i in paragraph.get_line_count():
		var span := paragraph.get_line_range(i)
		Optics.write(self, at, story.substr(span.x, span.y - span.x), CARD_TEXT, Color(Optics.LIGHT, 0.78 * shown))
		at.y += CARD_LINE
	return at.y


func _draw_specimen_card(focus: int) -> void:
	var note := Vector2(MARGIN, _draw_card(Lexicon.ORGANS[focus], Arsenal.key_of(focus)) + 7.0)
	var slot := _focus_slot()
	if slot >= 0 and held_kind < 0 and _hovered_part < 0:
		var width := Optics.write(self, note, Lexicon.condition(focus, int(_organs[slot * STRIDE + 1]), _organs[slot * STRIDE + 4]), 17, Color(Optics.EMBER, 0.9 * shown))
		if _organs.size() > STRIDE:
			var refund := "full refund" if _sale >= 0 and focus != _sale else "half back"
			var mouse := note + Vector2(width + 30.0, -6.0)
			draw_texture_rect(OrganIcons.glyph(OrganIcons.Glyph.MOUSE_RIGHT), Rect2(mouse - Vector2.ONE * 10.0, Vector2.ONE * 20.0), false, Color(Optics.LIGHT, 0.7 * shown))
			Optics.write(self, note + Vector2(width + 46.0, 0.0), refund, 17, Color(Optics.LIGHT, 0.7 * shown))
	elif focus == _sale:
		Optics.write(self, note, "Half price while the mutation settles", 17, Color(Optics.GENE, 0.9 * shown))
	elif _prices[focus] > bare_prices[focus]:
		var markup := roundi((_prices[focus] / bare_prices[focus] - 1.0) * 100.0)
		Optics.write(self, note, "+%d%% for a %s copy" % [markup, COPIES[mini(_copies(focus), COPIES.size() - 1)]], 17, Color(Optics.EMBER, 0.9 * shown))


func _draw_synergies(focus: int) -> void:
	var relevant := _synergies_of(focus)
	for i in relevant.size():
		var wired := Lexicon.wired(_synergies, relevant[i])
		var at := _pill_center(i) + Vector2(PILL_POD * 3.4, 0.0)
		Optics.write(self, at - Vector2(0.0, 1.0), Lexicon.SYNERGIES[relevant[i]][0], 20, Color(Optics.LIGHT.lerp(Optics.GENE, 0.5 if wired else 0.0), (1.0 if wired else 0.7) * shown))
		Optics.write(self, at + Vector2(0.0, 18.0), Lexicon.SYNERGIES[relevant[i]][2], 14, Color(Optics.LIGHT, 0.55 * shown))


func _draw_graft() -> void:
	var mounts := _grafts()
	var costs: Array = quote.call(held_kind, mounts)
	var total: float = costs.reduce(func(sum: float, cost: float) -> float: return sum + cost)
	for mount in mounts:
		_draw_feeding(_socket(mount))
	var affordable := total <= _dna
	var beside := _mouse + Vector2(HELD_POD + 20.0, 8.0)
	var width := Optics.write(self, beside, str(int(total)), 28, Optics.LIGHT if affordable else Optics.HARM)
	if not affordable:
		Optics.write(self, beside + Vector2(width + 12.0, 0.0), "%d short" % ceili(total - _dna), 17, Color(Optics.HARM, 0.85))
	elif costs[0] != _prices[held_kind]:
		Optics.write(self, beside + Vector2(width + 12.0, 0.0), "strengthen", 17, Color(Optics.LIGHT, 0.75))
