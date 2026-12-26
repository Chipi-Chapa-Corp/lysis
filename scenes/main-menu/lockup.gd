extends ColorRect
class_name Lockup

const FRAME := Vector2(860.0, 320.0)
const ORIGIN := Vector2(60.0, 100.0)
const CAP := 168.0
const RUPTURE := Vector2(3.637, 0.144)
const GROWING_SECONDS := 2.2
const DROPLETS := 40
const DRIFT := Vector2(118.0, -92.0)

var _age := 0.0
var _skin := ShaderMaterial.new()


func _ready() -> void:
	custom_minimum_size = FRAME
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_skin.shader = preload("res://shaders/lockup.gdshader")
	_skin.set_shader_parameter("frame", FRAME)
	_skin.set_shader_parameter("origin", ORIGIN)
	_skin.set_shader_parameter("cap", CAP)
	material = _skin
	var spill := Control.new()
	spill.mouse_filter = Control.MOUSE_FILTER_IGNORE
	spill.draw.connect(_spill.bind(spill))
	add_child(spill)


func _process(delta: float) -> void:
	_age += delta
	_skin.set_shader_parameter("grown", minf(1.0, _age / GROWING_SECONDS))
	get_child(0).queue_redraw()


func _spill(on: Control) -> void:
	var mouth := ORIGIN + RUPTURE * CAP
	var opened := smoothstep(GROWING_SECONDS * 0.75, GROWING_SECONDS * 1.4, _age)
	for i in DROPLETS:
		var trait_a := fposmod(sin(i * 12.9898) * 43758.5453, 1.0)
		var trait_b := fposmod(sin(i * 78.2330) * 24634.6345, 1.0)
		var life := fposmod(_age * lerpf(0.050, 0.095, trait_a) + i / float(DROPLETS), 1.0)
		var spread := (trait_b - 0.5) * 120.0 * life
		var at := mouth + DRIFT * life * lerpf(0.45, 1.2, trait_a) + Vector2(spread * 0.45, spread) + Vector2(0.0, sin(_age * 0.9 + i) * 5.0 * life)
		var alpha := opened * smoothstep(0.0, 0.08, life) * (1.0 - life)
		var radius := lerpf(1.3, 4.6, trait_a * trait_a)
		if radius > 2.6:
			on.draw_arc(at, radius, 0.0, TAU, 24, Color(Optics.LIGHT, alpha), 1.3, true)
		else:
			on.draw_circle(at, radius, Color(Optics.LIGHT, alpha), true, -1.0, true)
