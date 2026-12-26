extends SceneTree

const O := CreatureVisual.Organ
const ARMS := [[O.SPIKE, 2, 0.0], [O.FLAGELLUM, 1, PI], [O.TOXIN, 1, 1.95], [O.SHOCK, 2, 0.55], [O.ARMOR, 1, -1.55], [O.PLASTID, 1, 1.35], [O.REFLEXOR, 1, -0.6], [O.VACUOLE, 1, -2.4]]
const FRAMES := {
	"menu": 200, "menu_multiplayer": 130, "menu_controls": 130, "hud": 40, "inhale": 50, "boss": 50, "offer": 40, "frail": 50, "storm": 200,
	"workshop": 60, "workshop_hover": 75, "workshop_graft": 75, "workshop_slot": 75, "upwelling": 60, "damage": 50, "boss_battered": 30,
	"kelp": 110, "starter": 50, "wounds": 50, "collapse": 74, "blast": 50, "workshop_vacuole": 75, "workshop_needler": 75,
}
const STAGES := [1.0, 0.65, 0.35, 0.15]
const BOSS_MASS := 6.0
const WOUNDED: Array[PackedFloat32Array] = [[], [0.9, 0.04], [0.9, 0.14, -2.2, 0.05], [0.9, 0.30, -1.9, 0.16, 2.7, 0.07]]
const RIVAL_HEALTH := {"live_finish": 0.4, "live_flail": 0.5, "live_riposte": 0.6}
const LIVES := {
	"live_riposte": ["Duelist", ["Lancer", "Hot rod"]],
	"live_flail": ["Flail knight", ["Bulldog", "Viper"]],
	"live_storm": ["Stormcaller", ["Hot rod", "Bulldog"]],
	"live_finish": ["Duelist", ["Lancer", "Hot rod"]],
	"live_ram": ["Battering ram", ["Monsoon", "Lancer"]],
	"live_harpoon": ["Harpooner", ["Hot rod", "Viper"]],
	"live_boss": ["Harpooner", ["Hot rod"]],
}
const LIVE_LIMIT := 3600
const RIPENING := 9
const LIVE_REACH := 6.0
const ORGANS := 6

var _into: String
var _queue: Array
var _world: Node
var _sim: Node
var _wait := 0
var _ripe := 0


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	_into = args[0]
	_queue = Array(args.slice(1)) if args.size() > 1 else FRAMES.keys() + LIVES.keys()
	_stage()


func _shot() -> String:
	return _queue[0].get_slice(":", 0)


func _stage() -> void:
	if _world != null:
		_world.queue_free()
	_world = load("res://scenes/main-menu/scene.tscn" if _shot().begins_with("menu") else "res://scenes/world/scene.tscn").instantiate()
	root.add_child(_world)
	_wait = 0
	_ripe = 0


func _outfit(organs: Array, peer: int = 1) -> void:
	var flat := PackedFloat32Array()
	for organ: Array in organs:
		flat.append_array([organ[0], organ[1], organ[2], 1.0, 0.3 if organ[0] == O.SPIKE else 0.0])
	_sim.call("stage_organs", peer, flat)


func _prepare() -> void:
	_sim = _world.get("_sim")
	if LIVES.has(_shot()):
		_prepare_fight(LIVES[_shot()])
		return
	_sim.call("reset", 5, 0)
	_sim.call("stage_calm")
	_sim.call("add_player", 1, false, 1)
	_outfit(ARMS)
	match _shot():
		"boss":
			_sim.call("stage_boss", 0, Vector2(8.0, 1.0))
		"upwelling":
			_sim.call("stage_player", 1, _sim.call("get_upwellings")[0], 0.4, 1.0, 1.0)
		"hud":
			pass
		"damage":
			_outfit([[O.SPIKE, 1, 0.0]])
			for i in STAGES.size():
				var peer := 2 + i * CreatureVisual.RIVAL_COATS
				_sim.call("add_player", peer, false, 2)
				_outfit([[O.SPIKE, 1, 0.0], [O.PLASTID, 1, 2.2]], peer)
		"starter", "wounds":
			_outfit([[O.SPIKE, 1, 0.0], [O.FLAGELLUM, 1, PI]])
			if _shot() == "wounds":
				for i in WOUNDED.size():
					_sim.call("add_player", 2 + i * CreatureVisual.RIVAL_COATS, false, 2)
		"kelp":
			_outfit([[O.SPIKE, 1, 0.0], [O.FLAGELLUM, 1, PI]])
			_sim.call("stage_obstacle", 2, Vector2.ZERO, 5.0)
		"boss_battered":
			_sim.call("stage_player", _sim.call("stage_boss", 0, Vector2.ZERO), Vector2(5.0, 0.5), PI, BOSS_MASS, STAGES[2])
		_:
			_sim.call("add_player", 2, false, 2)
			_sim.call("stage_player", 2, Vector2(-0.8, 2.4) if _shot() == "storm" else Vector2(5.0, -3.2), 2.3, 1.0, 0.6)
	if _shot() == "offer":
		_sim.call("stage_offer", 1, O.NEEDLER)


func _prepare_fight(cast: Array) -> void:
	_sim.call("reset", int(_queue[0].get_slice(":", 1)), 0)
	var names: PackedStringArray = _sim.call("get_build_names")
	var crew: Array = [cast[0]] + cast[1]
	for i in crew.size():
		var peer: int = 1 if i == 0 else -i
		_sim.call("add_player", peer, i > 0, i + 1)
		_sim.call("stage_build", peer, names.find(crew[i]), ORGANS)
		_sim.call("stage_autopilot", peer, 0.95 if i == 0 else 0.6)
		var at := Vector2.ZERO if i == 0 else Vector2.from_angle(TAU * i / (crew.size() - 1) + 0.4) * 9.0
		_sim.call("stage_player", peer, at, at.angle() + PI, 2.0, RIVAL_HEALTH.get(_shot(), 1.0) if i > 0 else 1.0)
	if _shot() == "live_boss":
		_sim.call("stage_boss", 0, Vector2(9.0, 3.0))


func _ember(kind: CreatureVisual.Kindling) -> float:
	return _world.get("_cells")[1].get("_embers")[kind]


func _is_ripe() -> bool:
	var cells: Dictionary[int, CreatureVisual] = _world.get("_cells")
	var me := cells[1]
	var flat: PackedFloat32Array = _sim.call("get_players_flat")
	var close := false
	var faint := false
	for i in range(0, flat.size(), 20):
		if int(flat[i]) != 1 and flat[i + 3] > 0.5 and cells[int(flat[i])].position.distance_to(me.position) < LIVE_REACH:
			close = true
			faint = faint or flat[i + 12] / flat[i + 13] < CreatureVisual.FINISHABLE
	match _shot():
		"live_riposte", "live_harpoon": return close and _ember(CreatureVisual.Kindling.STRIKE) > 0.5
		"live_flail": return close and _ember(CreatureVisual.Kindling.ARM) > 0.7
		"live_storm": return close and _ember(CreatureVisual.Kindling.STORM) > 0.5
		"live_ram": return close and _ember(CreatureVisual.Kindling.RUSH) > 0.4
		"live_finish": return faint
	return close and _wait > 400


func _hover(at: Vector2) -> void:
	var motion := InputEventMouseMotion.new()
	motion.position = at
	_world.get("_hud").workshop._gui_input(motion)


func _perform(shot: String, step: int) -> void:
	match shot:
		"menu_multiplayer", "menu_controls":
			if step == 1:
				var opener: MenuEntry = _world.get("_openers")[1 if shot == "menu_multiplayer" else 2]
				opener.grab_focus()
				opener.pressed.emit()
		"inhale":
			_press_vacuole(true)
		"collapse":
			_press_vacuole(true)
		"blast":
			_press_vacuole(step < 40)
		"wounds":
			_sim.call("stage_player", 1, Vector2(0.0, -9.0), 0.0, 1.0, 1.0)
			for i in WOUNDED.size():
				var peer := 2 + i * CreatureVisual.RIVAL_COATS
				_sim.call("stage_player", peer, Vector2(-4.8 + i * 3.2, -7.2), PI * 0.5, 1.0, 1.0)
				if step == 40:
					_world.set_process(false)
					_world.get("_cells")[peer].apply_wounds(WOUNDED[i])
		"storm":
			_press_spray(step < 30)
		"damage":
			_sim.call("stage_player", 1, Vector2.ZERO, 0.0, 1.0, 1.0)
			for i in STAGES.size():
				_sim.call("stage_player", 2 + i * CreatureVisual.RIVAL_COATS, Vector2(-4.8 + i * 3.2, 2.5), PI * 0.5, 1.0, STAGES[i])
		"frail":
			if step == 5:
				_sim.call("stage_player", 1, Vector2.ZERO, 0.0, 1.0, 0.15)
		"workshop", "workshop_hover", "workshop_graft", "workshop_slot", "workshop_vacuole", "workshop_needler":
			var workshop: Workshop = _world.get("_hud").workshop
			if step == 1:
				_world.set("_cocoon_open", true)
			if step == 45:
				match shot:
					"workshop_hover": _hover(workshop.part_center(O.SHOCK))
					"workshop_vacuole": _hover(workshop.part_center(O.VACUOLE))
					"workshop_needler": _hover(workshop.part_center(O.NEEDLER))
					"workshop_graft":
						workshop.held_kind = O.ARMOR
						_hover(Vector2(1120.0, 700.0))
					"workshop_slot": _hover(workshop._slot_position(0))


func _press_vacuole(pressed: bool) -> void:
	var key := InputEventKey.new()
	key.keycode = KEY_R
	key.pressed = pressed
	Input.parse_input_event(key)


func _press_spray(pressed: bool) -> void:
	var button := InputEventMouseButton.new()
	button.button_index = MOUSE_BUTTON_RIGHT
	button.pressed = pressed
	Input.parse_input_event(button)


func _is_developed() -> bool:
	if not LIVES.has(_shot()):
		return _wait - 3 == FRAMES[_shot()] or (_shot() == "storm" and _ember(CreatureVisual.Kindling.STORM) > 0.9)
	_ripe = _ripe + 1 if _is_ripe() or (_ripe > 0 and _shot() == "live_storm") else 0
	return _ripe > RIPENING or _wait > LIVE_LIMIT


func _process(_delta: float) -> bool:
	_wait += 1
	if not _shot().begins_with("menu") and _wait == 2:
		_prepare()
	if _wait < 4:
		return false
	_perform(_shot(), _wait - 3)
	if _is_developed():
		print("SHOT %s after %d frames%s" % [_queue[0], _wait, " (never ripe)" if _wait > LIVE_LIMIT else ""])
		root.get_texture().get_image().save_png("%s/%s.png" % [_into, _queue[0].replace(":", "_")])
		_queue.pop_front()
		_press_vacuole(false)
		if _queue.is_empty():
			quit()
			return true
		_stage()
	return false
