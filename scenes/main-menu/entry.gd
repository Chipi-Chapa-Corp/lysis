extends Button
class_name MenuEntry

const SHIFT := 22.0

var chosen := false

var _lit := 0.0


static func create(label: String, points: int, action: Callable) -> MenuEntry:
	var entry := MenuEntry.new()
	entry.text = label
	entry.add_theme_font_size_override("font_size", points)
	entry.pressed.connect(action)
	return entry


func _ready() -> void:
	alignment = HORIZONTAL_ALIGNMENT_LEFT
	size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	mouse_default_cursor_shape = Control.CURSOR_ARROW
	mouse_entered.connect(grab_focus)
	for state in ["normal", "hover", "pressed", "focus", "hover_pressed", "disabled"]:
		add_theme_stylebox_override(state, StyleBoxEmpty.new())
	for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color", "font_disabled_color"]:
		add_theme_color_override(state, Color.TRANSPARENT)


func _process(delta: float) -> void:
	_lit = lerpf(_lit, 1.0 if has_focus() else 0.0, 1.0 - exp(-delta * 16.0))
	queue_redraw()


func _draw() -> void:
	var points := get_theme_font_size("font_size")
	var middle := size.y * 0.5
	Optics.glow(self, Vector2(size.x * 0.5 + SHIFT * _lit, middle), size.x * 0.75, Color(Optics.ENERGY, 0.10 * _lit))
	Optics.spark(self, Vector2(points * 0.12, middle + sin(Time.get_ticks_msec() * 0.0021) * points * 0.06), points * 0.24 * _lit, Color(Optics.LIGHT, _lit))
	Optics.write(self, Vector2(SHIFT * _lit, middle + points * 0.36), text, points, Color(Optics.LIGHT, 1.0 if chosen else lerpf(0.55, 1.0, _lit)))
