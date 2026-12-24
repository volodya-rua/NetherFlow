// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Backgrounds of space, each from its "//# Name" line to the next (gfx.rs).

//# Soul
// Soul: souls on their way up, one above the other, as in the picture: at the foot a body lies on its back; above it
// the next has been lifted by its chest; then nothing's left of it but its bones; they come apart into dust that keeps
// their shape for a while, is drawn into a whirl, and at the top it turns as a galaxy. Every soul rises and becomes the
// next one, so the picture is always whole and never still.
// It's all one shot: no cut, and nothing fades over anything else. After a while the view goes in to the one just lifted,
// the others left behind above and below; it stands up as the light comes rushing past in hundreds of streaks; the last
// of them gone by, a beam reaches down to it from the corner and draws it up by its chest, its shadow falling down the
// shafts; the light goes out, it's laid on its back, the view comes out again, and it's the one at the foot once more.
// The figures are a picture of distances (ta, assets/souls.png: tools/souls.py draws it); the dust is points, 8192 to a
// soul, each with a place in its bones and one in its galaxy (vs_dots, drawn over this).
const VIG = false;
const STEP = 7.; // seconds from one place to the next above it
const LOOP = 98.; // where a round ends: 14 steps (and it begins at OPEN, so it lasts 9)
const LEFT = 56.; // when the one just lifted leaves the others: 8 steps
const OPEN = 35.; // where every round begins: 5 steps on, so the view goes in to the one just lifted 16 s after
// (rounds since it came: each LOOP - OPEN long, its t from OPEN to LOOP)
fn rounds() -> f32 { return floor(g.since / (LOOP - OPEN)); }
const DOTS = 8192u;
const POINTS: u32 = 40960u; // (five souls')
const TAU = 6.28318531;
const FRAME = vec2f(1.28, .8); // what each figure's picture covers: 1 a body's height

// (0 before a, 1 after b)
fn ease(a: f32, b: f32, x: f32) -> f32 { let u = clamp((x - a) / (b - a), 0., 1.); return u * u * u * (u * (u * 6. - 15.) + 10.); }
// How far on its way the soul at place k is (0 lying, 1 lifted, 2 bones, 3 dust, 4 drawn in, 5 a galaxy): slow where the
// picture has it, quicker between; and who it is
// (the souls' clock: unbroken, OPEN on as it comes)
fn clock() -> f32 { return g.since + OPEN; }
fn pace(u: f32) -> f32 { return u - .115 * sin(TAU * u); }
fn life(k: f32) -> f32 { return k + pace(fract(clock() / STEP)); }
fn who(k: f32) -> f32 { return k - floor(clock() / STEP); }
// Where that is in the window (its height 1), and how long a body is there: one above the other, right of the middle,
// between the app's header and its player — in a low wide strip (the island) one beside the other
fn place(s: f32) -> vec3f {
  let hw = .5 * g.bres.x / g.bres.y;
  if (hw > 1.6) { return vec3f((s - 2.5) * hw * .325, 0., min(.86, hw * .30)); }
  // (in the app's window the column, as drawn, reaches .38 over .086 — the top galaxy while still bright, its anchor
  // .28 up and its disc .10 over that — and .42 under it, the foot of the body lying at the bottom; where the window has
  // less room between the header (55 of the page's px) and the timeline (165 from the foot) it's moved in, and made
  // smaller only when even that can't fit. The island, a story, the folder tiles (g.win 0): as it was)
  var f = 1.;
  var mid = .086;
  if (g.win > .5) {
    let H = g.res.y / max(g.ppp, .001);
    let top = .5 - 55. / H;
    let bot = -.5 + 165. / H;
    f = min(1., (top - bot) / .80);
    mid = clamp(.086, bot + .42 * f, top - .38 * f);
  }
  return vec3f(hw * .5 * smoothstep(.3, .6, hw), mid + (-.398 + .1184 * s + .0022 * s * s) * f, min(.325, hw * 1.7) * f);
}
// The moment it is: t of the round; a who it is that leaves the others, b who it is once back among them; near how far in
// the view is (0 all of them, 1 the one alone); m what the one's doing (0 lifted, 1 upright, 2 hanging by its chest,
// 3 on its back again); from where it'd be among the others, at where it is
struct Now { t: f32, a: f32, b: f32, near: f32, m: f32, roll: f32, from_: vec3f, at: vec3f };
fn moment() -> Now {
  var o: Now;
  let round = rounds();
  let t = g.since - round * (LOOP - OPEN) + OPEN;
  let hw = .5 * g.bres.x / g.bres.y;
  o.t = t;
  o.a = -7. - 9. * round;
  o.b = o.a - 7.;
  o.near = ease(51., 63., t) - ease(87., 98., t);
  o.m = ease(55.6, 63.6, t) + ease(72., 81., t) + ease(87., 98., t);
  o.from_ = place(pace(select((t - LOOP) / STEP, (t - LEFT + STEP) / STEP, t < 75.)));
  // (nothing holds it: it floats, and turns a little as it does)
  let adrift = vec2f(sin(g.time * .43) * .020 + sin(g.time * .19 + 1.) * .010, sin(g.time * .61) * .020 + sin(g.time * .27 + 2.) * .012);
  o.roll = o.near * (sin(g.time * .37 + .5) * .060 + sin(g.time * .73) * .028);
  // (beside the words, not under their ends: they reach three quarters of the way across a wide window; the light draws it on)
  let aside = hw * mix(.5, .585 + .045 * ease(73., 82., t), smoothstep(.55, .85, hw) - smoothstep(1.4, 1.6, hw));
  o.at = mix(o.from_, vec3f(vec2f(aside, 0.) + adrift, select(min(.46, hw * 1.2), .8, hw > 1.6)), o.near);
  return o;
}
// Where the view has the soul at s: the nearer it is to the one, the further off the others
fn seen(s: f32, w: Now) -> vec3f {
  let c = place(s);
  return vec3f(w.at.xy + (c.xy - w.from_.xy) * exp(w.near * 1.95), c.z * exp(w.near * .8));
}
// In a narrow window (a phone's, a story's) they're behind the words, not beside them: there a body is an edge of light, dim
// within, so the words read (skin: its light d from its outline, hush: how bright the rest of it is)
fn beside() -> f32 { return smoothstep(.3, .55, .5 * g.bres.x / g.bres.y); }
fn hush() -> f32 { return mix(.62, 1., beside()); }
fn skin(d: f32) -> vec3f {
  let W = mix(g.ink.rgb, vec3f(1.), .6);
  return mix(mix(g.c1.rgb, W, .4) * (.15 + .85 * exp(min(d, 0.) / .0075)), mix(mix(W, g.c1.rgb, .22), W, smoothstep(0., .009, -d)), beside());
}
// (the one that leaves, and the one it comes back as: drawn by itself)
fn alone(id: f32, w: Now) -> bool { return w.t >= LEFT - STEP && (id == w.a || id == w.b); }
// When the bone at b turns to dust: the feet, the hands and the head first, the chest last
fn loose(b: vec2f, id: f32) -> f32 {
  return 2.68 - .52 * smoothstep(.06, .50, length(b - vec2f(-.2, .06))) + .34 * (n(b * 11. + id * 7.3) - .5);
}
// A breath: the whole body rising and sinking a little along its length
fn sway(q: vec2f, id: f32) -> vec2f {
  let T = g.time;
  return q + vec2f(.004 * sin(T * .5 + id * 1.9 + q.y * 5.), .0095 * sin(T * .8 + id * 2.4 + q.x * 4.2) * smoothstep(-.45, .5, q.x) + .006 * sin(T * .6 + id));
}

struct DO { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) col: vec3f, @location(2) @interpolate(flat) r: vec3f };
// The dust: a square for each point (4 corners; 5 souls of DOTS points), set where the point is now. The first of the five
// still has its skin: what rises off it there is a few of them, gone in a moment
@vertex fn vs_dots(@builtin(vertex_index) v: u32, @builtin(instance_index) ii: u32) -> DO {
  var o: DO;
  o.pos = vec4f(2., 2., 2., 1.); // (nowhere)
  let w0 = moment();
  let k = ii % DOTS;
  let seat = f32(ii / DOTS) + 1.;
  let s = life(seat);
  let id = who(seat);
  if (w0.near > .98 || alone(id, w0) || s > 5.98 || s < 1.1 || (seat < 1.5 && k % 3u != 0u)) { return o; }
  // its place in the bones
  let at = vec2u((k % 512u) * 4u, 1440u + k / 512u);
  let x = textureLoad(ta, at, 0).r * 65280. + textureLoad(ta, at + vec2u(1u, 0u), 0).r * 255.;
  let y = textureLoad(ta, at + vec2u(2u, 0u), 0).r * 65280. + textureLoad(ta, at + vec2u(3u, 0u), 0).r * 255.;
  let b0 = (vec2f(x, y) / 65535. - .5) * FRAME;
  let age = s - loose(b0, id); // (how long it's been dust)
  if (age < -.14 && seat > 1.5) { return o; }
  let fk = f32(k);
  let h1 = hl(vec2f(fk, 3. + id));
  let h2 = hl(vec2f(fk, 17. + id));
  let h3 = hl(vec2f(fk, 41. + id));
  let h4 = hl(vec2f(fk, 73. + id));
  let gauss = (h1 + h2 + h3 - 1.5) * 1.15;
  let T = g.time;
  // first it only loosens, and is carried off a little, the way the limbs point
  let free = max(age, 0.);
  let e = ease(.34 + .2 * h1, 2.12 + .2 * h4, free); // (how far it's been drawn into the whirl)
  var b = sway(b0, id);
  let flow = vec2f(n(b0 * 5. + vec2f(T * .16, id)), n(b0 * 5. + vec2f(id + 30., T * .16))) - .5;
  let scatter = vec2f(h1 - .5, h2 - .5) * (.4 + 1.6 * h3 * h3);
  b += (scatter * .034 + flow * .13 + normalize(b0 + vec2f(.16, 0.)) * .05) * smoothstep(0., .9, free) + vec2f(.035, -.05) * free * smoothstep(0., .35, b0.x) * (1. - e);
  // then it's wound up: its own way round, the middle further than the rim, into two arms
  let r0 = length(b);
  let a0 = atan2(b.y, b.x);
  let side = select(0., select(-3.14159265, 3.14159265, a0 > 0.), b0.x < -.02);
  let rank = (fk + .5) / f32(DOTS);
  let core = step(h4, .24);
  let R = mix(.035 + .495 * pow(rank, .66) * (1. + .075 * gauss), .12 * abs(gauss) * (.3 + h2), core);
  let wind = log(.56 / (R + .02)) * 7.6;
  let spread = gauss * mix(.30, .7, smoothstep(.2, .03, R)) + (h2 - .5) * step(.86, h1) * 3.;
  let spin = .95 * max(s - 2.9, 0.) * e;
  let a = mix(a0, side + spread, e) + (wind + spin * (1. + .25 * smoothstep(.3, .0, R))) * e;
  let out = max(s - 5.2, 0.) / .75;
  let r = mix(r0, R, e) * (1. + .5 * out * out) * (1. + .05 * g.bass * sin(a * 2. + r0 * 20.));
  let flat_ = mix(1., .40, smoothstep(0., .62, e));
  var q = vec2f(cos(a) * r, sin(a) * r * flat_ + (h3 + h2 - 1.) * .05 * exp(-R * 9.) * e);
  let tip = -.2 * e;
  q = vec2f(q.x * cos(tip) - q.y * sin(tip), q.x * sin(tip) + q.y * cos(tip));
  let c = seen(s, w0);
  let off = (s - 1.14 - .42 * h4) * 1.36; // (a mote off the skin: how long ago — the last gone as the bones are bare)
  if (seat < 1.5) {
    if (off < 0. || off > .6) { return o; }
    q = sway(b0, id) + vec2f(h1 - .5, h2 - .5) * .07 + flow * .25 * off + vec2f(.0, .16 + .22 * h3) * off * (1. + off);
  }
  let p = c.xy + q * c.z;
  // how big it is, how bright
  let px = 1. / g.bres.y;
  let z = h4 * h4 * h4;
  let size = (.00056 + .00150 * z * z + .00032 * h3) * mix(1., .82, e) * (c.z / .36) * (1. + .35 * g.bass);
  let rad = max(size, px * .62);
  let glow = select(0., .16, fract(h1 * 37.) > .80);
  let far = max(rad + px, rad * select(1., 5.5, glow > 0.));
  let corner = vec2f(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
  let w = p + corner * far;
  o.pos = vec4f(2. * w / (1. - g.bass * .05) * vec2f(g.bres.y / g.bres.x, 1.), 0., 1.);
  o.uv = corner * far;
  o.r = vec3f(rad, glow, px);
  let W = mix(g.ink.rgb, vec3f(1.), .6);
  let tint = mix(g.c1.rgb, g.c2.rgb, smoothstep(.12, .5, r) * step(.35, h2));
  let white = mix(1., .30 + .7 * h3 * smoothstep(.55, .05, r), smoothstep(2.6, 4.4, s));
  let here = select(smoothstep(-.14, .02, age), smoothstep(0., .08, off) * smoothstep(.6, .15, off), seat < 1.5);
  let lit = here * (1. - smoothstep(0., 1., out)) * min(1., size / rad * 1.35) * (.62 + .38 * sin(T * (.7 + h1 * 1.6) + h2 * 40.));
  o.col = mix(tint, W, white) * lit * hush() * mix(.95, .62 + .5 * z, e);
  return o;
}
@fragment fn fs_dots(i: DO) -> @location(0) vec4f {
  let l = length(i.uv);
  let k = smoothstep(i.r.x + i.r.z * .5, max(i.r.x - i.r.z * .7, 0.), l) + i.r.y * smoothstep(5.5, 1., l / i.r.x) * exp(-.55 * l / i.r.x) * 1.4;
  return vec4f(i.col * k, 0.);
}

// How far it is to an outline in the picture, at `uv` of it (its pixels): below 0 inside
// (the four about it made distances first, then mixed: the other way round the outline's a little saw)
fn told(at: vec2f) -> f32 {
  let b = floor(at - .5);
  let f = at - .5 - b;
  let v = textureGather(0, ta, smp, (b + 1.) / vec2f(2048., 3856.)) * 2. - 1.;
  let d = v * abs(v) * .1;
  return mix(mix(d.w, d.z, f.x), mix(d.x, d.y, f.x), f.y);
}
// One of the rows of moments from `top` down, 6 to a row: f the moment, the one before it melting into the next (of `last`)
fn melt(q: vec2f, top: f32, f: f32, last: f32) -> f32 {
  let at = clamp((vec2f(q.x, -q.y) / FRAME + .5) * vec2f(320., 200.), vec2f(.5), vec2f(319.5, 199.5)) + vec2f(0., top);
  let a = min(floor(f), last - 1.);
  let c = a + 1.;
  return mix(told(at + vec2f(fmod(a, 6.) * 320., floor(a / 6.) * 200.)), told(at + vec2f(fmod(c, 6.) * 320., floor(c / 6.) * 200.)), f - a);
}
// The body: f from lying (0) to lifted (23); its hands loose, a little closed, a little more as it's lifted (a: how much
// they move, 0 as drawn)
fn flesh(q: vec2f, f: f32, a: f32) -> f32 {
  var r = q;
  if (a > 0.) {
    let i = 6 + 2 * i32(min(floor(f), 22.));
    for (var j = 0; j < 2; j++) {
      let h = mix(HANDS[i + j], HANDS[i + 2 + j], clamp(f - floor(min(f, 22.)), 0., 1.));
      if (length(q - h.xy) < .1) { r = curled(r, h, .12 + f * .0057, a); }
    }
  }
  return melt(r, 0., f, 23.);
}
// The one by itself (m: the moment's): 24 moments from each of what it does to the next, its head to the left in all of
// them, so what it turns as a whole is turned here (pose: that turn, then the moment and the last of its row)
fn pose(m: f32) -> vec4f {
  let j = clamp(floor(m), 0., 2.);
  let k = m - j;
  let turn = 1.57079633 * select(select(1. - k, 1., j < 1.5), k, j < .5);
  return vec4f(cos(turn), sin(turn), j * 24. + k * 23., j * 24. + min(floor(k * 23.), 22.) + 1.);
}
fn turned(q: vec2f, o: vec4f) -> vec2f { return vec2f(q.x * o.x - q.y * o.y, q.x * o.y + q.y * o.x); }
fn one(q: vec2f, m: f32) -> f32 {
  let o = pose(m);
  return melt(turned(q, o), 1456., o.z, o.w);
}
fn bones(q0: vec2f) -> f32 {
  let q = curled(curled(q0, HANDS[4], .25, 1.), HANDS[5], .25, 1.);
  return told(clamp((vec2f(q.x, -q.y) / FRAME + .5) * vec2f(1024., 640.), vec2f(.5), vec2f(1023.5, 639.5)) + vec2f(0., 800.));
}
// The one upright, facing us (0), and the one hanging by its chest (1): the same two, finer, for while it stays so
// The two it stays as, in pieces (tools/souls.py prints these): where each is on the body, two by two where in the picture,
// the joints (shoulders, elbows, hips, knees, the neck)
const UP = array<vec4f, 20>(vec4f(-0.135, -0.071, 0.135, 0.441), vec4f(-0.083, 0.315, 0.081, 0.525), vec4f(-0.213, 0.081, -0.021, 0.351), vec4f(-0.279, -0.131, -0.077, 0.197), vec4f(0.019, 0.081, 0.217, 0.351), vec4f(0.077, -0.129, 0.283, 0.199), vec4f(-0.131, -0.309, 0.041, 0.077), vec4f(-0.135, -0.607, 0.015, -0.167), vec4f(-0.039, -0.307, 0.139, 0.077), vec4f(-0.013, -0.605, 0.139, -0.165), vec4f(1024.5, 800.5, 1889.5, 1058.5), vec4f(1690.5, 1058.5, 1322.5, 1058.5), vec4f(1788.5, 1058.5, 1425.5, 1058.5), vec4f(1662.5, 800.5, 1507.5, 800.5), vec4f(1848.5, 800.5, 1584.5, 800.5), vec4f(-0.0861, 0.2889, 0.0859, 0.2889), vec4f(-0.1503, 0.139, 0.1508, 0.1395), vec4f(-0.0431, 0.0069, 0.0429, 0.0069), vec4f(-0.06, -0.2375, 0.0679, -0.2368), vec4f(0.0019, 0.3709, 0., 0.));
const HUNG = array<vec4f, 20>(vec4f(-0.165, -0.037, 0.107, 0.421), vec4f(-0.257, 0.269, -0.025, 0.465), vec4f(-0.127, 0.091, 0.035, 0.371), vec4f(-0.131, -0.131, 0.015, 0.209), vec4f(-0.083, 0.097, 0.067, 0.381), vec4f(-0.065, -0.117, 0.127, 0.213), vec4f(-0.085, -0.257, 0.107, 0.129), vec4f(-0.103, -0.577, 0.107, -0.117), vec4f(-0.071, -0.237, 0.175, 0.135), vec4f(-0.023, -0.559, 0.175, -0.097), vec4f(1369.5, 800.5, 1024.5, 1246.5), vec4f(1607.5, 1058.5, 1149.5, 1058.5), vec4f(1530.5, 1058.5, 1224.5, 1058.5), vec4f(1750.5, 800.5, 1262.5, 800.5), vec4f(1024.5, 1058.5, 1161.5, 800.5), vec4f(-0.0311, 0.3084, -0.0149, 0.3173), vec4f(-0.0681, 0.1496, -0.0039, 0.1545), vec4f(0.01, 0.0575, 0.0193, 0.064), vec4f(0.0374, -0.1864, 0.1043, -0.1664), vec4f(-0.102, 0.3523, 0., 0.));
// Each hand's knuckles, its way and its thumb's side (tools/souls.py prints these too): the two it stays as (near, far),
// the skeleton's, then the 24 moments of the lifting's
const HANDS = array<vec4f, 54>(vec4f(-0.1945, -0.0406, -1.8675, 1.0000), vec4f(0.1968, -0.0393, -1.2217, -1.0000), vec4f(-0.0583, -0.0352, -1.4661, 1.0000), vec4f(0.0551, -0.0209, -1.2217, 1.0000), vec4f(0.0230, -0.0468, -0.1571, 1.0000), vec4f(-0.0399, -0.1379, -0.5585, 1.0000), vec4f(0.0757, -0.0060, 0.0698, 1.0000), vec4f(0.0874, 0.0072, 0.0698, 1.0000), vec4f(0.0702, -0.0079, 0.0599, 1.0000), vec4f(0.0820, -0.0004, 0.0425, 1.0000), vec4f(0.0625, -0.0099, 0.0501, 1.0000), vec4f(0.0740, -0.0080, 0.0152, 1.0000), vec4f(0.0576, -0.0118, 0.0402, 1.0000), vec4f(0.0686, -0.0156, -0.0121, 1.0000), vec4f(0.0490, -0.0136, 0.0304, 1.0000), vec4f(0.0590, -0.0230, -0.0395, 1.0000), vec4f(0.0413, -0.0144, 0.0205, 1.0000), vec4f(0.0501, -0.0293, -0.0668, 1.0000), vec4f(0.0430, -0.0168, 0.0106, 1.0000), vec4f(0.0502, -0.0371, -0.0941, 1.0000), vec4f(0.0405, -0.0175, 0.0008, 1.0000), vec4f(0.0459, -0.0432, -0.1214, 1.0000), vec4f(0.0356, -0.0182, -0.0091, 1.0000), vec4f(0.0388, -0.0493, -0.1487, 1.0000), vec4f(0.0370, -0.0197, -0.0190, 1.0000), vec4f(0.0376, -0.0560, -0.1761, 1.0000), vec4f(0.0339, -0.0205, -0.0288, 1.0000), vec4f(0.0317, -0.0619, -0.2034, 1.0000), vec4f(0.0320, -0.0219, -0.0387, 1.0000), vec4f(0.0267, -0.0683, -0.2307, 1.0000), vec4f(0.0345, -0.0237, -0.0486, 1.0000), vec4f(0.0258, -0.0749, -0.2580, 1.0000), vec4f(0.0320, -0.0249, -0.0584, 1.0000), vec4f(0.0196, -0.0808, -0.2853, 1.0000), vec4f(0.0330, -0.0274, -0.0683, 1.0000), vec4f(0.0166, -0.0877, -0.3126, 1.0000), vec4f(0.0294, -0.0286, -0.0782, 1.0000), vec4f(0.0088, -0.0932, -0.3400, 1.0000), vec4f(0.0287, -0.0305, -0.0880, 1.0000), vec4f(0.0036, -0.0992, -0.3673, 1.0000), vec4f(0.0276, -0.0323, -0.0979, 1.0000), vec4f(-0.0022, -0.1049, -0.3946, 1.0000), vec4f(0.0304, -0.0351, -0.1078, 1.0000), vec4f(-0.0044, -0.1114, -0.4219, 1.0000), vec4f(0.0291, -0.0371, -0.1176, 1.0000), vec4f(-0.0109, -0.1168, -0.4492, 1.0000), vec4f(0.0274, -0.0391, -0.1275, 1.0000), vec4f(-0.0181, -0.1221, -0.4766, 1.0000), vec4f(0.0270, -0.0418, -0.1373, 1.0000), vec4f(-0.0241, -0.1277, -0.5039, 1.0000), vec4f(0.0248, -0.0440, -0.1472, 1.0000), vec4f(-0.0321, -0.1326, -0.5312, 1.0000), vec4f(0.0230, -0.0468, -0.1571, 1.0000), vec4f(-0.0399, -0.1379, -0.5585, 1.0000));
// A hand's fingers curled (h: one of HANDS; grip: how far they close, below 0 open; a: how much of it, 0 the hand as
// drawn): each finger about its own knuckle, then its two outer joints a little more, each finger a moment after the one
// before it, from the first to the little one; closing shortens it, as a finger curling in seen from the palm's side. The
// thumb its own way, about its root. Everything else is left where it is
fn curled(q: vec2f, h: vec4f, grip: f32, a: f32) -> vec2f {
  let d = vec2f(cos(h.z), sin(h.z));
  let n = vec2f(-d.y, d.x) * h.w;
  let v = q - h.xy;
  let along = dot(v, d);
  let across = dot(v, n);
  // (the fingers: from past the little one's side to the first's, the thumb's beyond; up to their tips)
  let fm = smoothstep(.042, .036, -across) * smoothstep(.020, .015, across) * smoothstep(.075, .065, along);
  let c = a * (grip * .42 + .10 * sin(g.time * .9 + across * 110.)) * fm;
  var r = about(q, h.xy + n * across, -h.w * c * .55 * smoothstep(-.004, .006, along));
  let u = r - h.xy;
  r = about(r, h.xy + d * .022 + n * dot(u, n), -h.w * c * .7 * smoothstep(.016, .026, dot(u, d)));
  r += d * max(dot(r - h.xy, d), 0.) * max(c, 0.) * .45;
  let th = a * (grip * .30 + .08 * sin(g.time * .7 + 1.9)) * smoothstep(.016, .021, across) * smoothstep(.012, .006, along) * smoothstep(-.045, -.036, along) * smoothstep(.04, .03, across);
  return about(r, h.xy - d * .026 + n * .0188, -h.w * th);
}
fn bit(q: vec2f, b: vec4f, at: vec2f) -> f32 {
  let c = clamp(q, b.xy, b.zw);
  return told(vec2f(c.x - b.x, b.w - c.y) * 500. + at) + length(q - c);
}
// (q, seen by what has turned by a about o)
fn about(q: vec2f, o: vec2f, a: f32) -> vec2f {
  let v = q - o;
  return o + vec2f(v.x * cos(a) + v.y * sin(a), v.y * cos(a) - v.x * sin(a));
}
fn melded(a: f32, b: f32, k: f32) -> f32 {
  let m = max(k - abs(a - b), 0.) / k;
  return min(a, b) - m * m * k * .25;
}
// A body of those pieces, each turned about its joint. arms, legs: the near one's upper part and the rest of it, then the far
// one's; up: how far each leg's drawn up; k: how softly its arms meet it; grip: how far its fingers close, and how much
// (none as it comes to the pictures and goes back to them)
struct Held { q: vec2f, arms: vec4f, legs: vec4f, up: vec2f, head: f32, k: f32, grip: vec2f };
// (these tables read where they are, never copied into a variable to be read there: a copy is memory of its own for every
// pixel on the card — of all the backgrounds this one asked for the most, and on a few PCs the app fell over on it)
fn part(i: i32, hung: bool) -> vec4f { return select(UP[i], HUNG[i], hung); }
fn jointed(o: Held, hung: bool) -> f32 {
  let q = o.q;
  var d = melded(bit(q, part(0, hung), part(10, hung).xy), bit(about(q, part(19, hung).xy, o.head), part(1, hung), part(10, hung).zw), .011);
  var l = 9.;
  for (var i = 0; i < 4; i++) { // (the near leg and the far one, the near arm and the far one)
    let arm = i > 1;
    let far = i == 1 || i == 3;
    let j = select(6 + 2 * i, 2 * i - 2, arm);
    let root = select(part(17, hung), part(15, hung), arm);
    let bend = select(part(18, hung), part(16, hung), arm);
    let by = select(o.legs, o.arms, arm);
    let from_ = select(root.xy, root.zw, far);
    let turn = select(by.xy, by.zw, far);
    var a = about(q, from_, turn.x);
    if (!arm) { a.y = from_.y + (a.y - from_.y) * (1. + select(o.up.x, o.up.y, far)); }
    let at = part(10 + j / 2, hung);
    var b = about(a, select(bend.xy, bend.zw, far), turn.y);
    if (arm) { b = curled(b, HANDS[i - 2 + select(0, 2, hung)], o.grip.x, o.grip.y); }
    let e = melded(bit(a, part(j, hung), at.xy), bit(b, part(j + 1, hung), at.zw), .006);
    if (arm) { d = melded(d, e, o.k); continue; }
    l = min(l, e);
    if (far) { d = melded(d, l, .011); }
  }
  return d;
}
// Upright, and alive: its arms open as the stars rush by and sink again before the light lifts it, its legs tread slowly, it
// breathes, every joint a little after the one before it. r: how far it still is from it (below 0: coming, above: going)
fn standing(q0: vec2f, t: f32, r: f32) -> Held {
  let w = ease(61.6, 64.8, t) * (1. - ease(70.2, 74., t));
  let open = ease(61.8, 66.4, t) - ease(68.4, 74., t);
  let b = t * 1.3;
  var q = about(q0, vec2f(0.), max(-r, 0.) * .87);
  q.x /= 1. + w * .026 * sin(t * 1.7) * exp(-(q.y - .2) * (q.y - .2) * 70.);
  q.x -= w * .13 * sin(b * .6 + .4) * (q.y * q.y - .06);
  let arms = vec4f(-.58 * open - w * .12 * sin(b), .10 * open - w * .20 * sin(b - .9), .50 * open + w * .12 * sin(b + .6), -.04 * open + w * .20 * sin(b - .4));
  let tread = .5 + .5 * sin(b * .85 + vec4f(.6, 3.5, -.1, 2.8)); // (near, far; the same a little later)
  let legs = w * vec4f(-.02 - .15 * tread.x, .02 + .22 * tread.z, .02 + .15 * tread.y, -.02 - .22 * tread.w);
  let up = w * .16 * tread.xy;
  return Held(q, arms, legs, up, max(-r, 0.) * 1.7 + max(r, 0.) * 1.38 + w * .13 * sin(b * .7 + 2.), .022, vec2f(.35 - open, w));
}
// Hanging by its chest: its head, arms and legs swing under it, its chest rises and falls
fn hanging(q0: vec2f, t: f32, r: f32) -> Held {
  let w = ease(78.8, 81.6, t) * (1. - ease(86.6, 89.6, t));
  let b = t * 1.25;
  var q = about(q0, vec2f(0.), max(r, 0.) * 1.5);
  q.x -= w * .09 * sin(b * .6) * (q.y * q.y - .06);
  q.x /= 1. + w * .03 * sin(t * 1.7) * exp(-(q.y - .2) * (q.y - .2) * 70.);
  let arms = w * vec4f(.12 * sin(b), .15 * sin(b - .9), .11 * sin(b - .4), .15 * sin(b - 1.3));
  let legs = w * vec4f(.08 * sin(b * .8 + 2.), .10 * sin(b * .8 + 1.1), .07 * sin(b * .8 + 2.9), .10 * sin(b * .8 + 1.9));
  return Held(q, arms, legs, vec2f(0.), -abs(r) * 1.38 + w * .10 * sin(b * .7 + 1.), .009, vec2f(.3 - .9 * w, w));
}
// The light about an outline d away
fn halo(d: f32) -> f32 {
  let x = max(d, 0.);
  return (exp(-x / .010) * .52 + exp(-x / .034) * .34) * smoothstep(.1, .06, x);
}
// Specks of light adrift; `far` how small
fn specks(p: vec2f, cells: f32, r: f32, px: f32, seed: f32) -> f32 {
  let c = p * cells;
  let i = floor(c);
  let s = hl(i + seed);
  let o = (vec2f(hl(i + seed + 40.), hl(i + seed + 80.)) - .5) * .7;
  let d = length(c - i - .5 - o) / cells;
  return step(.72, s) * smoothstep(r * (s - .4) + px, 0., d) * (.6 + .4 * sin(g.time * (.6 + s) + s * 90.));
}
// One streak of light after another, rushing to a far point: hundreds, in fans of their own pace, length and weight. Each
// is there or not from the edge it comes in by to the one it leaves by: the first rush in, the last run out (t: the
// moment's; `edge` how far from the far point the window ends)
// What flies past is on a way of its own past us and off into the distance at F. How far off it is (z) goes up evenly, so
// it's quick and near by the edge it comes in at, and slows and shrinks as it goes.
// The stars: always there, hardly moving, till the view goes in and they rush by (gone: how far they've come; quick: how
// fast they go now)
fn stars(p: vec2f, F: vec2f, px: f32, edge: f32, gone: f32, quick: f32) -> vec3f {
  let v = p - F;
  let rho = length(v);
  let th = atan2(v.y, v.x);
  let z = edge / rho;
  let span = rho * rho / edge; // (a step of z, on the screen)
  let near = 1. / z;
  var col = vec3f(0.);
  let many = i32(2.5 + g.qf * .75);
  for (var i = 0; i < 4; i++) {
    if (i >= many) { break; }
    let fi = f32(i);
    let N = 13. * exp2(fi * .9);
    let c = th * N + fi * 3.7;
    let id = floor(c);
    let r0 = hl(vec2f(id, fi * 17. + 3.));
    let go = (.13 + .12 * hl(vec2f(id, fi * 17. + 9.))) * exp2(-fi * .45);
    let P = .42 * exp2(-fi * .5);
    let u = (gone * go - z) / P + r0 * 9.;
    let k = floor(u + .5);
    let r1 = hl(vec2f(id * 7. + fi, k));
    let far = mix(1.1, 4.6, r1 * r1); // (where it's too far off to be seen)
    if (z > far) { continue; }
    let r2 = hl(vec2f(id + 91. * fi, k * 3. + 1.));
    let r3 = hl(vec2f(id * 3. + 5., k + 40. * fi));
    let m = pow(r2, 7.); // (few of them are bright)
    let y = (fract(c) - .5 - (r3 - .5) * .5) / N * rho;
    let x = (u - k) * P * span;
    let size = (.0006 + .0010 * r3 + .0016 * m) * (.45 + near);
    let s = max(size, px * .62);
    let long = sqrt(1. + pow(.006 * go * quick * span / s, 2.)); // (what the eye keeps of one so quick: softly longer, fainter)
    let e = length(vec2f(x / long, y));
    let side = smoothstep(.5, .3, abs(fract(c) - .5)) * smoothstep(.5, .3, abs(u - k));
    let hue = mix(mix(g.c1.rgb, g.c2.rgb, smoothstep(.55, .95, r3)), g.ink.rgb, .45 + .4 * fract(r1 * 7.));
    let glow = 1. / (1. + e * e / (s * s * 9.));
    let alive = 1. + .22 * sin(g.time * (1.3 + 2.4 * r3) + r2 * 40.);
    col += hue * (exp(-e * e / (s * s)) * (size * size) / (s * s * sqrt(long)) * (.5 + 1.1 * m + .4 * r3) + glow * glow * (.03 + .55 * m)) * side * smoothstep(far, far * .78, z) * alive * (.35 + .75 * near);
  }
  return col;
}
// And comets among them
fn comets(p: vec2f, F: vec2f, px: f32, t: f32, edge: f32, quick: f32) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let v = p - F;
  let rho = length(v);
  let th = atan2(v.y, v.x);
  let z = edge / rho;
  let span = rho * rho / edge;
  let near = 1. / z;
  var col = vec3f(0.);
  // a burning head, and behind it threads of light, each of its own length, and the dust they leave
  let many = i32(2. + g.qf);
  for (var i = 0; i < 5; i++) {
    if (i >= many) { break; }
    let fi = f32(i);
    let big = exp2(-fi * .55);
    let N = 6.5 / big;
    let c = th * N + fi * 5.37;
    let id = floor(c);
    let r0 = hl(vec2f(id, fi * 31.));
    let go = (.34 + .26 * hl(vec2f(id, fi * 31. + 7.))) * quick;
    let P = 1.35;
    let u = (t * go - z) / P + r0 * 9.;
    let k = floor(u + .05);
    let x = (u - k) * P;
    let came = (1. + (k - r0 * 9.) * P) / go;
    let amt = ease(56.5, 62., came) * (1. - ease(69., 74.5, came));
    let r1 = hl(vec2f(id * 7. + fi, k));
    let r2 = hl(vec2f(id + 91. * fi, k * 3. + 1.));
    let r3 = hl(vec2f(id * 5. + 11., k * 7. + fi));
    if (r1 > amt * mix(.5, .72, smoothstep(.0, .3, th))) { continue; }
    let far = 1. / max(z + x, .2); // (its head: 1 as it comes in, less and less)
    let xs = rho - edge * far; // (how far behind the head, on the screen)
    let y = (fract(c) - .5 - (r2 - .5) * .45) / N * rho;
    let w = .0062 * big * (.5 + r3 * .9) * (.25 + far);
    let a = x / (.16 + .42 * r2 * (.5 + .5 * big)); // (along the tail: 1 its end)
    let side = smoothstep(.5, .34, abs(fract(c) - .5));
    let hue = mix(C1, C2, smoothstep(.6, .95, r3));
    let alive = 1. + .12 * sin(g.time * 19. + r1 * 60.) + .10 * sin(g.time * 31. + r2 * 40.);
    let e = length(vec2f(select(xs * .3, -xs * 1.1, xs < 0.), y));
    var light = INK * exp(-e * e / (w * w)) * 1.7 * alive + mix(hue, INK, .35) * exp(-e / (w * 2.2)) * .75 * alive + hue * .10 / (1. + e * e / (w * w * 30.));
    if (a > 0. && a < 1.35) {
      let f1 = n(vec2f(y / w * 1.5 + r1 * 50., x * 4. + r2 * 70.));
      let f2 = n(vec2f(y / w * 4.6 + r2 * 50., x * 13. + r1 * 30.));
      let left = max(1. - a * (.75 + .9 * f1), 0.);
      let wide = w * (.8 + 1.5 * a);
      let in_ = exp(-y * y / (wide * wide));
      light += mix(mix(hue, INK, left * left * .75), hue, a) * in_ * left * left * (.16 + 1.5 * f1 * f2) * 1.15;
      light += INK * exp(-y * y / (w * w * .05 + px * px)) * pow(left, 5.) * .5;
      // (the dust stays where it was shed, going out)
      let cell = vec2f(z * 46., th * 340. / big);
      let h0 = hl(floor(cell) + fi * 13.);
      let at = (fract(cell) - .5 - (vec2f(hl(floor(cell) + 3.), hl(floor(cell) + 8.)) - .5) * .5) * vec2f(span / 46., rho * big / 340.);
      let grain = max(.0011 * near, px * .6);
      light += mix(hue, INK, .6) * exp(-dot(at, at) / (grain * grain)) * step(.62, h0) * exp(-y * y / (wide * wide * 4.)) * max(1. - a / 1.35, 0.) * smoothstep(0., .08, a) * (.5 + .5 * sin(g.time * 7. * h0 + h0 * 90.)) * .9;
    }
    col += light * side * (.3 + .8 * near);
  }
  return col;
}
// The light the figure keeps from q, the light coming along e: the longer its way through the body, the less is left; the
// body's edge the softer the further off it is, and the steps as long as that edge is soft, so none of them shows
fn shade(q: vec2f, e: vec2f, m: f32) -> f32 {
  let b = -dot(q, e); // (where the way there comes closest to its middle)
  if (b < -.6 || length(q + e * b) > .68) { return 0.; }
  let o = pose(m);
  let Q = turned(q, o);
  let E = turned(e, o);
  let w0 = .016 + .085 * max(.02, b - .64);
  let grow = exp(log((.016 + .085 * (b + .64)) / w0) / 24.);
  var w = w0 * sqrt(grow);
  var way = 0.;
  for (var i = 0; i < 24; i++) {
    let d = melt(Q + E * (w - .016) / .085, 1456., o.z, o.w);
    let soft = min(w, .096);
    way += ease(soft, -soft, d) * w;
    w *= grow;
  }
  return 1. - exp(-way * log(grow) / .085 / .024);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let W = mix(INK, vec3f(1.), .6);
  let p = uv / g.f.x;
  let hw = .5 * g.bres.x / g.bres.y;
  let px = 1. / g.bres.y;
  let T = g.time;
  let beat = g.bass;
  let w = moment();
  var col = g.c0.rgb * .55;

  // the dust of space: the nearer of it passes quicker as the view goes in, and all of it goes by with the light
  let gone = 1.5 * (rounds() + ease(56., 84., w.t));
  let drift = vec2f(T * .003 + gone, -T * .004 + gone * .2);
  let o = p - w.at.xy * w.near;
  col += mix(C1, INK, .5) * (specks(o * exp(-.22 * w.near) + drift, 22., .0020, px, 3.) * .42 + specks(o * exp(-.5 * w.near) + drift * 1.8, 13., .0030, px, 9.) * .48);

  // the souls on their way up
  if (w.near < .98) {
    for (var k = -1.; k < 5.5; k += 1.) {
      let s = life(k);
      let c = seen(s, w);
      let q0 = (p - c.xy) / c.z;
      let id = who(k);
      if (abs(q0.x) > .74 || abs(q0.y) > .5 || alone(id, w)) { continue; }
      let q = sway(q0, id);
      let ap = px * .75 / c.z;
      var light = vec3f(0.);
      if (s < 2.05) {
        // the body, out of the dark: light gathers along it till it's whole; it lifts; the skin turns to mist about the bones
        let come = ease(-.62, -.04, s);
        let d = flesh(q, 23. * ease(.04, 1.02, s), 1.) + (1. - come) * (.052 + .05 * (n(q * 13. + id * 3.) - .5));
        let thin = ease(1.18, 1.62, s);
        let gone = ease(1.5, 2.02, s);
        let in_ = smoothstep(ap, -ap, d);
        let mist = .75 + .5 * n(q * 16. + vec2f(T * .3, -T * .5));
        light += mix(skin(d), mix(C1, W, .25) * .30 * mist, thin) * in_ * (1. - gone) * come * come;
        light += mix(C1, W, .45) * exp(-abs(d) / .006) * thin * (1. - gone) * .8 * mist;
        light += mix(C1, W, .4 * exp(-max(d, 0.) / .012)) * halo(d) * (1. - in_) * come * (1. - gone) * (1. + beat * .5);
      }
      if (s > 1.1 && s < 3.4) {
        let d = bones(q);
        let left = 1. - smoothstep(-.07, .05, s - loose(q, id) + .10 * (n(q * 70.) - .5));
        let in_ = smoothstep(ap, -ap, d) * left * ease(1.04, 1.32, s);
        light += (W - light) * in_;
        light += mix(C1, W, .4 * exp(-max(d, 0.) / .012)) * halo(d) * (1. - smoothstep(-.16, .10, s - loose(q, id))) * (1. - smoothstep(ap, -ap, d)) * .8 * ease(1.35, 2., s) * (1. + beat * .5);
      }
      if (s > 2.9) {
        // the light of a galaxy: its heart, and what lies between its points
        let m = ease(3.1, 4.9, s) * (1. - smoothstep(5.2, 5.95, s));
        let tip = -.2 * m;
        let v = vec2f(q0.x * cos(tip) + q0.y * sin(tip), (q0.y * cos(tip) - q0.x * sin(tip)) / mix(1., .40, m));
        let r = length(v);
        let a = atan2(v.y, v.x) - log(.56 / (r + .02)) * 7.6 - .95 * max(s - 2.9, 0.);
        let arm = .5 + .5 * cos(2. * a);
        light += (mix(C1, C2, smoothstep(.1, .42, r)) * (.10 + .30 * arm * arm) * exp(-r * 4.2) * smoothstep(.62, .30, r) + mix(C1, W, .75) * exp(-r * r * 150.) * .75 + mix(C1, W, .3) * exp(-r * 13.) * .34) * m * (1. + beat * .7);
      }
      col += light;
    }
  }

  let O = vec2f(hw * .5, 0.);
  let calm = 1. - .5 * exp(-dot(p * vec2f(2.1, 4.), p * vec2f(2.1, 4.)));
  let quick = max(hw / .9, 1.); // (a wider window's crossed as soon)
  let F = vec2f(-hw - .85, -.2);
  let rushed = clamp((w.t - 50.) / 36., 0., 1.);
  col += stars(p, F, px, length(vec2f(2. * hw + .85, .7)), (clock() * .07 + 22. * (rounds() + ease(50., 86., w.t))) * quick, (.07 + 3.67 * rushed * (1. - rushed)) * quick) * mix(calm, 1., .4);
  if (w.t > 56. && w.t < 87.) {
    let v = p - F;
    let rho = length(v);
    let th = atan2(v.y, v.x);
    let edge = length(vec2f(2. * hw + .85, .7));
    // the clouds far behind, going the same way, slower: in by the one edge, out by the other
    let to = edge - rho;
    let there = ease(0., 1.5, (w.t - 56.5) * .6 * quick - to) * (1. - ease(0., 1.5, (w.t - 71.) * .5 * quick - to));
    if (there > 0.) {
      var c = vec2f(log(rho) * 3.4 + T * .05, th * 3.4);
      c += (vec2f(n(c * 2.1 + 3.), n(c * 2.1 + 17.)) - .5) * .9;
      let a = fbm(c * 1.5);
      let b = fbm(c * 3.7 + 5.);
      let top = smoothstep(.02, .30, th);
      let bot = smoothstep(.0, -.14, th) * .7;
      let thread = 1. - abs(2. * b - 1.);
      let cloud = (top + bot) * smoothstep(.30, .72, a) * (.30 + 1.15 * thread * thread * b);
      col += (mix(C1, C2, smoothstep(.40, .62, n(c * 1.1 + 40.)) * .8) * cloud * .85 + mix(C1, INK, .6) * cloud * cloud * cloud * .5) * there * calm;
    }
    col += comets(p, F, px, w.t, edge, quick) * mix(calm, 1., .4) * (1. + beat * .4);
  }

  var lit = 0.;
  if (w.t > 71. && w.t < LOOP) {
    // the beam: shafts fanning out of a light beyond the upper right corner, each slowly brightening and dying. Its light
    // comes down from there, and the last of it goes the same way
    let L = vec2f(hw + .16, .64);
    let v = L - p;
    let rho = length(v);
    let on = (w.t - 72.) * .5 * quick + .3;
    let off = (w.t - 86.5) * .5 * quick + .3;
    let there = ease(0., 1.5, on - rho) * (1. - ease(0., 1.5, off - rho));
    let mid = length(L - w.at.xy);
    lit = ease(0., 1.5, on - mid) * (1. - ease(0., 1.5, off - mid));
    if (there > 0.) {
      let e = v / rho;
      let o = L - O;
      let th = atan2(v.y, v.x) - atan2(o.y, o.x);
      let f1 = n(vec2f(th * 9. + 20., T * .11));
      let f2 = n(vec2f(th * 24. + 50., T * .17 + 5.));
      let f3 = n(vec2f(th * 70. + 90., T * .23 + 9.));
      let shafts = .34 + 1.05 * smoothstep(.25, .8, f1 * .5 + f2 * .5) * (.75 + .45 * f3);
      let wide = exp(-pow(abs(th + .02) / .4, 3.)) * (.72 + .5 * exp(-th * th * 45.));
      let fall = 1.5 * exp(-rho * 1.) + .3 * exp(-rho * rho * 6.);
      // (motes of dust, lit)
      let mote = specks(p - vec2f(T * .011, T * .016), 30., .002, px, 51.) + specks(p - vec2f(T * .02, T * .027), 15., .0028, px, 61.);
      let P = (p - w.at.xy) / w.at.z;
      let dark = shade(about(P, vec2f(0.), w.roll), about(e, vec2f(0.), w.roll), w.m) * smoothstep(1.7, .3, length(P));
      let I = wide * fall * shafts * (1. - .88 * dark) * there * (1. + beat * .35);
      let near = exp(-rho * 1.7);
      col += (mix(mix(C1, C2, smoothstep(.3, .7, f2) * .6), INK, clamp(near * 1.1 + I * .6, 0., 1.)) * I * 1.15 + INK * mote * I * .9) * mix(1., calm, .5);
    }
  }
  // the one the view goes in to
  let q0 = (p - w.at.xy) / w.at.z;
  if (w.t >= LEFT - STEP && abs(q0.x) < .74 && abs(q0.y) < .74) {
    let q = about(sway(q0, mix(w.a, w.b, ease(58., 94., w.t))), vec2f(0.), w.roll);
    var d: f32;
    if (w.t < 55.6) {
      d = flesh(q, 23. * ease(.04, 1.02, pace((w.t - LEFT + STEP) / STEP)), 1. - ease(53.6, 55.6, w.t));
    } else {
      // (as it comes to one of the two it stays as, its pieces take over: they're what moves there)
      let which = clamp(round(w.m), 1., 2.);
      let r = w.m - which;
      let its = smoothstep(.10, .05, abs(r));
      if (its < 1.) { d = one(q, w.m); }
      if (its > 0.) {
        var o: Held;
        if (which < 1.5) { o = standing(q, w.t, r); } else { o = hanging(q, w.t, r); }
        let e = jointed(o, which > 1.5);
        d = select(mix(d, e, its), e, its >= 1.);
      }
    }
    let ap = px * .75 / w.at.z;
    let in_ = smoothstep(ap, -ap, d);
    col += mix(C1, W, .4 * exp(-max(d, 0.) / .012)) * halo(d) * (1. - in_) * mix(1., .6, lit) * (1. + beat * .5) * hush();
    // (light, not paper: its edge takes the mood's colour)
    col = mix(col, skin(d) * mix(1., clamp(.93 + q.y * .25 + q.x * .1, .78, 1.), lit), in_);
  }
  return col;
}

//# Black Hole
// Black hole: a perfectly black disc in a hair-thin ring of light, and round it a wide, thin disk of glowing gas seen
// almost edge-on, its far side bent up over the top and round underneath; hundreds of fine streaks orbit in it, fast
// near the middle. Each ray's orbit round the hole is followed by its angle (u = 1 / distance, u'' = 1.5 u² - u, the
// hole's own radius the unit), so it meets the disk's plane at angles known beforehand: exact, and no seam anywhere.
const VIG = false;
const BH_IN = 2.75;  // the disk's edges
const BH_OUT = 11.5;
const BH_D = 27.;    // how far away we are
// (streaks: rows of noise round the hole, each row turning at its own pace, so nothing ever winds up)
fn bhRow(j: f32, a: f32, K: f32, f: f32, seed: f32) -> f32 {
  let r = exp((j + .5) / f);
  let x = fract(a - g.time * .62 * pow(r, -1.5) + hl(vec2f(j, seed + 7.))) * K;
  let i = floor(x);
  let w = x - i;
  return mix(hl(vec2f(i + seed * 64., j)), hl(vec2f(fmod(i + 1., K) + seed * 64., j)), w * w * (3. - 2. * w));
}
fn bhStreak(lr: f32, a: f32, f: f32, K: f32, seed: f32) -> f32 {
  let y = lr * f;
  let j = floor(y);
  let w = y - j;
  return mix(bhRow(j, a, K, f, seed), bhRow(j + 1., a, K, f, seed), w * w * (3. - 2. * w));
}
// (the disk at a point of its plane, seen along v: its light, and how much it hides. foot: a pixel there, across the rows)
fn bhDisk(q: vec2f, v: vec3f, pw: f32) -> vec4f {
  let r = length(q);
  if (r < BH_IN * .9 || r > BH_OUT * 1.12) { return vec4f(0.); }
  let e = q / r;
  let a = atan2(q.y, q.x) / 6.2831853;
  let lr = log(r);
  let along = dot(e, v.xz) / max(abs(v.y), .03);
  let foot = pw * sqrt(1. + along * along) / r;
  let s0 = bhStreak(lr, a, 7., 5., 1.);
  let s1 = bhStreak(lr, a, 24., 9., 2.);
  let s2 = mix(.5, bhStreak(lr, a, 62., 15., 3.), smoothstep(1., .35, foot * 62.));
  let s3 = mix(.5, bhStreak(lr, a, 150., 22., 4.), smoothstep(1., .35, foot * 150.));
  let s = s0 * .3 + s1 * .3 + s2 * .24 + s3 * .2;
  let x = (r - BH_IN) / (BH_OUT - BH_IN);
  let body = smoothstep(-.015, .05, x) * smoothstep(1.1, .4, x + (s0 - .5) * .5 + (s1 - .5) * .25);
  let dens = body * (.12 + 1.5 * smoothstep(.26, .85, s));
  // the side turning toward us is brighter and hotter
  let beta = .72 / sqrt(2. * (r - 1.));
  let to = dot(vec2f(-e.y, e.x), -v.xz);
  let dop = sqrt(1. - beta * beta) / (1. - beta * to);
  let heat = pow(BH_IN / r, .95) * pow(dop, 1.5) * (.34 + 1.15 * s);
  var c = mix(g.c2.rgb * .8, g.c1.rgb, smoothstep(.16, .5, heat));
  c = mix(c, g.ink.rgb, smoothstep(.62, 1.45, heat) * .95);
  return vec4f(c * dens * (.3 + 1.05 * heat * heat + .7 * heat) * pow(dop, 1.1), 1. - exp(-dens * 2.6));
}
fn bh3(p: vec3f) -> f32 {
  let i = floor(p);
  var f = p - i;
  f = f * f * (3. - 2. * f);
  let o = i.xy + i.z * vec2f(57., 113.);
  let o2 = o + vec2f(57., 113.);
  let u = mix(mix(hl(o), hl(o + vec2f(1., 0.)), f.x), mix(hl(o + vec2f(0., 1.)), hl(o + vec2f(1., 1.)), f.x), f.y);
  let v = mix(mix(hl(o2), hl(o2 + vec2f(1., 0.)), f.x), mix(hl(o2 + vec2f(0., 1.)), hl(o2 + vec2f(1., 1.)), f.x), f.y);
  return mix(u, v, f.z);
}
// (the sky: a band of milky light in the bent direction d, and stars on the six faces of a cube in the straight one
// sd, so each star stays a round point and never a bent streak — the user's word: stars are points, never lines)
fn bhSky(d: vec3f, sd: vec3f, pa: f32) -> vec3f {
  let m = abs(sd);
  var q = vec2f(0.);
  var face = 0.;
  if (m.x >= m.y && m.x >= m.z) { q = sd.yz / m.x; face = select(1., 2., sd.x > 0.); }
  else if (m.y >= m.z) { q = sd.xz / m.y; face = select(3., 4., sd.y > 0.); }
  else { q = sd.xy / m.z; face = select(5., 6., sd.z > 0.); }
  var col = vec3f(0.);
  for (var i = 0; i < 3; i++) {
    let N = 22. * exp2(f32(i) * .9);
    let w = (q + 1.) * N;
    let id = floor(w) + face * 200. + f32(i) * 37.;
    let k = hl(id);
    if (k > .62) { continue; }
    let o = fract(w) - .5 - (vec2f(hl(id + 911.), hl(id + 1733.)) - .5) * .6;
    let b = pow(k / .62, 7.);
    let s = pa * (.75 + .9 * b);
    let dd = dot(o, o) / (N * N);
    let tint = mix(select(g.c1.rgb, g.c2.rgb, fract(k * 31.) > .5), g.ink.rgb, .55);
    col += tint * (exp(-dd / (s * s)) * (.16 + 1.2 * b) + b * .05 * exp(-sqrt(dd) / (pa * 4.)));
  }
  let hgt = dot(d, normalize(vec3f(.42, .82, -.2))) + .02;
  let cl = bh3(d * 7.) * .42 + bh3(d * 16. + 3.) * .28 + bh3(d * 37. + 9.) * .18 + bh3(d * 80.) * .12;
  let band = exp(-hgt * hgt * 38.);
  let dust = smoothstep(.36, .6, cl - .1 * exp(-hgt * hgt * 400.));
  return col * (.7 + .9 * band) + mix(g.c2.rgb, g.c1.rgb, cl) * band * (.015 + .58 * cl * cl * dust);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let ax = g.bres.x / g.bres.y;
  let fit = clamp(ax / 1.78, .62, 1.12); // as wide as the window lets it be
  let roll = .17 + .03 * sin(T * .07);
  let p1 = (uv / g.f.x - vec2f(.04 + .012 * sin(T * .11), .03)) / fit;
  let p = vec2f(p1.x * cos(roll) + p1.y * sin(roll), p1.y * cos(roll) - p1.x * sin(roll));
  let F = 2.12;
  let px = 1. / (g.bres.y * fit * F); // a pixel's angle
  let el = .125 + .022 * sin(T * .09);
  let az = T * .012;
  let e1 = vec3f(sin(az) * cos(el), sin(el), cos(az) * cos(el)); // toward us, from the hole
  let right = vec3f(cos(az), 0., -sin(az));
  let up = cross(e1, right);
  let d = normalize(right * p.x + up * p.y - e1 * F);
  let dr = dot(d, e1);
  let dp = d - e1 * dr;
  let sn = max(length(dp), 1e-5);
  let e2 = dp / sn;
  let b = BH_D * sn / sqrt(1. - 1. / BH_D); // how far from the middle it aims; 2.598 is the shadow's edge
  var u = 1. / BH_D;
  var w = -u * dr / sn;
  var ph = 0.;
  var next = atan2(e1.y, -e2.y); // where it meets the disk's plane, then each half turn on
  var col = vec3f(0.);
  var left = 1.;
  var sky = -1.;
  let steps = select(12, 18, g.qf > .9);
  for (var k = 0; k < 4; k++) {
    let hh = (next - ph) / f32(steps);
    var out = false;
    for (var i = 0; i < 18; i++) {
      if (i >= steps) { break; }
      let u0 = u;
      let a1 = 1.5 * u * u - u;
      let um = u + .5 * hh * w;
      let wm = w + .5 * hh * a1;
      let a2 = 1.5 * um * um - um;
      let un = u + .5 * hh * wm;
      let wn = w + .5 * hh * a2;
      let a3 = 1.5 * un * un - un;
      let ue = u + hh * wn;
      let we = w + hh * a3;
      u += hh * (w + 2. * wm + 2. * wn + we) / 6.;
      w += hh * (a1 + 2. * a2 + 2. * a3 + 1.5 * ue * ue - ue) / 6.;
      if (u <= 0.) { sky = ph + hh * u0 / (u0 - u); out = true; break; }
      if (u > 1.) { out = true; break; }
      ph += hh;
    }
    if (out) { break; }
    ph = next;
    next += 3.14159265;
    let rh = e1 * cos(ph) + e2 * sin(ph);
    let th = e2 * cos(ph) - e1 * sin(ph);
    let v = normalize(th - rh * w / u);
    let q = rh.xz / u;
    if (k > 1) { continue; } // (the third and on are the hair-thin ring itself, below)
    let thin = max(b - 2.6, .01); // (squeezed ever flatter toward the ring)
    let s = bhDisk(q, v, px * BH_D * select(1., 1. + .5 / thin, k > 0)) * select(1., smoothstep(.05, .22, thin), k > 0);
    col += left * s.rgb;
    left *= 1. - s.a;
    if (left < .02) { break; }
  }
  if (sky > 0.) {
    let dir = e1 * cos(sky) + e2 * sin(sky);
    col += left * bhSky(dir, d, px) * smoothstep(2.62, 3.1, b);
  }
  let mid = uv / g.f.x * vec2f(1.9, 6.);
  col *= (1. + .5 * g.bass) * (1. - .34 * exp(-dot(mid, mid))); // (calmer behind the words)
  // the ring of light on the shadow's edge, and the glow of it all
  let side = p.x / max(length(p), .001);
  let pb = px * BH_D;
  let rw = max(pb * 1.1, .014);
  let rd = b - 2.64;
  let ring = exp(-rd * rd / (rw * rw));
  let turn = 1. - .55 * side;
  col += left * mix(g.c1.rgb, g.ink.rgb, .75) * ring * turn * .95;
  let open = smoothstep(2.55, 2.75, b);
  let hot = p - vec2f(-.1, 0.);
  let glow = .15 * exp(-abs(rd) * 1.3) + .2 * exp(-length(hot * vec2f(1., 2.6)) * 3.2);
  col += mix(g.c2.rgb, g.c1.rgb, .65) * glow * open * turn * (.6 + .4 * g.f.w) * (1. + .9 * g.bass);
  col = g.c0.rgb * .25 * open + col * (.8 + .2 * g.f.w);
  // white where it's hottest, never a flat clip
  let m = max(col.r, max(col.g, col.b));
  let o = max(m - .6, 0.);
  return mix(col * select(1., (.6 + .4 * (1. - exp(-o * 1.6))) / max(m, 1e-4), o > 0.), g.ink.rgb, .85 * (1. - exp(-o * o * .25)));
}

//# Galaxy
// Galaxy: a great spiral in space, the view drifting round it, nearer and further, more from above and more along it. Its
// disk has a thickness: gas and dark dust in sheets one over another, each shifting against the next as the view moves,
// the dust of the upper ones standing dark before the light of the lower; two arms, the spurs off them, feathers of dust
// along their inner edges; a ball of old stars in its middle, half of it before the dust and half behind. And its stars
// are points, each with a place of its own in all three directions: the disk's, the arms' young ones, the clouds they're
// born in, the ball's, the swarms round it, and those between it and here, passing by.
const VIG = false;
const POINTS: u32 = 96000u;
const GX_W = 3.3; // how tightly the arms are wound
const GX_M = mat2x2f(1.6, 1.2, -1.2, 1.6);
fn gxRot(p: vec2f, a: f32) -> vec2f { return vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a)); }
// (a light of this colour, this bright: deeper in colour as it dims, and nearer the other accent)
fn gxGlow(c: vec3f, b: vec3f) -> vec3f {
  let dim = 1. - clamp(b, vec3f(0.), vec3f(1.));
  return c * mix(mix(vec3f(1.), c, dim), mix(g.c1.rgb, g.c2.rgb, .55) * 1.15, dim * .42) * b;
}
// the view: where the eye is, which way is on and up; where on the screen the middle is, how large, how it leans
struct Eye { o: vec3f, f: vec3f, u: vec3f, D: f32, core: vec2f, zoom: f32, lean: f32, spin: f32 };
fn gxEye() -> Eye {
  let T = g.time;
  let ax = g.bres.x / g.bres.y;
  var e: Eye;
  let c = .46 + .15 * sin(T * .047 + .4); // (how much from above)
  let s = sqrt(1. - c * c);
  e.D = 2.35 - .45 * sin(T * .036 + 1.2);
  e.o = vec3f(0., -s, c) * e.D;
  e.f = vec3f(0., s, -c);
  e.u = vec3f(0., c, s);
  e.zoom = clamp(ax / 1.78, .6, 1.25) * (1.12 + .16 * sin(T * .036 + 1.2));
  // (the middle up and to the right, clear of the words)
  e.core = vec2f(.225 * min(ax, 2.2) + .025 * sin(T * .041), .19 + .05 * smoothstep(1.3, .7, ax) + .02 * cos(T * .033));
  e.lean = .34 + .12 * sin(T * .029);
  e.spin = -T * .045;
  return e;
}
// (a point of space on the screen: where, and how far off, 1 at the middle)
fn gxSeen(e: Eye, x: vec3f) -> vec3f {
  let v = x - e.o;
  let z = dot(v, e.f) / e.D;
  return vec3f(gxRot(vec2f(v.x, dot(v, e.u)) / max(z, .001), e.lean) * e.zoom + e.core, z);
}
// the arms at a point of the plane: how far from the middle, its place as it lies and unwound, how far off an arm's
// middle (below 0: its inner edge), and how much of an arm, a spur and the whole disk is there
struct Arm { r: f32, q: vec2f, wa: f32, w: vec2f, d: f32, arm: f32, spur: f32, rim: f32, start: f32 };
fn gxArm(P: vec2f, spin: f32) -> Arm {
  var a: Arm;
  a.r = length(P);
  let lr = log(a.r + .012);
  a.q = gxRot(P, spin);
  a.wa = GX_W * lr;
  let U = gxRot(a.q, a.wa);
  a.w = vec2f(gnoise(a.q * 2.3 + 11.).x + .5 * gnoise(a.q * 5.1 + 3.).x, gnoise(U * 3.1 + 31.).x + .5 * gnoise(U * 7.3 + 5.).x);
  let th = atan2(U.y, U.x);
  let wob = a.w.x * 1.9 + a.w.y * 1.1;
  let ph = 2. * th + wob;
  a.d = ph - 6.2831853 * floor(ph / 6.2831853 + .5);
  let wd = select(1.3, .62, a.d < 0.) * mix(.8, 1.15, smoothstep(.1, .9, a.r));
  a.arm = exp(-a.d * a.d / (wd * wd));
  let ph2 = 3. * th + wob * 1.7 + lr * 2.6 + 1.;
  let d2 = ph2 - 6.2831853 * floor(ph2 / 6.2831853 + .5);
  a.spur = exp(-d2 * d2 / .6) * smoothstep(.16, .4, a.r);
  a.start = smoothstep(.05, .22, a.r);
  a.rim = smoothstep(1.5, .5, a.r + a.w.x * .6);
  return a;
}
// the threads at a point of a sheet: long ones along the arms, small ones across (both 0 to about 1)
fn gxThreads(q: vec2f, wa: f32, w: vec2f, lift: f32, oct: i32) -> vec2f {
  let U = gxRot(q, wa);
  var p = U * 3.6 + w * 1.6 + lift * vec2f(9., 5.);
  var long_ = 0.;
  var a = .55;
  for (var i = 0; i < 3; i++) {
    let m = gnoise(p);
    let x = 1. - 2.2 * sqrt(m.x * m.x + .0006);
    long_ += a * x * x;
    p = GX_M * p + 3.7;
    a *= .5;
  }
  p = q * 13. + w * .8 + long_ * .5 + lift * vec2f(-24., 31.);
  var fine = 0.;
  a = .5;
  for (var i = 0; i < oct; i++) {
    let m = gnoise(p);
    let x = 1. - 2.2 * sqrt(m.x * m.x + .0006);
    fine += a * x * x;
    p = GX_M * (p + m.yz * .07) + 1.9;
    a *= .56;
  }
  return vec2f(long_, fine);
}
// the dust there: a lane on an arm's inner edge, feathers off it, threads round the ball
fn gxDust(a: Arm, t: vec2f) -> f32 {
  let x = (a.d + 1.0 + (t.x - .45) * 1.7 + (t.y - .45) * .9) / .42;
  let lane = exp(-x * x) * smoothstep(.05, .2, a.r) * 2.5 * t.y * t.y;
  let feather = smoothstep(.38, .85, t.y * .85 + t.x * .22) * (exp(-a.d * a.d / 3.) * 1.1 + .28) * smoothstep(.06, .26, a.r);
  let ring = smoothstep(.42, .85, t.x * .6 + t.y * .5) * smoothstep(.36, .12, a.r) * smoothstep(.015, .06, a.r);
  return (lane * 2. + feather * 1.5 + ring * .9) * smoothstep(1.35, .6, a.r);
}
// (what dust lets through: the accent it's nearest to the longest)
fn gxThrough(dust: f32) -> vec3f { return exp(-dust * vec3f(1.5) * (1.12 - .42 * g.c1.rgb / max(max(g.c1.r, max(g.c1.g, g.c1.b)), .01))); }
// (a far galaxy)
fn gxFar(d0: vec2f, k: f32, px: f32) -> vec3f {
  let a = k * 40.;
  let d = vec2f(d0.x * cos(a) + d0.y * sin(a), (d0.y * cos(a) - d0.x * sin(a)) / mix(.22, .95, fract(k * 17.)));
  let r = sqrt(dot(d, d) + px * px);
  let arm = .5 + .5 * cos(2. * atan2(d.y, d.x) + 5. * log(r + .05));
  return mix(mix(g.c1.rgb, g.c2.rgb, fract(k * 5.)), g.ink.rgb, .5) * (exp(-r * 14.) * 1.1 + exp(-r * 4.5) * (.15 + .75 * arm * arm)) * smoothstep(1., .5, r);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let p0 = uv / g.f.x;
  let px = 1. / min(g.bres.y, 1440.);
  let e = gxEye();
  let s = gxRot((p0 - e.core) / e.zoom, -e.lean);
  let ray = e.f * e.D + vec3f(s.x, 0., 0.) + e.u * s.y;
  var col = vec3f(0.);
  var through = vec3f(1.);
  let warm = mix(C1, INK, .5);
  let young = mix(C2, INK, .3);
  var ballf = 1.;
  if (ray.z < -.02) {
    let P = e.o.xy - ray.xy * e.o.z / ray.z;
    let a = gxArm(P, e.spin);
    if (a.r < 2.1) {
      let oct = select(6, 4, g.qf < 2.5) - select(0, 1, g.qf < .9);
      let old = exp(-a.r * 2.3) * a.rim;
      let fall = exp(-a.r * 1.3) * a.rim;
      // the sheets, from the one nearest the eye down
      let low = g.qf < .9; // (a slower card: the two middle ones alone)
      for (var k = select(0, 1, low); k < select(4, 3, low); k++) {
        let h = vec4f(.05, .018, -.012, -.045)[k] * (.6 + .8 * a.r);
        let Pk = e.o.xy + ray.xy * (h - e.o.z) / ray.z;
        let qk = gxRot(Pk, e.spin);
        let th = gxThreads(qk, a.wa, a.w, h, oct);
        let n1 = gnoise(qk * 8. + a.w * .6 + h * 30.);
        let n2 = gnoise(qk * 19. + n1.yz * .3 + h * 60.);
        var puff = n1.x + .62 * n2.x;
        if (!low) {
          let n3 = gnoise(qk * 44. + n2.yz * .3 + h * 90.);
          let n4 = gnoise(qk * 103. + n3.yz * .25);
          puff += .46 * n3.x + .36 * n4.x;
          if (oct > 4) { puff += .3 * gnoise(qk * 241. + n4.yz * .2).x; }
        }
        let dust = gxDust(a, th) * vec4f(.3, .95, .8, .3)[k] * (.75 + .9 * max(puff, -.5));
        // (half its dust before its light, half behind)
        through *= gxThrough(dust * .5);
        let gas = (a.arm * 1.15 + a.spur * .6 + .1) * a.start * fall * max(.52 + 2.4 * puff, 0.) * vec4f(.2, .4, .36, .16)[k];
        let lit = old * .55 * vec4f(.3, .22, .22, .26)[k];
        let tint = mix(young, warm, clamp(.2 + old * 1.6 - a.w.x * .7, 0., 1.));
        col += through * (gxGlow(tint, vec3f(gas * 2.3)) + gxGlow(warm, vec3f(lit * (1. + .5 * puff))));
        through *= gxThrough(dust * .5);
      }
      // the ball of old stars: what's of it before the dust
      ballf = smoothstep(.05, -.06, P.y);
    }
  }
  let rb = length(s * vec2f(1., 1.35));
  let ball = exp(-rb * 7.5) * .85 + exp(-rb * rb * 420.) * .9 + exp(-rb * 28.) * .7;
  col += gxGlow(mix(warm, INK, exp(-rb * 14.) * .7), ball * mix(vec3f(1.), through, ballf)) * (1. + .6 * g.bass);
  col += mix(C1, C2, .35) * exp(-length(s * vec2f(1., 1.5)) * 3.4) * .12; // its glow
  // behind it all: the deep field, and far galaxies
  let clear = exp(-dot(col, vec3f(3.5))) * through;
  var bg = g.c0.rgb * .3;
  let sky = p0 + vec2f(T * .0016, T * .0007) + e.core * .3;
  for (var i = 0; i < 3; i++) {
    let N = 26. * exp2(f32(i) * .95);
    let room = smoothstep(.2, .1, N * px); // (too many for a small picture: none)
    if (room <= 0.) { break; }
    let w = sky * N;
    let id = floor(w) + f32(i) * 531.;
    let k1 = hl(id);
    if (k1 > .42) { continue; }
    let o = (fract(w) - .5 - (vec2f(hl(id + 911.), hl(id + 1733.)) - .5) * .7) / N;
    let b = pow(k1 / .42, 8.);
    let sz = (.7 + .7 * b) * px;
    let dd = dot(o, o);
    bg += room * mix(select(C1, C2, fract(k1 * 31.) > .5), INK, .6) * (exp(-dd / (sz * sz)) * (.16 + 1. * b) + b * .1 * exp(-sqrt(dd) / (px * 4.)));
  }
  let fw = sky * 4.2 + 40.;
  let fi = floor(fw);
  let fk = hl(fi + 3.);
  if (fk < .62) {
    let rad = mix(.05, .2, pow(hl(fi + 8.), 3.));
    let o = (fract(fw) - .5 - (vec2f(hl(fi + 21.), hl(fi + 34.)) - .5) * .6) / rad;
    if (dot(o, o) < 1.) { bg += gxFar(o, fk, 4.2 * px / rad) * .7; }
  }
  col += bg * clear;
  col *= (.78 + .22 * g.f.w) * (1. + .4 * g.bass);
  col *= gxCalm(p0);
  let m = max(col.r, max(col.g, col.b));
  let o = max(m - .6, 0.);
  return mix(col * select(1., (.6 + .4 * (1. - exp(-o * 1.8))) / max(m, 1e-4), o > 0.), INK, .85 * (1. - exp(-o * o * .6)));
}
// (calmer behind the words)
fn gxCalm(p: vec2f) -> f32 {
  let m = (p + vec2f(0., .02)) * vec2f(2.3, 6.5);
  return 1. - .45 * exp(-dot(m, m));
}
struct DO { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) col: vec3f, @location(2) @interpolate(flat) r: vec3f };
// The stars: a square each, where the star is now on the screen
@vertex fn vs_dots(@builtin(vertex_index) v: u32, @builtin(instance_index) ii: u32) -> DO {
  var o: DO;
  o.pos = vec4f(2., 2., 2., 1.); // (nowhere)
  if (f32(ii % 16u) > (4. + g.qf * 4.) * min(g.bres.y / 700., 1.)) { return o; } // (a slower card, a small picture: fewer)
  let T = g.time;
  let e = gxEye();
  let k = f32(ii);
  let h1 = hl(vec2f(k, 3.));
  let h2 = hl(vec2f(k, 17.));
  let h3 = hl(vec2f(k, 41.));
  let h4 = hl(vec2f(k, 73.));
  let h5 = hl(vec2f(k, 127.));
  let gauss = (h1 + h2 + h3 - 1.5) * 1.6;
  let kind = h5 * 100.;
  let W = mix(g.ink.rgb, vec3f(1.), .5);
  let px = 1. / min(g.bres.y, 1440.);
  var x: vec3f;
  var lum = .07 + 1.5 * pow(h4, 26.) + .3 * pow(h4, 5.);
  var size = .66 + .9 * pow(h4, 18.);   // (in pixels of the window)
  var soft = 0.;
  var tint = mix(g.c1.rgb, W, .6);
  var shown = vec3f(1.);
  if (kind < 78.) {
    // the disk's: 1 in 2 in an arm
    let inArm = kind < 46.;
    let cloud = kind < 1.4;             // (a cloud where stars are born)
    var r = -.36 * log(1. - h1 * .965) + .03;
    var a = h2 * 6.2831853;
    if (inArm) {
      // (its way round so that it's where an arm is: worked out twice, the second time with the arm's own wander there)
      r = .1 + 1.15 * pow(h1, .8);
      let off = select((h3 - .42) * 1.9, (h3 - .5) * .9 - .25, cloud);
      let side = floor(h2 * 2.) * 3.14159265;
      let w0 = GX_W * log(r + .012);
      var th = off * .5 + side;
      for (var i = 0; i < 2; i++) {
        let u = vec2f(cos(th), sin(th)) * r;
        let q = gxRot(u, -w0);
        let w = vec2f(gnoise(q * 2.3 + 11.).x + .5 * gnoise(q * 5.1 + 3.).x, gnoise(u * 3.1 + 31.).x + .5 * gnoise(u * 7.3 + 5.).x);
        th = (off - w.x * 1.9 - w.y * 1.1) * .5 + side;
      }
      a = th - w0;
      r *= 1. + gauss * .02;
    } else {
      a += T * .012 * (.5 / (r + .25) - .8); // (these go round at their own pace)
    }
    let P = vec2f(cos(a - e.spin), sin(a - e.spin)) * r;
    x = vec3f(P, gauss * select(.035, .016, inArm) * (.5 + r));
    let m = gxArm(P, e.spin);
    let dust = gxDust(m, gxThreads(m.q, m.wa, m.w, 0., 3));
    shown = gxThrough(dust * select(2., .5, x.z > .0)) * smoothstep(1.7, 1., m.r) * m.rim;
    tint = mix(select(g.c1.rgb, g.c2.rgb, inArm && h3 > .25), W, .25 + .6 * h2);
    lum *= select(.6, 1.6, inArm) * (.5 + .9 * exp(-r)) * smoothstep(.0, .34, r);
    if (cloud) {
      tint = mix(g.c2.rgb, W, .1 + .25 * h4 * h4);
      size = 3. + 13. * h4 * h4 * h4;
      lum = .2 + .35 * h3;
      soft = 1.;
    }
  } else if (kind < 88.) {
    // the ball's, and the swarms far round it
    let up = h2 * 2. - 1.;
    let a = h3 * 6.2831853;
    let far = kind > 87.3;
    let r = select(.3 * h1 * h1 + .01, .25 + 1.1 * h1, far);
    x = vec3f(sqrt(1. - up * up) * vec2f(cos(a), sin(a)), up * select(.62, .9, far)) * r;
    lum *= .35;
    if (far) { size = 1.6 + h4; lum = .4; soft = .5; }
    shown = select(vec3f(1.), gxThrough(gxDust(gxArm(x.xy, e.spin), vec2f(.45))), x.z < 0.);
  } else {
    // those between it and here, passing as the view drifts
    let box = vec3f(3.4, 2.2, 1.9);
    let c = fract(vec3f(h1, h2, h3) + vec3f(T * .0011, T * .0004, T * .0016)) - .5;
    x = e.o + e.f * (c.z + .62) * box.z + vec3f(1., 0., 0.) * c.x * box.x + e.u * c.y * box.y;
    shown = vec3f(smoothstep(.5, .4, abs(c.z)) * smoothstep(.5, .42, max(abs(c.x), abs(c.y))));
    tint = mix(select(g.c1.rgb, g.c2.rgb, h5 * 1000. % 1. > .6), W, .55);
    lum = .1 + 1.3 * pow(h4, 9.);
    size = .8 + 1.3 * pow(h4, 12.);
  }
  let c = gxSeen(e, x);
  if (c.z < .08) { return o; }
  size *= mix(1., clamp(1. / c.z, .6, 2.), .6);
  let rad = size * px;
  let glow = select(select(0., .2, lum > .7), 0., soft > 0.);
  let reach = select(rad * select(2.2, 9., glow > 0.), rad * 2.4, soft > 0.);
  let corner = vec2f(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
  let w = c.xy + corner * reach;
  o.pos = vec4f(2. * w / (1. - g.bass * .05) * vec2f(g.bres.y / g.bres.x, 1.), 0., 1.);
  o.uv = corner * reach / rad;
  o.r = vec3f(soft, glow, select(0., 1., kind >= 88.));
  let tw = 1. - .22 * sin(T * (.7 + h1 * 1.8) + h2 * 40.) * (1. - soft);
  o.col = tint * shown * lum * tw * gxCalm(c.xy) * (.78 + .22 * g.f.w) * (1. + .4 * g.bass);
  return o;
}
@fragment fn fs_dots(i: DO) -> @location(0) vec4f {
  let l = length(i.uv);
  let c = i.uv * i.uv;
  let fine = exp(-c.x * 2.5) * exp(-abs(i.uv.y) * .55) + exp(-c.y * 2.5) * exp(-abs(i.uv.x) * .55); // (its spikes)
  let pt = exp(-l * l * 1.1) + i.r.y * (exp(-l * .75) + i.r.z * fine * 1.6) * smoothstep(9., 5., l);
  let cloud = exp(-l * l * 1.3) * smoothstep(2.4, 1.4, l);
  return vec4f(i.col * mix(pt, cloud, step(.1, i.r.x)), 0.);
}

//# Nebula
// Nebula: flying slowly into a great cloud of glowing gas. Wall behind wall of it, each eaten open by the young stars
// burning in the gap: folds and pillars of dark dust that point at them, their edges lit bright, veils of both accents
// glowing between. Five sheets, each a real field of folds (its height above nothing is the dust's thickness, its slope
// the way its light falls), growing toward us until its opening has passed the window's edge, then far again — and the
// nearer it comes the finer its folds go on, down to the pixel, so it's as sharp near as far.
const VIG = false;
// (an accent lit this much: deeper in colour as it dims, and nearer the other accent, the way light through gas reddens)
fn nbGlow(c: vec3f, b: f32) -> vec3f {
  let dim = 1. - clamp(b, 0., 1.);
  return c * mix(mix(vec3f(1.), c, dim), mix(g.c1.rgb, g.c2.rgb, .6) * 1.15, dim * .5) * b;
}
struct Fold { x: f32, v: f32, g: vec2f, b: vec2f }; // (how thick it is there, its detail alone, the way it thickens — and by its broad shapes alone)
// (a sheet at q, `fine`: how many pixels to its unit)
fn nbFold(q: vec2f, o: vec2f, fine: f32) -> Fold {
  let r = length(q) + 1e-4;
  let e = q / r;
  let lr = log(r);
  let w = gnoise(q * 1.5 + o).yz * .3;
  // pillars: noise round the circle, hardly changing outward, so it draws out into fingers
  let v1 = vec2f(.5, .32);
  let v2 = vec2f(.8, -.6);
  let n1 = gnoise(e * 2.1 + o + lr * v1 + w * .5);
  let n2 = gnoise(e * 5.2 + o + lr * v2 + 9. + w);
  let turn = vec2f(-e.y, e.x);
  let g1 = (turn * dot(turn, n1.yz) * 2.1 + e * dot(v1, n1.yz)) / r;
  let g2 = (turn * dot(turn, n2.yz) * 5.2 + e * dot(v2, n2.yz)) / r;
  let open = .05 + .42 * smoothstep(-.35, .9, e.y + .3 * e.x); // wider open above
  let broad = (lr - log(.36 + open) + n1.x * 1.7 + n2.x * .8) * .8;
  var f: Fold;
  f.x = broad;
  f.v = .4;
  f.g = (e / r + g1 * 1.7 + g2 * .8) * .8;
  f.b = f.g;
  if (broad < -1.9) { return f; }
  // the folds: round heaps, each with smaller ones on it, drifting along the slope of the ones below
  var p = q * 2.9 + w * .7 + o;
  var z = vec2f(2.9, 0.); // (how far it's turned and grown by now, as one number of two parts)
  var a = .66;
  var v = 0.;
  var g = vec2f(0.);
  var size = fine / 2.9;
  for (var i = 0; i < 11; i++) {
    let k = smoothstep(1.4, 3.2, size); // (a fold smaller than the pixels: none)
    if (k <= 0.) { break; }
    let m = gnoise(p);
    let heap = sqrt(m.x * m.x + .0016);
    let mist = select(.4, .72, i < 2);
    v += a * k * mix(heap * 2.1 - .4, m.x * 1.5, mist);
    g += a * k * vec2f(dot(z, m.yz), z.x * m.z - z.y * m.y) * mix(m.x / heap * 2.1, 1.5, mist);
    if (i == 2) { f.b += g * 2.2; }
    p = mat2x2f(1.6, 1.2, -1.2, 1.6) * (p - m.yz * select(0., .035, i < 4)) + 1.7;
    z = vec2f(1.6 * z.x - 1.2 * z.y, 1.2 * z.x + 1.6 * z.y);
    if (broad > 1.5 && i > 6) { break; } // (deep in the dark)
    a *= select(.43, .6, i < 4);
    size *= .5;
  }
  f.x = broad + v * 2.2;
  f.v = v;
  f.g += g * 2.2;
  return f;
}
fn nbStar(d: vec2f, size: f32, spikes: f32, tint: vec3f, px: f32) -> vec3f {
  let r = length(d);
  let s = max(size * .0022, px * .8);
  let c = px * .8;
  let sp = exp(-d.x * d.x / (c * c)) * exp(-abs(d.y) * 26. / size) + exp(-d.y * d.y / (c * c)) * exp(-abs(d.x) * 26. / size);
  return g.ink.rgb * exp(-r * r / (s * s)) * 1.5 + tint * (sp * spikes * .7 + .0035 * size / (r + .006) * exp(-r * 9. / size));
}
// (a field of small sharp stars: N cells to the height, `some` of them with one)
fn nbDust(p: vec2f, N: f32, some: f32, seed: f32, px: f32) -> vec3f {
  let room = smoothstep(.2, .1, N * px); // (too many for a small picture: none)
  if (room <= 0.) { return vec3f(0.); }
  let w = p * N;
  let id = floor(w) + seed;
  let k1 = hl(id);
  if (k1 > some) { return vec3f(0.); }
  let o = (fract(w) - .5 - (vec2f(hl(id + 911.), hl(id + 1733.)) - .5) * .7) / N;
  let b = pow(k1 / some, 9.);
  let sz = (.72 + .8 * b) * px;
  let dd = dot(o, o);
  let tw = 1. - .3 * sin(g.time * (.8 + 2. * fract(k1 * 77.)) + k1 * 90.) * b;
  return room * mix(select(g.c1.rgb, g.c2.rgb, fract(k1 * 31.) > .5), g.ink.rgb, .65) * (exp(-dd / (sz * sz)) * (.2 + 1.5 * b) * tw + b * .14 * exp(-sqrt(dd) / (px * 5.)));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let ax = g.bres.x / g.bres.y;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let p0 = uv / g.f.x;
  let px = 1. / min(g.bres.y, 1440.); // (a star's smallest: a point as seen, however many pixels it's drawn with)
  let L = vec2f(.155 * min(ax, 2.4) + .015 * sin(T * .09), .2 + .012 * cos(T * .07)); // the young stars
  let turn = .06 * sin(T * .04);
  let s0 = p0 - L;
  let P = vec2f(s0.x * cos(turn) - s0.y * sin(turn), s0.x * sin(turn) + s0.y * cos(turn));
  let rL = length(P);
  let out = P / (rL + 1e-4);
  let near = exp(-rL * 1.3);
  // the sheets, the nearest first
  var col = vec3f(0.);
  var left = 1.;
  let X = T * .1;
  let k0 = floor(X);
  let fx = X - k0;
  for (var j = 4; j >= 0; j--) {
    if (left < .035) { break; }
    if (g.qf < .9 && j == 1) { continue; }
    let s = (f32(j) + fx) / 5.;            // 0 far, 1 here
    let here = smoothstep(0., .22, s) * smoothstep(1., .84, s);
    let seed = fmod(k0 - f32(j), 499.) + 1.;
    let o = seed * vec2f(17.3, 9.1);
    let big = exp(.45 - s * 2.05);
    let fine = min(g.bres.y, 1440.) / big * select(1., .45, g.qf < 1.5);
    let f = nbFold(P * big, o, fine);
    let x = f.x;
    let tone = smoothstep(-.2, .2, gnoise(P * big * 1.1 + o + 71.).x + f.v * .42 + .16 * sin(seed * 2.4));
    let A = mix(C2, C1, tone);
    let B = mix(C1, C2, tone);
    // gas streaming off the edge
    col += left * nbGlow(A, exp(min(x, 0.) * 3.) * (.05 + .55 * max(f.v + .25, 0.)) * here * exp(-rL * .9)) * exp(-max(x, 0.) * 1.6);
    if (x < -.12) { continue; }
    // the light on it: its slope toward the stars, and how far in from its edge it is, in pixels
    let steep = length(f.g) + 1e-4;
    let way = mix(f.b, f.g, .42);
    let face = dot(way, out) / (length(way) + 1e-4);          // 1: turned to the stars, -1: away
    let tilt = length(way) * .07;
    let lit = max((face * tilt * .93 + .3) / sqrt(1. + tilt * tilt), 0.);
    let d = x / steep * fine;
    let deep = smoothstep(0., 1.5, x);
    let soft = smoothstep(-.1, .22, x);
    let alpha = mix(soft, smoothstep(-1., 2.5, d), .4 * smoothstep(.1, .8, face)) * here * mix(.9, .99, s);
    let rim = (exp(-max(d, 0.) / 2.) * .4 + exp(-max(d, 0.) / 16.) * .45) * smoothstep(.0, .9, face);
    let hollow = clamp(.52 + f.v * 1.5, .08, 1.4); // (the light lost in its creases)
    let soak = exp(-max(x, 0.) * 2.9);           // (and how much of it reaches this far in)
    var dust = nbGlow(A, hollow * (.03 + .05 * (1. - s) + (soak * (.16 + 1.05 * lit * lit) + .1 * lit * lit) * (.3 + 1.1 * near)));
    dust += nbGlow(B, hollow * max(-face, 0.) * min(tilt, 1.) * .22);
    dust += mix(A, INK, .5) * (rim * (.25 + 1.3 * near) + pow(lit, 5.) * soak * soak * (.2 + 1. * near));
    dust = mix(dust, nbGlow(mix(C2, C1, .5 + .5 * tone), .5 * near), .34 * (1. - s)); // (the haze between it and here)
    col += left * alpha * dust * mix(1.15, .95, s);
    left *= 1. - alpha;
  }
  // far behind: the young stars' light on glowing veils, and small stars
  if (left > .02) {
    let d1 = gnoise(P * 1.5 + T * .012 + 3.);
    let d2 = gnoise(P * 3.3 - T * .018 + d1.yz * .22 + 13.);
    var q = P * 4.6 + vec2f(d1.x, d2.x) * .8;
    var v = 0.;
    var a = .5;
    for (var i = 0; i < 7; i++) {
      let m = gnoise(q);
      v += a * (.5 - sqrt(m.x * m.x + .002) * 1.3);
      q = mat2x2f(1.6, 1.2, -1.2, 1.6) * (q + m.yz * select(.0, .06, i < 3)) + 5.1;
      a *= .5;
    }
    let veil = smoothstep(.0, .62, v * 1.15 + d2.x * .42 + d1.x * .3) * (.55 + 1.1 * max(v, 0.));
    var bg = g.c0.rgb * .4 + nbGlow(mix(C2, C1, smoothstep(-.16, .16, d1.x * .8 + d2.x * .6)), (veil * veil * .7 + veil * .2) * (.3 + .75 * exp(-rL * 2.4)));
    bg += mix(C1, INK, .2) * exp(-rL * 6.) * (.2 + 1.5 * max(v, 0.)) * (1. + .6 * g.bass);
    let far = P * (1. - .03 * sin(T * .03));
    bg += nbDust(far, 15., .36, 60., px) + nbDust(far + 3., 34., .36, 531., px) + nbDust(far + 7., 70., .36, 1062., px) + nbDust(far + 9., 120., .3, 1700., px) * .7;
    col += left * bg;
  }
  // the young stars themselves, a loose handful, shining over the thin near edges
  for (var i = 0; i < 7; i++) {
    let fi = f32(i);
    let an = fi * 2.4 + .6;
    let rr = .042 * sqrt(fi) * (1. + .6 * hl(vec2f(fi, 3.)));
    let sz = mix(.3, .9, hl(vec2f(fi, 8.))) * select(1., 1.9, i == 0);
    col += (.15 + .85 * left) * nbStar(s0 - vec2f(cos(an), sin(an) * .8) * rr, sz * (1. + .25 * g.bass + .05 * sin(T * 1.3 + fi * 2.)), select(0., 1., i < 2), mix(C1, INK, .55), px);
  }
  // stars in front, few, some with fine spikes
  for (var i = 0; i < 2; i++) {
    let x = f32(i) * .5 + T * .016;
    let d = fract(x);
    let seed = fmod(floor(x), 997.) * 5. + f32(i) * 77.;
    let z = 5.2 * exp2(-d * 1.6);
    let w = P * z + hl(vec2f(seed, 5.)) * 300.;
    let id = floor(w);
    let h1 = hl(id + seed);
    if (h1 > .5) { continue; }
    let h2 = hl(id + seed + 99.);
    let q = fract(w) - .5 - (vec2f(h2, hl(id - seed - 5.)) - .5) * .3;
    let m = .2 + .8 * pow(h1 * 2., 5.);
    col += nbStar(q / z, m, step(.55, m), mix(select(C1, C2, h2 > .5), INK, .5), px) * smoothstep(0., .2, d) * smoothstep(1., .75, d) * smoothstep(.34, .12, length(q)) * (.4 + .6 * m);
  }
  let mid = p0 * vec2f(1.9, 4.6);
  col *= (.75 + .25 * g.f.w) * (1. + .4 * g.bass) * (1. - .42 * exp(-dot(mid, mid))); // (calmer behind the words)
  let m = max(col.r, max(col.g, col.b));
  let o = max(m - .6, 0.);
  return mix(col * select(1., (.6 + .4 * (1. - exp(-o * 1.8))) / max(m, 1e-4), o > 0.), INK, .85 * (1. - exp(-o * o * .6)));
}
