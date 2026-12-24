// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Redline's race, after its scene is drawn (as the page's composer: three.js r186's UnrealBloomPass, the page's lens,
// OutputPass): the brightest light picked out at half size, blurred five times over (each half the size of the last,
// wider), summed back over the picture, with the wet road's mirror of the cars and the buildings; then the lens — a
// motion blur from the camera's own motion, colour fringes, a vignette, grain, a white flash — ACES and the screen's
// colours, and the page's darkening behind the lyrics over it all.

struct U {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    d: vec4<f32>,
    m: mat4x4<f32>,
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var lin: sampler;
@group(0) @binding(2) var t0: texture_2d<f32>;
@group(0) @binding(3) var t1: texture_2d<f32>;
@group(0) @binding(4) var t2: texture_2d<f32>;
@group(0) @binding(5) var t3: texture_2d<f32>;
@group(0) @binding(6) var t4: texture_2d<f32>;
@group(0) @binding(7) var t5: texture_2d<f32>;
@group(0) @binding(8) var t6: texture_2d<f32>; // (beside the scene: how smooth a wet surface is, and whether it's a car)

struct VO {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> VO {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: VO;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}
fn at(t: texture_2d<f32>, uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(t, lin, uv, 0.0).rgb;
}

// the light bright enough to glow (a: its threshold and how soft its edge)
@fragment fn fs_bright(i: VO) -> @location(0) vec4<f32> {
    let t = textureSampleLevel(t0, lin, i.uv, 0.0);
    let v = dot(t.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    return mix(vec4<f32>(0.0), t, smoothstep(u.a.x, u.a.x + u.a.y, v));
}

// one way of a blur (a: a texel, which way; b.x: its kernel's radius): three's taps, two at a time where they meet
fn coef(x: f32, s: f32) -> f32 {
    return 0.39894 * exp(-0.5 * x * x / (s * s)) / s;
}
@fragment fn fs_blur(i: VO) -> @location(0) vec4<f32> {
    let r = i32(u.b.x);
    let s = u.b.x / 3.0;
    let dir = u.a.xy * u.a.zw;
    var sum = at(t0, i.uv) * coef(0.0, s);
    for (var k = 1; k < r; k += 2) {
        let wa = coef(f32(k), s);
        let wb = select(0.0, coef(f32(k + 1), s), k + 1 < r);
        let w = wa + wb;
        let off = dir * ((f32(k) * wa + f32(k + 1) * wb) / w);
        sum += (at(t0, i.uv + off) + at(t0, i.uv - off)) * w;
    }
    return vec4<f32>(sum, 1.0);
}

// how far ahead of the camera a pixel is (m): the scene's alpha (race.wgsl's px), a pixel's own, never blended with its
// neighbours'
fn ahead(t: texture_2d<f32>, uv: vec2<f32>) -> f32 {
    let d = vec2<f32>(textureDimensions(t));
    return textureLoad(t, vec2<i32>(clamp(uv * d, vec2<f32>(0.0), d - 1.0)), 0).a;
}
// where a point of the view (its own axes: x right, y up, looking down -z) is on the picture (a.y / c.x: tan of half the
// view's height)
fn on_pic(q: vec3<f32>, tn: f32, asp: f32) -> vec2<f32> {
    let s = vec2<f32>(q.x / (-q.z * tn * asp), q.y / (-q.z * tn));
    return vec2<f32>(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
}
fn in_view(uv: vec2<f32>, z: f32, tn: f32, asp: f32) -> vec3<f32> {
    return vec3<f32>((uv.x * 2.0 - 1.0) * tn * asp * z, (1.0 - uv.y * 2.0) * tn * z, -z);
}

fn h2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

// the wet road's mirror of what's drawn over it — the cars, the buildings, the lit signs and strips: its reflected ray
// marched over the picture already drawn (the same steps for every pixel, each 45% longer than the last, out to some
// 300 m; then narrowed down on what it passed behind), what it meets drawn as wet asphalt shows it (stretched down the road, sharper and stronger in the
// puddles), by water's Fresnel and how smooth the water is there; fading out toward the picture's edges and where the
// ray runs out, where the road keeps the sky and the lamps it mirrors already. (a.y: tan of half the view's height;
// d.xyz: up, in the view's own axes)
fn mirror(uv: vec2<f32>, z: f32, wet: f32) -> vec3<f32> {
    let asp = f32(textureDimensions(t0).x) / f32(textureDimensions(t0).y);
    let tn = u.a.y;
    let p = in_view(uv, z, tn, asp);
    let v = normalize(p);
    let n = u.d.xyz;
    let r = reflect(v, n);
    let g = 1.0 - max(dot(-v, n), 0.0);
    let fr = (0.02 + 0.98 * g * g * g * g * g) * wet;
    if fr < 0.03 || r.z > 0.7 {
        return vec3<f32>(0.0); // (seen from above, wet asphalt mirrors next to nothing)
    }
    var t0_ = 0.0;
    var t1_ = 0.25;
    var hit = false;
    var huv = uv;
    var fade = 1.0;
    for (var k = 0; k < 20; k++) {
        let q = p + r * t1_;
        if q.z > -0.2 {
            break;
        }
        let s = on_pic(q, tn, asp);
        if any(s < vec2<f32>(0.0)) || any(s > vec2<f32>(1.0)) {
            break;
        }
        let zs = ahead(t0, s);
        let d = -q.z - zs;
        // (never the wet road itself, where it rises ahead or its camber turns up past the flat road's ray: a road
        // never mirrors its own lines and patches)
        if d > 0.0 && d < max((t1_ - t0_) * 1.5, 0.08 * zs) && textureSampleLevel(t6, lin, s, 0.0).r < 0.15 {
            hit = true;
            huv = s;
            fade = 1.0 - smoothstep(15.0, 19.0, f32(k));
            break;
        }
        t0_ = t1_;
        t1_ *= 1.45;
    }
    if !hit {
        return vec3<f32>(0.0);
    }
    // (narrowed down: where between the last two steps it went behind)
    var lo = t0_;
    var hi = t1_;
    for (var k = 0; k < 5; k++) {
        let mid = (lo + hi) * 0.5;
        let s = on_pic(p + r * mid, tn, asp);
        if -(p.z + r.z * mid) > ahead(t0, s) {
            hi = mid;
            huv = s;
        } else {
            lo = mid;
        }
    }
    let e = min(huv, 1.0 - huv);
    fade *= smoothstep(0.0, 0.06, min(e.x, e.y));
    // (wet asphalt's mirror runs down the road: three looks, each lower, closer together where it's smoother)
    let w = mix(0.014, 0.002, wet);
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
        c += min(at(t0, huv + vec2<f32>(0.0, w * f32(k))), vec3<f32>(2.5));
    }
    return c / 3.0 * fr * fade;
}

// the picture and its glow (a.x: the bloom's strength; b, c.x: each blur's share), the wet road's mirror where it's wet;
// what the lens reads after kept in the alpha
@fragment fn fs_comp(i: VO) -> @location(0) vec4<f32> {
    let g = u.b.x * at(t1, i.uv) + u.b.y * at(t2, i.uv) + u.b.z * at(t3, i.uv) + u.b.w * at(t4, i.uv) + u.c.x * at(t5, i.uv);
    let z = ahead(t0, i.uv);
    let wet = textureSampleLevel(t6, lin, i.uv, 0.0).r;
    var c = at(t0, i.uv) + 3.0 * u.a.x * g;
    if wet > 0.02 {
        c += mirror(i.uv, z, wet);
    }
    return vec4<f32>(c, z);
}

fn aces(c0: vec3<f32>) -> vec3<f32> {
    let im = mat3x3<f32>(vec3<f32>(0.59719, 0.07600, 0.02840), vec3<f32>(0.35458, 0.90834, 0.13383), vec3<f32>(0.04823, 0.01566, 0.83777));
    let om = mat3x3<f32>(vec3<f32>(1.60475, -0.10208, -0.00327), vec3<f32>(-0.53108, 1.10813, -0.07276), vec3<f32>(-0.07367, -0.00605, 1.07602));
    let c = im * (c0 / 0.6);
    let a = c * (c + 0.0245786) - 0.000090537;
    let b = c * (0.983729 * c + 0.4329510) + 0.238081;
    return clamp(om * (a / b), vec3<f32>(0.0), vec3<f32>(1.0));
}
fn srgb(c: vec3<f32>) -> vec3<f32> {
    return select(pow(c, vec3<f32>(0.41666)) * 1.055 - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

// the lens (a: -, fringes, vignette, the clock; b: grain, the flash, how far faded in; c.x: tan of half the view's height,
// c.y: how long the shutter's open over the time since the last frame; m: this view's axes to the last frame's picture),
// into the backdrop
@fragment fn fs_final(i: VO) -> @location(0) vec4<f32> {
    let c = i.uv - 0.5;
    let r = length(c);
    var col = at(t0, i.uv);
    // a motion blur from the camera's own motion: each pixel's place in the world (by how far it is) seen from the last
    // frame's camera — how far it moved on the picture, as long as the shutter's open, it's smeared along; the cars,
    // going with the camera, kept sharp and never smeared over what's behind them. (the taps start at a random offset
    // per pixel, so a long blur is a smooth streak with fine grain, never stepped copies)
    if u.c.y > 0.0 && textureSampleLevel(t6, lin, i.uv, 0.0).g < 0.5 {
        let dim = vec2<f32>(textureDimensions(t0));
        let pc = u.m * vec4<f32>(in_view(i.uv, ahead(t0, i.uv), u.c.x, dim.x / dim.y), 1.0);
        if pc.w > 0.05 {
            var vel = (i.uv - vec2<f32>(pc.x / pc.w * 0.5 + 0.5, 0.5 - pc.y / pc.w * 0.5)) * u.c.y;
            let l = length(vel);
            vel *= min(1.0, 0.08 / max(l, 1e-6));
            if l * dim.y > 0.5 {
                let j = h2(i.uv * 911.0 + u.a.w);
                var w = 1.0;
                for (var k = 1; k < 10; k++) {
                    let q = i.uv - vel * ((f32(k) - j) / 9.0 - 0.5);
                    let wk = select(1.0, 0.0, textureSampleLevel(t6, lin, q, 0.0).g > 0.5);
                    col += at(t0, q) * wk;
                    w += wk;
                }
                col /= w;
            }
        }
    }
    let kk = u.a.y * r * r * 4.0;
    col.r = mix(col.r, at(t0, 0.5 + c * (1.0 + kk)).r, 0.8);
    col.b = mix(col.b, at(t0, 0.5 + c * (1.0 - kk)).b, 0.8);
    col *= 1.0 - u.a.z * smoothstep(0.3, 0.95, r);
    col *= 1.0 + (h2(vec2<f32>(i.uv.x, 1.0 - i.uv.y) * 911.0 + u.a.w) - 0.5) * u.b.x;
    col = srgb(aces(col + u.b.y));
    // (.race::after: darker behind the lyrics, left of the middle, and toward the bottom)
    let a1 = 0.3 * max(0.0, 1.0 - length(vec2<f32>((i.uv.x - 0.35) / 0.7, (i.uv.y - 0.5) / 0.6)) / 0.75);
    let a2 = 0.5 * clamp((i.uv.y - 0.6) / 0.4, 0.0, 1.0);
    return vec4<f32>(col * (1.0 - a1) * (1.0 - a2), u.b.z);
}
