extends MeshInstance3D
class_name Aura

const EXTENT := 4.0
const DEPTH := -0.12
const SWING_LAG := 6.0

var _skin := ShaderMaterial.new()
var _lagging: Array[float] = []


func _init(seed_value: float) -> void:
	var sheet := PlaneMesh.new()
	sheet.size = Vector2.ONE * EXTENT * 2.0
	mesh = sheet
	position.y = DEPTH
	_skin.shader = preload("res://shaders/aura.gdshader")
	_skin.render_priority = -1
	_skin.set_shader_parameter("extent", EXTENT)
	_skin.set_shader_parameter("seed", seed_value)
	material_override = _skin


func shine(glows: Dictionary[StringName, float], stretch: float) -> void:
	visible = glows.values().any(func(strength: float) -> bool: return strength > 0.0)
	if not visible:
		return
	for glow: StringName in glows:
		_skin.set_shader_parameter(glow, glows[glow])
	_skin.set_shader_parameter("flesh", Vector2(CreatureVisual.HALF_LENGTH * stretch, CreatureVisual.HALF_WIDTH / stretch))


func follow_arms(reaches: PackedVector4Array, heading: float, delta: float) -> void:
	var trail := PackedFloat32Array()
	var known := _lagging.size() == reaches.size()
	_lagging.resize(reaches.size())
	for k in reaches.size():
		var aim := Vector2(reaches[k].z - reaches[k].x, reaches[k].w - reaches[k].y).angle() + heading
		_lagging[k] = lerp_angle(_lagging[k], aim, 1.0 - exp(-delta * SWING_LAG)) if known else aim
		trail.append(angle_difference(aim, _lagging[k]))
	_skin.set_shader_parameter("arms", reaches.size())
	reaches.resize(CreatureVisual.ARMS)
	trail.resize(CreatureVisual.ARMS)
	_skin.set_shader_parameter("swing", reaches)
	_skin.set_shader_parameter("trail", trail)
