shader_type spatial;
render_mode unshaded, cull_back, blend_mix, depth_draw_always, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform vec2 spine[11];
uniform float girth = 1.0;
uniform float grown = 1.0;
uniform float seed = 0.0;
uniform float lysis = 0.0;
uniform float lurking = 0.0;
uniform float role = 0.0;
uniform bool dry = false;
uniform vec3 plasma : source_color = vec3(0.50, 0.24, 0.10);
uniform vec3 membrane : source_color = vec3(0.90, 0.72, 0.45);

varying vec3 world;
varying vec3 facing;
varying vec2 skin;

void curve_and_tangent(float u, out vec2 pos, out vec2 tan_dir) {
	float f = clamp(u, 0.0, 0.9999) * 10.0;
	int i = int(f);
	float t = f - float(i);
	vec2 b = spine[i];
	vec2 c = spine[i + 1];
	vec2 a = i > 0 ? spine[i - 1] : b * 2.0 - c;
	vec2 d = i < 9 ? spine[i + 2] : c * 2.0 - b;
	vec2 c1 = c - a;
	vec2 c2 = 2.0 * a - 5.0 * b + 4.0 * c - d;
	vec2 c3 = 3.0 * (b - c) + d - a;
	pos = b + 0.5 * t * (c1 + t * (c2 + t * c3));
	tan_dir = normalize(c1 + t * (2.0 * c2 + 3.0 * t * c3) + vec2(1e-5, 0.0));
}

float radius_at(float u) {
	float tail = mix(0.082, 0.014, pow(u, 0.65)) + 0.075 * exp(-u * 26.0);
	float hose = 0.062 + 0.020 * sin(u * 26.0 + TIME * 13.0) + 0.085 * exp(-(1.0 - u) * 24.0);
	return girth * (role < 0.5 ? tail : hose);
}

void vertex() {
	float a = -UV.y * TAU;
	vec2 at;
	vec2 along;
	curve_and_tangent(UV.x * grown, at, along);
	vec3 side = vec3(-along.y, 0.0, along.x);
	vec3 radial = side * cos(a) + vec3(0.0, 1.0, 0.0) * sin(a);
	float r = radius_at(UV.x);
	VERTEX = vec3(at.x, 0.0, at.y) + radial * r;
	NORMAL = radial;
	skin = UV;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	facing = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

void fragment() {
	if (skin.x < 0.02 || (!dry && overhead(world) < 0.35)) {
		discard;
	}
	float fine = grain(vec3(skin.x * 6.0, skin.y * 1.3, seed));
	if (lysis > 0.0 && fine * 0.35 + skin.x * 0.75 < lysis * 1.25) {
		discard;
	}
	vec3 n = normalize(facing);
	vec3 v = normalize(CAMERA_POSITION_WORLD - world);
	float edge = 1.0 - clamp(dot(n, v), 0.0, 1.0);
	float axoneme = smoothstep(0.42, 0.10, edge);
	vec3 albedo = mix(plasma, membrane, 0.35 + 0.5 * axoneme) * mix(0.7, 1.1, fine);
	vec3 color = lit(world, n, v, albedo * 0.30, 0.22, 0.05, 1.0, 1.0, albedo * 0.24, TIME);
	color += membrane * pow(edge, 2.0) * 0.16 + vec3(0.03, 0.12, 0.13) * edge;
	color = lurk(color, lurking);
	ALBEDO = dry ? color : submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = clamp(0.62 + 0.38 * max(axoneme, edge), 0.0, 1.0) * smoothstep(0.0, 0.06, skin.x) * (dry ? 1.0 : overhead(world));
}
