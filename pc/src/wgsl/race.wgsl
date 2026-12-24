// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Redline's race (race/race.js), drawn as three.js r186 draws the page's: the night sky; the scenery, each part in its
// own material (the road's asphalt shining where it's wet, the kerbs, the ground in the map's colours, the barriers, the
// catch fencing, the light strips, the buildings with their windows lit); the trees; the cars (their paint under a
// clear coat, reflecting the floodlights' panels and the theme's two colours); what glows (sprites and points), the
// light trails, the lights' reflections on the wet road and the cars' shadows. Lit by the moon, the sky, the six
// floodlights nearest the hero car and its headlights, as three's physical materials are; fogged.

struct Frame {
    vp: mat4x4<f32>,
    view: mat4x4<f32>,
    cam: vec4<f32>,   // (w: the clock)
    right: vec4<f32>, // (w: the light strips' strength)
    up: vec4<f32>,    // (w: their dashes' scroll)
    fwd: vec4<f32>,   // (w: tan of half the view's height)
    res: vec4<f32>,   // (the picture's width and height; a point's scale and the smoke's)
    lamps: array<vec4<f32>, 6>,
    beam_p: vec4<f32>, // (w: on)
    beam_d: vec4<f32>, // (from where it points back to the lamps)
    pal_a: vec4<f32>,
    pal_b: vec4<f32>,
    cover: vec4<f32>, // (the map's corner and size)
}
struct Piece {
    model: mat4x4<f32>,
    paint: vec4<f32>, // (a twin's colour; w: 1 for a twin)
    glow: vec4<f32>,  // (x: the tail lights' strength)
}
struct Mat {
    base: vec4<f32>,
    emis: vec4<f32>, // (w: the specular extension's strength)
    pbr: vec4<f32>,  // (metal, roughness, clear coat, its roughness)
    more: vec4<f32>, // (the normal map's scale, paint, a tail light, two-sided)
    tt: array<vec4<f32>, 4>,
    tr: array<vec4<f32>, 4>, // (each picture's turn, cos and sin; z: there is one)
}

@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var rep: sampler;
@group(0) @binding(2) var t_asphalt: texture_2d<f32>;
@group(0) @binding(3) var t_plain: texture_2d<f32>;
@group(0) @binding(4) var t_wet: texture_2d<f32>;
@group(0) @binding(5) var t_detail: texture_2d<f32>;
@group(0) @binding(6) var t_cover: texture_2d<f32>;
@group(0) @binding(7) var t_sign: texture_2d<f32>;
@group(0) @binding(8) var lin: sampler;
@group(0) @binding(9) var t_dfg: texture_2d<f32>;
@group(1) @binding(0) var<uniform> P: Piece;
@group(2) @binding(0) var<uniform> M: Mat;
@group(2) @binding(1) var t_col: texture_2d<f32>;
@group(2) @binding(2) var t_mr: texture_2d<f32>;
@group(2) @binding(3) var t_nrm: texture_2d<f32>;
@group(2) @binding(4) var t_emi: texture_2d<f32>;

const PI: f32 = 3.14159265;
const FOG_C: vec3<f32> = vec3<f32>(0.012, 0.013, 0.02);
const FOG_D: f32 = 0.0009;
const SKY: vec3<f32> = vec3<f32>(0.032, 0.04, 0.064); // (the hemisphere's: its colours at .2)
const GROUND: vec3<f32> = vec3<f32>(0.006, 0.005, 0.004);
const MOON_C: vec3<f32> = vec3<f32>(0.1925, 0.2275, 0.35);
const MOON_D: vec3<f32> = vec3<f32>(-0.399501, 0.799002, -0.449438);
const LAMP_C: vec3<f32> = vec3<f32>(5200.0, 4836.0, 4264.0);
const BEAM_C: vec3<f32> = vec3<f32>(2210.0, 2392.0, 2600.0);
const CONE: f32 = 0.913089; // (cos .42: the headlights' beam; and where its edge softens, penumbra .55)
const PEN: f32 = 0.982193;
const ENV_BASE: vec3<f32> = vec3<f32>(0.012, 0.012, 0.02);
const PANEL: vec3<f32> = vec3<f32>(9.0, 8.6, 8.0);

fn sat(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

// the floodlights' light in the night's damp air, along the view from the camera between t0 and t1 metres out: each
// lamp's glow summed over the ray in closed form (1 / distance squared, integrated: the angle that stretch spans seen
// from the lamp, over how near the ray passes it — the two arctangents' difference as one), so the air round every
// lamp hangs lit. mirror 1: the lamps mirrored in the level surface my high (what the wet road shows of that air)
const HAZE: f32 = 0.000025;
fn haze(d: vec3<f32>, t0: f32, t1: f32, mirror: f32, my: f32) -> f32 {
    var s = 0.0;
    for (var k = 0; k < 6; k++) {
        var p = F.lamps[k].xyz;
        p.y = mix(p.y, 2.0 * my - p.y, mirror);
        let l = p - F.cam.xyz;
        let s0 = dot(l, d);
        let h = sqrt(max(dot(l, l) - s0 * s0, 4.0));
        s += atan2((t1 - t0) * h, h * h + (t1 - s0) * (t0 - s0)) / h;
    }
    return s;
}
fn airglow(d: vec3<f32>, t: f32) -> vec3<f32> {
    return LAMP_C * HAZE * haze(d, 0.0, t, 0.0, 0.0);
}
// three's exponential fog, by how far ahead it is; and the lamps' glow in the air before it
fn fogged(c: vec3<f32>, wp: vec3<f32>) -> vec3<f32> {
    let z = dot(wp - F.cam.xyz, F.fwd.xyz);
    let v = wp - F.cam.xyz;
    let t = length(v);
    return fog_only(c, wp) + airglow(v / max(t, 1e-3), t);
}
// what's drawn of a solid pixel: its colour, and how far ahead of the camera it is in the alpha (what's see-through never
// writes that); beside it, how smooth its wet surface is (0: dry) and whether it's a car — what the wet road's mirror
// and the lens's motion blur read after (race-post.wgsl)
struct Px {
    @location(0) c: vec4<f32>,
    @location(1) x: vec4<f32>,
}
fn px(c: vec3<f32>, wp: vec3<f32>, wet: f32, a_car: f32) -> Px {
    return Px(vec4<f32>(c, dot(wp - F.cam.xyz, F.fwd.xyz)), vec4<f32>(wet, a_car, 0.0, 0.0));
}
// the fog alone, for what's added on top of the scene (its air already glows behind it)
fn fog_only(c: vec3<f32>, wp: vec3<f32>) -> vec3<f32> {
    let z = dot(wp - F.cam.xyz, F.fwd.xyz);
    return mix(c, FOG_C, 1.0 - exp(-FOG_D * FOG_D * z * z));
}

// ---- three's physical shading (lights_physical_pars_fragment, r186)
fn schlick(f0: vec3<f32>, f90: f32, vh: f32) -> vec3<f32> {
    let f = exp2((-5.55473 * vh - 6.98316) * vh);
    return f0 * (1.0 - f) + f90 * f;
}

fn ggx(l: vec3<f32>, v: vec3<f32>, n: vec3<f32>, f0: vec3<f32>, f90: f32, rough: f32) -> vec3<f32> {
    let r2 = rough * rough;
    let a2 = r2 * r2;
    let h = normalize(l + v);
    let nl = sat(dot(n, l));
    let nv = sat(dot(n, v));
    let nh = sat(dot(n, h));
    let gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv);
    let gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return schlick(f0, f90, sat(dot(v, h))) * (0.5 / max(gv + gl, 1e-6)) * (a2 / (PI * d * d));
}

fn att(d: f32, cut: f32) -> f32 {
    let q = d / cut;
    let q2 = q * q;
    let x = sat(1.0 - q2 * q2);
    return x * x / max(d * d, 0.01);
}

struct Sc {
    s: vec3<f32>,
    m: vec3<f32>,
}
fn scatter(fab: vec2<f32>, fr: vec3<f32>, f90: f32) -> Sc {
    let fss = fr * fab.x + f90 * fab.y;
    let ems = 1.0 - (fab.x + fab.y);
    let favg = fr + (1.0 - fr) * 0.047619;
    return Sc(fss, fss * favg / (1.0 - ems * favg) * ems);
}

// ---- what the cars' paint reflects (the page's: a dark room, 14 floodlight panels round the horizon, a ring of each of
// the theme's colours), as three's PMREM blurs it for a roughness: worked out here instead of looked up
fn erf(x: f32) -> f32 {
    let x2 = x * x;
    return sign(x) * sqrt(1.0 - exp(-x2 * (1.2732395 + 0.147 * x2) / (1.0 + 0.147 * x2)));
}
fn band(x: f32, h: f32, k: f32) -> f32 {
    return 0.5 * (erf((x + h) * k) - erf((x - h) * k));
}
fn blur_of(rough: f32) -> f32 {
    // (three's roughnessToMip, then each level's blur in radians, over the .03 it was made with)
    var mip: f32;
    if rough >= 0.8 {
        mip = (1.0 - rough) * 5.0 - 2.0;
    } else if rough >= 0.4 {
        mip = (0.8 - rough) * 7.5 - 1.0;
    } else if rough >= 0.305 {
        mip = (0.4 - rough) / 0.095 + 2.0;
    } else if rough >= 0.21 {
        mip = (0.305 - rough) / 0.095 + 3.0;
    } else {
        mip = -2.0 * log2(1.16 * rough);
    }
    var s: f32;
    if mip >= 4.0 {
        s = exp2(-min(mip, 8.0));
    } else {
        var tbl = array<f32, 7>(0.582, 0.526, 0.446, 0.35, 0.215, 0.125, 0.0625);
        let t = clamp(mip + 2.0, 0.0, 6.0);
        let k = u32(floor(t));
        s = mix(tbl[k], tbl[min(k + 1u, 6u)], t - floor(t));
    }
    return sqrt(s * s + 0.0009);
}
fn env(d: vec3<f32>, rough: f32) -> vec3<f32> {
    let s = blur_of(rough);
    let k = 1.0 / (s * 1.4142136);
    let el = asin(clamp(d.y, -1.0, 1.0));
    let az = atan2(d.z, d.x);
    let ce = cos(el);
    var c = ENV_BASE;
    // (the panels hang in three rows, 28, 37 and 46 m up, 80 m out, each 26 by 8: how high each row's seen and its
    // half height in radians — atan2(h, 80), atan(4 / its distance) — the same for every pixel, so written out; and
    // each row's band across the sky worked out once for its panels, nothing where it's out of reach)
    let ey = el - vec3<f32>(0.33667482, 0.43320017, 0.52183428);
    let hh = vec3<f32>(0.04715793, 0.04535024, 0.04331820);
    let reach = 4.0 * s;
    var by = vec3<f32>(0.0);
    for (var j = 0; j < 3; j++) {
        if abs(ey[j]) <= hh[j] + reach {
            by[j] = band(ey[j], hh[j], k);
        }
    }
    if by.x + by.y + by.z > 0.0 {
        for (var i = 0; i < 14; i++) {
            let j = i % 3;
            let hw = select(select(0.15219097, 0.14643369, j == 1), 0.13995135, j == 2); // (atan(13 / its distance))
            var da = az - f32(i) / 14.0 * 6.2831853;
            da -= 6.2831853 * round(da / 6.2831853);
            let x = da * ce;
            if by[j] == 0.0 || abs(x) > hw + reach {
                continue;
            }
            c += (PANEL - ENV_BASE) * band(x, hw, k) * by[j];
        }
    }
    c += (F.pal_a.rgb * 3.0 - ENV_BASE) * band(el - 0.04441, 0.01555, k);
    c += (F.pal_b.rgb * 3.0 - ENV_BASE) * band(el - 0.09967, 0.01555, k);
    return c;
}

// a surface: its colour, metal, roughness, the specular extension's strength, clear coat and its roughness, how much
// it reflects the room above (0: nothing), what it gives off
struct Surf {
    alb: vec3<f32>,
    metal: f32,
    rough: f32,
    spec: f32,
    cc: f32,
    ccr: f32,
    envk: f32,
    emis: vec3<f32>,
}

// n: its normal (the normal map's), ng: the surface's own (the clear coat's); gr: how fast the normal turns here
fn shade(m: Surf, n: vec3<f32>, ng: vec3<f32>, gr: f32, wp: vec3<f32>) -> vec3<f32> {
    let v = normalize(F.cam.xyz - wp);
    let rough = min(max(m.rough, 0.0525) + gr, 1.0);
    let diff = m.alb * (1.0 - m.metal);
    let spec = vec3<f32>(0.04 * m.spec);
    let f90 = mix(m.spec, 1.0, m.metal);
    let specb = mix(spec, m.alb, m.metal);
    let fab = textureSampleLevel(t_dfg, lin, vec2<f32>(rough, sat(dot(n, v))), 0.0).rg;
    let msc = 1.0 + specb * (1.0 / (fab.x + fab.y) - 1.0);
    let ccr = min(max(m.ccr, 0.0525) + gr, 1.0);
    var dd = vec3<f32>(0.0);
    var ds = vec3<f32>(0.0);
    var dc = vec3<f32>(0.0);
    // the moon, the six floodlights, the headlights
    for (var k = 0; k < 8; k++) {
        var l = MOON_D;
        var col = MOON_C;
        if k > 0 && k < 7 {
            let lv = F.lamps[k - 1].xyz - wp;
            let d = length(lv);
            l = lv / max(d, 1e-4);
            col = LAMP_C * att(d, 140.0);
        } else if k == 7 {
            let lv = F.beam_p.xyz - wp;
            let d = length(lv);
            l = lv / max(d, 1e-4);
            col = BEAM_C * F.beam_p.w * smoothstep(CONE, PEN, dot(l, F.beam_d.xyz)) * att(d, 150.0);
        }
        if col.r + col.g + col.b <= 0.0 {
            continue;
        }
        let irr = sat(dot(n, l)) * col;
        ds += irr * ggx(l, v, n, specb, f90, rough) * msc;
        dd += irr * diff / PI * (1.0 - schlick(spec, f90, sat(dot(v, normalize(l + v)))));
        if m.cc > 0.0 {
            dc += sat(dot(ng, l)) * col * ggx(l, v, ng, vec3<f32>(0.04), 1.0, ccr);
        }
    }
    // the sky's light; and what's reflected
    let sd = scatter(fab, spec, f90);
    var out = dd + ds + mix(GROUND, SKY, 0.5 * n.y + 0.5) * diff / PI * (1.0 - sd.s - sd.m);
    if m.envk > 0.0 {
        let cwi = env(n, 1.0) * m.envk;
        let rad = env(normalize(mix(reflect(-v, n), n, pow(rough, 4.0))), rough) * m.envk;
        let sm = scatter(fab, m.alb, f90);
        out += rad * mix(sd.s, sm.s, m.metal) + mix(sd.m, sm.m, m.metal) * cwi + diff * (1.0 - (sd.s + sd.m)) * cwi;
    }
    out += m.emis;
    if m.cc > 0.0 {
        let nvc = sat(dot(ng, v));
        var cci = vec3<f32>(0.0);
        if m.envk > 0.0 {
            let fc = textureSampleLevel(t_dfg, lin, vec2<f32>(ccr, nvc), 0.0).rg;
            cci = env(normalize(mix(reflect(-v, ng), ng, pow(ccr, 4.0))), ccr) * m.envk * (0.04 * fc.x + fc.y);
        }
        // the street lamps seen in the coat: each a small bright disc in its mirror, sliding over the panels as the
        // car goes by (its size by how far, blurred by the coat's roughness)
        let r = reflect(-v, ng);
        let fr = schlick(vec3<f32>(0.04), 1.0, nvc);
        for (var k = 0; k < 6; k++) {
            let lv = F.lamps[k].xyz - wp;
            let d = length(lv);
            let sz = 0.12 / max(d, 1.0) + ccr * 0.03;
            let a = dot(lv / max(d, 1e-4), r);
            cci += LAMP_C * 0.0007 * fr * smoothstep(cos(sz * 1.6), cos(sz * 0.4), a) * att(d, 140.0) * d * d / (1.0 + d * 0.02);
        }
        out = out * (1.0 - m.cc * fr) + (dc + cci) * m.cc;
    }
    return out;
}

// ---- the night sky: darkest overhead, a faint glow of towns along the horizon, stars, the moon
struct SO {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> SO {
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = 1.0 - f32(i & 2u) * 2.0;
    var o: SO;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}
fn h3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
}
// (smooth 3D value noise, 0…1)
fn vn3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(h3(i), h3(i + vec3<f32>(1.0, 0.0, 0.0)), f.x), mix(h3(i + vec3<f32>(0.0, 1.0, 0.0)), h3(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y);
    let b = mix(mix(h3(i + vec3<f32>(0.0, 0.0, 1.0)), h3(i + vec3<f32>(1.0, 0.0, 1.0)), f.x), mix(h3(i + vec3<f32>(0.0, 1.0, 1.0)), h3(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y);
    return mix(a, b, f.z);
}
// (the sky's own light by how high: the horizon's, darkening overhead, the towns' glow low along it)
const HOR: vec3<f32> = vec3<f32>(0.03, 0.028, 0.04);
fn heavens(y: f32) -> vec3<f32> {
    let glow = F.pal_a.rgb * 0.025 + vec3<f32>(0.05, 0.03, 0.02);
    return mix(HOR, vec3<f32>(0.002, 0.003, 0.009), pow(sat(y), 0.4)) + glow * exp(-y * 9.0);
}
@fragment fn fs_sky(i: SO) -> Px {
    let t = F.fwd.w;
    let d = normalize(F.fwd.xyz + F.right.xyz * (i.ndc.x * t * F.res.x / F.res.y) + F.up.xyz * (i.ndc.y * t));
    if d.y < 0.0 {
        return Px(vec4<f32>(HOR * 0.5 + airglow(d, 900.0), 8192.0), vec4<f32>(0.0));
    }
    let y = d.y;
    var c = heavens(y);
    let q = floor(d * 380.0);
    c += step(0.9982, h3(q)) * smoothstep(0.04, 0.35, y) * vec3<f32>(1.6, 1.7, 2.0) * (0.4 + h3(q + 1.0));
    let m = dot(d, MOON_D);
    c += vec3<f32>(2.4, 2.4, 2.2) * smoothstep(0.99965, 0.9998, m) + vec3<f32>(0.05, 0.06, 0.09) * pow(max(m, 0.0), 300.0);
    return Px(vec4<f32>(c + airglow(d, 900.0), 8192.0), vec4<f32>(0.0));
}

// ---- the scenery
struct WO {
    @builtin(position) @invariant pos: vec4<f32>, // (the same depth in the first pass and the shaded one)
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) c: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) ms: vec2<f32>, // (its material; a building's windows' seed)
}
@vertex fn vs_world(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) m: f32, @location(5) s: f32) -> WO {
    var o: WO;
    o.pos = F.vp * vec4<f32>(p, 1.0);
    o.wp = p;
    o.n = n;
    o.c = c;
    o.uv = uv;
    o.ms = vec2<f32>(m, s);
    return o;
}
// (the scenery's first pass: how near, no colour)
@fragment fn fs_depth() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
// a tree: its shape where it stands, turned and sized, tinted by the light there
@vertex fn vs_tree(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32>, @location(6) at: vec4<f32>, @location(7) sz: vec4<f32>, @location(8) tint: vec4<f32>) -> WO {
    let cy = cos(at.w);
    let sy = sin(at.w);
    let q = p * sz.xyz;
    let w = vec3<f32>(cy * q.x + sy * q.z, q.y, -sy * q.x + cy * q.z) + at.xyz;
    let nn = n / sz.xyz;
    var o: WO;
    o.pos = F.vp * vec4<f32>(w, 1.0);
    o.wp = w;
    o.n = vec3<f32>(cy * nn.x + sy * nn.z, nn.y, -sy * nn.x + cy * nn.z);
    o.c = c * tint.rgb;
    o.uv = vec2<f32>(0.0);
    o.ms = vec2<f32>(16.0, -1.0);
    return o;
}

// (how much of [0, x] is red on a kerb: its top half; lit on a strip: from .38 up)
fn stripe(x: f32) -> f32 {
    return floor(x) * 0.5 + max(fract(x) - 0.5, 0.0);
}
fn dash(x: f32) -> f32 {
    return floor(x) * 0.62 + max(fract(x) - 0.38, 0.0);
}
fn hsh(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
// a building's windows: a grid on its walls (2.9 m by 3.3 m), a third lit warm, a few cool
fn windows(i: WO) -> vec3<f32> {
    let s = i.ms.y;
    if s < 0.0 || 1.0 - abs(i.n.y) <= 0.5 || i.uv.y <= 1.2 {
        return vec3<f32>(0.0);
    }
    let g = vec2<f32>(i.uv.x / 2.9, (i.uv.y - 0.4) / 3.3);
    let cell = floor(g);
    let f = fract(g);
    let win = step(0.2, f.x) * step(f.x, 0.8) * step(0.28, f.y) * step(f.y, 0.82);
    let r = hsh(cell + s);
    return win * step(0.66, r) * mix(vec3<f32>(1.0, 0.72, 0.42), vec3<f32>(0.7, 0.85, 1.0), step(0.92, r)) * (0.5 + hsh(cell + s + 7.0) * 1.1);
}

// (what's measured across neighbouring pixels: worked out first, for every part alike)
struct Near {
    n: vec3<f32>,
    gr: f32,
    ux: vec2<f32>,
    uy: vec2<f32>,
    gx: vec2<f32>,
    gy: vec2<f32>,
    fv: f32,
}
fn near(i: WO, front: bool) -> Near {
    let n = normalize(i.n) * select(-1.0, 1.0, front);
    let nv = (F.view * vec4<f32>(n, 0.0)).xyz;
    let dn = max(abs(dpdx(nv)), abs(dpdy(nv)));
    let ux = dpdx(i.uv);
    let uy = dpdy(i.uv);
    return Near(n, max(max(dn.x, dn.y), dn.z), ux, uy, dpdx(i.wp.xz), dpdy(i.wp.xz), max(abs(ux.y) + abs(uy.y), 1.0 / 64.0));
}

// the street lamps mirrored in the wet road: each a long streak running from under its mirror image toward the camera,
// narrow across, sharper where the road holds a puddle (smooth), wavering a little as the road rushes by (less far off,
// where a pixel spans more road); a lamp fades out with distance before it leaves the six, and the road mirrors only
// when seen at a glance (wet asphalt barely mirrors seen from above)
fn mirrored(wp: vec3<f32>, rough: f32) -> vec3<f32> {
    let dv = normalize(wp - F.cam.xyz);
    let wob = (vn3(vec3<f32>(wp.x * 3.0, F.cam.w * 9.0, wp.z * 0.7)) - 0.5) * 0.004 / (1.0 + length(wp - F.cam.xyz) * 0.02);
    var s = vec3<f32>(0.0);
    for (var k = 0; k < 6; k++) {
        let l = F.lamps[k].xyz;
        let ml = vec3<f32>(l.x, 2.0 * wp.y - l.y, l.z) - F.cam.xyz;
        let dc = length(ml);
        let g = dv - ml / dc;
        let x = dot(g, F.right.xyz) + wob;
        let y = dot(g, F.up.xyz);
        let wx = 0.0015 + 0.01 * rough + 0.15 / dc;
        let wy = select(0.04, 0.16 + 0.3 * rough, y < 0.0);
        let f = sat(1.0 - pow(dc / 170.0, 4.0));
        s += LAMP_C * 0.0009 * (1.2 - rough) * exp(-x * x / (wx * wx) - y * y / (wy * wy)) * f * f / (1.0 + dc * 0.03);
    }
    return s * pow(1.0 - sat(-dv.y), 3.0);
}
// and the night above it seen in the water on the road, as in a dark mirror: the lamps' glow hanging in the damp air
// (each a soft pillar of light down the road under it) and the sky's glow low along the horizon, by water's Fresnel
// (barely seen from above, strongly at a glance), dimmer as the water film breaks up (rough)
fn sheen(wp: vec3<f32>, rough: f32) -> vec3<f32> {
    let v = wp - F.cam.xyz;
    let t = length(v);
    let d = v / max(t, 1e-3);
    let g = 1.0 - sat(-d.y);
    let fr = 0.02 + 0.98 * g * g * g * g * g;
    let air = LAMP_C * HAZE * haze(d, t, t + 600.0, 1.0, wp.y);
    return (air + heavens(max(-d.y, 0.0)) * 0.6) * fr * (1.0 - rough); // (a surface above the eye: the horizon's own)
}

@fragment fn fs_world(i: WO, @builtin(front_facing) front: bool) -> Px {
    let e = near(i, front);
    var m = Surf(vec3<f32>(1.0), 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, vec3<f32>(0.0));
    var wet = false; // (the road, the streets, the kerbs and the paint on the road: soaked, the lamps mirrored in them)
    switch u32(i.ms.x + 0.5) {
        case 0u: {
            // the road: its asphalt (rubber on the racing lines, white edges), shining where it's wet
            m.alb = textureSampleGrad(t_asphalt, rep, i.uv, e.ux, e.uy).rgb * i.c;
            let w = vec2<f32>(1.0, 0.125);
            m.rough = textureSampleGrad(t_wet, rep, i.uv * w, e.ux * w, e.uy * w).g;
            m.alb *= 0.25 + 0.35 * m.rough; // (soaked: dark, darkest and smoothest where it's wettest)
            m.rough *= 0.45;
            // (a few puddles: patches of standing water, black and near-mirror smooth)
            let pd = smoothstep(0.66, 0.72, vn3(vec3<f32>(i.wp.x * 0.11, 0.5, i.wp.z * 0.11)));
            m.rough = mix(m.rough, 0.02, pd);
            m.alb *= 1.0 - 0.6 * pd;
            m.spec = 0.15; // (the lamps' own shine kept soft: their mirror is the streak below)
            m.envk = 0.07;
            wet = true;
        }
        case 1u: {
            m.alb = textureSampleGrad(t_plain, rep, i.uv, e.ux, e.uy).rgb * i.c; // (a street)
            m.rough = 0.8 * 0.7;
            wet = true;
        }
        case 2u: {
            // a kerb: red and white, 1.5 m each
            let red = (stripe(i.uv.y + e.fv * 0.5) - stripe(i.uv.y - e.fv * 0.5)) / e.fv;
            m.alb = mix(vec3<f32>(0.6867), vec3<f32>(0.552, 0.007, 0.0116), red) * i.c;
            m.rough = 0.5 * 0.7;
            wet = true;
        }
        case 3u: {
            // the ground: the map's colours (what covers it), a fine texture repeating over them
            let cuv = (i.wp.xz - F.cover.xy) / F.cover.zw;
            m.alb = textureSampleGrad(t_cover, lin, cuv, e.gx / F.cover.zw, e.gy / F.cover.zw).rgb;
            let a = textureSampleGrad(t_detail, rep, i.wp.xz / 3.0, e.gx / 3.0, e.gy / 3.0).r;
            let b = textureSampleGrad(t_detail, rep, i.wp.xz / 17.0 + 0.37, e.gx / 17.0, e.gy / 17.0).r;
            m.alb *= (0.45 + 1.1 * a * b) * i.c;
            m.rough = 0.6 + 0.3 * a; // (dew: a soft sheen under the floodlights, broken up by the grass)
        }
        case 4u: {
            m.alb = vec3<f32>(0.5, 0.52, 0.56); // (a guardrail)
            m.rough = 0.32;
            m.metal = 0.75;
        }
        case 5u: {
            m.alb = vec3<f32>(0.4, 0.4, 0.39); // (concrete)
            m.rough = 0.9;
        }
        case 6u: {
            m.alb = vec3<f32>(0.02); // (tyres)
            m.rough = 0.9;
        }
        case 8u, 9u: {
            // a light strip: the theme's colour, dashed, the dashes running along it
            let x = i.uv.y + F.up.w;
            let lit = (dash(x + e.fv * 0.5) - dash(x - e.fv * 0.5)) / e.fv;
            return px(select(F.pal_b.rgb, F.pal_a.rgb, u32(i.ms.x + 0.5) == 8u) * F.right.w * lit, i.wp, 0.0, 0.0);
        }
        case 10u: {
            m.alb = vec3<f32>(0.05, 0.05, 0.06); // (the stands)
            m.rough = 0.8;
        }
        case 11u: {
            m.alb = vec3<f32>(0.25, 0.25, 0.27); // (the poles)
            m.rough = 0.6;
            m.metal = 0.6;
        }
        case 12u: {
            return px(fogged(vec3<f32>(7.0, 6.6, 5.8), i.wp), i.wp, 0.0, 0.0); // (a floodlight's lamps)
        }
        case 13u: {
            m.alb = i.c; // (a building: its tone, lit as the floodlights light it; its windows)
            m.rough = 0.85;
            m.emis = windows(i);
        }
        case 14u: {
            return px(fogged(textureSampleGrad(t_sign, lin, i.uv, e.ux, e.uy).rgb * i.c, i.wp), i.wp, 0.0, 0.0); // (the gantry's sign)
        }
        case 15u: {
            m.alb = vec3<f32>(0.8); // (the start line, the grid's boxes)
            m.rough = 0.6 * 0.7;
            wet = true;
        }
        default: {
            // the trees: dark needles in clumps (two sizes of 3D noise over them), darker inside and underneath
            let q = i.wp * 1.6;
            let nz = vn3(q) * 0.6 + vn3(q * 2.7 + 3.1) * 0.4;
            m.alb = i.c * vec3<f32>(0.55, 0.72, 0.6) * (0.3 + 1.0 * nz * nz) * (0.55 + 0.45 * sat(e.n.y * 0.5 + 0.6));
            m.rough = 0.9;
        }
    }
    var c = shade(m, e.n, e.n, e.gr, i.wp);
    if wet {
        c += mirrored(i.wp, m.rough) + sheen(i.wp, m.rough);
    }
    return px(fogged(c, i.wp), i.wp, select(0.0, 1.0 - m.rough, wet), 0.0);
}

// the catch fencing: a diamond mesh (two diagonals 3 px wide on the page's 64 px square, a bar 3 px along its top), the
// rest seen through
@fragment fn fs_fence(i: WO, @builtin(front_facing) front: bool) -> Px {
    let e = near(i, front);
    let f1 = max(fwidth(i.uv.x - i.uv.y), 1e-5);
    let f2 = max(fwidth(i.uv.x + i.uv.y), 1e-5);
    let fb = max(fwidth(i.uv.y), 1e-5);
    let u = fract(i.uv);
    let a1 = sat((0.0331 - abs(u.x - u.y)) / f1 + 0.5);
    let a2 = sat((0.0331 - abs(u.x + u.y - 1.0)) / f2 + 0.5);
    let a3 = sat((u.y - 61.0 / 64.0) / fb + 0.5);
    if max(max(a1, a2), a3) < 0.5 {
        discard;
    }
    let m = Surf(vec3<f32>(0.45, 0.46, 0.48), 0.6, 0.5, 1.0, 0.0, 0.0, 0.0, vec3<f32>(0.0));
    return px(fogged(shade(m, e.n, e.n, e.gr, i.wp), i.wp), i.wp, 0.0, 0.0);
}

// ---- the cars: a body or a wheel, in one of its materials
struct CO {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
}
@vertex fn vs_car(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>) -> CO {
    var o: CO;
    let w = P.model * vec4<f32>(p, 1.0);
    o.pos = F.vp * w;
    o.wp = w.xyz;
    o.n = (P.model * vec4<f32>(n, 0.0)).xyz;
    o.uv = uv;
    return o;
}
// (a picture's place, moved as the model says: KHR_texture_transform)
fn uvt(k: u32, uv: vec2<f32>) -> vec2<f32> {
    let t = M.tt[k];
    let r = M.tr[k];
    return vec2<f32>(t.z * (r.x * uv.x + r.y * uv.y) + t.x, t.w * (-r.y * uv.x + r.x * uv.y) + t.y);
}
fn car(i: CO, front: bool) -> vec4<f32> {
    let face = select(-1.0, 1.0, front);
    let n0 = normalize(i.n) * face;
    let nv = (F.view * vec4<f32>(n0, 0.0)).xyz;
    let dn = max(abs(dpdx(nv)), abs(dpdy(nv)));
    let gr = max(max(dn.x, dn.y), dn.z);
    let nuv = uvt(2u, i.uv);
    let q0 = dpdx(i.wp);
    let q1 = -dpdy(i.wp); // (the screen's down is up in three's measure)
    let st0 = dpdx(nuv);
    let st1 = -dpdy(nuv);
    let col = textureSample(t_col, rep, uvt(0u, i.uv));
    let mr = textureSample(t_mr, rep, uvt(1u, i.uv));
    let nm = textureSample(t_nrm, rep, nuv);
    let em = textureSample(t_emi, rep, uvt(3u, i.uv));
    var base = M.base * col;
    if M.more.y > 0.5 && P.paint.w > 0.5 {
        base = vec4<f32>(P.paint.rgb, M.base.a); // (a twin: its own colour, without the picture)
    }
    let hue = max(max(base.r, base.g), base.b) - min(min(base.r, base.g), base.b);
    if base.a < 0.999 && M.more.z < 0.5 && hue < 0.25 {
        base = vec4<f32>(base.rgb * 0.12 + vec3<f32>(0.003, 0.004, 0.006), max(base.a, 0.82)); // (glass: dark, tinted)
    }
    var n = n0;
    if M.tr[2].z > 0.5 {
        // its normal map, turned by a frame worked out from how the picture's place changes across the pixel (three's,
        // for a model without tangents: the map's y the other way)
        let mapn = (nm.xyz * 2.0 - 1.0) * vec3<f32>(M.more.x, -M.more.x, 1.0);
        let a = cross(q1, n0);
        let b = cross(n0, q0);
        let t = a * st0.x + b * st1.x;
        let bt = a * st0.y + b * st1.y;
        let det = max(dot(t, t), dot(bt, bt));
        let sc = select(0.0, inverseSqrt(det), det > 0.0) * face;
        n = normalize(t * sc * mapn.x + bt * sc * mapn.y + n0 * mapn.z);
    }
    var emis = M.emis.rgb;
    if M.more.z > 0.5 {
        emis = vec3<f32>(1.0, 0.04, 0.02) * P.glow.x * 2.2; // (a tail light: brighter braking)
    }
    let s = Surf(base.rgb, M.pbr.x * mr.b, M.pbr.y * mr.g, M.emis.w, M.pbr.z, M.pbr.w, 1.2, emis * em.rgb);
    return vec4<f32>(fogged(shade(s, n, n0, gr, i.wp), i.wp), base.a);
}
@fragment fn fs_car(i: CO, @builtin(front_facing) front: bool) -> Px {
    return px(car(i, front).rgb, i.wp, 0.0, 1.0);
}
@fragment fn fs_glass(i: CO, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return car(i, front);
}

// ---- what glows: a sprite (its size in metres, facing the camera), a point (its size by how far, as three's points),
// a puff of smoke; the page's glow texture (white, its alpha falling from the middle) or its smoke's
struct GO {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) c: vec4<f32>,
    @location(2) wp: vec3<f32>,
    @location(3) @interpolate(flat) k: vec2<f32>, // (its kind, fogged)
}
@vertex fn vs_glow(@builtin(vertex_index) vi: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) c: vec4<f32>) -> GO {
    var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    let k = q[vi];
    var clip: vec4<f32>;
    if a.w < 0.5 {
        clip = F.vp * vec4<f32>(a.xyz + F.right.xyz * (k.x * 0.5 * b.x) + F.up.xyz * (k.y * 0.5 * b.y), 1.0);
    } else {
        clip = F.vp * vec4<f32>(a.xyz, 1.0);
        let px = clamp(b.x * select(F.res.z, F.res.w, a.w > 1.5) / max(clip.w, 1e-3), 1.0, 1024.0);
        clip = vec4<f32>(clip.xy + k * px / F.res.xy * clip.w, clip.zw);
    }
    var o: GO;
    o.pos = clip;
    o.uv = k * 0.5 + 0.5;
    o.c = c;
    o.wp = a.xyz;
    o.k = vec2<f32>(a.w, b.z);
    return o;
}
// (the page's canvas gradients: glow 1, .55 at .18, .08 at .5, 0 at the edge; smoke .8, .35 at .5, 0; shadow .85, .5 at .6, 0)
fn glow_a(r: f32) -> f32 {
    if r < 0.18 {
        return mix(1.0, 0.55, r / 0.18);
    }
    if r < 0.5 {
        return mix(0.55, 0.08, (r - 0.18) / 0.32);
    }
    return mix(0.08, 0.0, min((r - 0.5) / 0.5, 1.0));
}
fn smoke_a(r: f32) -> f32 {
    if r < 0.5 {
        return mix(0.8, 0.35, r / 0.5);
    }
    return mix(0.35, 0.0, min((r - 0.5) / 0.5, 1.0));
}
fn shadow_a(r: f32) -> f32 {
    if r < 0.6 {
        return mix(0.85, 0.5, r / 0.6);
    }
    return mix(0.5, 0.0, min((r - 0.6) / 0.4, 1.0));
}
@fragment fn fs_glow(i: GO) -> @location(0) vec4<f32> {
    let r = length(i.uv * 2.0 - 1.0);
    let a = select(glow_a(r), smoke_a(r), i.k.x > 1.5) * i.c.a;
    var rgb = i.c.rgb;
    if i.k.y > 1.5 {
        rgb = fog_only(rgb, i.wp);
    } else if i.k.y > 0.5 {
        rgb = fogged(rgb, i.wp);
    }
    return vec4<f32>(rgb, a);
}

// ---- a light trail (a ribbon facing the camera, unfogged), a light's reflection on the wet road (long, fading from
// the light), a car's shadow
struct XO {
    @builtin(position) pos: vec4<f32>,
    @location(0) c: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) wp: vec3<f32>,
    @location(3) @interpolate(flat) k: f32,
}
@vertex fn vs_fx(@location(0) a: vec4<f32>, @location(1) c: vec4<f32>, @location(2) uv: vec2<f32>) -> XO {
    var o: XO;
    o.pos = F.vp * vec4<f32>(a.xyz, 1.0);
    o.c = c;
    o.uv = uv;
    o.wp = a.xyz;
    o.k = a.w;
    return o;
}
@fragment fn fs_fx(i: XO) -> @location(0) vec4<f32> {
    if i.k < 0.5 {
        // (a trail: a white-hot thread in the middle, its red glow falling off to the edges)
        let x = abs(i.uv.x - 0.5) * 2.0;
        let core = exp(-x * x * 18.0);
        return vec4<f32>(i.c.rgb * (1.0 + core * vec3<f32>(0.0, 6.0, 5.0)), exp(-x * x * 4.0) * 0.6 + core * 0.4);
    }
    if i.k < 1.5 {
        let a = exp(-pow((i.uv.x - 0.5) / 0.22, 2.0)) * pow(1.0 - sat(i.uv.y), 1.6);
        return vec4<f32>(fog_only(i.c.rgb, i.wp), a * i.c.a);
    }
    if i.k > 2.5 {
        // (a car's headlights on the road ahead: a soft pool widening away from it, brightest a few metres out)
        let a = exp(-pow((i.uv.x - 0.5) / 0.28, 2.0)) * smoothstep(0.0, 0.15, i.uv.y) * pow(1.0 - sat(i.uv.y), 1.4);
        return vec4<f32>(fog_only(i.c.rgb, i.wp), a * i.c.a);
    }
    return vec4<f32>(fogged(vec3<f32>(0.0), i.wp), shadow_a(length(i.uv * 2.0 - 1.0)) * i.c.a);
}
