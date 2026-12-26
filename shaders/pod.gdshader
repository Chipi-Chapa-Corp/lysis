shader_type canvas_item;
render_mode blend_premul_alpha;

#include "res://shaders/ocean.gdshaderinc"

const vec2 SUNWARD = vec2(-0.45, -0.89);

uniform sampler2D specimen : filter_linear_mipmap, repeat_disable;
uniform float luminous = 0.0;
uniform vec3 tint = vec3(0.44, 0.87, 0.84);
uniform float bleed = 1.7;
uniform float seed = 0.0;
uniform float level = 0.0;
uniform float vigor = 1.0;
uniform float warmth = 0.0;

vec4 over(vec4 below, vec3 color, float cover) {
	return vec4(color * cover + below.rgb * (1.0 - cover), cover + below.a * (1.0 - cover));
}

void fragment() {
	vec2 q = (UV * 2.0 - 1.0) * bleed;
	vec2 out_dir = normalize(q + vec2(0.0001));
	float wobble = 0.09 * (grain(vec3(out_dir * 0.16, TIME * 0.045 + seed)) - 0.5);
	float r = length(q) * (1.0 + wobble);
	float inside = smoothstep(1.03, 0.93, r);
	float bulge = sqrt(max(0.0, 1.0 - r * r));
	float facing = dot(out_dir, SUNWARD);
	float currents = grain(vec3(q * 0.16 + seed, TIME * 0.05));

	vec4 drop = vec4(0.0);
	drop = over(drop, mix(vec3(0.004, 0.035, 0.045), tint * 0.16, 0.35 + 0.4 * currents), inside * mix(0.30, 0.52, 1.0 - bulge));

	float surface = mix(1.05, -1.05, level) + 0.05 * sin(q.x * 4.0 + TIME * 1.7 + seed * 9.0);
	float filled = smoothstep(-0.10, 0.10, q.y - surface) * inside * step(0.001, level);
	float meniscus = exp(-pow((q.y - surface) * 8.0, 2.0)) * inside * smoothstep(0.0, 0.1, level) * smoothstep(1.0, 0.9, level);
	drop.rgb += tint * (filled * (0.10 + 0.16 * currents) + meniscus * 0.30);

	vec2 lens = q * (1.0 - 0.10 * (1.0 - bulge)) / 0.86;
	vec2 at = clamp(lens * 0.5 + 0.5, 0.0, 1.0);
	if (luminous > 0.5) {
		float body = textureLod(specimen, at, 1.2).a;
		float haze = textureLod(specimen, at, 4.6).a;
		drop.rgb += (mix(tint, vec3(1.0, 0.98, 0.90), 0.45) * body * 0.80 + tint * haze * 0.75) * inside * mix(0.30, 1.0, vigor);
	} else {
		vec4 organ = texture(specimen, at);
		float grey = dot(organ.rgb, vec3(0.30, 0.55, 0.15));
		vec3 flesh = mix(mix(vec3(grey), tint, 0.25) * 0.42, organ.rgb * 1.08, vigor);
		drop = over(drop, flesh, organ.a * inside * mix(0.62, 1.0, vigor));
	}

	float film = pow(1.0 - bulge, 2.6) * inside;
	float key_light = 0.22 + 0.78 * smoothstep(-0.2, 1.0, facing);
	float passed = pow(max(0.0, -facing), 2.0) * smoothstep(0.30, 0.86, r) * inside;
	vec3 skin = mix(vec3(0.45, 0.72, 0.72), tint, 0.45);
	drop.rgb += skin * (film * key_light * 0.44 + passed * (0.10 + 0.34 * currents)) * mix(0.35, 1.0, vigor);

	vec2 glint = (q - vec2(-0.36, -0.60)) * mat2(vec2(0.88, 0.47), vec2(-0.47, 0.88));
	drop.rgb += vec3(0.85, 1.0, 0.96) * exp(-dot(glint * vec2(5.0, 11.0), glint * vec2(5.0, 11.0))) * 0.50 * inside * mix(0.4, 1.0, vigor);

	float reach = max(r - 0.90, 0.0);
	float breath = 0.88 + 0.12 * sin(TIME * 2.1 + seed * 11.0);
	float halo = exp(-reach * 5.2) * (1.0 - inside) * smoothstep(bleed, bleed * 0.72, length(q));
	drop.rgb += tint * halo * breath * (0.07 * vigor + 0.62 * warmth);
	drop.rgb += tint * warmth * inside * (0.08 + 0.42 * film) * breath;

	COLOR = drop * COLOR.a;
}
