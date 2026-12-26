shader_type spatial;
render_mode unshaded, cull_disabled, blend_add, depth_draw_never, depth_test_disabled, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

varying flat vec2 what;

void vertex() {
	what = INSTANCE_CUSTOM.xy;
}

void fragment() {
	int kind = int(what.x + 0.5);
	float age = what.y;
	vec2 at = UV * 2.0 - 1.0;
	float r = length(at);
	float front = 1.0 - pow(1.0 - age, 3.0);
	float wobble = 0.05 * (grain(vec3(at * 0.6, age * 0.6 + what.x)) - 0.5) * 2.0;
	float gap = r + wobble - front * 0.93;
	float weave = smoothstep(0.30, 0.72, grain(vec3(at * 1.1, age * 0.5 + what.x)));
	float thin = exp(-gap * gap * 170.0) * (0.12 + 0.7 * weave);
	float wake = smoothstep(-0.42, 0.0, gap) * step(gap, 0.0);
	float fade = pow(1.0 - age, 1.5);
	vec3 color;
	if (kind == 0) {
		float foam = smoothstep(0.24, 0.10, cells(vec3(at * 2.2, age * 0.5)));
		color = vec3(0.35, 0.95, 1.0) * (thin * 1.6 + wake * (foam * 0.8 + 0.10));
	} else if (kind == 1) {
		float ragged = r + 0.55 * (grain(vec3(at * 0.42, age * 0.4)) - 0.5);
		float lead = ragged - front * 0.78;
		float tick = floor(TIME * 18.0);
		float bolts = strands(vec3(at * 0.62, tick * 0.171), 13.0) * smoothstep(0.44, 0.62, grain(vec3(at * 0.5 + 0.3, tick * 0.113)));
		float charged = smoothstep(0.10, -0.30, lead) * smoothstep(1.0, 0.45, r);
		color = vec3(0.36, 0.30, 1.0) * (charged * 0.10 + exp(-lead * lead * 60.0) * 0.30) + vec3(0.55, 0.58, 1.0) * bolts * charged * 2.2;
	} else if (kind == 2) {
		color = vec3(1.0, 0.45, 0.10) * (thin * 1.5 + wake * weave * 0.9);
	} else if (kind == 4) {
		float inward = 1.0 - pow(age, 0.6);
		float shell = r + wobble - inward * 0.93;
		float streaks = weave * smoothstep(0.0, 0.35, shell) * smoothstep(0.7, 0.1, shell);
		float flash = exp(-r * r * 40.0) * exp(-pow((age - 0.42) * 7.0, 2.0));
		float froth = smoothstep(0.22, 0.08, cells(vec3(at * 2.6, age * 0.8))) * smoothstep(0.30, 0.0, abs(shell));
		color = vec3(0.45, 0.88, 0.90) * (exp(-shell * shell * 110.0) * (0.35 + weave) + streaks * 0.8 + froth * 0.9) + vec3(0.85, 1.0, 0.98) * flash * 4.5;
	} else {
		float swell = r + 0.16 * (grain(vec3(at * 0.42, age * 0.5 + what.x)) - 0.5);
		float crest = swell - front * 0.80;
		float echo = swell - front * 0.52;
		float rings = exp(-crest * crest * 150.0) + 0.5 * exp(-echo * echo * 110.0);
		float flash = exp(-r * r * 14.0) * pow(1.0 - age, 6.0);
		color = vec3(0.45, 0.92, 1.0) * rings * (0.25 + 0.7 * weave) + vec3(1.0, 0.93, 0.74) * (flash * 2.2 + exp(-crest * crest * 420.0) * 0.45);
	}
	ALBEDO = color * 0.75 * fade * smoothstep(1.0, 0.80, r);
}
