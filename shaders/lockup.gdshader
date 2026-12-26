shader_type canvas_item;

uniform vec2 frame = vec2(760.0, 250.0);
uniform vec2 origin = vec2(30.0, 34.0);
uniform float cap = 168.0;
uniform float grown : hint_range(0.0, 1.0) = 1.0;
uniform vec3 light = vec3(0.910, 0.955, 0.900);
uniform vec3 glow = vec3(0.300, 0.800, 0.780);

const float LEAFLET = 0.052;
const float BOWL = 0.25;
const vec2 RUPTURE = vec2(3.637, 0.144);
const vec2 LAST_BOWL = vec2(3.410, 0.250);

float stroke(vec2 p, vec2 a, vec2 b) {
	vec2 along = b - a;
	return length(p - a - along * clamp(dot(p - a, along) / dot(along, along), 0.0, 1.0));
}

float bowl(vec2 p, vec2 c, float middle, float half_span) {
	vec2 q = p - c;
	float turn = atan(q.y, q.x) - middle;
	turn = clamp(turn - TAU * round(turn / TAU), -half_span, half_span) + middle;
	return length(q - vec2(cos(turn), sin(turn)) * BOWL);
}

float letter_s(vec2 p, float x) {
	return min(bowl(p, vec2(x, 0.25), radians(-147.5), radians(122.5)), bowl(p, vec2(x, 0.75), radians(32.5), radians(122.5)));
}

float skeleton(vec2 p) {
	float d = min(stroke(p, vec2(0.0, 0.0), vec2(0.0, 1.0)), stroke(p, vec2(0.0, 1.0), vec2(0.46, 1.0)));
	d = min(d, min(stroke(p, vec2(0.76, 0.0), vec2(1.07, 0.52)), stroke(p, vec2(1.38, 0.0), vec2(1.07, 0.52))));
	d = min(d, stroke(p, vec2(1.07, 0.52), vec2(1.07, 1.0)));
	d = min(d, letter_s(p, 1.99));
	d = min(d, stroke(p, vec2(2.70, 0.0), vec2(2.70, 1.0)));
	return min(d, letter_s(p, LAST_BOWL.x));
}

void fragment() {
	vec2 p = (UV * frame - origin) / cap;
	float ripple = 0.0014 * sin(p.x * 5.0 + TIME * 1.1) * sin(p.y * 4.0 - TIME * 0.8);
	float near = 1.0 - smoothstep(0.0, 0.46, length(p - RUPTURE));
	float opened = near * smoothstep(0.55, 1.0, grown);
	float gap = (skeleton(p) - LEAFLET * (1.0 + 0.55 * opened * opened) + ripple) * cap;

	vec2 spoke = p - LAST_BOWL;
	float beads = 0.5 + 0.5 * cos(atan(spoke.y, spoke.x) * 46.0);
	float torn = mix(1.0, smoothstep(opened * 0.92 - 0.12, opened * 0.92 + 0.12, beads), smoothstep(0.05, 0.35, opened));
	float drawn = smoothstep(0.0, 0.10, grown * 1.25 - p.x / 3.66 * 0.62 - 0.02);

	float edge = 1.0 - smoothstep(0.7 + opened * 0.8, 1.6 + opened * 0.8, abs(gap));
	float lumen = (1.0 - smoothstep(-1.0, 0.0, gap)) * mix(0.13, 0.0, opened);
	float halo = exp(-max(gap, 0.0) / 7.0) * smoothstep(40.0, 0.0, gap) * 0.16 * (1.0 - 0.6 * opened);
	float solid = max(edge * torn, lumen);
	COLOR = vec4(mix(glow, light, clamp(solid * 2.4, 0.0, 1.0)), max(solid, halo) * drawn);
}
