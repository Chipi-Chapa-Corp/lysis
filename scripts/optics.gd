extends RefCounted
class_name Optics

enum Align { LEFT, CENTER, RIGHT }

const FACE := preload("res://fonts/lysis-engraved.ttf")
const WIDE := preload("res://fonts/lysis-engraved-wide.ttf")

const INK := Color(0.004, 0.035, 0.050)
const LIGHT := Color(1.000, 0.965, 0.885)
const PLASMA := Color(0.980, 0.560, 0.270)
const ENERGY := Color(0.300, 0.860, 0.820)
const GENE := Color(0.640, 0.950, 0.430)
const HARM := Color(1.000, 0.310, 0.200)
const EMBER := Color(1.000, 0.640, 0.260)

const SHADE := [[16, 0.10], [7, 0.26]]
const GLOW_PIXELS := 128
const CURSOR_PIXELS := 48
const BEADS := 15

static var _glow: GradientTexture2D


static func write(on: CanvasItem, at: Vector2, text: String, size: int, color: Color, side: Align = Align.LEFT, face: Font = FACE) -> float:
	var width := face.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var from := at - Vector2(width * 0.5 * side, 0.0)
	for veil: Array in SHADE:
		on.draw_string_outline(face, from, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, veil[0], Color(INK, veil[1] * color.a))
	on.draw_string_outline(face, from, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, 4, Color(color, 0.09 * color.a))
	on.draw_string(face, from, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, color)
	return width


static func glow(on: CanvasItem, center: Vector2, radius: float, color: Color) -> void:
	if _glow == null:
		_glow = _bake_glow()
	on.draw_texture_rect(_glow, Rect2(center - Vector2.ONE * radius, Vector2.ONE * radius * 2.0), false, color)


static func spark(on: CanvasItem, center: Vector2, radius: float, color: Color) -> void:
	glow(on, center, radius * 3.2, Color(color, color.a * 0.45))
	glow(on, center, radius, Color(color.lerp(LIGHT, 0.6), color.a))


static func stream(on: CanvasItem, from: Vector2, bend: Vector2, to: Vector2, age: float, color: Color) -> void:
	for k in BEADS:
		var along := fposmod((k + age * 2.2) / BEADS, 1.0)
		var at := from.lerp(bend, along).lerp(bend.lerp(to, along), along)
		var sway := (to - from).orthogonal().normalized() * sin(along * 9.0 + age * 1.6 + k) * 2.5
		spark(on, at + sway, 3.4 + 1.6 * sin(k * 2.4), Color(color, color.a * sin(along * PI)))


static func _bake_glow() -> GradientTexture2D:
	var falloff := Gradient.new()
	falloff.offsets = PackedFloat32Array([0.0, 0.18, 0.38, 0.62, 1.0])
	falloff.colors = PackedColorArray([Color.WHITE, Color(1, 1, 1, 0.72), Color(1, 1, 1, 0.30), Color(1, 1, 1, 0.07), Color(1, 1, 1, 0.0)])
	var disc := GradientTexture2D.new()
	disc.gradient = falloff
	disc.fill = GradientTexture2D.FILL_RADIAL
	disc.fill_from = Vector2(0.5, 0.5)
	disc.fill_to = Vector2(1.0, 0.5)
	disc.width = GLOW_PIXELS
	disc.height = GLOW_PIXELS
	return disc


static func aim_with_droplet() -> void:
	var image := Image.create_empty(CURSOR_PIXELS, CURSOR_PIXELS, false, Image.FORMAT_RGBA8)
	var middle := Vector2.ONE * CURSOR_PIXELS * 0.5
	for y in CURSOR_PIXELS:
		for x in CURSOR_PIXELS:
			var r := (Vector2(x + 0.5, y + 0.5) - middle).length()
			var core := exp(-pow(r / 2.6, 2.0))
			var skin := exp(-pow((r - 11.0) / 1.9, 2.0)) * (0.40 + 0.35 * clampf((middle.y - y) / 11.0, -1.0, 1.0))
			var lit := clampf(core + skin + 0.16 * exp(-r / 7.0), 0.0, 1.0)
			var shade := 0.30 * smoothstep(20.0, 6.0, r)
			image.set_pixel(x, y, Color(INK.lerp(LIGHT.lerp(ENERGY, 0.35 * (1.0 - core)), lit), maxf(lit, shade)))
	Input.set_custom_mouse_cursor(image, Input.CURSOR_ARROW, middle)
