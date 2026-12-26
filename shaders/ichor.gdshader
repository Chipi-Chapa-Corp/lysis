shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

varying vec3 world;
varying flat vec4 tint;
varying flat float seed;
varying flat float cloudy;

void vertex() {
	tint = COLOR;
	seed = INSTANCE_CUSTOM.y;
	cloudy = smoothstep(0.38, 0.55, INSTANCE_CUSTOM.w);
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 at = UV * 2.0 - 1.0;
	float disc = max(0.0, 1.0 - dot(at, at));
	float curl = grain(vec3(world.xz * 0.55, seed * 0.06 + TIME * 0.02));
	float thread = 1.0 - abs(grain(vec3(world.xz * 0.38 + curl * 0.35, seed * 0.03)) * 2.0 - 1.0) * 4.0;
	float veil = disc * disc * mix(1.0, clamp(thread, 0.35, 1.0), cloudy);
	vec3 color = mix(tint.rgb, vec3(0.85, 0.80, 0.62), 0.38) * (SUN_COLOR * (0.45 + 0.4 * caustic(world, TIME)) + SKY_COLOR) * 0.75;
	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = veil * mix(0.13, 0.17, cloudy) * smoothstep(0.0, 0.7, tint.a) * smoothstep(1.0, 0.88, tint.a) * overhead(world);
}
