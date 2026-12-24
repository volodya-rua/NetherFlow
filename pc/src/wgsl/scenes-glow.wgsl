// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Backgrounds painted after the user's own pictures (13 Dec 2026), each from its "//# Name" line to the next: added after
// scenes.wgsl's (gfx.rs). Each is its picture with its own mood (Beams, Flare, Glass Tiles: moods.rs) and takes any
// other mood's colours: the picture's every colour is a mix of its mood's ground, light, second colour and ink, drawn with
// the same mix of the mood in use (recol). The picture's layout covers the window whatever its shape (the mood's zoom
// undone); each lights itself (VIG false), swelling with the beat. At rest (the backdrop's clock at 0) each is its
// picture; then it moves, clearly, as that picture would. MOTION (gfx.rs): 1, or a tenth with less motion asked for.
// The soft light is fitted beams, added as light adds (1 - e^-L).

//# Beams
// Beams (Crossfade until 19 Dec: a name that read as the sound's): two broad soft beams crossing in an X - hot pink-magenta (#f182e8 up right, #d10d96 down right) and orchid
// (#d673e0 through the crossing) - over black (bottom left, #060406, a purple glow #480448 beside it) and deep indigo
// (top middle, #1d134a deepening to #0a0816), magenta to the right; fine grain. 20 soft beams fitted to the picture.
// Moving, clearly: the X sways about its crossing - turning, opening and closing - the crossing drifting on its loop, the
// light rippling as silk does and running along the ribbons in a slow wave, each beam breathing on its own (5 s to 17 s);
// the grain eases from one value to the next over a second, never a flicker. The beat: a swell, the brightest light whiter.
const VIG = false;
// (a colour written as the moods write theirs: 0xRRGGBB)
fn hx(c: u32) -> vec3f { return vec3f(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.; }
// (the picture's colour p, a mix of its own mood's ground o0, light o1, second colour o2 and ink o3, mixed the same way
// from the mood in use: with its own mood, p itself)
fn recol(p: vec3f, o0: u32, o1: u32, o2: u32, o3: u32) -> vec3f {
  let z = hx(o0);
  let a = hx(o1) - z;
  let b = hx(o2) - z;
  let c = hx(o3) - z;
  let x = cross(b, c);
  let w = vec3f(dot(x, p - z), dot(cross(c, a), p - z), dot(cross(a, b), p - z)) / dot(a, x);
  return max(g.c0.rgb + (g.c1.rgb - g.c0.rgb) * w.x + (g.c2.rgb - g.c0.rgb) * w.y + (g.ink.rgb - g.c0.rgb) * w.z, vec3f(0.));
}
fn beam(q: vec2f, p: vec2f, th: f32, k: f32, w: f32, l: f32) -> f32 {
  let d = q - p;
  let u = d.x * cos(th) + d.y * sin(th);
  let v = d.y * cos(th) - d.x * sin(th) - k * u * u;
  return exp(-(v * v) / (w * w) - (u * u) / (l * l));
}
// (fine grain at the screen's own pixels: one value a pixel, eased into the next as s goes on by 1; its strength kept)
fn grain(fc: vec2f, s: f32) -> f32 {
  let i = floor(s);
  let m = smoothstep(0., 1., s - i);
  let a = hl(fc + fmod(i, 4096.) * vec2f(37., 91.)) - .5;
  let b = hl(fc + fmod(i + 1., 4096.) * vec2f(37., 91.)) - .5;
  return mix(a, b, m) / sqrt(1. - 2. * m * (1. - m));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let tm = (g.time - 40.) * MOTION; // (the backdrop's own seconds: 0 at rest)
  var q = uv / g.f.x * min(1., 1.5471 / (g.bres.x / g.bres.y)); // (the picture: its height 1, covering the window)
  // the sway: about the crossing, turned and opened or closed, the crossing drifting on its loop
  let c = vec2f(-.08, .05);
  let a = sin(tm * .42) * .085 + sin(tm * .17) * .05;
  var r = q - c - vec2f(sin(tm * .31) * .07 + sin(tm * .13) * .04, sin(tm * .37) * .05);
  r = vec2f(r.x * cos(a) - r.y * sin(a), r.x * sin(a) + r.y * cos(a));
  r.y *= 1. + sin(tm * .29) * .12;
  q = r + c;
  // silk: the light rippling as it flows (none at rest)
  let w0 = vec2f(n(q * 1.7 + vec2f(3.1, 7.3)), n(q * 1.7 + vec2f(8.4, 1.9)));
  let w1 = vec2f(n(q * 1.7 + vec2f(3.1 + tm * .45, 7.3 - tm * .2)), n(q * 1.7 + vec2f(8.4 - tm * .3, 1.9 + tm * .4)));
  q += (w1 - w0) * .13;
  var L = vec3f(0.0462, -0.0156, -0.0298);
  L += beam(q, vec2f(0.7985, 0.4566), -2.3863, -0.0205, 0.1728, 0.4966) * vec3f(2.9653, 0.7713, 2.0499) * (1. + .22 * sin(tm * 0.396));
  L += beam(q, vec2f(-0.2953, 0.1559), 2.7992, -0.4331, 0.1168, 0.5382) * vec3f(-0.1648, 0.2126, 0.6271) * (1. + .22 * sin(tm * 0.993));
  L += beam(q, vec2f(0.1964, -0.0210), -1.0399, 0.2060, 0.2321, 0.2903) * vec3f(1.1561, 0.2496, 0.3476) * (1. + .22 * sin(tm * 0.482));
  L += beam(q, vec2f(0.6991, -0.5479), 0.3370, -1.4082, 0.4120, 1.4556) * vec3f(1.5373, -0.0528, 0.6515) * (1. + .22 * sin(tm * 1.078));
  L += beam(q, vec2f(-0.7057, 0.2497), 3.0490, -0.1794, 0.2185, 0.7111) * vec3f(1.2747, 0.3748, 0.9515) * (1. + .22 * sin(tm * 0.567));
  L += beam(q, vec2f(-0.5702, 0.4030), 2.8380, 0.6732, 0.1159, 1.0689) * vec3f(-0.1797, 0.0838, 0.0366) * (1. + .22 * sin(tm * 1.163));
  L += beam(q, vec2f(0.6244, -0.1104), 3.1113, 0.2081, 0.2978, 1.4043) * vec3f(2.0405, 0.3781, 1.0156) * (1. + .22 * sin(tm * 0.652));
  L += beam(q, vec2f(-0.1296, -0.3921), -1.7383, 0.7278, 0.2631, 2.2277) * vec3f(-0.4946, -0.0735, 0.2551) * (1. + .22 * sin(tm * 1.248));
  L += beam(q, vec2f(0.1879, -0.3907), -0.9736, -0.1949, 0.0788, 1.0123) * vec3f(0.6350, 0.1986, 0.4952) * (1. + .22 * sin(tm * 0.737));
  L += beam(q, vec2f(0.0513, -0.1370), 0.2046, -0.3823, 0.1713, 1.3799) * vec3f(-0.7505, -0.1336, -0.4421) * (1. + .22 * sin(tm * 1.333));
  L += beam(q, vec2f(-0.2688, -0.1432), -0.2815, 0.5920, 0.2813, 0.8878) * vec3f(-1.1000, -0.3308, -0.3549) * (1. + .22 * sin(tm * 0.822));
  L += beam(q, vec2f(-0.0850, -0.0182), 2.5386, 0.4132, 0.1505, 0.6415) * vec3f(2.3726, 0.5253, 1.3573) * (1. + .22 * sin(tm * 1.418));
  L += beam(q, vec2f(-0.1256, 0.0659), 3.2806, 0.7179, 0.4150, 1.4008) * vec3f(-1.0331, -0.1322, -0.4247) * (1. + .22 * sin(tm * 0.907));
  L += beam(q, vec2f(-0.0617, -0.2082), -2.8697, 0.9186, 0.2339, 0.2968) * vec3f(-1.0859, -0.1168, -0.9593) * (1. + .22 * sin(tm * 0.396));
  L += beam(q, vec2f(0.0190, -0.1062), -0.7830, -0.4427, 0.2517, 1.3483) * vec3f(-1.0831, -0.3416, -0.3479) * (1. + .22 * sin(tm * 0.993));
  L += beam(q, vec2f(-0.1672, -0.2031), 0.5861, 0.2780, 0.1608, 0.8519) * vec3f(0.3850, 0.0578, 0.1670) * (1. + .22 * sin(tm * 0.482));
  L += beam(q, vec2f(-0.1570, 0.0426), 0.4516, -0.8342, 0.2896, 0.6694) * vec3f(-0.0718, -0.0359, 0.3777) * (1. + .22 * sin(tm * 1.078));
  L += beam(q, vec2f(-0.2142, -0.1067), 2.3629, 0.5177, 0.3843, 0.5990) * vec3f(1.0880, 0.2493, -0.0930) * (1. + .22 * sin(tm * 0.567));
  L += beam(q, vec2f(-0.1789, -0.0391), 2.9653, -0.8072, 0.2472, 1.9290) * vec3f(0.8028, 0.0906, 0.3505) * (1. + .22 * sin(tm * 1.163));
  L += beam(q, vec2f(-0.1197, -0.2322), 2.8718, 0.0119, 0.1630, 1.0459) * vec3f(0.6659, 0.1938, 0.4865) * (1. + .22 * sin(tm * 0.652));
  // light running along the ribbons: a slow wave crossing them (none at rest)
  let along = dot(q, vec2f(.83, -.55));
  L *= 1. + (sin(along * 4.5 - tm * 1.1) - sin(along * 4.5)) * .16;
  L = max(L, vec3f(.022, .014, .024));
  L.g = min(L.g, min(L.r, L.b));
  L.b = max(L.b, L.r * mix(.8, .5, smoothstep(.05, .4, L.r))); // (its pinks and darks never turn brown, its indigo never navy)
  L.r = max(L.r, L.b * .35);
  var col = 1. - exp(-L * (1. + g.bass * .35));
  col += vec3f(.14) * g.kick * smoothstep(.45, .95, max(col.r, col.b)); // (the beat: the brightest light whiter)
  return recol(col, 0x040404u, 0xff5ccfu, 0x9a50e0u, 0xffeefau) + grain(fc, tm * 1.1) * .012;
}

//# Flare
// Flare: black; a sharp white star left of the middle, its thin curved spikes reaching out; blue rays streaming from it
// (#5792f9 at their brightest rows, #0c2155 at their edges: up and left, up and right to the top edge, down to the left,
// down, and a long soft streak across to the right with a pale hot spot #b5d6ff in it), a smaller soft star lower (the
// ray below crossed by a shorter one), fine horizontal scanlines over the blue light (every third row bright), a soft
// bloom round the star. Only its light: none of the picture's words or marks.
// Moving, clearly: the star twinkles and turns, its spikes reaching out and back; the rays sweep round it and pulse, each
// on its own, light running out along them, their fine streaks turning; the smaller star twinkles on its own; the
// scanlines roll down; the beat flares the star.
const VIG = false;
// (a colour written as the moods write theirs: 0xRRGGBB)
fn hx(c: u32) -> vec3f { return vec3f(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.; }
// (the picture's colour p, a mix of its own mood's ground o0, light o1, second colour o2 and ink o3, mixed the same way
// from the mood in use: with its own mood, p itself)
fn recol(p: vec3f, o0: u32, o1: u32, o2: u32, o3: u32) -> vec3f {
  let z = hx(o0);
  let a = hx(o1) - z;
  let b = hx(o2) - z;
  let c = hx(o3) - z;
  let x = cross(b, c);
  let w = vec3f(dot(x, p - z), dot(cross(c, a), p - z), dot(cross(a, b), p - z)) / dot(a, x);
  return max(g.c0.rgb + (g.c1.rgb - g.c0.rgb) * w.x + (g.c2.rgb - g.c0.rgb) * w.y + (g.ink.rgb - g.c0.rgb) * w.z, vec3f(0.));
}
const S = vec2f(-.4326, .0452); // (where the rays come from, in the picture)
const SC = vec2f(-.4267, .0556); // (the star's middle)
// a ray from the star: th its angle, k its bend, w its width at the star, sp how fast it widens, m where it's brightest
fn ray(r: vec2f, th: f32, k: f32, w: f32, sp: f32, m: f32, l: f32) -> f32 {
  let u = r.x * cos(th) + r.y * sin(th);
  let v = r.y * cos(th) - r.x * sin(th) - k * u * u;
  let ww = w + sp * max(u, 0.);
  return exp(-(v * v) / (ww * ww) - (u - m) * (u - m) / (l * l)) * clamp(u / .04, 0., 1.);
}
// a spike: from the star's middle at angle a, bent b, n long, w wide at its root; px a pixel (never thinner)
fn spike(r: vec2f, a: f32, b: f32, n: f32, w: f32, px: f32) -> f32 {
  let u = r.x * cos(a) + r.y * sin(a);
  let v = r.y * cos(a) - r.x * sin(a) - b * u * u;
  let x = clamp(u / n, 0., 1.);
  let ww = w * (1. - x) * (1. - x) + px * .7;
  return exp(-(v * v) / (ww * ww)) * smoothstep(1., .35, x) * smoothstep(-.01, 0., u) * 1.4;
}
// a soft arm of light through s's middle: th its angle, w its half width, l its half length
fn arm(s: vec2f, th: f32, w: f32, l: f32) -> f32 {
  let u = s.x * cos(th) + s.y * sin(th);
  let v = s.y * cos(th) - s.x * sin(th);
  return exp(-(v * v) / (w * w) - (u * u) / (l * l));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let tm = (g.time - 40.) * MOTION;
  let k = min(1., 1.7778 / (g.bres.x / g.bres.y));
  let q = uv / g.f.x * k;
  let px = k / g.bres.y; // (a pixel, in the picture)
  // the rays: swept round the star a little
  let ra = sin(tm * .33) * .085 + sin(tm * .14) * .05;
  var r = q - S;
  r = vec2f(r.x * cos(ra) + r.y * sin(ra), r.y * cos(ra) - r.x * sin(ra));
  var L = vec3f(0.0086, 0.0192, 0.0584);
  L += ray(r, 2.1568, -0.6802, 0.0238, 0.0393, 0.7628, 0.2444) * vec3f(0.2889, 1.0431, 4.1495) * (1. + .32 * sin(tm * 0.488));
  L += ray(r, -0.8095, 0.4131, 0.3732, 0.2143, 0.0522, 1.2199) * vec3f(-0.0123, -0.0288, -0.0911) * (1. + .32 * sin(tm * 1.222));
  L += ray(r, 0.0644, 0.0040, 0.0286, 0.0431, 0.7816, 0.2822) * vec3f(0.0504, 0.1331, 0.4139) * (1. + .32 * sin(tm * 0.593));
  L += ray(r, 1.8071, 0.3508, 0.0150, 0.0574, 0.3543, 1.0189) * vec3f(0.1787, 0.3061, 1.0031) * (1. + .32 * sin(tm * 1.326));
  L += ray(r, -0.9947, -0.2719, 0.0181, 0.1361, 0.2300, 2.1408) * vec3f(-0.1384, -0.2383, -0.7655) * (1. + .32 * sin(tm * 0.698));
  L += ray(r, 1.4246, 0.0185, 0.0150, 0.3357, 0.4656, 1.0321) * vec3f(-0.1561, -0.3012, -0.8089) * (1. + .32 * sin(tm * 1.431));
  L += ray(r, 1.2381, 0.0104, 0.0923, 0.0530, 0.3481, 1.1423) * vec3f(0.0667, 0.1221, 0.3175) * (1. + .32 * sin(tm * 0.802));
  L += ray(r, 2.0994, -1.5119, 0.1989, 0.2766, 0.2254, 0.8302) * vec3f(-0.1613, -0.2372, -0.5875) * (1. + .32 * sin(tm * 1.536));
  L += ray(r, -3.1683, 0.2672, 0.0167, 0.2515, 0.3867, 0.5252) * vec3f(-0.1921, -0.3882, -1.1244) * (1. + .32 * sin(tm * 0.907));
  L += ray(r, -0.3676, -3.2979, 0.1375, 0.2286, 0.7319, 1.4602) * vec3f(0.0514, 0.0765, 0.1673) * (1. + .32 * sin(tm * 1.641));
  L += ray(r, -1.1482, 0.0987, 0.0504, 0.0083, 0.4227, 0.1543) * vec3f(0.2073, 0.4104, 1.4102) * (1. + .32 * sin(tm * 1.012));
  L += ray(r, -1.0207, -0.3139, 0.0228, 0.0386, 0.7510, 2.0055) * vec3f(0.1620, 0.3215, 1.0214) * (1. + .32 * sin(tm * 1.746));
  L += ray(r, 2.5009, -0.6669, 0.1610, 0.0642, 0.1355, 0.0400) * vec3f(-0.0472, -0.0959, -0.2987) * (1. + .32 * sin(tm * 1.117));
  L += ray(r, 0.3163, -0.0294, 0.0585, 0.1005, 0.6743, 1.1797) * vec3f(-0.0091, -0.0202, -0.0646) * (1. + .32 * sin(tm * 0.488));
  L += ray(r, -2.9529, -0.1892, 0.0688, 0.1679, 0.5324, 0.9462) * vec3f(0.2260, 0.4294, 1.1922) * (1. + .32 * sin(tm * 1.222));
  L += ray(r, -0.7060, -0.6088, 0.0150, 0.2377, 0.3580, 0.0400) * vec3f(0.1609, 0.2518, 0.5627) * (1. + .32 * sin(tm * 0.593));
  L += ray(r, 0.1064, -0.0886, 0.0298, 0.0050, 0.5633, 0.1986) * vec3f(0.2660, 0.4959, 1.5400) * (1. + .32 * sin(tm * 1.326));
  L += ray(r, 2.0231, -1.3092, 0.1673, 0.2137, 0.4372, 1.3919) * vec3f(0.2696, 0.4464, 1.1393) * (1. + .32 * sin(tm * 0.698));
  // more of the picture's rays: a fan of thin ones up to the top left, each pulsing on its own
  L += ray(r, 1.98, -.1, .012, .03, .55, .5) * vec3f(.10, .22, .75) * (1. + .3 * sin(tm * .9));
  L += ray(r, 2.28, -.2, .012, .035, .5, .45) * vec3f(.08, .18, .6) * (1. + .3 * sin(tm * 1.3 + 2.));
  L += ray(r, 2.6, .1, .015, .04, .45, .4) * vec3f(.06, .14, .5) * (1. + .3 * sin(tm * 1.1 + 4.));
  // the long streak's pale hot spot, to the right
  let hs = r - vec2f(.598, .043);
  L += exp(-hs.x * hs.x / (.07 * .07) - hs.y * hs.y / (.022 * .022)) * vec3f(.25, .45, 1.2) * (1. + .25 * sin(tm * 1.7));
  // the smaller star, lower: soft, as in the picture - the ray below crossed by a shorter one, paler where they cross;
  // swept with the rays, twinkling on its own, brighter on the kick
  let s2 = r - vec2f(.178, -.375);
  let t2 = 1. + .35 * sin(tm * 2.3) * sin(tm * .9 + 1.) + g.kick * .5;
  L += (arm(s2, -1.128, .022, .1) + arm(s2 - vec2f(.026, .043), 1.03, .016, .1) * .9) * vec3f(.35, .7, 2.2) * t2;
  L += exp(-dot(s2, s2) / (.016 * .016)) * vec3f(.5, .8, 1.6) * t2 * t2;
  // fine streaks of light along the rays (on a circle round the star: no seam), flowing out slowly
  let dl = length(r);
  let dr = r / max(dl, 1e-4);
  // (thin bright streaks where the noise crosses its middle, over a softer weave)
  let sw = tm * .045; // (the fine streaks turning slowly round the star)
  let dw = vec2f(dr.x * cos(sw) - dr.y * sin(sw), dr.x * sin(sw) + dr.y * cos(sw));
  let sn = n(dw * (9. + dl * 1.5) + vec2f(tm * .03, -tm * .02));
  let sn2 = n(dw * 19. + vec2f(-tm * .021, tm * .017));
  let rg = 1. - abs(2. * sn - 1.);
  L *= .45 + .55 * sn2 + 1.2 * rg * rg * rg;
  L *= 1. + (sin(dl * 15. - tm * 2.2) - sin(dl * 15.)) * .16 * smoothstep(.02, .2, dl); // (light running out along them)
  L += ray(r, .52, 0., .02, .06, .85, .25) * vec3f(.03, .07, .22); // (the faint streaks up at the top edge, to the right)
  var blue = 1. - exp(-max(L, vec3f(0.)));
  // the scanlines: as thick as the picture's (3 of its 675 rows), a whole number of pixels, rolling down slowly
  let per = max(2., round(3. * g.bres.y / (675. * k)));
  blue *= 1. + .4 * cos(6.2832 * (fc.y + tm * 5.) / per - .487);
  // the star: turned a little, twinkling; flaring on a strong beat
  let fl = smoothstep(.35, .9, g.bass);
  let sa = sin(tm * .3) * .11 + sin(tm * .71) * .04;
  var s = q - SC;
  s = vec2f(s.x * cos(sa) + s.y * sin(sa), s.y * cos(sa) - s.x * sin(sa));
  let tw = 1. + fl * .35;
  // (its middle and the arms' wide roots flow together, as drops do: one flat white shape, its sides curving in, its edge crisp)
  let C = exp(-dot(s * vec2f(1., 1.25), s * vec2f(1., 1.25)) / (.05 * .05));
  var I = spike(s, 1.86, 1., .17 * tw * (1. + .22 * sin(tm * 1.70)), .036, px);
  I += spike(s, .644, 0., .385 * tw * (1. + .22 * sin(tm * 1.27)), .008, px) * .55;
  I += spike(s, -.28, -.3, .31 * tw * (1. + .22 * sin(tm * 2.33)), .017, px) * .75;
  I += spike(s, -1.75, -.6, .25 * tw * (1. + .22 * sin(tm * 1.46)), .034, px) * .9;
  I += spike(s, 3.19, .3, .29 * tw * (1. + .22 * sin(tm * 1.99)), .019, px) * .8;
  let tk = 1. + .25 * sin(tm * 2.1) * sin(tm * .73) + fl * .8 + g.kick * .3; // (the twinkle, and the flare)
  let d = length(s);
  let bloom = vec3f(.55, .7, 1.) * (exp(-d / .035) * .12 + exp(-d / .15) * .04) * (1. + fl * 2.);
  let white = max(smoothstep(.8, 1.2, (C * 1.3 + I) * tk), (1. - exp(-I * 1.6 * tk)) * .85);
  let col = blue + bloom + white * vec3f(.96, .97, 1.);
  return recol(col * (1. + g.bass * .25), 0x000000u, 0x3f6bffu, 0x36c5ffu, 0xeef3ffu);
}

