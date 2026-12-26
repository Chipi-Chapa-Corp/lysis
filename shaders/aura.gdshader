shader_type spatial;
render_mode unshaded, cull_disabled, blend_premul_alpha, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform float extent = 4.0;
uniform vec2 flesh = vec2(1.12, 0.64);
uniform float seed = 0.0;
uniform float strike = 0.0;
uniform float storm = 0.0;
uniform float shock = 0.0;
uniform float dying = 0.0;
uniform float bloom = 0.0;
uniform float crown = 0.0;
uniform float wind = 0.0;
uniform vec4 swing[2];
uniform float trail[2];
uniform int arms = 0;

const float CEILING = 0.38;

varying vec2 at;
varying vec3 world;

void vertex() {
	at = VERTEX.xz;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

vec3 crescent(vec2 p, vec2 root, vec2 tip, float lag, float time) {
	vec2 span = tip - root;
	vec2 rel = p - root;
	float behind = atan(rel.y, rel.x) - atan(span.y, span.x);
	behind -= TAU * round(behind / TAU);
	float tail = behind * (lag >= 0.0 ? 1.0 : -1.0) / (0.45 + abs(lag) * 1.3);
	float spent = clamp(1.0 - tail, 0.0, 1.0);
	float rough = 0.16 * (grain(vec3(p * 0.5, time * 0.35)) - 0.5);
	float off = (length(rel) - length(span) * 0.98 + rough) / mix(0.10, 0.30, spent);
	float blade = exp(-off * off) * smoothstep(-0.16, 0.05, tail) * pow(spent, 1.6);
	float ember = exp(-dot(p - tip, p - tip) * 9.0);
	return vec3(1.0, 0.42, 0.10) * (blade * (0.5 + 0.9 * strands(vec3(p * 0.55, time * 0.5), 5.0)) + ember * 0.55) + vec3(1.0, 0.86, 0.60) * blade * blade * 0.6;
}

void fragment() {
	float r2 = dot(at, at);
	if (r2 > extent * extent) {
		discard;
	}
	float r = sqrt(r2);
	float k = length(at / flesh);
	float base_d = (k - 1.0) * r / max(k, 0.001);
	if (base_d > 1.8 && wind <= 0.0 && bloom <= 0.0) {
		discard;
	}
	float over = overhead(world);
	if (over < 0.01) {
		discard;
	}
	float stir = 0.14 * (grain(vec3(at * 0.33, TIME * 0.09 + seed)) - 0.5);
	float d = base_d + stir;
	float outside = max(d, 0.0);
	vec3 light = vec3(0.0);
	float veil = 0.0;

	if (strike > 0.0) {
		float ahead = smoothstep(-0.5, 1.0, at.x / max(r, 0.0001));
		light += vec3(0.10, 0.34, 0.38) * strike * exp(-outside * 4.2) * 0.22;
		light += vec3(1.0, 0.62, 0.20) * strike * ahead * exp(-outside * 2.6) * 0.30;
	}
	if (storm > 0.0) {
		float crackle = 0.0;
		if (outside < 0.60) {
			float tick = floor(TIME * 13.0);
			float leap = smoothstep(0.46, 0.66, grain(vec3(at * 0.42 + hash1(tick), tick * 0.191)));
			crackle = strands(vec3(at * 0.50, tick * 0.171), 9.0) * leap * smoothstep(0.60, 0.05, outside);
		}
		light += vec3(0.42, 0.30, 1.0) * storm * (exp(-outside * 2.8) * 0.26 + crackle * 0.55);
	}
	if (wind > 0.0) {
		for (int i = 0; i < arms; i++) {
			light += crescent(at, swing[i].xy, swing[i].zw, trail[i], TIME) * wind;
		}
	}
	if (shock > 0.0) {
		float tick = floor(TIME * 16.0);
		float flicker = 0.55 + 0.45 * hash1(tick + 3.0);
		float arcs = 0.0;
		if (outside < 0.50) {
			float leap = smoothstep(0.50, 0.70, grain(vec3(at * 0.45 + hash1(tick + 5.0), tick * 0.213)));
			arcs = strands(vec3(at * 0.52 + hash1(tick) * 3.0, tick * 0.137), 10.0) * leap * smoothstep(0.50, 0.0, outside);
		}
		light += vec3(0.45, 0.68, 1.0) * shock * flicker * (arcs * 0.8 + exp(-outside * 3.6) * 0.26);
	}
	if (dying > 0.0) {
		light += vec3(1.0, 0.17, 0.09) * dying * exp(-outside * 2.2) * (0.14 + 0.40 * heartbeat(TIME)) * (0.55 + 0.9 * grain(vec3(at * 0.4, TIME * 0.12)));
		veil = max(veil, dying * exp(-outside * 2.4) * 0.28);
	}
	if (bloom > 0.0) {
		light += vec3(0.62, 1.0, 0.40) * bloom * exp(-outside * mix(1.1, 2.6, bloom)) * (0.16 + 0.30 * grain(vec3(at * 0.4, TIME * 0.2)));
	}
	if (crown > 0.0) {
		float off = (outside - 0.32) / 0.11;
		float halo = exp(-off * off) + exp(-outside * 3.0) * 0.22;
		float shimmer = 0.72 + 0.45 * grain(vec3(at * 0.38, TIME * 0.16 + seed));
		float breath = 0.85 + 0.15 * sin(TIME * 2.6);
		light += vec3(1.0, 0.50, 0.05) * 0.6 * crown * halo * shimmer * breath;
	}

	light /= 1.0 + max(light.r, max(light.g, light.b)) / CEILING;
	float rim = smoothstep(extent, extent * 0.62, r) * over;
	ALBEDO = light * mix(0.55, 1.0, smoothstep(-0.25, 0.05, d)) * rim;
	ALPHA = veil * rim;
}
