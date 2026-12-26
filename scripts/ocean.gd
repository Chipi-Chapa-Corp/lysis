extends Node3D
class_name Ocean

const NOISE_SIZE := 64
const STARTING_SIZE := 1.29
const VANTAGE := Vector3(0.0, 0.80, 0.60)
const FLOW_SIZE := 192
const FLOW_EXTENT := 72.0
const PLUME_SIZE := 256
const PLUME_HALF_EXTENT := 26.0
const PLUME_THICKNESS := 1.5
const SEABED_DEPTH := -14.5
const PLANKTON_CAPACITY := 820
const MOTE_CAPACITY := 2600
const DEBRIS_CAPACITY := 1000
const OBSTACLE_CAPACITY := 64
const WAVE_CAPACITY := 32
const INSTANCE_STRIDE := 20
const UPWELLING_RADIUS := 2.8

var camera: Camera3D
var focus: Vector3 = Vector3.ZERO

var _seabed: ShaderMaterial
var _current: MeshInstance3D
var _plume: MeshInstance3D
var _flow: ImageTexture
var _flow_field := Image.create_empty(FLOW_SIZE, FLOW_SIZE, false, Image.FORMAT_RGF)
var _plume_field := Image.create_empty(PLUME_SIZE, PLUME_SIZE, false, Image.FORMAT_RG8)
var _density: ImageTexture
var _motes: MultiMesh
var _plankton: MultiMesh
var _debris: MultiMesh
var _ichor: MultiMesh
var _obstacles: MultiMesh
var _mats: MultiMesh
var _waves: MultiMesh
var _holes: MultiMesh
var zoom: float = 1.0
var _torn: TornOrgans
var _upwellings: Array[MeshInstance3D] = []
var _shake: float = 0.0
var _recoil: Vector3 = Vector3.ZERO
var _recoil_speed: Vector3 = Vector3.ZERO
var _distance: float = 21.0
var _flow_timer: float = 1.0


func _ready() -> void:
	RenderingServer.global_shader_parameter_set("ocean_noise", _bake_noise())
	_flow = ImageTexture.create_from_image(_flow_field)
	_density = ImageTexture.create_from_image(Image.create_empty(PLUME_SIZE, PLUME_SIZE, false, Image.FORMAT_RG8))
	_build_environment()
	_build_water()
	_build_drifters()
	camera = Camera3D.new()
	camera.fov = 34.0
	camera.near = 0.5
	camera.far = 160.0
	add_child(camera)
	camera.current = true
	camera.look_at_from_position(focus + VANTAGE * _distance, focus)


static func _bake_noise() -> ImageTexture3D:
	var fbm := FastNoiseLite.new()
	fbm.noise_type = FastNoiseLite.TYPE_PERLIN
	fbm.frequency = 0.06
	fbm.fractal_octaves = 4
	var cell := FastNoiseLite.new()
	cell.noise_type = FastNoiseLite.TYPE_CELLULAR
	cell.frequency = 0.11
	cell.fractal_type = FastNoiseLite.FRACTAL_NONE
	cell.cellular_return_type = FastNoiseLite.RETURN_DISTANCE
	var soft := fbm.get_seamless_image_3d(NOISE_SIZE, NOISE_SIZE, NOISE_SIZE)
	var hard := cell.get_seamless_image_3d(NOISE_SIZE, NOISE_SIZE, NOISE_SIZE)
	var layers: Array[Image] = []
	for z in NOISE_SIZE:
		var a := soft[z].get_data()
		var b := hard[z].get_data()
		var both := PackedByteArray()
		both.resize(a.size() * 2)
		for i in a.size():
			both[i * 2] = a[i]
			both[i * 2 + 1] = b[i]
		layers.append(Image.create_from_data(NOISE_SIZE, NOISE_SIZE, false, Image.FORMAT_RG8, both))
	var texture := ImageTexture3D.new()
	texture.create(Image.FORMAT_RG8, NOISE_SIZE, NOISE_SIZE, NOISE_SIZE, false, layers)
	return texture


func _build_environment() -> void:
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.02, 0.13, 0.17)
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.tonemap_exposure = 1.25
	env.tonemap_white = 7.0
	env.glow_enabled = true
	env.glow_intensity = 0.55
	env.glow_bloom = 0.02
	env.glow_hdr_threshold = 1.1
	env.glow_blend_mode = Environment.GLOW_BLEND_MODE_ADDITIVE
	var holder := WorldEnvironment.new()
	holder.environment = env
	add_child(holder)


static func _material(path: String, priority: int = 0) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = load(path)
	material.render_priority = priority
	return material


func _place(mesh: Mesh, material: Material) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	add_child(node)
	return node


func _build_water() -> void:
	var ground := PlaneMesh.new()
	ground.size = Vector2(190.0, 190.0)
	ground.subdivide_width = 112
	ground.subdivide_depth = 112
	_seabed = _material("res://shaders/seabed.gdshader")
	_place(ground, _seabed).position.y = SEABED_DEPTH

	var sheet := PlaneMesh.new()
	sheet.size = Vector2(64.0, 64.0)
	var current := _material("res://shaders/current.gdshader", -1)
	current.set_shader_parameter("velocity", _flow)
	_current = _place(sheet, current)

	var slab := PlaneMesh.new()
	slab.size = Vector2.ONE * PLUME_HALF_EXTENT * 2.0
	slab.center_offset.y = PLUME_THICKNESS
	var plume := _material("res://shaders/plume.gdshader", 3)
	plume.set_shader_parameter("density", _density)
	plume.set_shader_parameter("velocity", _flow)
	_plume = _place(slab, plume)
	_plume.visible = false

	var quad := QuadMesh.new()
	quad.size = Vector2(2.0, 2.0)
	var shafts := _place(quad, _material("res://shaders/shafts.gdshader", 4))
	shafts.extra_cull_margin = 16384.0


func _build_drifters() -> void:
	var speck := PlaneMesh.new()
	speck.size = Vector2(2.0, 2.0)
	_motes = _swarm(speck, _material("res://shaders/mote.gdshader", 1), MOTE_CAPACITY, false, MOTE_CAPACITY)
	var box := BoxMesh.new()
	box.size = Vector3.ONE * 2.0
	_plankton = _swarm(box, _material("res://shaders/plankton.gdshader"), PLANKTON_CAPACITY, true, 256)
	_obstacles = _swarm(box, _material("res://shaders/obstacle.gdshader"), OBSTACLE_CAPACITY, true, 32)
	var canopy := PlaneMesh.new()
	canopy.size = Vector2.ONE * 2.6
	_mats = _swarm(canopy, _material("res://shaders/mat.gdshader", 2), OBSTACLE_CAPACITY, true, 16)
	_waves = _swarm(speck, _material("res://shaders/wave.gdshader", 4), WAVE_CAPACITY, true, 16)
	_holes = _swarm(speck, _material("res://shaders/hole.gdshader", 5), WAVE_CAPACITY, true, 16)
	var blob := SphereMesh.new()
	blob.radius = 1.0
	blob.height = 2.0
	blob.radial_segments = 12
	blob.rings = 6
	_debris = _swarm(blob, _material("res://shaders/debris.gdshader", 2), DEBRIS_CAPACITY, true, 128)
	_ichor = _swarm(speck, _material("res://shaders/ichor.gdshader", 1), DEBRIS_CAPACITY, true, 128)
	_torn = TornOrgans.new()
	add_child(_torn)


func open_upwellings(spots: PackedVector2Array) -> void:
	var column := CylinderMesh.new()
	column.top_radius = UPWELLING_RADIUS
	column.bottom_radius = UPWELLING_RADIUS * 0.8
	column.height = 30.0
	column.radial_segments = 24
	column.rings = 12
	column.cap_top = false
	column.cap_bottom = false
	for at in spots:
		var funnel := _place(column, _material("res://shaders/upwelling.gdshader", 1))
		funnel.position = Vector3(at.x, 0.5, at.y)
		_upwellings.append(funnel)


func nearest_upwelling(to: Vector3) -> MeshInstance3D:
	var flat_distance := func(m: MeshInstance3D) -> float: return Vector2(m.position.x - to.x, m.position.z - to.z).length()
	return _upwellings.reduce(func(a: MeshInstance3D, b: MeshInstance3D) -> MeshInstance3D: return a if flat_distance.call(a) < flat_distance.call(b) else b)


func welcome(ready: bool) -> void:
	var here := nearest_upwelling(focus)
	for funnel in _upwellings:
		funnel.material_override.set_shader_parameter("ready", 1.0 if ready and funnel == here else 0.0)


func _swarm(mesh: Mesh, material: Material, capacity: int, tinted: bool, initial: int = 32) -> MultiMesh:
	var swarm := MultiMesh.new()
	swarm.transform_format = MultiMesh.TRANSFORM_3D
	swarm.use_colors = tinted
	swarm.use_custom_data = true
	swarm.mesh = mesh
	swarm.instance_count = mini(initial, capacity)
	swarm.visible_instance_count = 0
	swarm.custom_aabb = AABB(Vector3(-90, -30, -90), Vector3(180, 60, 180))
	var node := MultiMeshInstance3D.new()
	node.multimesh = swarm
	node.material_override = material
	add_child(node)
	return swarm


func _fill(swarm: MultiMesh, buffer: PackedFloat32Array, capacity: int) -> void:
	var stride := INSTANCE_STRIDE if swarm.use_colors else INSTANCE_STRIDE - 4
	var count := mini(buffer.size() / stride, capacity)
	if count == 0:
		if swarm.visible_instance_count != 0:
			swarm.visible_instance_count = 0
		return
	if count > swarm.instance_count:
		swarm.instance_count = mini(maxi(count, swarm.instance_count * 2), capacity)
	swarm.visible_instance_count = count
	var target := swarm.instance_count * stride
	if buffer.size() != target:
		buffer.resize(target)
	swarm.buffer = buffer


func sync_state(sim: Node, ahead: float, delta: float) -> void:
	var at := Vector2(focus.x, focus.z)
	RenderingServer.global_shader_parameter_set("ocean_focus", Vector4(focus.x, focus.y, focus.z, 0.0))
	sim.call("step_drift", at, delta)
	_fill(_motes, sim.call("get_motes_buffer"), MOTE_CAPACITY)
	_fill(_plankton, sim.call("get_plankton_buffer", ahead), PLANKTON_CAPACITY)
	_fill(_obstacles, sim.call("get_obstacles_buffer", false, ahead), OBSTACLE_CAPACITY)
	_fill(_mats, sim.call("get_obstacles_buffer", true, ahead), OBSTACLE_CAPACITY)
	_fill(_waves, sim.call("get_waves_buffer"), WAVE_CAPACITY)
	_fill(_holes, sim.call("get_holes_buffer"), WAVE_CAPACITY)
	_fill(_debris, sim.call("get_debris_buffer", false), DEBRIS_CAPACITY)
	_fill(_ichor, sim.call("get_debris_buffer", true), DEBRIS_CAPACITY)
	_torn.sync_state(sim.call("get_genes_flat", ahead), delta)
	_flow_timer += delta
	if _flow_timer >= 0.016:
		_flow_timer = 0.0
		_flow_field.set_data(FLOW_SIZE, FLOW_SIZE, false, Image.FORMAT_RGF, sim.call("get_fluid_velocities"))
		_flow.update(_flow_field)
	_current.position = Vector3(focus.x, focus.y - 0.9, focus.z)
	_plume.visible = sim.call("has_plume")
	if _plume.visible:
		_plume.position = focus
		_plume_field.set_data(PLUME_SIZE, PLUME_SIZE, false, Image.FORMAT_RG8, sim.call("get_plume", at, focus.y))
		_density.update(_plume_field)


func current_at(place: Vector2) -> Vector2:
	var cell := Vector2i((place / FLOW_EXTENT + Vector2.ONE) * 0.5 * FLOW_SIZE).clampi(0, FLOW_SIZE - 1)
	var pull := _flow_field.get_pixelv(cell)
	return Vector2(pull.r, pull.g)


func set_arena(radius: float, shore: float, drying: float) -> void:
	_seabed.set_shader_parameter("arena_radius", radius)
	_seabed.set_shader_parameter("shore_radius", shore)
	_seabed.set_shader_parameter("drying", drying)


func jolt(strength: float) -> void:
	_shake = maxf(_shake, strength)


func punch(push: Vector2) -> void:
	_recoil_speed += Vector3(push.x, 0.0, push.y)


func follow(target: Vector3, velocity: Vector2, size: float, sight: float, close_up: bool, delta: float) -> void:
	var lead := Vector3(velocity.x, 0.0, velocity.y) * (0.0 if close_up else 0.28)
	var bulk := maxf(size / STARTING_SIZE, 0.8)
	var wanted := 10.5 * bulk if close_up else 20.5 * (0.45 + 0.55 * bulk) * (1.0 + 0.10 * minf(sight, 3.0)) + minf(velocity.length() * 0.32, 5.0)
	_distance = lerpf(_distance, wanted, 1.0 - exp(-delta * (5.0 if close_up else 1.6)))
	if focus.distance_to(target) > 25.0:
		focus = target
	focus = focus.lerp(target + lead, 1.0 - exp(-delta * 6.5))
	_shake = maxf(0.0, _shake - delta * 2.4)
	var tremor := Vector3(randf_range(-1.0, 1.0), 0.0, randf_range(-1.0, 1.0)) * _shake * _shake * 0.5
	_recoil_speed += (_recoil * -240.0 - _recoil_speed * 16.0) * delta
	_recoil += _recoil_speed * delta
	var shift := (Vector3(-0.2, 0.0, 0.0) if close_up else Vector3.ZERO) + _recoil
	camera.position = focus + shift + VANTAGE * _distance * zoom + tremor
	camera.look_at(focus + shift + tremor, Vector3.UP)
