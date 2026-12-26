shader_type canvas_item;
render_mode blend_mix;

uniform float hurt = 0.0;
uniform float frail = 0.0;
uniform float stopped = 0.0;
uniform float lurking = 0.0;

const vec3 CRIMSON = vec3(0.44, 0.014, 0.030);

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float reach = dot(q, q);
	bool plain = hurt <= 0.001 && frail <= 0.001 && stopped <= 0.001 && lurking <= 0.001;
	if (plain) {
		if (reach <= 0.55) {
			discard;
		}
		COLOR = vec4(0.0, 0.0, 0.0, smoothstep(0.55, 1.65, reach) * 0.55);
	} else {
		float edge = smoothstep(0.55, 1.65, reach);
		float dist = sqrt(reach);
		float iris = stopped > 0.001 ? stopped * 0.94 * smoothstep(0.60, 0.98, dist) : 0.0;
		float canopy = lurking > 0.001 ? lurking * 0.62 * smoothstep(0.10, 1.05, dist) : 0.0;
		float glow = 0.0;
		if (hurt > 0.001 || frail > 0.001) {
			float beat = 0.82 + 0.18 * sin(TIME * 4.5);
			float alarm = max(hurt * 0.8, sqrt(frail) * beat);
			float angle = atan(q.y, q.x);
			float swell = 0.07 * sin(angle * 3.0 + TIME * 0.7) + 0.05 * sin(angle * 7.0 - TIME * 1.1);
			glow = 0.8 * alarm * smoothstep(0.50, 1.55, reach + swell) * (1.0 - iris);
		}
		float shade = max(max(iris, canopy), edge * 0.55);
		float cover = mix(shade, 1.0, glow);
		if (cover < 0.001) {
			discard;
		}
		COLOR = vec4(mix(vec3(0.0, 0.010, 0.006) * canopy, CRIMSON, glow / cover), cover);
	}
}
