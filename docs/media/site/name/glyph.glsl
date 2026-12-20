#version 300 es
// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's Glyph background (scenes-blue.wgsl), from WGSL into GLSL for WebGL 2 by naga. Made by a tool: change the app's, then make this again.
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
const uint PIC[280] = uint[280](1105920000u, 1739456512u, 2372927488u, 2705784832u, 2469593088u, 1771634688u, 1073741824u, 719388672u, 558366720u, 622788608u, 848232448u, 1084489728u, 1363607552u, 2093744128u, 2995731169u, 3017177169u, 2147483648u, 461701120u, 53673984u, 32243712u, 1395856507u, 2040070144u, 2576941056u, 2544697344u, 1964900352u, 1084489728u, 622788608u, 408027136u, 300613632u, 311361536u, 418775040u, 536870912u, 676462592u, 1041498112u, 1696472760u, 1803886264u, 858982318u, 193265664u, 53673984u, 64421888u, 1546197402u, 2007891968u, 2168913920u, 1803878400u, 1202585600u, 633470976u, 289931264u, 150339584u, 107347968u, 107347968u, 150339584u, 193265664u, 204013568u, 236191744u, 311361536u, 397279232u, 526128906u, 257687552u, 161087488u, 96665600u, 1170341888u, 1309936189u, 1277755392u, 1224019149u, 1159598571u, 547618816u, 150339584u, 42926080u, 21495808u, 42935255u, 53673984u, 64421888u, 64421888u, 85917696u, 139591680u, 730136576u, 955651195u, 805306368u, 418775040u, 246939648u, 665714688u, 708640768u, 654966784u, 826736640u, 1245515612u, 740887757u, 204013568u, 118095872u, 85917696u, 42926080u, 0u, 0u, 42935255u, 64421888u, 214761472u, 633470976u, 1030750208u, 1213333504u, 794558464u, 536870912u, 322109440u, 386531328u, 429522944u, 880476160u, 1750204416u, 1685728788u, 1009331732u, 901914952u, 644223467u, 150339584u, 0u, 10751181u, 0u, 85917696u, 246939648u, 665714688u, 1170341888u, 1363607552u, 1116667904u, 794558464u, 236191744u, 633470976u, 1009319936u, 1438777344u, 1857552384u, 2437349376u, 2362179584u, 1782392422u, 740887757u, 107347968u, 0u, 0u, 10747904u, 96665600u, 268435456u, 687210496u, 1191837696u, 1460273152u, 1309933568u, 1073741824u, 279183360u, 1363607552u, 1277755392u, 1331429376u, 1256264171u, 1202593464u, 2125987840u, 912660890u, 128843776u, 10747904u, 0u, 0u, 21495808u, 96665600u, 289931264u, 665714688u, 1138163712u, 1556873216u, 1589116928u, 1406599168u, 193265664u, 343605248u, 558366720u, 1062993920u, 1148914237u, 1127420395u, 977076224u, 751632384u, 53673984u, 0u, 21497774u, 21495808u, 64421888u, 150339584u, 386531328u, 762314752u, 1224015872u, 1653538816u, 1911226368u, 1846804480u, 526123008u, 794558464u, 1041498112u, 1234772296u, 1159600538u, 1181089792u, 805306368u, 622788608u, 440205312u, 42926080u, 96665600u, 128843776u, 204013568u, 343605248u, 579796992u, 966328320u, 1395851264u, 1943470080u, 2287009792u, 2351431680u, 1116670525u, 1589127414u, 1707227873u, 1621314764u, 1331443794u, 1052255191u, 450953216u, 719388672u, 161087488u, 139591680u, 268435456u, 397279232u, 547618816u, 730136576u, 998572032u, 1352925184u, 1879048192u, 2383675392u, 2759458816u, 2856124416u, 2093744128u, 2512519168u, 2534014976u, 2040080630u, 1567636848u, 633473597u, 96665600u, 32243712u, 128843776u, 332857344u, 601292800u, 869728256u, 1095172096u, 1256259584u, 1471021056u, 1889730560u, 2372927488u, 2823880704u, 3006477107u, 3006488248u, 2995726582u, 2995745587u, 2984976056u, 2501771264u, 1567636193u, 569049088u, 107347968u, 85917696u, 225509376u, 536870912u, 944898048u, 1320681472u, 1599864832u, 1739456512u, 2007891968u, 2383675392u, 2823880704u, 3006477107u, 3006505287u, 3006514462u, 3038707711u, 3038705745u, 3006483005u, 2576941056u, 1739465032u, 826736640u, 343605248u, 214761472u, 289931264u, 601292800u, 1041498112u, 1417347072u, 1685716992u, 1879048192u, 2244083712u, 2566193152u, 3006464000u, 3006484971u, 3006504632u, 3006500700u);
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
uvec2 q = uvec2(ivec2(i_2));
x = ((q.x * 1597334677u) ^ (q.y * 3812015801u));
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
mat2x2 m_1 = mat2x2(vec2(1.6, 1.2), vec2(-1.2, 1.6));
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
p_2 = (m_1 * _e30);
float _e32 = a_1;
a_1 = (_e32 * 0.5);
}
}
float _e38 = v;
return _e38;
}
vec2 px(int i_4, int j) {
uint c_3 = PIC[((min(max(j, 0), 13) * 20) + min(max(i_4, 0), 19))];
return (vec2(float((c_3 >> 16u)), float((c_3 & 65535u))) / vec2(65535.0));
}
vec4 cw(float f_1) {
return vec4((f_1 * (-0.5 + (f_1 * (1.0 - (0.5 * f_1))))), (1.0 + ((f_1 * f_1) * (-2.5 + (1.5 * f_1)))), (f_1 * (0.5 + (f_1 * (2.0 - (1.5 * f_1))))), ((f_1 * f_1) * (-0.5 + (0.5 * f_1))));
}
vec2 pic(vec2 p_4) {
vec2 c = vec2(0.0);
int y = 0;
vec2 q_1 = (p_4 * vec2(19.0, 13.0));
vec2 b_2 = floor(q_1);
vec4 _e9 = cw((q_1.x - b_2.x));
vec4 _e13 = cw((q_1.y - b_2.y));
int i_7 = (int(b_2.x) - 1);
int j_2 = (int(b_2.y) - 1);
bool loop_init_1 = true;
while(true) {
if (!loop_init_1) {
int _e65 = y;
y = (_e65 + 1);
}
loop_init_1 = false;
int _e27 = y;
if ((_e27 < 4)) {
} else {
break;
}
{
vec2 _e30 = c;
int _e31 = y;
vec2 _e33 = px(i_7, (j_2 + _e31));
int _e38 = y;
vec2 _e40 = px((i_7 + 1), (j_2 + _e38));
int _e46 = y;
vec2 _e48 = px((i_7 + 2), (j_2 + _e46));
int _e54 = y;
vec2 _e56 = px((i_7 + 3), (j_2 + _e54));
int _e60 = y;
c = (_e30 + (((((_e33 * _e9.x) + (_e40 * _e9.y)) + (_e48 * _e9.z)) + (_e56 * _e9.w)) * _e13[_e60]));
}
}
vec2 _e67 = c;
return _e67;
}
vec3 tone(float v_1, float h_1) {
vec3 c_1 = vec3(0.0);
vec4 _e4 = _group_0_binding_0_fs.c1_;
vec4 _e8 = _group_0_binding_0_fs.c2_;
vec3 acc = mix(_e4.xyz, _e8.xyz, clamp(h_1, 0.0, 1.0));
vec3 a2_ = (acc * acc);
vec4 _e17 = _group_0_binding_0_fs.c0_;
c_1 = mix(_e17.xyz, (a2_ * min(0.9, (0.26 / max(dot(a2_, vec3(0.2126, 0.7152, 0.0722)), 0.001)))), clamp((v_1 / 0.35), 0.0, 1.0));
vec3 _e38 = c_1;
c_1 = mix(_e38, acc, clamp(((v_1 - 0.35) / 0.35), 0.0, 1.0));
vec3 _e47 = c_1;
vec4 _e50 = _group_0_binding_0_fs.ink;
return mix(_e47, _e50.xyz, clamp(((v_1 - 0.7) / 0.3), 0.0, 1.0));
}
vec2 cover(vec2 uv_1, float A) {
float _e5 = _group_0_binding_0_fs.f.x;
float _e11 = _group_0_binding_0_fs.bres.y;
float _e16 = _group_0_binding_0_fs.bres.x;
return ((uv_1 / vec2(_e5)) * min(1.0, ((A * _e11) / _e16)));
}
float grain(vec2 fc, float m) {
float _e2 = hl(fc);
float _e13 = hl((fc + vec2(5003.0, 1999.0)));
return (((_e2 - 0.5) * cos((m * 0.3))) + ((_e13 - 0.5) * sin((m * 0.3))));
}
vec2 arm(vec2 p_5, vec2 j_1, vec2 e, float hw, float bj, float be) {
float L = length((e - j_1));
vec2 u = ((e - j_1) / vec2(L));
vec2 q_2 = (p_5 - j_1);
float al = dot(q_2, u);
float dx = (abs((al - ((L - hw) * 0.5))) - ((L + hw) * 0.5));
float dy = (abs(dot(q_2, vec2(-(u.y), u.x))) - hw);
return vec2((length(max(vec2(dx, dy), vec2(0.0))) + min(max(dx, dy), 0.0)), mix(bj, be, smoothstep(0.1, 0.75, (al / L))));
}
vec2 uni(vec2 a_2, vec2 b_1) {
return ((a_2.x < b_1.x) ? a_2 : b_1);
}
float light(vec2 d, float hb, float sp, float hs) {
float c_4 = smoothstep(0.0, 1.0, clamp((0.5 - ((d.x + (sp * d.y)) / (2.0 * d.y))), 0.0, 1.0));
float h_2 = smoothstep(0.0, 1.0, clamp((0.5 - (d.x / (2.0 * hb))), 0.0, 1.0));
return max(c_4, (h_2 * hs));
}
vec2 rot(vec2 p_6, float a_3) {
return vec2(((p_6.x * cos(a_3)) - (p_6.y * sin(a_3))), ((p_6.x * sin(a_3)) + (p_6.y * cos(a_3))));
}
vec3 scene(vec2 uv_2, float t, vec2 fc_1) {
vec2 vh = vec2(0.0);
vec3 c_2 = vec3(0.0);
vec2 d_1 = vec2(0.0);
float k = 0.0;
int i_5 = 0;
float gd = 0.0;
int a_4 = 0;
int l = 0;
vec2 _e4 = cover(uv_2, 1.4411057);
float _e7 = _group_0_binding_0_fs.time;
float m_2 = (_e7 - 40.0);
float _e18 = fbm(((_e4 * 1.5) + vec2((m_2 * 0.16), (m_2 * 0.08))));
float _e31 = fbm(((_e4 * 1.5) + vec2((4.7 - (m_2 * 0.08)), (9.2 + (m_2 * 0.14)))));
vec2 fl = (vec2(_e18, _e31) - vec2(0.5));
vec2 F = (_e4 + ((fl * 0.14) * min((m_2 * 0.5), 1.0)));
vec2 _e52 = pic(vec2(((F.x / 1.4411057) + 0.5), (0.5 - F.y)));
vh = _e52;
float s = clamp(((_e4.x * _e4.y) * 6.0), -1.0, 1.0);
float _e63 = vh.x;
float _e72 = _group_0_binding_0_fs.bass;
float _e78 = _group_0_binding_0_fs.kick;
float _e83 = vh.x;
vh.x = (_e63 + (((((0.1 * sin((m_2 * 0.8))) * s) + (_e72 * 0.1)) + (_e78 * 0.04)) * smoothstep(0.4, 0.7, _e83)));
float _e90 = vh.x;
float _e92 = vh.y;
vec3 _e93 = tone(_e90, _e92);
c_2 = _e93;
float _e99 = hl((fc_1 + vec2(7.0, 3.0)));
float sp_1 = ((_e99 - 0.5) * 0.9);
float _e113 = _group_0_binding_0_fs.bass;
float br = ((1.0 + (0.3 * sin((m_2 * 0.7)))) + (_e113 * 0.2));
vec2 jb = vec2(-0.3696, -0.0481);
vec2 _e145 = rot(((_e4 - jb) - vec2((0.09 * sin((m_2 * 0.5))), (0.06 * sin((m_2 * 0.38))))), -(((0.24 * sin((m_2 * 0.45))) + (0.08 * sin((m_2 * 0.97))))));
vec2 pb = (_e145 + jb);
vec2 _e153 = arm(pb, jb, vec2(-0.5174, -0.3245), 0.0785, 0.0553, 0.0036);
d_1 = _e153;
vec2 _e155 = d_1;
vec2 _e162 = arm(pb, jb, vec2(-0.1605, -0.2596), 0.0561, 0.0553, 0.03);
vec2 _e163 = uni(_e155, _e162);
d_1 = _e163;
vec2 _e164 = d_1;
vec2 _e171 = arm(pb, jb, vec2(-0.646, -0.0168), 0.0312, 0.0553, 0.0733);
vec2 _e172 = uni(_e164, _e171);
d_1 = _e172;
float _e174 = d_1.x;
float _e176 = d_1.y;
float _e182 = light(vec2(_e174, (_e176 * br)), (0.1262 * br), sp_1, 0.087);
k = _e182;
vec2 js = vec2(0.4838, 0.2524);
vec2 _e212 = rot(((_e4 - js) - vec2((0.07 * sin((m_2 * 0.6))), (0.05 * sin((m_2 * 0.47))))), -(((0.5 * sin((m_2 * 0.55))) + (0.14 * sin((m_2 * 1.15))))));
vec2 ps = (_e212 + js);
vec2 _e220 = arm(ps, js, vec2(0.4645, 0.3413), 0.0188, 0.0337, 0.0036);
d_1 = _e220;
vec2 _e221 = d_1;
vec2 _e228 = arm(ps, js, vec2(0.5655, 0.3029), 0.0196, 0.0337, 0.0042);
vec2 _e229 = uni(_e221, _e228);
d_1 = _e229;
vec2 _e230 = d_1;
vec2 _e237 = arm(ps, js, vec2(0.5126, 0.2163), 0.0288, 0.0337, 0.0469);
vec2 _e238 = uni(_e230, _e237);
d_1 = _e238;
float _e239 = k;
float _e241 = d_1.x;
float _e243 = d_1.y;
float _e249 = light(vec2(_e241, (_e243 * br)), (0.018 * br), sp_1, 0.087);
k = max(_e239, _e249);
vec3 _e251 = c_2;
float _e254 = _group_0_binding_0_fs.bass;
float _e261 = _group_0_binding_0_fs.kick;
vec3 _e266 = tone(((0.7 + (_e254 * 0.12)) + (_e261 * 0.05)), 0.23);
float _e267 = k;
c_2 = mix(_e251, _e266, _e267);
float _e281 = n((((F * 3.2) + vec2((m_2 * 0.05), (-(m_2) * 0.04))) + (fl * 1.5)));
float hv = (1.0 - abs(((2.0 * _e281) - 1.0)));
float _e298 = n(((F * 6.1) + vec2((-(m_2) * 0.07), (m_2 * 0.05))));
float hv2_ = (1.0 - abs(((2.0 * _e298) - 1.0)));
vec3 _e306 = c_2;
vec3 _e315 = tone(0.62, (0.5 + (0.5 * sin((m_2 * 0.2)))));
float _e328 = _group_0_binding_0_fs.mid;
float _e335 = _group_0_binding_0_fs.kick;
float _e341 = vh.x;
c_2 = (_e306 + (((_e315 * ((pow(hv, 10.0) * 0.4) + (pow(hv2_, 16.0) * 0.18))) * ((0.6 + (_e328 * 0.5)) + (_e335 * 0.4))) * smoothstep(0.15, 0.5, _e341)));
bool loop_init_2 = true;
while(true) {
if (!loop_init_2) {
int _e489 = i_5;
i_5 = (_e489 + 1);
}
loop_init_2 = false;
int _e349 = i_5;
if ((_e349 < 5)) {
} else {
break;
}
{
int _e352 = i_5;
float fi = float(_e352);
float z = (0.35 + (fi * 0.13));
vec2 ce = vec2(((sin(((m_2 * (0.05 + (fi * 0.013))) + (fi * 2.4))) * 0.7) * 1.4411057), (sin(((m_2 * (0.043 + (fi * 0.011))) + (fi * 1.7))) * 0.4));
int _e388 = i_5;
vec2 _e398 = rot((_e4 - ce), (((m_2 * (0.12 + (fi * 0.05))) * (((_e388 % 2) == 0) ? -1.0 : 1.0)) + fi));
vec2 gp = (_e398 / vec2(z));
gd = 9.0;
a_4 = 0;
bool loop_init_3 = true;
while(true) {
if (!loop_init_3) {
int _e429 = a_4;
a_4 = (_e429 + 1);
}
loop_init_3 = false;
int _e405 = a_4;
if ((_e405 < 3)) {
} else {
break;
}
{
int _e411 = a_4;
vec2 _e418 = rot(vec2(1.0, 0.0), ((float(_e411) * 2.0944) + (fi * 0.3)));
float _e419 = gd;
gd = min(_e419, length((gp - (_e418 * clamp(dot(gp, _e418), 0.0, 0.09)))));
}
}
float gs = (0.018 + (0.02 * (0.5 + (0.5 * sin(((m_2 * 0.6) + (fi * 1.9)))))));
vec3 _e445 = c_2;
float _e448 = _group_0_binding_0_fs.kick;
vec3 _e456 = tone((0.66 + (_e448 * 0.08)), fract((fi * 0.37)));
float _e457 = gd;
float _e459 = gd;
float _e464 = gd;
float _e481 = _group_0_binding_0_fs.bass;
c_2 = (_e445 + (((_e456 * (exp(((-(_e457) * _e459) / (gs * gs))) + (exp((-(_e464) / (gs * 4.0))) * 0.25))) * (0.5 - (fi * 0.07))) * (1.0 + (_e481 * 0.5))));
}
}
bool loop_init_4 = true;
while(true) {
if (!loop_init_4) {
int _e617 = l;
l = (_e617 + 1);
}
loop_init_4 = false;
int _e493 = l;
if ((_e493 < 3)) {
} else {
break;
}
{
int _e496 = l;
float fl2_ = float(_e496);
float sc = (7.0 + (fl2_ * 6.0));
vec2 sp2_ = ((_e4 * sc) + vec2(((fl2_ * 17.3) + (m_2 * 0.05)), (((-(m_2) * (0.12 - (fl2_ * 0.03))) * sc) * 0.1)));
vec2 ci = floor(sp2_);
float _e527 = hl((ci + vec2((fl2_ * 91.0))));
float _e536 = hl(((ci + vec2(31.0, 7.0)) + vec2((fl2_ * 91.0))));
vec2 pp = ((ci + vec2(0.2)) + (0.6 * vec2(_e527, _e536)));
float dd = (length((sp2_ - pp)) * (1.2 + (fl2_ * 0.5)));
float _e554 = hl(((ci + vec2(13.0, 59.0)) + vec2(fl2_)));
float on = step(0.55, _e554);
float _e557 = hl(ci);
float _e566 = hl((ci + vec2(3.0)));
float _e572 = _group_0_binding_0_fs.high;
float tw = (0.5 + (0.5 * sin((((m_2 * (1.0 + (_e557 * 2.0))) + (_e566 * 6.28)) + (_e572 * 3.0)))));
vec3 _e581 = c_2;
float _e586 = hl((ci + vec2(5.0)));
vec3 _e587 = tone(0.78, _e586);
float _e603 = _group_0_binding_0_fs.high;
float _e610 = _group_0_binding_0_fs.kick;
c_2 = (_e581 + (((((_e587 * on) * tw) * exp(((-(dd) * dd) * 140.0))) * (0.55 - (fl2_ * 0.12))) * ((1.0 + (_e603 * 0.8)) + (_e610 * 0.3))));
}
}
vec3 _e619 = c_2;
float _e622 = _group_0_binding_0_fs.bass;
float _e628 = grain(fc_1, m_2);
return ((_e619 * (1.0 + (_e622 * 0.1))) + vec3((_e628 * 0.14)));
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
vec2 fc_2 = ((i_1.pos.xy + (0.5 * (_e8 - _e11))) + (vec2(_e18, _e21) * _e26));
float _e38 = _group_0_binding_0_fs.f.x;
uv = (((fc_2 - (0.5 * R)) / vec2(R.y)) * _e38);
vec2 _e41 = uv;
float _e44 = _group_0_binding_0_fs.bass;
uv = (_e41 * (1.0 - (_e44 * 0.05)));
vec2 _e50 = uv;
float _e53 = _group_0_binding_0_fs.time;
vec3 _e56 = scene(_e50, (_e53 * 0.05), fc_2);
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
float _e102 = h((fc_2 + vec2((fract((_e94 * 7.0)) * 91.0))));
float _e107 = _group_0_binding_0_fs.dither;
col = (_e91 + vec3(((_e102 - 0.5) * _e107)));
vec3 _e111 = col;
_fs2p_location0 = vec4(_e111, 1.0);
return;
}
