extends SceneTree

func _init() -> void:
	var sim = ClassDB.instantiate("PrimordialSim")
	sim.call("reset", 1234, 1)
	sim.call("add_player", 1, false, 1)
	sim.call("add_player", 2, false, 1)
	sim.call("add_player", 3, false, 2)

	var t0 := Time.get_ticks_usec()
	for _i in range(120):
		sim.call("step_sim", 1.0 / 60.0)
	var elapsed_ms := float(Time.get_ticks_usec() - t0) / 1000.0

	var bought: bool = sim.call("buy_organ", 1, 0, 0.0)
	var snap: PackedByteArray = sim.call("encode_snapshot")
	var client = ClassDB.instantiate("PrimordialSim")
	var ok: bool = client.call("apply_snapshot", snap)

	var plankton: PackedFloat32Array = sim.call("get_plankton_buffer", 0.0)
	var players: PackedFloat32Array = client.call("get_players_flat")
	var served: PackedFloat32Array = sim.call("get_creature_flat", 1)
	var received: PackedFloat32Array = client.call("get_creature_flat", 1)
	var flow: PackedByteArray = sim.call("get_fluid_velocities")
	var drift := 0.0
	for i in range(CreatureVisual.HEADER, served.size()):
		drift = maxf(drift, absf(served[i] - received[i]))

	print("E2E_SIM_CHECK ok=%s bought=%s elapsed_120ticks_ms=%.2f snap_bytes=%d plankton=%d synced_players=%d body_floats=%d/%d shape_error=%.4f" % [
		ok, bought, elapsed_ms, snap.size(), plankton.size() / Ocean.INSTANCE_STRIDE, players.size() / 20, received.size(), served.size(), drift,
	])

	var pass_all := (
		ok and bought
		and plankton.size() / Ocean.INSTANCE_STRIDE >= 60
		and players.size() / 20 == 3
		and served.size() == CreatureVisual.TAIL_BASE + CreatureVisual.TAIL_STRIDE
		and received.size() == served.size() and drift < 0.05
		and flow.size() == Ocean.FLOW_SIZE * Ocean.FLOW_SIZE * 8
	)
	sim.free()
	client.free()
	quit(0 if pass_all else 1)
