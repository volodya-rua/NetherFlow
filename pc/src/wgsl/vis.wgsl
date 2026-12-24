// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The Visualiser (the page's visSource): every frame drawn over the last, which each look warps its own way, so what the
// music draws trails and folds back into itself — into one of two pictures that take turns — then fs_vc, a soft glow,
// onto the backdrop's picture. Its colours: the mood's.
// ta: the last frame · tb: the spectrum, 64 bands in a row, 40 Hz to 16 kHz spaced as we hear (bass first) · bass, mid,
// high: the low, middle and top of it · kick · time: its own clock, livelier as the music is.

// (the spectrum at x: 0 bass … 1 treble)
fn sp(x: f32) -> f32 { return textureSampleLevel(tb, smp, vec2f(clamp(x, 0., 1.) * .97 + .015, .5), 0.).r; }
// (the last frame, at q: centred, the short side 1 — past its edge, dark: never its edge smeared)
fn last(q: vec2f) -> vec3f {
  let R = g.bres;
  let t = q * min(R.x, R.y) / R + .5;
  return textureSampleLevel(ta, smp, vec2f(t.x, 1. - t.y), 0.).rgb * (1. - smoothstep(.485, .5, max(abs(t.x - .5), abs(t.y - .5))));
}
// Each look's work a frame — its dimming, ageing, turning, zooming, drifting and the light it adds — is done as much as
// the frame is long (g.vstep: in sixtieths of a second), so it moves at one pace at 30 Hz, 60 or 144.
// (k a frame at 60 Hz, as much again for this one; and the light added a frame, so much as gathers in it)
fn per(k: f32) -> f32 { return pow(k, g.vstep); }
fn gain(k: f32) -> f32 { return (1. - per(k)) / (1. - k); }
// (and dimmed — always to black: 8 bits never get there by × alone; as a pause stops it, less and less: it stands as it was)
fn fade(c: vec3f, k: f32) -> vec3f { return max(c * per(k) - max(1.5 * g.vstep, .6 * g.vgo) / 255., vec3f(0.)); }
fn rot(a: f32) -> mat2x2f { let c = cos(a); let s = sin(a); return mat2x2f(c, -s, s, c); }
// (the mood's two colours, low to high)
fn tint(x: f32) -> vec3f { return mix(g.c1.rgb, g.c2.rgb, smoothstep(.1, .9, x)); }
// (a line of light at distance d: sharp — the glow comes after)
fn line(d: f32, w: f32) -> f32 { return w * w / (d * d + w * w); }
// (light turning, as it trails, to the second colour)
fn age(c: vec3f, k: f32) -> vec3f { return mix(c, length(c) * normalize(g.c2.rgb + .02) * .8, 1. - per(1. - k)); }
// (the pixel from the middle, the short side 1, y up: a phone held upright has all of it across its width)
fn vuv(i: VO) -> vec2f { let R = g.bres; return (vec2f(i.pos.x, R.y - i.pos.y) - .5 * R) / min(R.x, R.y); }
// (Fold, Mirror and the others that fill the screen: larger by this on a tall one)
fn vsc() -> f32 { return min(g.bres.x, g.bres.y) / g.bres.y; }

// Fold: Fractal's own fold — threads of light — each turn of it bent by a band of the music (the bass the first), the
// whole of it breathing on the bass — fresh only in its heart, a core that swells on the bass; what it drew streams out
// from there to the edges, turning, and cools as it goes
@fragment fn fs_v0(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let T = g.time; let B = g.bass; let K = g.kick;
  var col = age(fade(last(rot((.006 + .012 * g.mid) * g.vstep) * uv * per(.972 - .04 * K)), .86), .06);
  let seg = 6.2832 / 6.;
  let rs = length(uv) * vsc();
  let a = abs(fmod(atan2(uv.y, uv.x) + T * .12, seg) - seg * .5);
  var z = vec2f(cos(a), sin(a)) * rs * (1.55 + .4 * B);
  var acc = 0.; var lm = 0.; var trap = 9.; var w = 0.;
  for (var k = 0; k < 8; k++) {
    let s = sp(f32(k) / 7.);
    z = abs(z) / max(dot(z, z), .03) - vec2f(.9 + .1 * s + .05 * sin(T * .7), .46 + .08 * sp(1. - f32(k) / 7.) + .05 * cos(T * .5));
    let m = length(z);
    acc += exp(-abs(m - lm) * 3.) * (.35 + s);
    w += .35 + s;
    trap = min(trap, abs(z.y));
    lm = m;
  }
  acc /= w;
  let core = 1. - smoothstep(.02, .45 + .2 * B + .1 * K, rs);
  col += (tint(acc) * pow(acc, 4.) * (.05 + .14 * B + .16 * K) + mix(g.c1.rgb, vec3f(1.), .5) * exp(-trap * 55.) * (.07 + .35 * g.high + .3 * K)) * core * gain(.86);
  return vec4f(col, 1.);
}

// Mirror: a kaleidoscope looking into itself — the last frame seen again a little larger, turned and folded eight ways,
// so it flowers outward — and the spectrum drawn in the kaleidoscope's own fold: petals of it (bass in the middle,
// treble at their tips), sixteen at once
@fragment fn fs_v1(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let T = g.time; let K = g.kick; let sc = vsc();
  let seg = 6.2832 / 8.;
  let fa = abs(fmod(atan2(uv.y, uv.x) + T * .05, seg) - seg * .5);
  let k = vec2f(cos(fa), sin(fa)) * length(uv);
  let q = rot(.015 * sin(T * .2) * g.vstep) * k * per(.965 - .03 * K);
  var col = age(fade(last(select(q, q.yx, g.bres.y > g.bres.x)), .9), .05); // (its copy read along the screen's long side: the same, mirrored)
  let x = clamp((k.x * sc - .03) / .4, 0., 1.);
  let s = sp(x);
  let d = k.y * sc - (.004 + .07 * s * smoothstep(0., .15, x)) * (1. + .5 * g.bass);
  col += mix(tint(x), vec3f(1.), .35 * s) * line(d, .0028 + .002 * K) * (.06 + .5 * s) * (1. - smoothstep(.7, 1., x)) * smoothstep(.0, .08, x) * gain(.9);
  return vec4f(col, 1.);
}

// Ether: smoke that flows — the last frame carried along a slowly turning current (the mids stir it) and fading
// slowly — fed by the spectrum, a glowing horizon of it across the middle, mirrored up and down
@fragment fn fs_v2(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let T = g.time; let R = g.bres;
  let p = uv * 2.2 + vec2f(T * .05, -T * .03);
  let ee = .02;
  let nx = n(p + vec2f(ee, 0.)) - n(p - vec2f(ee, 0.));
  let ny = n(p + vec2f(0., ee)) - n(p - vec2f(0., ee));
  let flow = vec2f(ny, -nx) / (2. * ee);
  var col = age(fade(last(uv - (vec2f(0., sign(uv.y) * (.0015 + .004 * g.bass)) * (1. - .006 * g.kick) + flow * (.006 + .014 * g.mid) * smoothstep(0., .12, abs(uv.y))) * g.vstep), .975), .05);
  let x = abs(uv.x) / (.5 * R.x / min(R.x, R.y));
  let s = sp(x);
  let y = abs(uv.y) - (.004 + .28 * s * (1. - x * .4));
  col += mix(tint(x), vec3f(1.), .3 * s) * (line(y, .003) * .6 + line(y, .012) * .25) * (.04 + .35 * s) * (1. - smoothstep(.85, 1., x)) * gain(.975);
  return vec4f(col, 1.);
}

// Spiral: a whirlpool — the last frame drawn a little smaller and turned, the more the nearer the middle, so all of it
// winds inward in arms of light, cooling as it goes — fed round its rim by the spectrum (the bass at the top)
@fragment fn fs_v3(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let K = g.kick; let r = length(uv);
  let kf = .945 - .1 * (1. - smoothstep(0., .12, r));
  var col = age(fade(last(rot((.015 + .06 / (r + .2) + .015 * K) * g.vstep) * uv * per(1.018 + .025 * K)), kf), .05);
  let x = abs(atan2(uv.x, uv.y)) / 3.1416;
  let s = sp(x);
  let rim = line(r - .45 + .18 * s, .0035 + .003 * K);
  col += mix(tint(x), vec3f(1.), rim * .4) * rim * (.08 + .5 * s) * gain(kf);
  return vec4f(col, 1.);
}

// Portal: flying down a tunnel of light — rings of the spectrum one behind another, each turned its own way, rushing at
// you (faster with the music) round a vanishing point that wanders, so the tunnel bends; drawn sharp at their depth,
// with a short trail
@fragment fn fs_v4(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let T = g.time;
  let c = .07 * vec2f(sin(T * .37), cos(T * .29));
  var col = age(fade(last(c + (uv - c) * per(.985)), .72), .1);
  for (var k = 0; k < 10; k++) {
    let z = fract(f32(k) / 10. + T * .3);
    let depth = mix(5., .3, z * z); // (0 far … 1 here)
    let d = uv - c * (depth - .3) * .35;
    let ang = atan2(d.x, d.y) + f32(k) * .7;
    let x = abs(fmod(ang + 3.1416, 6.2832) - 3.1416) / 3.1416;
    let s = sp(x);
    let ring = line(length(d) * depth - .32 - .1 * s - .03 * g.bass, .004 + .002 * g.kick);
    col += mix(tint(x), vec3f(1.), ring * .3) * ring * (.06 + .4 * s) * smoothstep(0., .25, z) * (1. - smoothstep(.88, .99, z)) * gain(.72);
  }
  return vec4f(col, 1.);
}

// Lace: the edge of a Julia set, glowing — its seed walked round by the music (the bass pulls it out, the mids turn it),
// so the lace reshapes with every beat; what it was a moment ago trails behind it, sinking inward
@fragment fn fs_v5(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let T = g.time;
  var col = age(fade(last(rot(-.004 * g.vstep) * uv * per(1.008)), .84), .06);
  var z = rot(T * .05) * uv * vsc() * 3.2;
  var dz = vec2f(1., 0.);
  let ca = 2.1 + T * .08 + .25 * g.mid;
  let cc = (.7685 + .035 * g.bass) * vec2f(cos(ca), sin(ca));
  var m2 = 0.; var big = 0.; var trap = 9.;
  for (var k = 0; k < 48; k++) {
    dz = 2. * vec2f(z.x * dz.x - z.y * dz.y, z.x * dz.y + z.y * dz.x);
    z = vec2f(z.x * z.x - z.y * z.y, 2. * z.x * z.y) + cc;
    m2 = dot(z, z);
    big = dot(dz, dz);
    trap = min(trap, abs(z.x * z.y));
    if (m2 > 1e4 || big > 1e30) { break; }
  }
  var light = .002;
  if (m2 > 1e4) {
    let de = .5 * sqrt(m2 / max(big, 1e-12)) * log(m2);
    light = exp(-de * 260.) * (.12 + .5 * g.high + .3 * g.kick) + exp(-de * 40.) * (.012 + .03 * g.bass);
  }
  col += tint(clamp(trap * 3., 0., 1.)) * light * gain(.84);
  return vec4f(col, 1.);
}

// Veil: curtains of light — the last frame risen a little, waving side to side as it goes and fading slowly, so the
// spectrum drawn low across the screen (the bass in the middle, the treble out to the sides) climbs as an aurora
@fragment fn fs_v6(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let T = g.time; let R = g.bres;
  let hw = .5 * R.x / min(R.x, R.y);
  let hh = .5 * R.y / min(R.x, R.y);
  var col = age(fade(last(uv + vec2f(.0025 * sin(uv.y * 7. + T * 1.3) + .0015 * sin(uv.x * 3. - T), -.0045 - .006 * g.bass) * g.vstep), .972), .06);
  let x = abs(uv.x) / hw;
  let s = sp(x);
  let y = uv.y + hh * .45 - .14 * s;
  let rays = pow(n(vec2f(uv.x * 22. + T * .4, T * .9)), 2.) * .8 + .2;
  var veil = exp(y * 90.);
  if (y > 0.) { veil = exp(-y * (14. - 8. * s)); }
  col += mix(tint(x), vec3f(1.), .2 * s) * veil * rays * (.05 + .22 * s) * (1. - smoothstep(.8, 1., x)) * gain(.972);
  return vec4f(col, 1.);
}

// Nova: a star bursting with the music — rays of the spectrum out of its heart (the bass at the top, mirrored),
// streaking outward as each frame is drawn larger, and on every kick a ring of light thrown out from it
@fragment fn fs_v7(i: VO) -> @location(0) vec4f {
  let uv = vuv(i);
  let K = g.kick;
  var col = age(fade(last(uv * per(.955 - .02 * K)), .86), .06);
  let x = abs(atan2(uv.x, uv.y)) / 3.1416;
  let N = 36.;
  let b = (floor(x * N) + .5) / N;
  let s = sp(b);
  let rn = length(uv) * vsc(); // (larger on a tall screen)
  let ray = line((x - b) * 3.1416 * rn, .0018) * smoothstep(.03, .06, rn) * (1. - smoothstep(.04 + .1 * s, .06 + .22 * s, rn));
  col += (mix(tint(b), vec3f(1.), .25 * s) * ray * (.03 + .35 * s)
    + mix(g.c1.rgb, vec3f(1.), .4) * line(rn - .05, .004) * K * .3 + g.c1.rgb * exp(-rn * 40.) * (.01 + .04 * g.bass)) * gain(.86);
  return vec4f(col, 1.);
}

// onto the backdrop's picture — a soft glow round everything bright, the brightest rolled off (never clipped), on the
// mood's dark
fn was(t: vec2f) -> vec3f { return textureSampleLevel(ta, smp, t, 0.).rgb; }
@fragment fn fs_vc(i: VO) -> @location(0) vec4f {
  let R = g.bres;
  let t = i.uv;
  let e = 2.5 / R;
  let f = 8. / R;
  let near = (was(t + e) + was(t - e) + was(t + vec2f(e.x, -e.y)) + was(t - vec2f(e.x, -e.y))) * .25;
  let far = (was(t + vec2f(f.x, 0.)) + was(t - vec2f(f.x, 0.)) + was(t + vec2f(0., f.y)) + was(t - vec2f(0., f.y))) * .25;
  var col = was(t) + near * .3 + far * .25;
  col = 1. - exp(-col * 1.4);
  col = g.c0.rgb + col * (1. - g.c0.rgb);
  col *= 1. - smoothstep(.6, 1.25, length((t - .5) * vec2f(R.x / R.y, 1.))) * .55;
  col += (h(i.pos.xy + fract(g.time * 7.) * 91.) - .5) * g.dither;
  return vec4f(col, 1.);
}
