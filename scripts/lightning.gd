extends MeshInstance3D
class_name Lightning

const FLICKER_HZ := 30.0
const DEPTH := 5

var _bolt := ImmediateMesh.new()
var _rng := RandomNumberGenerator.new()
var _afterglow: float = 0.0
var _struck_at: Vector3 = Vector3.ZERO


func _init() -> void:
	mesh = _bolt
	material_override = ShaderMaterial.new()
	(material_override as ShaderMaterial).shader = preload("res://shaders/bolt.gdshader")
	material_override.render_priority = 4


func sync_state(arcs: PackedFloat32Array, eye: Vector3, delta: float) -> void:
	_bolt.clear_surfaces()
	_afterglow = maxf(0.0, _afterglow - delta * 6.0)
	if not arcs.is_empty():
		_rng.seed = int(Time.get_ticks_msec() * FLICKER_HZ / 1000.0)
		_bolt.surface_begin(Mesh.PRIMITIVE_TRIANGLES)
		for i in range(0, arcs.size(), 7):
			var from := Vector3(arcs[i], arcs[i + 1], arcs[i + 2])
			var to := Vector3(arcs[i + 3], arcs[i + 4], arcs[i + 5])
			_branch(from, to, 0.17, 1.0, DEPTH, eye)
			_struck_at = from.lerp(to, 0.4)
		_bolt.surface_end()
		_afterglow = 1.0
	RenderingServer.global_shader_parameter_set("ocean_spark", Vector4(_struck_at.x, _struck_at.y + 0.8, _struck_at.z, _afterglow * _rng.randf_range(0.7, 1.0)))


func _branch(from: Vector3, to: Vector3, width: float, power: float, depth: int, eye: Vector3) -> void:
	var span := from.distance_to(to)
	if depth == 0 or span < 0.22:
		_ribbon(from, to, width, power, eye)
		return
	var axis := (to - from) / span
	var side := axis.cross(Vector3.UP).normalized()
	var middle := (from + to) * 0.5 + side * _rng.randfn(0.0, 0.13) * span + Vector3.UP * _rng.randfn(0.0, 0.05) * span
	_branch(from, middle, width, power, depth - 1, eye)
	_branch(middle, to, width * 0.86, power * 0.95, depth - 1, eye)
	if depth > 1 and _rng.randf() < 0.62:
		var swing := axis.rotated(Vector3.UP, _rng.randf_range(0.35, 0.95) * (1.0 if _rng.randf() < 0.5 else -1.0))
		_branch(middle, middle + swing * span * _rng.randf_range(0.28, 0.6), width * 0.5, power * 0.5, depth - 1, eye)


func _ribbon(from: Vector3, to: Vector3, width: float, power: float, eye: Vector3) -> void:
	var side := (to - from).cross(eye - from).normalized() * width
	var overlap := (to - from).normalized() * width * 0.15
	var corners := [[from - overlap - side, 0.0], [from - overlap + side, 1.0], [to + overlap - side, 0.0], [to + overlap + side, 1.0]]
	for k in [0, 1, 2, 1, 3, 2]:
		_bolt.surface_set_color(Color(1.0, 1.0, 1.0, power))
		_bolt.surface_set_uv(Vector2(0.0, corners[k][1]))
		_bolt.surface_add_vertex(corners[k][0])
