shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

varying float blur;
varying float twinkle;

void vertex() {
	vec3 center = MODEL_MATRIX[3].xyz;
	blur = clamp(abs(center.y - ocean_focus.y) / 5.0, 0.0, 1.5);
	VERTEX *= 1.0 + blur * 2.6;
	twinkle = 0.45 + 0.55 * sin(INSTANCE_CUSTOM.x * 40.0 + TIME * (0.6 + INSTANCE_CUSTOM.x));
}

void fragment() {
	float r = length(UV * 2.0 - 1.0);
	float disc = mix(exp(-r * r * 5.0), smoothstep(1.0, 0.75, r) * 0.6, clamp(blur, 0.0, 1.0));
	ALBEDO = vec3(0.20, 0.36, 0.36) * disc * twinkle / (1.0 + blur * blur * 9.0);
}
