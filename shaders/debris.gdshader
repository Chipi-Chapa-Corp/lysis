shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_always, cull_back, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

varying vec3 world;
varying vec3 facing;
varying vec3 body;
varying flat vec4 what;
varying flat vec4 tint;

void vertex() {
	what = INSTANCE_CUSTOM;
	tint = COLOR;
	vec3 n = normalize(VERTEX);
	float lump = grain(n * 0.17 + what.y);
	if (what.x < 0.5) {
		VERTEX *= 0.55 + 0.9 * lump + 0.10 * sin(TIME * 6.0 + what.y * 40.0 + n.x * 3.0);
	} else if (what.x > 1.5) {
		VERTEX = n * (0.45 + 1.1 * lump) * vec3(1.25, 0.32, 0.85);
		VERTEX.yz = turn(what.z * 1.7) * VERTEX.yz;
	}
	body = n;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	facing = normalize(mat3(MODEL_MATRIX) * n);
}

void fragment() {
	vec3 n = normalize(facing);
	vec3 v = normalize(CAMERA_POSITION_WORLD - world);
	float rim = 1.0 - clamp(dot(n, v), 0.0, 1.0);
	float grit = grain(body * 0.5 + what.y);
	vec3 color;
	float alpha = min(tint.a * 4.0, 1.0);
	if (what.x < 0.5) {
		color = lit(world, n, v, tint.rgb * 0.30, 0.10, 0.05, 1.0, 1.0, tint.rgb * 0.30, TIME) + tint.rgb * 0.07 * (1.0 - rim);
		alpha *= 0.62 + 0.38 * rim;
	} else if (what.x < 1.5) {
		color = surroundings(reflect(-v, n)) * (0.15 + pow(rim, 2.0) * 1.6);
		color += vec3(0.5, 0.9, 0.9) * smoothstep(0.93, 0.99, dot(n, normalize(SUN + v))) * 1.3;
		alpha *= 0.08 + pow(rim, 2.2) * 0.75 + smoothstep(0.93, 0.99, dot(n, normalize(SUN + v)));
	} else {
		n = normalize(cross(dFdy(world), dFdx(world)));
		color = lit(world, n, v, mix(tint.rgb * 0.18, tint.rgb * 0.6, smoothstep(0.4, 0.65, grit)), 0.35, 0.05, 1.0, 1.0, vec3(0.0), TIME);
	}
	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = clamp(alpha, 0.0, 1.0);
}
