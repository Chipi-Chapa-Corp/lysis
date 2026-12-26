extends SceneTree

const SPECIES := 7

var _ocean: Ocean
var _frame := 0


func _initialize() -> void:
	_ocean = Ocean.new()
	root.add_child(_ocean)


func _process(_delta: float) -> bool:
	_frame += 1
	RenderingServer.global_shader_parameter_set("ocean_focus", Vector4.ZERO)
	var buffer := PackedFloat32Array()
	for i in SPECIES:
		var at := Vector3((i % 4) * 3.2 - 4.8, 0.0, floorf(i / 4.0) * 3.4 - 1.7)
		var basis := Basis(Vector3.UP, -0.5)
		buffer.append_array([basis.x.x, 0, basis.z.x, at.x, 0, 1, 0, 0, basis.x.z, 0, basis.z.z, at.z, 1.0, 1.0, 1.0, 1.0, i, 2.0 + _frame * 0.02, 0.0, 1.0])
	_ocean._fill(_ocean._plankton, buffer)
	_ocean.camera.position = Vector3(0.0, 0.80, 0.60) * 14.0
	_ocean.camera.look_at(Vector3.ZERO)
	if _frame == 40:
		root.get_texture().get_image().save_png("user://plankton.png")
		quit()
	return false
