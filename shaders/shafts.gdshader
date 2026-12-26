shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, depth_test_disabled, cull_disabled, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	vec2 uv = vec2(SCREEN_UV.x, 1.0 - SCREEN_UV.y);
	float aspect = VIEWPORT_SIZE.x / VIEWPORT_SIZE.y;
	vec2 ray = (uv - vec2(0.42, 1.55)) * vec2(aspect, 1.0);
	float r2 = dot(ray, ray);
	vec3 color = water_color(uv.y) * 0.10;
	if (r2 < 3.4225) {
		float falloff = smoothstep(1.85, 0.45, sqrt(r2));
		float slope_x = ray.x / -ray.y;
		float a = abs(slope_x) <= 1.0 ? slope_x / (1.0 + 0.28 * slope_x * slope_x) : sign(slope_x) * 1.5707963 - slope_x / (slope_x * slope_x + 0.28);
		float angle = a + ocean_focus.x * 0.012;
		float beams = grain(vec3(angle * 0.85, TIME * 0.012, 0.2)) * 0.62 + grain(vec3(angle * 2.6, TIME * 0.02, 0.6)) * 0.38;
		beams = smoothstep(0.42, 0.78, beams);
		float power = beams * falloff * falloff;
		if (power > 0.005) {
			float dust = 0.75 + 0.5 * grain(vec3(uv * vec2(aspect, 1.0) * 0.8 + ocean_focus.xz * 0.02, TIME * 0.02));
			color += vec3(0.030, 0.105, 0.112) * power * dust * 0.95;
		}
	}
	ALBEDO = color;
}
