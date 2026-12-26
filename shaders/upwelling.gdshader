shader_type spatial;
render_mode unshaded, blend_add, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform float ready = 0.0;

varying vec3 world;
varying vec3 facing;

void vertex() {
	float flare = 1.0 + 0.10 * sin(VERTEX.y * 0.7 - TIME * 1.6) + 0.06 * sin(VERTEX.y * 1.9 + TIME * 1.1);
	VERTEX.xz *= flare;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	facing = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

void fragment() {
	vec3 v = normalize(CAMERA_POSITION_WORLD - world);
	float wrap = UV.x * TAU + world.y * 0.30 - TIME * 0.7;
	vec3 coil = vec3(cos(wrap) * 0.30, world.y * 0.03 - TIME * 0.12, sin(wrap) * 0.30);
	float streaks = smoothstep(0.50, 0.80, grain(coil) * 0.55 + grain(coil * vec3(2.6, 1.3, 2.6)) * 0.45);
	float soft = smoothstep(0.05, 0.75, abs(dot(normalize(facing), v)));
	float level = 1.0 - smoothstep(0.5, 6.0, abs(world.y - ocean_focus.y));
	float away = exp(-max(length(world.xz - ocean_focus.xz) - 8.0, 0.0) * 0.055);
	vec3 tint = mix(vec3(0.10, 0.42, 0.46), vec3(0.55, 1.0, 0.86), clamp(ready, 0.0, 1.0));
	ALBEDO = tint * (streaks + 0.05) * soft * level * away * (0.50 + 0.10 * ready);
}
