extends SceneTree

const SHOTS := {
	"starter": [[0, 1, 0.0], [2, 1, PI]],
	"armored": [[0, 2, 0.0], [2, 1, PI], [6, 1, 1.5], [6, 3, -1.5]],
	"behind": [[0, 1, 0.0], [2, 1, PI], [6, 2, 1.5], [7, 2, -1.2]],
	"wounded": [[0, 1, 0.0], [2, 1, PI], [6, 1, -1.5, 0.35]],
	"novel": [[8, 1, 0.5], [2, 1, PI], [9, 1, -0.6], [10, 1, 1.3], [11, 1, -1.35], [12, 1, 2.2], [13, 1, -2.2]],
	"flail": [[8, 2, 0.45], [0, 2, 0.45], [2, 1, PI], [8, 1, -0.9], [7, 1, 2.0], [7, 1, -2.0]],
	"aged": [[0, 1, 0.0, 1.0, 1.0], [0, 1, 0.9, 1.0, 0.0], [1, 1, -0.9, 1.0, 1.0], [12, 1, 2.0, 1.0, 1.0], [12, 1, -2.0, 1.0, 0.0], [2, 1, PI]],
	"arsenal": [[1, 2, 0.0], [2, 1, PI - 0.3], [2, 1, PI + 0.3], [4, 1, -1.9], [5, 1, 1.1], [3, 1, 2.3], [7, 1, -0.9]],
}

var _sim: Node
var _ocean: Ocean
var _cell: CreatureVisual
var _organs := PackedFloat32Array()
var _queue: Array = SHOTS.keys()
var _wait := 0


func _initialize() -> void:
	_ocean = Ocean.new()
	root.add_child(_ocean)
	_sim = ClassDB.instantiate("PrimordialSim")
	root.add_child(_sim)
	_stage()


func _stage() -> void:
	if _cell != null:
		_cell.queue_free()
	_sim.call("reset", 5, 0)
	_sim.call("stage_calm")
	_sim.call("add_player", 1, false, 1)
	_organs = PackedFloat32Array()
	for o in SHOTS[_queue[0]]:
		_organs.append_array([o[0], o[1], o[2], o[3] if o.size() > 3 else 1.0, o[4] if o.size() > 4 else 0.0])
	_sim.call("stage_organs", 1, _organs)
	_cell = CreatureVisual.new()
	_cell.setup(SHOTS.keys().find(_queue[0]), 0.37)
	root.add_child(_cell)
	_wait = 0


func _maul(flat: PackedFloat32Array) -> void:
	for i in CreatureVisual.NODES:
		var mount := i * TAU / CreatureVisual.NODES
		var w := exp(-pow(angle_difference(mount, 1.5) / 0.40, 2.0))
		var dent := CreatureVisual.rest_outline(mount) * w * -0.42
		flat[CreatureVisual.WOUND_BASE + i] = w
		flat[CreatureVisual.CRACK_BASE + i] = exp(-pow(angle_difference(mount, -1.2) / 0.31, 2.0))
		flat[CreatureVisual.HEADER + i * 2] += dent.x
		flat[CreatureVisual.HEADER + i * 2 + 1] += dent.y
	var meals := [0.45, 0.10, 0.15, 0.30, 1.0, -0.25, -0.25, 0.45, 0.32, 0.0, -0.55, 0.22, 0.75, 0.30, 5.0]
	for i in meals.size():
		flat[CreatureVisual.MEAL_BASE + i] = meals[i]


func _process(_delta: float) -> bool:
	_wait += 1
	_sim.call("set_player_input", 1, Vector2(0.35, -1.0), Vector2(_cell.position.x, _cell.position.z) + Vector2(6.0, 4.0), 0, 0)
	_sim.call("step_sim", 1.0 / 60.0)
	var flat: PackedFloat32Array = _sim.call("get_creature_flat", 1)
	if _queue[0] == "wounded":
		_maul(flat)
	_cell.sync_state(flat, _sim.call("get_player_organs_flat", 1), 0.9, 0.0, 1.0 / 30.0)
	_ocean.focus = _cell.position
	_ocean.sync_state(_sim, 0.0, _delta)
	_ocean.camera.position = _cell.position + Vector3(0.0, 9.2, -7.4 if _queue[0] == "behind" else 7.4) * 0.92
	_ocean.camera.look_at(_cell.position)
	if _wait == 50:
		root.get_texture().get_image().save_png("user://studio_%s.png" % _queue[0])
		_queue.pop_front()
		if _queue.is_empty():
			quit()
			return true
		_stage()
	return false
