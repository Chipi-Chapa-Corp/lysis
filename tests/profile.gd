extends SceneTree

const CREW: Array[String] = ["Harpooner", "Live wire", "Flail knight", "Viper", "Whirlpool", "Stormcaller"]
const KELP: Array[Vector3] = [Vector3(-3.0, 2.0, 4.2), Vector3(7.0, -4.0, 3.6), Vector3(4.0, 8.0, 4.0)]
const SEED := 11
const ORGANS := 6
const MASS := 2.0
const FRAMES := 720

var _into: String
var _hush: PackedStringArray
var _world: Node3D
var _frame := 0
var _last := 0
var _rows := PackedStringArray(["frame,wall,gpu,draw,process,physics,pipelines"])
var _process_probe := Stopwatch.new()


class Stopwatch extends Node:
	var opened := 0
	var process := 0
	var physics := 0

	func guard(world: Node) -> void:
		world.add_child(self)
		for edge: int in [-1000, 1000]:
			var post := Post.new()
			post.watch = self
			post.closing = edge > 0
			post.process_priority = edge
			post.process_physics_priority = edge
			world.add_child(post)


class Post extends Node:
	var watch: Stopwatch
	var closing: bool

	func _process(_delta: float) -> void:
		if closing:
			watch.process = Time.get_ticks_usec() - watch.opened
		else:
			watch.opened = Time.get_ticks_usec()

	func _physics_process(_delta: float) -> void:
		if closing:
			watch.physics += Time.get_ticks_usec() - watch.opened
		else:
			watch.opened = Time.get_ticks_usec()


func _initialize() -> void:
	_into = OS.get_cmdline_user_args()[0]
	_hush = OS.get_cmdline_user_args().slice(1)
	RenderingServer.viewport_set_measure_render_time(root.get_viewport_rid(), true)
	_world = load("res://scenes/world/scene.tscn").instantiate()
	root.add_child(_world)


func _open_fight() -> void:
	var sim: Node = _world.get("_sim")
	sim.call("reset", SEED, 0)
	var names: PackedStringArray = sim.call("get_build_names")
	for i in CREW.size():
		var peer := 1 if i == 0 else -i
		var at := Vector2.ZERO if i == 0 else Vector2.from_angle(TAU * i / (CREW.size() - 1)) * 7.0
		sim.call("add_player", peer, i > 0, i + 1)
		sim.call("stage_build", peer, names.find(CREW[i]), ORGANS)
		sim.call("stage_autopilot", peer, 0.8)
		sim.call("stage_player", peer, at, at.angle() + PI, MASS, 1.0)
	for mat in KELP:
		sim.call("stage_obstacle", 2, Vector2(mat.x, mat.y), mat.z)
	_process_probe.guard(_world)


func _silence() -> void:
	var ocean: Ocean = _world.get("_ocean")
	for part in _hush:
		match part:
			"cells":
				for cell: CreatureVisual in _world.get("_cells").values():
					cell.process_mode = Node.PROCESS_MODE_DISABLED
					cell.get_children().map(func(skin: Node3D) -> void: skin.hide())
			"hull":
				for cell: CreatureVisual in _world.get("_cells").values():
					cell.get("_hull").hide()
			"aura":
				for cell: CreatureVisual in _world.get("_cells").values():
					cell.get("_aura").scale = Vector3.ONE * 0.001
			"cilia":
				for cell: CreatureVisual in _world.get("_cells").values():
					cell.get_child(1).hide()
			"hud":
				_world.get("_hud").hide()
			_:
				for child in ocean.get_children():
					var mesh := child as GeometryInstance3D
					if mesh != null and mesh.material_override.shader.resource_path.get_file().get_basename() == part:
						mesh.hide()


func _process(_delta: float) -> bool:
	_frame += 1
	if _frame == 2:
		_open_fight()
	if _frame > 3:
		_silence()
		var now := Time.get_ticks_usec()
		var screen := root.get_viewport_rid()
		_rows.append("%d,%.3f,%.3f,%.3f,%.3f,%.3f,%d" % [
			_frame, (now - _last) / 1000.0, RenderingServer.viewport_get_measured_render_time_gpu(screen),
			RenderingServer.viewport_get_measured_render_time_cpu(screen) + RenderingServer.get_frame_setup_time_cpu(),
			_process_probe.process / 1000.0, _process_probe.physics / 1000.0,
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW),
		])
		_process_probe.physics = 0
		if _frame % 120 == 0:
			root.get_texture().get_image().save_png("%s_%d.png" % [_into, _frame])
	_last = Time.get_ticks_usec()
	if _frame < FRAMES:
		return false
	var out := FileAccess.open(_into + ".csv", FileAccess.WRITE)
	out.store_string("\n".join(_rows))
	quit()
	return true
