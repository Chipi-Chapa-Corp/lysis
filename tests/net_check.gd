extends SceneTree

const CLIENT_SECONDS := 9.0
const HOST_SECONDS := 14.0

var _world: Node3D
var _host := false
var _age := 0.0
var _outfitted := false
var _moved := 0.0
var _seen: Dictionary[int, bool] = {}
var _start := Vector2.INF


func _initialize() -> void:
	_host = OS.get_cmdline_user_args().has("host")
	_open.call_deferred()


func _open() -> void:
	var network := root.get_node("NetworkManager")
	if _host:
		network.call("create_lobby")
	else:
		network.call("join_address", "127.0.0.1")


func _process(delta: float) -> bool:
	_world = current_scene as Node3D
	if _world == null:
		return false
	_age += delta
	var sim: Node = _world.get("_sim")
	var me: int = _world.get("_local_peer_id")
	if not _host:
		Input.action_press("move_forward")
		if fmod(_age, 3.0) < 0.5:
			Input.action_press("jump")
		else:
			Input.action_release("jump")
	elif not _outfitted and not _world.multiplayer.get_peers().is_empty():
		_outfitted = true
		for peer in _world.multiplayer.get_peers():
			var seat: int = _world.call("_seat", peer)
			sim.call("grant_organ", seat, CreatureVisual.Organ.LIMB, 0.7)
			sim.call("grant_organ", seat, CreatureVisual.Organ.JET, PI - 0.5)
	var flat: PackedFloat32Array = sim.call("get_players_flat")
	for i in range(0, flat.size(), 20):
		_seen[int(flat[i])] = true
		if int(flat[i]) == me:
			var at := Vector2(flat[i + 4], flat[i + 6])
			_start = at if _start == Vector2.INF else _start
			_moved = maxf(_moved, at.distance_to(_start))
	if _age > (HOST_SECONDS if _host else CLIENT_SECONDS):
		var organs: PackedFloat32Array = sim.call("get_player_organs_flat", me)
		print("NET_CHECK %s cells=%d organs=%d moved=%.1f obstacles=%d" % ["host" if _host else "client", _seen.size(), organs.size() / CreatureVisual.ORGAN_STRIDE, _moved, sim.call("get_obstacles_buffer", false, 0.0).size()])
		quit()
		return true
	return false
