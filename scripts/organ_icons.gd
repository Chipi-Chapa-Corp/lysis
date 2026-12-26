extends Node
class_name OrganIcons

enum Glyph { GIGANTISM = 14, BERSERK, LEECH, FEATHERWEIGHT, HELIX, MOUSE_RIGHT }

const PIXELS := 256
const LENS := 24.0
const SHOWN_MOUNT := -0.62
const FACING := Vector3(0.0, 0.80, 0.60)
const SHOWN_REACH: Dictionary[CreatureVisual.Organ, float] = {CreatureVisual.Organ.ARMOR: 0.10, CreatureVisual.Organ.FLAGELLUM: 1.05, CreatureVisual.Organ.LIMB: 0.60}
const SHOWN_FROM: Dictionary[CreatureVisual.Organ, float] = {CreatureVisual.Organ.ARMOR: 5.4, CreatureVisual.Organ.FLAGELLUM: 7.0, CreatureVisual.Organ.LIMB: 4.5}
const USUAL_REACH := 0.36
const USUAL_FROM := 2.35

const FRAME := """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><g fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round">%s</g></svg>"""
const FLESH := """fill="#fff" fill-opacity=".35" """
const SOLID := """fill="#fff" stroke="none" """
const SHAPES: Dictionary[Glyph, String] = {
	Glyph.GIGANTISM: """<circle {flesh} cx="32" cy="32" r="22"/><circle {solid} cx="32" cy="32" r="8"/>""",
	Glyph.BERSERK: """<path {flesh} d="M32 3 L38 21 L55 11 L46 28 L62 35 L45 39 L51 57 L36 46 L27 61 L25 44 L7 51 L18 36 L2 27 L20 24 L14 8 L29 19 Z"/>""",
	Glyph.LEECH: """<path {flesh} d="M32 3 C43 20 53 30 53 41 A21 21 0 0 1 11 41 C11 30 21 20 32 3 Z"/><circle {solid} cx="32" cy="42" r="7"/>""",
	Glyph.FEATHERWEIGHT: """<path {flesh} d="M13 50 C15 26 32 9 57 6 C56 30 42 49 21 50"/><path d="M6 60 C18 44 28 32 44 19"/>""",
	Glyph.HELIX: """<path d="M18 3 C18 19 46 19 46 32 C46 45 18 45 18 61" stroke-width="7"/><path d="M46 3 C46 19 18 19 18 32 C18 45 46 45 46 61" stroke-width="7" stroke-opacity=".6"/>""",
	Glyph.MOUSE_RIGHT: """<path {solid} d="M32 7 V28 H47 V22 A15 15 0 0 0 32 7 Z"/><rect {flesh} x="17" y="7" width="30" height="50" rx="15"/>""",
}

static var _developed: Dictionary[int, ImageTexture] = {}

var _views: Array[SubViewport] = []


func _ready() -> void:
	for kind: CreatureVisual.Organ in CreatureVisual.Organ.values():
		_views.append(_portrait(kind))


func _exit_tree() -> void:
	_developed.clear()


func animate(running: bool) -> void:
	for view in _views:
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS if running else SubViewport.UPDATE_DISABLED


func portrait(shape: int) -> Texture2D:
	return _views[shape].get_texture() if shape < _views.size() else glyph(shape)


static func glyph(shape: int) -> Texture2D:
	if not _developed.has(shape):
		var image := Image.new()
		image.load_svg_from_string(FRAME % SHAPES[shape].format({"flesh": FLESH, "solid": SOLID}), PIXELS / 64.0)
		image.generate_mipmaps()
		_developed[shape] = ImageTexture.create_from_image(image)
	return _developed[shape]


func _portrait(kind: CreatureVisual.Organ) -> SubViewport:
	var view := SubViewport.new()
	view.size = Vector2i.ONE * PIXELS
	view.own_world_3d = true
	view.transparent_bg = true
	view.render_target_update_mode = SubViewport.UPDATE_ONCE
	add_child(view)

	var mount := -PI * 0.5 if kind == CreatureVisual.Organ.ARMOR else SHOWN_MOUNT
	var specimen := CreatureVisual.new()
	specimen.solo = true
	specimen.dry = true
	specimen.setup(0, 0.2)
	view.add_child(specimen)
	specimen.sync_state(CreatureVisual.still_life(kind, mount), CreatureVisual.still_organ(kind, mount), 1.0, 0.0, CreatureVisual.GROWTH_SECONDS)

	var reach: float = SHOWN_REACH.get(kind, USUAL_REACH)
	var at := CreatureVisual.rest_outline(mount) + CreatureVisual.rest_normal(mount) * reach
	var target := Vector3(at.x, 0.0, at.y)
	var camera := Camera3D.new()
	camera.fov = LENS
	view.add_child(camera)
	camera.position = target + FACING * SHOWN_FROM.get(kind, USUAL_FROM)
	camera.look_at(target)
	return view
