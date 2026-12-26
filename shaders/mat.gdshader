shader_type spatial;
render_mode unshaded, cull_disabled, blend_mix, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

const mat2 LAYER_STEP = mat2(vec2(-0.32328957, 0.94630009), vec2(-0.94630009, -0.32328957));

varying vec3 world;
varying flat float seed;
varying flat vec2 center;
varying flat float size;
varying flat vec2 base_rot;

void vertex() {
	seed = INSTANCE_CUSTOM.y;
	center = MODEL_MATRIX[3].xz;
	size = length(MODEL_MATRIX[0].xyz);
	float s0 = seed * 6.0;
	base_rot = vec2(cos(s0), sin(s0));
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

vec2 strands(vec2 q, float layer) {
	float bend = grain(vec3(q * 0.045, layer * 0.3 + TIME * 0.010)) * 5.0 + 0.30 * sin(q.x * 0.6 + TIME * 0.5 + layer);
	float lane = (q.y + bend) * 2.6;
	float fl = floor(lane);
	float width = 0.17 + 0.10 * hash1(fl + layer * 7.0);
	float across = abs(lane - fl - 0.5);
	float body = smoothstep(width, width - 0.05, across);
	if (body <= 0.001) {
		return vec2(0.0);
	}
	float joints = smoothstep(0.06, 0.02, abs(fract(q.x * 0.9 + hash1(fl + 3.0)) - 0.5));
	float shade = sqrt(max(1.0 - across * across / (width * width), 0.0));
	return vec2(body, body * (0.35 + 0.65 * shade) * (1.0 - 0.45 * joints));
}

void fragment() {
	vec2 here = world.xz - center;
	float ragged = grain(vec3(here * 0.10, seed * 3.0)) - 0.5;
	float inside = 1.0 - length(here) / size + ragged * 0.55;
	if (inside < 0.02) {
		discard;
	}
	float over = overhead(world);
	if (over < 0.01) {
		discard;
	}
	vec3 toward = normalize(CAMERA_POSITION_WORLD - world);
	vec2 parallax = toward.xz / toward.y * 0.38;
	float parting = smoothstep(0.6, 2.6, length(world.xz - ocean_focus.xz));
	float light_caustic = 0.55 + 0.75 * caustic(world, TIME);
	vec3 color = vec3(0.0);
	float alpha = 0.0;
	mat2 rot = mat2(vec2(base_rot.x, base_rot.y), vec2(-base_rot.y, base_rot.x));
	for (float layer = 0.0; layer < 4.0; layer += 1.0) {
		if (alpha > 0.92 || inside < 0.02 + layer * 0.035) {
			break;
		}
		vec2 at = here - parallax * layer;
		vec2 s = strands(rot * at, layer);
		rot = LAYER_STEP * rot;
		float dense = s.x * smoothstep(0.02 + layer * 0.035, 0.16 + layer * 0.035, inside);
		if (dense > 0.001) {
			vec3 tint = mix(vec3(0.010, 0.030, 0.006), vec3(0.085, 0.160, 0.022), s.y) * (1.0 - layer * 0.21) * (0.6 + 0.8 * grain(vec3(at * 0.21, layer))) * light_caustic;
			float w = dense * (1.0 - alpha);
			color += tint * w;
			alpha += w;
		}
	}
	float haze = smoothstep(0.05, 0.5, inside) * 0.30;
	float hw = haze * (1.0 - alpha);
	color += vec3(0.02, 0.06, 0.015) * hw;
	alpha += hw;
	vec3 lit_color = color / max(alpha, 0.01);
	ALBEDO = submerge(lit_color * 1.25, world, 1.0 - SCREEN_UV.y);
	ALPHA = alpha * mix(0.48, 0.95, parting) * over;
}
