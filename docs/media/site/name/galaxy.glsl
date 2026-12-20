#version 300 es
// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's Galaxy background (scenes-space.wgsl), from WGSL into GLSL for WebGL 2 by naga. Made by a tool: change the app's, then make this again.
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
struct Eye {
vec3 o;
vec3 f;
vec3 u;
float D;
vec2 core;
float zoom;
float lean;
float spin;
};
struct Arm {
float r;
vec2 q;
float wa;
vec2 w;
float d;
float arm;
float spur;
float rim;
float start;
};
struct DO {
vec4 pos;
vec2 uv;
vec3 col;
vec3 r;
};
const bool VIG = false;
const uint POINTS = 96000u;
const mat2x2 GX_M = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
layout(std140) uniform G_block_0Fragment { G _group_0_binding_0_fs; };
uniform highp sampler2D _group_0_binding_2_fs;
smooth in vec2 _vs2fs_location0;
layout(location = 0) out vec4 _fs2p_location0;
float fmod(float a_1, float b) {
return (a_1 - (b * floor((a_1 / b))));
}
float h(vec2 p) {
return fract((sin(dot(p, vec2(127.1, 311.7))) * 43758.547));
}
float hl(vec2 i_4) {
uint x_1 = 0u;
uvec2 q_1 = uvec2(ivec2(i_4));
x_1 = ((q_1.x * 1597334677u) ^ (q_1.y * 3812015801u));
uint _e11 = x_1;
uint _e12 = x_1;
x_1 = ((_e11 ^ (_e12 >> 16u)) * 2246822519u);
uint _e18 = x_1;
uint _e19 = x_1;
x_1 = ((_e18 ^ (_e19 >> 13u)) * 3266489917u);
uint _e25 = x_1;
uint _e26 = x_1;
x_1 = (_e25 ^ (_e26 >> 16u));
uint _e30 = x_1;
return (float((_e30 >> 8u)) * 5.9604645e-8);
}
float n(vec2 p_1) {
vec2 f = vec2(0.0);
vec2 i_9 = floor(p_1);
f = fract(p_1);
vec2 _e4 = f;
vec2 _e5 = f;
vec2 _e7 = f;
f = ((_e4 * _e5) * (vec2(3.0) - (2.0 * _e7)));
float _e14 = hl(i_9);
float _e19 = hl((i_9 + vec2(1.0, 0.0)));
float _e21 = f.x;
float _e27 = hl((i_9 + vec2(0.0, 1.0)));
float _e32 = hl((i_9 + vec2(1.0, 1.0)));
float _e34 = f.x;
float _e37 = f.y;
return mix(mix(_e14, _e19, _e21), mix(_e27, _e32, _e34), _e37);
}
float fbm(vec2 p0_) {
float v_1 = 0.0;
float a_2 = 0.5;
vec2 p_2 = vec2(0.0);
int i_5 = 0;
p_2 = p0_;
mat2x2 m = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
bool loop_init = true;
while(true) {
if (!loop_init) {
int _e36 = i_5;
i_5 = (_e36 + 1);
}
loop_init = false;
int _e15 = i_5;
if ((_e15 < 7)) {
} else {
break;
}
{
int _e18 = i_5;
float _e22 = _group_0_binding_0_fs.oct;
if ((float(_e18) >= _e22)) {
break;
}
float _e24 = v_1;
float _e25 = a_2;
vec2 _e26 = p_2;
float _e27 = n(_e26);
v_1 = (_e24 + (_e25 * _e27));
vec2 _e30 = p_2;
p_2 = (m * _e30);
float _e32 = a_2;
a_2 = (_e32 * 0.5);
}
}
float _e38 = v_1;
return _e38;
}
vec3 gnoise(vec2 p_3) {
vec2 i_10 = floor(p_3);
vec2 f_1 = (p_3 - i_10);
vec2 u = (((f_1 * f_1) * f_1) * ((f_1 * ((f_1 * 6.0) - vec2(15.0))) + vec2(10.0)));
vec2 du = (((30.0 * f_1) * f_1) * ((f_1 * (f_1 - vec2(2.0))) + vec2(1.0)));
ivec2 ii_1 = ivec2((i_10 - (512.0 * floor((i_10 / vec2(512.0))))));
vec4 _e40 = texelFetch(_group_0_binding_2_fs, (ii_1 + ivec2(0, 1)), 0);
vec4 _e48 = texelFetch(_group_0_binding_2_fs, (ii_1 + ivec2(1, 1)), 0);
vec4 _e56 = texelFetch(_group_0_binding_2_fs, (ii_1 + ivec2(1, 0)), 0);
vec4 _e60 = texelFetch(_group_0_binding_2_fs, ii_1, 0);
vec4 n_1 = vec4(_e40.x, _e48.x, _e56.x, _e60.x);
vec4 x_3 = ((n_1 * 2.0) - vec4(1.0));
vec4 y = ((fract((n_1 * 157.5986)) * 2.0) - vec4(1.0));
vec2 a_7 = vec2(x_3.w, y.w);
vec2 r_1 = vec2(x_3.z, y.z);
vec2 l = vec2(x_3.x, y.x);
vec2 d = vec2(x_3.y, y.y);
float va = dot(a_7, f_1);
float vr = (dot(r_1, (f_1 - vec2(1.0, 0.0))) - va);
float vl = (dot(l, (f_1 - vec2(0.0, 1.0))) - va);
float k_2 = (((dot(d, (f_1 - vec2(1.0))) - va) - vr) - vl);
return vec3((((va + (u.x * vr)) + (u.y * vl)) + ((u.x * u.y) * k_2)), ((((a_7 + (u.x * (r_1 - a_7))) + (u.y * (l - a_7))) + ((u.x * u.y) * (((a_7 - r_1) - l) + d))) + (du * ((u.yx * k_2) + vec2(vr, vl)))));
}
vec2 gxRot(vec2 p_4, float a_3) {
return vec2(((p_4.x * cos(a_3)) - (p_4.y * sin(a_3))), ((p_4.x * sin(a_3)) + (p_4.y * cos(a_3))));
}
vec3 gxGlow(vec3 c, vec3 b_1) {
vec3 dim = (vec3(1.0) - clamp(b_1, vec3(0.0), vec3(1.0)));
vec4 _e15 = _group_0_binding_0_fs.c1_;
vec4 _e19 = _group_0_binding_0_fs.c2_;
return ((c * mix(mix(vec3(1.0), c, dim), (mix(_e15.xyz, _e19.xyz, 0.55) * 1.15), (dim * 0.42))) * b_1);
}
Eye gxEye() {
Eye e = Eye(vec3(0.0), vec3(0.0), vec3(0.0), 0.0, vec2(0.0), 0.0, 0.0, 0.0);
float T = _group_0_binding_0_fs.time;
float _e6 = _group_0_binding_0_fs.bres.x;
float _e10 = _group_0_binding_0_fs.bres.y;
float ax = (_e6 / _e10);
float c_1 = (0.46 + (0.15 * sin(((T * 0.047) + 0.4))));
float s = sqrt((1.0 - (c_1 * c_1)));
e.D = (2.35 - (0.45 * sin(((T * 0.036) + 1.2))));
float _e41 = e.D;
e.o = (vec3(0.0, -(s), c_1) * _e41);
e.f = vec3(0.0, s, -(c_1));
e.u = vec3(0.0, c_1, s);
e.zoom = (clamp((ax / 1.78), 0.6, 1.25) * (1.12 + (0.16 * sin(((T * 0.036) + 1.2)))));
e.core = vec2(((0.225 * min(ax, 2.2)) + (0.025 * sin((T * 0.041)))), ((0.19 + (0.05 * smoothstep(1.3, 0.7, ax))) + (0.02 * cos((T * 0.033)))));
e.lean = (0.34 + (0.12 * sin((T * 0.029))));
e.spin = (-(T) * 0.045);
Eye _e103 = e;
return _e103;
}
vec3 gxSeen(Eye e_1, vec3 x_2) {
vec3 v_2 = (x_2 - e_1.o);
float z = (dot(v_2, e_1.f) / e_1.D);
vec2 _e17 = gxRot((vec2(v_2.x, dot(v_2, e_1.u)) / vec2(max(z, 0.001))), e_1.lean);
return vec3(((_e17 * e_1.zoom) + e_1.core), z);
}
Arm gxArm(vec2 P, float spin) {
Arm a_4 = Arm(0.0, vec2(0.0), 0.0, vec2(0.0), 0.0, 0.0, 0.0, 0.0, 0.0);
a_4.r = length(P);
float _e6 = a_4.r;
float lr = log((_e6 + 0.012));
vec2 _e11 = gxRot(P, spin);
a_4.q = _e11;
a_4.wa = (3.3 * lr);
vec2 _e16 = a_4.q;
float _e18 = a_4.wa;
vec2 _e19 = gxRot(_e16, _e18);
vec2 _e22 = a_4.q;
vec3 _e28 = gnoise(((_e22 * 2.3) + vec2(11.0)));
vec2 _e31 = a_4.q;
vec3 _e37 = gnoise(((_e31 * 5.1) + vec2(3.0)));
vec3 _e47 = gnoise(((_e19 * 3.1) + vec2(31.0)));
vec3 _e54 = gnoise(((_e19 * 7.3) + vec2(5.0)));
a_4.w = vec2((_e28.x + (0.5 * _e37.x)), (_e47.x + (0.5 * _e54.x)));
float th_1 = atan(_e19.y, _e19.x);
float _e65 = a_4.w.x;
float _e70 = a_4.w.y;
float wob = ((_e65 * 1.9) + (_e70 * 1.1));
float ph = ((2.0 * th_1) + wob);
a_4.d = (ph - (6.2831855 * floor(((ph / 6.2831855) + 0.5))));
float _e87 = a_4.d;
float _e94 = a_4.r;
float wd = (((_e87 < 0.0) ? 0.62 : 1.3) * mix(0.8, 1.15, smoothstep(0.1, 0.9, _e94)));
float _e104 = a_4.d;
float _e107 = a_4.d;
a_4.arm = exp(((-(_e104) * _e107) / (wd * wd)));
float ph2_ = ((((3.0 * th_1) + (wob * 1.7)) + (lr * 2.6)) + 1.0);
float d2_ = (ph2_ - (6.2831855 * floor(((ph2_ / 6.2831855) + 0.5))));
float _e137 = a_4.r;
a_4.spur = (exp(((-(d2_) * d2_) / 0.6)) * smoothstep(0.16, 0.4, _e137));
float _e144 = a_4.r;
a_4.start = smoothstep(0.05, 0.22, _e144);
float _e150 = a_4.r;
float _e153 = a_4.w.x;
a_4.rim = smoothstep(1.5, 0.5, (_e150 + (_e153 * 0.6)));
Arm _e160 = a_4;
return _e160;
}
vec2 gxThreads(vec2 q, float wa, vec2 w, float lift, int oct) {
vec2 p_5 = vec2(0.0);
float long_ = 0.0;
float a_5 = 0.55;
int i_6 = 0;
float fine = 0.0;
int i_7 = 0;
vec2 _e5 = gxRot(q, wa);
p_5 = (((_e5 * 3.6) + (w * 1.6)) + (lift * vec2(9.0, 5.0)));
bool loop_init_1 = true;
while(true) {
if (!loop_init_1) {
int _e53 = i_6;
i_6 = (_e53 + 1);
}
loop_init_1 = false;
int _e23 = i_6;
if ((_e23 < 3)) {
} else {
break;
}
{
vec2 _e26 = p_5;
vec3 _e27 = gnoise(_e26);
float x_4 = (1.0 - (2.2 * sqrt(((_e27.x * _e27.x) + 0.0006))));
float _e38 = long_;
float _e39 = a_5;
long_ = (_e38 + ((_e39 * x_4) * x_4));
vec2 _e44 = p_5;
p_5 = ((GX_M * _e44) + vec2(3.7));
float _e49 = a_5;
a_5 = (_e49 * 0.5);
}
}
float _e60 = long_;
p_5 = ((((q * 13.0) + (w * 0.8)) + vec2((_e60 * 0.5))) + (lift * vec2(-24.0, 31.0)));
a_5 = 0.5;
bool loop_init_2 = true;
while(true) {
if (!loop_init_2) {
int _e108 = i_7;
i_7 = (_e108 + 1);
}
loop_init_2 = false;
int _e75 = i_7;
if ((_e75 < oct)) {
} else {
break;
}
{
vec2 _e77 = p_5;
vec3 _e78 = gnoise(_e77);
float x_5 = (1.0 - (2.2 * sqrt(((_e78.x * _e78.x) + 0.0006))));
float _e89 = fine;
float _e90 = a_5;
fine = (_e89 + ((_e90 * x_5) * x_5));
vec2 _e95 = p_5;
p_5 = ((GX_M * (_e95 + (_e78.yz * 0.07))) + vec2(1.9));
float _e104 = a_5;
a_5 = (_e104 * 0.56);
}
}
float _e110 = long_;
float _e111 = fine;
return vec2(_e110, _e111);
}
float gxDust(Arm a_6, vec2 t) {
float x_6 = ((((a_6.d + 1.0) + ((t.x - 0.45) * 1.7)) + ((t.y - 0.45) * 0.9)) / 0.42);
float lane = ((((exp((-(x_6) * x_6)) * smoothstep(0.05, 0.2, a_6.r)) * 2.5) * t.y) * t.y);
float feather = ((smoothstep(0.38, 0.85, ((t.y * 0.85) + (t.x * 0.22))) * ((exp(((-(a_6.d) * a_6.d) / 3.0)) * 1.1) + 0.28)) * smoothstep(0.06, 0.26, a_6.r));
float ring = ((smoothstep(0.42, 0.85, ((t.x * 0.6) + (t.y * 0.5))) * smoothstep(0.36, 0.12, a_6.r)) * smoothstep(0.015, 0.06, a_6.r));
return ((((lane * 2.0) + (feather * 1.5)) + (ring * 0.9)) * smoothstep(1.35, 0.6, a_6.r));
}
vec3 gxThrough(float dust) {
vec4 _e7 = _group_0_binding_0_fs.c1_;
float _e14 = _group_0_binding_0_fs.c1_.x;
float _e18 = _group_0_binding_0_fs.c1_.y;
float _e22 = _group_0_binding_0_fs.c1_.z;
return exp(((-(dust) * vec3(1.5)) * (vec3(1.12) - ((0.42 * _e7.xyz) / vec3(max(max(_e14, max(_e18, _e22)), 0.01))))));
}
vec3 gxFar(vec2 d0_, float k, float px) {
float a_8 = (k * 40.0);
vec2 d_1 = vec2(((d0_.x * cos(a_8)) + (d0_.y * sin(a_8))), (((d0_.y * cos(a_8)) - (d0_.x * sin(a_8))) / mix(0.22, 0.95, fract((k * 17.0)))));
float r_2 = sqrt((dot(d_1, d_1) + (px * px)));
float arm = (0.5 + (0.5 * cos(((2.0 * atan(d_1.y, d_1.x)) + (5.0 * log((r_2 + 0.05)))))));
vec4 _e49 = _group_0_binding_0_fs.c1_;
vec4 _e53 = _group_0_binding_0_fs.c2_;
vec4 _e61 = _group_0_binding_0_fs.ink;
return ((mix(mix(_e49.xyz, _e53.xyz, fract((k * 5.0))), _e61.xyz, 0.5) * ((exp((-(r_2) * 14.0)) * 1.1) + (exp((-(r_2) * 4.5)) * (0.15 + ((0.75 * arm) * arm))))) * smoothstep(1.0, 0.5, r_2));
}
float gxCalm(vec2 p_6) {
vec2 m_1 = ((p_6 + vec2(0.0, 0.02)) * vec2(2.3, 6.5));
return 1.0;
}
vec3 scene(vec2 uv_1, float t_1, vec2 fc) {
vec3 col_1 = vec3(0.0);
vec3 through = vec3(1.0);
float ballf = 1.0;
int k_1 = 0;
float puff = 0.0;
vec3 bg = vec3(0.0);
int i_8 = 0;
float T_1 = _group_0_binding_0_fs.time;
vec4 _e8 = _group_0_binding_0_fs.c1_;
vec3 C1_ = _e8.xyz;
vec4 _e12 = _group_0_binding_0_fs.c2_;
vec3 C2_ = _e12.xyz;
vec4 _e16 = _group_0_binding_0_fs.ink;
vec3 INK = _e16.xyz;
float _e21 = _group_0_binding_0_fs.f.x;
vec2 p0_1 = (uv_1 / vec2(_e21));
float _e27 = _group_0_binding_0_fs.bres.y;
float px_1 = (1.0 / min(_e27, 1440.0));
Eye _e32 = gxEye();
vec2 _e40 = gxRot(((p0_1 - _e32.core) / vec2(_e32.zoom)), -(_e32.lean));
vec3 ray = (((_e32.f * _e32.D) + vec3(_e40.x, 0.0, 0.0)) + (_e32.u * _e40.y));
vec3 warm = mix(C1_, INK, 0.5);
vec3 young = mix(C2_, INK, 0.3);
if ((ray.z < -0.02)) {
vec2 P_1 = (_e32.o.xy - ((ray.xy * _e32.o.z) / vec2(ray.z)));
Arm _e79 = gxArm(P_1, _e32.spin);
if ((_e79.r < 2.1)) {
float _e85 = _group_0_binding_0_fs.qf;
float _e93 = _group_0_binding_0_fs.qf;
int oct_1 = (((_e85 < 2.5) ? 4 : 6) - ((_e93 < 0.9) ? 1 : 0));
float old = (exp((-(_e79.r) * 2.3)) * _e79.rim);
float fall = (exp((-(_e79.r) * 1.3)) * _e79.rim);
float _e116 = _group_0_binding_0_fs.qf;
bool low = (_e116 < 0.9);
k_1 = (low ? 1 : 0);
bool loop_init_3 = true;
while(true) {
if (!loop_init_3) {
int _e323 = k_1;
k_1 = (_e323 + 1);
}
loop_init_3 = false;
int _e123 = k_1;
if ((_e123 < (low ? 3 : 4))) {
} else {
break;
}
{
int _e133 = k_1;
float h_1 = (vec4(0.05, 0.018, -0.012, -0.045)[_e133] * (0.6 + (0.8 * _e79.r)));
vec2 Pk = (_e32.o.xy + ((ray.xy * (h_1 - _e32.o.z)) / vec2(ray.z)));
vec2 _e153 = gxRot(Pk, _e32.spin);
vec2 _e156 = gxThreads(_e153, _e79.wa, _e79.w, h_1, oct_1);
vec3 _e167 = gnoise((((_e153 * 8.0) + (_e79.w * 0.6)) + vec2((h_1 * 30.0))));
vec3 _e178 = gnoise((((_e153 * 19.0) + (_e167.yz * 0.3)) + vec2((h_1 * 60.0))));
puff = (_e167.x + (0.62 * _e178.x));
if (!(low)) {
vec3 _e196 = gnoise((((_e153 * 44.0) + (_e178.yz * 0.3)) + vec2((h_1 * 90.0))));
vec3 _e203 = gnoise(((_e153 * 103.0) + (_e196.yz * 0.25)));
float _e204 = puff;
puff = (_e204 + ((0.46 * _e196.x) + (0.36 * _e203.x)));
if ((oct_1 > 4)) {
float _e215 = puff;
vec3 _e222 = gnoise(((_e153 * 241.0) + (_e203.yz * 0.2)));
puff = (_e215 + (0.3 * _e222.x));
}
}
float _e227 = gxDust(_e79, _e156);
int _e233 = k_1;
float _e236 = puff;
float dust_1 = ((_e227 * vec4(0.3, 0.95, 0.8, 0.3)[_e233]) * (0.75 + (0.9 * max(_e236, -0.5))));
vec3 _e244 = through;
vec3 _e247 = gxThrough((dust_1 * 0.5));
through = (_e244 * _e247);
float _e261 = puff;
int _e274 = k_1;
float gas = (((((((_e79.arm * 1.15) + (_e79.spur * 0.6)) + 0.1) * _e79.start) * fall) * max((0.52 + (2.4 * _e261)), 0.0)) * vec4(0.2, 0.4, 0.36, 0.16)[_e274]);
int _e284 = k_1;
float lit = ((old * 0.55) * vec4(0.3, 0.22, 0.22, 0.26)[_e284]);
vec3 tint_1 = mix(young, warm, clamp(((0.2 + (old * 1.6)) - (_e79.w.x * 0.7)), 0.0, 1.0));
vec3 _e300 = col_1;
vec3 _e301 = through;
vec3 _e305 = gxGlow(tint_1, vec3((gas * 2.3)));
float _e306 = puff;
vec3 _e313 = gxGlow(warm, vec3((lit * (1.0 + (0.5 * _e306)))));
col_1 = (_e300 + (_e301 * (_e305 + _e313)));
vec3 _e317 = through;
vec3 _e320 = gxThrough((dust_1 * 0.5));
through = (_e317 * _e320);
}
}
ballf = smoothstep(0.05, -0.06, P_1.y);
}
}
float rb = length((_e40 * vec2(1.0, 1.35)));
float ball = (((exp((-(rb) * 7.5)) * 0.85) + (exp(((-(rb) * rb) * 420.0)) * 0.9)) + (exp((-(rb) * 28.0)) * 0.7));
vec3 _e355 = col_1;
vec3 _e365 = through;
float _e366 = ballf;
vec3 _e369 = gxGlow(mix(warm, INK, (exp((-(rb) * 14.0)) * 0.7)), (ball * mix(vec3(1.0), _e365, _e366)));
float _e372 = _group_0_binding_0_fs.bass;
col_1 = (_e355 + (_e369 * (1.0 + (0.6 * _e372))));
vec3 _e379 = col_1;
col_1 = (_e379 + ((mix(C1_, C2_, 0.35) * exp((-(length((_e40 * vec2(1.0, 1.5)))) * 3.4))) * 0.12));
vec3 _e395 = col_1;
vec3 _e401 = through;
vec3 clear = (exp(-(dot(_e395, vec3(3.5)))) * _e401);
vec4 _e405 = _group_0_binding_0_fs.c0_;
bg = (_e405.xyz * 0.3);
vec2 sky = ((p0_1 + vec2((T_1 * 0.0016), (T_1 * 0.0007))) + (_e32.core * 0.3));
bool loop_init_4 = true;
while(true) {
if (!loop_init_4) {
int _e512 = i_8;
i_8 = (_e512 + 1);
}
loop_init_4 = false;
int _e422 = i_8;
if ((_e422 < 3)) {
} else {
break;
}
{
int _e425 = i_8;
float N = (26.0 * exp2((float(_e425) * 0.95)));
float room = smoothstep(0.2, 0.1, (N * px_1));
if ((room <= 0.0)) {
break;
}
vec2 w_1 = (sky * N);
int _e440 = i_8;
vec2 id = (floor(w_1) + vec2((float(_e440) * 531.0)));
float _e446 = hl(id);
if ((_e446 > 0.42)) {
continue;
}
float _e456 = hl((id + vec2(911.0)));
float _e460 = hl((id + vec2(1733.0)));
vec2 o_2 = (((fract(w_1) - vec2(0.5)) - ((vec2(_e456, _e460) - vec2(0.5)) * 0.7)) / vec2(N));
float b_2 = pow((_e446 / 0.42), 8.0);
float sz = ((0.7 + (0.7 * b_2)) * px_1);
float dd = dot(o_2, o_2);
vec3 _e480 = bg;
bg = (_e480 + ((room * mix(((fract((_e446 * 31.0)) > 0.5) ? C2_ : C1_), INK, 0.6)) * ((exp((-(dd) / (sz * sz))) * (0.16 + (1.0 * b_2))) + ((b_2 * 0.1) * exp((-(sqrt(dd)) / (px_1 * 4.0)))))));
}
}
vec2 fw = ((sky * 4.2) + vec2(40.0));
vec2 fi = floor(fw);
float _e523 = hl((fi + vec2(3.0)));
if ((_e523 < 0.62)) {
float _e529 = hl((fi + vec2(8.0)));
float rad = mix(0.05, 0.2, pow(_e529, 3.0));
float _e542 = hl((fi + vec2(21.0)));
float _e546 = hl((fi + vec2(34.0)));
vec2 o_3 = (((fract(fw) - vec2(0.5)) - ((vec2(_e542, _e546) - vec2(0.5)) * 0.6)) / vec2(rad));
if ((dot(o_3, o_3) < 1.0)) {
vec3 _e559 = bg;
vec3 _e563 = gxFar(o_3, _e523, ((4.2 * px_1) / rad));
bg = (_e559 + (_e563 * 0.7));
}
}
vec3 _e567 = col_1;
vec3 _e568 = bg;
col_1 = (_e567 + (_e568 * clear));
vec3 _e571 = col_1;
float _e575 = _group_0_binding_0_fs.f.w;
float _e582 = _group_0_binding_0_fs.bass;
col_1 = (_e571 * ((0.78 + (0.22 * _e575)) * (1.0 + (0.4 * _e582))));
vec3 _e589 = col_1;
float _e590 = gxCalm(p0_1);
col_1 = (_e589 * _e590);
float _e593 = col_1.x;
float _e595 = col_1.y;
float _e597 = col_1.z;
float m_2 = max(_e593, max(_e595, _e597));
float o_4 = max((m_2 - 0.6), 0.0);
vec3 _e604 = col_1;
return mix((_e604 * ((o_4 > 0.0) ? ((0.6 + (0.4 * (1.0 - exp((-(o_4) * 1.8))))) / max(m_2, 0.0001)) : 1.0)), INK, (0.85 * (1.0 - exp(((-(o_4) * o_4) * 0.6)))));
}
void main() {
VO i_3 = VO(gl_FragCoord, _vs2fs_location0);
vec2 uv = vec2(0.0);
vec3 col = vec3(0.0);
vec2 R = _group_0_binding_0_fs.bres;
vec2 _e8 = _group_0_binding_0_fs.bres;
vec2 _e11 = _group_0_binding_0_fs.res;
float _e18 = _group_0_binding_0_fs.gt;
float _e21 = _group_0_binding_0_fs.drift;
float _e26 = _group_0_binding_0_fs.bres.y;
vec2 fc_1 = ((i_3.pos.xy + (0.5 * (_e8 - _e11))) + (vec2(_e18, _e21) * _e26));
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
//==
#version 300 es
precision highp float;
precision highp int;
uniform uint naga_vs_first_instance;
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
struct Eye {
vec3 o;
vec3 f;
vec3 u;
float D;
vec2 core;
float zoom;
float lean;
float spin;
};
struct Arm {
float r;
vec2 q;
float wa;
vec2 w;
float d;
float arm;
float spur;
float rim;
float start;
};
struct DO {
vec4 pos;
vec2 uv;
vec3 col;
vec3 r;
};
const bool VIG = false;
const uint POINTS = 96000u;
const mat2x2 GX_M = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
layout(std140) uniform G_block_0Vertex { G _group_0_binding_0_vs; };
uniform highp sampler2D _group_0_binding_2_vs;
smooth out vec2 _vs2fs_location0;
flat out vec3 _vs2fs_location1;
flat out vec3 _vs2fs_location2;
float fmod(float a_1, float b) {
return (a_1 - (b * floor((a_1 / b))));
}
float h(vec2 p) {
return fract((sin(dot(p, vec2(127.1, 311.7))) * 43758.547));
}
float hl(vec2 i_4) {
uint x_1 = 0u;
uvec2 q_1 = uvec2(ivec2(i_4));
x_1 = ((q_1.x * 1597334677u) ^ (q_1.y * 3812015801u));
uint _e11 = x_1;
uint _e12 = x_1;
x_1 = ((_e11 ^ (_e12 >> 16u)) * 2246822519u);
uint _e18 = x_1;
uint _e19 = x_1;
x_1 = ((_e18 ^ (_e19 >> 13u)) * 3266489917u);
uint _e25 = x_1;
uint _e26 = x_1;
x_1 = (_e25 ^ (_e26 >> 16u));
uint _e30 = x_1;
return (float((_e30 >> 8u)) * 5.9604645e-8);
}
float n(vec2 p_1) {
vec2 f = vec2(0.0);
vec2 i_9 = floor(p_1);
f = fract(p_1);
vec2 _e4 = f;
vec2 _e5 = f;
vec2 _e7 = f;
f = ((_e4 * _e5) * (vec2(3.0) - (2.0 * _e7)));
float _e14 = hl(i_9);
float _e19 = hl((i_9 + vec2(1.0, 0.0)));
float _e21 = f.x;
float _e27 = hl((i_9 + vec2(0.0, 1.0)));
float _e32 = hl((i_9 + vec2(1.0, 1.0)));
float _e34 = f.x;
float _e37 = f.y;
return mix(mix(_e14, _e19, _e21), mix(_e27, _e32, _e34), _e37);
}
float fbm(vec2 p0_) {
float v_1 = 0.0;
float a_2 = 0.5;
vec2 p_2 = vec2(0.0);
int i_5 = 0;
p_2 = p0_;
mat2x2 m = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
bool loop_init = true;
while(true) {
if (!loop_init) {
int _e36 = i_5;
i_5 = (_e36 + 1);
}
loop_init = false;
int _e15 = i_5;
if ((_e15 < 7)) {
} else {
break;
}
{
int _e18 = i_5;
float _e22 = _group_0_binding_0_vs.oct;
if ((float(_e18) >= _e22)) {
break;
}
float _e24 = v_1;
float _e25 = a_2;
vec2 _e26 = p_2;
float _e27 = n(_e26);
v_1 = (_e24 + (_e25 * _e27));
vec2 _e30 = p_2;
p_2 = (m * _e30);
float _e32 = a_2;
a_2 = (_e32 * 0.5);
}
}
float _e38 = v_1;
return _e38;
}
vec3 gnoise(vec2 p_3) {
vec2 i_10 = floor(p_3);
vec2 f_1 = (p_3 - i_10);
vec2 u = (((f_1 * f_1) * f_1) * ((f_1 * ((f_1 * 6.0) - vec2(15.0))) + vec2(10.0)));
vec2 du = (((30.0 * f_1) * f_1) * ((f_1 * (f_1 - vec2(2.0))) + vec2(1.0)));
ivec2 ii_1 = ivec2((i_10 - (512.0 * floor((i_10 / vec2(512.0))))));
vec4 _e40 = texelFetch(_group_0_binding_2_vs, (ii_1 + ivec2(0, 1)), 0);
vec4 _e48 = texelFetch(_group_0_binding_2_vs, (ii_1 + ivec2(1, 1)), 0);
vec4 _e56 = texelFetch(_group_0_binding_2_vs, (ii_1 + ivec2(1, 0)), 0);
vec4 _e60 = texelFetch(_group_0_binding_2_vs, ii_1, 0);
vec4 n_1 = vec4(_e40.x, _e48.x, _e56.x, _e60.x);
vec4 x_3 = ((n_1 * 2.0) - vec4(1.0));
vec4 y = ((fract((n_1 * 157.5986)) * 2.0) - vec4(1.0));
vec2 a_7 = vec2(x_3.w, y.w);
vec2 r_1 = vec2(x_3.z, y.z);
vec2 l = vec2(x_3.x, y.x);
vec2 d = vec2(x_3.y, y.y);
float va = dot(a_7, f_1);
float vr = (dot(r_1, (f_1 - vec2(1.0, 0.0))) - va);
float vl = (dot(l, (f_1 - vec2(0.0, 1.0))) - va);
float k_2 = (((dot(d, (f_1 - vec2(1.0))) - va) - vr) - vl);
return vec3((((va + (u.x * vr)) + (u.y * vl)) + ((u.x * u.y) * k_2)), ((((a_7 + (u.x * (r_1 - a_7))) + (u.y * (l - a_7))) + ((u.x * u.y) * (((a_7 - r_1) - l) + d))) + (du * ((u.yx * k_2) + vec2(vr, vl)))));
}
vec2 gxRot(vec2 p_4, float a_3) {
return vec2(((p_4.x * cos(a_3)) - (p_4.y * sin(a_3))), ((p_4.x * sin(a_3)) + (p_4.y * cos(a_3))));
}
vec3 gxGlow(vec3 c, vec3 b_1) {
vec3 dim = (vec3(1.0) - clamp(b_1, vec3(0.0), vec3(1.0)));
vec4 _e15 = _group_0_binding_0_vs.c1_;
vec4 _e19 = _group_0_binding_0_vs.c2_;
return ((c * mix(mix(vec3(1.0), c, dim), (mix(_e15.xyz, _e19.xyz, 0.55) * 1.15), (dim * 0.42))) * b_1);
}
Eye gxEye() {
Eye e = Eye(vec3(0.0), vec3(0.0), vec3(0.0), 0.0, vec2(0.0), 0.0, 0.0, 0.0);
float T = _group_0_binding_0_vs.time;
float _e6 = _group_0_binding_0_vs.bres.x;
float _e10 = _group_0_binding_0_vs.bres.y;
float ax = (_e6 / _e10);
float c_1 = (0.46 + (0.15 * sin(((T * 0.047) + 0.4))));
float s = sqrt((1.0 - (c_1 * c_1)));
e.D = (2.35 - (0.45 * sin(((T * 0.036) + 1.2))));
float _e41 = e.D;
e.o = (vec3(0.0, -(s), c_1) * _e41);
e.f = vec3(0.0, s, -(c_1));
e.u = vec3(0.0, c_1, s);
e.zoom = (clamp((ax / 1.78), 0.6, 1.25) * (1.12 + (0.16 * sin(((T * 0.036) + 1.2)))));
e.core = vec2(((0.225 * min(ax, 2.2)) + (0.025 * sin((T * 0.041)))), ((0.19 + (0.05 * smoothstep(1.3, 0.7, ax))) + (0.02 * cos((T * 0.033)))));
e.lean = (0.34 + (0.12 * sin((T * 0.029))));
e.spin = (-(T) * 0.045);
Eye _e103 = e;
return _e103;
}
vec3 gxSeen(Eye e_1, vec3 x_2) {
vec3 v_2 = (x_2 - e_1.o);
float z = (dot(v_2, e_1.f) / e_1.D);
vec2 _e17 = gxRot((vec2(v_2.x, dot(v_2, e_1.u)) / vec2(max(z, 0.001))), e_1.lean);
return vec3(((_e17 * e_1.zoom) + e_1.core), z);
}
Arm gxArm(vec2 P, float spin) {
Arm a_4 = Arm(0.0, vec2(0.0), 0.0, vec2(0.0), 0.0, 0.0, 0.0, 0.0, 0.0);
a_4.r = length(P);
float _e6 = a_4.r;
float lr = log((_e6 + 0.012));
vec2 _e11 = gxRot(P, spin);
a_4.q = _e11;
a_4.wa = (3.3 * lr);
vec2 _e16 = a_4.q;
float _e18 = a_4.wa;
vec2 _e19 = gxRot(_e16, _e18);
vec2 _e22 = a_4.q;
vec3 _e28 = gnoise(((_e22 * 2.3) + vec2(11.0)));
vec2 _e31 = a_4.q;
vec3 _e37 = gnoise(((_e31 * 5.1) + vec2(3.0)));
vec3 _e47 = gnoise(((_e19 * 3.1) + vec2(31.0)));
vec3 _e54 = gnoise(((_e19 * 7.3) + vec2(5.0)));
a_4.w = vec2((_e28.x + (0.5 * _e37.x)), (_e47.x + (0.5 * _e54.x)));
float th_1 = atan(_e19.y, _e19.x);
float _e65 = a_4.w.x;
float _e70 = a_4.w.y;
float wob = ((_e65 * 1.9) + (_e70 * 1.1));
float ph = ((2.0 * th_1) + wob);
a_4.d = (ph - (6.2831855 * floor(((ph / 6.2831855) + 0.5))));
float _e87 = a_4.d;
float _e94 = a_4.r;
float wd = (((_e87 < 0.0) ? 0.62 : 1.3) * mix(0.8, 1.15, smoothstep(0.1, 0.9, _e94)));
float _e104 = a_4.d;
float _e107 = a_4.d;
a_4.arm = exp(((-(_e104) * _e107) / (wd * wd)));
float ph2_ = ((((3.0 * th_1) + (wob * 1.7)) + (lr * 2.6)) + 1.0);
float d2_ = (ph2_ - (6.2831855 * floor(((ph2_ / 6.2831855) + 0.5))));
float _e137 = a_4.r;
a_4.spur = (exp(((-(d2_) * d2_) / 0.6)) * smoothstep(0.16, 0.4, _e137));
float _e144 = a_4.r;
a_4.start = smoothstep(0.05, 0.22, _e144);
float _e150 = a_4.r;
float _e153 = a_4.w.x;
a_4.rim = smoothstep(1.5, 0.5, (_e150 + (_e153 * 0.6)));
Arm _e160 = a_4;
return _e160;
}
vec2 gxThreads(vec2 q, float wa, vec2 w, float lift, int oct) {
vec2 p_5 = vec2(0.0);
float long_ = 0.0;
float a_5 = 0.55;
int i_6 = 0;
float fine = 0.0;
int i_7 = 0;
vec2 _e5 = gxRot(q, wa);
p_5 = (((_e5 * 3.6) + (w * 1.6)) + (lift * vec2(9.0, 5.0)));
bool loop_init_1 = true;
while(true) {
if (!loop_init_1) {
int _e53 = i_6;
i_6 = (_e53 + 1);
}
loop_init_1 = false;
int _e23 = i_6;
if ((_e23 < 3)) {
} else {
break;
}
{
vec2 _e26 = p_5;
vec3 _e27 = gnoise(_e26);
float x_4 = (1.0 - (2.2 * sqrt(((_e27.x * _e27.x) + 0.0006))));
float _e38 = long_;
float _e39 = a_5;
long_ = (_e38 + ((_e39 * x_4) * x_4));
vec2 _e44 = p_5;
p_5 = ((GX_M * _e44) + vec2(3.7));
float _e49 = a_5;
a_5 = (_e49 * 0.5);
}
}
float _e60 = long_;
p_5 = ((((q * 13.0) + (w * 0.8)) + vec2((_e60 * 0.5))) + (lift * vec2(-24.0, 31.0)));
a_5 = 0.5;
bool loop_init_2 = true;
while(true) {
if (!loop_init_2) {
int _e108 = i_7;
i_7 = (_e108 + 1);
}
loop_init_2 = false;
int _e75 = i_7;
if ((_e75 < oct)) {
} else {
break;
}
{
vec2 _e77 = p_5;
vec3 _e78 = gnoise(_e77);
float x_5 = (1.0 - (2.2 * sqrt(((_e78.x * _e78.x) + 0.0006))));
float _e89 = fine;
float _e90 = a_5;
fine = (_e89 + ((_e90 * x_5) * x_5));
vec2 _e95 = p_5;
p_5 = ((GX_M * (_e95 + (_e78.yz * 0.07))) + vec2(1.9));
float _e104 = a_5;
a_5 = (_e104 * 0.56);
}
}
float _e110 = long_;
float _e111 = fine;
return vec2(_e110, _e111);
}
float gxDust(Arm a_6, vec2 t) {
float x_6 = ((((a_6.d + 1.0) + ((t.x - 0.45) * 1.7)) + ((t.y - 0.45) * 0.9)) / 0.42);
float lane = ((((exp((-(x_6) * x_6)) * smoothstep(0.05, 0.2, a_6.r)) * 2.5) * t.y) * t.y);
float feather = ((smoothstep(0.38, 0.85, ((t.y * 0.85) + (t.x * 0.22))) * ((exp(((-(a_6.d) * a_6.d) / 3.0)) * 1.1) + 0.28)) * smoothstep(0.06, 0.26, a_6.r));
float ring = ((smoothstep(0.42, 0.85, ((t.x * 0.6) + (t.y * 0.5))) * smoothstep(0.36, 0.12, a_6.r)) * smoothstep(0.015, 0.06, a_6.r));
return ((((lane * 2.0) + (feather * 1.5)) + (ring * 0.9)) * smoothstep(1.35, 0.6, a_6.r));
}
vec3 gxThrough(float dust) {
vec4 _e7 = _group_0_binding_0_vs.c1_;
float _e14 = _group_0_binding_0_vs.c1_.x;
float _e18 = _group_0_binding_0_vs.c1_.y;
float _e22 = _group_0_binding_0_vs.c1_.z;
return exp(((-(dust) * vec3(1.5)) * (vec3(1.12) - ((0.42 * _e7.xyz) / vec3(max(max(_e14, max(_e18, _e22)), 0.01))))));
}
vec3 gxFar(vec2 d0_, float k, float px) {
float a_8 = (k * 40.0);
vec2 d_1 = vec2(((d0_.x * cos(a_8)) + (d0_.y * sin(a_8))), (((d0_.y * cos(a_8)) - (d0_.x * sin(a_8))) / mix(0.22, 0.95, fract((k * 17.0)))));
float r_2 = sqrt((dot(d_1, d_1) + (px * px)));
float arm = (0.5 + (0.5 * cos(((2.0 * atan(d_1.y, d_1.x)) + (5.0 * log((r_2 + 0.05)))))));
vec4 _e49 = _group_0_binding_0_vs.c1_;
vec4 _e53 = _group_0_binding_0_vs.c2_;
vec4 _e61 = _group_0_binding_0_vs.ink;
return ((mix(mix(_e49.xyz, _e53.xyz, fract((k * 5.0))), _e61.xyz, 0.5) * ((exp((-(r_2) * 14.0)) * 1.1) + (exp((-(r_2) * 4.5)) * (0.15 + ((0.75 * arm) * arm))))) * smoothstep(1.0, 0.5, r_2));
}
float gxCalm(vec2 p_6) {
vec2 m_1 = ((p_6 + vec2(0.0, 0.02)) * vec2(2.3, 6.5));
return 1.0;
}
vec3 scene(vec2 uv_1, float t_1, vec2 fc) {
vec3 col_1 = vec3(0.0);
vec3 through = vec3(1.0);
float ballf = 1.0;
int k_1 = 0;
float puff = 0.0;
vec3 bg = vec3(0.0);
int i_8 = 0;
float T_1 = _group_0_binding_0_vs.time;
vec4 _e8 = _group_0_binding_0_vs.c1_;
vec3 C1_ = _e8.xyz;
vec4 _e12 = _group_0_binding_0_vs.c2_;
vec3 C2_ = _e12.xyz;
vec4 _e16 = _group_0_binding_0_vs.ink;
vec3 INK = _e16.xyz;
float _e21 = _group_0_binding_0_vs.f.x;
vec2 p0_1 = (uv_1 / vec2(_e21));
float _e27 = _group_0_binding_0_vs.bres.y;
float px_1 = (1.0 / min(_e27, 1440.0));
Eye _e32 = gxEye();
vec2 _e40 = gxRot(((p0_1 - _e32.core) / vec2(_e32.zoom)), -(_e32.lean));
vec3 ray = (((_e32.f * _e32.D) + vec3(_e40.x, 0.0, 0.0)) + (_e32.u * _e40.y));
vec3 warm = mix(C1_, INK, 0.5);
vec3 young = mix(C2_, INK, 0.3);
if ((ray.z < -0.02)) {
vec2 P_1 = (_e32.o.xy - ((ray.xy * _e32.o.z) / vec2(ray.z)));
Arm _e79 = gxArm(P_1, _e32.spin);
if ((_e79.r < 2.1)) {
float _e85 = _group_0_binding_0_vs.qf;
float _e93 = _group_0_binding_0_vs.qf;
int oct_1 = (((_e85 < 2.5) ? 4 : 6) - ((_e93 < 0.9) ? 1 : 0));
float old = (exp((-(_e79.r) * 2.3)) * _e79.rim);
float fall = (exp((-(_e79.r) * 1.3)) * _e79.rim);
float _e116 = _group_0_binding_0_vs.qf;
bool low = (_e116 < 0.9);
k_1 = (low ? 1 : 0);
bool loop_init_3 = true;
while(true) {
if (!loop_init_3) {
int _e323 = k_1;
k_1 = (_e323 + 1);
}
loop_init_3 = false;
int _e123 = k_1;
if ((_e123 < (low ? 3 : 4))) {
} else {
break;
}
{
int _e133 = k_1;
float h_1 = (vec4(0.05, 0.018, -0.012, -0.045)[_e133] * (0.6 + (0.8 * _e79.r)));
vec2 Pk = (_e32.o.xy + ((ray.xy * (h_1 - _e32.o.z)) / vec2(ray.z)));
vec2 _e153 = gxRot(Pk, _e32.spin);
vec2 _e156 = gxThreads(_e153, _e79.wa, _e79.w, h_1, oct_1);
vec3 _e167 = gnoise((((_e153 * 8.0) + (_e79.w * 0.6)) + vec2((h_1 * 30.0))));
vec3 _e178 = gnoise((((_e153 * 19.0) + (_e167.yz * 0.3)) + vec2((h_1 * 60.0))));
puff = (_e167.x + (0.62 * _e178.x));
if (!(low)) {
vec3 _e196 = gnoise((((_e153 * 44.0) + (_e178.yz * 0.3)) + vec2((h_1 * 90.0))));
vec3 _e203 = gnoise(((_e153 * 103.0) + (_e196.yz * 0.25)));
float _e204 = puff;
puff = (_e204 + ((0.46 * _e196.x) + (0.36 * _e203.x)));
if ((oct_1 > 4)) {
float _e215 = puff;
vec3 _e222 = gnoise(((_e153 * 241.0) + (_e203.yz * 0.2)));
puff = (_e215 + (0.3 * _e222.x));
}
}
float _e227 = gxDust(_e79, _e156);
int _e233 = k_1;
float _e236 = puff;
float dust_1 = ((_e227 * vec4(0.3, 0.95, 0.8, 0.3)[_e233]) * (0.75 + (0.9 * max(_e236, -0.5))));
vec3 _e244 = through;
vec3 _e247 = gxThrough((dust_1 * 0.5));
through = (_e244 * _e247);
float _e261 = puff;
int _e274 = k_1;
float gas = (((((((_e79.arm * 1.15) + (_e79.spur * 0.6)) + 0.1) * _e79.start) * fall) * max((0.52 + (2.4 * _e261)), 0.0)) * vec4(0.2, 0.4, 0.36, 0.16)[_e274]);
int _e284 = k_1;
float lit = ((old * 0.55) * vec4(0.3, 0.22, 0.22, 0.26)[_e284]);
vec3 tint_1 = mix(young, warm, clamp(((0.2 + (old * 1.6)) - (_e79.w.x * 0.7)), 0.0, 1.0));
vec3 _e300 = col_1;
vec3 _e301 = through;
vec3 _e305 = gxGlow(tint_1, vec3((gas * 2.3)));
float _e306 = puff;
vec3 _e313 = gxGlow(warm, vec3((lit * (1.0 + (0.5 * _e306)))));
col_1 = (_e300 + (_e301 * (_e305 + _e313)));
vec3 _e317 = through;
vec3 _e320 = gxThrough((dust_1 * 0.5));
through = (_e317 * _e320);
}
}
ballf = smoothstep(0.05, -0.06, P_1.y);
}
}
float rb = length((_e40 * vec2(1.0, 1.35)));
float ball = (((exp((-(rb) * 7.5)) * 0.85) + (exp(((-(rb) * rb) * 420.0)) * 0.9)) + (exp((-(rb) * 28.0)) * 0.7));
vec3 _e355 = col_1;
vec3 _e365 = through;
float _e366 = ballf;
vec3 _e369 = gxGlow(mix(warm, INK, (exp((-(rb) * 14.0)) * 0.7)), (ball * mix(vec3(1.0), _e365, _e366)));
float _e372 = _group_0_binding_0_vs.bass;
col_1 = (_e355 + (_e369 * (1.0 + (0.6 * _e372))));
vec3 _e379 = col_1;
col_1 = (_e379 + ((mix(C1_, C2_, 0.35) * exp((-(length((_e40 * vec2(1.0, 1.5)))) * 3.4))) * 0.12));
vec3 _e395 = col_1;
vec3 _e401 = through;
vec3 clear = (exp(-(dot(_e395, vec3(3.5)))) * _e401);
vec4 _e405 = _group_0_binding_0_vs.c0_;
bg = (_e405.xyz * 0.3);
vec2 sky = ((p0_1 + vec2((T_1 * 0.0016), (T_1 * 0.0007))) + (_e32.core * 0.3));
bool loop_init_4 = true;
while(true) {
if (!loop_init_4) {
int _e512 = i_8;
i_8 = (_e512 + 1);
}
loop_init_4 = false;
int _e422 = i_8;
if ((_e422 < 3)) {
} else {
break;
}
{
int _e425 = i_8;
float N = (26.0 * exp2((float(_e425) * 0.95)));
float room = smoothstep(0.2, 0.1, (N * px_1));
if ((room <= 0.0)) {
break;
}
vec2 w_1 = (sky * N);
int _e440 = i_8;
vec2 id = (floor(w_1) + vec2((float(_e440) * 531.0)));
float _e446 = hl(id);
if ((_e446 > 0.42)) {
continue;
}
float _e456 = hl((id + vec2(911.0)));
float _e460 = hl((id + vec2(1733.0)));
vec2 o_2 = (((fract(w_1) - vec2(0.5)) - ((vec2(_e456, _e460) - vec2(0.5)) * 0.7)) / vec2(N));
float b_2 = pow((_e446 / 0.42), 8.0);
float sz = ((0.7 + (0.7 * b_2)) * px_1);
float dd = dot(o_2, o_2);
vec3 _e480 = bg;
bg = (_e480 + ((room * mix(((fract((_e446 * 31.0)) > 0.5) ? C2_ : C1_), INK, 0.6)) * ((exp((-(dd) / (sz * sz))) * (0.16 + (1.0 * b_2))) + ((b_2 * 0.1) * exp((-(sqrt(dd)) / (px_1 * 4.0)))))));
}
}
vec2 fw = ((sky * 4.2) + vec2(40.0));
vec2 fi = floor(fw);
float _e523 = hl((fi + vec2(3.0)));
if ((_e523 < 0.62)) {
float _e529 = hl((fi + vec2(8.0)));
float rad = mix(0.05, 0.2, pow(_e529, 3.0));
float _e542 = hl((fi + vec2(21.0)));
float _e546 = hl((fi + vec2(34.0)));
vec2 o_3 = (((fract(fw) - vec2(0.5)) - ((vec2(_e542, _e546) - vec2(0.5)) * 0.6)) / vec2(rad));
if ((dot(o_3, o_3) < 1.0)) {
vec3 _e559 = bg;
vec3 _e563 = gxFar(o_3, _e523, ((4.2 * px_1) / rad));
bg = (_e559 + (_e563 * 0.7));
}
}
vec3 _e567 = col_1;
vec3 _e568 = bg;
col_1 = (_e567 + (_e568 * clear));
vec3 _e571 = col_1;
float _e575 = _group_0_binding_0_vs.f.w;
float _e582 = _group_0_binding_0_vs.bass;
col_1 = (_e571 * ((0.78 + (0.22 * _e575)) * (1.0 + (0.4 * _e582))));
vec3 _e589 = col_1;
float _e590 = gxCalm(p0_1);
col_1 = (_e589 * _e590);
float _e593 = col_1.x;
float _e595 = col_1.y;
float _e597 = col_1.z;
float m_2 = max(_e593, max(_e595, _e597));
float o_4 = max((m_2 - 0.6), 0.0);
vec3 _e604 = col_1;
return mix((_e604 * ((o_4 > 0.0) ? ((0.6 + (0.4 * (1.0 - exp((-(o_4) * 1.8))))) / max(m_2, 0.0001)) : 1.0)), INK, (0.85 * (1.0 - exp(((-(o_4) * o_4) * 0.6)))));
}
void main() {
uint v = uint(gl_VertexID);
uint ii = (uint(gl_InstanceID) + naga_vs_first_instance);
DO o_1 = DO(vec4(0.0), vec2(0.0), vec3(0.0), vec3(0.0));
vec3 x = vec3(0.0);
float lum = 0.0;
float size = 0.0;
float soft = 0.0;
vec3 tint = vec3(0.0);
vec3 shown = vec3(1.0);
float r = 0.0;
float a = 0.0;
float th = 0.0;
int i_1 = 0;
bool local = false;
o_1.pos = vec4(2.0, 2.0, 2.0, 1.0);
float _e14 = _group_0_binding_0_vs.qf;
float _e22 = _group_0_binding_0_vs.bres.y;
if ((float((ii % 16u)) > ((4.0 + (_e14 * 4.0)) * min((_e22 / 700.0), 1.0)))) {
DO _e29 = o_1;
gl_Position = _e29.pos;
_vs2fs_location0 = _e29.uv;
_vs2fs_location1 = _e29.col;
_vs2fs_location2 = _e29.r;
return;
}
float T_2 = _group_0_binding_0_vs.time;
Eye _e33 = gxEye();
float k_3 = float(ii);
float _e37 = hl(vec2(k_3, 3.0));
float _e40 = hl(vec2(k_3, 17.0));
float _e43 = hl(vec2(k_3, 41.0));
float _e46 = hl(vec2(k_3, 73.0));
float _e49 = hl(vec2(k_3, 127.0));
float gauss = ((((_e37 + _e40) + _e43) - 1.5) * 1.6);
float kind = (_e49 * 100.0);
vec4 _e60 = _group_0_binding_0_vs.ink;
vec3 W = mix(_e60.xyz, vec3(1.0), 0.5);
float _e69 = _group_0_binding_0_vs.bres.y;
float px_2 = (1.0 / min(_e69, 1440.0));
lum = ((0.07 + (1.5 * pow(_e46, 26.0))) + (0.3 * pow(_e46, 5.0)));
size = (0.66 + (0.9 * pow(_e46, 18.0)));
vec4 _e98 = _group_0_binding_0_vs.c1_;
tint = mix(_e98.xyz, W, 0.6);
if ((kind < 78.0)) {
bool inArm = (kind < 46.0);
bool cloud = (kind < 1.4);
r = ((-0.36 * log((1.0 - (_e37 * 0.965)))) + 0.03);
a = (_e40 * 6.2831855);
if (inArm) {
r = (0.1 + (1.15 * pow(_e37, 0.8)));
float off = (cloud ? (((_e43 - 0.5) * 0.9) - 0.25) : ((_e43 - 0.42) * 1.9));
float side = (floor((_e40 * 2.0)) * 3.1415927);
float _e147 = r;
float w0_ = (3.3 * log((_e147 + 0.012)));
th = ((off * 0.5) + side);
bool loop_init_5 = true;
while(true) {
if (!loop_init_5) {
int _e218 = i_1;
i_1 = (_e218 + 1);
}
loop_init_5 = false;
int _e159 = i_1;
if ((_e159 < 2)) {
} else {
break;
}
{
float _e162 = th;
float _e164 = th;
float _e167 = r;
vec2 u_1 = (vec2(cos(_e162), sin(_e164)) * _e167);
vec2 _e170 = gxRot(u_1, -(w0_));
vec3 _e176 = gnoise(((_e170 * 2.3) + vec2(11.0)));
vec3 _e183 = gnoise(((_e170 * 5.1) + vec2(3.0)));
vec3 _e193 = gnoise(((u_1 * 3.1) + vec2(31.0)));
vec3 _e200 = gnoise(((u_1 * 7.3) + vec2(5.0)));
vec2 w_2 = vec2((_e176.x + (0.5 * _e183.x)), (_e193.x + (0.5 * _e200.x)));
th = ((((off - (w_2.x * 1.9)) - (w_2.y * 1.1)) * 0.5) + side);
}
}
float _e220 = th;
a = (_e220 - w0_);
float _e222 = r;
r = (_e222 * (1.0 + (gauss * 0.02)));
} else {
float _e228 = a;
float _e231 = r;
a = (_e228 + ((T_2 * 0.012) * ((0.5 / (_e231 + 0.25)) - 0.8)));
}
float _e240 = a;
float _e244 = a;
float _e249 = r;
vec2 P_2 = (vec2(cos((_e240 - _e33.spin)), sin((_e244 - _e33.spin))) * _e249);
float _e255 = r;
x = vec3(P_2, ((gauss * (inArm ? 0.016 : 0.035)) * (0.5 + _e255)));
Arm _e261 = gxArm(P_2, _e33.spin);
vec2 _e267 = gxThreads(_e261.q, _e261.wa, _e261.w, 0.0, 3);
float _e268 = gxDust(_e261, _e267);
float _e270 = x.z;
vec3 _e277 = gxThrough((_e268 * ((_e270 > 0.0) ? 0.5 : 2.0)));
shown = ((_e277 * smoothstep(1.7, 1.0, _e261.r)) * _e261.rim);
vec4 _e287 = _group_0_binding_0_vs.c1_;
vec4 _e291 = _group_0_binding_0_vs.c2_;
if (inArm) {
local = (_e43 > 0.25);
} else {
local = false;
}
bool _e298 = local;
tint = mix((_e298 ? _e291.xyz : _e287.xyz), W, (0.25 + (0.6 * _e40)));
float _e305 = lum;
float _e309 = r;
float _e317 = r;
lum = (_e305 * (((inArm ? 1.6 : 0.6) * (0.5 + (0.9 * exp(-(_e309))))) * smoothstep(0.0, 0.34, _e317)));
if (cloud) {
vec4 _e325 = _group_0_binding_0_vs.c2_;
tint = mix(_e325.xyz, W, (0.1 + ((0.25 * _e46) * _e46)));
size = (3.0 + (((13.0 * _e46) * _e46) * _e46));
lum = (0.2 + (0.35 * _e43));
soft = 1.0;
}
} else {
if ((kind < 88.0)) {
float up = ((_e40 * 2.0) - 1.0);
float a_9 = (_e43 * 6.2831855);
bool far = (kind > 87.3);
float r_3 = (far ? (0.25 + (1.1 * _e37)) : (((0.3 * _e37) * _e37) + 0.01));
x = (vec3((sqrt((1.0 - (up * up))) * vec2(cos(a_9), sin(a_9))), (up * (far ? 0.9 : 0.62))) * r_3);
float _e378 = lum;
lum = (_e378 * 0.35);
if (far) {
size = (1.6 + _e46);
lum = 0.4;
soft = 0.5;
}
vec3 _e387 = x;
Arm _e390 = gxArm(_e387.xy, _e33.spin);
float _e393 = gxDust(_e390, vec2(0.45));
vec3 _e394 = gxThrough(_e393);
float _e396 = x.z;
shown = ((_e396 < 0.0) ? _e394 : vec3(1.0));
} else {
vec3 box = vec3(3.4, 2.2, 1.9);
vec3 c_2 = (fract((vec3(_e37, _e40, _e43) + vec3((T_2 * 0.0011), (T_2 * 0.0004), (T_2 * 0.0016)))) - vec3(0.5));
x = (((_e33.o + ((_e33.f * (c_2.z + 0.62)) * box.z)) + ((vec3(1.0, 0.0, 0.0) * c_2.x) * box.x)) + ((_e33.u * c_2.y) * box.y));
shown = vec3((smoothstep(0.5, 0.4, abs(c_2.z)) * smoothstep(0.5, 0.42, max(abs(c_2.x), abs(c_2.y)))));
vec4 _e458 = _group_0_binding_0_vs.c1_;
vec4 _e462 = _group_0_binding_0_vs.c2_;
tint = mix(((((_e49 * 1000.0) - 1.0 * trunc((_e49 * 1000.0) / 1.0)) > 0.6) ? _e462.xyz : _e458.xyz), W, 0.55);
lum = (0.1 + (1.3 * pow(_e46, 9.0)));
size = (0.8 + (1.3 * pow(_e46, 12.0)));
}
}
vec3 _e485 = x;
vec3 _e486 = gxSeen(_e33, _e485);
if ((_e486.z < 0.08)) {
DO _e490 = o_1;
gl_Position = _e490.pos;
_vs2fs_location0 = _e490.uv;
_vs2fs_location1 = _e490.col;
_vs2fs_location2 = _e490.r;
return;
}
float _e491 = size;
size = (_e491 * mix(1.0, clamp((1.0 / _e486.z), 0.6, 2.0), 0.6));
float _e502 = size;
float rad_1 = (_e502 * px_2);
float _e504 = lum;
float _e510 = soft;
float glow = ((_e510 > 0.0) ? 0.0 : ((_e504 > 0.7) ? 0.2 : 0.0));
float _e523 = soft;
float reach = ((_e523 > 0.0) ? (rad_1 * 2.4) : (rad_1 * ((glow > 0.0) ? 9.0 : 2.2)));
vec2 corner = ((vec2(float((v & 1u)), float((v >> 1u))) * 2.0) - vec2(1.0));
vec2 w_3 = (_e486.xy + (corner * reach));
float _e546 = _group_0_binding_0_vs.bass;
float _e556 = _group_0_binding_0_vs.bres.y;
float _e560 = _group_0_binding_0_vs.bres.x;
vec2 fcl = (((2.0 * w_3) / vec2((1.0 - (_e546 * 0.05)))) * vec2((_e556 / _e560), 1.0));
vec2 _e572 = _group_0_binding_0_vs.bres;
vec2 _e576 = _group_0_binding_0_vs.bres;
vec2 _e579 = _group_0_binding_0_vs.res;
float _e586 = _group_0_binding_0_vs.gt;
float _e589 = _group_0_binding_0_vs.drift;
float _e594 = _group_0_binding_0_vs.bres.y;
vec2 cp = (((((fcl * 0.5) + vec2(0.5)) * _e572) - (0.5 * (_e576 - _e579))) - (vec2(_e586, _e589) * _e594));
vec2 _e600 = _group_0_binding_0_vs.res;
o_1.pos = vec4((((cp / _e600) * 2.0) - vec2(1.0)), 0.0, 1.0);
o_1.uv = ((corner * reach) / vec2(rad_1));
float _e615 = soft;
o_1.r = vec3(_e615, glow, ((kind >= 88.0) ? 1.0 : 0.0));
float _e633 = soft;
float tw = (1.0 - ((0.22 * sin(((T_2 * (0.7 + (_e37 * 1.8))) + (_e40 * 40.0)))) * (1.0 - _e633)));
vec3 _e640 = tint;
vec3 _e641 = shown;
float _e643 = lum;
float _e647 = gxCalm(_e486.xy);
float _e652 = _group_0_binding_0_vs.f.w;
float _e660 = _group_0_binding_0_vs.bass;
o_1.col = ((((((_e640 * _e641) * _e643) * tw) * _e647) * (0.78 + (0.22 * _e652))) * (1.0 + (0.4 * _e660)));
DO _e666 = o_1;
gl_Position = _e666.pos;
_vs2fs_location0 = _e666.uv;
_vs2fs_location1 = _e666.col;
_vs2fs_location2 = _e666.r;
return;
}
//==
#version 300 es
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
struct Eye {
vec3 o;
vec3 f;
vec3 u;
float D;
vec2 core;
float zoom;
float lean;
float spin;
};
struct Arm {
float r;
vec2 q;
float wa;
vec2 w;
float d;
float arm;
float spur;
float rim;
float start;
};
struct DO {
vec4 pos;
vec2 uv;
vec3 col;
vec3 r;
};
const bool VIG = false;
const uint POINTS = 96000u;
const mat2x2 GX_M = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
smooth in vec2 _vs2fs_location0;
flat in vec3 _vs2fs_location1;
flat in vec3 _vs2fs_location2;
layout(location = 0) out vec4 _fs2p_location0;
float fmod(float a_1, float b) {
return (a_1 - (b * floor((a_1 / b))));
}
float h(vec2 p) {
return fract((sin(dot(p, vec2(127.1, 311.7))) * 43758.547));
}
float hl(vec2 i_4) {
uint x_1 = 0u;
uvec2 q_1 = uvec2(ivec2(i_4));
x_1 = ((q_1.x * 1597334677u) ^ (q_1.y * 3812015801u));
uint _e11 = x_1;
uint _e12 = x_1;
x_1 = ((_e11 ^ (_e12 >> 16u)) * 2246822519u);
uint _e18 = x_1;
uint _e19 = x_1;
x_1 = ((_e18 ^ (_e19 >> 13u)) * 3266489917u);
uint _e25 = x_1;
uint _e26 = x_1;
x_1 = (_e25 ^ (_e26 >> 16u));
uint _e30 = x_1;
return (float((_e30 >> 8u)) * 5.9604645e-8);
}
float n(vec2 p_1) {
vec2 f = vec2(0.0);
vec2 i_9 = floor(p_1);
f = fract(p_1);
vec2 _e4 = f;
vec2 _e5 = f;
vec2 _e7 = f;
f = ((_e4 * _e5) * (vec2(3.0) - (2.0 * _e7)));
float _e14 = hl(i_9);
float _e19 = hl((i_9 + vec2(1.0, 0.0)));
float _e21 = f.x;
float _e27 = hl((i_9 + vec2(0.0, 1.0)));
float _e32 = hl((i_9 + vec2(1.0, 1.0)));
float _e34 = f.x;
float _e37 = f.y;
return mix(mix(_e14, _e19, _e21), mix(_e27, _e32, _e34), _e37);
}
vec2 gxRot(vec2 p_4, float a_3) {
return vec2(((p_4.x * cos(a_3)) - (p_4.y * sin(a_3))), ((p_4.x * sin(a_3)) + (p_4.y * cos(a_3))));
}
vec3 gxSeen(Eye e_1, vec3 x_2) {
vec3 v_2 = (x_2 - e_1.o);
float z = (dot(v_2, e_1.f) / e_1.D);
vec2 _e17 = gxRot((vec2(v_2.x, dot(v_2, e_1.u)) / vec2(max(z, 0.001))), e_1.lean);
return vec3(((_e17 * e_1.zoom) + e_1.core), z);
}
float gxDust(Arm a_6, vec2 t) {
float x_3 = ((((a_6.d + 1.0) + ((t.x - 0.45) * 1.7)) + ((t.y - 0.45) * 0.9)) / 0.42);
float lane = ((((exp((-(x_3) * x_3)) * smoothstep(0.05, 0.2, a_6.r)) * 2.5) * t.y) * t.y);
float feather = ((smoothstep(0.38, 0.85, ((t.y * 0.85) + (t.x * 0.22))) * ((exp(((-(a_6.d) * a_6.d) / 3.0)) * 1.1) + 0.28)) * smoothstep(0.06, 0.26, a_6.r));
float ring = ((smoothstep(0.42, 0.85, ((t.x * 0.6) + (t.y * 0.5))) * smoothstep(0.36, 0.12, a_6.r)) * smoothstep(0.015, 0.06, a_6.r));
return ((((lane * 2.0) + (feather * 1.5)) + (ring * 0.9)) * smoothstep(1.35, 0.6, a_6.r));
}
float gxCalm(vec2 p_6) {
vec2 m = ((p_6 + vec2(0.0, 0.02)) * vec2(2.3, 6.5));
return 1.0;
}
void main() {
DO i_2 = DO(gl_FragCoord, _vs2fs_location0, _vs2fs_location1, _vs2fs_location2);
float l = length(i_2.uv);
vec2 c_1 = (i_2.uv * i_2.uv);
float fine_1 = ((exp((-(c_1.x) * 2.5)) * exp((-(abs(i_2.uv.y)) * 0.55))) + (exp((-(c_1.y) * 2.5)) * exp((-(abs(i_2.uv.x)) * 0.55))));
float pt = (exp(((-(l) * l) * 1.1)) + ((i_2.r.y * (exp((-(l) * 0.75)) + ((i_2.r.z * fine_1) * 1.6))) * smoothstep(9.0, 5.0, l)));
float cloud = (exp(((-(l) * l) * 1.3)) * smoothstep(2.4, 1.4, l));
_fs2p_location0 = vec4((i_2.col * mix(pt, cloud, step(0.1, i_2.r.x))), 0.0);
return;
}
