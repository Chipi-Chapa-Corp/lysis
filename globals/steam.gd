extends Node
class_name SteamBackend

signal lobby_created(error)
signal lobby_joined(error)
signal lobby_match_list_updated(lobbies: Array)
signal join_requested(lobby_id: int)

const MAX_MEMBERS: int = 6
const STEAM_RESULT_OK: int = 1
const LOBBY_APP_KEY: String = "lysis_arena"

var current_lobby_id: int = 0

var _ready_ok: bool = false
var _peer: MultiplayerPeer
var _steam: Object
var _joining := false


func is_ready() -> bool:
	return _ready_ok


func create_lobby() -> void:
	if not _require_ready(lobby_created):
		return
	leave_lobby()
	_steam.call("createLobby", 2, MAX_MEMBERS)


func join_lobby(lobby_id: int) -> void:
	if not _require_ready(lobby_joined):
		return
	leave_lobby()
	_joining = true
	_steam.call("joinLobby", lobby_id)


func leave_lobby() -> void:
	_joining = false

	if current_lobby_id != 0 and _steam:
		_steam.call("leaveLobby", current_lobby_id)
		current_lobby_id = 0

	if _peer:
		_peer.close()
		_peer = null

	if multiplayer.multiplayer_peer is not OfflineMultiplayerPeer:
		multiplayer.multiplayer_peer = OfflineMultiplayerPeer.new()


func refresh_lobby_list() -> void:
	if not _ready_ok:
		return
	_steam.call("addRequestLobbyListDistanceFilter", 3)
	_steam.call("addRequestLobbyListStringFilter", "_app_id", LOBBY_APP_KEY, 0)
	_steam.call("requestLobbyList")


func _ready() -> void:
	set_process(false)

	if not Engine.has_singleton("Steam") or not ClassDB.class_exists("SteamMultiplayerPeer"):
		return

	_steam = Engine.get_singleton("Steam")
	if not _init_steam():
		push_error("Error: Failed to initialize Steam. Is Steam app running and logged in?")
		return

	_steam.connect("lobby_created", _on_lobby_created)
	_steam.connect("lobby_joined", _on_lobby_joined)
	_steam.connect("lobby_match_list", _on_lobby_match_list)
	_steam.connect("join_requested", _on_join_requested)
	multiplayer.connected_to_server.connect(_on_connected_to_server)
	multiplayer.connection_failed.connect(_on_connection_failed)

	set_process(true)
	_ready_ok = true


func _process(_delta: float) -> void:
	if _steam:
		_steam.call("run_callbacks")


func _init_steam() -> bool:
	var result = _steam.call("steamInit")
	if result is bool:
		return result
	return int(_steam.call("getSteamID")) != 0


func _require_ready(result_signal: Signal) -> bool:
	if _ready_ok:
		return true
	result_signal.emit("Steam is not available. Launch with --dev or start Steam.")
	return false


func _on_lobby_created(lobby_connect: int, lobby_id: int) -> void:
	if lobby_connect != STEAM_RESULT_OK:
		lobby_created.emit("Failed to create lobby: %s" % lobby_connect)
		return

	current_lobby_id = lobby_id
	_steam.call("setLobbyJoinable", lobby_id, true)
	_steam.call("setLobbyData", lobby_id, "_app_id", LOBBY_APP_KEY)
	_steam.call("setLobbyData", lobby_id, "name", "LYSIS")
	_steam.call("setLobbyData", lobby_id, "state", "waiting")

	_peer = ClassDB.instantiate("SteamMultiplayerPeer")
	var err: Error = _peer.call("create_host", 0)
	if err != OK:
		leave_lobby()
		lobby_created.emit("Failed to start hosting: %s" % error_string(err))
		return

	multiplayer.multiplayer_peer = _peer
	lobby_created.emit(null)


func _on_lobby_match_list(lobby_ids: Array) -> void:
	var list = lobby_ids.map(
		func(lobby_id: int):
			return {
				"id": lobby_id,
				"name": _steam.call("getLobbyData", lobby_id, "name"),
				"state": _steam.call("getLobbyData", lobby_id, "state"),
				"num_members": _steam.call("getNumLobbyMembers", lobby_id),
			}
	)
	lobby_match_list_updated.emit(list)


func _on_lobby_joined(lobby_id: int, _permissions: int, _locked: bool, response: int) -> void:
	var owner_id: int = _steam.call("getLobbyOwner", lobby_id)
	if owner_id == int(_steam.call("getSteamID")) or not _joining:
		return

	if response != 1:
		_joining = false
		refresh_lobby_list()
		lobby_joined.emit("Failed to join lobby (%d)." % response)
		return

	current_lobby_id = lobby_id
	_peer = ClassDB.instantiate("SteamMultiplayerPeer")
	var err: Error = _peer.call("create_client", owner_id, 0)
	if err != OK:
		leave_lobby()
		lobby_joined.emit("Failed to connect to the host: %s" % error_string(err))
		return

	multiplayer.multiplayer_peer = _peer


func _on_connected_to_server() -> void:
	if not _joining:
		return
	_joining = false
	lobby_joined.emit(null)


func _on_connection_failed() -> void:
	if not _joining:
		return
	leave_lobby()
	lobby_joined.emit("Could not reach the host.")


func _on_join_requested(lobby_id: int, _friend_id: int) -> void:
	join_requested.emit(lobby_id)
