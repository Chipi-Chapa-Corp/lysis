extends Node
class_name SfxSynth

const SAMPLE_RATE := 22050

var _bank: Dictionary = {}
var _ambient_player: AudioStreamPlayer
var _pool: Array[AudioStreamPlayer] = []
var _pool_idx: int = 0
var _last_played: Dictionary = {}


func _ready() -> void:
	_build_bank()
	for _i in range(10):
		var p := AudioStreamPlayer.new()
		p.volume_db = -10.0
		add_child(p)
		_pool.append(p)

	_ambient_player = AudioStreamPlayer.new()
	_ambient_player.stream = _bank["ambient"]
	_ambient_player.volume_db = -11.0
	add_child(_ambient_player)
	_ambient_player.play()


func play_sfx(name: String, volume_db: float = -10.0, pitch_jitter: float = 0.08) -> void:
	if not _bank.has(name) or _pool.is_empty():
		return
	var now := Time.get_ticks_msec()
	var prev: int = _last_played.get(name, 0)
	var min_gap := 240 if (name == "pickup" or name == "jet") else 140
	if now - prev < min_gap:
		return
	_last_played[name] = now
	var p := _pool[_pool_idx % _pool.size()]
	_pool_idx += 1
	p.stream = _bank[name]
	p.volume_db = volume_db
	p.pitch_scale = 1.0 + randf_range(-pitch_jitter, pitch_jitter)
	p.play()


func _build_bank() -> void:
	_bank["ambient"] = _gen_underwater_hydrophone_loop()
	_bank["shock"] = _gen_underwater_hydro_arc()
	_bank["acid"] = _gen_submerged_acid_pop()
	_bank["crack"] = _gen_muffled_chitin_crunch()
	_bank["jet"] = _gen_water_cavitation_rush()
	_bank["depth"] = _gen_pressure_dive_swell()
	_bank["pickup"] = _gen_soft_bubble_gulp()
	_bank["bite"] = _gen_wet_crunch()
	_bank["gulp"] = _gen_deep_swallow()
	_bank["burst"] = _gen_membrane_burst()
	_bank["mitosis"] = _gen_soft_membrane_split()
	_bank["chirp"] = _gen_deep_whale_call()
	_bank["dash"] = _voice(0.34, 900.0, func(t: float) -> float: return randf_range(-1.0, 1.0) * sin(PI * minf(1.0, t * 9.0) * 0.5) * exp(-t * 9.0) + 0.5 * _tone(150.0, 60.0, 6.0, t) * exp(-t * 12.0))
	_bank["parry"] = _voice(0.55, 3400.0, func(t: float) -> float: return (sin(TAU * 830.0 * t) * 0.5 + sin(TAU * 1247.0 * t) * 0.35 + sin(TAU * 1983.0 * t) * 0.2) * exp(-t * 9.0) + randf_range(-1.0, 1.0) * exp(-t * 90.0))
	_bank["blast"] = _voice(0.8, 700.0, func(t: float) -> float: return _tone(110.0, 30.0, 4.0, t) * exp(-t * 6.0) + randf_range(-1.0, 1.0) * exp(-t * 10.0) * 0.7)
	_bank["storm"] = _voice(1.1, 2200.0, func(t: float) -> float: return randf_range(-1.0, 1.0) * exp(-t * 5.0) * (0.3 + 0.7 * _crackle(t)) + _tone(95.0, 28.0, 3.0, t) * exp(-t * 4.0))
	_bank["dart"] = _voice(0.17, 3600.0, func(t: float) -> float: return _tone(240.0, 460.0, 12.0, t) * exp(-t * 46.0) * 0.38 + _tone(125.0, 65.0, 6.0, t) * exp(-t * 30.0) * 0.23 + sin(TAU * 2350.0 * t) * exp(-t * 420.0) * 0.34 + randf_range(-1.0, 1.0) * (exp(-t * 380.0) * 0.26 + exp(-t * 60.0) * 0.09))
	_bank["punch"] = _voice(0.32, 620.0, func(t: float) -> float: return _tone(170.0, 40.0, 9.0, t) * exp(-t * 14.0) + randf_range(-1.0, 1.0) * exp(-t * 40.0) * 0.8)
	_bank["shatter"] = _voice(0.7, 3600.0, func(t: float) -> float: return randf_range(-1.0, 1.0) * (exp(-t * 30.0) + 0.4 * exp(-t * 7.0) * _crackle(t)) + sin(TAU * 1480.0 * t) * exp(-t * 16.0) * 0.25)
	_bank["offer"] = _voice(0.9, 1500.0, func(t: float) -> float: return (sin(TAU * 330.0 * t) + sin(TAU * 495.0 * maxf(0.0, t - 0.16)) * smoothstep(0.14, 0.2, t)) * 0.4 * exp(-t * 4.0))
	_bank["mutate"] = _voice(1.2, 1600.0, func(t: float) -> float: return (sin(TAU * (220.0 + 330.0 * t) * t) * 0.5 + sin(TAU * (331.0 + 495.0 * t) * t) * 0.3) * sin(PI * minf(1.0, t / 1.2)))
	_bank["happening"] = _voice(1.8, 380.0, func(t: float) -> float: return (sin(TAU * 98.0 * t + 2.0 * sin(TAU * 2.0 * t)) * 0.6 + randf_range(-1.0, 1.0) * 0.4) * sin(PI * minf(1.0, t / 1.8)))
	_bank["boss"] = _voice(2.4, 420.0, func(t: float) -> float: return (sin(TAU * 55.0 * t + 3.0 * sin(TAU * 0.9 * t)) + 0.6 * sin(TAU * 82.0 * t) + randf_range(-0.4, 0.4)) * 0.6 * sin(PI * minf(1.0, t / 2.4)))


static func _tone(from_hz: float, to_hz: float, fall: float, t: float) -> float:
	return sin(TAU * lerpf(from_hz, to_hz, minf(1.0, t * fall)) * t)


static func _crackle(t: float) -> float:
	return pow(absf(sin(t * 70.0 + 7.0 * sin(t * 17.0))), 6.0)


func _voice(seconds: float, cutoff_hz: float, wave: Callable) -> AudioStreamWAV:
	var samples := PackedFloat32Array()
	samples.resize(int(SAMPLE_RATE * seconds))
	for i in samples.size():
		samples[i] = wave.call(float(i) / SAMPLE_RATE)
	_lowpass(samples, cutoff_hz, 2)
	return _make_wav(samples)


func _make_wav(samples: PackedFloat32Array, loop: bool = false) -> AudioStreamWAV:
	var data := PackedByteArray()
	data.resize(samples.size() * 2)
	for i in range(samples.size()):
		var v := clampi(int(samples[i] * 32767.0), -32768, 32767)
		data[i * 2] = v & 0xFF
		data[i * 2 + 1] = (v >> 8) & 0xFF
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = SAMPLE_RATE
	wav.stereo = false
	wav.data = data
	if loop:
		wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
		wav.loop_end = samples.size()
	return wav


func _lowpass(buf: PackedFloat32Array, cutoff_hz: float, passes: int = 2) -> void:
	var rc := 1.0 / (TAU * cutoff_hz)
	var dt := 1.0 / float(SAMPLE_RATE)
	var alpha := dt / (rc + dt)
	for _p in range(passes):
		var y := 0.0
		for i in range(buf.size()):
			y += alpha * (buf[i] - y)
			buf[i] = y


func _gen_underwater_hydrophone_loop() -> AudioStreamWAV:
	# Warm deep-sea hydrophone ambient: low-passed ocean current + slow pressure undulation
	var n := SAMPLE_RATE * 4
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var swell := 0.72 + 0.28 * sin(TAU * 0.25 * t)
		var noise := randf_range(-1.0, 1.0)
		var sub := sin(TAU * 46.0 * t) * 0.22 + sin(TAU * 71.0 * t) * 0.10
		s[i] = (noise * 0.85 + sub) * swell
	_lowpass(s, 175.0, 3)
	for i in range(n):
		s[i] = clampf(s[i] * 1.4, -0.7, 0.7)
	return _make_wav(s, true)


func _gen_underwater_hydro_arc() -> AudioStreamWAV:
	# Short muffled underwater electrical cavitation snap + low sub thud (NOT a buzzer!)
	var n := int(SAMPLE_RATE * 0.22)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var env := exp(-t * 18.0)
		var snap := randf_range(-1.0, 1.0) * exp(-t * 32.0) * 0.9
		var thud := sin(TAU * lerpf(135.0, 48.0, minf(1.0, t * 8.0)) * t) * env * 0.7
		s[i] = snap + thud
	_lowpass(s, 950.0, 2)
	return _make_wav(s)


func _gen_submerged_acid_pop() -> AudioStreamWAV:
	# Deep submerged fluid burst + muffled fizzing bubbles
	var n := int(SAMPLE_RATE * 0.44)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var thump := sin(TAU * lerpf(115.0, 38.0, minf(1.0, t * 5.0)) * t) * exp(-t * 14.0) * 0.85
		var fizz := randf_range(-1.0, 1.0) * exp(-t * 6.5) * 0.65
		s[i] = thump + fizz
	_lowpass(s, 680.0, 2)
	return _make_wav(s)


func _gen_muffled_chitin_crunch() -> AudioStreamWAV:
	# Submerged dull shell impact + heavy low-pass crunch
	var n := int(SAMPLE_RATE * 0.32)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var env := exp(-t * 15.0)
		var hit := sin(TAU * lerpf(160.0, 44.0, minf(1.0, t * 7.0)) * t) * exp(-t * 22.0) * 0.85
		var grit := randf_range(-1.0, 1.0) * env * (0.4 + 0.6 * absf(sin(t * 95.0)))
		s[i] = hit + grit * 0.7
	_lowpass(s, 540.0, 2)
	return _make_wav(s)


func _gen_water_cavitation_rush() -> AudioStreamWAV:
	# Smooth rushing water swirl when jetting
	var n := int(SAMPLE_RATE * 0.24)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var env := sin(PI * float(i) / float(n))
		s[i] = randf_range(-1.0, 1.0) * env * 0.75
	_lowpass(s, 420.0, 3)
	return _make_wav(s)


func _gen_pressure_dive_swell() -> AudioStreamWAV:
	# Smooth low underwater pressure transition when changing depth layers
	var n := int(SAMPLE_RATE * 0.48)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var env := sin(PI * float(i) / float(n))
		var rush := randf_range(-1.0, 1.0) * 0.55
		var tone := sin(TAU * lerpf(140.0, 68.0, t * 2.0) * t) * 0.35
		s[i] = (rush + tone) * env
	_lowpass(s, 320.0, 3)
	return _make_wav(s)


func _gen_soft_bubble_gulp() -> AudioStreamWAV:
	# Ultra-subtle low underwater tactile pop (never spammy or high-pitched)
	var n := int(SAMPLE_RATE * 0.09)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var env := sin(PI * float(i) / float(n)) * exp(-t * 28.0)
		var f := lerpf(130.0, 260.0, minf(1.0, t * 12.0))
		s[i] = sin(TAU * f * t) * env * 0.35
	_lowpass(s, 380.0, 2)
	return _make_wav(s)


func _gen_wet_crunch() -> AudioStreamWAV:
	# Jaws through a membrane: three quick tearing snaps over a body thud and a wet tail
	var n := int(SAMPLE_RATE * 0.34)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var snaps := 0.0
		for at in [0.0, 0.034, 0.081]:
			if t >= at:
				snaps += exp(-(t - at) * 95.0)
		var thud := sin(TAU * lerpf(150.0, 52.0, minf(1.0, t * 9.0)) * t) * exp(-t * 17.0)
		var slime := randf_range(-1.0, 1.0) * exp(-t * 11.0) * (0.25 + 0.75 * absf(sin(t * 160.0 + 5.0 * sin(t * 40.0))))
		s[i] = randf_range(-1.0, 1.0) * snaps * 0.85 + thud * 0.8 + slime * 0.45
	_lowpass(s, 1250.0, 2)
	return _make_wav(s)


func _gen_deep_swallow() -> AudioStreamWAV:
	# Vacuole closing around prey: a falling throat tone, then a rising bubble
	var n := int(SAMPLE_RATE * 0.36)
	var s := PackedFloat32Array()
	s.resize(n)
	var phase := 0.0
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var f := lerpf(210.0, 74.0, minf(1.0, t * 8.0)) if t < 0.15 else lerpf(95.0, 330.0, minf(1.0, (t - 0.15) * 7.0))
		phase += TAU * f / float(SAMPLE_RATE)
		var env := sin(PI * minf(1.0, t / 0.15)) if t < 0.15 else sin(PI * minf(1.0, (t - 0.15) / 0.17)) * 0.7
		s[i] = (sin(phase) * 0.75 + randf_range(-0.22, 0.22)) * env
	_lowpass(s, 700.0, 2)
	return _make_wav(s)


func _gen_membrane_burst() -> AudioStreamWAV:
	# A whole cell letting go: sharp pop, low boom, long bubbling spill
	var n := int(SAMPLE_RATE * 0.75)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var pop := randf_range(-1.0, 1.0) * exp(-t * 60.0)
		var boom := sin(TAU * lerpf(120.0, 36.0, minf(1.0, t * 5.0)) * t) * exp(-t * 7.0)
		var spill := randf_range(-1.0, 1.0) * exp(-t * 5.0) * pow(absf(sin(t * 58.0 + 6.0 * sin(t * 13.0))), 3.0)
		s[i] = pop * 0.9 + boom * 0.85 + spill * 0.55
	_lowpass(s, 900.0, 2)
	return _make_wav(s)


func _gen_soft_membrane_split() -> AudioStreamWAV:
	# Wet low-pitched organic plop for mitosis
	var n := int(SAMPLE_RATE * 0.18)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var env := sin(PI * float(i) / float(n)) * exp(-t * 14.0)
		var f := lerpf(120.0, 260.0, minf(1.0, t * 7.0))
		s[i] = (sin(TAU * f * t) * 0.6 + randf_range(-0.2, 0.2)) * env
	_lowpass(s, 450.0, 2)
	return _make_wav(s)


func _gen_deep_whale_call() -> AudioStreamWAV:
	# Resonant low oceanic bio-vocalization (NOT cartoon squeak)
	var n := int(SAMPLE_RATE * 0.42)
	var s := PackedFloat32Array()
	s.resize(n)
	for i in range(n):
		var t := float(i) / float(SAMPLE_RATE)
		var env := sin(PI * float(i) / float(n))
		var f := 210.0 + 55.0 * sin(t * 7.5)
		s[i] = (sin(TAU * f * t) * 0.5 + sin(TAU * f * 1.5 * t) * 0.2) * env * 0.45
	_lowpass(s, 520.0, 2)
	return _make_wav(s)
