extends RefCounted
class_name Arsenal

enum Reading {
	VENTING = 10, SHOCK = 11, SPRAY = 12, TAILS = 19, TONGUES = 21, PROBOSCIS = 25, PARRY = 26, INHALE = 27,
	LIMBS = 33, DASH = 34, FAN = 35, VACUOLE = 36, DART = 37,
}

const KEYS := [
	[CreatureVisual.Organ.REFLEXOR, "SHIFT", 12.0],
	[CreatureVisual.Organ.JET, "SPACE", 14.0],
	[CreatureVisual.Organ.FLAGELLUM, "SPACE", 16.0],
	[CreatureVisual.Organ.SUCKER, "F", 0.0],
	[CreatureVisual.Organ.VACUOLE, "R", 0.0],
	[CreatureVisual.Organ.SHOCK, "LMB", 28.0],
	[CreatureVisual.Organ.NEEDLER, "LMB", 15.0],
	[CreatureVisual.Organ.LIMB, "LMB", 6.0],
	[CreatureVisual.Organ.TOXIN, "RMB", 8.0],
]
const LIVE_ARC := 0.9
const WIND_FADE := 1.5
const WOUND_UP := 0.75
const RAM_SECONDS := 0.6
const SURGE_SECONDS := 0.85
const PUFF_SECONDS := 5.2
const PUFF_SPEED := 6.75
const PUFF_DRAG := 4.2
const PUFF_SEED := 0.34
const PUFF_SPREAD := 1.68
const PUFF_LIMIT := Vector2(1.5, 0.22)
const STORM_PUFFS := 8.0
const STORM_SPARK := 1.8
const STORM_GATHER := 7.5
const STORM_SPARES := 5
const GIRTH := 1.12
const HOOK_SECONDS := 0.12
const SIGHTED := 17.0
const UNLEARNED_SECONDS := 14.0
const LEARNED_SECONDS := 1.0


class Meter:
	var left := 0.0
	var peak := 1.0
	var jumped := false

	func track(now: float) -> void:
		jumped = now > left + 0.001
		if jumped:
			peak = now
		left = now

	func share() -> float:
		return clampf(left / peak, 0.0, 1.0)


class Puff:
	var at: Vector2
	var velocity: Vector2
	var radius := PUFF_SEED
	var limit: float
	var left := PUFF_SECONDS

	func _init(from: Vector2, thrown: Vector2, widest: float) -> void:
		at = from
		velocity = thrown
		limit = widest

	func drift(current: Vector2, delta: float) -> void:
		velocity = current.lerp(velocity, exp(-PUFF_DRAG * delta))
		at += velocity * delta
		radius = sqrt(radius * radius + PUFF_SPREAD * delta * maxf(0.0, 1.0 - radius / limit))
		left -= delta


class Ability:
	var organ: int
	var key: String
	var cost: float
	var ready := 1.0
	var active := 0.0
	var flash := 0.0
	var unlearned := UNLEARNED_SECONDS

	func _init(kind: int, bound_to: String, energy: float) -> void:
		organ = kind
		key = bound_to
		cost = energy

	func sync(recovery: float, energy: float, activity: float, delta: float) -> void:
		var readiness := minf(recovery, energy / cost)
		flash = 1.0 if readiness >= 1.0 and ready < 1.0 else maxf(0.0, flash - delta * 3.0)
		ready = readiness
		active = activity
		unlearned = maxf(0.0, minf(unlearned, LEARNED_SECONDS if recovery < 1.0 or activity > 0.0 else UNLEARNED_SECONDS) - delta)


class Rival:
	var hooked := 0.0
	var seen := 0


var abilities: Array[Ability] = []
var rivals: Dictionary[CreatureVisual, Rival] = {}
var current_at: Callable

var _bound: Array[Ability] = []
var _meters: Dictionary[int, Meter] = {}
var _puffs: Array[Puff] = []
var _aims: Array[float] = []
var _wind := 0.0
var _since_dash := INF


func _init() -> void:
	for binding: Array in KEYS:
		_bound.append(Ability.new(binding[0], binding[1], binding[2]))
	for reading in [Reading.SHOCK, Reading.SPRAY, Reading.PARRY, Reading.DASH, Reading.FAN, Reading.VACUOLE, Reading.DART]:
		_meters[reading] = Meter.new()


static func key_of(organ: int) -> String:
	var bound := KEYS.filter(func(binding: Array) -> bool: return binding[0] == organ)
	return bound[0][1] if not bound.is_empty() else ""


func sight(cell: CreatureVisual) -> void:
	if not rivals.has(cell):
		rivals[cell] = Rival.new()
	rivals[cell].seen = Engine.get_process_frames()


func forget_unseen() -> void:
	for cell: CreatureVisual in rivals.keys():
		if rivals[cell].seen < Engine.get_process_frames():
			rivals.erase(cell)


func read(cell: CreatureVisual, body: PackedFloat32Array, organs: PackedFloat32Array, energy: float, synergies: int, delta: float) -> void:
	for reading: int in _meters:
		_meters[reading].track(body[reading])

	var owned := _owned(organs)
	_since_dash = 0.0 if _meters[Reading.DASH].jumped else _since_dash + delta
	_wind_up(body, delta)
	_gather_cloud(cell, organs, delta)
	_hook(cell, body, delta)

	var cloud := clampf(_fuel_beside(cell) / STORM_PUFFS, 0.0, 1.0)
	abilities.clear()
	for ability in _bound:
		if owned.has(ability.organ) and not (ability.organ == CreatureVisual.Organ.FLAGELLUM and owned.has(CreatureVisual.Organ.JET)):
			ability.sync(_recovery(ability.organ, body), energy, _activity(ability.organ, body, synergies, cloud), delta)
			abilities.append(ability)
	_kindle(cell, body, synergies, cloud)


func _owned(organs: PackedFloat32Array) -> Dictionary[int, bool]:
	var owned: Dictionary[int, bool] = {}
	for o in range(0, organs.size(), CreatureVisual.ORGAN_STRIDE):
		var kind := int(organs[o])
		if kind != CreatureVisual.Organ.SHOCK or _fires_freely(organs, o):
			owned[kind] = true
	return owned


func _fires_freely(organs: PackedFloat32Array, coil: int) -> bool:
	if organs[coil + 6] > 0.5:
		return false
	return not range(0, organs.size(), CreatureVisual.ORGAN_STRIDE).any(func(o: int) -> bool:
		return int(organs[o]) == CreatureVisual.Organ.ARMOR and absf(angle_difference(organs[o + 2], organs[coil + 2])) < LIVE_ARC)


func _recovery(organ: int, body: PackedFloat32Array) -> float:
	match organ:
		CreatureVisual.Organ.REFLEXOR: return 1.0 - _meters[Reading.FAN].share()
		CreatureVisual.Organ.JET, CreatureVisual.Organ.FLAGELLUM: return 1.0 - _meters[Reading.DASH].share()
		CreatureVisual.Organ.SUCKER: return clampf(body[Reading.PROBOSCIS], 0.0, 1.0)
		CreatureVisual.Organ.VACUOLE: return 1.0 - _meters[Reading.VACUOLE].share()
		CreatureVisual.Organ.SHOCK: return 1.0 - _meters[Reading.SHOCK].share()
		CreatureVisual.Organ.NEEDLER: return 1.0 - _meters[Reading.DART].share()
	return 1.0


func _activity(organ: int, body: PackedFloat32Array, synergies: int, cloud: float) -> float:
	match organ:
		CreatureVisual.Organ.REFLEXOR: return _meters[Reading.PARRY].share()
		CreatureVisual.Organ.JET: return body[Reading.VENTING]
		CreatureVisual.Organ.SUCKER: return minf(body[Reading.TONGUES], 1.0)
		CreatureVisual.Organ.VACUOLE: return clampf(body[Reading.INHALE] / CreatureVisual.INHALE_SECONDS, 0.0, 1.0)
		CreatureVisual.Organ.LIMB: return _wind if Lexicon.wired(synergies, Lexicon.Synergy.FLAIL) else 0.0
		CreatureVisual.Organ.TOXIN: return cloud if Lexicon.wired(synergies, Lexicon.Synergy.STORM_CLOUD) else 0.0
	return 0.0


func _kindle(cell: CreatureVisual, body: PackedFloat32Array, synergies: int, cloud: float) -> void:
	var hot := func(synergy: Lexicon.Synergy, heat: float) -> float: return clampf(heat, 0.0, 1.0) if Lexicon.wired(synergies, synergy) else 0.0
	var hooked := rivals.values().any(func(rival: Rival) -> bool: return rival.hooked > HOOK_SECONDS)
	var sparking := cloud >= 1.0 and abilities.any(func(ability: Ability) -> bool: return ability.organ == CreatureVisual.Organ.SHOCK and ability.ready >= 1.0)
	var surge: float = hot.call(Lexicon.Synergy.SURGE, 1.0 - _since_dash / SURGE_SECONDS)
	cell.kindled[CreatureVisual.Kindling.STRIKE] = hot.call(Lexicon.Synergy.HARPOON, float(hooked))
	cell.kindled[CreatureVisual.Kindling.ARM] = hot.call(Lexicon.Synergy.FLAIL, smoothstep(WOUND_UP * 0.4, WOUND_UP, _wind))
	cell.kindled[CreatureVisual.Kindling.STORM] = hot.call(Lexicon.Synergy.STORM_CLOUD, float(sparking))
	cell.kindled[CreatureVisual.Kindling.RUSH] = maxf(surge, hot.call(Lexicon.Synergy.BATTERING_RAM, 1.0 - _since_dash / RAM_SECONDS))


func _lash_point(body: PackedFloat32Array, lash: int, point: int) -> Vector2:
	var at := CreatureVisual.TAIL_BASE + lash * CreatureVisual.TAIL_STRIDE + 1 + point * 2
	return Vector2(body[at], body[at + 1])


func _wind_up(body: PackedFloat32Array, delta: float) -> void:
	var first := int(body[Reading.TAILS]) + int(body[Reading.TONGUES])
	var arms := int(body[Reading.LIMBS])
	var swung := 0.0
	var known := _aims.size() == arms
	_aims.resize(arms)
	for k in arms:
		var aim := (_lash_point(body, first + k, CreatureVisual.TAIL_POINTS - 1) - _lash_point(body, first + k, 0)).angle()
		swung = maxf(swung, absf(angle_difference(_aims[k], aim)) if known else 0.0)
		_aims[k] = aim
	_wind = clampf(_wind + swung - WIND_FADE * delta, 0.0, 1.0)


func _gather_cloud(cell: CreatureVisual, organs: PackedFloat32Array, delta: float) -> void:
	for puff in _puffs:
		puff.drift(current_at.call(puff.at), delta)
	_puffs = _puffs.filter(func(puff: Puff) -> bool: return puff.left > 0.0)
	if not _meters[Reading.SPRAY].jumped:
		return
	for o in range(0, organs.size(), CreatureVisual.ORGAN_STRIDE):
		if int(organs[o]) == CreatureVisual.Organ.TOXIN:
			var out := cell.outward(organs[o + 2])
			var nozzle := cell.perimeter_world(organs[o + 2], 0.55)
			_puffs.append(Puff.new(Vector2(nozzle.x, nozzle.z), cell.velocity + out * PUFF_SPEED, PUFF_LIMIT.x + PUFF_LIMIT.y * organs[o + 1]))


func _reach_of(cell: CreatureVisual, puff: Puff) -> float:
	return puff.at.distance_to(Vector2(cell.position.x, cell.position.z))


func _fuel_beside(cell: CreatureVisual) -> int:
	return _puffs.filter(func(puff: Puff) -> bool: return _reach_of(cell, puff) < cell.size * GIRTH + puff.radius + STORM_SPARK).size()


func burn_cloud(cell: CreatureVisual) -> void:
	var gathered := _puffs.filter(func(puff: Puff) -> bool: return _reach_of(cell, puff) < STORM_GATHER)
	for i in gathered.size():
		if i * 2 % STORM_SPARES > 1:
			_puffs.erase(gathered[i])


func _hook(cell: CreatureVisual, body: PackedFloat32Array, delta: float) -> void:
	var tips: Array = range(int(body[Reading.TONGUES])).map(func(j: int) -> Vector3:
		var tip := _lash_point(body, int(body[Reading.TAILS]) + j, CreatureVisual.TAIL_POINTS - 1)
		return cell.global_transform * Vector3(tip.x, 0.0, tip.y))
	for rival: CreatureVisual in rivals:
		var held := tips.any(func(tip: Vector3) -> bool: return tip.distance_to(rival.position) < rival.size * 1.25)
		rivals[rival].hooked = rivals[rival].hooked + delta if held else 0.0
