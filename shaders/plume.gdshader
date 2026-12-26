shader_type spatial;
render_mode unshaded, blend_premul_alpha, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform sampler2D density : filter_linear, repeat_disable;
uniform sampler2D velocity : filter_linear, repeat_disable;
uniform float half_extent = 26.0;
uniform float extent = 72.0;

const float THICK = 1.5;

varying vec3 world;
varying flat vec3 center;

void vertex() {
	center = MODEL_MATRIX[3].xyz;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

vec2 dose(vec3 p) {
	return textureLod(density, (p.xz - center.xz) / (half_extent * 2.0) + 0.5, 0.0).rg;
}

float smoke_with_dose(vec3 p, float time, vec2 poured, vec2 drift, bool fine) {
	float base = min(poured.r + poured.g, 1.0);
	if (base < 0.004) {
		return 0.0;
	}
	float h = (p.y - center.y) * (1.0 / THICK);
	vec3 q = vec3(p.x - drift.x * 0.10, p.y - time * 0.10, p.z - drift.y * 0.10);
	float a = grain(q * 0.13 + vec3(0.0, time * 0.012, 0.0));
	vec3 warp = q * 0.30 + vec3(a, a * 0.6, -a) * 0.55;
	float b = grain(warp);
	float c = fine ? grain(warp * 2.7 + b * 0.4) : 0.5;
	float wisps = 1.0 - abs(b * 2.0 - 1.0) * 3.2;
	float body = base * (1.0 - h * h);
	float shape = body * (0.35 + 1.1 * smoothstep(0.35, 0.68, a)) + (wisps * 0.45 + (c - 0.5) * 1.1 - 0.42) * (1.15 - body);
	return clamp(shape * 1.7, 0.0, 1.0) * smoothstep(0.0, 0.10, base);
}

float smoke_shade(vec3 p, float time) {
	vec2 poured = dose(p);
	float base = min(poured.r + poured.g, 1.0);
	if (base < 0.004) {
		return 0.0;
	}
	float h = (p.y - center.y) * (1.0 / THICK);
	float a = grain(vec3(p.x, p.y - time * 0.10, p.z) * 0.13 + vec3(0.0, time * 0.012, 0.0));
	float body = base * max(0.0, 1.0 - h * h);
	return clamp(body * (0.35 + 1.1 * smoothstep(0.35, 0.68, a)) * 1.7, 0.0, 1.0) * smoothstep(0.0, 0.10, base);
}

void fragment() {
	vec3 dir = normalize(world - CAMERA_POSITION_WORLD);
	float span = THICK * 2.0 / max(-dir.y, 0.2);
	vec2 p0 = dose(world);
	vec2 p1 = dose(world + dir * (span * 0.33));
	vec2 p2 = dose(world + dir * (span * 0.67));
	vec2 p3 = dose(world + dir * span);
	if (max(max(p0.r + p0.g, p1.r + p1.g), max(p2.r + p2.g, p3.r + p3.g)) < 0.004) {
		discard;
	}
	vec3 mid = world + dir * (span * 0.5);
	vec2 drift = textureLod(velocity, mid.xz / (extent * 2.0) + 0.5, 0.0).rg;
	const int STEPS = 8;
	float walk = span / float(STEPS);
	float jitter = fract(52.9829 * fract(dot(FRAGCOORD.xy, vec2(0.06711, 0.00584))));
	vec3 light = vec3(0.0);
	float clear = 1.0;
	for (int i = 0; i < STEPS; i++) {
		vec3 p = world + dir * walk * (float(i) + jitter);
		vec2 poured = dose(p);
		float d = smoke_with_dose(p, TIME, poured, drift, clear > 0.30);
		if (d > 0.003) {
			float shade = 1.45 * smoke_shade(p + SUN * 0.55, TIME);
			float tide = poured.g / (poured.r + poured.g + 0.001);
			vec3 bright = mix(vec3(0.46, 0.15, 0.78), vec3(0.84, 0.075, 0.02), tide);
			vec3 dark = mix(vec3(0.045, 0.008, 0.12), vec3(0.16, 0.012, 0.010), tide);
			vec3 body = mix(bright, dark, clamp(shade * 0.95, 0.0, 1.0));
			vec3 to_spark = ocean_spark.xyz - p;
			body += SPARK_COLOR * ocean_spark.w * 2.0 / (0.5 + dot(to_spark, to_spark) * 0.3);
			float absorb = exp(-d * walk * 0.75);
			light += clear * (1.0 - absorb) * body * 0.75;
			clear *= absorb;
			if (clear < 0.02) {
				break;
			}
		}
	}
	ALBEDO = light;
	ALPHA = 1.0 - clear;
	PREMUL_ALPHA_FACTOR = 1.0;
}
