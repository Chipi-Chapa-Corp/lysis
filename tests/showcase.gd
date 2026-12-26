extends SceneTree

const BUILD := 0
const FOES := 1
const TITLE := 2
const TRICK := 3
const EXTRA := 4
const SCENES := {
	"live": ["Live wire", ["Lancer", "Hot rod"], "ЖИВОЙ ПАНЦИРЬ", "катушка под бронёй: чем быстрее врезался бортом, тем злее ток"],
	"storm": ["Stormcaller", ["Hot rod", "Bulldog"], "ГРОЗА", "напусти яда, замани в облако, подожги его разрядом"],
	"flail": ["Flail knight", ["Bulldog", "Viper"], "КИСТЕНЬ", "шип в руке: замахнись курсором, хлестни, отскочи"],
	"railgun": ["Railgun", ["Hedgehog", "Battering ram"], "РЕЛЬСОТРОН", "катушка разгоняет иглы: они прошивают броню и сбивают с ног"],
	"ram": ["Battering ram", ["Monsoon", "Lancer"], "ТАРАН", "броня вперёд и рывок сифоном: сильный удар, но сам встаёшь как вкопанный"],
	"hole": ["Whirlpool", ["Viper", "Hot rod"], "ВОРОНКА", "затяни, дождись хлопка, рвани и рви оглушённого"],
	"tesla": ["Tesla hand", ["Vampire", "Lancer"], "ТЕСЛА", "катушка в руке: дотянись и коснись, в пустую воду не бьёт"],
	"fists": ["Pugilist", ["Duelist", "Bulldog"], "БОРЕЦ", "схвати, подтащи к челюстям, рви и швыряй"],
	"duelist": ["Duelist", ["Lancer", "Hot rod"], "ДУЭЛЯНТ", "поверни веер к удару, поймай его и ответь, пока враг оглушён"],
	"monsoon": ["Monsoon", ["Bulldog", "Hedgehog"], "МУССОН", "дыра хлопает и разливает яд вокруг жертвы"],
	"viper": ["Viper", ["Pugilist", "Gunship"], "ГАДЮКА", "отравить, разогнаться сквозь облако, уколоть и уйти"],
	"lancer": ["Lancer", ["Bulldog", "Vampire"], "КОПЬЁ", "разгон, удар в спину, пролёт, новый заход"],
	"vampire": ["Vampire", ["Railgun", "Lancer"], "ВАМПИР", "зацепи хоботком, выпей, добей челюстями"],
	"matriarch": ["Harpooner", ["Hot rod"], "МАТРИАРХ", "", "boss", 0],
	"dynamo": ["Pugilist", ["Viper"], "ДИНАМО", "", "boss", 1],
	"maw": ["Viper", ["Harpooner"], "ПАСТЬ", "", "boss", 2],
	"riptide": ["Lancer", ["Viper", "Bulldog"], "РАЗРЫВНОЕ ТЕЧЕНИЕ", "", "happening", 2],
	"redtide": ["Bulldog", ["Viper", "Lancer"], "КРАСНЫЙ ПРИЛИВ", "", "happening", 3],
	"burning": ["Stormcaller", ["Hot rod", "Bulldog"], "ПРИЛИВ ГОРИТ", "разряд поджигает красную воду", "happening", 3],
	"upheaval": ["Pugilist", ["Viper", "Lancer"], "СДВИГ ДНА", "", "happening", 4],
	"brawl": ["Harpooner", ["Live wire", "Flail knight", "Viper", "Whirlpool", "Gunship"], "ВСЕ ПРОТИВ ВСЕХ", ""],
}
const ORGANS := 6
const SCOUTED := 24.0

var _world: Node3D
var _sim: Node
var _queue: Array
var _wait := 0
var _title: Label
var _trick: Label
var _scouting := false
var _score := PackedFloat32Array()
var _kills := 0
var _deaths := 0
var _dealt := 0.0
var _struck := 0
var _lull := 0


func _initialize() -> void:
	_queue = Array(OS.get_cmdline_user_args())
	if _queue[0] == "scout":
		_scouting = true
		var first := int(_queue[2])
		_queue = range(first, first + int(_queue[3])).map(func(take: int) -> String: return "%s:%d:%f" % [_queue[1], take, SCOUTED])
	var layer := CanvasLayer.new()
	layer.layer = 50
	_title = _caption(layer, -190.0, 40)
	_trick = _caption(layer, -132.0, 25)
	root.add_child(layer)
	_stage()


func _caption(layer: CanvasLayer, top: float, size: int) -> Label:
	var label := Label.new()
	label.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	label.offset_top = top
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", Color(0.93, 0.98, 1.0))
	label.add_theme_color_override("font_outline_color", Color(0.0, 0.05, 0.08, 0.75))
	label.add_theme_constant_override("outline_size", 10)
	layer.add_child(label)
	return label


func _stage() -> void:
	if _world != null:
		_world.queue_free()
	_world = load("res://scenes/world/scene.tscn").instantiate()
	root.add_child(_world)
	_wait = 0
	_kills = 0
	_deaths = 0
	_dealt = 0.0
	_struck = 0
	_lull = 0


func _prepare() -> void:
	var take: PackedStringArray = _queue[0].split(":")
	var scene: Array = SCENES[take[0]]
	_sim = _world.get("_sim")
	_sim.call("reset", int(take[1]), 0)
	var names: PackedStringArray = _sim.call("get_build_names")
	var crew: Array = [scene[BUILD]] + scene[FOES]
	for i in crew.size():
		var peer: int = 1 if i == 0 else -i
		_sim.call("add_player", peer, i > 0, i + 1)
		_sim.call("stage_build", peer, names.find(crew[i]), ORGANS)
		_sim.call("stage_autopilot", peer, 0.95 if i == 0 else 0.6)
		var at := Vector2.ZERO if i == 0 else Vector2.from_angle(TAU * i / (crew.size() - 1) + 0.4) * 9.0
		_sim.call("stage_player", peer, at, at.angle() + PI, 2.0, 1.0)
	if scene.size() > EXTRA:
		if scene[EXTRA] == "boss":
			_sim.call("stage_boss", scene[EXTRA + 1], Vector2(11.0, 3.0))
		else:
			_sim.call("stage_happening", scene[EXTRA + 1])
	_title.text = scene[TITLE]
	_trick.text = scene[TRICK]


func _process(_delta: float) -> bool:
	_wait += 1
	if _wait == 2:
		_prepare()
	var shown := clampf(6.0 - _wait / 60.0, 0.0, 1.0)
	_title.modulate.a = shown
	_trick.modulate.a = shown
	if _wait > 2:
		_watch()
	if _wait > float(_queue[0].get_slice(":", 2)) * 60.0:
		if _scouting:
			print("TAKE ", _queue[0].get_slice(":", 1), " ", " ".join(Array(_score).map(func(at: float) -> String: return "%.1f" % at)), "  | dealt %.0f lull %.1f" % [_dealt, _lull / 60.0])
			_score.clear()
		_queue.pop_front()
		if _queue.is_empty():
			quit()
			return true
		_stage()
	return false


func _watch() -> void:
	var story: PackedFloat32Array = _sim.call("stage_story", 1)
	if story[0] > _kills:
		_kills += 1
		_score.append(_wait / 60.0)
	if story[2] > _dealt + 1.0:
		_lull = maxi(_lull, _wait - _struck)
		_struck = _wait
		_dealt = story[2]
	if story[1] > _deaths:
		_deaths += 1
		_score.append(-_wait / 60.0)
