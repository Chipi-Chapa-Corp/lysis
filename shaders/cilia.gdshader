shader_type spatial;
render_mode unshaded, cull_disabled, blend_mix, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

const int NODES = 24;
const float HALF_LENGTH = 1.12;
const float HALF_WIDTH = 0.64;
const float TAPER = 0.17;

uniform vec2 shift[24];
uniform float cover[24];
uniform vec3 membrane : source_color = vec3(0.90, 0.72, 0.45);
uniform float stroke = 0.0;
uniform float effort = 0.0;
uniform float steer = 0.0;
uniform float lysis = 0.0;
uniform float lurking = 0.0;
uniform vec2 rupture = vec2(0.0);

varying vec3 world;
varying float along;

void vertex() {
	float m = UV.x * TAU;
	float a = UV.y;
	float scatter = hash1(UV.x * 97.0 + UV2.y * 13.0);
	float f = UV.x * float(NODES);
	int i = int(f);
	if (i >= NODES) {
		i -= NODES;
	}
	int j = i + 1;
	if (j >= NODES) {
		j = 0;
	}
	float cm = cos(m);
	float sm = sin(m);
	vec2 base_rim = vec2(cm * HALF_LENGTH, sm * HALF_WIDTH * (1.0 - TAPER * cm));
	vec2 ring = base_rim + mix(shift[i], shift[j], f - floor(f));
	vec2 tangent = normalize(vec2(-sm * HALF_LENGTH, HALF_WIDTH * (cm - TAPER * (cm * cm - sm * sm))));
	vec2 normal = vec2(tangent.y, -tangent.x);
	float tilt = (UV2.y - 0.8) * 0.42 + (scatter - 0.5) * 0.12;
	float ct = cos(tilt);
	float st = sin(tilt);
	vec3 root = vec3(ring.x * ct, 0.42 * st, ring.y * ct);
	vec3 out_dir = normalize(vec3(normal.x * ct, st * 1.3, normal.y * ct));

	float side = sign(ring.y);
	float drive = clamp(effort - side * steer * 0.6, 0.0, 1.0);
	float phase = stroke + root.x * 7.5 + scatter * 0.5;
	float swing = 0.30 + (0.28 + 0.55 * drive) * sin(phase + a * -0.9);
	vec3 back = vec3(-1.0, 0.0, 0.0);
	back = normalize(back - out_dir * dot(back, out_dir) + vec3(0.0, 0.0, 1e-3));
	float size = 0.20 * (0.75 + 0.5 * scatter) * (1.0 - mix(cover[i], cover[j], f - floor(f))) * step(lysis * 3.4, length(base_rim - rupture) + 0.25 * scatter + step(lysis, 0.0));
	vec3 along_dir = out_dir * cos(swing * a) + back * sin(swing * a);
	vec3 at = root + along_dir * (size * a);

	vec3 to_eye = CAMERA_POSITION_WORLD - MODEL_MATRIX[3].xyz;
	vec3 mx = MODEL_MATRIX[0].xyz;
	vec3 my = MODEL_MATRIX[1].xyz;
	vec3 mz = MODEL_MATRIX[2].xyz;
	vec3 eye = vec3(dot(to_eye, mx) / dot(mx, mx), dot(to_eye, my) / dot(my, my), dot(to_eye, mz) / dot(mz, mz));
	vec3 across = normalize(cross(along_dir, eye - at));
	VERTEX = at + across * (UV2.x * 0.0085 * (1.0 - 0.75 * a) * step(0.02, size));
	along = a;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec3 color = mix(membrane, vec3(0.75, 0.95, 0.95), 0.25) * (SUN_COLOR * (0.45 + 0.5 * caustic(world, TIME)) + SKY_COLOR) * 0.34;
	ALBEDO = submerge(lurk(color, lurking), world, 1.0 - SCREEN_UV.y);
	ALPHA = mix(0.46, 0.05, along) * overhead(world);
}
