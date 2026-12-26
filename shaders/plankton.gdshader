shader_type spatial;
render_mode unshaded, cull_front, blend_mix, depth_draw_always, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

varying flat vec4 frame;
varying flat vec4 what;
varying flat vec3 box;
varying vec3 local_eye;
varying vec3 local_point;
varying flat vec3 center;

vec3 kind_box(int kind) {
	if (kind == 0) {
		return vec3(0.98, 0.98, 0.98);
	} else if (kind == 1) {
		return vec3(1.68, 0.56, 0.68);
	} else if (kind == 2) {
		return vec3(1.48, 0.80, 0.85);
	} else if (kind == 3) {
		return vec3(1.50, 0.92, 0.92);
	} else if (kind == 4) {
		return vec3(1.66, 0.76, 0.92);
	} else if (kind == 5) {
		return vec3(1.06, 0.76, 1.06);
	} else if (kind == 7) {
		return vec3(1.58, 0.36, 0.42);
	}
	return vec3(1.38, 0.96, 1.12);
}

void vertex() {
	vec3 axis = MODEL_MATRIX[0].xyz;
	float size = length(axis);
	center = MODEL_MATRIX[3].xyz;
	frame = vec4(axis.xz / size, size, 0.0);
	what = INSTANCE_CUSTOM;
	box = kind_box(int(what.x + 0.5));
	VERTEX *= box;
	local_point = VERTEX;
	vec3 e = (CAMERA_POSITION_WORLD - center) / size;
	local_eye = vec3(e.x * frame.x + e.z * frame.y, e.y, -e.x * frame.y + e.z * frame.x);
}

vec3 to_world(vec3 v) {
	return vec3(v.x * frame.x - v.z * frame.y, v.y, v.x * frame.y + v.z * frame.x);
}

float capsule(vec3 p, vec3 a, vec3 b, float ra, float rb) {
	vec3 ab = b - a;
	float t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
	return length(p - a - ab * t) - mix(ra, rb, t);
}

float euglena(vec3 p) {
	float wave = what.y * 1.6;
	p.z += 0.16 * sin(p.x * 2.6 - wave) * smoothstep(0.6, -1.0, p.x);
	p.x += 0.05;
	float u = clamp(p.x, -1.05, 0.72);
	float r = 0.30 * sqrt(max((0.80 - u) * (u + 1.12), 0.0)) * 1.08 * smoothstep(-1.25, -0.2, u);
	float ribs = 0.010 * sin(atan(p.y, p.z) * 11.0 + p.x * 7.0);
	float body = (length(vec3(p.x - u, p.yz)) - r - 0.015 - ribs) * 0.72;
	vec3 f = p - vec3(0.68, 0.0, 0.05);
	float a = clamp(f.x, 0.0, 0.85);
	f.z -= 0.20 * sin(a * 7.0 - wave * 2.6) * a;
	f.y -= 0.10 * cos(a * 6.0 - wave * 2.6) * a;
	float whip = length(vec3(f.x - a, f.yz)) - 0.022;
	return min(body, whip * 0.7);
}

float egg(vec3 p, vec3 r) {
	vec3 inv_r = 1.0 / r;
	vec3 q = p * inv_r;
	float k = length(q);
	return k * (k - 1.0) / max(length(q * inv_r), 1e-4);
}

float slipper(vec3 p) {
	p.yz = turn(what.y * 0.5) * p.yz;
	p.z += 0.10 * sin(p.x * 2.2 + 0.6);
	float taper = 0.44 - 0.09 * p.x;
	float d = egg(p, vec3(1.22, taper, taper));
	float groove = egg(p - vec3(0.38, 0.40, 0.10 - 0.25 * (p.x - 0.4)), vec3(0.62, 0.17, 0.13));
	return smax(d, -groove, 0.12) * 0.85;
}

float hunter(vec3 p) {
	float barrel = egg(p - vec3(-0.10, 0.0, 0.0), vec3(0.88, 0.60, 0.60));
	float snout = capsule(p, vec3(0.45, 0.0, 0.0), vec3(1.10, 0.0, 0.0), 0.30, 0.07);
	float belts = 0.035 * (exp(-260.0 * pow(p.x - 0.42, 2.0)) + exp(-260.0 * pow(p.x + 0.32, 2.0)));
	return (smin(barrel, snout, 0.22) - belts) * 0.85;
}

float daughter(vec3 p) {
	float d = egg(p, vec3(0.98, 0.50, 0.58 - 0.10 * p.x));
	return min(d, capsule(p, vec3(0.90, 0.0, 0.0), vec3(1.45, 0.0, 0.0), 0.10, 0.01)) * 0.85;
}

float scrap(vec3 p) {
	vec3 seat = vec3(fract(what.y * 0.037), 0.0, 0.0);
	float lumps = grain(p * 0.28 + seat) - 0.5;
	return (egg(p, vec3(0.95, 0.60, 0.72)) + lumps * 0.75 + 0.06) * 0.7;
}

float lipid(vec3 p) {
	float t = what.y;
	float d = length(p) - 0.62;
	d = smin(d, length(p - vec3(0.52, 0.12, 0.30 + 0.05 * sin(t))) - 0.34, 0.18);
	d = smin(d, length(p - vec3(-0.44, -0.05, 0.42)) - 0.30 - 0.03 * sin(t * 1.3), 0.18);
	d = smin(d, length(p - vec3(-0.18, 0.10, -0.62)) - 0.26, 0.18);
	return d;
}

float needle(vec3 p) {
	p.z += 0.04 * sin(p.x * 7.0 - TIME * 28.0) * smoothstep(0.2, -1.3, p.x);
	float shaft = capsule(p, vec3(-1.435, 0.0, 0.0), vec3(1.35, 0.0, 0.0), 0.015, 0.14);
	float point = length(p.yz) - (1.55 - p.x) * 0.2;
	return smax(shaft, point, 0.06) * 0.9;
}

float field(vec3 p, int kind) {
	if (kind == 0) {
		return length(p) - 0.92;
	} else if (kind == 1) {
		return euglena(p);
	} else if (kind == 2) {
		return slipper(p);
	} else if (kind == 3) {
		return hunter(p);
	} else if (kind == 4) {
		return daughter(p);
	} else if (kind == 5) {
		return lipid(p);
	} else if (kind == 7) {
		return needle(p);
	}
	return scrap(p);
}

float fringe(int kind, vec3 p, float gap) {
	float reach = kind == 3 ? 0.30 : 0.20;
	float zone = 1.0;
	if (kind == 3) {
		zone = smoothstep(0.13, 0.05, min(abs(p.x - 0.42), abs(p.x + 0.32)));
	} else if (kind != 2 && kind != 4) {
		return 0.0;
	}
	float around = kind == 3 ? p.x * 34.0 : atan(p.z * 1.9, p.x) * 30.0;
	float hairs = smoothstep(0.15, 0.85, sin(around + gap * 9.0 * sin(what.y * 3.0 + p.x * 5.0)));
	return zone * hairs * (1.0 - smoothstep(0.0, reach, gap)) * 0.65;
}

vec3 slope(vec3 p, int kind) {
	vec3 n = vec3(0.0, 1e-5, 0.0);
	int zero = min(int(TIME), 0);
	for (int i = zero; i < 4; i++) {
		vec3 k = 2.0 * vec3(float(((i + 3) >> 1) & 1), float((i >> 1) & 1), float(i & 1)) - 1.0;
		n += k * field(p + k * 0.012, kind);
	}
	return normalize(n);
}

float heart(vec3 p, vec3 dir, vec3 at, float r) {
	vec3 to = at - p;
	float miss = length(to - dir * dot(to, dir)) / r;
	return sqrt(max(1.0 - miss * miss, 0.0));
}

float beads(vec3 n) {
	return smoothstep(0.22, 0.10, cells(n * 0.95));
}

void fragment() {
	if (what.z > 0.07) {
		discard;
	}
	int kind = int(what.x + 0.5);
	vec3 dir = normalize(local_point - local_eye);
	float pixel = max(length(fwidth(dir)) * 0.7, 0.0002);
	float t;
	float cover;
	float cilia = 0.0;
	vec3 p;
	vec3 n;

	if (kind == 0) {
		float b = dot(local_eye, dir);
		float closest_t = max(-b, 0.0);
		vec3 cp = local_eye + dir * closest_t;
		float d = length(cp) - 0.92;
		float disc = b * b - (dot(local_eye, local_eye) - 0.92 * 0.92);
		if (disc >= 0.0) {
			t = max(-b - sqrt(disc), 0.0);
			cover = 1.0;
		} else {
			float ratio = d / (pixel * closest_t);
			if (ratio > 1.4) {
				discard;
			}
			t = closest_t;
			cover = clamp(1.4 - ratio, 0.0, 1.0);
		}
		p = local_eye + dir * t;
		n = normalize(p);
	} else {
		vec3 inv = 1.0 / dir;
		vec3 enter = min((-box - local_eye) * inv, (box - local_eye) * inv);
		vec3 husk = box * 1.15;
		vec2 span = crossing(local_eye / husk, dir / husk);
		float t0 = max(max(max(enter.x, enter.y), max(enter.z, 0.0)), span.x);
		float far = min(length(local_point - local_eye), span.y);
		if (t0 > far) {
			discard;
		}
		float closest = 1e3;
		float closest_t = t0;
		float gap = 1e3;
		float gap_t = t0;
		bool hit = false;
		t = t0;
		for (int i = 0; i < 20 && t < far; i++) {
			float d = field(local_eye + dir * t, kind);
			if (d < gap) {
				gap = d;
				gap_t = t;
			}
			float ratio = d / (pixel * t);
			if (ratio < closest) {
				closest = ratio;
				closest_t = t;
			}
			if (ratio < 0.55) {
				hit = true;
				break;
			}
			t += max(d * 0.98, pixel * t * 0.50);
		}
		float edge_cover = clamp(1.4 - closest, 0.0, 1.0);
		cilia = hit ? 0.0 : fringe(kind, local_eye + dir * gap_t, gap) * (1.0 - edge_cover);
		if (!hit && edge_cover + cilia < 0.01) {
			discard;
		}
		t = hit ? t : (edge_cover > 0.0 ? closest_t : gap_t);
		cover = hit ? 1.0 : edge_cover + cilia;
		p = local_eye + dir * t;
		n = slope(p, kind);
	}

	vec3 world = center + to_world(p) * frame.z;
	float over = overhead(world);
	if (over < 0.35) {
		discard;
	}
	vec3 v = -dir;
	float facing = clamp(dot(n, v), 0.0, 1.0);
	float omf = 1.0 - facing;
	float rim = omf * omf * sqrt(omf);

	float fine = grain(p * 0.9);
	float micro = kind == 6 || kind > 7 ? grain(p * 2.7) : 0.5;
	float specks = (kind >= 2 && kind <= 4) || kind == 6 || kind > 7 ? smoothstep(0.17, 0.07, cells(p * 0.9 + vec3(what.y * 0.01, 0.0, 0.0))) : 0.0;
	vec3 albedo = vec3(0.1);
	vec3 through = vec3(0.0);
	vec3 glow = vec3(0.0);
	float rough = 0.3;
	float alpha = 1.0;
	if (kind == 0) {
		float roll = what.y * 0.05;
		mat2 rot = turn(roll);
		mat2 inv_rot = turn(-roll);
		vec3 front = n;
		front.xz = rot * front.xz;
		vec3 back = p + dir * (2.0 * 0.92 * facing);
		back.xz = rot * back.xz;
		float near_beads = beads(front);
		float far_beads = beads(normalize(back)) * 0.45;
		float inner = 0.0;
		for (float i = 0.0; i < 5.0; i += 1.0) {
			vec3 c = vec3(sin(i * 2.4), cos(i * 1.7 + 0.4), sin(i * 4.1 + 1.0)) * 0.48;
			c.xz = inv_rot * c.xz;
			vec3 to = c - p;
			float along = dot(to, dir);
			float miss = length(to - dir * along) / (0.17 + 0.04 * sin(i * 7.0));
			if (miss < 1.0) {
				inner = max(inner, sqrt(1.0 - miss * miss) * (0.65 + 0.35 * step(0.55, cells(vec3(miss * 0.3, i, along * 0.4)))));
			}
		}
		albedo = mix(vec3(0.03, 0.10, 0.04), vec3(0.20, 0.42, 0.06), near_beads);
		through = vec3(0.10, 0.24, 0.04) * (0.25 + near_beads + far_beads);
		glow = vec3(0.05, 0.13, 0.02) * inner;
		albedo = mix(albedo, vec3(0.10, 0.26, 0.03), inner * 0.8);
		alpha = clamp(0.30 + rim * 0.6 + near_beads * 0.5 + far_beads * 0.4 + inner * 0.55, 0.0, 1.0);
		rough = 0.12;
	} else if (kind == 1) {
		float chloro = smoothstep(0.42, 0.58, grain(p * 1.4 + 0.3));
		float spot = smoothstep(0.14, 0.06, length(p - vec3(0.50, 0.12, 0.10)));
		albedo = mix(vec3(0.34, 0.25, 0.08), vec3(0.10, 0.24, 0.05), chloro);
		albedo = mix(albedo, vec3(0.55, 0.04, 0.02), spot);
		through = vec3(0.26, 0.22, 0.05);
		glow = vec3(0.7, 0.06, 0.02) * spot;
		rough = 0.2;
	} else if (kind == 2) {
		float core = heart(p, dir, vec3(-0.15, 0.0, 0.05), 0.30);
		float pulse = 0.10 + 0.07 * sin(what.y * 0.8);
		float vacuoles = max(heart(p, dir, vec3(0.62, 0.0, -0.08), pulse), heart(p, dir, vec3(-0.72, 0.0, 0.05), 0.24 - pulse));
		albedo = mix(vec3(0.40, 0.34, 0.20), vec3(0.62, 0.56, 0.36), specks) * (0.5 + fine);
		albedo = mix(albedo, vec3(0.42, 0.16, 0.10), core * 0.8);
		albedo = mix(albedo, vec3(0.30, 0.62, 0.66), vacuoles * 0.7);
		through = vec3(0.30, 0.24, 0.12);
		alpha = clamp(0.62 + rim * 0.6 + core * 0.3 + specks * 0.3, 0.0, 1.0);
		rough = 0.16;
	} else if (kind == 3) {
		float belt = smoothstep(0.10, 0.03, min(abs(p.x - 0.42), abs(p.x + 0.32)));
		float core = heart(p, dir, vec3(-0.12, 0.0, 0.0), 0.34);
		albedo = mix(vec3(0.42, 0.05, 0.06), vec3(0.72, 0.24, 0.14), specks) * (0.4 + 1.2 * fine);
		albedo = mix(albedo, vec3(0.80, 0.62, 0.42), max(belt, smoothstep(0.86, 1.0, p.x)) * 0.8);
		through = vec3(0.40, 0.05, 0.04);
		glow = vec3(1.0, 0.08, 0.03) * core * 0.30;
		alpha = clamp(0.80 + rim * 0.4 + core * 0.2, 0.0, 1.0);
		rough = 0.18;
	} else if (kind == 4) {
		float core = heart(p, dir, vec3(-0.10, 0.0, 0.0), 0.27);
		albedo = mix(vec3(0.44, 0.21, 0.07), vec3(0.75, 0.52, 0.26), specks) * (0.5 + fine);
		albedo = mix(albedo, vec3(0.55, 0.48, 0.36), smoothstep(0.95, 1.1, p.x));
		through = vec3(0.34, 0.16, 0.05);
		glow = vec3(1.0, 0.24, 0.04) * core * 0.35;
		alpha = clamp(0.62 + rim * 0.6 + core * 0.4, 0.0, 1.0);
		rough = 0.16;
	} else if (kind == 5) {
		float core = smoothstep(0.55, 0.0, length(p.xz));
		albedo = vec3(0.42, 0.21, 0.045);
		through = vec3(0.50, 0.24, 0.05) * (0.55 + 0.45 * facing);
		glow = vec3(0.50, 0.19, 0.02) * (core * 0.45 + smoothstep(0.55, 0.7, fine) * 0.3);
		alpha = clamp(0.55 + rim * 0.5 + core * 0.4, 0.0, 1.0);
		rough = 0.07;
	} else if (kind == 7) {
		float tip = smoothstep(-0.6, 1.2, p.x);
		float core = smoothstep(0.78, 1.0, facing);
		vec3 pearl = mix(vec3(0.06, 0.17, 0.17), vec3(0.62, 0.66, 0.56), omf);
		vec3 calm = mix(vec3(1.10, 0.42, 0.05), vec3(0.10, 0.62, 0.52), tip);
		vec3 charged = mix(vec3(0.55, 0.10, 3.2), vec3(0.02, 1.3, 2.8), tip);
		albedo = mix(vec3(0.22, 0.10, 0.03), pearl, tip);
		through = mix(mix(vec3(0.42, 0.18, 0.04), vec3(0.08, 0.24, 0.23), tip), charged * 0.3, what.y);
		glow = mix(calm, charged, what.y) * core;
		alpha = clamp(0.45 + rim * 0.55 + smoothstep(-0.2, 1.2, p.x) * 0.45, 0.0, 1.0);
		rough = 0.06;
	} else {
		albedo = mix(vec3(0.42, 0.13, 0.08), vec3(0.74, 0.42, 0.27), smoothstep(0.35, 0.65, fine)) * (0.6 + 0.6 * micro);
		albedo = mix(albedo, vec3(0.80, 0.55, 0.32), specks * 0.7);
		through = vec3(0.42, 0.08, 0.05);
		alpha = clamp(0.78 + rim * 0.4, 0.0, 1.0);
		rough = 0.10;
	}
	albedo = mix(albedo, vec3(0.75, 0.80, 0.62), cilia / max(cover, 0.01));

	if (kind != 0 && kind != 5 && kind != 7 && pixel * t < 0.025) {
		vec3 gp = p * 2.0;
		float g0 = grain(gp);
		vec3 bump = vec3(grain(gp + vec3(0.012, 0.0, 0.0)), grain(gp + vec3(0.0, 0.012, 0.0)), grain(gp + vec3(0.0, 0.0, 0.012))) - g0;
		n = normalize(n - (bump - n * dot(bump, n)) * 1.6);
	}
	vec3 wn = to_world(n);
	vec3 wv = normalize(CAMERA_POSITION_WORLD - world);
	float ao = clamp(0.80 + 0.45 * n.y, 0.3, 1.0) * (kind == 0 || pixel * t >= 0.032 ? 1.0 : clamp(field(p + n * 0.12, kind) / 0.12, 0.35, 1.0));
	vec3 color = lit(world, wn, wv, albedo * 0.75, rough, 0.045, ao, 1.0, through * 0.32, TIME) + glow;
	color += vec3(0.05, 0.22, 0.25) * rim * 0.6;

	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = over * cover * alpha * (1.0 - smoothstep(0.02, 0.08, what.z));
	vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * vec4(world, 1.0);
	DEPTH = clip.z / clip.w;
}
