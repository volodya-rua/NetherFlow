#version 300 es
// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's Black Hole background (scenes-space.wgsl), from WGSL into GLSL for WebGL 2 by naga. Made by a tool: change the app's, then make this again.
precision highp float;
precision highp int;
struct G {
vec2 res;
vec2 bres;
vec4 c0_;
vec4 c1_;
vec4 c2_;
vec4 f;
vec4 ink;
float time;
float kick;
float bass;
float mid;
float high;
float dither;
float oct;
float qf;
float light;
float calm;
float grain;
float gy;
float ppp;
float gt;
float drift;
float pic;
float vstep;
float vgo;
float since;
float side;
};
struct VO {
vec4 pos;
vec2 uv;
};
const bool VIG = false;
layout(std140) uniform G_block_0Fragment { G _group_0_binding_0_fs; };
smooth in vec2 _vs2fs_location0;
layout(location = 0) out vec4 _fs2p_location0;
float fmod(float a, float b) {
return (a - (b * floor((a / b))));
}
float h(vec2 p) {
return fract((sin(dot(p, vec2(127.1, 311.7))) * 43758.547));
}
float hl(vec2 i_2) {
uint x = 0u;
uvec2 q_2 = uvec2(ivec2(i_2));
x = ((q_2.x * 1597334677u) ^ (q_2.y * 3812015801u));
uint _e11 = x;
uint _e12 = x;
x = ((_e11 ^ (_e12 >> 16u)) * 2246822519u);
uint _e18 = x;
uint _e19 = x;
x = ((_e18 ^ (_e19 >> 13u)) * 3266489917u);
uint _e25 = x;
uint _e26 = x;
x = (_e25 ^ (_e26 >> 16u));
uint _e30 = x;
return (float((_e30 >> 8u)) * 5.9604645e-8);
}
float n(vec2 p_1) {
vec2 f = vec2(0.0);
vec2 i_6 = floor(p_1);
f = fract(p_1);
vec2 _e4 = f;
vec2 _e5 = f;
vec2 _e7 = f;
f = ((_e4 * _e5) * (vec2(3.0) - (2.0 * _e7)));
float _e14 = hl(i_6);
float _e19 = hl((i_6 + vec2(1.0, 0.0)));
float _e21 = f.x;
float _e27 = hl((i_6 + vec2(0.0, 1.0)));
float _e32 = hl((i_6 + vec2(1.0, 1.0)));
float _e34 = f.x;
float _e37 = f.y;
return mix(mix(_e14, _e19, _e21), mix(_e27, _e32, _e34), _e37);
}
float fbm(vec2 p0_) {
float v = 0.0;
float a_1 = 0.5;
vec2 p_2 = vec2(0.0);
int i_3 = 0;
p_2 = p0_;
mat2x2 m = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
bool loop_init = true;
while(true) {
if (!loop_init) {
int _e36 = i_3;
i_3 = (_e36 + 1);
}
loop_init = false;
int _e15 = i_3;
if ((_e15 < 7)) {
} else {
break;
}
{
int _e18 = i_3;
float _e22 = _group_0_binding_0_fs.oct;
if ((float(_e18) >= _e22)) {
break;
}
float _e24 = v;
float _e25 = a_1;
vec2 _e26 = p_2;
float _e27 = n(_e26);
v = (_e24 + (_e25 * _e27));
vec2 _e30 = p_2;
p_2 = (m * _e30);
float _e32 = a_1;
a_1 = (_e32 * 0.5);
}
}
float _e38 = v;
return _e38;
}
float bhRow(float j, float a_2, float K, float f_1, float seed) {
float r = exp(((j + 0.5) / f_1));
float _e11 = _group_0_binding_0_fs.time;
float _e21 = hl(vec2(j, (seed + 7.0)));
float x_1 = (fract(((a_2 - ((_e11 * 0.62) * pow(r, -1.5))) + _e21)) * K);
float i_7 = floor(x_1);
float w_1 = (x_1 - i_7);
float _e31 = hl(vec2((i_7 + (seed * 64.0)), j));
float _e34 = fmod((i_7 + 1.0), K);
float _e39 = hl(vec2((_e34 + (seed * 64.0)), j));
return mix(_e31, _e39, ((w_1 * w_1) * (3.0 - (2.0 * w_1))));
}
float bhStreak(float lr, float a_3, float f_2, float K_1, float seed_1) {
float y = (lr * f_2);
float j_1 = floor(y);
float w_2 = (y - j_1);
float _e8 = bhRow(j_1, a_3, K_1, f_2, seed_1);
float _e11 = bhRow((j_1 + 1.0), a_3, K_1, f_2, seed_1);
return mix(_e8, _e11, ((w_2 * w_2) * (3.0 - (2.0 * w_2))));
}
vec4 bhDisk(vec2 q, vec3 v_1, float pw) {
bool local = false;
vec3 c = vec3(0.0);
float r_1 = length(q);
if (!((r_1 < 2.475))) {
local = (r_1 > 12.88);
} else {
local = true;
}
bool _e12 = local;
if (_e12) {
return vec4(0.0);
}
vec2 e = (q / vec2(r_1));
float a_4 = (atan(q.y, q.x) / 6.2831855);
float lr_1 = log(r_1);
float along = (dot(e, v_1.xz) / max(abs(v_1.y), 0.03));
float foot = ((pw * sqrt((1.0 + (along * along)))) / r_1);
float _e39 = bhStreak(lr_1, a_4, 7.0, 5.0, 1.0);
float _e43 = bhStreak(lr_1, a_4, 24.0, 9.0, 2.0);
float _e47 = bhStreak(lr_1, a_4, 62.0, 15.0, 3.0);
float s2_ = mix(0.5, _e47, smoothstep(1.0, 0.35, (foot * 62.0)));
float _e58 = bhStreak(lr_1, a_4, 150.0, 22.0, 4.0);
float s3_ = mix(0.5, _e58, smoothstep(1.0, 0.35, (foot * 150.0)));
float s = ((((_e39 * 0.3) + (_e43 * 0.3)) + (s2_ * 0.24)) + (s3_ * 0.2));
float x_2 = ((r_1 - 2.75) / 8.75);
float body = (smoothstep(-0.015, 0.05, x_2) * smoothstep(1.1, 0.4, ((x_2 + ((_e39 - 0.5) * 0.5)) + ((_e43 - 0.5) * 0.25))));
float dens = (body * (0.12 + (1.5 * smoothstep(0.26, 0.85, s))));
float beta = (0.72 / sqrt((2.0 * (r_1 - 1.0))));
float to = dot(vec2(-(e.y), e.x), -(v_1.xz));
float dop = (sqrt((1.0 - (beta * beta))) / (1.0 - (beta * to)));
float heat = ((pow((2.75 / r_1), 0.95) * pow(dop, 1.5)) * (0.34 + (1.15 * s)));
vec4 _e142 = _group_0_binding_0_fs.c2_;
vec4 _e148 = _group_0_binding_0_fs.c1_;
c = mix((_e142.xyz * 0.8), _e148.xyz, smoothstep(0.16, 0.5, heat));
vec3 _e155 = c;
vec4 _e158 = _group_0_binding_0_fs.ink;
c = mix(_e155, _e158.xyz, (smoothstep(0.62, 1.45, heat) * 0.95));
vec3 _e166 = c;
return vec4((((_e166 * dens) * ((0.3 + ((1.05 * heat) * heat)) + (0.7 * heat))) * pow(dop, 1.1)), (1.0 - exp((-(dens) * 2.6))));
}
float bh3_(vec3 p_4) {
vec3 f_3 = vec3(0.0);
vec3 i_8 = floor(p_4);
f_3 = (p_4 - i_8);
vec3 _e4 = f_3;
vec3 _e5 = f_3;
vec3 _e7 = f_3;
f_3 = ((_e4 * _e5) * (vec3(3.0) - (2.0 * _e7)));
vec2 o_1 = (i_8.xy + (i_8.z * vec2(57.0, 113.0)));
vec2 o2_ = (o_1 + vec2(57.0, 113.0));
float _e25 = hl(o_1);
float _e30 = hl((o_1 + vec2(1.0, 0.0)));
float _e32 = f_3.x;
float _e38 = hl((o_1 + vec2(0.0, 1.0)));
float _e43 = hl((o_1 + vec2(1.0, 1.0)));
float _e45 = f_3.x;
float _e48 = f_3.y;
float u_1 = mix(mix(_e25, _e30, _e32), mix(_e38, _e43, _e45), _e48);
float _e50 = hl(o2_);
float _e55 = hl((o2_ + vec2(1.0, 0.0)));
float _e57 = f_3.x;
float _e63 = hl((o2_ + vec2(0.0, 1.0)));
float _e68 = hl((o2_ + vec2(1.0, 1.0)));
float _e70 = f_3.x;
float _e73 = f_3.y;
float v_2 = mix(mix(_e50, _e55, _e57), mix(_e63, _e68, _e70), _e73);
float _e76 = f_3.z;
return mix(u_1, v_2, _e76);
}
vec3 bhSky(vec3 d, float pa) {
vec2 q_1 = vec2(0.0);
float face = 0.0;
bool local_1 = false;
vec3 col_1 = vec3(0.0);
int i_4 = 0;
vec3 m_1 = abs(d);
if ((m_1.x >= m_1.y)) {
local_1 = (m_1.x >= m_1.z);
} else {
local_1 = false;
}
bool _e17 = local_1;
if (_e17) {
q_1 = (d.yz / vec2(m_1.x));
face = ((d.x > 0.0) ? 2.0 : 1.0);
} else {
if ((m_1.y >= m_1.z)) {
q_1 = (d.xz / vec2(m_1.y));
face = ((d.y > 0.0) ? 4.0 : 3.0);
} else {
q_1 = (d.xy / vec2(m_1.z));
face = ((d.z > 0.0) ? 6.0 : 5.0);
}
}
bool loop_init_1 = true;
while(true) {
if (!loop_init_1) {
int _e160 = i_4;
i_4 = (_e160 + 1);
}
loop_init_1 = false;
int _e56 = i_4;
if ((_e56 < 3)) {
} else {
break;
}
{
int _e59 = i_4;
float N = (22.0 * exp2((float(_e59) * 0.9)));
vec2 _e66 = q_1;
vec2 w_3 = ((_e66 + vec2(1.0)) * N);
float _e72 = face;
int _e77 = i_4;
vec2 id = ((floor(w_3) + vec2((_e72 * 200.0))) + vec2((float(_e77) * 37.0)));
float _e83 = hl(id);
if ((_e83 > 0.62)) {
continue;
}
float _e93 = hl((id + vec2(911.0)));
float _e97 = hl((id + vec2(1733.0)));
vec2 o_2 = ((fract(w_3) - vec2(0.5)) - ((vec2(_e93, _e97) - vec2(0.5)) * 0.6));
float b_1 = pow((_e83 / 0.62), 7.0);
float s_1 = (pa * (0.75 + (0.9 * b_1)));
float dd = (dot(o_2, o_2) / (N * N));
vec4 _e119 = _group_0_binding_0_fs.c1_;
vec4 _e123 = _group_0_binding_0_fs.c2_;
vec4 _e133 = _group_0_binding_0_fs.ink;
vec3 tint = mix(((fract((_e83 * 31.0)) > 0.5) ? _e123.xyz : _e119.xyz), _e133.xyz, 0.55);
vec3 _e137 = col_1;
col_1 = (_e137 + (tint * ((exp((-(dd) / (s_1 * s_1))) * (0.16 + (1.2 * b_1))) + ((b_1 * 0.05) * exp((-(sqrt(dd)) / (pa * 4.0)))))));
}
}
float hgt = (dot(d, vec3(0.44549954, 0.86978483, -0.21214265)) + 0.02);
float _e171 = bh3_((d * 7.0));
float _e179 = bh3_(((d * 16.0) + vec3(3.0)));
float _e188 = bh3_(((d * 37.0) + vec3(9.0)));
float _e194 = bh3_((d * 80.0));
float cl = ((((_e171 * 0.42) + (_e179 * 0.28)) + (_e188 * 0.18)) + (_e194 * 0.12));
float band = exp(((-(hgt) * hgt) * 38.0));
float dust = smoothstep(0.36, 0.6, (cl - (0.1 * exp(((-(hgt) * hgt) * 400.0)))));
vec3 _e214 = col_1;
vec4 _e222 = _group_0_binding_0_fs.c2_;
vec4 _e226 = _group_0_binding_0_fs.c1_;
return ((_e214 * (0.7 + (0.9 * band))) + ((mix(_e222.xyz, _e226.xyz, cl) * band) * (0.015 + (((0.58 * cl) * cl) * dust))));
}
vec3 scene(vec2 uv_1, float t, vec2 fc) {
float u = 0.037037037;
float w = 0.0;
float ph = 0.0;
float next = 0.0;
vec3 col_2 = vec3(0.0);
float left = 1.0;
float sky = -1.0;
int k = 0;
bool out_ = false;
int i_5 = 0;
float T = _group_0_binding_0_fs.time;
float _e9 = _group_0_binding_0_fs.bres.x;
float _e13 = _group_0_binding_0_fs.bres.y;
float ax = (_e9 / _e13);
float fit = clamp((ax / 1.78), 0.62, 1.12);
float roll = (0.17 + (0.03 * sin((T * 0.07))));
float _e30 = _group_0_binding_0_fs.f.x;
vec2 p1_ = (((uv_1 / vec2(_e30)) - vec2((0.04 + (0.012 * sin((T * 0.11)))), 0.03)) / vec2(fit));
vec2 p_5 = vec2(((p1_.x * cos(roll)) + (p1_.y * sin(roll))), ((p1_.y * cos(roll)) - (p1_.x * sin(roll))));
float _e64 = _group_0_binding_0_fs.bres.y;
float px = (1.0 / ((_e64 * fit) * 2.12));
float el = (0.125 + (0.022 * sin((T * 0.09))));
float az = (T * 0.012);
vec3 e1_ = vec3((sin(az) * cos(el)), sin(el), (cos(az) * cos(el)));
vec3 right = vec3(cos(az), 0.0, -(sin(az)));
vec3 up = cross(e1_, right);
vec3 d_1 = normalize((((right * p_5.x) + (up * p_5.y)) - (e1_ * 2.12)));
float dr = dot(d_1, e1_);
vec3 dp = (d_1 - (e1_ * dr));
float sn = max(length(dp), 1e-5);
vec3 e2_ = (dp / vec3(sn));
float b_2 = ((27.0 * sn) / 0.9813068);
float _e114 = u;
w = ((-(_e114) * dr) / sn);
next = atan(e1_.y, -(e2_.y));
float _e135 = _group_0_binding_0_fs.qf;
int steps = ((_e135 > 0.9) ? 18 : 12);
bool loop_init_2 = true;
while(true) {
if (!loop_init_2) {
int _e324 = k;
k = (_e324 + 1);
}
loop_init_2 = false;
int _e143 = k;
if ((_e143 < 4)) {
} else {
break;
}
{
float _e146 = next;
float _e147 = ph;
float hh = ((_e146 - _e147) / float(steps));
out_ = false;
i_5 = 0;
bool loop_init_3 = true;
while(true) {
if (!loop_init_3) {
int _e249 = i_5;
i_5 = (_e249 + 1);
}
loop_init_3 = false;
int _e155 = i_5;
if ((_e155 < 18)) {
} else {
break;
}
{
int _e158 = i_5;
if ((_e158 >= steps)) {
break;
}
float u0_ = u;
float _e161 = u;
float _e164 = u;
float _e166 = u;
float a1_ = (((1.5 * _e161) * _e164) - _e166);
float _e168 = u;
float _e171 = w;
float um = (_e168 + ((0.5 * hh) * _e171));
float _e174 = w;
float wm = (_e174 + ((0.5 * hh) * a1_));
float a2_ = (((1.5 * um) * um) - um);
float _e183 = u;
float un = (_e183 + ((0.5 * hh) * wm));
float _e188 = w;
float wn = (_e188 + ((0.5 * hh) * a2_));
float a3_ = (((1.5 * un) * un) - un);
float _e197 = u;
float ue = (_e197 + (hh * wn));
float _e200 = w;
float we = (_e200 + (hh * a3_));
float _e203 = u;
float _e204 = w;
u = (_e203 + ((hh * (((_e204 + (2.0 * wm)) + (2.0 * wn)) + we)) / 6.0));
float _e216 = w;
w = (_e216 + ((hh * ((((a1_ + (2.0 * a2_)) + (2.0 * a3_)) + ((1.5 * ue) * ue)) - ue)) / 6.0));
float _e232 = u;
if ((_e232 <= 0.0)) {
float _e235 = ph;
float _e237 = u;
sky = (_e235 + ((hh * u0_) / (u0_ - _e237)));
out_ = true;
break;
}
float _e242 = u;
if ((_e242 > 1.0)) {
out_ = true;
break;
}
float _e246 = ph;
ph = (_e246 + hh);
}
}
bool _e251 = out_;
if (_e251) {
break;
}
float _e252 = next;
ph = _e252;
float _e253 = next;
next = (_e253 + 3.1415927);
float _e256 = ph;
float _e259 = ph;
vec3 rh = ((e1_ * cos(_e256)) + (e2_ * sin(_e259)));
float _e263 = ph;
float _e266 = ph;
vec3 th = ((e2_ * cos(_e263)) - (e1_ * sin(_e266)));
float _e270 = w;
float _e272 = u;
vec3 v_3 = normalize((th - ((rh * _e270) / vec3(_e272))));
float _e278 = u;
vec2 q_3 = (rh.xz / vec2(_e278));
int _e281 = k;
if ((_e281 > 1)) {
continue;
}
float thin = max((b_2 - 2.6), 0.01);
int _e294 = k;
vec4 _e300 = bhDisk(q_3, v_3, ((px * 27.0) * ((_e294 > 0) ? (1.0 + (0.5 / thin)) : 1.0)));
int _e304 = k;
vec4 s_2 = (_e300 * ((_e304 > 0) ? smoothstep(0.05, 0.22, thin) : 1.0));
vec3 _e310 = col_2;
float _e311 = left;
col_2 = (_e310 + (_e311 * s_2.xyz));
float _e315 = left;
left = (_e315 * (1.0 - s_2.w));
float _e320 = left;
if ((_e320 < 0.02)) {
break;
}
}
}
float _e326 = sky;
if ((_e326 > 0.0)) {
float _e329 = sky;
float _e332 = sky;
vec3 dir = ((e1_ * cos(_e329)) + (e2_ * sin(_e332)));
vec3 _e336 = col_2;
float _e337 = left;
vec3 _e338 = bhSky(dir, px);
col_2 = (_e336 + ((_e337 * _e338) * smoothstep(2.62, 3.1, b_2)));
}
float _e348 = _group_0_binding_0_fs.f.x;
vec2 mid = ((uv_1 / vec2(_e348)) * vec2(1.9, 6.0));
vec3 _e355 = col_2;
float _e358 = _group_0_binding_0_fs.bass;
col_2 = (_e355 * (1.0 + (0.5 * _e358)));
float side = (p_5.x / max(length(p_5), 0.001));
float pb = (px * 27.0);
float rw = max((pb * 1.1), 0.014);
float rd = (b_2 - 2.64);
float ring = exp(((-(rd) * rd) / (rw * rw)));
float turn = (1.0 - (0.55 * side));
vec3 _e386 = col_2;
float _e387 = left;
vec4 _e390 = _group_0_binding_0_fs.c1_;
vec4 _e394 = _group_0_binding_0_fs.ink;
col_2 = (_e386 + ((((_e387 * mix(_e390.xyz, _e394.xyz, 0.75)) * ring) * turn) * 0.95));
float open = smoothstep(2.55, 2.75, b_2);
vec2 hot = (p_5 - vec2(-0.1, 0.0));
float glow = ((0.15 * exp((-(abs(rd)) * 1.3))) + (0.2 * exp((-(length((hot * vec2(1.0, 2.6)))) * 3.2))));
vec3 _e430 = col_2;
vec4 _e433 = _group_0_binding_0_fs.c2_;
vec4 _e437 = _group_0_binding_0_fs.c1_;
float _e447 = _group_0_binding_0_fs.f.w;
float _e455 = _group_0_binding_0_fs.bass;
col_2 = (_e430 + (((((mix(_e433.xyz, _e437.xyz, 0.65) * glow) * open) * turn) * (0.6 + (0.4 * _e447))) * (1.0 + (0.9 * _e455))));
vec4 _e464 = _group_0_binding_0_fs.c0_;
vec3 _e469 = col_2;
float _e473 = _group_0_binding_0_fs.f.w;
col_2 = (((_e464.xyz * 0.25) * open) + (_e469 * (0.8 + (0.2 * _e473))));
float _e481 = col_2.x;
float _e483 = col_2.y;
float _e485 = col_2.z;
float m_2 = max(_e481, max(_e483, _e485));
float o_3 = max((m_2 - 0.6), 0.0);
vec3 _e492 = col_2;
vec4 _e513 = _group_0_binding_0_fs.ink;
return mix((_e492 * ((o_3 > 0.0) ? ((0.6 + (0.4 * (1.0 - exp((-(o_3) * 1.6))))) / max(m_2, 0.0001)) : 1.0)), _e513.xyz, (0.85 * (1.0 - exp(((-(o_3) * o_3) * 0.25)))));
}
void main() {
VO i_1 = VO(gl_FragCoord, _vs2fs_location0);
vec2 uv = vec2(0.0);
vec3 col = vec3(0.0);
vec2 R = _group_0_binding_0_fs.bres;
vec2 _e8 = _group_0_binding_0_fs.bres;
vec2 _e11 = _group_0_binding_0_fs.res;
float _e18 = _group_0_binding_0_fs.gt;
float _e21 = _group_0_binding_0_fs.drift;
float _e26 = _group_0_binding_0_fs.bres.y;
vec2 fc_1 = ((i_1.pos.xy + (0.5 * (_e8 - _e11))) + (vec2(_e18, _e21) * _e26));
float _e38 = _group_0_binding_0_fs.f.x;
uv = (((fc_1 - (0.5 * R)) / vec2(R.y)) * _e38);
vec2 _e41 = uv;
float _e44 = _group_0_binding_0_fs.bass;
uv = (_e41 * (1.0 - (_e44 * 0.05)));
vec2 _e50 = uv;
float _e53 = _group_0_binding_0_fs.time;
vec3 _e56 = scene(_e50, (_e53 * 0.05), fc_1);
col = _e56;
if (VIG) {
vec3 _e59 = col;
vec2 _e60 = uv;
float _e64 = _group_0_binding_0_fs.f.x;
col = (_e59 * (((1.0 - smoothstep(0.1, 1.35, length(((_e60 / vec2(_e64)) * vec2(0.8, 1.0))))) * 0.85) + 0.15));
vec3 _e82 = col;
float _e85 = _group_0_binding_0_fs.bass;
col = (_e82 * (1.0 + (_e85 * 0.45)));
}
vec3 _e91 = col;
float _e94 = _group_0_binding_0_fs.time;
float _e102 = h((fc_1 + vec2((fract((_e94 * 7.0)) * 91.0))));
float _e107 = _group_0_binding_0_fs.dither;
col = (_e91 + vec3(((_e102 - 0.5) * _e107)));
vec3 _e111 = col;
_fs2p_location0 = vec4(_e111, 1.0);
return;
}
