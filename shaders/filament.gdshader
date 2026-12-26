shader_type canvas_item;
render_mode blend_premul_alpha;

#include "res://shaders/ocean.gdshaderinc"

uniform vec2 frame = vec2(460.0, 90.0);
uniform vec3 tint = vec3(0.96, 0.55, 0.28);
uniform float way = 1.0;
uniform float girth = 6.0;
uniform float sag = 13.0;
uniform float value = 1.0;
uniform float seen = 1.0;
uniform float strain = 0.0;

const float MARGIN = 34.0;

void fragment() {
	vec2 p = UV * frame - frame * 0.5;
	float half_span = frame.x * 0.5 - MARGIN;
	float s = way == 0.0 ? abs(p.x) / half_span : (p.x * way / half_span + 1.0) * 0.5;
	float drift = (grain(vec3(p.x * 0.0035, TIME * 0.05, way)) - 0.5) * 5.0;
	float middle = sag * (0.5 - s * s) + drift * s;
	float thick = girth * mix(1.0, 0.30, pow(clamp(s, 0.0, 1.0), 1.3)) * (1.0 + 0.10 * sin(s * 16.0 - TIME * 2.2));
	float ends = smoothstep(-0.035, 0.03, s) * smoothstep(1.05, 0.90, s);
	float off = (p.y - middle) / thick;
	float core = exp(-off * off * 1.5);
	float haze = exp(-abs(p.y - middle) / 9.0) * smoothstep(frame.y * 0.5, frame.y * 0.20, abs(p.y));

	float edge = value + 0.010 * sin(off * 1.4 + TIME * 2.3);
	float filled = smoothstep(edge + 0.030, edge - 0.030, s);
	float bruised = smoothstep(seen + 0.05, seen - 0.03, s) * (1.0 - filled);
	float meniscus = exp(-pow((s - value) * 34.0, 2.0)) * step(0.01, value);

	float flow = grain(vec3(p.x * 0.010 * (way == 0.0 ? 1.0 : way) - TIME * 0.09, p.y * 0.028, 0.3 + way));
	float grains = smoothstep(0.16, 0.05, cells(vec3(p.x * 0.016 * (way == 0.0 ? 1.0 : way) - TIME * 0.14, p.y * 0.05, 0.6)));
	float throb = 1.0 - strain * 0.45 * (0.5 + 0.5 * sin(TIME * 8.5));

	vec3 light = tint * filled * throb * (core * (0.42 + 0.70 * flow) + haze * 0.20);
	light += mix(tint, vec3(1.0, 0.97, 0.88), 0.6) * filled * throb * core * core * (0.16 + 0.55 * grains);
	light += mix(tint, vec3(1.0), 0.4) * meniscus * core * 0.35;
	light += vec3(0.85, 0.10, 0.06) * bruised * (core * 0.75 + haze * 0.18);
	light += vec3(0.30, 0.50, 0.50) * (1.0 - filled) * core * 0.13;
	float cover = core * (0.30 + 0.30 * filled) + haze * 0.10;
	COLOR = vec4(light, cover) * ends * COLOR.a;
}
