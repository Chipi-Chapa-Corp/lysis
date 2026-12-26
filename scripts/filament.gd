extends Control
class_name Filament

const CELLS := 14
const CELL := Vector2(15.0, 11.0)
const STEP := 20.0
const SPAN := STEP * CELLS
const DRAIN_SPEED := 14.0
const AFTERGLOW_SPEED := 0.45
const BOLT := [Vector2(2.5, -11.0), Vector2(-6.0, 1.5), Vector2(-0.8, 1.5), Vector2(-2.5, 11.0), Vector2(6.0, -2.5), Vector2(0.8, -2.5)]

var _level: float = 1.0
var _afterglow: float = 1.0
var _bead := StyleBoxFlat.new()


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_bead.set_corner_radius_all(int(CELL.y * 0.5))


func flow(center: Vector2, value: float, opacity: float, delta: float) -> void:
	position = center
	modulate.a = opacity
	_level = lerpf(_level, value, 1.0 - exp(-delta * DRAIN_SPEED))
	_afterglow = maxf(_level, _afterglow - delta * AFTERGLOW_SPEED)
	queue_redraw()


func _draw() -> void:
	for i in CELLS:
		var middle := Vector2((i + 0.5) * STEP - SPAN * 0.5, 0.0)
		var cell := Rect2(middle - CELL * 0.5, CELL)
		_fill(cell, 1.0, Color(Optics.INK.lerp(Optics.ENERGY, 0.38), 0.70))
		_fill(cell, _share(_afterglow, i), Color(Optics.LIGHT, 0.55))
		var lit := _share(_level, i)
		Optics.glow(self, middle, CELL.x * 1.3, Color(Optics.ENERGY, 0.30 * lit))
		_fill(cell, lit, Optics.ENERGY)
	var bolt := Transform2D(0.0, Vector2(-SPAN * 0.5 - 15.0, 0.0))
	Optics.glow(self, bolt.origin, 24.0, Color(Optics.ENERGY, 0.35 * _level))
	draw_colored_polygon(bolt * PackedVector2Array(BOLT), Optics.ENERGY.lerp(Optics.LIGHT, 0.35))
	Optics.write(self, Vector2(0.0, 23.0), "ENERGY", 12, Color(Optics.LIGHT, 0.6), Optics.Align.CENTER)


func _share(level: float, cell: int) -> float:
	return clampf(level * CELLS - cell, 0.0, 1.0)


func _fill(cell: Rect2, share: float, color: Color) -> void:
	_bead.bg_color = color
	draw_style_box(_bead, Rect2(cell.position, Vector2(cell.size.x * share, cell.size.y)))
