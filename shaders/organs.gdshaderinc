const int NODES = 24;
const int ORGANS = 12;
const float HALF_LENGTH = 1.12;
const float HALF_WIDTH = 0.64;
const float TAPER = 0.17;
const float INV_HALF_LENGTH = 1.0 / HALF_LENGTH;
const float INV_HALF_WIDTH = 1.0 / HALF_WIDTH;
const float INV_TAU = 1.0 / TAU;

uniform vec4 organ_what[12];
uniform vec4 organ_frame[12];
uniform vec4 organ_state[12];
uniform int organ_count = 0;
uniform float crack[24];

struct Skin {
	float d;
	float shell;
	float flesh;
	float bone;
	float sac;
	float glow;
};

Skin fuse(Skin a, Skin b, float k) {
	float h = clamp(0.5 + 0.5 * (b.d - a.d) / k, 0.0, 1.0);
	Skin s;
	s.d = mix(b.d, a.d, h) - k * h * (1.0 - h);
	s.shell = mix(b.shell, a.shell, h);
	s.flesh = mix(b.flesh, a.flesh, h);
	s.bone = mix(b.bone, a.bone, h);
	s.sac = mix(b.sac, a.sac, h);
	s.glow = mix(b.glow, a.glow, h);
	return s;
}

float ellipsoid(vec3 p, vec3 r) {
	vec3 inv_r = 1.0 / r;
	vec3 q = p * inv_r;
	float k0_sq = dot(q, q);
	vec3 qi = q * inv_r;
	return (k0_sq - sqrt(k0_sq)) * inversesqrt(max(dot(qi, qi), 1e-8));
}

float cone(vec3 p, vec3 a, vec3 b, float ra, float rb) {
	vec3 ab = b - a;
	float t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
	return length(p - a - ab * t) - mix(ra, rb, t);
}

float fast_atan2(float y, float x) {
	float ax = abs(x);
	float ay = abs(y);
	float a = min(ax, ay) / max(max(ax, ay), 1e-6);
	float s = a * a;
	float r = ((-0.0464964749 * s + 0.15931422) * s - 0.327622764) * s * a + a;
	if (ay > ax) {
		r = 1.57079637 - r;
	}
	if (x < 0.0) {
		r = 3.14159274 - r;
	}
	return y < 0.0 ? -r : r;
}

float mount_of(vec2 q) {
	float qx = q.x * INV_HALF_LENGTH;
	float x = clamp(qx, -1.0, 1.0);
	return fast_atan2(q.y / (HALF_WIDTH * (1.0 - TAPER * x)), qx);
}

float node_from_mount(float m) {
	return fract(m * INV_TAU) * float(NODES);
}

float node_of(vec2 q) {
	return node_from_mount(mount_of(q));
}

float organ_d(int i, vec3 q, float body_d) {
	vec4 what = organ_what[i];
	vec4 frame = organ_frame[i];
	vec4 state = organ_state[i];
	int kind = int(what.x + 0.5);
	float size = 1.0 + (what.y - 1.0) * 0.09 + (state.z - 1.0) * 0.45;
	float grown = what.w;
	vec2 rel = q.xz - frame.xy;
	vec3 p = vec3(dot(rel, frame.zw), q.y, dot(rel, vec2(-frame.w, frame.z)));

	if (kind == 6) {
		if (body_d > 0.50 || body_d < -0.25 || q.y > 0.55 || q.y < -0.35) {
			return max(max(body_d - 0.35, -body_d - 0.15), max(q.y - 0.45, -q.y - 0.25));
		}
		float m = mount_of(q.xz);
		float dm = m - what.z;
		dm -= TAU * round(dm * INV_TAU);
		float abs_dm = abs(dm);
		if (abs_dm > 1.25) {
			return max(body_d, 0.0) + 0.32;
		}
		float arc = 0.84 * grown;
		float rough_edge = abs_dm > arc - 0.25 ? 0.10 * (grain(vec3(q.xz * 0.9, q.y)) - 0.5) : 0.0;
		float along = dm * (1.5 / 0.84) + 0.5;
		float f = abs(fract(along) - 0.5) * 2.0;
		float thickness = 0.050 + 0.010 * what.y;
		float bulge = 0.085 + 0.012 * what.y + 0.050 * (1.0 - f * f) + 0.02 * smoothstep(0.62, 0.80, f);
		float notch = smoothstep(0.90, 1.0, f);
		float sheet = abs(body_d - bulge * grown + 0.05 * notch) - thickness * (1.0 - 0.55 * notch) * grown;
		float rim_y = 0.36 + 0.05 * (1.0 - f);
		float cover = max(q.y - rim_y * grown, -q.y - 0.24 * grown);
		float ends = (abs_dm - arc - rough_edge) * 0.62;
		float d = smax(smax(sheet, cover, 0.05), ends, 0.05);
		if (what.y > 1.5 && d < 0.25 && abs(q.y - 0.10) < 0.25) {
			float cell_dm = (fract(along) - 0.5) * (0.84 / 1.5);
			vec3 c = vec3(body_d - bulge, q.y - 0.10, cell_dm * 0.75);
			float horn = cone(c, vec3(0.0), vec3((0.10 + 0.035 * what.y) * grown, 0.03, 0.0), 0.060, 0.006);
			d = smin(d, max(horn, ends), 0.05);
		}
		if (d < 0.12) {
			float at = node_from_mount(m);
			int i0 = int(at);
			if (i0 >= NODES) {
				i0 -= NODES;
			}
			int i1 = i0 + 1;
			if (i1 >= NODES) {
				i1 = 0;
			}
			float missing = 0.25 * smoothstep(0.0, 1.0, 1.0 - state.x) + 0.85 * mix(crack[i0], crack[i1], fract(at));
			if (missing > 0.001) {
				float chunk = grain(vec3(q.xz * 0.55, q.y * 0.4 + what.z));
				d = smax(d, (missing - chunk) * 0.45, 0.025);
			}
		}
		return d * 0.66;
	}

	float bound = length(p - vec3(0.35 * size, 0.0, 0.0)) - (0.62 * size + 0.14);
	if (bound > 0.18) {
		return bound;
	}

	if (kind == 0) {
		float reach = 0.92 * size * grown + 0.02;
		float a = clamp(p.x / reach, 0.0, 1.0);
		vec3 c = p;
		c.y -= 0.10 * sin(a * PI) + 0.03;
		float worn = clamp(1.0 - state.z, 0.0, 0.4);
		float r = 0.118 * size * pow(1.0 - a, 0.82 - worn) + 0.004 + worn * 0.10;
		float horn = length(vec3(p.x - a * reach, c.yz)) - r;
		if (horn < 0.12) {
			horn -= 0.009 * sin(a * 52.0) * (1.0 - a) + 0.006 * sin(fast_atan2(c.y, c.z) * 7.0 + a * 5.0) * (1.0 - a);
		}
		float d = horn * 0.8;
		if (what.y > 2.5) {
			vec3 b = vec3(p.x - reach * 0.42, c.y, abs(c.z));
			d = smin(d, cone(b, vec3(0.0, 0.0, 0.05), vec3(-0.07, 0.02, 0.07 + 0.030 * what.y), 0.036, 0.004), 0.03);
		}
		float collar = length(vec2(length(vec2(p.y - 0.01, p.z)) - 0.125 * size, p.x - 0.015)) - 0.055 * grown;
		return smin(d, collar, 0.07);
	} else if (kind == 1) {
		float reach = 0.62 * size * grown + 0.02;
		vec3 c = vec3(p.x + 0.02, p.y - 0.02, abs(p.z) - 0.13);
		c.xz = turn(-0.50 + 0.34 * state.y + 0.05 * sin(TIME * 2.1)) * c.xz;
		float a = clamp(c.x / reach, 0.0, 1.0);
		c.z += 0.30 * a * a - 0.05 * sin(a * PI);
		float r = 0.100 * size * pow(1.0 - a, 0.7) + 0.005;
		float jaw = length(vec3(c.x - a * reach, c.y * 1.2, c.z)) - r;
		float gum = ellipsoid(p - vec3(0.02, -0.02, 0.0), vec3(0.13, 0.12, 0.22) * (0.4 + 0.6 * grown));
		return smin(jaw * 0.68, gum, 0.09);
	} else if (kind == 2) {
		float ring = 0.010 * sin(p.x * 70.0);
		return (cone(p, vec3(-0.05, 0.0, 0.0), vec3(0.20 * grown, 0.0, 0.0), 0.155 * size, 0.095 * size) - ring) * 0.85;
	} else if (kind == 3) {
		float squeeze = 1.0 - 0.28 * state.y * (0.6 + 0.4 * sin(TIME * 38.0));
		float r = length(p.yz);
		float len = 0.46 * size * grown;
		float along = clamp(p.x / (len + 0.01), 0.0, 1.0);
		float radius = size * mix(0.185 * squeeze, 0.13, smoothstep(0.0, 0.62, along)) + 0.075 * size * smoothstep(0.66, 1.0, along) * (1.0 + 0.5 * state.y);
		float ribs = 0.014 * sin(along * 34.0) * (1.0 - smoothstep(0.8, 0.95, along));
		float wall = abs(r - radius - ribs + 0.022) - 0.030;
		return max(wall, max(p.x - len, -p.x - 0.1)) * 0.62;
	} else if (kind == 4) {
		float swell = (1.0 + 0.10 * sin(TIME * 2.6 + what.z) + 0.16 * state.y) * (0.25 + 0.75 * grown) * size;
		vec3 c = p - vec3(0.03, 0.15, 0.0);
		float sacs = length(c - vec3(0.02, 0.05, 0.0)) - 0.165 * swell;
		sacs = smin(sacs, length(c - vec3(0.12, -0.03, 0.145)) - 0.115 * swell, 0.05);
		sacs = smin(sacs, length(c - vec3(0.11, -0.05, -0.15)) - 0.125 * swell, 0.05);
		sacs = smin(sacs, length(c - vec3(-0.15, 0.06, 0.09)) - 0.095 * swell, 0.05);
		float spout = abs(length(p.yz - vec2(0.04, 0.0)) - 0.062 + 0.10 * (p.x - 0.18)) - 0.020;
		spout = max(spout, max(p.x - 0.36 * size * grown, -p.x));
		return smin(sacs, spout * 0.8, 0.06);
	} else if (kind == 5) {
		float reach = 0.42 * size * grown + 0.02;
		float a = clamp(p.x / reach, 0.0, 1.0);
		float disc = abs(fract(p.x * 13.0) - 0.5) * 2.0;
		float r = size * mix(0.165, 0.075, a) * (0.72 + 0.28 * smoothstep(0.75, 0.25, disc));
		vec3 c = vec3(p.x, p.y - 0.05, p.z);
		float stack = max(length(c.yz) - r, max(p.x - reach, -p.x - 0.05));
		vec3 f = vec3(p.x - reach + 0.03, c.y, abs(p.z));
		float prong = cone(f, vec3(0.0, 0.0, 0.02), vec3(0.20 * grown, 0.05, 0.13), 0.030, 0.006);
		prong = min(prong, cone(f, vec3(0.0), vec3(0.26 * grown, 0.02, 0.0), 0.030, 0.006));
		return smin(stack * 0.62, prong, 0.04);
	} else if (kind == 8) {
		float rings = 0.012 * sin(p.x * 46.0);
		float shoulder = length((p - vec3(0.02, 0.01, 0.0)) * vec3(1.0, 1.1, 0.9)) - 0.215 * size * (0.4 + 0.6 * grown) - rings;
		float cuff = length(vec2(length(p.yz) - 0.150 * size, p.x - 0.17 * grown)) - 0.050 * grown;
		return smin(shoulder * 0.85, cuff, 0.06);
	} else if (kind == 9) {
		float bob = 0.03 * sin(TIME * 1.7 + what.z * 3.0);
		vec3 c = p - vec3(0.25 * size * grown, 0.17 + bob, bob);
		float stalk = cone(p, vec3(-0.05, 0.0, 0.0), vec3(0.20 * size * grown, 0.13 + bob, bob), 0.115 * size, 0.075 * size);
		float len_c = length(c);
		float ball = len_c - 0.205 * size * (0.3 + 0.7 * grown);
		float lid = max(len_c - 0.228 * size * grown, dot(c, vec3(0.80, 0.52, 0.0)) + 0.01);
		return smin(smin(stalk, lid, 0.05), ball, 0.012);
	} else if (kind == 10) {
		float pod = ellipsoid(p - vec3(0.06, 0.04, 0.0), vec3(0.24, 0.17, 0.25) * size * (0.35 + 0.65 * grown));
		pod -= 0.012 * sin(p.z * 46.0) * smoothstep(-0.05, 0.10, p.x);
		float d = pod * 0.8;
		float qbound = length(p - vec3(0.32 * size, 0.07, 0.0)) - 0.42 * size;
		if (qbound < d + 0.06) {
			float out_by = mix(0.62, 0.30, state.y) * size * grown;
			float quills = 1e3;
			for (float k = -2.0; k <= 2.0; k += 1.0) {
				vec3 from = vec3(0.10, 0.06 + 0.05 * (1.0 - abs(k) * 0.5), k * 0.085 * size);
				quills = min(quills, cone(p, from, vec3(out_by - 0.05 * abs(k), 0.09, k * 0.115 * size), 0.030 * size, 0.005));
			}
			d = smin(d, quills, 0.02);
		}
		return d;
	} else if (kind == 11) {
		float open = (0.75 + 0.45 * state.y) * (0.2 + 0.8 * grown) * size;
		float stem = cone(p, vec3(-0.05, 0.0, 0.0), vec3(0.24 * size * grown, 0.05, 0.0), 0.105 * size, 0.060 * size);
		vec3 c = p - vec3(0.02, 0.06, 0.0);
		float around = fast_atan2(c.z, c.x);
		float radius = length(c.xz);
		float flutes = 0.018 * cos(around * 22.0);
		float shell = abs(radius - 0.52 * open - 0.5 * c.y * c.y) - 0.022 - flutes * 0.5;
		float fan = smax(smax(shell, abs(c.y) - 0.30 * open + 0.08 * around * around, 0.04), abs(around) - 1.02 * open, 0.05);
		return smin(stem, fan * 0.6, 0.05);
	} else if (kind == 12) {
		float swell = (1.0 + 0.45 * state.y + 0.04 * sin(TIME * 3.1 + what.z)) * (0.3 + 0.7 * grown) * size;
		vec3 c = p - vec3(0.17, 0.10, 0.0);
		float bulb = length(c * vec3(0.95, 1.05, 1.0)) - 0.265 * swell;
		float pyz = length(p.yz - vec2(0.08, 0.0));
		float mouth = length(vec2(pyz - 0.115 * swell, p.x - 0.42 * swell)) - 0.040;
		float throat = pyz - 0.085 * swell;
		bulb = smax(bulb, -max(throat, 0.30 * swell - p.x), 0.03);
		return smin(bulb * 0.85, mouth, 0.06);
	} else if (kind == 13) {
		float bed = ellipsoid(p - vec3(0.03, 0.02, 0.0), vec3(0.14, 0.12, 0.24) * size * (0.4 + 0.6 * grown));
		float lbound = length(p - vec3(0.22 * size, 0.13, 0.0)) - 0.48 * size;
		if (lbound > bed + 0.08) {
			return bed;
		}
		float leaves = 1e3;
		vec3 leaf_r = vec3(0.20, 0.075, 0.095) * size * (0.25 + 0.75 * grown);
		for (float k = 0.0; k < 5.0; k += 1.0) {
			float lean = (k - 2.0) * 0.52;
			vec3 c = p - vec3(0.10 + 0.17 * cos(lean) * size, 0.13 + 0.03 * sin(k * 2.3), 0.23 * sin(lean) * size);
			c.xz = turn(-lean + 0.06 * sin(TIME * 0.9 + k)) * c.xz;
			leaves = min(leaves, ellipsoid(c, leaf_r));
		}
		return smin(bed, leaves * 0.9, 0.04);
	}
	float side = p.z >= 0.0 ? 1.0 : -1.0;
	vec3 c = vec3(p.x, p.y - 0.02, abs(p.z) - 0.07);
	c.xz = turn(-0.34 - 0.10 * sin(TIME * 1.9 + side)) * c.xz;
	float reach = 0.58 * size * grown + 0.01;
	float a = clamp(c.x / reach, 0.0, 1.0);
	c.z += 0.07 * sin(a * 4.0 - TIME * 2.4 + side) * a;
	float arm = length(vec3(c.x - a * reach, c.yz)) - mix(0.105, 0.050, a) * size - 0.007 * sin(a * 40.0);
	vec3 cup = vec3(c.x - reach, c.yz);
	float disc = length(vec2(length(cup.yz) - 0.092 * size * grown, cup.x)) - 0.034;
	return smin(arm * 0.8, disc, 0.04);
}

Skin organ(int i, vec3 q, float body_d) {
	vec4 what = organ_what[i];
	vec4 frame = organ_frame[i];
	vec4 state = organ_state[i];
	int kind = int(what.x + 0.5);
	float size = 1.0 + (what.y - 1.0) * 0.09 + (state.z - 1.0) * 0.45;
	float grown = what.w;
	vec2 rel = q.xz - frame.xy;
	vec3 p = vec3(dot(rel, frame.zw), q.y, dot(rel, vec2(-frame.w, frame.z)));
	Skin s = Skin(1e3, 0.0, 0.0, 0.0, 0.0, 0.0);

	if (kind == 6) {
		float m = mount_of(q.xz);
		float dm = m - what.z;
		dm -= TAU * round(dm * INV_TAU);
		if (abs(dm) > 1.5) {
			s.d = max(body_d, 0.0) + 0.4;
			return s;
		}
		float rough_edge = 0.10 * (grain(vec3(q.xz * 0.9, q.y)) - 0.5);
		float arc = 0.84 * grown;
		float along = dm * (1.5 / 0.84) + 0.5;
		float f = abs(fract(along) - 0.5) * 2.0;
		float thickness = 0.050 + 0.010 * what.y;
		float bulge = 0.085 + 0.012 * what.y + 0.050 * (1.0 - f * f) + 0.02 * smoothstep(0.62, 0.80, f);
		float notch = smoothstep(0.90, 1.0, f);
		float sheet = abs(body_d - bulge * grown + 0.05 * notch) - thickness * (1.0 - 0.55 * notch) * grown;
		float rim_y = 0.36 + 0.05 * (1.0 - f);
		float cover = max(q.y - rim_y * grown, -q.y - 0.24 * grown);
		float ends = (abs(dm) - arc - rough_edge) * 0.62;
		s.d = smax(smax(sheet, cover, 0.05), ends, 0.05);
		float rim = max(smoothstep(-0.050, -0.012, cover), max(smoothstep(0.80, 0.90, f), smoothstep(-0.055, -0.015, ends)));
		if (what.y > 1.5) {
			float cell_dm = (fract(along) - 0.5) * (0.84 / 1.5);
			vec3 c = vec3(body_d - bulge, q.y - 0.10, cell_dm * 0.75);
			float horn = cone(c, vec3(0.0), vec3((0.10 + 0.035 * what.y) * grown, 0.03, 0.0), 0.060, 0.006);
			s.d = smin(s.d, max(horn, ends), 0.05);
			rim = max(rim, smoothstep(0.05, 0.0, horn));
		}
		float at = node_from_mount(m);
		int i0 = int(at);
		if (i0 >= NODES) {
			i0 -= NODES;
		}
		int i1 = i0 + 1;
		if (i1 >= NODES) {
			i1 = 0;
		}
		float missing = 0.25 * smoothstep(0.0, 1.0, 1.0 - state.x) + 0.85 * mix(crack[i0], crack[i1], fract(at));
		float chunk = grain(vec3(q.xz * 0.55, q.y * 0.4 + what.z));
		s.d = smax(s.d, (missing - chunk) * 0.45, 0.025);
		rim = max(rim, smoothstep(0.055, 0.0, chunk - missing));
		s.d *= 0.66;
		s.shell = 1.0;
		s.bone = rim * 0.38;
		s.glow = (1.0 - state.x) * 0.6;
		return s;
	}

	float bound = length(p - vec3(0.35 * size, 0.0, 0.0)) - (0.62 * size + 0.14);
	if (bound > 0.18) {
		s.d = bound;
		return s;
	}

	if (kind == 0) {
		float reach = 0.92 * size * grown + 0.02;
		float a = clamp(p.x / reach, 0.0, 1.0);
		vec3 c = p;
		c.y -= 0.10 * sin(a * PI) + 0.03;
		float ridges = 0.009 * sin(a * 52.0) * (1.0 - a) + 0.006 * sin(fast_atan2(c.y, c.z) * 7.0 + a * 5.0) * (1.0 - a);
		float worn = clamp(1.0 - state.z, 0.0, 0.4);
		float r = 0.118 * size * pow(1.0 - a, 0.82 - worn) + 0.004 + worn * 0.10;
		float horn = length(vec3(p.x - a * reach, c.yz)) - r - ridges;
		s = Skin(horn * 0.8, 0.0, 0.0, 1.0, 0.0, 0.0);
		s.shell = 1.0 - smoothstep(0.10, 0.42, a);
		s.bone = smoothstep(0.06, 0.38, a);
		if (what.y > 2.5) {
			vec3 b = vec3(p.x - reach * 0.42, c.y, abs(c.z));
			float barb = cone(b, vec3(0.0, 0.0, 0.05), vec3(-0.07, 0.02, 0.07 + 0.030 * what.y), 0.036, 0.004);
			s = fuse(s, Skin(barb, 0.1, 0.0, 0.9, 0.0, 0.0), 0.03);
		}
		float collar = length(vec2(length(vec2(p.y - 0.01, p.z)) - 0.125 * size, p.x - 0.015)) - 0.055 * grown;
		s = fuse(s, Skin(collar, 0.25, 0.75, 0.0, 0.0, 0.25), 0.07);
	} else if (kind == 1) {
		float reach = 0.62 * size * grown + 0.02;
		vec3 c = vec3(p.x + 0.02, p.y - 0.02, abs(p.z) - 0.13);
		c.xz = turn(-0.50 + 0.34 * state.y + 0.05 * sin(TIME * 2.1)) * c.xz;
		float a = clamp(c.x / reach, 0.0, 1.0);
		c.z += 0.30 * a * a - 0.05 * sin(a * PI);
		float r = 0.100 * size * pow(1.0 - a, 0.7) + 0.005;
		float jaw = length(vec3(c.x - a * reach, c.y * 1.2, c.z)) - r;
		s = Skin(jaw * 0.68, 1.0 - smoothstep(0.35, 0.75, a), 0.0, smoothstep(0.3, 0.7, a), 0.0, 0.0);
		float gum = ellipsoid(p - vec3(0.02, -0.02, 0.0), vec3(0.13, 0.12, 0.22) * (0.4 + 0.6 * grown));
		s = fuse(s, Skin(gum, 0.0, 1.0, 0.0, 0.0, 0.5), 0.09);
	} else if (kind == 2) {
		float ring = 0.010 * sin(p.x * 70.0);
		float socket = cone(p, vec3(-0.05, 0.0, 0.0), vec3(0.20 * grown, 0.0, 0.0), 0.155 * size, 0.095 * size) - ring;
		s = Skin(socket * 0.85, 0.65, 0.35, 0.0, 0.0, 0.2);
	} else if (kind == 3) {
		float squeeze = 1.0 - 0.28 * state.y * (0.6 + 0.4 * sin(TIME * 38.0));
		float r = length(p.yz);
		float along = clamp(p.x / (0.46 * size * grown + 0.01), 0.0, 1.0);
		float radius = size * mix(0.185 * squeeze, 0.13, smoothstep(0.0, 0.62, along)) + 0.075 * size * smoothstep(0.66, 1.0, along) * (1.0 + 0.5 * state.y);
		float ribs = 0.014 * sin(along * 34.0) * (1.0 - smoothstep(0.8, 0.95, along));
		float wall = abs(r - radius - ribs + 0.022) - 0.030;
		float tube = max(wall, max(p.x - 0.46 * size * grown, -p.x - 0.1));
		float deep = smoothstep(0.02, -0.06, r - radius) * smoothstep(0.35, 0.95, along);
		s = Skin(tube * 0.62, 0.55, 0.45, 0.35 * smoothstep(0.86, 0.96, along), 0.0, deep * (0.5 + state.y * 2.5));
	} else if (kind == 4) {
		float swell = (1.0 + 0.10 * sin(TIME * 2.6 + what.z) + 0.16 * state.y) * (0.25 + 0.75 * grown) * size;
		vec3 c = p - vec3(0.03, 0.15, 0.0);
		float sacs = length(c - vec3(0.02, 0.05, 0.0)) - 0.165 * swell;
		sacs = smin(sacs, length(c - vec3(0.12, -0.03, 0.145)) - 0.115 * swell, 0.05);
		sacs = smin(sacs, length(c - vec3(0.11, -0.05, -0.15)) - 0.125 * swell, 0.05);
		sacs = smin(sacs, length(c - vec3(-0.15, 0.06, 0.09)) - 0.095 * swell, 0.05);
		float spout = abs(length(p.yz - vec2(0.04, 0.0)) - 0.062 + 0.10 * (p.x - 0.18)) - 0.020;
		spout = max(spout, max(p.x - 0.36 * size * grown, -p.x));
		s = Skin(sacs, 0.0, 0.0, 0.0, 1.0, 0.0);
		s = fuse(s, Skin(spout * 0.8, 0.5, 0.5, 0.2, 0.0, 0.3), 0.06);
	} else if (kind == 5) {
		float reach = 0.42 * size * grown + 0.02;
		float a = clamp(p.x / reach, 0.0, 1.0);
		float disc = abs(fract(p.x * 13.0) - 0.5) * 2.0;
		float r = size * mix(0.165, 0.075, a) * (0.72 + 0.28 * smoothstep(0.75, 0.25, disc));
		vec3 c = vec3(p.x, p.y - 0.05, p.z);
		float stack = max(length(c.yz) - r, max(p.x - reach, -p.x - 0.05));
		float charge = 1.0 - state.y;
		s = Skin(stack * 0.62, 0.5 * smoothstep(0.7, 0.3, disc), 0.2, 0.0, smoothstep(0.35, 0.8, disc) * charge, 0.0);
		vec3 f = vec3(p.x - reach + 0.03, c.y, abs(p.z));
		float prong = cone(f, vec3(0.0, 0.0, 0.02), vec3(0.20 * grown, 0.05, 0.13), 0.030, 0.006);
		prong = min(prong, cone(f, vec3(0.0), vec3(0.26 * grown, 0.02, 0.0), 0.030, 0.006));
		s = fuse(s, Skin(prong, 0.0, 0.0, 0.8, 0.35 * charge, 0.0), 0.04);
	} else if (kind == 8) {
		float rings = 0.012 * sin(p.x * 46.0);
		float shoulder = length((p - vec3(0.02, 0.01, 0.0)) * vec3(1.0, 1.1, 0.9)) - 0.215 * size * (0.4 + 0.6 * grown) - rings;
		float cuff = length(vec2(length(p.yz) - 0.150 * size, p.x - 0.17 * grown)) - 0.050 * grown;
		s = Skin(shoulder * 0.85, 0.15, 0.85, 0.0, 0.0, 0.15);
		s = fuse(s, Skin(cuff, 0.6, 0.0, 0.5, 0.0, 0.0), 0.06);
	} else if (kind == 9) {
		float bob = 0.03 * sin(TIME * 1.7 + what.z * 3.0);
		vec3 c = p - vec3(0.25 * size * grown, 0.17 + bob, bob);
		float stalk = cone(p, vec3(-0.05, 0.0, 0.0), vec3(0.20 * size * grown, 0.13 + bob, bob), 0.115 * size, 0.075 * size);
		float len_c = length(c);
		float ball = len_c - 0.205 * size * (0.3 + 0.7 * grown);
		float lid = max(len_c - 0.228 * size * grown, dot(c, vec3(0.80, 0.52, 0.0)) + 0.01);
		s = Skin(stalk, 0.0, 1.0, 0.0, 0.0, 0.0);
		s = fuse(s, Skin(lid, 0.2, 0.9, 0.0, 0.0, 0.0), 0.05);
		s = fuse(s, Skin(ball, 0.0, 0.0, 0.0, 1.0, 0.0), 0.012);
	} else if (kind == 10) {
		float pod = ellipsoid(p - vec3(0.06, 0.04, 0.0), vec3(0.24, 0.17, 0.25) * size * (0.35 + 0.65 * grown));
		pod -= 0.012 * sin(p.z * 46.0) * smoothstep(-0.05, 0.10, p.x);
		s = Skin(pod * 0.8, 0.85, 0.15, 0.0, 0.0, 0.2);
		float out_by = mix(0.62, 0.30, state.y) * size * grown;
		float quills = 1e3;
		for (float k = -2.0; k <= 2.0; k += 1.0) {
			vec3 from = vec3(0.10, 0.06 + 0.05 * (1.0 - abs(k) * 0.5), k * 0.085 * size);
			quills = min(quills, cone(p, from, vec3(out_by - 0.05 * abs(k), 0.09, k * 0.115 * size), 0.030 * size, 0.005));
		}
		s = fuse(s, Skin(quills, 0.0, 0.0, 1.0, 0.0, 0.0), 0.02);
	} else if (kind == 11) {
		float open = (0.75 + 0.45 * state.y) * (0.2 + 0.8 * grown) * size;
		float stem = cone(p, vec3(-0.05, 0.0, 0.0), vec3(0.24 * size * grown, 0.05, 0.0), 0.105 * size, 0.060 * size);
		vec3 c = p - vec3(0.02, 0.06, 0.0);
		float around = fast_atan2(c.z, c.x);
		float radius = length(c.xz);
		float flutes = 0.018 * cos(around * 22.0);
		float shell = abs(radius - 0.52 * open - 0.5 * c.y * c.y) - 0.022 - flutes * 0.5;
		float fan = smax(smax(shell, abs(c.y) - 0.30 * open + 0.08 * around * around, 0.04), abs(around) - 1.02 * open, 0.05);
		s = Skin(stem, 0.2, 0.8, 0.0, 0.0, 0.0);
		s = fuse(s, Skin(fan * 0.6, 0.0, 0.0, 0.15, 0.95, 0.0), 0.05);
	} else if (kind == 12) {
		float swell = (1.0 + 0.45 * state.y + 0.04 * sin(TIME * 3.1 + what.z)) * (0.3 + 0.7 * grown) * size;
		vec3 c = p - vec3(0.17, 0.10, 0.0);
		float bulb = length(c * vec3(0.95, 1.05, 1.0)) - 0.265 * swell;
		float pyz = length(p.yz - vec2(0.08, 0.0));
		float mouth = length(vec2(pyz - 0.115 * swell, p.x - 0.42 * swell)) - 0.040;
		float throat = pyz - 0.085 * swell;
		bulb = smax(bulb, -max(throat, 0.30 * swell - p.x), 0.03);
		s = Skin(bulb * 0.85, 0.0, 0.0, 0.0, 1.0, 0.0);
		s = fuse(s, Skin(mouth, 0.0, 0.9, 0.2, 0.0, 0.3), 0.06);
	} else if (kind == 13) {
		float leaves = 1e3;
		vec3 leaf_r = vec3(0.20, 0.075, 0.095) * size * (0.25 + 0.75 * grown);
		for (float k = 0.0; k < 5.0; k += 1.0) {
			float lean = (k - 2.0) * 0.52;
			vec3 c = p - vec3(0.10 + 0.17 * cos(lean) * size, 0.13 + 0.03 * sin(k * 2.3), 0.23 * sin(lean) * size);
			c.xz = turn(-lean + 0.06 * sin(TIME * 0.9 + k)) * c.xz;
			leaves = min(leaves, ellipsoid(c, leaf_r));
		}
		float bed = ellipsoid(p - vec3(0.03, 0.02, 0.0), vec3(0.14, 0.12, 0.24) * size * (0.4 + 0.6 * grown));
		s = Skin(bed, 0.2, 0.8, 0.0, 0.0, 0.0);
		s = fuse(s, Skin(leaves * 0.9, 0.0, 0.0, 0.0, 1.0, 0.0), 0.04);
	} else {
		float side = p.z >= 0.0 ? 1.0 : -1.0;
		vec3 c = vec3(p.x, p.y - 0.02, abs(p.z) - 0.07);
		c.xz = turn(-0.34 - 0.10 * sin(TIME * 1.9 + side)) * c.xz;
		float reach = 0.58 * size * grown + 0.01;
		float a = clamp(c.x / reach, 0.0, 1.0);
		c.z += 0.07 * sin(a * 4.0 - TIME * 2.4 + side) * a;
		float arm = length(vec3(c.x - a * reach, c.yz)) - mix(0.105, 0.050, a) * size - 0.007 * sin(a * 40.0);
		vec3 cup = vec3(c.x - reach, c.yz);
		float disc = length(vec2(length(cup.yz) - 0.092 * size * grown, cup.x)) - 0.034;
		s = Skin(arm * 0.8, 0.0, 1.0, 0.0, 0.0, 0.0);
		s = fuse(s, Skin(disc, 0.0, 0.5, 0.5, 0.15, 0.0), 0.04);
	}
	return s;
}
