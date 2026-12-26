shader_type spatial;
render_mode unshaded, cull_front, blend_mix, depth_draw_always, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"
#include "res://shaders/organs.gdshaderinc"

const vec3 NUCLEUS = vec3(-0.12, 0.05, 0.03);
const mat2 NUC_ROT = mat2(vec2(0.87758256, 0.47942554), vec2(-0.47942554, 0.87758256));
const float LYSIS_REACH = 3.4;
const float HOLE_DEPTH = 0.42;
const int ARM_BITS = 12;
const float SHADOW_REACH = 2.0;
const vec3 CLOT = vec3(0.16, 0.010, 0.016);
const float PLATE_REACH = 0.28;
const float LASH_SHEATH = 0.34;
const vec3 FRESH = vec3(1.0, 0.03, 0.035);
const float FAN_EDGE = 0.07;

uniform vec3 half_box = vec3(2.2, 1.1, 1.8);
uniform sampler2D ring_tex : filter_linear, repeat_enable;
uniform bool pierced = false;
uniform vec4 meal[6];
uniform float meal_kind[6];
uniform int meals = 0;
uniform vec3 plasma : source_color = vec3(0.50, 0.24, 0.10);
uniform vec3 membrane : source_color = vec3(0.90, 0.72, 0.45);
uniform vec3 ember = vec3(1.0, 0.22, 0.05);
uniform float seed = 0.0;
uniform float bulk = 1.0;
uniform float stretch = 1.0;
uniform vec2 rupture = vec2(0.0);
uniform float health = 1.0;
uniform float decay = 0.0;
uniform vec3 bite[8];
uniform int bites = 0;
uniform vec3 patch_pos[4];
uniform vec3 patch_plasma[4];
uniform vec3 patch_membrane[4];
uniform int patches = 0;
uniform float hurt = 0.0;
uniform float gape = 0.0;
uniform float lysis = 0.0;
uniform vec2 core_shift = vec2(0.0);
uniform float stun = 0.0;
uniform bool solo = false;
uniform vec4 coil[4];
uniform int coils = 0;
uniform vec2 arm_joint[10];
uniform int arms = 0;
uniform vec4 organ_ball[12];
uniform vec3 arm_ball[2];
uniform vec3 torso_ball = vec3(1.3, 0.6, 0.8);
uniform float parry = 0.0;
uniform float live = 0.0;
uniform bool dry = false;
uniform vec3 organ_heat[12];
uniform bool has_heat = false;
uniform float strike = 0.0;
uniform float wind = 0.0;
uniform float dying = 0.0;
uniform float lurking = 0.0;

varying flat vec3 local_eye;
varying flat vec3 local_sun;
varying flat vec3 inv_scale_sb;
varying vec3 local_point;

void vertex() {
	VERTEX *= half_box;
	local_point = VERTEX;
	mat4 inv_model = inverse(MODEL_MATRIX);
	local_eye = (inv_model * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz;
	local_sun = normalize((inv_model * vec4(SUN, 0.0)).xyz);
	inv_scale_sb = vec3(1.0 / stretch, stretch, 1.0 / bulk);
}

vec3 relax(vec3 p) {
	if (solo) {
		return vec3(p.x, p.y * inv_scale_sb.z, p.z);
	}
	vec2 slim = p.xz * inv_scale_sb.xy;
	float u = fract(mount_of(slim) * INV_TAU) + (0.5 / float(NODES));
	vec2 moved = textureLod(ring_tex, vec2(u, 0.25), 0.0).rg;
	float r = length(slim * vec2(INV_HALF_LENGTH, INV_HALF_WIDTH));
	float reach = clamp(r, 0.0, 1.0);
	reach = reach * reach * (3.0 - 2.0 * reach);
	p.xz -= mix(core_shift, moved, reach);
	p.y *= inv_scale_sb.z;
	return p;
}

float eaten(vec3 q) {
	return lysis * LYSIS_REACH - length(q.xz - rupture) + (grain(q * vec3(0.7, 0.4, 0.7) + seed) - 0.5) * 0.9 - 0.25;
}

float torn(vec3 q) {
	return lysis > 0.0 ? smoothstep(-0.30, -0.02, eaten(q)) : 0.0;
}

bool intact() {
	return !pierced && bites == 0;
}

float bitten(vec3 q) {
	float height = (q.y - 0.06) * 0.36;
	float open = 1.0;
	float girth = 0.0;
	for (int i = 0; i < bites; i++) {
		float away = length(vec3(q.x - bite[i].x, height, q.z - bite[i].y)) - bite[i].z;
		if (away < open) {
			open = away;
			girth = bite[i].z;
		}
	}
	if (open > 0.30) {
		return open - 0.20;
	}
	float ragged = 0.75 * (grain(q * 0.9 + seed) - 0.5) + 0.45 * (grain(q * 2.6) - 0.5);
	return (open + girth * ragged) * 0.8;
}

float dent(vec3 q) {
	float u = fract(mount_of(q.xz) * INV_TAU) + (0.5 / float(NODES));
	vec2 h = textureLod(ring_tex, vec2(u, 0.75), 0.0).rg;
	if (h.x <= 0.001) {
		return 0.25;
	}
	float qx = q.x * INV_HALF_LENGTH;
	float x = clamp(qx, -1.0, 1.0);
	float sunk = max(0.0, 1.0 - length(vec2(qx, q.z / (HALF_WIDTH * (1.0 - TAPER * x)))));
	float height = q.y - 0.16;
	float ragged = h.x * (0.42 * (grain(q * 0.9 + seed) - 0.5) + 0.16 * (grain(q * 2.6) - 0.5));
	float folds = h.x < 0.999 ? 0.30 * h.x * (1.0 - h.x) * sin(fast_atan2(height, h.y) * 9.0 + seed * 6.0) : 0.0;
	return (length(vec2(sunk * (1.0 / HOLE_DEPTH), height * 2.5)) + 0.12 - 1.12 * h.x + ragged + folds) * 0.27;
}

float cavity(vec3 q) {
	return min(pierced ? dent(q) : 1.0, bites > 0 ? bitten(q) : 1.0);
}

float hull(vec3 q) {
	float u = clamp(q.x * INV_HALF_LENGTH, -1.0, 1.0);
	float height = q.y > 0.0 ? 0.47 - 0.05 * u : 0.34;
	return ellipsoid(q, vec3(HALF_LENGTH, height, HALF_WIDTH * (1.0 - TAPER * u)));
}

float gullet(vec3 q) {
	return ellipsoid(q - vec3(HALF_LENGTH - 0.02, 0.07, 0.0), vec3(0.30, 0.10 + 0.10 * gape, 0.13 + 0.14 * gape));
}

float limbs(vec3 p, int near) {
	float d = 1e3;
	for (int k = 0; k < arms; k++) {
		if ((near >> (ARM_BITS + k) & 1) == 0) {
			continue;
		}
		vec2 shoulder = arm_joint[k * 5];
		float one = 1e3;
		for (int i = 0; i < 4; i++) {
			vec2 a = arm_joint[k * 5 + i];
			vec2 b = arm_joint[k * 5 + i + 1];
			one = smin(one, cone(p, vec3(a.x, 0.03, a.y), vec3(b.x, 0.03, b.y), 0.31 - 0.045 * float(i), 0.265 - 0.045 * float(i)), 0.06);
		}
		float ripple = 0.012 * sin(length(p.xz - shoulder) * 9.0 - TIME * 4.0);
		d = min(d, one - ripple - 0.012 * sin(p.x * 4.7 + seed * 9.0) * sin(p.z * 5.9 + 1.3));
	}
	return d;
}

float vessel(vec3 p, vec3 q, int near) {
	return near >> ARM_BITS > 0 ? smin(hull(q), limbs(p, near), 0.20) : hull(q);
}

float torso_d(vec3 q, float d) {
	if (d > 0.06) {
		float pad = lysis > 0.0 ? 0.14 : (intact() && q.x <= 0.65 ? 0.005 : 0.038);
		return max(d - pad, d * 0.72) * 0.94;
	}
	float ridges = 0.0035 * sin(q.x * 4.3 + seed * 9.0) * sin(q.z * 5.1 + TIME * 0.6);
	float lip = 0.0;
	float g = 1.0;
	if (q.x > 0.55) {
		g = gullet(q);
		if (q.x > 0.7 && abs(g) < 0.35) {
			lip += 0.030 * exp(-60.0 * g * g) * smoothstep(0.7, 1.0, q.x);
		}
	}
	float hollow = 1.0;
	bool is_intact = intact();
	if (!is_intact) {
		hollow = cavity(q);
		if (abs(hollow) < 0.12) {
			lip += 0.034 * exp(-900.0 * hollow * hollow);
		}
	}
	float ragged = 0.0;
	if (lysis > 0.0) {
		float w = torn(q);
		if (w > 0.0) {
			ragged = w * (0.24 * (cells(q * vec3(0.75, 0.4, 0.75) + seed) - 0.22) + 0.10 * (grain(q * 1.3) - 0.45));
		}
	}
	float sd = d - ridges - lip + ragged;
	if (q.x > 0.55) {
		sd = smax(sd, -g, 0.07);
	}
	if (!is_intact) {
		sd = smax(sd, -hollow, 0.035) * 0.62;
	} else {
		sd *= 0.94;
	}
	return sd;
}

Skin torso(vec3 q, float d) {
	if (d > 0.35) {
		return Skin(d - 0.14, 0.0, 1.0, 0.0, 0.0, 0.0);
	}
	float ridges = 0.0035 * sin(q.x * 4.3 + seed * 9.0) * sin(q.z * 5.1 + TIME * 0.6);
	float lip = 0.0;
	float g = 1.0;
	if (q.x > 0.55) {
		g = gullet(q);
		if (q.x > 0.7 && abs(g) < 0.35) {
			lip += 0.030 * exp(-60.0 * g * g) * smoothstep(0.7, 1.0, q.x);
		}
	}
	float hollow = 1.0;
	bool is_intact = intact();
	if (!is_intact) {
		hollow = cavity(q);
		if (abs(hollow) < 0.12) {
			lip += 0.034 * exp(-900.0 * hollow * hollow);
		}
	}
	float w = 0.0;
	float ragged = 0.0;
	if (lysis > 0.0) {
		w = torn(q);
		if (w > 0.0) {
			ragged = w * (0.24 * (cells(q * vec3(0.75, 0.4, 0.75) + seed) - 0.22) + 0.10 * (grain(q * 1.3) - 0.45));
		}
	}
	Skin s = Skin(d - ridges - lip + ragged, 0.0, 1.0, 0.0, 0.0, w);
	if (q.x > 0.55) {
		s.d = smax(s.d, -g, 0.07);
	}
	if (!is_intact) {
		s.d = smax(s.d, -hollow, 0.035) * 0.62;
	} else {
		s.d *= 0.94;
	}
	return s;
}

float map_d(vec3 p, int near) {
	vec3 q = relax(p);
	float body_d = hull(q);
	float d = solo ? 1e2 : torso_d(q, body_d);
	if (near >> ARM_BITS > 0) {
		d = smin(d, limbs(p, near) * 0.85, 0.24);
	}
	for (int left = near & ((1 << ARM_BITS) - 1); left > 0; left &= left - 1) {
		int i = findLSB(left);
		vec4 ball = organ_ball[i];
		float bdist = length(p - vec3(ball.x, 0.0, ball.y)) - ball.z;
		if (bdist > 0.09) {
			d = min(d, bdist);
			continue;
		}
		if (int(organ_what[i].x + 0.5) == 6 && dot(p.xz, organ_frame[i].zw) < ball.w - 0.14) {
			continue;
		}
		d = smin(d, organ_d(i, q, body_d), abs(organ_what[i].x - 6.5) < 1.0 ? 0.025 : 0.09);
	}
	if (lysis > 0.0 && d < 0.15) {
		d = smax(d, eaten(q) * 0.7, 0.05);
	}
	return d;
}

int within_reach(vec3 from, vec3 dir, float far, inout vec2 span) {
	int total = organ_count + arms;
	if (total == 0) {
		return 0;
	}
	int near = 0;
	vec3 coat_inv = 1.0 / (torso_ball + PLATE_REACH);
	for (int i = 0; i < total; i++) {
		int slot = i < organ_count ? i : ARM_BITS + i - organ_count;
		vec4 ball = i < organ_count ? organ_ball[i] : vec4(arm_ball[i - organ_count], 0.0);
		float inv_r = 1.0 / ball.z;
		vec2 pass = crossing((from - vec3(ball.x, 0.0, ball.y)) * inv_r, dir * inv_r);
		if (i < organ_count && int(organ_what[i].x + 0.5) == 6) {
			vec2 coat = crossing(from * coat_inv, dir * coat_inv);
			float rise = dot(dir.xz, organ_frame[i].zw);
			float meet = (ball.w - dot(from.xz, organ_frame[i].zw)) / rise;
			pass = vec2(max(pass.x, coat.x), min(pass.y, coat.y));
			pass = rise > 0.0 ? vec2(max(pass.x, meet), pass.y) : vec2(pass.x, min(pass.y, meet));
		}
		if (pass.x < min(far, pass.y) && pass.y > 0.0) {
			near |= 1 << slot;
			span = vec2(min(span.x, pass.x), max(span.y, pass.y));
		}
	}
	return near;
}

float sheathed(vec3 from, vec3 dir, float t) {
	const float INV_LASH = 1.0 / LASH_SHEATH;
	for (int i = 0; i < organ_count; i++) {
		if (int(organ_what[i].x + 0.5) == 2) {
			t = min(t, crossing((from - vec3(organ_ball[i].x, 0.0, organ_ball[i].y)) * INV_LASH, dir * INV_LASH).x);
		}
	}
	return t;
}

vec3 wet_spec(vec3 world, vec3 n, vec3 v, float shadow, float caust) {
	vec3 h = normalize(SUN + v);
	float nl = max(dot(n, SUN), 0.0);
	float nv = clamp(dot(n, v), 0.02, 1.0);
	float nh = clamp(dot(n, h), 0.0, 1.0);
	const float a2 = 0.0081;
	float denom = nh * nh * (a2 - 1.0) + 1.0;
	float glint = a2 / (denom * denom * 2.60);
	float omv = 1.0 - nv;
	float omv2 = omv * omv;
	float fresnel = 0.04 + 0.96 * (omv2 * omv2 * omv);
	vec3 sun_col = SUN_COLOR * (0.62 + 0.85 * caust) * shadow;
	vec3 color = sun_col * (glint * fresnel * nl * 1.6);
	color += surroundings(reflect(-v, n)) * (fresnel * 0.775 * 1.5);
	if (ocean_spark.w > 0.001) {
		vec3 to_spark = ocean_spark.xyz - world;
		float reach = 1.0 / (0.6 + dot(to_spark, to_spark) * 0.16);
		color += SPARK_COLOR * (0.09 * ocean_spark.w * reach * (0.10 + max(dot(n, normalize(to_spark)), 0.0)) * 2.2);
	}
	return color;
}

vec3 meal_tint(int kind) {
	if (kind == 0) {
		return vec3(0.22, 0.55, 0.06);
	} else if (kind == 1) {
		return vec3(0.42, 0.50, 0.06);
	} else if (kind == 2) {
		return vec3(0.55, 0.42, 0.25);
	} else if (kind == 5) {
		return vec3(0.85, 0.48, 0.08);
	}
	return vec3(0.80, 0.16, 0.10);
}

vec3 juice_of(int kind) {
	if (kind == 4) {
		return vec3(0.42, 0.05, 0.75);
	} else if (kind == 5) {
		return vec3(0.32, 0.36, 1.0);
	} else if (kind == 7) {
		return vec3(0.25, 0.7, 0.42);
	} else if (kind == 9) {
		return vec3(1.0, 0.62, 0.10);
	} else if (kind == 11) {
		return vec3(0.55, 0.95, 1.0);
	} else if (kind == 12) {
		return vec3(0.10, 0.62, 0.72);
	}
	return vec3(0.20, 0.80, 0.08);
}

struct Matter {
	vec3 color;
	float sigma;
};

void add_matter(inout Matter m, vec3 color, float sigma) {
	m.color = mix(m.color, color, sigma / (m.sigma + sigma + 1e-4));
	m.sigma += sigma;
}

float lamp(vec3 out_dir, vec3 sun) {
	return 0.30 + 0.95 * pow(0.5 + 0.5 * dot(normalize(out_dir), sun), 1.6);
}

void add_hoses(inout Matter m, vec3 q, vec3 sun) {
	for (int i = 0; i < coils; i++) {
		vec2 rel = q.xz - coil[i].xy;
		if (dot(rel, rel) > 0.64) {
			continue;
		}
		vec2 out_dir = vec2(cos(coil[i].z), sin(coil[i].z));
		vec3 p = vec3(dot(rel, out_dir), q.y - 0.08, dot(rel, vec2(-out_dir.y, out_dir.x)));
		float phase = TIME * 1.3 + float(i) * 2.4;
		vec3 c = p - vec3(-0.34, 0.02 * sin(phase * 1.7), 0.035 * sin(phase));
		c.xz += 0.030 * vec2(sin(c.z * 13.0 + phase), cos(c.x * 15.0 - phase));
		float r = length(c.xz * vec2(1.0, 0.86));
		if (r > 0.34) {
			continue;
		}
		float ang = fast_atan2(c.z, c.x);
		float lap = r * (1.0 / 0.108) - ang * INV_TAU;
		float lane = (abs(fract(lap) - 0.5) - 0.5) * 0.108;
		float sag = 0.055 * sin(ang * 2.0 + lap * 1.7);
		float hose = max(length(vec2(lane, c.y + sag)) - 0.034, r - 0.29 * coil[i].w);
		float lead = max(max(length(vec2(p.y, p.z - 0.05 * sin(p.x * 14.0 + phase))) - 0.034, p.x), -0.16 - p.x);
		float tube = min(hose, lead);
		float rings = smoothstep(0.2, 0.8, sin(lap * 46.0));
		vec3 tint = mix(ember * 0.45 + plasma * 0.35, membrane * 1.25, 0.45 + 0.5 * rings);
		vec3 round_out = vec3(c.x * 0.2, c.y + sag + 0.02, lane * 2.0);
		add_matter(m, tint * lamp(round_out, sun), 44.0 * smoothstep(0.008, -0.012, tube));
	}
}

Matter cytosol(vec3 q, float d, vec3 sun, float beat, mat2 drift_scale, bool check_coil) {
	float ecto = smoothstep(0.015, 0.16, -d);
	vec2 e = drift_scale * q.xz;
	vec2 silt = textureLod(ocean_noise, vec3(e.x, q.y, e.y) * 0.62 + seed, 0.0).rg;
	float top = mix(0.55, 1.10, smoothstep(-0.30, 0.42, q.y));
	Matter m = Matter(plasma * mix(0.70, 1.25, silt.r) * top, ecto * (0.55 + 0.75 * smoothstep(0.35, 0.70, silt.r)) * (solo ? 4.0 : 1.0));
	add_matter(m, mix(plasma, membrane, 0.55) * top, ecto * 1.3 * smoothstep(0.20, 0.03, silt.g));

	vec3 c = q - NUCLEUS;
	if (dot(c, c) < 0.16) {
		c.xz = NUC_ROT * c.xz;
		float nucleus = ellipsoid(c, vec3(0.31, 0.21, 0.22));
		if (nucleus < 0.06) {
			float lc = lamp(c, sun) * beat;
			add_matter(m, mix(plasma, ember, 0.55) * 0.62 * lc, 12.0 * smoothstep(0.06, -0.10, nucleus));
			add_matter(m, mix(ember, membrane, 0.25) * lc, 11.0 * smoothstep(0.05, -0.05, length(c - vec3(0.07, 0.05, 0.03)) - 0.085));
		}
	}

	if (check_coil) {
		add_hoses(m, q, sun);
	}
	for (int i = 0; i < meals; i++) {
		float size = meal[i].w;
		float digest = meal[i].z;
		vec3 b = q - vec3(meal[i].x, 0.07, meal[i].y);
		float bubble = min(size * 0.85, 0.34) * (1.0 - 0.45 * digest) * smoothstep(1.0, 0.86, digest);
		float reach = length(b);
		if (reach > bubble + 0.03) {
			continue;
		}
		float appear = smoothstep(0.01, 0.07, digest);
		float lb = lamp(b, sun);
		m.sigma *= mix(1.0, smoothstep(bubble - 0.03, bubble, reach), appear);
		add_matter(m, mix(membrane, vec3(1.0), 0.4) * lb, appear * 4.0 * smoothstep(0.022, 0.0, abs(reach - bubble)));
		vec3 chewed = b;
		chewed.xz = turn(digest * 5.0) * chewed.xz;
		float crumbs = grain(chewed * 1.3 + float(i) * 0.31) - mix(0.10, 0.62, digest);
		float lump = max(reach - bubble * 0.80, -crumbs * 0.35);
		vec3 food = mix(meal_tint(int(meal_kind[i] + 0.5)), plasma * 1.3, digest * 0.7);
		add_matter(m, food * lb * 1.35, appear * 34.0 * smoothstep(0.02, -0.02, lump));
	}
	return m;
}

vec4 interior(vec3 from, vec3 q0, vec3 dir, vec3 sun, float jitter, float beat, int near) {
	vec3 sum = vec3(0.0);
	float clear = 1.0;
	mat2 drift_rot = turn(TIME * 0.07);
	mat2 drift_scale = mat2(drift_rot[0] * INV_HALF_LENGTH, drift_rot[1] * INV_HALF_WIDTH);
	bool near_coil = false;
	for (int i = 0; i < coils; i++) {
		vec2 rel = q0.xz - coil[i].xy;
		if (dot(rel, rel) < 1.10) {
			near_coil = true;
		}
	}
	vec3 dq = (relax(from + dir * 0.75) - q0) * (1.0 / 0.75);
	int steps = near_coil ? 10 : 6;
	float stride = near_coil ? 0.135 : 0.205;
	bool is_intact = intact();
	for (int i = 0; i < steps && clear > 0.03; i++) {
		float dist = (float(i) + jitter) * stride;
		vec3 at = from + dir * dist;
		vec3 q = q0 + dq * dist;
		float d = vessel(at, q, near);
		if (q.x > 0.55) {
			d = max(d, -gullet(q));
		}
		if (!is_intact) {
			d = max(d, -cavity(q));
		}
		if (lysis > 0.0) {
			d = max(d, eaten(q));
		}
		if (d > 0.0) {
			if (i > 1) {
				break;
			}
			continue;
		}
		Matter m = cytosol(q, d, sun, beat, drift_scale, near_coil);
		float held = exp(-m.sigma * stride);
		sum += m.color * (clear * (1.0 - held));
		clear *= held;
	}
	return vec4(sum, 1.0 - clear);
}

vec3 incandescence(vec3 q, float edge) {
	vec3 heat = vec3(0.0);
	for (int i = 0; i < organ_count; i++) {
		if (dot(organ_heat[i], vec3(1.0)) < 0.001) {
			continue;
		}
		if (int(organ_what[i].x + 0.5) == 6) {
			float turned = mount_of(q.xz) - organ_what[i].z;
			turned -= TAU * round(turned * INV_TAU);
			heat += organ_heat[i] * smoothstep(1.0, 0.65, abs(turned)) * smoothstep(0.0, 0.07, hull(q)) * (0.16 + 0.85 * pow(edge, 1.4));
			continue;
		}
		vec2 rel = q.xz - organ_frame[i].xy;
		float along = dot(rel, organ_frame[i].zw);
		float aside = length(rel - organ_frame[i].zw * clamp(along, 0.0, 1.1));
		float veins = 0.65 + 0.9 * strands(q * 1.1 - vec3(organ_frame[i].z, 0.0, organ_frame[i].w) * TIME * 0.35, 5.0);
		heat += organ_heat[i] * smoothstep(0.42, 0.16, aside) * smoothstep(-0.12, 0.55, along) * veins * (0.36 + 0.75 * edge);
	}
	return heat * (0.86 + 0.14 * sin(TIME * 7.0));
}

float arm_heat(vec3 p) {
	float warm = 0.0;
	for (int k = 0; k < arms; k++) {
		float near = 1e3;
		float along = 0.0;
		for (int i = 0; i < 4; i++) {
			vec2 a = arm_joint[k * 5 + i];
			vec2 span = arm_joint[k * 5 + i + 1] - a;
			float t = clamp(dot(p.xz - a, span) / max(dot(span, span), 1e-4), 0.0, 1.0);
			float away = length(p.xz - a - span * t);
			if (away < near) {
				near = away;
				along = (float(i) + t) * 0.25;
			}
		}
		warm = max(warm, smoothstep(0.42, 0.26, near) * pow(along, 1.5));
	}
	return warm;
}

void apply_patch(vec3 q, float fine, inout vec3 p_col, inout vec3 m_col, out float seam, out float patch_inside) {
	seam = 0.0;
	patch_inside = 0.0;
	for (int i = 0; i < patches; i++) {
		float d = length(q.xz - patch_pos[i].xy) - patch_pos[i].z + (fine - 0.5) * 0.16;
		float inside = smoothstep(0.05, -0.05, d);
		float ridge = exp(-280.0 * d * d);
		p_col = mix(p_col, patch_plasma[i], inside);
		m_col = mix(m_col, patch_membrane[i], inside);
		seam = max(seam, ridge);
		patch_inside = max(patch_inside, inside);
	}
}

void fragment() {
	vec3 dir = normalize(local_point - local_eye);
	float pixel = 1.25 * length(vec2(dFdx(dir.x), dFdy(dir.z)) + vec2(dFdy(dir.y), dFdx(dir.y)) * 0.3);
	pixel = max(pixel, 0.0002);
	vec3 inv = 1.0 / dir;
	vec3 enter = min((-half_box - local_eye) * inv, (half_box - local_eye) * inv);
	vec2 span = solo ? vec2(1e3, -1e3) : crossing(local_eye / torso_ball, dir / torso_ball);
	int near = within_reach(local_eye, dir, 1e3, span);
	float t = max(max(max(enter.x, enter.y), max(enter.z, 0.0)), span.x);
	float far = min(length(local_point - local_eye), span.y);
	if (t > far) {
		discard;
	}

	bool whole = intact() && lysis == 0.0;
	float closest = 1e3;
	float closest_t = t;
	bool hit = false;
	int zero = min(int(TIME), 0);

	for (int i = zero; i < 24 && t < far; i++) {
		float d = map_d(local_eye + dir * t, near);
		float hit_eps = max(pixel * t, 0.0040);
		float cone_ratio = d / hit_eps;
		if (cone_ratio < closest) {
			closest = cone_ratio;
			closest_t = t;
		}
		if (cone_ratio < 0.75) {
			hit = true;
			break;
		}
		t += max(d * (d > 0.025 ? 1.14 : 1.02), hit_eps * 0.90);
	}
	hit = hit || t < far;
	if (!hit && closest > 1.4) {
		discard;
	}
	t = hit ? t : closest_t;
	float coverage = hit ? 1.0 : clamp(1.4 - closest, 0.0, 1.0);

	vec3 p = local_eye + dir * t;
	vec3 world = (MODEL_MATRIX * vec4(p, 1.0)).xyz;
	if (!dry && overhead(world) < 0.35) {
		discard;
	}
	vec3 q = relax(p);
	vec3 sun = local_sun;
	int local_mask = 0;
	for (int left = near; left > 0; left &= left - 1) {
		int slot = findLSB(left);
		if (slot < ARM_BITS) {
			vec4 ball = organ_ball[slot];
			float rr = ball.z + 0.14;
			vec3 dp = p - vec3(ball.x, 0.0, ball.y);
			if (dot(dp, dp) < rr * rr) {
				local_mask |= 1 << slot;
			}
		} else {
			vec3 ab = arm_ball[slot - ARM_BITS];
			float rr = ab.z + 0.14;
			vec3 dp = p - vec3(ab.x, 0.0, ab.y);
			if (dot(dp, dp) < rr * rr) {
				local_mask |= 1 << slot;
			}
		}
	}
	vec2 lit_span = vec2(0.0);
	int around = within_reach(p, sun, SHADOW_REACH, lit_span);
	float hull_d = hull(q);
	Skin s;
	float body_d;
	if (local_mask == 0 && !solo) {
		s = Skin(hull_d, 0.0, 1.0, 0.0, 0.0, 0.0);
		body_d = hull_d;
	} else {
		s = solo ? Skin(1e2, 0.0, 0.0, 0.0, 0.0, 0.0) : torso(q, hull_d);
		float limb_d = 1e3;
		if (local_mask >> ARM_BITS > 0) {
			limb_d = limbs(p, local_mask);
			s = fuse(s, Skin(limb_d * 0.85, 0.0, 1.0, 0.0, 0.0, 0.0), 0.24);
		}
		for (int left = local_mask & ((1 << ARM_BITS) - 1); left > 0; left &= left - 1) {
			int i = findLSB(left);
			s = fuse(s, organ(i, q, hull_d), abs(organ_what[i].x - 6.5) < 1.0 ? 0.025 : 0.09);
		}
		body_d = local_mask >> ARM_BITS > 0 ? smin(hull_d, limb_d, 0.20) : hull_d;
	}
	float total = s.shell + s.flesh + s.bone + s.sac + 1e-4;
	float film = solo && arms == 0 ? 0.0 : clamp(s.flesh / total, 0.0, 1.0) * (1.0 - smoothstep(0.035, 0.085, body_d));
	bool pure_film = film > 0.99;

	float hollow = 1.0;
	float cut = 0.0;
	float lip = 0.0;
	if (film > 0.01 && !whole) {
		hollow = cavity(q);
		cut = max(smoothstep(0.02, 0.07, -body_d) * smoothstep(0.03, 0.0, hollow), smoothstep(0.10, 0.55, torn(q)));
		lip = exp(-1100.0 * hollow * hollow) * (1.0 - cut);
	}

	bool need_ao = !pure_film || cut > 0.01;
	bool shaded = !whole || around > 0;
	float eps = max(0.0035, pixel * t * 0.8);
	vec3 n = vec3(0.0, 1e-5, 0.0);
	float occlusion = 0.0;
	float shadow = 1.0;
	float walk = 0.05;
	int probe_end = shaded ? 10 : (need_ao ? 6 : 4);
	int ao_mask = local_mask | around;

	for (int step = zero; step < probe_end; step++) {
		vec3 probe_p;
		vec3 k = vec3(0.0);
		float h = 0.0;
		int mask = local_mask;
		if (step < 4) {
			k = 2.0 * vec3(float(((step + 3) >> 1) & 1), float((step >> 1) & 1), float(step & 1)) - 1.0;
			probe_p = p + k * eps;
		} else if (step < 6) {
			h = step == 4 ? 0.04 : 0.14;
			probe_p = p + n * h;
			mask = ao_mask;
		} else {
			probe_p = p + n * 0.012 + sun * walk;
			mask = around;
		}
		float pd = map_d(probe_p, mask);
		if (step < 4) {
			n += k * pd;
			if (step == 3) {
				n = normalize(n);
				float ndl = dot(n, sun);
				if (!shaded) {
					shadow = smoothstep(-0.10, 0.25, ndl);
				} else if (ndl <= -0.05) {
					shadow = 0.0;
					probe_end = need_ao ? 6 : 4;
				}
				if (!need_ao && probe_end > 4) {
					step = 5;
				}
			}
		} else if (step < 6) {
			occlusion += (h - pd) / h * (step == 4 ? 0.55 : 0.45);
		} else {
			shadow = min(shadow, 9.0 * pd / walk);
			walk += clamp(pd, 0.07, 0.30);
			if (shadow < 0.04) {
				break;
			}
		}
	}
	float ao = need_ao ? clamp(1.0 - 0.95 * occlusion, 0.0, 1.0) : 1.0;
	if (shaded) {
		shadow = smoothstep(0.0, 1.0, clamp(shadow, 0.0, 1.0));
	}

	float beat = (0.85 + 0.15 * sin(TIME * 1.6 + seed * 7.0)) * mix(0.35, 1.0, health) * mix(1.0, 0.3, step(0.01, stun));
	float fine = !pure_film || lip > 0.01 || patches > 0 ? grain(q * 1.7 + seed * 2.0) : 0.5;
	vec3 cell_plasma = plasma;
	vec3 cell_membrane = membrane;
	float patch_seam = 0.0;
	float patch_inside = 0.0;
	if (patches > 0) {
		apply_patch(q, fine, cell_plasma, cell_membrane, patch_seam, patch_inside);
	}
	vec3 color = vec3(0.0);
	float alpha = 1.0;
	if (!pure_film) {
		vec3 bump = vec3(grain(q * 2.3 + vec3(0.01, 0.0, 0.0)), grain(q * 2.3 + vec3(0.0, 0.01, 0.0)), grain(q * 2.3 + vec3(0.0, 0.0, 0.01))) - grain(q * 2.3);
		n = normalize(n - (bump - n * dot(bump, n)) * mix(1.2, 0.10, s.flesh));
	}
	vec3 wn = normalize(mat3(MODEL_MATRIX) * n);
	vec3 wv = normalize(CAMERA_POSITION_WORLD - world);
	float edge = 1.0 - clamp(dot(wn, wv), 0.0, 1.0);

	if (!pure_film) {
		float micro = grain(q * 4.3);
		float pores = cells(q * 1.05 + seed);
		vec3 glass = mix(cell_plasma, cell_membrane, 0.30) * mix(0.16, 0.70, smoothstep(0.32, 0.68, fine));
		glass = mix(glass * 0.18, glass, smoothstep(0.07, 0.17, pores));
		glass = mix(glass, cell_membrane * 0.60, clamp(s.bone * 2.2, 0.0, 1.0));
		vec3 horn = mix(plasma * 0.35, vec3(0.62, 0.54, 0.40), smoothstep(0.35, 0.95, s.bone + (fine - 0.5) * 0.6)) * mix(0.7, 1.1, micro);
		vec3 meat = mix(cell_plasma * 0.7, mix(cell_plasma, ember, 0.35), smoothstep(0.35, 0.65, fine)) * mix(0.8, 1.15, micro);

		vec3 albedo = (glass * s.shell + meat * s.flesh + horn * s.bone) / total;
		float rough = mix(0.30, 0.20, s.flesh);
		float f0 = 0.05;
		vec3 through = meat * 0.35 * s.flesh + cell_plasma * 0.22 * s.shell + cell_membrane * 0.05 * s.bone;
		vec3 glow = vec3(0.0);

		if (s.sac > 0.05) {
			vec3 juice = vec3(0.42, 0.05, 0.75);
			float best = 1e3;
			float busy = 0.0;
			int owner = 0;
			for (int i = 0; i < organ_count; i++) {
				float away = length(q.xz - organ_frame[i].xy);
				int kind = int(organ_what[i].x + 0.5);
				if ((kind == 4 || kind == 5 || kind == 7 || (kind > 8 && kind != 10)) && away < best) {
					best = away;
					juice = juice_of(kind);
					busy = organ_state[i].y;
					owner = i;
				}
			}
			float facing = max(dot(n, -dir), 0.0);
			float swirl = grain(q * 1.1 + vec3(0.0, TIME * 0.12, 0.0));
			float clots = smoothstep(0.56, 0.70, grain(q * 2.0 - vec3(0.0, TIME * 0.05, 0.0)));
			albedo = mix(albedo, juice * 0.12, s.sac);
			through = mix(through, juice * 0.16, s.sac);
			glow += juice * s.sac * (pow(facing, 3.0) * smoothstep(0.38, 0.72, swirl) * 0.42 + clots * 0.55) * (0.55 + busy * 1.2);
			rough = mix(rough, 0.09, s.sac);
			int kind = int(organ_what[owner].x + 0.5);
			if (kind == 9) {
				vec4 frame = organ_frame[owner];
				float size = 1.0 + (organ_what[owner].y - 1.0) * 0.09 + (organ_state[owner].z - 1.0) * 0.45;
				vec2 rel = q.xz - frame.xy;
				vec3 c = vec3(dot(rel, frame.zw), q.y, dot(rel, vec2(-frame.w, frame.z))) - vec3(0.25 * size, 0.17, 0.0);
				float gaze = length(cross(normalize(c), normalize(vec3(0.72, 0.68, 0.0))));
				float front = step(0.0, dot(c, vec3(0.72, 0.68, 0.0)));
				float iris = front * smoothstep(0.72, 0.66, gaze);
				float pupil = front * smoothstep(0.42, 0.30, gaze);
				float rays = 0.55 + 0.45 * grain(vec3(atan(c.z, c.y - c.x) * 0.8, gaze * 0.5, seed));
				albedo = mix(albedo, mix(mix(plasma, membrane, 0.55) * (0.35 + 0.5 * swirl), mix(vec3(0.85, 0.16, 0.02) * rays * rays, vec3(0.003), pupil), iris), s.sac);
				through = mix(through, vec3(0.10, 0.07, 0.05) * (1.0 - pupil), s.sac);
				glow = mix(glow, vec3(1.0, 0.22, 0.02) * (iris - pupil) * 0.30 * rays, s.sac);
				rough = mix(rough, 0.05, s.sac);
			} else if (kind == 13) {
				float grana = smoothstep(0.35, 0.62, cells(q * 2.6));
				albedo = mix(albedo, mix(vec3(0.05, 0.22, 0.02), vec3(0.32, 0.62, 0.08), grana), s.sac);
				glow *= 0.35;
			} else if (kind == 12) {
				vec4 frame = organ_frame[owner];
				float size = 1.0 + (organ_what[owner].y - 1.0) * 0.09 + (organ_state[owner].z - 1.0) * 0.45;
				vec2 rel = q.xz - frame.xy;
				vec2 c = vec2(dot(rel, frame.zw), dot(rel, vec2(-frame.w, frame.z))) / size - vec2(0.17, 0.0);
				float r = length(c) / (0.265 + 0.12 * busy);
				float spin = TIME * 1.7 + 6.0 * busy * busy;
				float arm = pow(0.5 + 0.5 * sin(atan(c.y, c.x) * 3.0 + 6.0 * log(r + 0.10) + spin), 2.5) * smoothstep(0.10, 0.40, r) * smoothstep(1.35, 0.80, r);
				vec2 drawn = turn(spin * 0.33 + 2.2 * log(r + 0.10)) * c;
				float bubbles = smoothstep(0.17, 0.06, cells(vec3(drawn * 1.5, spin * 0.012))) * smoothstep(0.25, 0.5, r);
				float pit = smoothstep(0.30, 0.10, r);
				albedo = mix(albedo, mix(vec3(0.010, 0.085, 0.150), vec3(0.42, 0.86, 0.94), clamp(arm * 0.85 + bubbles, 0.0, 1.0)) * (1.0 - 0.9 * pit), s.sac);
				through = mix(through, vec3(0.02, 0.16, 0.24) * (1.0 - pit), s.sac);
				glow = mix(glow, vec3(0.16, 0.62, 0.78) * (arm * (0.22 + 1.1 * busy) + bubbles * 0.25) + vec3(0.30, 0.85, 1.0) * busy * pow(edge, 2.0) * 0.5, s.sac);
			} else if (kind == 11) {
				vec3 pearl = 0.5 + 0.5 * cos(vec3(0.0, 2.1, 4.2) + facing * 9.0 + swirl * 6.0);
				albedo = mix(albedo, mix(vec3(0.75, 0.86, 0.88), pearl, 0.45) * 0.55, s.sac);
				glow = mix(glow, (pearl * 0.10 + busy * vec3(0.7, 1.3, 1.5)), s.sac);
				f0 = mix(f0, 0.35, s.sac);
			}
		}

		color = lit(world, wn, wv, albedo, rough, f0, ao, shadow, through * mix(0.4, 1.0, ao), TIME) + glow * mix(0.55, 1.0, ao);
		color += vec3(0.02, 0.08, 0.09) * pow(edge, 3.5) * (0.4 + 0.6 * ao);
		float sparks = live > 0.0 ? pow(grain(q * 1.9 + vec3(0.0, TIME * 3.0, TIME * 1.3)), 5.0) : 0.0;
		color += SPARK_COLOR * live * clamp(s.shell / total, 0.0, 1.0) * (0.05 + 5.0 * sparks + 0.35 * pow(edge, 2.0));
	}

	if (parry > 0.0) {
		float guard = 0.0;
		for (int i = 0; i < organ_count; i++) {
			if (int(organ_what[i].x + 0.5) == 11) {
				guard = max(guard, smoothstep(FAN_EDGE, FAN_EDGE + 0.2, dot(normalize(q.xz), normalize(organ_frame[i].xy))));
			}
		}
		color += vec3(0.55, 0.95, 1.0) * parry * guard * (0.10 + 1.3 * pow(edge, 1.6));
	}
	if (film > 0.01) {
		float jitter = fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
		vec4 gel = interior(p, q, dir, sun, jitter, beat, near);
		float caust = caustic(world, TIME);
		vec3 day = (SUN_COLOR * (0.50 + 0.45 * caust) * mix(0.45, 1.0, shadow) + SKY_COLOR) * 0.62;
		vec3 wet = wet_spec(world, wn, wv, shadow, caust) * 0.075;
		float skin = 0.05 + 0.80 * pow(edge, 2.6);
		vec3 rind = cell_membrane * day * (0.20 + 0.55 * pow(edge, 1.6)) + vec3(0.03, 0.12, 0.13) * edge;
		rind = mix(rind, mix(CLOT, cell_plasma, 0.35 + 0.65 * fine) * day * 0.22, lip);
		skin = mix(mix(skin, 0.90, lip), 0.42, cut);
		rind = mix(rind, cell_plasma * day * 0.55 * ao * ao, cut);
		if (patches > 0) {
			rind = mix(rind, CLOT * day * 0.35, patch_seam * 0.65);
			skin = mix(skin, 0.90, patch_seam * 0.65);
			gel.rgb = mix(mix(gel.rgb, cell_plasma * 0.85, patch_inside * 0.55), CLOT * 0.35, patch_seam * 0.65);
		}
		gel.rgb *= mix(1.0, 0.35 + 0.65 * ao, cut);
		wet *= (1.0 + 1.2 * lip - 0.7 * cut) * (1.0 - 0.8 * lurking);
		vec3 premult = rind * skin + gel.rgb * day * (1.0 - skin) + wet;
		float solid = clamp(skin + gel.a * (1.0 - skin) + dot(wet, vec3(0.33)), 0.02, 1.0);
		vec3 clear_color = premult / solid;
		color = mix(color, clear_color, film);
		alpha = mix(1.0, solid, film);
		if (decay > 0.0) {
			float pallor = dot(color, vec3(0.30, 0.50, 0.20)) * 1.10 + 0.04;
			color = mix(color, vec3(1.0, 0.90, 0.80) * pallor, film * decay * 0.55);
		}
	}
	if (hurt > 0.0) {
		color += vec3(1.0, 0.30, 0.16) * hurt * (0.12 + 0.6 * edge * edge);
	}
	if (has_heat) {
		color += incandescence(q, edge);
	}
	if (strike > 0.0) {
		color += vec3(1.0, 0.78, 0.38) * strike * smoothstep(0.10, 1.0, q.x * INV_HALF_LENGTH) * smoothstep(0.12, 0.0, body_d) * (0.05 + 0.95 * pow(edge, 1.7));
	}
	if (wind > 0.0) {
		float ember_flow = 0.55 + 0.9 * strands(p * 0.9 - vec3(TIME * 0.5, 0.0, 0.0), 5.0);
		color += vec3(1.0, 0.40, 0.09) * wind * arm_heat(p) * ember_flow * (0.35 + 1.1 * pow(edge, 1.3));
	}
	if (dying > 0.0) {
		vec3 deep = local_eye - dir * (local_eye.y / dir.y);
		float spread = length((deep.xz - NUCLEUS.xz) * vec2(INV_HALF_LENGTH, INV_HALF_WIDTH));
		color += FRESH * dying * smoothstep(0.12, 0.0, body_d) * exp(-spread * spread * 3.0) * (0.14 + 0.42 * heartbeat(TIME));
	}
	if (stun > 0.0) {
		float jolted = smoothstep(0.0, 0.18, stun);
		float tick = floor(TIME * 16.0);
		float flicker = hash1(tick);
		float leap = smoothstep(0.50, 0.68, grain(q * 0.55 + vec3(hash1(tick + 4.0), 0.0, tick * 0.213)));
		float arcs = strands(q * 0.62 + vec3(hash1(tick + 1.0), tick * 0.137, 0.0), 12.0) * leap;
		float bleached = dot(color, vec3(0.30, 0.50, 0.20));
		color = mix(color, vec3(0.62, 0.78, 0.92) * (bleached * 1.10 + 0.02), jolted * (0.40 + 0.22 * flicker));
		color += vec3(0.50, 0.70, 1.0) * jolted * (arcs * (0.6 + 0.9 * flicker) + pow(edge, 2.2) * (0.18 + 0.45 * flicker));
	}

	color = lurk(color, lurking);
	ALBEDO = dry ? color : submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = coverage * alpha * (dry ? 1.0 : overhead(world)) * (1.0 - smoothstep(0.85, 1.0, lysis));
	vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * MODEL_MATRIX * vec4(local_eye + dir * sheathed(local_eye, dir, t), 1.0);
	DEPTH = clip.z / clip.w;
}
