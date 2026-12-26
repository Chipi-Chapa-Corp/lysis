extends Node3D
class_name CreatureVisual

const CREATURE_SHADER := preload("res://shaders/creature.gdshader")
const LASH_SHADER := preload("res://shaders/lash.gdshader")
const CILIA_SHADER := preload("res://shaders/cilia.gdshader")

const HALF_LENGTH := 1.12
const HALF_WIDTH := 0.64
const NOSE_TAPER := 0.17
const NODES := 24
const TAIL_POINTS := 11
const HEADER := 40
const ORGAN_STRIDE := 10
const MEALS := 6
const MEAL_STRIDE := 5
const WOUND_BASE := HEADER + NODES * 2
const CRACK_BASE := WOUND_BASE + NODES
const MEAL_BASE := CRACK_BASE + NODES
const TAIL_BASE := MEAL_BASE + MEALS * MEAL_STRIDE
const TAIL_STRIDE := 1 + TAIL_POINTS * 2
const MAX_ORGANS := 12
const GROWTH_SECONDS := 0.9
const LYSIS_SECONDS := 1.7
const LYSIS_REACH := 3.4
const ARMOR_ARC := 0.84
const BUCKLER_RADIUS := 0.75
const BUCKLER_SCALE := BUCKLER_RADIUS / 0.95
const BUCKLER_MOUNT := PI / 2.0
const BUCKLER_BOX := Vector3(1.15, 0.72, 1.15)
const HOLE_DEPTH := 0.66
const WOUND_NODES := 3
const SHOCK_RECHARGE := 2.4

const DART_RECHARGE := 0.7
const COILS := 4
const ARMS := 2
const ARM_JOINTS: Array[int] = [0, 2, 5, 8, 10]
const ARM_GIRTH := 0.55
const ARM_MARGIN := 0.06
const BALLS: Array[Vector2] = [
	Vector2(0.42, 0.56), Vector2(0.28, 0.52), Vector2(0.08, 0.32), Vector2(0.20, 0.44), Vector2(0.06, 0.48), Vector2(0.28, 0.50), Vector2(-0.25, 1.05),
	Vector2(0.35, 0.50), Vector2(0.02, 0.36), Vector2(0.20, 0.48), Vector2(0.30, 0.54), Vector2(0.32, 0.78), Vector2(0.30, 0.62), Vector2(0.18, 0.58),
]
const BALL_MARGIN := 0.06
const PLATE_MARGIN := 0.12
const TORSO_MARGIN := Vector3(0.06, 0.56, 0.06)
const PARRY_SECONDS := 0.34
const INHALE_SECONDS := 1.1
const RIVAL_COATS := 5
const MAX_PATCHES := 4
const GRAFT_HEADER := 3
const PATCH_STRIDE := 3
const CHUNK_SPAN := 0.68
const CHUNK_GAP := 0.36
const CHUNK_HEIGHT := 0.02
const FINISHABLE := 0.25
const FINISH_BLUR := 0.02
const CORE_BARED := Vector2(0.65, 0.95)
const CORE_BLAZE := Vector3(2.0, 0.26, 0.05)
const CORE_THROB := 3.0
const GASHES := 8
const GASH_HEIGHT := 0.20
const GRAVE := 0.30
const GRAVITY := 0.6
const WEEP_ONSET := 1.0
const BITE_REACH := 0.46
const BITE_GAPE := 0.6
const BITE_FLARE := 1.15
const BITE_NICK := 0.14
const BITE_RAGGED := 1.54
const FOOTING := 0.10
const DASH_JUMP := 0.1
const THRUST_SECONDS := 0.8
const WHIP_RATE := 40.0
const WHIP_LAG := 1.05
const WHIP_SWAY := 0.55
const WITHER := 0.07
const SPENT := 0.06
const LURK_RATE := 5.0
const STRIKE_FADE := 0.35
const JOLT_FADE := 0.18
const JOLT_BLEACH := 0.108
const CROWN_RATE := 3.0
const KINDLE_RATE := 11.0
const BLOOM_FADE := 0.7
const COIL_SQUEEZE := Vector3(-0.24, 0.10, 0.15)
const QUIVER_ONSET := 0.65
const QUIVER_RATE := 78.0
const QUIVER_SQUEEZE := 0.12
const QUIVER_YAW := 0.03
const LIMP_SPRAWL := Vector3(0.10, -0.06, -0.08)
const LIMP_HOLD := 0.35
const LIMP_PALLOR := 0.64
const LIMP_PULSE := 0.6
const STATE_SHOWN := 0.02
const BRACE_ARC := 0.95
const BRACE_GAP := Vector2(0.16, 0.55)
const BRACE_HEIGHT := 0.56
const BRACE_CURL := 0.95
const BRACE_BEND := 0.28
const BRACE_CODE := """
shader_type spatial;
render_mode unshaded, cull_disabled, blend_mix, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

uniform float tension = 0.0;

varying vec3 world;
varying vec3 facing;

void vertex() {
	VERTEX.xz *= mix(0.90, 1.0, tension);
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	facing = mat3(MODEL_MATRIX) * NORMAL;
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	vec3 v = normalize(CAMERA_POSITION_WORLD - world);
	vec3 n = normalize(facing);
	n *= sign(dot(n, v));
	float rim = pow(1.0 - dot(n, v), 2.5);
	float hem = smoothstep(0.80, 0.97, abs(q.y));
	float crest = 1.0 - smoothstep(0.07, 0.17, abs(q.y));
	float fibre = strands(vec3(q.x * 2.6, q.y * 0.12, 0.37), 7.0);
	float tips = 1.0 - smoothstep(0.72, 1.0, abs(q.x));
	vec3 color = lit(world, n, v, mix(vec3(0.50, 0.54, 0.54), vec3(0.78, 0.80, 0.76), crest), 0.30, 0.10, 1.0, 1.0, vec3(0.10 + 0.22 * crest), TIME);
	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = clamp(0.22 + 0.55 * rim + 0.60 * hem + 0.65 * crest + 0.22 * fibre, 0.0, 0.92) * tips * smoothstep(0.0, 0.7, tension) * overhead(world);
}
"""
const FOAM_CODE := """
const vec3 SHALLOW = vec3(0.14, 0.66, 0.76);
const vec3 SPRAY = vec3(0.78, 0.97, 1.0);
const vec3 AERATED = vec3(1.04, 0.98, 0.86);
const vec3 SUNLIT = vec3(1.0, 0.80, 0.48);

vec2 foam(float side, float streaks, float churn, float bubbles, float ragged) {
	float froth = smoothstep(0.24, 0.08, bubbles);
	float frayed = side + (churn - 0.42) * ragged;
	float body = smoothstep(1.0, 0.86, frayed);
	float shear = smoothstep(0.55, 0.80, frayed) * body;
	return vec2(clamp(shear * 0.7 + froth + streaks * 0.5, 0.0, 1.0), (0.26 + 0.45 * shear + 0.65 * froth + 0.45 * streaks) * body);
}
"""
const PROW_ARC := 0.5
const PROW_SPAN := Vector2(5.0, 3.6)
const PROW_CODE := """
shader_type spatial;
render_mode unshaded, cull_disabled, blend_premul_alpha, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"
""" + FOAM_CODE + """
uniform float tension = 0.0;
uniform float thrust = 0.0;
uniform float guard = 0.0;
uniform float guard_arc;
uniform vec2 guard_gap;
uniform float tip = 2.0;
uniform vec2 flesh = vec2(1.12, 0.64);

varying vec2 at;
varying vec3 world;

void vertex() {
	at = VERTEX.xz;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float side = abs(at.y);
	float bank = at.y < 0.0 ? 0.37 : 0.0;
	float outside = smoothstep(1.0, 1.22, length(at / flesh));
	vec4 ink = vec4(0.0);

	if (tension > 0.0) {
		float root = flesh.x * 0.80;
		float reach = tip + mix(0.25, 0.60, tension);
		float u = clamp((reach - at.x) / (reach - root), 0.0, 1.0);
		float girth = mix(0.28, 0.60, tension) * pow(u, 0.62) + 0.001;
		float q = at.y / girth;
		float drawn = at.x * 0.34 + TIME * 1.5;
		float bubbles = cells(vec3(at.x * 1.1 + TIME * 1.9, at.y * 1.25, TIME * 0.3));
		float churn = grain(vec3(drawn, q * 0.42, TIME * 0.4)) + (0.32 - bubbles) * 0.35;
		float pull = strands(vec3(drawn * 0.45, q * 0.62, TIME * 0.25), 8.0);
		vec2 wash = foam(abs(q), pull, churn, bubbles, 1.35);
		float ripple = 0.5 + 0.5 * cos((length(at - vec2(root, 0.0)) + (churn - 0.5) * 0.30) * 24.0 + TIME * 16.0);
		float open = outside * smoothstep(root - 0.45, root + 0.10, at.x + (churn - 0.42) * 0.5);
		float gathered = mix(0.45, 1.0, tension) * open * smoothstep(0.0, 0.25, u);
		float density = wash.y * (0.40 + 0.85 * ripple * ripple) * mix(0.12, 1.0, smoothstep(0.15, 0.65, abs(q))) * gathered;
		float glint = smoothstep(0.42, 0.70, grain(vec3(drawn * 0.8, at.y * 2.6, 0.7))) * exp(-side * 8.0) * gathered * tension;
		vec3 color = mix(SHALLOW, mix(SPRAY, AERATED, tension), wash.x * 0.9);
		ink += vec4(color * density + SUNLIT * glint * 1.3, density * 0.9 + glint * 0.35);
	}

	if (thrust > 0.0) {
		float sweep = tip + 0.26 - at.x;
		float flank = 0.48 * pow(max(sweep, 0.0), 0.60);
		float peel = at.x * 0.42 + TIME * 3.0;
		float bubbles = cells(vec3(at.x * 1.0 + TIME * 5.0, at.y * 1.2, TIME * 0.7 + bank));
		float churn = grain(vec3(peel, at.y * 0.9, TIME * 0.5 + bank)) + (0.32 - bubbles) * 0.20;
		float streaks = strands(vec3(peel * 0.35, (side - flank) * 2.6, TIME * 0.4 + bank), 6.0);
		float band = mix(0.13, 0.36, smoothstep(0.0, 1.6, sweep));
		vec2 wash = foam(abs(side - flank + band * 0.45) / band, streaks, churn, bubbles, 2.2);
		float density = wash.y * smoothstep(-0.04, 0.14, sweep + (churn - 0.42) * 0.5) * smoothstep(2.6 + (churn - 0.42) * 2.0, 0.6, sweep) * mix(0.25, 1.0, outside) * thrust;
		ink += vec4(mix(SHALLOW, AERATED, wash.x), 0.9) * density;
	}

	if (guard > 0.0) {
		float across = atan(at.y, at.x) / guard_arc;
		float full = sqrt(max(1.0 - across * across, 0.0));
		float skin = 1.0 / length(normalize(at + vec2(0.0001, 0.0)) / flesh);
		float depth = skin + mix(guard_gap.x, guard_gap.y, full) + 0.06 - length(at) / mix(0.92, 1.0, guard);
		float moon = 0.38 * full;
		float bubbles = cells(vec3(across * 1.5, depth * 1.3 + TIME * 0.6, TIME * 0.4));
		float churn = grain(vec3(across * 0.9, depth * 0.8 + TIME * 0.7, TIME * 0.25)) + (0.32 - bubbles) * 0.45;
		float streaks = strands(vec3(across * 0.35, depth * 1.9 + TIME * 0.35, 0.61), 7.0);
		float lead = depth + (churn - 0.42) * 0.30;
		vec2 wash = foam(abs(lead / moon - 0.42) * 1.5, streaks, churn, bubbles, 0.6);
		float crest = exp(-pow((lead - 0.07) * 15.0, 2.0)) * (0.35 + 1.1 * smoothstep(0.30, 0.65, churn));
		float horn = smoothstep(0.05, 0.55, full + (churn - 0.42) * 0.5) * step(abs(across), 1.0) * smoothstep(0.0, 0.35, guard);
		float density = min(wash.y * 0.8 + crest, 1.2) * horn;
		ink += vec4(mix(SHALLOW, SPRAY, clamp(wash.x * 0.8 + crest, 0.0, 1.0)) * density, density * 0.85);
	}

	float alpha = min(ink.a, 1.0) * overhead(world);
	ALBEDO = submerge(ink.rgb, world, 1.0 - SCREEN_UV.y) * overhead(world) * smoothstep(0.0, 0.05, ink.a);
	ALPHA = alpha;
}
"""
const WAKE_KNOTS := 10
const WAKE_SECONDS := 0.25
const WAKE_STEP := WAKE_SECONDS / (WAKE_KNOTS - 2)
const WAKE_FADE := 0.22
const WAKE_LEAP := 4.0
const WAKE_CODE := """
shader_type spatial;
render_mode unshaded, cull_disabled, blend_mix, depth_draw_never, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"
""" + FOAM_CODE + """
uniform vec3 trail[10];
uniform float phase = 0.0;
uniform float girth = 1.0;
uniform float presence = 0.0;
uniform float blade = 0.0;
uniform float reached = 8.0;
uniform vec4 torso = vec4(1.0, 0.0, 1.45, 0.83);
uniform vec3 membrane : source_color = vec3(0.90, 0.72, 0.45);

varying vec3 world;
varying float age;

vec3 knot(int i) {
	return trail[clamp(i, 0, 9)];
}

vec3 course(float f) {
	int i = int(min(f, 8.999));
	float t = f - float(i);
	vec3 a = knot(i - 1);
	vec3 b = knot(i);
	vec3 c = knot(i + 1);
	vec3 d = knot(i + 2);
	return b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
}

void vertex() {
	float f = UV.x * 9.0;
	age = clamp((f < 1.0 ? f * phase : f - 1.0 + phase) / reached, 0.0, 1.0);
	vec2 along = course(max(f - 0.4, 0.0)).xz - course(min(f + 0.4, 9.0)).xz;
	vec2 across = vec2(-along.y, along.x) / max(length(along), 0.0001);
	float spread = mix(0.74, 0.56, blade) * pow(1.0 - age, mix(0.42, 0.55, blade));
	vec2 off = across * (UV.y * 2.0 - 1.0) * girth * spread;
	VERTEX = course(f) + vec3(off.x, -0.08, off.y);
	world = VERTEX;
}

void fragment() {
	float side = abs(UV.y * 2.0 - 1.0);
	float soft = fwidth(side) * 1.5;
	float hem = 1.0 - smoothstep(1.0 - soft, 1.0, side);
	vec2 off = world.xz - trail[0].xz;
	float clear = smoothstep(0.80, 1.12, length(vec2(dot(off, torso.xy), dot(off, vec2(-torso.y, torso.x))) / torso.zw));

	float streaks = strands(vec3(UV.y * mix(0.55, 0.80, blade), age * 0.5 - TIME * mix(0.7, 2.2, blade), 0.31), 7.0);
	float churn = grain(vec3(world.xz * mix(0.55, 0.80, blade), TIME * 0.35));
	float bubbles = cells(vec3(world.xz * mix(0.62, 1.05, blade), TIME * 0.4));
	vec2 wash = foam(side, streaks, churn, bubbles, mix(0.35, 1.5, age));
	float jet = blade * smoothstep(0.60, 0.05, side + (churn - 0.42) * 1.8) * smoothstep(0.05, 0.70, streaks + 0.9 * smoothstep(0.42, 0.14, bubbles));
	vec3 color = mix(mix(SHALLOW, mix(SPRAY, AERATED, blade), wash.x), mix(AERATED, mix(SUNLIT, membrane, 0.5), 0.6) * 1.1, jet);

	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = clamp(wash.y * (1.0 + 0.35 * blade) + jet * 0.45, 0.0, 0.95) * smoothstep(1.0, 0.70, age) * hem * clear * presence * overhead(world);
}
"""
const CHUNK_CODE := """
shader_type spatial;
render_mode unshaded, cull_front, blend_mix, depth_draw_always, shadows_disabled, fog_disabled;

#include "res://shaders/ocean.gdshaderinc"

const float GIRTH = 0.218;
const vec3 CLOT = vec3(0.16, 0.010, 0.016);

uniform vec3 plasma : source_color;
uniform vec3 membrane : source_color;
uniform float seed;
uniform float lysis = 0.0;

varying vec3 local_point;
varying flat vec3 local_eye;
varying flat vec3 half_box;
varying flat vec3 squeeze;

void vertex() {
	float clench = 0.05 * sin(TIME * 3.1 + seed * 40.0) + 0.025 * sin(TIME * 7.3);
	squeeze = vec3(1.0 - clench * 0.5, 1.0 - clench * 0.5, 1.0 + clench);
	half_box = abs(VERTEX) / GIRTH;
	local_point = VERTEX / GIRTH;
	local_eye = (inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz / GIRTH;
}

float egg(vec3 p, vec3 r) {
	float k = length(p / r);
	return k * (k - 1.0) / max(length(p / (r * r)), 1e-4);
}

float relief(vec3 p) {
	return (grain(p * 0.35 + seed) - 0.5) * 0.72 + (grain(p * 1.1) - 0.5) * 0.22;
}

float field(vec3 p) {
	p *= squeeze;
	float eaten = lysis > 0.0 ? lysis * (0.25 + 2.2 * grain(p * 0.6 + seed)) : 0.0;
	return (egg(p, vec3(0.92, 0.62, 0.76)) + relief(p) + eaten) * 0.6;
}

vec3 slope(vec3 p) {
	vec3 n = vec3(0.0, 1e-5, 0.0);
	int zero = min(int(TIME), 0);
	for (int i = zero; i < 4; i++) {
		vec3 k = 2.0 * vec3(float(((i + 3) >> 1) & 1), float((i >> 1) & 1), float(i & 1)) - 1.0;
		n += k * field(p + k * 0.012);
	}
	return normalize(n);
}

void fragment() {
	vec3 dir = normalize(local_point - local_eye);
	float pixel = max(length(fwidth(dir)) * 0.7, 0.0002);
	vec3 inv = 1.0 / dir;
	vec3 enter = min((-half_box - local_eye) * inv, (half_box - local_eye) * inv);
	vec2 span = crossing(local_eye * (1.0 / 1.38), dir * (1.0 / 1.38));
	float t = max(max(max(enter.x, enter.y), max(enter.z, 0.0)), span.x);
	float far = min(length(local_point - local_eye), span.y);
	if (t > far) {
		discard;
	}
	float closest = 1e3;
	float closest_t = t;
	for (int i = 0; i < 24 && t < far && closest > 0.5; i++) {
		float d = field(local_eye + dir * t);
		float ratio = d / (pixel * t);
		if (ratio < closest) {
			closest = ratio;
			closest_t = t;
		}
		t += max(d * 1.05, pixel * t * 0.45);
	}
	float cover = clamp(1.4 - closest, 0.0, 1.0);
	if (cover < 0.01) {
		discard;
	}

	vec3 p = local_eye + dir * closest_t;
	vec3 n = slope(p);
	vec3 q = p * squeeze + seed;
	float fine = grain(q * 0.9);
	float pits = cells(q * 0.9);
	float fibre = strands(q * vec3(0.35, 1.3, 1.3), 6.0);
	float gore = smoothstep(-0.06, 0.08, relief(p * squeeze) + (fine - 0.5) * 0.35 + dot(p, vec3(0.13, 0.03, 0.10)));
	float nuclei = smoothstep(0.17, 0.07, pits) * (1.0 - gore);

	float e = 0.012;
	vec3 gq = q * 2.0;
	float g0 = grain(gq);
	vec3 bump = vec3(grain(gq + vec3(e, 0.0, 0.0)), grain(gq + vec3(0.0, e, 0.0)), grain(gq + vec3(0.0, 0.0, e))) - g0;
	n = normalize(n - (bump - n * dot(bump, n)) * mix(1.4, 3.0, gore));

	vec3 v = -dir;
	float omf = 1.0 - clamp(dot(n, v), 0.0, 1.0);
	float rim = omf * omf * sqrt(omf);
	vec3 rind = mix(plasma, membrane, smoothstep(0.40, 0.70, fine) * 0.35 + rim * 0.4) * (0.35 + 0.8 * grain(q * 2.7));
	rind = mix(mix(rind, CLOT, fibre * 0.55), membrane, nuclei * 0.6);
	vec3 meat = mix(CLOT, mix(CLOT, membrane, 0.35), fibre * 0.7) * (0.4 + fine);
	vec3 albedo = mix(rind, meat, gore);
	vec3 through = mix(mix(plasma, membrane, 0.2), CLOT, gore) * 0.26;

	vec3 world = (MODEL_MATRIX * vec4(p * GIRTH, 1.0)).xyz;
	vec3 wn = normalize(mat3(MODEL_MATRIX) * n);
	vec3 wv = normalize(CAMERA_POSITION_WORLD - world);
	float ao = clamp(0.8 + 0.45 * n.y, 0.3, 1.0) * clamp(field(p + n * 0.14) / 0.084, 0.3, 1.0) * mix(1.0, 0.55, gore);
	vec3 color = lit(world, wn, wv, albedo * 0.75, mix(0.12, 0.20, gore), 0.045, ao, 1.0, through, TIME);
	color += membrane * rim * (1.0 - gore) * 0.16;

	ALBEDO = submerge(color, world, 1.0 - SCREEN_UV.y);
	ALPHA = cover * mix(0.94, 1.0, gore) * overhead(world) * (1.0 - smoothstep(0.85, 1.0, lysis));
	vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * vec4(world, 1.0);
	DEPTH = clip.z / clip.w;
}
"""

enum Organ { SPIKE, MANDIBLE, FLAGELLUM, JET, TOXIN, SHOCK, ARMOR, SUCKER, LIMB, OCELLUS, NEEDLER, REFLEXOR, VACUOLE, PLASTID }
enum Kindling { STRIKE, ARM, STORM, RUSH }

const BLADES: Array[Organ] = [Organ.SPIKE, Organ.MANDIBLE, Organ.NEEDLER]
const BLADE_HEAT := Vector3(1.45, 0.80, 0.14)
const ARM_HEAT := Vector3(1.30, 0.52, 0.13)
const STORM_HEAT := Vector3(0.62, 0.42, 1.55)
const INHALE_HEAT := Vector3(0.30, 0.95, 1.05)

const COATS := [
	{"plasma": Color(0.70, 0.36, 0.13), "membrane": Color(0.96, 0.78, 0.48), "ember": Vector3(1.0, 0.22, 0.03)},
	{"plasma": Color(0.62, 0.13, 0.20), "membrane": Color(0.96, 0.58, 0.52), "ember": Vector3(0.95, 0.05, 0.22)},
	{"plasma": Color(0.22, 0.42, 0.62), "membrane": Color(0.62, 0.86, 0.96), "ember": Vector3(0.95, 0.40, 0.08)},
	{"plasma": Color(0.42, 0.52, 0.10), "membrane": Color(0.84, 0.92, 0.48), "ember": Vector3(0.90, 0.30, 0.04)},
	{"plasma": Color(0.46, 0.20, 0.60), "membrane": Color(0.86, 0.66, 0.96), "ember": Vector3(0.95, 0.12, 0.42)},
	{"plasma": Color(0.70, 0.50, 0.12), "membrane": Color(0.98, 0.88, 0.50), "ember": Vector3(0.75, 0.16, 0.05)},
	{"plasma": Color(0.85, 0.10, 0.24), "membrane": Color(1.0, 0.62, 0.66), "ember": Vector3(1.0, 0.05, 0.30)},
	{"plasma": Color(0.10, 0.16, 0.62), "membrane": Color(0.58, 0.66, 1.0), "ember": Vector3(0.35, 0.45, 1.0)},
	{"plasma": Color(0.05, 0.22, 0.16), "membrane": Color(0.42, 0.78, 0.60), "ember": Vector3(0.65, 0.95, 0.10)},
	{"plasma": Color(0.75, 0.20, 0.30), "membrane": Color(1.0, 0.70, 0.70), "ember": Vector3(1.0, 0.12, 0.30)},
]

static var _lash_mesh: ArrayMesh
static var _cilia_mesh: ArrayMesh
static var _brace_mesh: ArrayMesh
static var _prow_mesh: PlaneMesh
static var _wake_mesh: ArrayMesh
static var _chunk_mesh: BoxMesh
static var _overlay_shaders: Dictionary[String, Shader] = {}
static var _rest_outlines := PackedVector2Array()

var speed: float = 0.0
var velocity: Vector2 = Vector2.ZERO
var heading: float = 0.0

var sprouts: Array[Vector2] = []
var solo: bool = false
var dry: bool = false
var wounds := PackedFloat32Array()
var holes := PackedVector2Array()
var lysis: float = 0.0
var stretch: float = 1.0
var in_upwelling: bool = false
var can_rise: bool = false
var can_sink: bool = false
var boss: int = -1
var is_king: bool = false
var hidden: bool = false
var sight: float = 0.0
var size: float = 1.0
var seep: float = 0.0
var gashes := PackedVector4Array()
var weeping: float = 0.0
var lurking: float = 0.0
var kindled := PackedFloat32Array([0.0, 0.0, 0.0, 0.0])

var _embers := PackedFloat32Array([0.0, 0.0, 0.0, 0.0])
var _bloom: float = 0.0
var _aura: Aura
var _hull: MeshInstance3D
var _material: ShaderMaterial
var _cilia: ShaderMaterial
var _lashes: Array[MeshInstance3D] = []
var _tongues: Array[MeshInstance3D] = []
var _lash_spines: Array[PackedVector2Array] = []
var _tongue_spines: Array[PackedVector2Array] = []
var _bucklers: Array[MeshInstance3D] = []
var _rupture: Vector2 = Vector2.ZERO
var _coat: Dictionary
var _seed: float = 0.0
var _shift := PackedVector2Array()
var _fray := PackedFloat32Array()
var _grown: Array[float] = []
var _kinds: Array[int] = []
var _stroke: float = 0.0
var _roll: float = 0.0
var _roll_speed: float = 0.0
var _pitch: float = 0.0
var _pitch_speed: float = 0.0
var _bite: float = 0.0
var _bites := PackedVector3Array()
var _footings := PackedVector2Array()
var _dash_reload: float = 0.0
var _thrust: float = 0.0
var _whip: float = 0.0
var _charge: float = 0.0
var _parry_ratio: float = 0.0
var _recovery_ratio: float = 0.0
var _dash_ratio: float = 0.0
var _lunge_ratio: float = 0.0
var _quiver: float = 0.0
var _brace: MeshInstance3D
var _prow: MeshInstance3D
var _wake: MeshInstance3D
var _trail := PackedVector3Array()
var _trail_clock: float = 0.0
var _trail_seconds: float = 0.0
var _streak: float = 0.0
var _streak_blade: float = 0.0
var _streak_force: float = 0.0
var _last_lysis: float = -1.0
var _last_lurking: float = -1.0
var _last_bites: int = -1
var _last_phys_frame: int = -1
var _growing: bool = true
var _had_heat: bool = false
var _param_cache: Dictionary[StringName, Variant] = {}
var _cover_buf := PackedFloat32Array()
var _meals_buf := PackedVector4Array()
var _meal_kinds_buf := PackedFloat32Array()
var _org_what := PackedVector4Array()
var _org_frame := PackedVector4Array()
var _org_state := PackedVector4Array()
var _org_heat := PackedVector3Array()
var _org_balls := PackedVector4Array()
var _arm_joints := PackedVector2Array()
var _arm_balls := PackedVector3Array()
var _coil_buf := PackedVector4Array()
var _bite_buf := PackedVector3Array()
var _patch_pos := PackedVector3Array()
var _patch_plasma := PackedVector3Array()
var _patch_membrane := PackedVector3Array()
var _last_patch_key: int = -1
var _held_chunk: MeshInstance3D
var _ring_img := Image.create_empty(NODES, 2, false, Image.FORMAT_RGF)
var _ring_tex: ImageTexture
var _ring_bytes := PackedByteArray()
var _aura_glows: Dictionary[StringName, float] = {
	&"strike": 0.0, &"wind": 0.0, &"storm": 0.0, &"shock": 0.0, &"dying": 0.0, &"bloom": 0.0, &"crown": 0.0,
}


static func _ensure_rest_outlines() -> void:
	if _rest_outlines.size() == NODES:
		return
	_rest_outlines.resize(NODES)
	for i in NODES:
		_rest_outlines[i] = rest_outline(i * TAU / NODES)


func setup(coat: int, seed_value: float) -> void:
	_ensure_rest_outlines()
	_coat = COATS[coat % COATS.size()]
	_material = ShaderMaterial.new()
	_material.shader = CREATURE_SHADER
	_dress(_material, seed_value)
	_hull = _make_hull(_material)
	_shift.resize(NODES)
	holes.resize(NODES)
	_fray.resize(NODES)
	_cover_buf.resize(NODES)
	_meals_buf.resize(MEALS)
	_meal_kinds_buf.resize(MEALS)
	_org_what.resize(MAX_ORGANS)
	_org_frame.resize(MAX_ORGANS)
	_org_state.resize(MAX_ORGANS)
	_org_heat.resize(MAX_ORGANS)
	_org_balls.resize(MAX_ORGANS)
	_arm_joints.resize(ARMS * ARM_JOINTS.size())
	_arm_balls.resize(ARMS)
	_coil_buf.resize(COILS)
	_bite_buf.resize(GASHES)
	_patch_pos.resize(MAX_PATCHES)
	_patch_plasma.resize(MAX_PATCHES)
	_patch_membrane.resize(MAX_PATCHES)
	_ring_tex = ImageTexture.create_from_image(_ring_img)
	_material.set_shader_parameter("ring_tex", _ring_tex)
	_seed = seed_value
	apply_wounds(PackedFloat32Array())
	if not solo:
		_grow_cilia()
		_grow_overlays()
		_aura = Aura.new(seed_value)
		add_child(_aura)


func _make_hull(material: ShaderMaterial) -> MeshInstance3D:
	var box := BoxMesh.new()
	box.size = Vector3.ONE * 2.0
	var hull := MeshInstance3D.new()
	hull.mesh = box
	hull.material_override = material
	hull.custom_aabb = AABB(Vector3(-6, -2, -6), Vector3(12, 4, 12))
	add_child(hull)
	return hull


func _dress(material: ShaderMaterial, seed_value: float) -> void:
	material.set_shader_parameter("plasma", _coat["plasma"])
	material.set_shader_parameter("membrane", _coat["membrane"])
	material.set_shader_parameter("ember", _coat["ember"])
	material.set_shader_parameter("seed", seed_value)
	material.set_shader_parameter("solo", solo)
	material.set_shader_parameter("dry", dry)


func plasma_color() -> Color:
	return _coat["plasma"]


func membrane_color() -> Color:
	return _coat["membrane"]


static func coat_for_peer(peer_id: int, local_peer_id: int) -> Dictionary:
	return COATS[0] if peer_id == local_peer_id else COATS[(1 + absi(peer_id) % RIVAL_COATS) % COATS.size()]


static func rest_outline(mount: float) -> Vector2:
	return Vector2(cos(mount) * HALF_LENGTH, sin(mount) * HALF_WIDTH * (1.0 - NOSE_TAPER * cos(mount)))


static func rest_normal(mount: float) -> Vector2:
	var tangent := rest_outline(mount + 0.01) - rest_outline(mount - 0.01)
	return Vector2(tangent.y, -tangent.x).normalized()


func normal_at(mount: float) -> Vector2:
	return (rest_normal(mount) * Vector2(1.0 / stretch, stretch)).normalized()


func outline(mount: float) -> Vector2:
	var f := fposmod(mount, TAU) / TAU * NODES
	var i := int(f) % NODES
	return rest_outline(mount) + _shift[i].lerp(_shift[(i + 1) % NODES], f - floorf(f))


func perimeter_world(mount: float, pad: float = 0.0) -> Vector3:
	var at := outline(mount) + normal_at(mount) * pad
	return global_transform * Vector3(at.x, 0.0, at.y)


func outward(mount: float) -> Vector2:
	return normal_at(mount).rotated(heading)


func world_to_mount(world_pt: Vector3) -> float:
	var q := global_transform.affine_inverse() * world_pt
	var x := clampf(q.x / HALF_LENGTH / stretch, -1.0, 1.0)
	return atan2(q.z * stretch / (HALF_WIDTH * (1.0 - NOSE_TAPER * x)), q.x / HALF_LENGTH / stretch)


func bite() -> void:
	_bite = 1.0


func bloom() -> void:
	_bloom = 1.0


func set_combat_feel(charge: float, parry_ratio: float) -> void:
	set_combat_states(charge, parry_ratio, 0.0, 0.0, 0.0)


func set_combat_states(charge: float, parry_ratio: float, recovery_ratio: float, dash_ratio: float, lunge_ratio: float) -> void:
	_charge = charge
	_parry_ratio = parry_ratio
	_recovery_ratio = recovery_ratio
	_dash_ratio = dash_ratio
	_lunge_ratio = lunge_ratio


func dissolve(alive: bool, delta: float) -> void:
	if not alive and lysis == 0.0:
		_rupture = _weakest_spot()
	lysis = 0.0 if alive else minf(1.0, lysis + delta / LYSIS_SECONDS)
	visible = lysis < 1.0
	if lysis == _last_lysis:
		return
	_last_lysis = lysis
	_material.set_shader_parameter("lysis", lysis)
	_material.set_shader_parameter("rupture", _rupture)
	if _cilia != null:
		_cilia.set_shader_parameter("lysis", lysis)
		_cilia.set_shader_parameter("rupture", _rupture)
		_held_chunk.material_override.set_shader_parameter("lysis", lysis)
	for skin in _lashes:
		skin.material_override.set_shader_parameter("lysis", lysis)
	for skin in _tongues:
		skin.material_override.set_shader_parameter("lysis", lysis)
	for skin in _bucklers:
		skin.material_override.set_shader_parameter("lysis", lysis)


func _weakest_spot() -> Vector2:
	var worst := 0
	for i in NODES:
		if wounds[i] > wounds[worst]:
			worst = i
	return rest_outline(worst * TAU / NODES)


func gash_mouth(i: int) -> Vector3:
	return global_transform * Vector3(gashes[i].x * stretch, GASH_HEIGHT, gashes[i].y / stretch)


func lysis_front() -> PackedVector3Array:
	var front := PackedVector3Array()
	for i in 5:
		var at := _rupture + Vector2.from_angle(randf() * TAU) * lysis * LYSIS_REACH
		if (at / Vector2(HALF_LENGTH, HALF_WIDTH)).length() < 1.0:
			front.append(global_transform * Vector3(at.x * stretch, 0.0, at.y / stretch))
	return front


func sync_state(flat: PackedFloat32Array, organs: PackedFloat32Array, health: float, ahead: float, delta: float) -> void:
	size = flat[4]
	stretch = flat[20]
	in_upwelling = flat[22] > 0.5
	can_rise = flat[23] > 0.5
	can_sink = flat[24] > 0.5
	hidden = flat[31] > 0.5
	velocity = Vector2(flat[5], flat[6])
	speed = velocity.length()
	heading = flat[3] + flat[7] * ahead
	position = Vector3(flat[0] + flat[5] * ahead, flat[1] + flat[8] * ahead, flat[2] + flat[6] * ahead)

	var side_slip := velocity.dot(Vector2(-sin(heading), cos(heading)))
	_roll_speed += ((flat[7] * 0.085 - side_slip * 0.045 - _roll) * 90.0 - _roll_speed * 9.0) * delta
	_roll = clampf(_roll + _roll_speed * delta, -0.7, 0.7)
	_pitch_speed += ((clampf(flat[8] * 0.05, -0.5, 0.5) - _pitch) * 60.0 - _pitch_speed * 8.0) * delta
	_pitch += _pitch_speed * delta
	basis = (Basis(Vector3.UP, -heading) * Basis(Vector3.BACK, _pitch) * Basis(Vector3.RIGHT, _roll)).scaled(Vector3.ONE * size) * _flex(delta)

	var effort := clampf(absf(flat[18]) + absf(flat[17]) * 0.6, 0.0, 1.0) if flat[9] <= 0.0 else 0.0
	_stroke += delta * (2.0 + 7.0 * effort) * (0.0 if flat[9] > 0.0 else 1.0)
	_bite = maxf(0.0, _bite - delta * 3.0)

	var pframe := Engine.get_physics_frames()
	var tick_new := solo or pframe != _last_phys_frame
	if tick_new:
		_last_phys_frame = pframe
		for i in NODES:
			_shift[i] = Vector2(flat[HEADER + i * 2], flat[HEADER + i * 2 + 1])
		wounds = flat.slice(WOUND_BASE, WOUND_BASE + NODES)
		_open_holes()
		_wear_down(health, organs)
		if not solo:
			var sb := _shift.to_byte_array()
			var hb := holes.to_byte_array()
			sb.append_array(hb)
			_ring_img.set_data(NODES, 2, false, Image.FORMAT_RGF, sb)
			_ring_tex.update(_ring_img)
		_material.set_shader_parameter("torso_ball", _torso_ball(clampf(flat[14], 0.6, 1.6)))
		_material.set_shader_parameter("crack", flat.slice(CRACK_BASE, CRACK_BASE + NODES))
		_sync_meals(flat)
	else:
		_set_cached(&"decay", maxf(smoothstep(FINISHABLE, SPENT, health), LIMP_PALLOR * _limpness()))
	_sync_scalar_params(flat, health)
	_lurk(delta)
	_kindle(flat, delta)
	if tick_new or _growing or _had_heat or not sprouts.is_empty() or _bite > 0.0 or _embers[Kindling.STRIKE] > 0.0 or _embers[Kindling.ARM] > 0.0 or _embers[Kindling.STORM] > 0.0:
		_sync_organs(flat, organs, delta)
	if tick_new or _growing or _embers[Kindling.RUSH] > 0.0:
		_sync_lashes(flat, organs)
	if not solo:
		if tick_new:
			_sync_cilia(organs, effort, flat[17])
		else:
			_cilia.set_shader_parameter("stroke", _stroke)
			_cilia.set_shader_parameter("lurking", lurking)
		_sync_aura(flat, health, delta)
		_sync_brace()
		_sync_wake(delta)
		_sync_prow(organs)


func _set_cached(param: StringName, val: Variant) -> void:
	if _param_cache.get(param) != val:
		_param_cache[param] = val
		_material.set_shader_parameter(param, val)


func _sync_scalar_params(flat: PackedFloat32Array, health: float) -> void:
	_set_cached(&"pierced", is_pierced())
	_set_cached(&"stretch", stretch)
	_set_cached(&"gape", sin(_bite * PI))
	_set_cached(&"core_shift", Vector2(flat[15], flat[16]))
	_set_cached(&"bulk", clampf(flat[14], 0.6, 1.6))
	_set_cached(&"health", health * (1.0 - LIMP_PULSE * _limpness()))
	_set_cached(&"hurt", flat[13])
	_set_cached(&"stun", minf(flat[9], JOLT_BLEACH))
	_set_cached(&"parry", smoothstep(0.0, PARRY_SECONDS, flat[26]))
	_set_cached(&"live", flat[32])


func _flex(delta: float) -> Basis:
	_quiver = fposmod(_quiver + delta * QUIVER_RATE, TAU)
	var tremor := smoothstep(QUIVER_ONSET, 1.0, _charge)
	var squeeze := _charge - (0.5 + 0.5 * sin(_quiver)) * QUIVER_SQUEEZE * tremor
	return Basis(Vector3.UP, cos(_quiver) * QUIVER_YAW * tremor) * Basis.from_scale(Vector3.ONE + COIL_SQUEEZE * squeeze + LIMP_SPRAWL * _limpness())


func _limpness() -> float:
	return smoothstep(STATE_SHOWN, LIMP_HOLD, _recovery_ratio)


func _sync_wake(delta: float) -> void:
	if _dash_ratio > 0.0 or _lunge_ratio > 0.0:
		if _streak == 0.0:
			_trail.fill(global_position)
			_trail_clock = 0.0
			_trail_seconds = 0.0
		_streak = 1.0
		_streak_blade = 0.0 if _dash_ratio > 0.0 else 1.0
		_streak_force = 1.0 if _dash_ratio > 0.0 else _lunge_ratio
	else:
		_streak = maxf(0.0, _streak - delta / WAKE_FADE)
	_wake.visible = _streak > 0.0 and lysis == 0.0
	if not _wake.visible:
		return
	_lay_trail(delta)
	var material: ShaderMaterial = _wake.material_override
	material.set_shader_parameter(&"trail", _trail)
	material.set_shader_parameter(&"phase", _trail_clock / WAKE_STEP)
	material.set_shader_parameter(&"reached", _trail_seconds / WAKE_STEP)
	material.set_shader_parameter(&"torso", Vector4(cos(heading), sin(heading), HALF_LENGTH * stretch * size, HALF_WIDTH / stretch * size))
	material.set_shader_parameter(&"girth", size * lerpf(0.7, 1.0, _streak_force))
	material.set_shader_parameter(&"presence", _streak * (1.0 - lurking))
	material.set_shader_parameter(&"blade", _streak_blade)


func _lay_trail(delta: float) -> void:
	if _trail[0].distance_to(global_position) > WAKE_LEAP:
		_trail.fill(global_position)
	var came_from := _trail[0]
	var overdue := _trail_clock + delta
	while overdue >= WAKE_STEP:
		overdue -= WAKE_STEP
		for i in range(WAKE_KNOTS - 1, 1, -1):
			_trail[i] = _trail[i - 1]
		_trail[1] = global_position.lerp(came_from, minf(1.0, overdue / delta))
	_trail_clock = overdue
	_trail_seconds = minf(WAKE_SECONDS, _trail_seconds + delta)
	_trail[0] = global_position


func _sync_prow(organs: PackedFloat32Array) -> void:
	var tension := _charge if _charge > STATE_SHOWN else 0.0
	var thrust := _streak * _streak_blade * _streak_force * (1.0 - _limpness())
	var guard := _parry_ratio if _parry_ratio > STATE_SHOWN else 0.0
	_prow.visible = tension + thrust + guard > 0.0 and lysis == 0.0
	if not _prow.visible:
		return
	var tip := HALF_LENGTH * stretch
	for base in range(0, organs.size(), ORGAN_STRIDE):
		if int(organs[base]) in BLADES and organs[base + 6] < 0.5 and absf(organs[base + 2]) < PROW_ARC:
			tip = maxf(tip, HALF_LENGTH * stretch + _jut(int(organs[base]), organs[base + 1], organs[base + 5]))
	var material: ShaderMaterial = _prow.material_override
	material.set_shader_parameter(&"tip", tip)
	material.set_shader_parameter(&"flesh", Vector2(HALF_LENGTH * stretch, HALF_WIDTH / stretch))
	material.set_shader_parameter(&"tension", tension * (1.0 - lurking))
	material.set_shader_parameter(&"thrust", thrust * (1.0 - lurking))
	material.set_shader_parameter(&"guard", guard * (1.0 - lurking))


func _sync_brace() -> void:
	_brace.visible = _parry_ratio > STATE_SHOWN and lysis == 0.0
	if _brace.visible:
		_brace.scale = Vector3(stretch, 1.0, 1.0 / stretch)
		_brace.material_override.set_shader_parameter(&"tension", _parry_ratio * (1.0 - lurking))


func _lurk(delta: float) -> void:
	lurking = snappedf(lerpf(lurking, float(hidden), 1.0 - exp(-delta * LURK_RATE)), 0.001)
	if lurking == _last_lurking:
		return
	_last_lurking = lurking
	_material.set_shader_parameter("lurking", lurking)
	for skin in _lashes:
		skin.material_override.set_shader_parameter("lurking", lurking)
	for skin in _tongues:
		skin.material_override.set_shader_parameter("lurking", lurking)
	for skin in _bucklers:
		skin.material_override.set_shader_parameter("lurking", lurking)


func _kindle(flat: PackedFloat32Array, delta: float) -> void:
	var living := 1.0 - lurking if lysis == 0.0 else 0.0
	kindled[Kindling.STRIKE] = maxf(kindled[Kindling.STRIKE], smoothstep(0.0, STRIKE_FADE, flat[28]))
	_thrust = 1.0 if flat[34] > _dash_reload + DASH_JUMP else maxf(0.0, _thrust - delta / THRUST_SECONDS)
	_dash_reload = flat[34]
	kindled[Kindling.RUSH] = maxf(kindled[Kindling.RUSH], _thrust)
	for i in _embers.size():
		_embers[i] = snappedf(lerpf(_embers[i], kindled[i] * living, 1.0 - exp(-delta * KINDLE_RATE)), 0.001)
	kindled.fill(0.0)
	_set_cached(&"strike", _embers[Kindling.STRIKE])
	_set_cached(&"wind", _embers[Kindling.ARM])
	_whip = fposmod(_whip + delta * WHIP_RATE, TAU)


func _sync_aura(flat: PackedFloat32Array, health: float, delta: float) -> void:
	_bloom = maxf(0.0, _bloom - delta * BLOOM_FADE)
	var living := 1.0 if lysis == 0.0 else 0.0
	var dying := smoothstep(FINISHABLE + FINISH_BLUR, FINISHABLE - FINISH_BLUR, health) * living
	var max_wound := 0.0
	for w in wounds:
		if w > max_wound:
			max_wound = w
	var bared := smoothstep(CORE_BARED.x, CORE_BARED.y, max_wound) * living
	_set_cached(&"dying", maxf(dying, bared * CORE_THROB))
	_set_cached(&"ember", _coat["ember"].lerp(CORE_BLAZE, bared))
	var unveiled := 1.0 - lurking
	_aura_glows[&"strike"] = _embers[Kindling.STRIKE]
	_aura_glows[&"wind"] = _embers[Kindling.ARM]
	_aura_glows[&"storm"] = _embers[Kindling.STORM]
	_aura_glows[&"shock"] = smoothstep(0.0, JOLT_FADE, flat[9]) * living
	_aura_glows[&"dying"] = dying * unveiled
	_aura_glows[&"bloom"] = _bloom * unveiled
	_aura_glows[&"crown"] = move_toward(_aura_glows[&"crown"], unveiled if is_king and lysis < 0.05 else 0.0, delta * CROWN_RATE)
	_aura.shine(_aura_glows, stretch)
	var first := int(flat[19]) + int(flat[21])
	var arm_n := mini(int(flat[33]), ARMS)
	var reaches := PackedVector4Array()
	reaches.resize(arm_n)
	for k in arm_n:
		var root := TAIL_BASE + (first + k) * TAIL_STRIDE + 1
		var tip := root + (TAIL_POINTS - 1) * 2
		reaches[k] = Vector4(flat[root], flat[root + 1], flat[tip], flat[tip + 1])
	_aura.follow_arms(reaches, heading, delta)


func _heat_of(kind: Organ, carried: bool, flat: PackedFloat32Array) -> Vector3:
	var heat := BLADE_HEAT * _embers[Kindling.STRIKE] if kind in BLADES else Vector3.ZERO
	if carried:
		heat += ARM_HEAT * _embers[Kindling.ARM]
	match kind:
		Organ.SHOCK, Organ.TOXIN:
			heat += STORM_HEAT * _embers[Kindling.STORM]
		Organ.VACUOLE:
			heat += INHALE_HEAT * pow(_activity(kind, flat), 2.0)
	return heat


func is_pierced() -> bool:
	return holes.count(Vector2.ZERO) < NODES


func _open_holes() -> void:
	var scale_xz := Vector2(stretch, 1.0 / stretch)
	for i in NODES:
		if wounds[i] <= 0.0:
			holes[i] = Vector2.ZERO
			continue
		var base := _rest_outlines[i]
		var whole := base * scale_xz
		var sunk := clampf(1.0 - (base + _shift[i]).dot(whole) / whole.length_squared(), 0.0, HOLE_DEPTH * wounds[i])
		var open := smoothstep(0.30, 0.90, sunk / HOLE_DEPTH)
		_shift[i] += whole * sunk * open
		holes[i] = Vector2(open, _offset_from_wound(i) * whole.length())


func apply_wounds(buffer: PackedFloat32Array) -> void:
	var count := mini(buffer.size() / 2, GASHES)
	if count == 0 and _last_bites == 0:
		return
	gashes.resize(GASHES)
	gashes.fill(Vector4.ZERO)
	_bites.clear()
	for i in count:
		var mount := buffer[i * 2]
		var mouth := rest_outline(mount)
		var depth := pow(minf(buffer[i * 2 + 1] / GRAVE, 1.0), GRAVITY)
		gashes[i] = Vector4(mouth.x, mouth.y, mount, depth)
		var deepest := HOLE_DEPTH * mouth.length()
		var carved_in := deepest * _wound_at(mount)
		var reach := clampf(BITE_REACH * sqrt(depth), carved_in * BITE_GAPE, maxf(carved_in * BITE_FLARE, BITE_NICK))
		var sunk := mouth.normalized() * maxf(0.0, carved_in - reach)
		var fit := minf(1.0, _room_beside_stalks(mouth, mouth - sunk) / (reach * BITE_RAGGED))
		var heart := mouth - sunk * fit
		var b := Vector3(heart.x, heart.y, reach * fit)
		_bites.append(b)
		_bite_buf[i] = b
	for i in range(count, GASHES):
		_bite_buf[i] = Vector3.ZERO
	_last_bites = count
	_material.set_shader_parameter("bites", count)
	_material.set_shader_parameter("bite", _bite_buf)


func apply_grafts(buffer: PackedFloat32Array, local_peer_id: int) -> void:
	if buffer.is_empty():
		if _held_chunk.visible:
			_held_chunk.visible = false
		if _last_patch_key != 0:
			_last_patch_key = 0
			_material.set_shader_parameter("patches", 0)
		return
	_held_chunk.visible = buffer.size() >= GRAFT_HEADER and buffer[2] > 0.5
	if _held_chunk.visible:
		_hold_chunk(buffer[0], coat_for_peer(int(buffer[1]), local_peer_id))
	_sync_patches(buffer.slice(GRAFT_HEADER), local_peer_id)


func _hold_chunk(mount: float, donor_coat: Dictionary) -> void:
	var tip := rest_outline(mount) + rest_normal(mount) * CHUNK_GAP
	_held_chunk.position = Vector3(tip.x * stretch, CHUNK_HEIGHT, tip.y / stretch)
	_held_chunk.material_override.set_shader_parameter("plasma", donor_coat["plasma"])
	_held_chunk.material_override.set_shader_parameter("membrane", donor_coat["membrane"])


func _sync_patches(grafts: PackedFloat32Array, local_peer_id: int) -> void:
	var key := hash(grafts)
	if key == _last_patch_key:
		return
	_last_patch_key = key
	var count := mini(grafts.size() / PATCH_STRIDE, MAX_PATCHES)
	for i in count:
		var base := i * PATCH_STRIDE
		var anchor := rest_outline(grafts[base])
		var donor_coat := coat_for_peer(int(grafts[base + 2]), local_peer_id)
		_patch_pos[i] = Vector3(anchor.x, anchor.y, grafts[base + 1])
		_patch_plasma[i] = _linear_rgb(donor_coat["plasma"])
		_patch_membrane[i] = _linear_rgb(donor_coat["membrane"])
	_material.set_shader_parameter("patches", count)
	_material.set_shader_parameter("patch_pos", _patch_pos)
	_material.set_shader_parameter("patch_plasma", _patch_plasma)
	_material.set_shader_parameter("patch_membrane", _patch_membrane)


static func _linear_rgb(color: Color) -> Vector3:
	var linear := color.srgb_to_linear()
	return Vector3(linear.r, linear.g, linear.b)


func _room_beside_stalks(mouth: Vector2, heart: Vector2) -> float:
	var room := INF
	for footing in _footings:
		var stalk := Geometry2D.get_closest_point_to_segment(heart, footing, Vector2.ZERO)
		var flank := Geometry2D.get_closest_point_to_segment(footing, mouth, heart)
		room = minf(room, minf(heart.distance_to(stalk), footing.distance_to(flank) - FOOTING))
	return maxf(0.0, room)


func _wound_at(mount: float) -> float:
	var f := fposmod(mount, TAU) / TAU * NODES
	var i := int(f) % NODES
	return lerpf(wounds[i], wounds[(i + 1) % NODES], f - floorf(f))


func _wear_down(health: float, organs: PackedFloat32Array) -> void:
	weeping = smoothstep(WEEP_ONSET, FINISHABLE, health)
	var decay := smoothstep(FINISHABLE, SPENT, health)
	_fray.fill(0.0)
	if decay > 0.0:
		for i in NODES:
			var mount := i * TAU / NODES
			_fray[i] = decay * (0.5 + 0.5 * sin(i * 2.4 + _seed * 9.0)) * _room_beside_organs(mount, organs)
			_shift[i] -= rest_outline(mount) * WITHER * _fray[i]
	_set_cached(&"decay", maxf(decay, LIMP_PALLOR * _limpness()))


func _room_beside_organs(mount: float, organs: PackedFloat32Array) -> float:
	var room := 1.0
	for o in range(0, organs.size(), ORGAN_STRIDE):
		if int(organs[o]) != Organ.ARMOR and organs[o + 6] < 0.5:
			room = minf(room, smoothstep(0.12, 0.45, absf(angle_difference(mount, organs[o + 2]))))
	return room


func _offset_from_wound(node: int) -> float:
	var pull := 0.0
	var total := 0.0
	for k in range(-WOUND_NODES, WOUND_NODES + 1):
		var depth := wounds[posmod(node + k, NODES)]
		pull += depth * k
		total += depth
	return -pull / total * TAU / NODES


func _sync_meals(flat: PackedFloat32Array) -> void:
	var active := 0
	for i in MEALS:
		var base := MEAL_BASE + i * MEAL_STRIDE
		var w := flat[base + 3]
		_meals_buf[i] = Vector4(flat[base], flat[base + 1], flat[base + 2], w)
		_meal_kinds_buf[i] = flat[base + 4]
		if w > 0.0:
			active += 1
	_material.set_shader_parameter("meal", _meals_buf)
	_material.set_shader_parameter("meal_kind", _meal_kinds_buf)
	_material.set_shader_parameter("meals", active)


func _sync_cilia(organs: PackedFloat32Array, effort: float, steer: float) -> void:
	var bite_count := _bites.size()
	for i in NODES:
		var bald := holes[i].x * 2.5 + _fray[i]
		if bite_count > 0:
			var pt := _rest_outlines[i]
			for b in _bites:
				bald += smoothstep(1.45, 1.10, pt.distance_to(Vector2(b.x, b.y)) / b.z)
		_cover_buf[i] = minf(1.0, bald)
	for i in range(0, organs.size(), ORGAN_STRIDE):
		if int(organs[i]) == Organ.ARMOR and organs[i + 6] < 0.5:
			var mount := organs[i + 2]
			for n in NODES:
				if absf(angle_difference(n * TAU / NODES, mount)) < ARMOR_ARC:
					_cover_buf[n] = 1.0
	_cilia.set_shader_parameter("shift", _shift)
	_cilia.set_shader_parameter("cover", _cover_buf)
	_cilia.set_shader_parameter("stroke", _stroke)
	_cilia.set_shader_parameter("effort", effort)
	_cilia.set_shader_parameter("steer", steer)
	_cilia.set_shader_parameter("lurking", lurking)


func _sync_organs(flat: PackedFloat32Array, organs: PackedFloat32Array, delta: float) -> void:
	var raw_count := organs.size() / ORGAN_STRIDE
	var bounds := Vector3(0.1, 0.72, 0.1) if solo and int(organs[0]) != Organ.ARMOR else Vector3(1.42, 0.72, 0.98)
	var limber := Vector3(maxf(1.0, stretch), 1.0, maxf(1.0, 1.0 / stretch))
	_footings.clear()
	_match_growth(organs, raw_count)
	_sync_coils(flat, organs, raw_count)
	sight = 0.0
	var bucklers := 0
	var idx := 0
	var any_heat := false
	_growing = false
	for i in raw_count:
		var base := i * ORGAN_STRIDE
		var kind := int(organs[base])
		var level := organs[base + 1]
		var mount := organs[base + 2]
		var potency := organs[base + 5]
		var carried := organs[base + 6] > 0.5
		sight += potency * (0.6 + 0.4 * level) if kind == Organ.OCELLUS else 0.0
		_grown[i] = minf(1.0, _grown[i] + delta / GROWTH_SECONDS)
		var g := _grown[i]
		if g < 1.0:
			_growing = true
		var eased := 1.0 - pow(1.0 - g, 3.0) + 0.14 * sin(g * PI) * g
		if carried and kind == Organ.ARMOR:
			_sync_buckler(bucklers, flat, organs.slice(base, base + ORGAN_STRIDE), eased)
			bucklers += 1
			continue
		var root := rest_outline(mount)
		var normal := normal_at(mount)
		var seat := outline(mount)
		if carried:
			var tip := Vector2(organs[base + 7], organs[base + 8])
			seat = tip
			root = tip - _shift_beside(tip)
			normal = Vector2.from_angle(organs[base + 9])
		else:
			_footings.append(root)
		var h := _heat_of(kind, carried, flat)
		if h.x + h.y + h.z >= 0.001:
			any_heat = true
		_org_what[idx] = Vector4(kind, level, mount, eased)
		_org_frame[idx] = Vector4(root.x, root.y, normal.x, normal.y)
		_org_state[idx] = Vector4(organs[base + 3], _activity(kind, flat), potency, 0.0)
		_org_heat[idx] = h
		_org_balls[idx] = _organ_ball(kind, mount, seat, normal, _bulk_of(level, potency))
		idx += 1
		if kind != Organ.FLAGELLUM:
			var reach := _jut(kind, level, potency) + 0.12
			var tip := (root + normal * reach).abs()
			bounds = bounds.max(Vector3(tip.x + 0.1, 0.72 + level * 0.02, tip.y + 0.1))
	for i in _bucklers.size():
		_bucklers[i].visible = i < bucklers
	bounds = _sync_arms(flat, organs, raw_count, bounds)
	for sprout in sprouts:
		if idx == MAX_ORGANS:
			break
		var root := rest_outline(sprout.y)
		var normal := normal_at(sprout.y)
		var tip := (root + normal * 1.05).abs()
		bounds = bounds.max(Vector3(tip.x + 0.1, 0.74, tip.y + 0.1))
		_org_what[idx] = Vector4(sprout.x, 1.0, sprout.y, 0.72 + 0.10 * sin(Time.get_ticks_msec() * 0.006))
		_org_frame[idx] = Vector4(root.x, root.y, normal.x, normal.y)
		_org_state[idx] = Vector4(1.0, 0.0, 1.0, 0.0)
		_org_heat[idx] = Vector3.ZERO
		_org_balls[idx] = _organ_ball(int(sprout.x), sprout.y, outline(sprout.y), normal, 1.0)
		idx += 1
	for i in range(idx, MAX_ORGANS):
		_org_what[i] = Vector4.ZERO
		_org_frame[i] = Vector4.ZERO
		_org_state[i] = Vector4.ZERO
		_org_heat[i] = Vector3.ZERO
		_org_balls[i] = Vector4.ZERO
	_material.set_shader_parameter("organ_count", idx)
	_material.set_shader_parameter("organ_what", _org_what)
	_material.set_shader_parameter("organ_frame", _org_frame)
	_material.set_shader_parameter("organ_state", _org_state)
	_material.set_shader_parameter("organ_ball", _org_balls)
	_material.set_shader_parameter("organ_heat", _org_heat)
	_had_heat = any_heat
	_material.set_shader_parameter("has_heat", any_heat)
	_material.set_shader_parameter("half_box", bounds * limber)


func _sync_buckler(index: int, flat: PackedFloat32Array, plate: PackedFloat32Array, grown: float) -> void:
	if index == _bucklers.size():
		_bucklers.append(_make_buckler())
	var facing := Basis(Vector3.UP, BUCKLER_MOUNT - plate[9]).scaled(Vector3.ONE * BUCKLER_SCALE)
	var grip := rest_outline(BUCKLER_MOUNT)
	_bucklers[index].transform = Transform3D(facing, Vector3(plate[7], 0.0, plate[8]) - facing * Vector3(grip.x, 0.0, grip.y))
	var material: ShaderMaterial = _bucklers[index].material_override
	material.set_shader_parameter("organ_what", PackedVector4Array([Vector4(Organ.ARMOR, plate[1], BUCKLER_MOUNT, grown)]))
	material.set_shader_parameter("organ_state", PackedVector4Array([Vector4(plate[3], 0.0, plate[5], 0.0)]))
	var heat := _heat_of(Organ.ARMOR, true, flat)
	material.set_shader_parameter("organ_heat", PackedVector3Array([heat]))
	material.set_shader_parameter("has_heat", heat.x + heat.y + heat.z >= 0.001)
	material.set_shader_parameter("hurt", flat[13])
	material.set_shader_parameter("stun", flat[9])
	material.set_shader_parameter("live", flat[32])


func _make_buckler() -> MeshInstance3D:
	var material := ShaderMaterial.new()
	material.shader = CREATURE_SHADER
	_dress(material, _seed)
	var normal := rest_normal(BUCKLER_MOUNT)
	var brink := minf(rest_outline(BUCKLER_MOUNT - ARMOR_ARC).dot(normal), rest_outline(BUCKLER_MOUNT + ARMOR_ARC).dot(normal)) - PLATE_MARGIN
	material.set_shader_parameter("solo", true)
	material.set_shader_parameter("half_box", BUCKLER_BOX)
	material.set_shader_parameter("organ_count", 1)
	material.set_shader_parameter("organ_frame", PackedVector4Array([Vector4(0.0, HALF_WIDTH, normal.x, normal.y)]))
	material.set_shader_parameter("organ_ball", PackedVector4Array([Vector4(0.0, 0.0, BUCKLER_BOX.length(), brink)]))
	return _make_hull(material)


static func _bulk_of(level: float, potency: float) -> float:
	return 1.0 + (level - 1.0) * 0.09 + (potency - 1.0) * 0.45


static func _jut(kind: int, level: float, potency: float) -> float:
	return (0.95 if kind == Organ.SPIKE else 0.78) * _bulk_of(level, potency)


func _organ_ball(kind: int, mount: float, seat: Vector2, normal: Vector2, bulk: float) -> Vector4:
	var center := seat + normal * BALLS[kind].x * bulk
	var floor_of_plate := minf(outline(mount - ARMOR_ARC).dot(normal), outline(mount + ARMOR_ARC).dot(normal)) - PLATE_MARGIN if kind == Organ.ARMOR else 0.0
	return Vector4(center.x, center.y, BALLS[kind].y * bulk + BALL_MARGIN, floor_of_plate)


func _torso_ball(bulk: float) -> Vector3:
	var reach := Vector2.ZERO
	for i in NODES:
		reach = reach.max((_rest_outlines[i] + _shift[i]).abs())
	var swell := 1.0
	for i in NODES:
		swell = maxf(swell, ((_rest_outlines[i] + _shift[i]) / reach).length())
	return Vector3(reach.x * swell, 0.0, reach.y * swell) + TORSO_MARGIN * Vector3(1.0, bulk, 1.0)


func _sync_arms(flat: PackedFloat32Array, organs: PackedFloat32Array, count: int, bounds: Vector3) -> Vector3:
	var arms := mini(int(flat[33]), ARMS)
	if arms > 0:
		var slot_idx := 0
		var tail_offset := int(flat[19]) + int(flat[21])
		for k in arms:
			while slot_idx < count and int(organs[slot_idx * ORGAN_STRIDE]) != Organ.LIMB:
				slot_idx += 1
			var grow := smoothstep(0.0, 1.0, _grown[slot_idx])
			slot_idx += 1
			var base := TAIL_BASE + (tail_offset + k) * TAIL_STRIDE + 1
			var root := Vector2(flat[base], flat[base + 1])
			var last_i := (TAIL_POINTS - 1) * 2
			var middle := root.lerp(Vector2(flat[base + last_i], flat[base + last_i + 1]), 0.5)
			var reach := 0.0
			for j in ARM_JOINTS.size():
				var ai := ARM_JOINTS[j] * 2
				var joint := root.lerp(Vector2(flat[base + ai], flat[base + ai + 1]), grow)
				_arm_joints[k * 5 + j] = joint
				reach = maxf(reach, joint.distance_to(middle))
				bounds = bounds.max(Vector3(absf(joint.x) + ARM_GIRTH, bounds.y, absf(joint.y) + ARM_GIRTH))
			_arm_balls[k] = Vector3(middle.x, middle.y, reach + ARM_GIRTH + ARM_MARGIN)
	_material.set_shader_parameter("arm_ball", _arm_balls)
	_material.set_shader_parameter("arms", arms)
	_material.set_shader_parameter("arm_joint", _arm_joints)
	return bounds


func _shift_beside(at: Vector2) -> Vector2:
	var slim := Vector2(at.x / stretch, at.y * stretch)
	var x := clampf(slim.x / HALF_LENGTH, -1.0, 1.0)
	var mount := atan2(slim.y / (HALF_WIDTH * (1.0 - NOSE_TAPER * x)), slim.x / HALF_LENGTH)
	return outline(mount) - rest_outline(mount)


func _sync_coils(flat: PackedFloat32Array, organs: PackedFloat32Array, count: int) -> void:
	var n := 0
	var coil_len := sqrt(clampf(flat[25], 0.0, 1.0))
	for i in count:
		var base := i * ORGAN_STRIDE
		if int(organs[base]) == Organ.SUCKER and organs[base + 6] < 0.5 and n < COILS:
			var mount := organs[base + 2]
			var root := rest_outline(mount)
			_coil_buf[n] = Vector4(root.x, root.y, normal_at(mount).angle(), coil_len)
			n += 1
	_material.set_shader_parameter("coils", n)
	if n > 0:
		_material.set_shader_parameter("coil", _coil_buf)


func _match_growth(organs: PackedFloat32Array, count: int) -> void:
	var kinds: Array[int] = []
	for i in count:
		kinds.append(int(organs[i * ORGAN_STRIDE]) * 16 + int(organs[i * ORGAN_STRIDE + 1]))
	if kinds == _kinds:
		return
	var grown: Array[float] = []
	var old := 0
	for i in count:
		while old < _kinds.size() and count < _kinds.size() and _kinds[old] / 16 != kinds[i] / 16:
			old += 1
		if old >= _kinds.size():
			grown.append(0.0)
		elif _kinds[old] == kinds[i]:
			grown.append(_grown[old])
		else:
			grown.append(0.45)
		old += 1
	_grown = grown
	_kinds = kinds


func _activity(kind: int, flat: PackedFloat32Array) -> float:
	match kind:
		Organ.JET:
			return flat[10]
		Organ.SHOCK:
			return clampf(flat[11] / SHOCK_RECHARGE, 0.0, 1.0)
		Organ.TOXIN:
			return clampf(flat[12] * 9.0, 0.0, 1.0)
		Organ.MANDIBLE:
			return sin(_bite * PI)
		Organ.SUCKER:
			return 1.0 - flat[25]
		Organ.NEEDLER:
			return clampf(flat[37] / DART_RECHARGE, 0.0, 1.0)
		Organ.REFLEXOR:
			return smoothstep(0.0, PARRY_SECONDS, flat[26])
		Organ.VACUOLE:
			return clampf(flat[27] / INHALE_SECONDS, 0.0, 1.0)
	return 0.0


func _sync_lashes(flat: PackedFloat32Array, organs: PackedFloat32Array) -> void:
	var count := int(flat[19])
	var growth: Array[float] = []
	for i in _grown.size():
		if int(organs[i * ORGAN_STRIDE]) == Organ.FLAGELLUM:
			growth.append(_grown[i])
	_sync_strands(_lashes, _lash_spines, flat, TAIL_BASE, growth, 0.0)
	growth.resize(int(flat[21]))
	growth.fill(1.0)
	_sync_strands(_tongues, _tongue_spines, flat, TAIL_BASE + count * TAIL_STRIDE, growth, 1.0)


func _sync_strands(strands: Array[MeshInstance3D], spines: Array[PackedVector2Array], flat: PackedFloat32Array, first: int, growth: Array[float], role: float) -> void:
	while strands.size() < growth.size():
		strands.append(_make_lash())
		var spine := PackedVector2Array()
		spine.resize(TAIL_POINTS)
		spines.append(spine)
	for k in strands.size():
		strands[k].visible = k < growth.size()
		if k >= growth.size():
			continue
		var base := first + k * TAIL_STRIDE
		var pts := spines[k]
		for i in TAIL_POINTS:
			pts[i] = Vector2(flat[base + 1 + i * 2], flat[base + 2 + i * 2])
		if role == 0.0 and _embers[Kindling.RUSH] > 0.0:
			_whip_up(pts, k)
		var material: ShaderMaterial = strands[k].material_override
		material.set_shader_parameter("spine", pts)
		material.set_shader_parameter("girth", 1.0 + (flat[base] - 1.0) * 0.13)
		material.set_shader_parameter("grown", smoothstep(0.0, 1.0, growth[k]))
		material.set_shader_parameter("role", role)


func _whip_up(points: PackedVector2Array, strand: int) -> void:
	var across := (points[-1] - points[0]).normalized().orthogonal() * WHIP_SWAY * _embers[Kindling.RUSH]
	for i in points.size():
		points[i] += across * sin(_whip - i * WHIP_LAG + strand * PI) * sqrt(i / float(TAIL_POINTS - 1))


func _make_lash() -> MeshInstance3D:
	if _lash_mesh == null:
		_lash_mesh = _build_lash_mesh()
	var material := ShaderMaterial.new()
	material.shader = LASH_SHADER
	_dress(material, float(_lashes.size()))
	var lash := MeshInstance3D.new()
	lash.mesh = _lash_mesh
	lash.material_override = material
	lash.custom_aabb = AABB(Vector3(-6, -1, -6), Vector3(12, 2, 12))
	add_child(lash)
	return lash


static func still_life(kind: int, mount: float) -> PackedFloat32Array:
	var flat := PackedFloat32Array()
	flat.resize(TAIL_BASE)
	flat[4] = 1.0
	flat[14] = 1.0
	flat[20] = 1.0
	flat[25] = 1.0
	if kind == Organ.FLAGELLUM:
		flat[19] = 1.0
		flat.append(1.0)
		_lay_strand(flat, mount, 0.24)
	elif kind == Organ.LIMB:
		flat[33] = 1.0
		flat.append(1.0)
		_lay_strand(flat, mount, 0.15)
	return flat


static func still_organ(kind: int, mount: float, level: float = 1.0, hp: float = 1.0, potency: float = 1.0) -> PackedFloat32Array:
	return PackedFloat32Array([kind, level, mount, hp, 0.0, potency, 0.0, 0.0, 0.0, 0.0])


static func _lay_strand(flat: PackedFloat32Array, mount: float, step: float) -> void:
	var root := rest_outline(mount)
	var out := rest_normal(mount)
	for i in TAIL_POINTS:
		var p := root + out * i * step + out.orthogonal() * sin(i * 0.75) * 0.05 * i
		flat.append_array([p.x, p.y])


func _grow_cilia() -> void:
	if _cilia_mesh == null:
		_cilia_mesh = _build_cilia_mesh()
	_cilia = ShaderMaterial.new()
	_cilia.shader = CILIA_SHADER
	_cilia.render_priority = 1
	_cilia.set_shader_parameter("membrane", _coat["membrane"])
	var fringe := MeshInstance3D.new()
	fringe.mesh = _cilia_mesh
	fringe.material_override = _cilia
	fringe.custom_aabb = _hull.custom_aabb
	add_child(fringe)


func _grow_overlays() -> void:
	if _brace_mesh == null:
		_brace_mesh = _build_brace_mesh()
		_wake_mesh = _build_wake_mesh()
		_prow_mesh = PlaneMesh.new()
		_prow_mesh.size = PROW_SPAN
		_prow_mesh.center_offset = Vector3(PROW_SPAN.x * 0.5 - HALF_LENGTH, -0.08, 0.0)
		_chunk_mesh = BoxMesh.new()
		_chunk_mesh.size = Vector3.ONE * CHUNK_SPAN
	_brace = _overlay(_brace_mesh, BRACE_CODE, -1)
	_prow = _overlay(_prow_mesh, PROW_CODE, -2)
	_prow.material_override.set_shader_parameter(&"guard_arc", BRACE_ARC)
	_prow.material_override.set_shader_parameter(&"guard_gap", BRACE_GAP)
	_wake = _overlay(_wake_mesh, WAKE_CODE, -2)
	_wake.top_level = true
	_wake.extra_cull_margin = 16384.0
	_trail.resize(WAKE_KNOTS)
	_held_chunk = _overlay(_chunk_mesh, CHUNK_CODE, 1)
	_held_chunk.material_override.set_shader_parameter("seed", _seed)


func _overlay(mesh: Mesh, code: String, priority: int) -> MeshInstance3D:
	if not _overlay_shaders.has(code):
		_overlay_shaders[code] = Shader.new()
		_overlay_shaders[code].code = code
	var material := ShaderMaterial.new()
	material.shader = _overlay_shaders[code]
	material.render_priority = priority
	material.set_shader_parameter(&"membrane", _coat["membrane"])
	var overlay := MeshInstance3D.new()
	overlay.mesh = mesh
	overlay.material_override = material
	overlay.visible = false
	add_child(overlay)
	return overlay


static func _build_wake_mesh() -> ArrayMesh:
	const LINKS := 54
	var ribbon := SurfaceTool.new()
	ribbon.begin(Mesh.PRIMITIVE_TRIANGLE_STRIP)
	for i in LINKS + 1:
		for side in 2:
			ribbon.set_uv(Vector2(float(i) / LINKS, side))
			ribbon.add_vertex(Vector3(i, 0.0, side))
	return ribbon.commit()


static func _build_brace_mesh() -> ArrayMesh:
	const RIBS := 48
	const ROWS := 12
	var sheet := SurfaceTool.new()
	sheet.begin(Mesh.PRIMITIVE_TRIANGLES)
	for r in RIBS + 1:
		var across := r * 2.0 / RIBS - 1.0
		var toward := Vector2.from_angle(across * BRACE_ARC)
		var flesh := rest_outline((toward / Vector2(HALF_LENGTH, HALF_WIDTH)).angle()).length()
		var fullness := sqrt(1.0 - across * across)
		var reach := flesh + lerpf(BRACE_GAP.x, BRACE_GAP.y, fullness)
		for c in ROWS + 1:
			var curl := (c * 2.0 / ROWS - 1.0) * BRACE_CURL * fullness
			var ring := toward * (reach - flesh * BRACE_BEND * (1.0 - cos(curl)))
			sheet.set_uv(Vector2(float(r) / RIBS, float(c) / ROWS))
			sheet.add_vertex(Vector3(ring.x, BRACE_HEIGHT * sin(curl), ring.y))
	for r in RIBS:
		for c in ROWS:
			var a := r * (ROWS + 1) + c
			var b := a + ROWS + 1
			for corner: int in [a, b, a + 1, a + 1, b, b + 1]:
				sheet.add_index(corner)
	sheet.generate_normals()
	return sheet.commit()


static func _build_cilia_mesh() -> ArrayMesh:
	const HAIRS := 150
	const ROWS := 2
	const JOINTS := 3
	var vertices := PackedVector3Array()
	var uvs := PackedVector2Array()
	var sides := PackedVector2Array()
	var indices := PackedInt32Array()
	for row in ROWS:
		for h in HAIRS:
			var first := vertices.size()
			for j in JOINTS + 1:
				for side in [-1.0, 1.0]:
					vertices.append(Vector3.ZERO)
					uvs.append(Vector2((h + row / float(ROWS)) / HAIRS, float(j) / JOINTS))
					sides.append(Vector2(side, row))
			for j in JOINTS:
				var a := first + j * 2
				indices.append_array([a, a + 1, a + 2, a + 2, a + 1, a + 3])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_TEX_UV] = uvs
	arrays[Mesh.ARRAY_TEX_UV2] = sides
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


static func _build_lash_mesh() -> ArrayMesh:
	const RINGS := 64
	const SIDES := 8
	var vertices := PackedVector3Array()
	var uvs := PackedVector2Array()
	var indices := PackedInt32Array()
	for r in RINGS + 1:
		for s in SIDES + 1:
			vertices.append(Vector3.ZERO)
			uvs.append(Vector2(float(r) / RINGS, float(s) / SIDES))
	for r in RINGS:
		for s in SIDES:
			var a := r * (SIDES + 1) + s
			var b := a + SIDES + 1
			indices.append_array([a, b, a + 1, a + 1, b, b + 1])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_TEX_UV] = uvs
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh
