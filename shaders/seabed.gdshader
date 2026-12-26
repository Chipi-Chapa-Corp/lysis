shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform float arena_radius = 56.0;
uniform float shore_radius = 12.0;
uniform float drying = 0.0;

const float EPSILON = 0.09;

varying vec3 world;
varying vec2 incline;
varying float moss;

float relief(vec2 q) {
	float dunes = grain(vec3(q * 0.012, 0.3)) * 5.0 + grain(vec3(q * 0.031, 0.7)) * 1.6;
	float ripple = 0.07 * sin(q.x * 2.2 + q.y * 1.1 + 9.0 * grain(vec3(q * 0.022, 0.1)));
	float rock = smoothstep(0.40, 0.05, cells(vec3(q * 0.021, 0.45))) * smoothstep(0.46, 0.62, grain(vec3(q * 0.015, 0.9)));
	return dunes + ripple + rock * 2.4;
}

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float height = relief(world.xz);
	incline = height - vec2(relief(world.xz + vec2(EPSILON, 0.0)), relief(world.xz + vec2(0.0, EPSILON)));
	moss = smoothstep(0.50, 0.66, grain(vec3(world.xz * 0.027, 0.15)));
	VERTEX.y += height - 3.0;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 q = world.xz;
	float edge = length(q);
	vec3 color;
	if (edge > arena_radius + 5.0 && drying <= 0.0) {
		color = vec3(0.012, 0.010, 0.008);
	} else {
		vec2 sg = textureLod(ocean_noise, vec3(q * 0.10, 0.2), 0.0).rg;
		float silt = sg.r;
		float stones = smoothstep(0.32, 0.06, sg.g);
		float fine_g = grain(vec3(q * 0.35, 0.5));
		float g = stones * 0.16 + fine_g * 0.14;
		vec2 dqx = dFdx(q);
		vec2 dqy = dFdy(q);
		float dgx = dFdx(g);
		float dgy = dFdy(g);
		float det = dqx.x * dqy.y - dqx.y * dqy.x;
		vec2 grad_g = abs(det) > 1e-6 ? vec2(dqy.y * dgx - dqx.y * dgy, -dqy.x * dgx + dqx.x * dgy) / det : vec2(0.0);
		vec2 slant = incline - grad_g * EPSILON;
		vec3 n = normalize(vec3(slant.x, EPSILON, slant.y));
		vec3 albedo = mix(vec3(0.060, 0.050, 0.036), vec3(0.17, 0.14, 0.095), silt);
		if (stones > 0.01) {
			albedo = mix(albedo, vec3(0.20, 0.18, 0.14) * (0.4 + fine_g), stones * 0.7);
		}
		if (moss > 0.01) {
			albedo = mix(albedo, vec3(0.045, 0.085, 0.030) * (0.5 + fine_g), moss * 0.85);
		}
		float ao = 0.55 + 0.45 * smoothstep(-0.2, 0.3, n.y - 0.6);
		vec3 sun = SUN_COLOR * (0.62 + 0.85 * caustic(world, TIME));
		vec3 sky = mix(DEEP_COLOR * 1.4 + vec3(0.012, 0.012, 0.010), SKY_COLOR, n.y * 0.5 + 0.5) * ao;
		color = albedo * (sun * max(dot(n, SUN), 0.0) + sky * 1.35);
		if (ocean_spark.w > 0.001) {
			vec3 to_spark = ocean_spark.xyz - world;
			float reach = 1.0 / (0.6 + dot(to_spark, to_spark) * 0.16);
			color += (albedo + 0.08) * SPARK_COLOR * ocean_spark.w * reach * (0.10 + max(dot(n, normalize(to_spark)), 0.0)) * 2.2;
		}
		float bank = smoothstep(arena_radius - 3.0, arena_radius + 5.0, edge);
		color = mix(color, vec3(0.012, 0.010, 0.008), bank);
		if (drying > 0.0) {
			float shore = smoothstep(1.1, 0.0, abs(edge - shore_radius)) * drying;
			color += vec3(0.35, 0.75, 0.40) * shore * 0.5;
		}
	}
	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
}
