shader_type spatial;
render_mode unshaded, cull_front, blend_mix, depth_draw_always, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

const vec3 QUARTZ_BOX = vec3(1.12, 0.75, 1.12);
const vec3 FRUSTULE_BOX = vec3(1.12, 0.40, 1.12);
const mat2 SPOT_STEP = mat2(vec2(-0.73739372, 0.67546318), vec2(-0.67546318, -0.73739372));

const vec3 QUARTZ_FACES[11] = {
	vec3(0.385453, 0.922727, 0.000000),
	vec3(-0.472103, 0.768182, 0.432453),
	vec3(0.069088, 0.613636, -0.786560),
	vec3(0.540453, 0.459091, 0.705086),
	vec3(-0.937913, 0.304545, -0.166046),
	vec3(0.834307, 0.150000, -0.530502),
	vec3(-0.259815, -0.004545, 0.965648),
	vec3(-0.454811, -0.159091, -0.876263),
	vec3(0.891830, -0.313636, 0.325992),
	vec3(-0.816893, -0.468182, 0.336885),
	vec3(0.331894, -0.622727, -0.708560)
};

varying flat vec4 frame;
varying flat vec4 what;
varying flat vec3 center;
varying flat vec2 seed_cs;
varying flat vec4 qcut0;
varying flat vec4 qcut1;
varying flat vec3 qcut2;
varying flat vec3 box;
varying vec3 local_eye;
varying vec3 local_point;

void vertex() {
	vec3 axis = MODEL_MATRIX[0].xyz;
	float size = length(axis);
	center = MODEL_MATRIX[3].xyz;
	frame = vec4(axis.xz / size, size, 0.0);
	what = INSTANCE_CUSTOM;
	float s = what.y * 40.0;
	seed_cs = vec2(cos(s), sin(s));
	qcut0 = vec4(
		mix(0.80, 0.97, hash1(0.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[0].y)),
		mix(0.80, 0.97, hash1(1.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[1].y)),
		mix(0.80, 0.97, hash1(2.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[2].y)),
		mix(0.80, 0.97, hash1(3.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[3].y))
	);
	qcut1 = vec4(
		mix(0.80, 0.97, hash1(4.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[4].y)),
		mix(0.80, 0.97, hash1(5.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[5].y)),
		mix(0.80, 0.97, hash1(6.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[6].y)),
		mix(0.80, 0.97, hash1(7.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[7].y))
	);
	qcut2 = vec3(
		mix(0.80, 0.97, hash1(8.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[8].y)),
		mix(0.80, 0.97, hash1(9.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[9].y)),
		mix(0.80, 0.97, hash1(10.0 + s)) * mix(1.0, 0.70, abs(QUARTZ_FACES[10].y))
	);
	box = what.x < 0.5 ? QUARTZ_BOX : FRUSTULE_BOX;
	VERTEX *= box;
	local_point = VERTEX;
	vec3 e = (CAMERA_POSITION_WORLD - center) / size;
	local_eye = vec3(e.x * frame.x + e.z * frame.y, e.y, -e.x * frame.y + e.z * frame.x);
}

vec3 to_world(vec3 v) {
	return vec3(v.x * frame.x - v.z * frame.y, v.y, v.x * frame.y + v.z * frame.x);
}

float quartz(vec3 p) {
	vec3 pr = vec3(p.x * seed_cs.x + p.z * seed_cs.y, p.y, -p.x * seed_cs.y + p.z * seed_cs.x);
	float d = length(p * vec3(1.0, 1.35, 1.0)) - 1.0;
	d = smax(d, dot(pr, QUARTZ_FACES[0]) - qcut0.x, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[1]) - qcut0.y, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[2]) - qcut0.z, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[3]) - qcut0.w, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[4]) - qcut1.x, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[5]) - qcut1.y, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[6]) - qcut1.z, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[7]) - qcut1.w, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[8]) - qcut2.x, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[9]) - qcut2.y, 0.025);
	d = smax(d, dot(pr, QUARTZ_FACES[10]) - qcut2.z, 0.025);
	if (d > -0.18 && d < 0.18) {
		d += (grain(p * 0.8 + what.y * 40.0) - 0.5) * 0.05;
	}
	return d;
}

float frustule(vec3 p) {
	float r = length(p.xz);
	float coarse = max(abs(p.y) - 0.34, r - 1.08);
	if (coarse > 0.12) {
		return coarse;
	}
	float dome = 0.30 - 0.09 * r * r;
	float valve = smax(abs(p.y) - dome, r - 0.95, 0.10);
	float girdle = length(vec2(r - 0.95, max(abs(p.y) - 0.13, 0.0))) - 0.035;
	float around = atan(p.z, p.x);
	float ribs = 0.012 * smoothstep(0.35, 0.9, sin(around * 36.0)) * smoothstep(0.25, 0.7, r);
	float sector = round(around * (14.0 / TAU)) * (TAU / 14.0);
	vec2 dir = vec2(cos(sector), sin(sector));
	vec2 local = vec2(dot(p.xz, dir) - 0.95, dot(p.xz, vec2(-dir.y, dir.x)));
	float thorns = length(vec3(local.x - clamp(local.x, 0.0, 0.11), p.y, local.y)) - 0.030 + 0.16 * max(local.x, 0.0);
	float d = min(min(valve - ribs, girdle), thorns);
	float missing = what.z * 0.9;
	if (missing > 0.02 && d < 0.25) {
		float bites = grain(vec3(p.xz * 0.55, what.y * 3.0)) - missing * 0.75;
		d = smax(d, -bites * 0.7, 0.02);
	}
	return d;
}

float field(vec3 p) {
	return what.x < 0.5 ? quartz(p) : frustule(p);
}

vec3 slope(vec3 p) {
	vec3 n = vec3(0.0, 1e-5, 0.0);
	int zero = min(int(TIME), 0);
	for (int i = zero; i < 4; i++) {
		vec3 k = 2.0 * vec3(float(((i + 3) >> 1) & 1), float((i >> 1) & 1), float(i & 1)) - 1.0;
		n += k * field(p + k * 0.004);
	}
	return normalize(n);
}

float pores(vec2 at) {
	float r = length(at);
	float ring = r * 13.0;
	float count = max(floor(ring) * 6.0, 1.0);
	float turn_by = floor(ring) * 0.5;
	float cell = fract(atan(at.y, at.x) * (1.0 / TAU) * count + turn_by) - 0.5;
	vec2 q = vec2(cell * TAU * (floor(ring) + 0.5) / count, fract(ring) - 0.5);
	return smoothstep(0.42, 0.30, length(q)) * smoothstep(0.94, 0.88, r);
}

void fragment() {
	vec3 dir = normalize(local_point - local_eye);
	vec3 inv = 1.0 / dir;
	vec3 enter = min((-box - local_eye) * inv, (box - local_eye) * inv);
	float pixel = max(length(fwidth(dir)) * 0.7, 0.0002);
	vec3 husk = box + vec3(0.03, 0.06, 0.03);
	vec2 span = crossing(local_eye / husk, dir / husk);
	float t = max(max(max(enter.x, enter.y), max(enter.z, 0.0)), span.x);
	float far = min(length(local_point - local_eye), span.y);
	if (t > far) {
		discard;
	}
	float closest = 1e3;
	float closest_t = t;
	bool hit = false;
	for (int i = 0; i < 24 && t < far; i++) {
		float d = field(local_eye + dir * t);
		float ratio = d / (pixel * t);
		if (ratio < closest) {
			closest = ratio;
			closest_t = t;
		}
		if (ratio < 0.5) {
			hit = true;
			break;
		}
		t += max(d * 0.98, pixel * t * 0.50);
	}
	if (!hit && closest > 1.4) {
		discard;
	}
	t = hit ? t : closest_t;
	float cover = hit ? 1.0 : clamp(1.4 - closest, 0.0, 1.0);
	vec3 p = local_eye + dir * t;
	vec3 world = center + to_world(p) * frame.z;
	if (overhead(world) < 0.35) {
		discard;
	}
	vec3 n = slope(p);
	float facing = clamp(dot(n, -dir), 0.0, 1.0);
	float omf = 1.0 - facing;
	float rim = omf * omf * sqrt(omf);
	vec3 albedo;
	vec3 through;
	vec3 glow = vec3(0.0);
	float rough;
	float alpha = 1.0;
	float f0 = 0.06;
	if (what.x < 0.5) {
		vec3 bent = refract(dir, n, 0.66);
		float veins = 0.0;
		for (float i = 1.0; i < 4.0; i += 1.0) {
			vec3 inside = p + bent * i * 0.20;
			veins += smoothstep(0.54, 0.70, grain(inside * vec3(0.55, 0.9, 0.55) + what.y)) * (1.0 - i / 4.5);
		}
		veins *= 1.75;
		float fleck = smoothstep(0.12, 0.05, cells(p * 1.3 + what.y));
		float stain = smoothstep(0.30, 0.75, grain(p * 0.8 + what.y * 5.0));
		albedo = mix(vec3(0.105, 0.105, 0.09), vec3(0.17, 0.115, 0.06), stain) * (0.35 + 1.0 * grain(p * 2.1));
		albedo = mix(albedo, vec3(0.03, 0.025, 0.02), fleck * 0.7);
		through = mix(vec3(0.045, 0.060, 0.050), vec3(0.11, 0.065, 0.025), stain) * (0.3 + 0.55 * veins);
		float moss = smoothstep(0.52, 0.66, grain(p * 0.7 + 7.0)) * smoothstep(0.1, 0.7, n.y);
		albedo = mix(albedo, vec3(0.05, 0.10, 0.02) * (0.5 + 1.5 * grain(p * 5.0)), moss * 0.8);
		through *= 1.0 - moss * 0.6;
		rough = mix(0.44, 0.75, moss);
	} else {
		float r = length(p.xz);
		float holes = pores(p.xz);
		vec2 deep = p.xz + dir.xz / max(-dir.y, 0.2) * 0.30;
		float under = pores(deep) * 0.6;
		float spots = 0.0;
		float a0 = what.y * 9.0;
		vec2 sdir = vec2(cos(a0), sin(a0));
		vec2 probe = deep * 0.6 + p.xz * 0.4;
		for (float i = 0.0; i < 9.0; i += 1.0) {
			vec2 at = sdir * (0.22 + 0.055 * i);
			spots = max(spots, smoothstep(0.13, 0.08, length((probe - at) * vec2(1.0, 0.8 + 0.4 * sin(i)))));
			sdir = SPOT_STEP * sdir;
		}
		float rosette = smoothstep(0.10, 0.04, r) + smoothstep(0.03, 0.0, abs(r - 0.15)) * 0.6;
		albedo = mix(vec3(0.46, 0.40, 0.25), vec3(0.10, 0.075, 0.03), holes * 0.85);
		albedo = mix(albedo, vec3(0.50, 0.24, 0.03), spots * 0.75);
		albedo += rosette * vec3(0.18, 0.16, 0.10);
		through = vec3(0.30, 0.20, 0.06) * (0.35 + under) + vec3(0.38, 0.15, 0.01) * spots;
		alpha = clamp(0.58 + rim * 0.6 + spots * 0.35 + (1.0 - holes) * 0.20 + smoothstep(0.86, 0.93, r), 0.0, 1.0);
		rough = 0.36;
		f0 = 0.05;
	}
	vec3 wn = to_world(n);
	vec3 wv = normalize(CAMERA_POSITION_WORLD - world);
	float ao = clamp(0.80 + 0.30 * n.y, 0.35, 1.0) * clamp(field(p + n * 0.10) / 0.10, 0.4, 1.0);
	vec3 color = lit(world, wn, wv, albedo, rough, f0, ao, 1.0, through, TIME) + glow;
	color += vec3(0.05, 0.20, 0.22) * rim * 0.5;
	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = overhead(world) * cover * alpha;
	vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * vec4(world, 1.0);
	DEPTH = clip.z / clip.w;
}
