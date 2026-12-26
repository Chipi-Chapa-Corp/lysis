global uniform vec4 ocean_focus;
global uniform sampler3D ocean_noise : repeat_enable, filter_linear_mipmap;
global uniform vec4 ocean_spark;

const vec3 SUN = vec3(-0.394, 0.788, -0.473);
const vec3 SUN_COLOR = vec3(1.55, 1.72, 1.52);
const vec3 SKY_COLOR = vec3(0.055, 0.20, 0.235);
const vec3 DEEP_COLOR = vec3(0.006, 0.024, 0.034);
const vec3 SPARK_COLOR = vec3(0.55, 0.42, 1.0);

float grain(vec3 p) {
	return textureLod(ocean_noise, p, 0.0).r;
}

float cells(vec3 p) {
	return textureLod(ocean_noise, p, 0.0).g;
}

float hash1(float n) {
	return fract(sin(n * 91.3458) * 47453.5453);
}

float strands(vec3 p, float sharpness) {
	return pow(max(0.0, 1.0 - abs(grain(p) - 0.5) * sharpness), 2.0);
}

float heartbeat(float time) {
	float cycle = fract(time * 1.15);
	return exp(-pow((cycle - 0.12) * 11.0, 2.0)) + 0.65 * exp(-pow((cycle - 0.36) * 9.0, 2.0));
}

float smin(float a, float b, float k) {
	float h = max(k - abs(a - b), 0.0) / k;
	return min(a, b) - h * h * k * 0.25;
}

float smax(float a, float b, float k) {
	return -smin(-a, -b, k);
}

vec2 crossing(vec3 from, vec3 dir) {
	float a = dot(dir, dir);
	float b = dot(from, dir);
	float inside = b * b - a * (dot(from, from) - 1.0);
	return inside < 0.0 ? vec2(1e3, -1e3) : (vec2(-b) + vec2(-1.0, 1.0) * sqrt(inside)) / a;
}

mat2 turn(float a) {
	float s = sin(a);
	float c = cos(a);
	return mat2(vec2(c, s), vec2(-s, c));
}

vec3 water_color(float height) {
	return mix(vec3(0.0016, 0.0125, 0.0195), vec3(0.0065, 0.077, 0.098), smoothstep(-0.15, 1.15, height) * smoothstep(-0.3, 1.3, height));
}

float caustic(vec3 world, float time) {
	vec2 q = world.xz + SUN.xz / SUN.y * world.y;
	float a = grain(vec3(q * 0.045, time * 0.035));
	float b = grain(vec3(q.yx * 0.055 + 0.37, -time * 0.03));
	float ridge = 1.0 - abs(a - b) * 5.5;
	return smoothstep(0.1, 1.0, ridge);
}

vec3 surroundings(vec3 dir) {
	float up = dir.y * 0.5 + 0.5;
	vec3 base = mix(DEEP_COLOR, SKY_COLOR * 0.55, up * up);
	float window = smoothstep(0.55, 0.95, dot(dir, vec3(-0.14940358, 0.89642146, -0.41833001)));
	return base + vec3(0.42, 0.80, 0.80) * window * 0.8;
}

vec3 lit(vec3 world, vec3 n, vec3 v, vec3 albedo, float rough, float f0, float ao, float shadow, vec3 through, float time) {
	vec3 h = normalize(SUN + v);
	float nl = dot(n, SUN);
	float nv = clamp(dot(n, v), 0.02, 1.0);
	float nh = clamp(dot(n, h), 0.0, 1.0);
	float r2 = rough * rough;
	float a2 = r2 * r2;
	float denom = nh * nh * (a2 - 1.0) + 1.0;
	float glint = a2 / (denom * denom * (rough + 0.35) * 4.0);
	float omv = 1.0 - nv;
	float omv2 = omv * omv;
	float fresnel = f0 + (1.0 - f0) * (omv2 * omv2 * omv);
	vec3 sun = SUN_COLOR * (0.62 + 0.85 * caustic(world, time)) * shadow;
	vec3 sky = mix(DEEP_COLOR * 1.4 + vec3(0.012, 0.012, 0.010), SKY_COLOR, n.y * 0.5 + 0.5) * ao;

	vec3 color = albedo * (sun * max(nl, 0.0) + sky * 1.35);
	color += through * (SUN_COLOR * (0.18 + 0.42 * smoothstep(-0.9, 0.6, nl)) * mix(0.5, 1.0, shadow) + sky);
	color += sun * glint * fresnel * max(nl, 0.0) * 1.6;
	color += surroundings(reflect(-v, n)) * fresnel * mix(1.0, 0.25, rough) * (0.25 + 0.75 * ao) * 1.5;

	if (ocean_spark.w > 0.001) {
		vec3 to_spark = ocean_spark.xyz - world;
		float reach = 1.0 / (0.6 + dot(to_spark, to_spark) * 0.16);
		vec3 spark_dir = normalize(to_spark);
		color += (albedo + 0.05 + f0) * SPARK_COLOR * ocean_spark.w * reach * (0.10 + max(dot(n, spark_dir), 0.0)) * 2.2;
	}
	return color;
}

vec3 lurk(vec3 color, float lurking) {
	return mix(color, color * vec3(0.30, 0.44, 0.34) + vec3(0.003, 0.012, 0.006), lurking);
}

float overhead(vec3 world) {
	return 1.0 - smoothstep(3.5, 7.5, world.y - ocean_focus.y);
}

vec3 submerge(vec3 color, vec3 world, float screen_height) {
	float below = max(ocean_focus.y - world.y - 1.5, 0.0);
	float above = max(world.y - ocean_focus.y - 2.0, 0.0);
	float away = max(length(world.xz - ocean_focus.xz) - 10.0, 0.0);
	float haze = 1.0 - exp(-(below * 0.105 + above * 0.10 + away * 0.034));
	vec3 absorbed = color * exp(-vec3(0.16, 0.035, 0.03) * (below + above + away * 0.25));
	return mix(absorbed, water_color(screen_height), haze);
}
