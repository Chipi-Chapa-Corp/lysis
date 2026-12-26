extends ColorRect
class_name Pod

const BLEED := 1.7

var _skin := ShaderMaterial.new()


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_skin.shader = preload("res://shaders/pod.gdshader")
	_skin.set_shader_parameter("bleed", BLEED)
	_skin.set_shader_parameter("seed", randf())
	material = _skin


func hold(icons: OrganIcons, shape: int) -> void:
	_skin.set_shader_parameter("specimen", icons.portrait(shape))
	_skin.set_shader_parameter("luminous", 1.0 if shape >= CreatureVisual.Organ.size() else 0.0)


func float_at(center: Vector2, radius: float, opacity: float) -> void:
	size = Vector2.ONE * radius * BLEED * 2.0
	position = center - size * 0.5
	color = Color(1.0, 1.0, 1.0, opacity)


func breathe(tint: Color, level: float, vigor: float, warmth: float) -> void:
	_skin.set_shader_parameter("tint", Vector3(tint.r, tint.g, tint.b))
	_skin.set_shader_parameter("level", level)
	_skin.set_shader_parameter("vigor", vigor)
	_skin.set_shader_parameter("warmth", warmth)
