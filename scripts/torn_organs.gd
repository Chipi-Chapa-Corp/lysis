extends Node3D
class_name TornOrgans

const STRIDE := 6
const COAT := 5
const FADE_SECONDS := 3.0
const SWALLOW_RATE := 6.0

var _pivots: Array[Node3D] = []
var _kinds: Array[int] = []


func sync_state(flat: PackedFloat32Array, delta: float) -> void:
	var count := flat.size() / STRIDE
	while _pivots.size() < count:
		_pivots.append(Node3D.new())
		_kinds.append(-1)
		add_child(_pivots.back())
	for i in _pivots.size():
		_pivots[i].visible = i < count
		if i >= count:
			continue
		var base := i * STRIDE
		if _kinds[i] != int(flat[base]):
			_carve(i, int(flat[base]))
		_pivots[i].position = Vector3(flat[base + 1], flat[base + 2], flat[base + 3])
		_pivots[i].rotate_y(delta * (0.7 if i % 2 == 0 else -0.7))
		var left := minf(1.0 - flat[base + 4] * SWALLOW_RATE, flat[base + 5] / FADE_SECONDS)
		_pivots[i].get_child(0).scale = Vector3.ONE * clampf(left, 0.01, 1.0)


func _carve(slot: int, kind: int) -> void:
	_kinds[slot] = kind
	for old in _pivots[slot].get_children():
		_pivots[slot].remove_child(old)
		old.queue_free()
	var mount := PI * 0.5
	var organ := CreatureVisual.new()
	organ.solo = true
	organ.setup(COAT, 0.2)
	organ.sync_state(CreatureVisual.still_life(kind, mount), CreatureVisual.still_organ(kind, mount), 1.0, 0.0, CreatureVisual.GROWTH_SECONDS)
	var reach := 1.1 if kind == CreatureVisual.Organ.FLAGELLUM else 0.6 if kind == CreatureVisual.Organ.LIMB else (0.1 if kind == CreatureVisual.Organ.ARMOR else 0.36)
	var center := CreatureVisual.rest_outline(mount) + CreatureVisual.rest_normal(mount) * reach
	organ.position = Vector3(-center.x, 0.0, -center.y)
	var sized := Node3D.new()
	sized.add_child(organ)
	_pivots[slot].add_child(sized)
