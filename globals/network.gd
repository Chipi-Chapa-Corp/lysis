extends Node

signal player_joined(peer_id: int)
signal player_left(peer_id: int)
signal lobby_created(error)
signal lobby_joined(error)
signal lobby_match_list_updated(lobbies: Array)
signal session_ended(reason: String)

var selected_game_mode: int = 0
var is_solo_session: bool = false

var _backend: Node
var _is_dev_mode := false
var _in_session := false
var _last_error := ""


func _ready():
	_setup_backend()

	var mp := get_tree().get_multiplayer()
	mp.peer_connected.connect(_on_peer_connected)
	mp.peer_disconnected.connect(_on_peer_disconnected)
	mp.server_disconnected.connect(_on_server_disconnected)

	_check_command_line.call_deferred()


func _on_peer_connected(id: int):
	player_joined.emit(id)


func _on_peer_disconnected(id: int):
	player_left.emit(id)


func is_host() -> bool:
	return get_tree().get_multiplayer().is_server()


func is_dev_mode() -> bool:
	return _is_dev_mode


func is_in_session() -> bool:
	return _in_session


func start_solo() -> void:
	leave_lobby()
	is_solo_session = true
	if multiplayer.multiplayer_peer is not OfflineMultiplayerPeer:
		multiplayer.multiplayer_peer = OfflineMultiplayerPeer.new()
	_in_session = true
	lobby_created.emit(null)


func create_lobby() -> void:
	leave_lobby()
	is_solo_session = false
	_backend.call("create_lobby")


func join_lobby(lobby_id: int) -> void:
	leave_lobby()
	is_solo_session = false
	_backend.call("join_lobby", lobby_id)


func join_address(address: String) -> void:
	if not _is_dev_mode:
		push_error("Direct connect is only available in dev mode.")
		return
	leave_lobby()
	is_solo_session = false
	_backend.call("join_address", address)


func leave_lobby() -> void:
	is_solo_session = false
	_backend.call("leave_lobby")
	_end_session("")


func refresh_lobby_list() -> void:
	_backend.call("refresh_lobby_list")


func is_ready() -> bool:
	return _backend.call("is_ready")


func consume_last_error() -> String:
	var error := _last_error
	_last_error = ""
	return error


func _setup_backend() -> void:
	var has_steam := Engine.has_singleton("Steam") and ClassDB.class_exists("SteamMultiplayerPeer")
	_is_dev_mode = _cmdline_args().has("--dev") or not has_steam
	_backend = LocalBackend.new() if _is_dev_mode else SteamBackend.new()

	_backend.lobby_created.connect(_on_backend_lobby_created)
	_backend.lobby_joined.connect(_on_backend_lobby_joined)
	_backend.lobby_match_list_updated.connect(_on_backend_lobby_match_list_updated)
	if _backend.has_signal("join_requested"):
		_backend.join_requested.connect(join_lobby)

	add_child(_backend)


func _cmdline_args() -> PackedStringArray:
	return OS.get_cmdline_args() + OS.get_cmdline_user_args()


func _check_command_line() -> void:
	var args := _cmdline_args()
	if args.has("--solo"):
		start_solo()
		return

	var index := args.find("+connect_lobby")
	if index == -1 or index + 1 >= args.size():
		return

	var lobby_id := args[index + 1].to_int()
	if lobby_id <= 0:
		return

	join_lobby(lobby_id)


func _end_session(reason: String) -> void:
	if not _in_session:
		return
	_in_session = false
	_last_error = reason
	session_ended.emit(reason)


func _on_server_disconnected() -> void:
	_backend.call("leave_lobby")
	_end_session("Disconnected from the host.")


func _on_backend_lobby_created(error) -> void:
	_in_session = error == null
	lobby_created.emit(error)


func _on_backend_lobby_joined(error) -> void:
	_in_session = error == null
	lobby_joined.emit(error)


func _on_backend_lobby_match_list_updated(lobbies: Array) -> void:
	lobby_match_list_updated.emit(lobbies)
