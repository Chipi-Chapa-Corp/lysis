shader_type spatial;
render_mode unshaded, cull_disabled, blend_mix, depth_draw_never, depth_test_disabled, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

const float TWIST = 5.0;

varying flat float charge;

void vertex() {
	charge = INSTANCE_CUSTOM.y;
}

void fragment() {
	vec2 at = UV * 2.0 - 1.0;
	float r = length(at);
	float around = atan(at.y, at.x);
	float core = 0.07 + 0.13 * charge;
	float sink = log(r + 0.05);
	float spin = TIME * 1.6 + 4.5 * charge * charge;
	float gulp = TIME * 0.16 + 0.42 * charge * charge;
	vec2 drawn = turn(TWIST * 0.5 * sink + spin) * (at / max(r, 0.001));
	float silk = grain(vec3(drawn * 0.20, sink * 0.14 + gulp));
	float threads = strands(vec3(drawn * 0.20, sink * 0.14 + gulp), 4.5);
	float froth = 0.6 * strands(vec3(drawn * 0.33, sink * 0.22 + gulp * 1.7), 5.0);
	float stream = smoothstep(1.0, 0.45, r) * smoothstep(core, core * 1.6, r);

	float skin = core * (1.0 + 0.10 * (silk - 0.5));
	float inside = smoothstep(skin * 1.02, skin * 0.94, r);
	float rim = exp(-pow((r - skin) / (0.020 + 0.010 * charge), 2.0));
	float depth = clamp(r / skin, 0.0, 1.0);
	float gleam = smoothstep(0.30, 0.0, length(at / skin - vec2(-0.42, -0.46))) * inside;
	float coil = pow(0.5 + 0.5 * sin(around * 2.0 + 5.0 * log(depth + 0.06) + spin * 3.0), 3.0) * smoothstep(0.05, 0.5, depth);

	vec3 water = vec3(0.42, 0.80, 0.80);
	vec3 pit = mix(vec3(0.004, 0.022, 0.030), vec3(0.03, 0.22, 0.25), depth * depth) + water * coil * 0.38;
	float veil = clamp((threads * 0.62 + froth * 0.50) * stream * (0.35 + 0.65 * charge), 0.0, 1.0);
	float trough = smoothstep(0.95, 0.15, r) * (0.30 + 0.38 * charge);
	vec3 funnel = mix(vec3(0.003, 0.035, 0.050), water, veil / max(veil + trough * (1.0 - veil), 0.001));
	ALBEDO = mix(mix(funnel, pit, inside), vec3(0.75, 0.98, 0.95), max(rim * (0.20 + 0.35 * charge), gleam * 0.8));
	ALPHA = clamp(max(max(veil + trough * (1.0 - veil), inside * mix(0.92, 0.55, depth)), max(rim * 0.5, gleam) * 0.85), 0.0, 1.0) * smoothstep(1.0, 0.85, r) * smoothstep(0.0, 0.12, charge);
}
