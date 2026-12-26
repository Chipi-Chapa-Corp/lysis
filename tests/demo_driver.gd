extends Node
class_name DemoDriver

const HUNT_WHEN_RIVAL_BEYOND := 11.0
const PRIMITIVE_STRIDE := 10

class Act:
	var stroke := Vector2.ZERO
	var aim := Vector2.ZERO
	var buttons: int = 0
	var dive: int = 0

var _t: float = 0.0
var _mutations: Array = [
	[3.4, CreatureVisual.Organ.ARMOR, 1.45],
	[3.8, CreatureVisual.Organ.ARMOR, -1.45],
	[4.4, CreatureVisual.Organ.TOXIN, -2.5],
	[4.9, CreatureVisual.Organ.SHOCK, 0.62],
	[5.4, CreatureVisual.Organ.JET, 2.6],
]


func _nearest_meal(sim: Node, me: Vector2, depth: float, fallback: Vector2) -> Vector2:
	var primitives: PackedFloat32Array = sim.call("get_primitives_flat")
	var best := fallback
	var reach := INF
	for i in range(0, primitives.size(), PRIMITIVE_STRIDE):
		var at := Vector2(primitives[i], primitives[i + 2])
		if primitives[i + 8] == 0.0 and absf(primitives[i + 1] - depth) < 3.0 and at.distance_to(me) < reach:
			reach = at.distance_to(me)
			best = at
	return best


func act(delta: float, sim: Node, local_peer: int) -> Act:
	_t += delta
	var flat: PackedFloat32Array = sim.call("get_players_flat")
	var me := Vector2.ZERO
	var heading := 0.0
	var depth := 0.0
	var prey := Vector2(14.0, 2.0)
	var nearest := INF
	for i in range(0, flat.size(), 20):
		if int(flat[i]) == local_peer:
			me = Vector2(flat[i + 4], flat[i + 6])
			depth = flat[i + 5]
			heading = flat[i + 9]
	for i in range(0, flat.size(), 20):
		var at := Vector2(flat[i + 4], flat[i + 6])
		if int(flat[i]) != local_peer and flat[i + 3] > 0.5 and at.distance_to(me) < nearest:
			nearest = at.distance_to(me)
			prey = at

	if nearest > HUNT_WHEN_RIVAL_BEYOND:
		prey = _nearest_meal(sim, me, depth, prey)

	var error := wrapf((prey - me).angle() - heading, -PI, PI)
	while not _mutations.is_empty() and _t > _mutations[0][0]:
		var m: Array = _mutations.pop_front()
		sim.call("grant_organ", local_peer, m[1], m[2])
	var now := Act.new()
	now.aim = prey
	if _t > 2.6 and _t < 6.6:
		now.buttons = 32
		return now
	now.stroke = Vector2(clampf(error * 1.8, -1.0, 1.0), -1.0 if absf(error) < 1.8 else -0.3)
	now.buttons = (
		(1 if nearest > 7.0 and absf(error) < 0.4 and fmod(_t, 2.0) < 0.8 else 0)
		| (2 if nearest < 5.0 else 0)
		| (4 if nearest < 9.0 and fmod(_t, 3.0) < 1.2 else 0)
	)
	return now
