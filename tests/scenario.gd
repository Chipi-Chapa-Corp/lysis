extends SceneTree

const FRAMES := {"stretched": 60, "round": 60, "grown": 60, "tongue": 13, "drinking": 45, "shock": 4, "dying": 26, "dissolved": 60, "upwelling": 50, "bitten": 40, "healing": 640, "sealed": 1150, "bleeding": 110, "terrain": 40, "waves": 30, "editor": 50, "offer": 40, "flail": 40, "matriarch": 50, "dynamo": 50, "maw": 50}

var _world: Node3D
var _sim: Node
var _queue: Array = FRAMES.keys()
var _wait := 0


func _initialize() -> void:
	if not OS.get_cmdline_user_args().is_empty():
		_queue = Array(OS.get_cmdline_user_args())
	_stage()


func _stage() -> void:
	if _world != null:
		_world.queue_free()
	_world = load("res://scenes/world/scene.tscn").instantiate()
	root.add_child(_world)
	_wait = 0


func _prepare() -> void:
	_sim = _world.get("_sim")
	_sim.call("reset", 5, 0)
	_sim.call("stage_calm")
	_sim.call("add_player", 1, false, 1)
	var shot: String = _queue[0]
	match shot:
		"stretched":
			_sim.call("shape_body", 1, 1.32)
		"round":
			_sim.call("shape_body", 1, 0.78)
			_sim.call("grant_organ", 1, CreatureVisual.Organ.ARMOR, 1.5)
		"grown":
			_sim.call("stage_player", 1, Vector2.ZERO, 0.0, 9.0, 1.0)
		"bitten", "healing", "sealed", "bleeding":
			_sim.call("stage_wound", 1, 1.35, 1.0)
		"terrain":
			_sim.call("stage_obstacle", 0, Vector2(6.5, -2.0), 3.4)
			_sim.call("stage_obstacle", 0, Vector2(-8.0, 5.0), 2.6)
			_sim.call("stage_obstacle", 1, Vector2(-3.5, -4.0), 1.6)
			_sim.call("stage_obstacle", 1, Vector2(2.8, 4.6), 1.9)
			_sim.call("stage_obstacle", 2, Vector2(-9.0, -5.0), 5.0)
			_sim.call("add_player", 2, false, 2)
			_sim.call("stage_player", 2, Vector2(-8.0, -4.5), 0.3, 1.0, 1.0)
		"editor", "offer":
			_sim.call("stage_organs", 1, PackedFloat32Array([4, 1, 1.9, 1, 0, 5, 2, 0.9, 1, 0.6, 6, 1, 1.4, 1, 0, 2, 1, PI, 1, 0, 0, 2, 0.0, 1, 0.8, 13, 1, -1.7, 1, 0]))
			_sim.call("stage_offer", 1, 10)
		"flail":
			_sim.call("stage_organs", 1, PackedFloat32Array([8, 2, 0.45, 1, 0, 0, 2, 0.45, 1, 0, 2, 1, PI, 1, 0, 6, 1, -0.9, 1, 0]))
			_sim.call("add_player", 2, false, 2)
			_sim.call("stage_player", 2, Vector2(3.5, 3.0), 2.3, 1.0, 1.0)
		"matriarch", "dynamo", "maw":
			_sim.call("stage_boss", ["matriarch", "dynamo", "maw"].find(shot), Vector2(8.0, 1.0))
		"upwelling":
			_sim.call("stage_player", 1, _sim.call("get_upwellings")[0], 0.4, 1.0, 1.0)
		_:
			_sim.call("grant_organ", 1, CreatureVisual.Organ.SUCKER, 1.4)
			_sim.call("grant_organ", 1, CreatureVisual.Organ.SHOCK, -0.9)
			_sim.call("add_player", 2, false, 2)
			_sim.call("stage_player", 2, Vector2(0.8, 5.2), 0.3, 1.0, 1.0)


func _process(_delta: float) -> bool:
	_wait += 1
	if _wait == 2:
		_prepare()
	if _wait < 3:
		return false
	var shot: String = _queue[0]
	var step := _wait - 3
	if shot in ["dying", "dissolved"] and step == 2:
		_sim.call("stage_player", 2, Vector2(0.8, 5.2), 0.3, 1.0, 0.0)
	if shot in ["tongue", "drinking"] and step == 1:
		var key := InputEventKey.new()
		key.keycode = KEY_F
		key.pressed = true
		Input.parse_input_event(key)
	if shot == "editor" and step == 1:
		_world.set("_cocoon_open", true)
	if shot == "waves" and step in [4, 12, 18, 24]:
		_sim.call("stage_wave", [4, 12, 18, 24].find(step), Vector2([-6.0, 6.0, -5.0, 6.0][[4, 12, 18, 24].find(step)], [-3.0, -3.0, 4.0, 4.0][[4, 12, 18, 24].find(step)]))
	if shot == "bleeding":
		Input.action_press("move_forward")
	if shot == "shock" and step == 1:
		_sim.call("set_player_input", 1, Vector2.ZERO, Vector2.ZERO, 2, 0)
		_sim.call("step_sim", 1.0 / 60.0)
	if step == FRAMES[shot]:
		root.get_texture().get_image().save_png("user://scene_%s.png" % shot)
		_queue.pop_front()
		Input.action_release("move_forward")
		if _queue.is_empty():
			quit()
			return true
		_stage()
	return false
