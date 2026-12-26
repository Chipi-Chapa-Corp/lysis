shader_type canvas_item;

#include "res://shaders/ocean.gdshaderinc"

uniform vec2 frame = vec2(1920.0, 1080.0);
uniform vec2 center = vec2(1280.0, 540.0);
uniform float aperture = 620.0;
uniform vec3 ink = vec3(0.003, 0.026, 0.038);
uniform sampler2D scene : hint_screen_texture, filter_linear, repeat_disable;

void fragment() {
	vec2 q = UV * frame - center;
	vec2 out_dir = normalize(q);
	float swell = (grain(vec3(out_dir * 0.16, TIME * 0.025)) - 0.5) * 30.0;
	float rim = length(q) - aperture + swell;

	float bend = smoothstep(-210.0, 10.0, rim);
	vec2 pull = out_dir * bend * bend * 64.0 / frame;
	vec3 water = vec3(
		textureLod(scene, SCREEN_UV - pull * 0.97, 0.0).r,
		textureLod(scene, SCREEN_UV - pull, 0.0).g,
		textureLod(scene, SCREEN_UV - pull * 1.03, 0.0).b);

	float inner = 0.24 * smoothstep(-aperture, 0.0, rim);
	float shade = max(inner, 0.975 * smoothstep(-135.0, 48.0, rim));

	float lit_side = 0.35 + 0.65 * smoothstep(-0.5, 0.9, dot(out_dir, vec2(-0.45, -0.89)));
	float shimmer = (0.30 + 0.45 * strands(vec3(out_dir * 0.55, TIME * 0.035 + rim * 0.0009), 4.0)) * lit_side;
	float shoulder = exp(-pow((rim + 34.0) / 26.0, 2.0));
	float mist = exp(-pow((rim + 26.0) / 74.0, 2.0));
	vec3 caustics = vec3(0.40, 0.86, 0.82) * shoulder * shimmer * 0.34 + vec3(0.04, 0.26, 0.27) * mist * (0.20 + 0.55 * shimmer);

	COLOR = vec4(mix(water, ink, shade) + caustics, 1.0);
}
