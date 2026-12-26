extends Control

const SPECIMEN := [[CreatureVisual.Organ.ARMOR, 1.45], [CreatureVisual.Organ.ARMOR, -1.45], [CreatureVisual.Organ.TOXIN, -2.5], [CreatureVisual.Organ.JET, 2.6]]
const SPECIMEN_PEER := 1
const MARGIN := 120.0
const LOCKUP_TOP := -270.0
const PLAY_TOP := 84.0
const PLAY_POINTS := 56
const APERTURE := 0.46
const CENTER := Vector2(0.715, 0.5)
const BESIDE := Vector3(-2.95, 0.0, 0.0)
const DISTANCE := 1.5
const FOLLOWING := 6.5

var _sim: Node
var _ocean: Ocean
var _specimen: CreatureVisual
var _iris := ShaderMaterial.new()


func _ready() -> void:
	_build_aquarium()
	_build_iris()
	_build_menu()
	Optics.aim_with_droplet()


func _build_aquarium() -> void:
	_sim = ClassDB.instantiate("PrimordialSim")
	add_child(_sim)
	_sim.call("reset", 777, 0)
	_sim.call("add_player", SPECIMEN_PEER, true, 1)
	for organ in SPECIMEN:
		_sim.call("grant_organ", SPECIMEN_PEER, organ[0], organ[1])
	_ocean = Ocean.new()
	_ocean.zoom = DISTANCE
	add_child(_ocean)
	_specimen = CreatureVisual.new()
	_specimen.setup(0, 0.37)
	add_child(_specimen)


func _build_iris() -> void:
	var glass := ColorRect.new()
	glass.set_anchors_preset(Control.PRESET_FULL_RECT)
	glass.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_iris.shader = preload("res://shaders/iris.gdshader")
	glass.material = _iris
	add_child(glass)


func _build_menu() -> void:
	var lockup := Lockup.new()
	lockup.set_anchors_preset(Control.PRESET_CENTER_LEFT)
	lockup.position = Vector2(MARGIN - Lockup.ORIGIN.x, LOCKUP_TOP)
	add_child(lockup)

	var play := MenuEntry.create("Play", PLAY_POINTS, NetworkManager.start_solo)
	play.set_anchors_preset(Control.PRESET_CENTER_LEFT)
	play.position = Vector2(MARGIN, PLAY_TOP)
	add_child(play)
	play.grab_focus()


func _physics_process(delta: float) -> void:
	_sim.call("step_sim", delta)
	_sim.call("drain_events_flat")


func _process(delta: float) -> void:
	var ahead := Engine.get_physics_interpolation_fraction() / Engine.physics_ticks_per_second
	var organs: PackedFloat32Array = _sim.call("get_player_organs_flat", SPECIMEN_PEER)
	_specimen.sync_state(_sim.call("get_creature_flat", SPECIMEN_PEER), organs, 1.0, ahead, delta)
	var lag := Vector3(_specimen.velocity.x, 0.0, _specimen.velocity.y) / FOLLOWING
	_ocean.follow(_specimen.position + BESIDE + lag, _specimen.velocity, Ocean.STARTING_SIZE, 0.0, true, delta)
	_ocean.sync_state(_sim, ahead, delta)
	_iris.set_shader_parameter("frame", size)
	_iris.set_shader_parameter("center", size * CENTER)
	_iris.set_shader_parameter("aperture", size.y * APERTURE)
