extends Node3D

const EXACT_IN_FLOAT32 := 0xFFFFFF
const STAGED_STRIDE := 5
const EARSHOT := 24.0
const SOLID_HIT := 0.7
const LIGHT_HITSTOP := 0.0333
const HITSTOP_PER_STRENGTH := 0.078
const HITSTOP_LIMIT := 0.1333
const PERSONAL_SPACE := 3.4
const DUEL_REACH := 14.0
const KILL_VIEW := 12.0
const KILL_TEMPO := 0.22
const FINISHER_TEMPO := 0.12
const HEAVY_PIERCE := 1.0
const HEAVY_PIERCE_TEMPO := 0.72
const TEMPO_RECOVERY := 1.1
const KILL_ZOOM := 0.22
const SPILL_SECONDS := 0.045
const LEAK_PUFFS := 13.0
const LEAK_PUFFS_PER_SPEED := 9.0
const PREY_JUICE: Array[Color] = [
	Color(0.20, 0.55, 0.08), Color(0.42, 0.50, 0.08), Color(0.60, 0.46, 0.26), Color(0.85, 0.14, 0.08), Color(0.78, 0.42, 0.14),
]
const FOAM := Color(0.8, 1.0, 1.0)
const VENOM := Color(0.62, 0.18, 0.95)

const SPARK := Color(0.66, 0.52, 1.0)
const EMBER := Color(1.0, 0.45, 0.12)
const SILT := Color(0.40, 0.29, 0.16)
const PEBBLE := Color(0.46, 0.42, 0.34)
const GLASS := Color(0.80, 0.70, 0.42)
const ONE_SHOT := Press.MITOSIS | Press.TETHER | Press.CHIRP | Press.ABSORB
const DUEL := 3
const MUTED_IN_DUEL: Array[Key] = [KEY_TAB, KEY_C, KEY_Q, KEY_E, KEY_M, KEY_G]

enum Debris { GOO, BUBBLE, SHARD, ICHOR }
enum Press { JET = 1, SHOCK = 2, BOMB = 4, MITOSIS = 8, TETHER = 16, COCOON = 32, CHIRP = 64, PARRY = 128, INHALE = 256, ABSORB = 512, FREE_MOVE = 1024 }

var _sim: Node
var _till: Node
var _ocean: Ocean
var _lightning: Lightning
var _sfx: SfxSynth
var _hud: Hud
var _demo: DemoDriver = null
var _cells: Dictionary[int, CreatureVisual] = {}

var _local_peer_id: int = 1
var _cocoon_open: bool = false
var _bout: PackedInt32Array
var _bout_draft_open: bool = false
var _depth_delta_queued: int = 0
var _queued: int = 0
var _snap_timer: float = 0.0
var _input_timer: float = 0.0
var _bubble_timer: float = 0.0
var _spill_timer: float = 0.0
var _unsent: PackedFloat32Array
var _inbox: PackedFloat32Array
var _freeze: int = 0
var _tempo: float = 1.0
var _local_pos: Vector3 = Vector3.ZERO
var _aim_world: Vector3 = Vector3.ZERO


func _ready() -> void:
	_local_peer_id = _seat(multiplayer.get_unique_id()) if multiplayer.has_multiplayer_peer() else 1

	_sim = ClassDB.instantiate("PrimordialSim")
	add_child(_sim)
	_sim.call("reset", 0x50120D1A, NetworkManager.selected_game_mode)

	_ocean = Ocean.new()
	add_child(_ocean)
	_ocean.open_upwellings(_sim.call("get_upwellings"))
	_lightning = Lightning.new()
	add_child(_lightning)
	_sfx = SfxSynth.new()
	add_child(_sfx)

	var canvas := CanvasLayer.new()
	add_child(canvas)
	_hud = Hud.new()
	_hud.camera_ref = _ocean.camera
	_hud.arsenal.current_at = _ocean.current_at
	_hud.workshop.organ_purchase_requested.connect(_on_organ_purchase_requested)
	_hud.workshop.organ_move_requested.connect(_on_organ_move_requested)
	_hud.workshop.organ_remove_requested.connect(_on_organ_remove_requested)
	_hud.workshop.shape_requested.connect(_on_shape_requested)
	_hud.workshop.bout_graft_requested.connect(_on_bout_graft_requested)
	_hud.workshop.quote = _quote
	_open_till()
	canvas.add_child(_hud)

	if (OS.get_cmdline_args() + OS.get_cmdline_user_args()).has("--demo"):
		_demo = DemoDriver.new()
		add_child(_demo)

	if _is_authoritative():
		_sim.call("add_player", _local_peer_id, false, 1)
		if multiplayer.has_multiplayer_peer():
			var idx := 1
			for pid in multiplayer.get_peers():
				var team := (idx % 2) + 1 if NetworkManager.selected_game_mode == 1 else (1 if NetworkManager.selected_game_mode == 2 else idx + 1)
				_sim.call("add_player", _seat(pid), false, team)
				idx += 1
		if NetworkManager.is_solo_session or multiplayer.get_peers().is_empty():
			_sim.call("ensure_solo_rivals", 1 if _dueling() else 3)

		NetworkManager.player_joined.connect(_on_player_joined)
		NetworkManager.player_left.connect(_on_player_left)


func _open_till() -> void:
	_till = ClassDB.instantiate("PrimordialSim")
	add_child(_till)
	_till.call("add_player", _local_peer_id, false, 1)
	_till.call("stage_organs", _local_peer_id, PackedFloat32Array())
	_hud.workshop.bare_prices = _till.call("get_prices", _local_peer_id)


func _quote(kind: int, mounts: Array[float]) -> Array[float]:
	var organs: PackedFloat32Array = _sim.call("get_player_organs_flat", _local_peer_id)
	var staged := PackedFloat32Array()
	for o in range(0, organs.size(), CreatureVisual.ORGAN_STRIDE):
		staged.append_array(organs.slice(o, o + STAGED_STRIDE))
	_till.call("stage_organs", _local_peer_id, staged)
	var discount: float = _sim.call("price_at", _local_peer_id, kind, mounts[0]) / _till.call("price_at", _local_peer_id, kind, mounts[0])
	var costs: Array[float] = []
	for mount in mounts:
		costs.append(roundf(_till.call("price_at", _local_peer_id, kind, mount) * discount))
		_till.call("grant_organ", _local_peer_id, kind, mount)
	return costs


func _seat(network_id: int) -> int:
	return network_id & EXACT_IN_FLOAT32


func _is_authoritative() -> bool:
	return NetworkManager.is_solo_session or not multiplayer.has_multiplayer_peer() or multiplayer.is_server()


func _alone() -> bool:
	return NetworkManager.is_solo_session or not multiplayer.has_multiplayer_peer() or multiplayer.get_peers().is_empty()


func _dueling() -> bool:
	return NetworkManager.selected_game_mode == DUEL


func _on_player_joined(peer_id: int) -> void:
	if not _is_authoritative():
		return
	var team := 1 if NetworkManager.selected_game_mode == 2 else ((peer_id % 2) + 1)
	_sim.call("add_player", _seat(peer_id), false, team)


func _on_player_left(peer_id: int) -> void:
	if not _is_authoritative():
		return
	_sim.call("remove_player", _seat(peer_id))


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		if _cocoon_open:
			_cocoon_open = false
		else:
			NetworkManager.leave_lobby()
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT and event.pressed and _dueling():
		_queued |= Press.PARRY
	elif event is InputEventKey and event.pressed and not event.echo and not (_dueling() and event.keycode in MUTED_IN_DUEL):
		match event.keycode:
			KEY_R:
				if _dueling() and _is_authoritative():
					_rematch()
			KEY_Q:
				_queue_depth(-1)
			KEY_E:
				_queue_depth(1)
			KEY_M:
				_queued |= Press.MITOSIS
			KEY_F:
				_queued |= Press.TETHER
			KEY_TAB, KEY_C:
				_cocoon_open = not _cocoon_open
			KEY_V:
				_queued |= Press.CHIRP
			KEY_G:
				_queued |= Press.ABSORB
			KEY_S:
				if _cocoon_open:
					_hud.workshop.symmetry_enabled = not _hud.workshop.symmetry_enabled
			KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8:
				if _cocoon_open:
					var kind: int = int(event.keycode) - int(KEY_1)
					_hud.workshop.held_kind = kind


func _read_bout() -> void:
	_bout = _sim.call("get_bout_state") if _dueling() else PackedInt32Array()
	_bout_draft_open = _bout.size() >= 7 and _bout[2] == _local_peer_id


func _rematch() -> void:
	_read_bout()
	_sim.call("reset_bout" if _bout[6] != 0 or Input.is_key_pressed(KEY_SHIFT) else "reset_duel_round")
	_resume_tempo()


func _resume_tempo() -> void:
	_freeze = 0
	_tempo = 1.0


func _on_bout_graft_requested(offer_idx: int, angle_offset: float) -> void:
	if _sim.call("apply_bout_graft", _local_peer_id, offer_idx, angle_offset):
		_sfx.play_sfx("pickup", -4.0)
		_bout_draft_open = false
		_resume_tempo()


func _queue_depth(delta: int) -> void:
	_depth_delta_queued = delta
	_hud.seek_upwelling()


func _on_shape_requested(stretch: float) -> void:
	if _is_authoritative():
		_sim.call("shape_body", _local_peer_id, stretch)
	else:
		_rpc_request_shape.rpc_id(1, stretch)


@rpc("any_peer", "reliable")
func _rpc_request_shape(stretch: float) -> void:
	if _is_authoritative():
		_sim.call("shape_body", _seat(multiplayer.get_remote_sender_id()), stretch)


func _on_organ_purchase_requested(organ_kind: int, angle_offset: float) -> void:
	if _is_authoritative():
		if _sim.call("buy_organ", _local_peer_id, organ_kind, angle_offset):
			_sfx.play_sfx("pickup", -5.0)
	else:
		_rpc_request_buy_organ.rpc_id(1, organ_kind, angle_offset)


func _on_organ_move_requested(slot_idx: int, new_angle: float) -> void:
	if _is_authoritative():
		_sim.call("move_organ", _local_peer_id, slot_idx, new_angle)
	else:
		_rpc_request_move_organ.rpc_id(1, slot_idx, new_angle)


func _on_organ_remove_requested(slot_idx: int) -> void:
	if _is_authoritative():
		if _sim.call("remove_organ", _local_peer_id, slot_idx):
			_sfx.play_sfx("crack", -12.0)
	else:
		_rpc_request_remove_organ.rpc_id(1, slot_idx)


@rpc("any_peer", "reliable")
func _rpc_request_buy_organ(organ_kind: int, angle_offset: float) -> void:
	if not _is_authoritative():
		return
	var sender := _seat(multiplayer.get_remote_sender_id())
	_sim.call("buy_organ", sender, organ_kind, angle_offset)


@rpc("any_peer", "reliable")
func _rpc_request_move_organ(slot_idx: int, new_angle: float) -> void:
	if not _is_authoritative():
		return
	var sender := _seat(multiplayer.get_remote_sender_id())
	_sim.call("move_organ", sender, slot_idx, new_angle)


@rpc("any_peer", "reliable")
func _rpc_request_remove_organ(slot_idx: int) -> void:
	if not _is_authoritative():
		return
	var sender := _seat(multiplayer.get_remote_sender_id())
	_sim.call("remove_organ", sender, slot_idx)


@rpc("any_peer", "unreliable_ordered")
func _rpc_client_input(stroke: Vector2, aim: Vector2, buttons: int, dive: int) -> void:
	if not _is_authoritative():
		return
	_sim.call("set_player_input", _seat(multiplayer.get_remote_sender_id()), stroke, aim, buttons, dive)


@rpc("authority", "unreliable_ordered")
func _rpc_snapshot(bytes: PackedByteArray, events_flat: PackedFloat32Array) -> void:
	if _is_authoritative():
		return
	_sim.call("apply_snapshot", bytes)
	_inbox.append_array(events_flat)


func _held_buttons() -> int:
	var dueling := _dueling()
	var shift := Input.is_key_pressed(KEY_SHIFT)
	var held := {
		Press.JET: Input.is_action_pressed("jump"),
		Press.SHOCK: Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT),
		Press.BOMB: Input.is_key_pressed(KEY_E) if dueling else Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT),
		Press.CHIRP: dueling and Input.is_key_pressed(KEY_Q),
		Press.PARRY: shift and not dueling,
		Press.INHALE: shift if dueling else Input.is_key_pressed(KEY_R),
		Press.FREE_MOVE: true,
	}
	return held.keys().filter(func(b: int) -> bool: return held[b]).reduce(func(sum: int, b: int) -> int: return sum | b, 0)


func _physics_process(delta: float) -> void:
	_update_aim_world()
	_read_bout()

	var stroke := Vector2.ZERO if _cocoon_open else Input.get_vector("move_left", "move_right", "move_forward", "move_backward")
	var buttons := _queued | (Press.COCOON if _cocoon_open else _held_buttons())
	var dive := _depth_delta_queued
	_depth_delta_queued = 0
	_queued = 0

	if _demo:
		var act := _demo.act(delta, _sim, _local_peer_id)
		stroke = act.stroke
		_aim_world = Vector3(act.aim.x, _local_pos.y, act.aim.y)
		buttons = act.buttons
		dive = act.dive
		_cocoon_open = buttons & Press.COCOON != 0
	if _bout_draft_open:
		stroke = Vector2.ZERO
		buttons = 0
	var aim := Vector2(_aim_world.x, _aim_world.z)

	if _is_authoritative():
		_sim.call("set_player_input", _local_peer_id, stroke, aim, buttons, dive)
		if _bout_draft_open or (_cocoon_open and _alone()):
			_sim.call("settle", _local_peer_id, delta)
		elif _freeze > 0:
			_freeze -= 1
		else:
			_tempo = minf(1.0, _tempo + delta * TEMPO_RECOVERY * _tempo * 2.0)
			_ocean.zoom = 1.0 - KILL_ZOOM * (1.0 - _tempo)
			_sim.call("step_sim", delta * _tempo)
		var events: PackedFloat32Array = _sim.call("drain_events_flat")
		_inbox.append_array(events)

		if not NetworkManager.is_solo_session and multiplayer.has_multiplayer_peer() and not multiplayer.get_peers().is_empty():
			_unsent.append_array(events)
			_snap_timer += delta
			if _snap_timer >= 0.05:
				_snap_timer = 0.0
				var snap: PackedByteArray = _sim.call("encode_snapshot")
				_rpc_snapshot.rpc(snap, _unsent)
				_unsent.clear()
	else:
		_input_timer += delta
		if _input_timer >= 0.033 or dive != 0 or buttons & ONE_SHOT != 0:
			_input_timer = 0.0
			_rpc_client_input.rpc_id(1, stroke, aim, buttons, dive)
		_sim.call("predict", delta)


func _process(delta: float) -> void:
	_read_bout()
	var ahead := 0.0 if _cocoon_open or _bout_draft_open or _freeze > 0 else Engine.get_physics_interpolation_fraction() * _tempo / Engine.physics_ticks_per_second
	_sync_players(ahead, delta)
	_handle_events(_inbox)
	_inbox.clear()
	_ocean.sync_state(_sim, ahead, delta)
	_lightning.sync_state(_sim.call("get_arcs_flat"), _ocean.camera.position, delta)

	var meta: PackedFloat32Array = _sim.call("get_match_meta")
	_ocean.set_arena(meta[2], meta[4], 1.0 if int(meta[1]) == 2 else 0.0)
	_hud.phase = int(meta[1])
	_hud.winner_peer = int(meta[3])


func _update_aim_world() -> void:
	var mouse := get_viewport().get_mouse_position()
	var origin := _ocean.camera.project_ray_origin(mouse)
	var ray := _ocean.camera.project_ray_normal(mouse)
	_aim_world = origin + ray * ((_local_pos.y - origin.y) / ray.y)


func _sync_players(ahead: float, delta: float) -> void:
	var flat: PackedFloat32Array = _sim.call("get_players_flat")
	var seen: Dictionary[int, bool] = {}
	_bubble_timer += delta
	var bubble_now := _bubble_timer > 0.02
	if bubble_now:
		_bubble_timer = 0.0
	_spill_timer += delta
	var spill_now := _spill_timer > SPILL_SECONDS
	if spill_now:
		_spill_timer = 0.0
	for i in range(0, flat.size(), 20):
		var pid := int(flat[i])
		var alive := flat[i + 3] > 0.5
		var health := clampf(flat[i + 12] / maxf(1.0, flat[i + 13]), 0.0, 1.0)
		var organs: PackedFloat32Array = _sim.call("get_player_organs_flat", pid)
		seen[pid] = true
		var body: PackedFloat32Array = _sim.call("get_creature_flat", pid)
		var cell := _cell_for(pid, int(body[30]))
		cell.dissolve(alive, delta)
		if cell.visible:
			var states: PackedFloat32Array = _sim.call("get_combat_states", pid)
			cell.set_combat_states(states[0], states[1], states[2], states[3], states[4])
			cell.sync_state(body, organs, health, ahead if alive else 0.0, delta)
			cell.apply_wounds(_sim.call("get_wounds_buffer", pid))
			if bubble_now and alive and body[10] > 0.5:
				_vent_bubbles(cell, organs)
			_leak(cell, delta)
			if spill_now and not alive:
				_spill(cell)
		if pid == _local_peer_id:
			if alive:
				_local_pos = cell.position
			_ocean.follow(_local_pos, cell.velocity if alive else Vector2.ZERO, cell.size, cell.sight, _cocoon_open or _bout_draft_open, delta)
			_ocean.welcome(cell.in_upwelling and (cell.can_rise or cell.can_sink))
			_hud.upwelling = _ocean.nearest_upwelling(_local_pos).position
			_hud.sync_genome(_sim.call("get_genome", pid), _sim.call("get_prices", pid))
			_hud.sync_local(cell, body, organs, alive, health, flat[i + 14], flat[i + 15], flat[i + 16], 0.0 if _dueling() else flat[i + 19], _cocoon_open, delta)
			_hud.sync_bout(_bout, organs, _dueling())
			if _dueling():
				_hud.workshop.sync_bout_draft(cell, organs, _bout.slice(3, 6) if _bout_draft_open else PackedInt32Array(), _bout_draft_open)
		elif alive and not cell.hidden and cell.position.distance_to(_local_pos) < Arsenal.SIGHTED:
			_hud.arsenal.sight(cell)
	for pid: int in _cells.keys():
		if not seen.has(pid):
			_cells[pid].queue_free()
			_cells.erase(pid)


func _cell_for(pid: int, boss: int) -> CreatureVisual:
	if not _cells.has(pid):
		var cell := CreatureVisual.new()
		var coat := 1 + CreatureVisual.RIVAL_COATS + boss if boss >= 0 else 1 + absi(pid) % CreatureVisual.RIVAL_COATS
		cell.boss = boss
		cell.setup(0 if pid == _local_peer_id else coat, fposmod(pid * 0.618, 1.0))
		add_child(cell)
		_cells[pid] = cell
	return _cells[pid]


func _vent_bubbles(cell: CreatureVisual, organs: PackedFloat32Array) -> void:
	for o in range(0, organs.size(), CreatureVisual.ORGAN_STRIDE):
		if int(organs[o]) == CreatureVisual.Organ.JET:
			var nozzle := cell.perimeter_world(organs[o + 2], 0.5)
			var out := cell.outward(organs[o + 2])
			_sim.call("burst", Debris.BUBBLE, 3, nozzle, cell.velocity + out * 13.0, 2.2, 0.085, FOAM)


func _leak(cell: CreatureVisual, delta: float) -> void:
	cell.seep += (LEAK_PUFFS + cell.speed * LEAK_PUFFS_PER_SPEED) * delta
	var puffs := int(cell.seep)
	cell.seep -= puffs
	for i in CreatureVisual.NODES:
		var open := cell.holes[i].x
		if open <= cell.holes[i - 1].x or open < cell.holes[(i + 1) % CreatureVisual.NODES].x:
			continue
		var mount := i * TAU / CreatureVisual.NODES
		var mouth := cell.perimeter_world(mount, -0.16 * open)
		for k in puffs:
			var behind := cell.velocity * (delta * (k + randf()) / puffs)
			_sim.call("burst", Debris.ICHOR, 1, mouth - Vector3(behind.x, 0.0, behind.y), cell.velocity * 0.4 + cell.outward(mount), 0.10, 0.08 + 0.12 * open, cell.plasma_color())
	for k in puffs:
		var i := randi() % CreatureVisual.GASHES
		if randf() < cell.gashes[i].w * cell.weeping:
			_sim.call("burst", Debris.ICHOR, 1, cell.gash_mouth(i), cell.velocity * 0.4, 0.35, 0.11, cell.plasma_color())
			_sim.call("burst", Debris.GOO, 1, cell.gash_mouth(i), cell.velocity * 0.4, 0.9, 0.045, cell.plasma_color())


func _spill(cell: CreatureVisual) -> void:
	for at in cell.lysis_front():
		_sim.call("burst", Debris.ICHOR, 3, at, Vector2.ZERO, 1.1, 0.22, cell.plasma_color())
		_sim.call("burst", Debris.GOO, 1, at, Vector2.ZERO, 1.6, 0.07, cell.plasma_color())
		_sim.call("burst", Debris.BUBBLE, 1, at, Vector2.ZERO, 0.8, 0.06, FOAM)


func _strike(at: Vector3, strength: float) -> void:
	var away := Vector2(_local_pos.x - at.x, _local_pos.z - at.z)
	_ocean.jolt(0.95 * clampf(strength, 0.35, 1.8) * (1.0 - clampf(away.length() / EARSHOT, 0.0, 1.0)))
	if away.length() < (DUEL_REACH if _dueling() else PERSONAL_SPACE):
		_ocean.punch(away.normalized() * strength * 17.0)
		if _alone():
			var hitstop := LIGHT_HITSTOP if strength < SOLID_HIT else minf(HITSTOP_LIMIT, HITSTOP_PER_STRENGTH * strength)
			_freeze = maxi(_freeze, roundi(hitstop * Engine.physics_ticks_per_second))


func _nearest_cell(at: Vector3) -> CreatureVisual:
	var best := _cells[_local_peer_id]
	for cell: CreatureVisual in _cells.values():
		if cell.visible and cell.position.distance_squared_to(at) < best.position.distance_squared_to(at):
			best = cell
	return best


func _splash(kind: Debris, count: int, at: Vector3, spread: float, radius: float, color: Color) -> void:
	_sim.call("burst", kind, count, at, Vector2.ZERO, spread, radius, color)


func _erupt(at: Vector3) -> void:
	for tier in 5:
		var ring := at + Vector3(0.0, tier * 0.9 - 2.2, 0.0)
		var flare := 1.6 + tier * 1.3
		_splash(Debris.ICHOR, 12, ring, flare * 1.7, 0.75, SILT)
		_splash(Debris.BUBBLE, 16, ring, flare, 0.17, FOAM)
		_splash(Debris.SHARD, 5, ring, flare * 2.4, 0.20, PEBBLE)


func _handle_events(flat: PackedFloat32Array) -> void:
	for i in range(0, flat.size(), 6):
		var at := Vector3(flat[i + 1], flat[i + 2], flat[i + 3])
		var strength := clampf(flat[i + 4], 0.2, 2.0)
		var distance := at.distance_to(_local_pos)
		var near := distance < EARSHOT
		match int(flat[i]):
			1:
				_splash(Debris.BUBBLE, 5, at, 2.5, 0.06, FOAM)
				if near:
					_sfx.play_sfx("shock", -10.0)
					_ocean.jolt(0.35)
			2:
				if near:
					_sfx.play_sfx("acid", -12.0)
			3, 13:
				var owner := _nearest_cell(at)
				_splash(Debris.SHARD, 16, at, 7.0, 0.22, owner.membrane_color())
				_splash(Debris.GOO, 8, at, 4.0, 0.17, owner.plasma_color())
				_strike(at, 1.2)
				if near:
					_sfx.play_sfx("crack", -2.0)
			4:
				_splash(Debris.BUBBLE, 8, at, 2.2, 0.08, FOAM)
				if distance < 9.0 and not _dueling():
					_sfx.play_sfx("jet", -15.0)
			5:
				if int(flat[i + 5]) == _local_peer_id:
					_sfx.play_sfx("depth", -9.0)
			6:
				if distance < 7.0:
					_sfx.play_sfx("pickup", -12.0)
			7:
				_splash(Debris.GOO, 14, at, 3.0, 0.14, _nearest_cell(at).plasma_color())
				if near:
					_sfx.play_sfx("mitosis", -11.0)
			8:
				if distance < 9.0:
					_sfx.play_sfx("chirp", -11.0)
			10:
				var dead := _cells[int(flat[i + 4])]
				_splash(Debris.ICHOR, 18, at, 3.0, 0.30, dead.plasma_color())
				_splash(Debris.GOO, 9, at, 5.5, 0.11, dead.plasma_color())
				_splash(Debris.SHARD, 22, at, 6.0, 0.16, dead.membrane_color())
				_splash(Debris.BUBBLE, 34, at, 5.0, 0.12, FOAM)
				_strike(at, 1.6)
				if _alone() and distance < KILL_VIEW:
					_tempo = FINISHER_TEMPO if flat[i + 5] > 1.5 else KILL_TEMPO
				if near:
					_sfx.play_sfx("burst", -2.0)
					_ocean.jolt(1.0)
			11:
				_splash(Debris.BUBBLE, 5, at, 1.8, 0.05, FOAM)
				if near:
					_sfx.play_sfx("bite" if flat[i + 4] > 0.5 else "crack", -13.0)
			18:
				if near:
					_sfx.play_sfx("gulp", -11.0)
			12:
				_splash(Debris.SHARD, int(8.0 + 14.0 * strength), at, 3.0 + 4.0 * strength, 0.10, _nearest_cell(at).membrane_color())
				_splash(Debris.BUBBLE, 6, at, 3.0, 0.05, FOAM)
				_strike(at, 0.7 * strength)
				if near:
					_sfx.play_sfx("crack", -11.0 + 4.0 * strength)
			14:
				var bleeding := _nearest_cell(at)
				var force := clampf(flat[i + 4] / 18.0, 0.35, 1.6)
				var heavy := force >= HEAVY_PIERCE
				var spray := Vector2.from_angle(flat[i + 5]) * 9.5 * force
				for cell: CreatureVisual in _cells.values():
					if cell.position.distance_to(at) < PERSONAL_SPACE:
						cell.bite()
				_sim.call("burst", Debris.GOO, int(7.0 + 9.0 * force), at, bleeding.velocity * 0.5 + spray, 2.4, 0.09 + 0.04 * force, bleeding.plasma_color().darkened(0.15))
				_sim.call("burst", Debris.SHARD, int(5.0 * force), at, spray, 2.4, 0.09, bleeding.membrane_color())
				_splash(Debris.BUBBLE, 8, at, 3.0, 0.06, FOAM)
				_strike(at, force)
				if heavy and _alone() and distance < KILL_VIEW:
					_tempo = minf(_tempo, HEAVY_PIERCE_TEMPO)
				if near:
					_sfx.play_sfx("bite", -3.0 + 3.5 * force if heavy else -8.0 + 5.0 * force)
					if heavy:
						_sfx.play_sfx("crack", -7.0 + 3.0 * force)
			15:
				_splash(Debris.BUBBLE, 12, at, 2.0, 0.07, FOAM)
				var eater := int(flat[i + 4])
				_cells[eater].bite()
				if eater == _local_peer_id:
					_sfx.play_sfx("gulp", -8.0)
					_ocean.jolt(0.22)
				elif distance < 9.0:
					_sfx.play_sfx("gulp", -19.0)
			16:
				var juice := PREY_JUICE[int(flat[i + 5])]
				_cells[int(flat[i + 4])].bite()
				_splash(Debris.GOO, 12, at, 3.5, 0.11, juice)
				if near:
					_sfx.play_sfx("bite", -14.0)
				if int(flat[i + 4]) == _local_peer_id:
					_ocean.jolt(0.30)
			17:
				_splash(Debris.GOO, 34, at, 5.5, 0.17, PREY_JUICE[int(flat[i + 5])])
				_splash(Debris.BUBBLE, 14, at, 3.5, 0.07, FOAM)
				_strike(at, 0.35)
				if near:
					_sfx.play_sfx("burst", -11.0)
			19:
				var wake := Vector2.from_angle(flat[i + 4])
				_sim.call("burst", Debris.BUBBLE, 26, at, wake * 12.0, 3.2, 0.12, FOAM)
				if near:
					_sfx.play_sfx("dash", -9.0)
				if int(flat[i + 5]) == _local_peer_id:
					_ocean.punch(wake * -5.0)
			20:
				_splash(Debris.SHARD, 24, at, 8.0, 0.09, FOAM)
				_strike(at, 1.1)
				if near:
					_sfx.play_sfx("parry", -1.0)
			21:
				_splash(Debris.BUBBLE, int(24.0 + 40.0 * strength), at, 6.0 + 7.0 * strength, 0.12, FOAM)
				_strike(at, 0.5 + 0.7 * strength)
				if near:
					_sfx.play_sfx("blast", -5.0)
			22:
				_splash(Debris.BUBBLE, 40, at, 9.0, 0.10, SPARK)
				_strike(at, 1.5)
				if int(flat[i + 5]) == _local_peer_id:
					_hud.arsenal.burn_cloud(_cells[_local_peer_id])
				if near:
					_sfx.play_sfx("storm", -2.0)
			23:
				_splash(Debris.SHARD, 24, at, 9.0, 0.12, EMBER)
				_splash(Debris.GOO, 26, at, 7.0, 0.14, _nearest_cell(at).plasma_color())
				_strike(at, 1.4)
				if near:
					_sfx.play_sfx("burst", -5.0)
			24:
				if near:
					_sfx.play_sfx("dart", -14.0)
			25:
				_splash(Debris.SHARD, 5, at, 4.0, 0.06, GLASS)
				if near:
					_sfx.play_sfx("crack", -15.0)
			26:
				_splash(Debris.BUBBLE, 30, at, 4.0, 0.10, EMBER)
				_cells[int(flat[i + 4])].bloom()
				if int(flat[i + 4]) == _local_peer_id:
					_sfx.play_sfx("mutate", -6.0)
			27:
				if int(flat[i + 4]) == _local_peer_id:
					_sfx.play_sfx("offer", -10.0)
			28:
				var bruised := _nearest_cell(at)
				var weight := clampf(flat[i + 4] / 12.0, 0.3, 1.4)
				_sim.call("burst", Debris.GOO, int(10.0 + 16.0 * weight), at, Vector2.from_angle(flat[i + 5]) * 5.0, 3.5, 0.13, bruised.plasma_color())
				_splash(Debris.BUBBLE, 8, at, 4.0, 0.07, FOAM)
				_strike(at, weight)
				if near:
					_sfx.play_sfx("punch", -7.0 + 4.0 * weight)
			29:
				_splash(Debris.SHARD, 54, at, 8.0, 0.24, GLASS)
				_splash(Debris.GOO, 14, at, 4.0, 0.16, PREY_JUICE[4])
				_strike(at, 0.9)
				if near:
					_sfx.play_sfx("shatter", -4.0)
			30:
				_hud.announce(Lexicon.HAPPENINGS[int(flat[i + 4])])
				_sfx.play_sfx("happening", -9.0)
			31:
				if int(flat[i + 4]) < Lexicon.BOSSES.size():
					_hud.announce(Lexicon.BOSSES[int(flat[i + 4])])
				_sfx.play_sfx("boss", -5.0)
			33:
				_splash(Debris.BUBBLE, 36, at, 7.0, 0.10, EMBER)
				_splash(Debris.SHARD, 16, at, 9.0, 0.10, FOAM)
				_strike(at, 1.2)
				if near:
					_sfx.play_sfx("storm", -8.0)
					_sfx.play_sfx("gulp", -3.0)
			34:
				_sim.call("burst", Debris.ICHOR, 12, at - Vector3(0.0, 1.0, 0.0), Vector2.ZERO, 1.2, 0.35, SILT)
				_splash(Debris.BUBBLE, 18, at - Vector3(0.0, 2.0, 0.0), 1.4, 0.07, FOAM)
				if near:
					_sfx.play_sfx("jet", -13.0)
			35:
				_erupt(at)
				_strike(at, 0.9)
				if near:
					_sfx.play_sfx("blast", -4.0)
			32:
				if near:
					_sfx.play_sfx("bite", -16.0)
