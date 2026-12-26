shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, depth_test_disabled, cull_disabled, shadows_disabled, fog_disabled;

void fragment() {
	float across = abs(UV.y * 2.0 - 1.0);
	float core = smoothstep(0.30, 0.05, across);
	float halo = pow(1.0 - across, 3.0);
	ALBEDO = (vec3(0.40, 0.24, 1.0) * halo * 1.5 + vec3(0.86, 0.80, 1.0) * core * 4.0) * COLOR.a;
}
