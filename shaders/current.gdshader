shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform sampler2D velocity : filter_linear, repeat_disable;
uniform float extent = 72.0;

const int STEPS = 3;
const float STEP = 0.78;

varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

vec2 flow(vec2 q) {
	return textureLod(velocity, q / (extent * 2.0) + 0.5, 0.0).rg;
}

void fragment() {
	vec2 q = world.xz;
	vec2 here = flow(q);
	float speed = length(here);
	float strength = smoothstep(0.4, 4.0, speed) * smoothstep(26.0, 12.0, length(q - ocean_focus.xz));
	if (strength <= 0.0) {
		discard;
	}
	vec2 cycle = TIME * 0.7 + vec2(0.0, 0.5);
	vec2 age = fract(cycle);
	vec2 seed = floor(cycle) * 0.37 + vec2(0.0, 0.21);
	vec2 sum = vec2(0.0);
	vec2 at = q;
	vec2 shift_x = here * (age.x * 0.55);
	vec2 shift_y = here * (age.y * 0.55);
	for (int i = 0; i < STEPS; i++) {
		vec2 dir = i == 0 ? here : flow(at);
		at -= dir / (length(dir) + 0.4) * STEP;
		sum += vec2(grain(vec3((at - shift_x) * 0.62, seed.x)), grain(vec3((at - shift_y) * 0.62, seed.y)));
	}
	float streak = dot(smoothstep(vec2(0.50), vec2(0.62), sum * (1.0 / float(STEPS))), 1.0 - abs(age * 2.0 - 1.0));
	ALBEDO = vec3(0.085, 0.19, 0.20) * streak * strength;
}
