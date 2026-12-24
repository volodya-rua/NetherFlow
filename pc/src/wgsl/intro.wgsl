// The intro (intro.rs), after head.wgsl. Its numbers in G: res the window (px), bres the name's picture at rest (px),
// c0.xy where the name's middle rests (px), c0.z whether its picture is there and c0.w 1 by day, time its clock (s), f.x
// how much of it shows (a skip's fade), calm 1 for the short, still one. ta: the name — r crisp, g / b / a blurred
// (bevel, soft focus, glow). Every colour of it made from the logo's own — the crimson marble record's reds, its ember
// orange, its dark veins and its cream — out of its palette's table at the end (intro.rs keeps the one it plays). Act 1
// (0 - 3.8 s) the logo: four molten arcs sweep in from all sides and settle into the record's ring, thinner lines drawing
// its label's ring, its hole's and two of its grooves (0 - 1.3 s); the ring melts down into its drips and its drop (1 -
// 1.95 s); the record itself is poured in from its top, a white-hot front running down it, each line flaring as it
// passes and cooling into the record's own ring there (1.4 - 2.45 s); a shine passes over it, then we go into its hole
// (3.1 - 3.72 s). Every line's light is heat: white-hot in its core, cooling through the palette's colours to its
// deepest red at the edge of its glow, hotter where lines meet. ta is the record's picture there, as large as it's shown
// (its colours times how much of it there is), c1.xy that size (px), c1.z whether it's there, c1.w one of its own pixels
// on the screen; tb how far each place is from its outline. Act 2 (3.8 - 7.1 s) the name in glass in a universe: by
// night near-black deep space full of small stars, the floor's light low at its edges and along its horizon, faint
// beams rising from it, held to the end; by day (6:00 - 17:59) every move the same, its colours a lit room's: flooding
// from dark into the palette's light, deeper toward its top, a pool of light by its floor, the name in dark glass. Every
// move eased.

// (everything after the arcs, as it was when the rim was drawn round in 0.6 s: SHIFT later — intro.rs's LEN has it too)
const SHIFT = 0.6;

fn win(t: f32, a: f32, b: f32) -> f32 { return clamp((t - a) / (b - a), 0., 1.); }
fn eo(x: f32) -> f32 { let t = clamp(x, 0., 1.); return 1. - (1. - t) * (1. - t) * (1. - t); }
fn eo4(x: f32) -> f32 { let t = 1. - clamp(x, 0., 1.); return 1. - t * t * t * t; }
fn eio(x: f32) -> f32 { let t = clamp(x, 0., 1.); return t * t * t * (t * (t * 6. - 15.) + 10.); }
fn d2(v: vec2f) -> f32 { return dot(v, v); }

// (light as heat, e how much: at its faintest the palette's deepest red, then its reds and its hot colours, white-hot at
// the most — HOT how quickly red, green and blue fill up with it, HOT2 the white heat's)
fn heat(e: f32) -> vec3f { return 1. - exp(-(HOT * e + HOT2 * e * e)); }

// (a line's heat, px from it, lw its width: its core, and its glow — hot close to it, a long faint red haze)
fn line_core(d: f32, lw: f32) -> f32 { return 1. - smoothstep(lw * 0.5, lw * 0.5 + 1.4, d); }
fn line_glow(d: f32, lw: f32) -> f32 { return exp(-d / (0.8 * lw)) * 5. + exp(-d / (4. * lw)) * 1.1 + exp(-d / (14. * lw)) * 0.42; }
fn line_heat(d: f32, lw: f32) -> f32 { return line_core(d, lw) * 4. + line_glow(d, lw); }

// (how far from an oval's line, below 0 inside it: near enough, exact on the line)
fn oval(x: vec2f, ax: vec2f) -> f32 {
  let k0 = length(x / ax);
  return k0 * (k0 - 1.) / max(length(x / (ax * ax)), 1e-6);
}

// (one arc of light sweeping in: on its own wider ellipse, tilted th, its half-axes e0 at first, circling the middle
// clockwise from off its side and tightening onto the record's ring — mid its middle, ax its half-axes — as it slows, its
// head coming to rest he round it (an angle), dh short of where it began; from t1, settled at 1.2 s. Its heat: its head
// white-hot, its tail cooling behind it, k how hot it runs)
fn sweep_arc(p: vec2f, t: f32, t1: f32, th: f32, e0: vec2f, he: f32, dh: f32, lw: f32, k: f32, mid: vec2f, ax: vec2f) -> f32 {
  if (t <= t1) { return 0.; }
  let u = win(t, t1, 1.2);
  let e = 1. - (1. - u) * (1. - u);
  let a = th * (1. - e);
  let x = mat2x2f(cos(a), -sin(a), sin(a), cos(a)) * (p - mid * e); // (into its own tilt)
  let ea = mix(e0, ax, e);
  // (how far behind its head, round it; a little ahead of it: below 0 — its glow comes a little before it, rounded)
  let s = fmod(atan2(x.y / ea.y, x.x / ea.x) - (he + dh * (1. - e)) + 0.4, 6.28318) - 0.4;
  let len = mix(0.7, 2.4, e);
  if (s >= len) { return 0.; } // (past its tail: none of it)
  let d = abs(oval(x, ea)) * g.res.y;
  let tail = 1. - smoothstep(len * 0.4, len, s);
  let core = line_core(d, lw) * smoothstep(-0.03, 0., s) * tail;
  let gl = line_glow(d, lw) * smoothstep(-0.4, 0.02, s) * tail;
  let head = exp(-pow(s / 0.08, 2.)) * (1. - e * 0.85);
  return (core * 4. + gl) * (1. + head * 0.9) * k * smoothstep(t1, t1 + 0.2, t);
}

// (the four: from the top left, the right, below and the left, each running a little hotter or cooler than the others;
// their heads come to rest about a quarter of the way round from one another, so that together they make the whole
// ring. Each: its start (s), its tilt, its ellipse's half-axes at first; where its head comes to rest, how far round it
// comes, how hot it runs)
// (picked by number, not from arrays: an array read by a number that changes is kept in memory, one a pixel, and a
// phone's graphics take many times as long over it)
fn arc4(i: i32, a: vec4f, b: vec4f, c: vec4f, d: vec4f) -> vec4f { return select(select(select(d, c, i == 2), b, i == 1), a, i == 0); }
fn sweep(p: vec2f, t: f32, lw: f32, mid: vec2f, ax: vec2f) -> f32 {
  var e = 0.;
  // (its count read from the frame's numbers: a loop the shader compiler keeps a loop, not four copies — its program
  // made quickly)
  for (var i = 0; i < 4 + i32(g.f.y); i++) {
    let a = arc4(i, vec4f(0.00, 0.50, 1.30, 0.72), vec4f(0.05, -0.55, 1.15, 0.80), vec4f(0.10, 0.95, 1.10, 0.62), vec4f(0.03, -1.00, 1.25, 0.70));
    let b = arc4(i, vec4f(3.60, 4.47, 1.10, 0.), vec4f(2.00, 5.11, 0.80, 0.), vec4f(5.15, 5.05, 1.00, 0.), vec4f(0.45, 4.02, 0.70, 0.));
    e += sweep_arc(p, t, a.x, a.y, a.zw, b.x, b.y, lw, b.z, mid, ax);
  }
  return e;
}

// ---------- Act 1: the logo ----------
// (the record in its own pixels, 610 x 1113: its ring's middle and half-axes; its hole's middle, where we go in; its
// label's cream ring and its hole's, and two of its grooves, as they are on the record (measured from it); the room round
// it in the picture of its outline (tb: 665 x 916, each of its pixels 2 of the record's), tools/record.py)
const PIC = vec2f(610., 1113.);
const RING = vec2f(305., 325.);
const RAX = vec2f(302., 325.);
const HOLE = vec2f(319., 325.);
const LABEL_AT = vec2f(317.4, 324.7);
const LABEL = vec2f(98., 103.7);
const SPINDLE_AT = vec2f(318.4, 324.7);
const SPINDLE = vec2f(17.2, 18.9);
const GROOVES_AT = vec2f(320.5, 321.);
const GROOVE1 = vec2f(162.4, 175.9);
const GROOVE2 = vec2f(234.4, 257.8);
const AROUND = 360.;

// (how far r is from its outline, below 0 inside; past the picture's edges, on from there)
fn outline(r: vec2f) -> f32 {
  let c = clamp(r, vec2f(1. - AROUND), PIC + AROUND - 1.);
  return textureSampleLevel(tb, smp, (c + AROUND) / (PIC + 2. * AROUND), 0.).r + length(r - c);
}

// (a line drawn round an oval clockwise from an angle, u of it (0 - 1), its ends round; px one of the record's pixels on
// the screen. Its heat, a hot point where it's being drawn)
fn drawn(r: vec2f, mid: vec2f, ax: vec2f, from_: f32, u: f32, px: f32, lw: f32) -> f32 {
  let x = r - mid;
  let to = u * 6.28318;
  let on = fmod(atan2(x.y / ax.y, x.x / ax.x) - from_, 6.28318) <= to;
  let tip = length(x - ax * vec2f(cos(from_ + to), sin(from_ + to))) * px;
  let ends = min(length(x - ax * vec2f(cos(from_), sin(from_))) * px, tip);
  let d = select(ends, abs(oval(x, ax)) * px, on || u >= 1.);
  let pen = exp(-tip * tip / (5. * lw * lw)) * 5. * (1. - smoothstep(0.85, 1., u));
  return (line_heat(d, lw) + pen) * smoothstep(0., 0.12, u);
}

// (sparks rising off the molten line as it melts and pours, cooling as they rise: one at most in a cell of the screen,
// EMBERS of the cells holding one, each flickering)
fn embers(fp: vec2f, t: f32) -> f32 {
  let sc = max(g.res.y / 1080., 0.5);
  let cs = 23. * sc;
  let qq = vec2f(fp.x, fp.y + t * 95. * sc) / cs;
  let id = floor(qq);
  if (hl(id + 71.) > EMBERS) { return 0.; }
  let at = id + 0.5 + (vec2f(hl(id + 73.), hl(id + 79.)) - 0.5) * 0.7;
  let dp = length(qq - at) * cs;
  let fl = 0.55 + 0.45 * sin(t * (8. + 9. * hl(id + 83.)) + hl(id + 89.) * 40.);
  return exp(-dp * dp / (1.3 * sc * sc)) * fl * (2. + 4. * hl(id + 97.));
}

fn record(fp: vec2f, t: f32) -> vec3f {
  let p = vec2f(fp.x - g.res.x * 0.5, g.res.y * 0.5 - fp.y) / g.res.y;
  // the ground: the palette's dark, a little lighter in its middle, its own colour at the very edges
  var c = mix(GROUND0, GROUND1, exp(-d2(p * vec2f(0.7, 1.0)) * 2.4));
  c = mix(c, EDGE, smoothstep(0.42, 1.0, length(p * vec2f(0.56, 1.0))));
  // the record's place: its corner on whole pixels, a pixel of its picture on each of the screen's — crisp; the flare: we
  // go into its hole, which comes to the middle of the window
  let flare = win(t, 3.1, 3.72);
  let k = exp(3.2 * pow(flare, 1.8));
  let u = g.c1.w;
  let o = floor((g.res - g.c1.xy) * 0.5);
  let eye = o + HOLE * u;
  let q = eye + (fp - mix(eye, g.res * 0.5, eio(flare))) / k;
  let r = (q - o) / u;
  let px = u * k;
  let lw = max(2., g.c1.y / 240.);
  // its line: the ring at first; then it melts down into the drips and the drop, evenly — a drip as far down as `reach`
  let own = outline(r);
  let reach = 900. * eio(win(t, 1.0, 1.95));
  let s = mix(oval(r - RING, RAX), own, mix(reach / (reach + 24.), 1., smoothstep(780., 900., reach))) * px;
  let d = s / max(length(vec2f(dpdx(s), dpdy(s))), 0.3); // (as wide a line where the two shapes pull apart)
  let whole = eio(win(t, 0.95, 1.3)); // (once the arcs have made it)
  let inside = smoothstep(1.2, -1.2, d) * whole;
  c *= 1. - 0.30 * inside;
  // poured in from its top: `front` how far down
  let pour = eio(win(t, 1.4, 2.45));
  let y = r.y + 13. * sin(r.x * 0.021 + t * 3.1) + 8. * sin(r.x * 0.047 - t * 4.3);
  let front = mix(-60., 1190., pour);
  let full = smoothstep(4., -4., y - front);
  let pouring = smoothstep(0., 0.05, pour) * (1. - smoothstep(0.93, 1., pour));
  let near = max(front - y, 0.);
  // (where it's poured, as `full` but softly, and only once it pours: its line's glow reaches far, and a hard edge there
  // was a faint wavy line through it, above the ring before it poured and between the drips as it did)
  let poured = smoothstep(40., -40., y - front) * smoothstep(0., 0.05, pour);
  // its glow behind it, close to it and farther out, coming down with it
  let away = max(own, 0.) / px * u;
  c += (HALO0 * exp(-away / 40.) * 0.42 + HALO1 * exp(-away / 150.) * 0.50) * smoothstep(0., 0.2, pour) * smoothstep(200., -80., r.y - front) * (1. - flare);
  // the record itself, white-hot right behind the front and cooling into its own colours; then a shine passing over it
  let uv = (q - o) / g.c1.xy;
  let in_it = all(uv > vec2f(0.)) && all(uv < vec2f(1.));
  let pic = textureSampleLevel(ta, smp, uv, 0.) * select(0., 1., in_it) * g.c1.z * full * (1. - eio(win(flare, 0.35, 0.9)));
  let hot = heat((exp(-near / 9.) * 10. + exp(-near / 60.) * 2.) * pouring);
  let shine = exp(-pow((r.x + r.y * 0.45 - mix(-260., 1360., eio(win(t, 2.4, 3.1)))) / 60., 2.)) * 0.28;
  c = c * (1. - pic.a) + pic.rgb + (hot + SHINE * shine) * pic.a;
  // everything drawn in light, as heat — summed, then coloured once: hotter where lines meet
  // (the light of what's coming, on the glass under it)
  var e = exp(-max(y - front, 0.) / 80.) * inside * (1. - full) * pouring * 1.2;
  // its lines, thinner: the label's ring, the hole's, two grooves, drawn round one after another; as the record's poured
  // over them, a flash of heat where the front passes, then cooling into its own rings there
  let thin = lw * 0.7;
  let lines = drawn(r, LABEL_AT, LABEL, 2.6, eio(win(t, 0.35, 1.15)), px, thin) * 0.8 + drawn(r, SPINDLE_AT, SPINDLE, 5.0, eio(win(t, 0.6, 1.2)), px, thin) * 0.7
    + (drawn(r, GROOVES_AT, GROOVE1, 0.9, eio(win(t, 0.5, 1.4)), px, thin) + drawn(r, GROOVES_AT, GROOVE2, 4.0, eio(win(t, 0.65, 1.55)), px, thin)) * 0.35;
  e += lines * mix(1., 1.6 * exp(-near / 24.) + 0.25 * exp(-near / 90.), full);
  // its line: molten, a breath of more heat as the arcs land; as the record's poured in, a flash where the front passes,
  // then cooled to the record's own edge; then gone
  let land = 1. + 0.5 * exp(-pow((t - 1.2) / 0.1, 2.));
  let rim = (line_core(abs(d), lw) * 4. + line_glow(abs(s), lw)) * whole * land * (1. - eio(win(t, 2.1, 2.8)));
  e += rim * mix(1., 0.4 + 1.4 * exp(-near / 30.), poured);
  // the arcs sweeping in, till they're its ring
  if (whole < 1.) {
    let mid = o + RING * u - g.res * 0.5;
    e += sweep(p, t, lw, vec2f(mid.x, -mid.y) / g.res.y, RAX * u / g.res.y) * 0.8 * (1. - whole);
  }
  // molten, never even: hotter and cooler places moving along it
  e *= 0.8 + 0.45 * n(r * 0.03 + vec2f(t * 1.1, -t * 0.7));
  // sparks off it as it melts and pours, near it (only then: none drawn for nothing before or after)
  if (EMBERS > 0. && t > 1. && t < 2.8) {
    e += embers(fp, t) * exp(-abs(s) / (9. * lw)) * smoothstep(1.0, 1.3, t) * (1. - smoothstep(2.3, 2.8, t)) * (1. - flare);
  }
  c += heat(e);
  // the flare: we go into it, and its heat is all about us — hottest in the middle, where its hole was, the palette's
  // deepest red at the edges, slowly stirring; never a white screen
  let fv = eio(win(t, 3.15, 3.65));
  if (fv > 0.) {
    let w = fbm(p * 2.2 + vec2f(-t, t * 0.4) * 0.3 + 7.7);
    let middle = exp(-d2(p * vec2f(0.75, 1.1)) * 3.);
    c = mix(c, c * FLARE_MUL, fv * 0.75);
    c += heat(fv * (FLARE_E + FLARE_E2 * middle * eio(win(t, 3.4, 3.66))) * (0.45 + 1.1 * w));
  }
  return c;
}

// ---------- Act 2: the universe ----------
// (by day: c0.w, by this computer's clock as it starts — intro.rs. Its colours below select(by night, by day, day()))
fn day() -> bool { return g.c0.w > 0.5; }

// q: its own place (y up, its middle 0, the window's height 1 at rest); hw its half width; glow: the floor's light
// (0 - 1); lit: by day the light flooding in (0 - 1; by night 0), warm: the hold's warming. The space; the floor's curved
// line its horizon, the floor dark and glossy below it, its light low at the corners, along that line and up the sides;
// by day, the lit room over it
fn room(q: vec2f, hw: f32, glow: f32, lit: f32, warm: f32) -> vec3f {
  let ax = abs(q.x);
  let hy = -0.30 + 0.07 * q.x * q.x; // (the floor's curved line)
  let fy = q.y - hy;
  let floor_m = smoothstep(0.010, -0.010, fy);
  // the sides bending up: their folds curve out toward the top corners
  let up = smoothstep(-0.3, 0.6, q.y);
  let foldL = hw * (0.81 + 0.20 * up * up);
  let foldR = hw * (0.87 + 0.14 * up * up);
  let fold = select(foldR, foldL, q.x < 0.);
  let wall = smoothstep(fold - 0.05, fold + 0.06, ax);
  let edge = exp(-abs(ax - fold) / 0.028);
  let above = max(q.y - hy, 0.);
  let dy = day();
  // (its space: the palette's darkest, never black, a little lighter low in its middle; by day a deeper one, till the
  // light floods in)
  var dk = mix(select(SPACE, DAY_SPACE, dy), select(DEEP, DAY_DEEP, dy), exp(-d2(q * vec2f(0.75, 1.2)) * 2.0));
  dk = mix(dk, select(FLOOR, DAY_FLOOR, dy), floor_m);
  dk += glow * select(AIR, DAY_AIR, dy) * smoothstep(select(0.08, 0.2, dy), -0.32, q.y) * (1. - floor_m) * select(0.5, 0.7, dy);
  // the floor's light: hottest at its corners, along its line and up the sides' folds; deeper up the sides
  let cl = q - vec2f(-foldL * 0.97, -0.30 + 0.07 * foldL * foldL + 0.012);
  let cr = q - vec2f(foldR * 0.98, -0.30 + 0.07 * foldR * foldR + 0.012);
  let warmc = select(CORNER, DAY_CORNER, dy);
  let corners = exp(-d2(cl * vec2f(0.40, 1.3)) / 0.040) * 0.22 + exp(-d2(cr * vec2f(0.6, 1.5)) / 0.016) * 0.20;
  let pools = (exp(-length(cl * vec2f(0.38, 1.1)) / 0.20) * 0.50 + exp(-length(cr * vec2f(0.5, 1.2)) / 0.14) * 0.38) * (1. - floor_m * 0.5);
  let aa = 1. / g.res.y; // (a pixel: the two cuts below soft across it, never stair steps along the curve)
  let hline = exp(-abs(fy + 0.004) / 0.014) * smoothstep(0.05, 0.95, ax / hw) * smoothstep(-0.03 - aa, -0.03 + aa, fy);
  let rise_up = edge * exp(-above * 2.6) * smoothstep(hy - 0.02 - aa, hy - 0.02 + aa, q.y);
  dk += glow * (warmc * corners + mix(MAG, warmc, smoothstep(0.35, 0.95, ax / hw)) * (hline * 0.75 + pools * 0.8) + mix(MAG, warmc, 0.6) * rise_up * 0.5);
  dk += glow * wall * WALL * select(0.25 + 0.75 * exp(-above * 1.8), 0.35 + 0.65 * exp(-above * 1.6), dy) * select(0.5, 0.55, dy);
  dk += glow * HORIZON * exp(-abs(fy) / 0.05) * 0.30; // (along the floor's line)
  if (lit <= 0.) { return dk; } // (by night; by day till the light comes)
  // lit: its light in the middle (low, and above), the sides deepening to the top-left corner, the floor lit
  var lc = mix(LIT0, LIT1, smoothstep(-0.25, 0.45, q.y));
  lc = mix(lc, LIT2, smoothstep(0.22, 0.55, q.y) * 0.5);
  lc = mix(lc, mix(LITW0, LITW1, up), wall * 0.9);
  lc = mix(lc, LITTL, clamp(exp(-length((q - vec2f(-hw * 1.0, 0.56)) * vec2f(0.85, 1.0)) / 0.30) * 1.25, 0., 1.));
  lc = mix(lc, LITR, clamp(exp(-length((q - vec2f(hw * 1.06, 0.12)) * vec2f(1.2, 0.6)) / 0.24) * 0.95, 0., 1.));
  lc += LITEDGE * edge * 0.12 * (1. - floor_m) * smoothstep(0.5, -0.2, q.y);
  var fl = mix(LITF0, LITF1, smoothstep(0., -0.18, fy));
  fl = mix(fl, LITFR, smoothstep(0.55, 1.0, q.x / hw) * 0.8);
  lc = mix(lc, fl, floor_m);
  lc += LITLINE * exp(-abs(fy) / 0.025) * 0.06;
  // the hot pool of light low on the left (up its side and over the floor), a warm one on the right
  let pl = q - vec2f(-hw * 0.75, -0.245);
  let wedge = exp(-length(vec2f((pl.x + pl.y * 0.55) * 2.2, pl.y * 0.9)) / 0.13) * smoothstep(-0.04, 0.05, pl.y + 0.03);
  let pool = clamp(exp(-d2(pl * vec2f(0.55, 1.5)) / 0.016) * 0.70 + exp(-length(pl * vec2f(0.6, 0.85)) / 0.20) * 0.45 + wedge * 0.75, 0., 1.);
  lc = mix(lc, POOL, pool);
  lc = mix(lc, POOLR, exp(-d2((q - vec2f(hw * 0.84, -0.24)) * vec2f(1.0, 1.3)) / 0.008) * 0.5);
  // deeper toward the top, the light coming from the floor (a dusk over it), the middle kept light behind the name; the
  // hold warms it
  lc = mix(lc, lc * DUSK, smoothstep(0.10, 0.62, q.y) * 0.55 * (1. - exp(-d2(q * vec2f(0.9, 2.2)) / 0.10)));
  lc = mix(lc, lc * WARM + WARM_ADD, warm);
  return mix(dk, lc, lit);
}

// its air: the floor's light rising in faint beams through a haze (fanning out as they rise, slowly swaying, cooling as
// they rise), and its stars — three layers, the far ones many, small and faint, the near ones fewer, larger and brighter,
// passing us quicker as the camera pulls back (rs: its pull; each layer its own share of it), one star in a cell at most,
// a few twinkling. By day the beams the lit room's (lit). Less of both right behind the name (clear 0 - 1); nothing under
// the horizon (its gloss: fs_act2, q mirrored)
fn air(q: vec2f, hw: f32, glow: f32, lit: f32, t: f32, clear: f32, rs: f32) -> vec3f {
  let above = q.y - (-0.30 + 0.07 * q.x * q.x);
  if (above < 0.) { return vec3f(0.); }
  let xs = q.x / (1. + above * 0.6);
  let hq = vec2f(q.x * 1.4 + 4.1, q.y * 1.8 - t * 0.08);
  let haze = n(hq) * 0.65 + n(hq * 2.3 + 9.2) * 0.35; // (two layers of noise: soft enough for haze)
  let bands = smoothstep(0.40, 0.86, n(vec2f(xs * 5.2 + 0.7, t * 0.10))) * (0.55 + 0.45 * n(vec2f(xs * 14. + 2.3, t * 0.16)));
  let beam = bands * exp(-above * 1.7) * smoothstep(0., 0.05, above) * (0.35 + 1.0 * haze);
  let low = exp(-above * 5.) * (0.3 + 0.7 * haze) * 0.35; // (the haze lit just over the floor)
  let dkc = mix(mix(MAG, select(BEAM_SIDE, DAY_BEAM_SIDE, day()), smoothstep(0.45, 0.95, abs(q.x) / hw)), BEAM, smoothstep(0.02, 0.45, above));
  var o = mix(dkc * glow * select(0.30, 0.50, day()), DAY_BEAMS * 0.20, lit) * (beam + low) * (1. - clear * 0.7);
  var s = vec3f(0.);
  for (var k = 0; k < 3 + i32(g.f.y); k++) { // (a loop kept a loop: see sweep)
    let fk = f32(k);
    let cs = 0.030 + 0.021 * fk; // (its cells: 32, 55 and 78 px at 1080)
    let sk = 1. + (rs - 1.) * (0.3 + 0.7 * fk); // (how much nearer: its share of the pull)
    let qq = q * rs / sk / cs + fk * 17.;
    let id = floor(qq);
    if (hl(id + 41.) > 0.5 - 0.07 * fk) { continue; } // (no star in this one)
    let h1 = hl(id + 5.);
    let h2 = hl(id + 13.);
    let h3 = hl(id + 29.);
    let at = id + 0.5 + (vec2f(h1, h2) - 0.5) * 0.7;
    let dp = length(qq - at) * cs * sk * g.res.y;
    let sz = (0.48 + 0.26 * fk + 0.30 * h3 * h3) * max(g.res.y / 1080., 0.5);
    let tw = select(1., 0.6 + 0.4 * sin(t * (1.1 + h2 * 1.4) + h1 * 40.), hl(id + 53.) < 0.22);
    let b = (0.22 + 0.78 * h3 * h3 * h3) * (0.6 + 0.2 * fk) * tw;
    let col = mix(STAR0, STAR1, step(0.84, hl(id + 61.)));
    s += col * b * exp(-dp * dp / (2. * sz * sz));
  }
  o += s * (1. - clear * 0.92) * smoothstep(0., 0.06, above);
  return o;
}

// (the name's picture at fp, it at `at` and ws its size: r crisp, g / b / a blurred; nothing outside it)
fn name_at(fp: vec2f, ws: f32, at: vec2f) -> vec4f {
  if (g.c0.z < 0.5) { return vec4f(0.); }
  let uv = ((fp - at) / ws + g.bres * 0.5) / g.bres;
  if (any(uv < vec2f(0.)) || any(uv > vec2f(1.))) { return vec4f(0.); }
  return textureSampleLevel(ta, smp, uv, 0.);
}

// ---------- the name in glass ----------
struct Gl { c: vec3f, cov: f32 };

fn glass(fp: vec2f, ws: f32, at: vec2f, blur: f32, behind: vec3f, rq: vec2f, hw: f32, glow: f32, lit: f32, warm: f32, rs: f32) -> Gl {
  var o: Gl;
  o.c = behind;
  o.cov = 0.;
  if (g.c0.z < 0.5) { return o; }
  let tp = (fp - at) / ws + g.bres * 0.5;
  let uv = tp / g.bres;
  if (any(uv < vec2f(-0.01)) || any(uv > vec2f(1.01))) { return o; }
  let s = textureSampleLevel(ta, smp, uv, 0.);
  let e = vec2f(1.6) / g.bres;
  let hx = textureSampleLevel(ta, smp, uv + vec2f(e.x, 0.), 0.) - textureSampleLevel(ta, smp, uv - vec2f(e.x, 0.), 0.);
  let hy = textureSampleLevel(ta, smp, uv - vec2f(0., e.y), 0.) - textureSampleLevel(ta, smp, uv + vec2f(0., e.y), 0.);
  // its height: the bevel's blur, the soft focus's when it's close
  let gx = mix(hx.g, hx.b * 1.6, blur);
  let gy = mix(hy.g, hy.b * 1.6, blur);
  let n = normalize(vec3f(-gx * 5.5, -gy * 5.5, 1.));
  let cov = mix(s.r, smoothstep(0.12, 0.88, s.b), blur);
  // the light: from above and to the left, the palette's palest; from the floor below, its hot light
  let L = normalize(vec3f(-0.42, 0.78, 0.46));
  let spec = pow(max(dot(reflect(-L, n), vec3f(0., 0., 1.)), 0.), 24.);
  let rim = pow(1. - n.z, 1.2); // (its edges' slope)
  let up = clamp(dot(normalize(n.xy + vec2f(1e-5)), normalize(vec2f(-0.30, 0.95))), 0., 1.);
  let down = clamp(-normalize(n.xy + vec2f(1e-5)).y, 0., 1.);
  // what's seen through it: the space, bent by its edges and dimmed
  let bent = rq + n.xy * 0.035 / rs;
  let seen = room(bent, hw, glow, lit, warm);
  let dimg = select(eio(win(g.time - SHIFT, 5.4, 6.15)), 0., g.calm > 0.5); // (the end: the light going)
  let hin = select(eio(win(g.time - SHIFT, 3.08, 3.42)), 1., g.calm > 0.5); // (its edges catch the light once we're through)
  let lift = select(glow, 1., day()) * hin * (1. - dimg * 0.7);
  // dark glass, the space through it; its faces catching the floor's light — a soft sheen rising up each letter from its
  // foot, where the light comes up from the floor, a breath of the sky's at their tops, deep between — so it reads at a
  // glance on the dark space (5 : 1 against the space right behind it). By day the room through it dimmed, a dark body:
  // dark enough in the lit room to stand 8 to 1 against it
  let ly = clamp((uv.y - 0.344) / 0.312, 0., 1.); // (0 the letters' top, 1 their foot: intro.rs's margins round them)
  let sky = mix(SKY0, SKY1, smoothstep(0.0, 0.36, ly));
  let sheen = mix(sky, SHEEN, smoothstep(0.36, 0.92, ly)) * (1. - 0.2 * smoothstep(0.55, 1.0, s.b));
  var body = select(seen * 0.30 + SLATE * 0.10 + sheen * lift, seen * mix(0.50, 0.075, lit) + SLATE * mix(0.12, 0.30, lit), day());
  body *= mix(0.92, 1.08, smoothstep(0.2, 0.8, uv.y)); // (a little lighter low down: the floor's bounce)
  // the palette's palest on its top edges, the floor's hot light under its curves
  body += RIM * (pow(up, 3.) * rim * select(2.8, mix(3.6, 3.0, lit), day()) + spec * 0.6) * lift;
  body += select(UNDER, mix(DAY_UNDER0, DAY_UNDER1, lit), day()) * pow(down, 2.) * rim * select(1.1, mix(1.1, 0.5, lit), day()) * lift;
  o.c = mix(behind, body, cov);
  o.cov = cov;
  return o;
}

// (a frame's colour as it's shown: highlights rolled off softly toward `top` — the name's the palette's palest, never
// white itself (kind to eyes in a dark room); the logo's its own colours — then dithered (no banding))
fn seen_as(c0: vec3f, fp: vec2f, t: f32, alpha: f32, top: vec3f) -> vec4f {
  var c = c0;
  let hi = max(max(c.r, c.g), c.b);
  c = c + vec3f(max(hi - 1., 0.) * 0.35);
  let kn = top * 0.8;
  c = select(c, kn + (top - kn) * (1. - exp(-(c - kn) / (top - kn))), c > kn);
  let dz = (hl(floor(fp) + vec2f(fract(t * 7.31) * 911., fract(t * 3.17) * 577.)) + hl(floor(fp) * 1.37 + 31.) - 1.) / 255.;
  c = clamp(c + vec3f(dz), vec3f(0.), vec3f(1.));
  return vec4f(c * alpha, alpha);
}

// Two programs, made side by side (each as quick to make as the one before them): Act 1, and over it Act 2 (and the
// calm one) — Act 2 coming in over Act 1 as its own see-through (intro.rs draws each only while it shows: Act 1 till
// 3.9 s, Act 2 from 3.55 s)
@fragment fn fs_act1(v: VO) -> @location(0) vec4f {
  return seen_as(record(v.pos.xy, g.time), v.pos.xy, g.time, g.f.x, vec3f(1.));
}

@fragment fn fs_act2(v: VO) -> @location(0) vec4f {
  let fp = v.pos.xy;
  let t = g.time;
  let res = g.res;
  let p = vec2f(fp.x - res.x * 0.5, res.y * 0.5 - fp.y) / res.y;
  let hw = 0.5 * res.x / res.y;
  // its clock and camera: pulled back from the name (huge, soft) to where it rests, then a slow drift; tz: the clock as
  // it was before the arcs took their 0.6 s more; by day the light flooding in as it pulls back, then warming. The calm
  // one: the universe still (by day lit), the name coming up in it, then the app — the camera at rest
  let calm = g.calm > 0.5;
  let tz = t - SHIFT;
  let r = tz - 3.2;
  let cam = select(1. - eo4(win(r, 0., 1.3)), 0., calm);
  let drift = select(eio(win(r, 1.1, 3.3)), 0., calm);
  let leave = select(eio(win(tz, 5.6, 6.4)), 0., calm);
  let ws = select(1. + 1.5 * (1. - eo4(win(r, -0.1, 1.4))) - 0.022 * drift + 0.05 * leave, 1., calm);
  let rs = select(1. + 0.42 * (1. - eo(win(r, 0., 1.25))) - 0.012 * drift, 1., calm);
  let ro = vec2f(0.006 * drift, -0.004 * drift);
  let rq = p / rs + ro;
  let glow = select(eo(win(r, 0.02, 0.62)), 1., calm);
  let lit = select(0., select(eio(win(r, 0.5, 1.2)), 1., calm), day());
  let warm = select(eio(win(r, 1.2, 3.0)), 0.3, calm);
  let at = g.c0.xy + select(vec2f(-res.y * 0.004 * drift, (1. - eo4(win(r, 0., 1.3))) * res.y * 0.045 + res.y * 0.003 * drift), vec2f(0.), calm);
  var behind = room(rq, hw, glow, lit, warm);
  // its air; its floor glossy: the air in it (mirrored, dimmer the deeper), and the name, faint (by day dark), as a
  // glossy floor seen low holds them
  let fy = rq.y - (-0.30 + 0.07 * rq.x * rq.x);
  let under = fy < 0.;
  let qm = vec2f(rq.x, rq.y - fy * (1. + 1. / 0.45));
  let clear = smoothstep(0.02, 0.3, name_at(fp, ws, at).a);
  behind += air(select(rq, qm, under), hw, glow, lit, select(t, 2., calm), select(clear, 0., under), rs) * select(1., 0.45 * exp(fy / 0.10), under);
  if (under) {
    let nm = name_at(vec2f(fp.x, res.y * 0.5 - (qm.y - ro.y) * rs * res.y), ws, at);
    behind = mix(behind, behind * 0.62, nm.b * exp(fy / 0.10) * lit * 0.55);
    behind += MIRROR * nm.g * exp(fy / 0.10) * glow * (1. - lit) * 0.10;
  }
  // (its glossy floor by night: the light it holds deepened, each palette its own way — FLOOR_TINT —, never rust)
  behind *= mix(vec3f(1.), FLOOR_TINT, smoothstep(-0.004, -0.05, fy) * (1. - lit));
  // (the light going: its colours deepening as they dim, each palette its own way — DIMX —, never through grey or brown)
  let dim = select(eio(win(tz, 5.4, 6.15)), 0., calm);
  behind = APP + (behind - APP) * pow(vec3f(max(1. - dim, 1e-5)), DIMX);
  let blur = clamp(pow(cam, 1.3) + leave * 0.5, 0., 1.);
  let gl = glass(fp, ws, at, blur, behind, rq, hw, glow, lit, warm, rs);
  var c = mix(behind, mix(gl.c, APP + (gl.c - APP) * 0.3, dim), select(1. - eio(win(tz, 5.75, 6.35)), eio(win(t, 0.05, 0.6)), calm));
  // the flare's heat still about us as we come through, cooling
  c += heat(FLARE_E2 * 0.5 * exp(-d2(p * vec2f(0.75, 1.1)) * 1.6) * (1. - eo(win(r, -0.25, 0.6)))) * select(1., 0., calm);
  // (seen: over Act 1 as we come through it, then gone into the app; the calm one in 1.5 s)
  let a = select(eio(win(tz, 2.95, 3.3)) * (1. - eio(win(tz, 5.95, 6.5))), 1. - eio(win(t, 1.0, 1.5)), calm);
  return seen_as(c, fp, t, g.f.x * a, TOP2);
}

// ---------- its palettes ----------
// Each the film's every colour, made from the logo's own (intro.rs plays the first; a test's --intro-palette another).
// Act 1: its ground (at the edges, in its middle, at the very edges of the window), its heat (HOT, HOT2: see heat), how
// many sparks fly (EMBERS), the record's glow close and farther out, its shine; the flare: the record as we go in, its
// heat at the edges and in the middle (FLARE_E, FLARE_E2: heat, as the lines'). Act 2 by night: its space, its depth,
// its floor, the air over the floor, the floor's light at its corners and in its middle, its walls, along its horizon,
// the beams low at the sides and high, the stars (most and a few), the glass's body, its faces' light at their tops and
// deeper, its sheen from the floor, its top edges, the light under its curves, its mirror in the floor; what it dims to
// as it ends and how its red, green and blue go as it does (DIMX: the larger, the sooner gone), its highlights' top. By
// day: the same before the light comes, then the lit room — its light low and above and toward its top, its walls low
// and high, its top-left corner and right side, the light at its folds, its floor near and deep and to the right, along
// its line, its pools of light, its dusk and warmth — the beams, and the glass's light under its curves. Last, by night,
// its glossy floor's tint (the light it holds, deepened).

//# molten
const GROUND0 = vec3f(0.024, 0.008, 0.010);
const GROUND1 = vec3f(0.060, 0.016, 0.019);
const EDGE = vec3f(0.012, 0.004, 0.006);
const HOT = vec3f(1.0, 0.06, 0.045);
const HOT2 = vec3f(0.0, 0.045, 0.012);
const EMBERS = 0.20;
const HALO0 = vec3f(0.66, 0.08, 0.05);
const HALO1 = vec3f(0.30, 0.03, 0.035);
const SHINE = vec3f(1.0, 0.90, 0.78);
const FLARE_MUL = vec3f(1.0, 0.55, 0.42);
const FLARE_E = 0.3;
const FLARE_E2 = 1.3;
const SPACE = vec3f(0.02, 0.005, 0.006);
const DEEP = vec3f(0.07, 0.013, 0.014);
const FLOOR = vec3f(0.026, 0.009, 0.011);
const AIR = vec3f(0.20, 0.035, 0.035);
const CORNER = vec3f(1.0, 0.50, 0.16);
const MAG = vec3f(0.88, 0.10, 0.07);
const WALL = vec3f(0.40, 0.045, 0.045);
const HORIZON = vec3f(0.45, 0.05, 0.04);
const BEAM_SIDE = vec3f(0.98, 0.45, 0.16);
const BEAM = vec3f(0.60, 0.06, 0.06);
const STAR0 = vec3f(1.0, 0.90, 0.80);
const STAR1 = vec3f(1.0, 0.70, 0.42);
const SLATE = vec3f(0.16, 0.05, 0.05);
const SKY0 = vec3f(0.86, 0.32, 0.24);
const SKY1 = vec3f(0.56, 0.12, 0.10);
const SHEEN = vec3f(1.0, 0.46, 0.18);
const RIM = vec3f(1.0, 0.90, 0.74);
const UNDER = vec3f(1.0, 0.36, 0.12);
const MIRROR = vec3f(0.95, 0.35, 0.12);
const APP = vec3f(0.030, 0.014, 0.016);
const DIMX = vec3f(1.0, 3.2, 4.2);
const TOP2 = vec3f(1.0, 0.94, 0.86);
const DAY_SPACE = vec3f(0.075, 0.012, 0.012);
const DAY_DEEP = vec3f(0.165, 0.026, 0.022);
const DAY_FLOOR = vec3f(0.09, 0.016, 0.014);
const DAY_AIR = vec3f(0.30, 0.08, 0.06);
const DAY_CORNER = vec3f(1.0, 0.55, 0.22);
const LIT0 = vec3f(1.0, 0.78, 0.62);
const LIT1 = vec3f(0.98, 0.68, 0.56);
const LIT2 = vec3f(0.86, 0.40, 0.36);
const LITW0 = vec3f(0.98, 0.66, 0.52);
const LITW1 = vec3f(0.74, 0.28, 0.22);
const LITTL = vec3f(0.50, 0.10, 0.10);
const LITR = vec3f(0.72, 0.24, 0.18);
const LITEDGE = vec3f(1.0, 0.90, 0.80);
const LITF0 = vec3f(0.98, 0.60, 0.46);
const LITF1 = vec3f(0.90, 0.42, 0.32);
const LITFR = vec3f(0.66, 0.20, 0.16);
const LITLINE = vec3f(1.0, 0.86, 0.74);
const POOL = vec3f(1.0, 0.90, 0.72);
const POOLR = vec3f(1.0, 0.78, 0.62);
const DUSK = vec3f(0.80, 0.56, 0.54);
const WARM = vec3f(1.02, 0.98, 0.94);
const WARM_ADD = vec3f(0.02, 0.01, 0.0);
const DAY_BEAM_SIDE = vec3f(0.98, 0.50, 0.30);
const DAY_BEAMS = vec3f(1.0, 0.90, 0.78);
const DAY_UNDER0 = vec3f(0.70, 0.12, 0.10);
const DAY_UNDER1 = vec3f(0.95, 0.56, 0.40);
const FLOOR_TINT = vec3f(1.0, 0.62, 0.66);

//# garnet
const GROUND0 = vec3f(0.026, 0.006, 0.013);
const GROUND1 = vec3f(0.068, 0.014, 0.030);
const EDGE = vec3f(0.013, 0.003, 0.008);
const HOT = vec3f(1.0, 0.035, 0.085);
const HOT2 = vec3f(0.0, 0.035, 0.030);
const EMBERS = 0.0;
const HALO0 = vec3f(0.62, 0.05, 0.14);
const HALO1 = vec3f(0.28, 0.02, 0.08);
const SHINE = vec3f(1.0, 0.88, 0.90);
const FLARE_MUL = vec3f(1.0, 0.50, 0.62);
const FLARE_E = 0.3;
const FLARE_E2 = 1.3;
const SPACE = vec3f(0.026, 0.006, 0.014);
const DEEP = vec3f(0.068, 0.014, 0.034);
const FLOOR = vec3f(0.030, 0.007, 0.016);
const AIR = vec3f(0.20, 0.03, 0.08);
const CORNER = vec3f(1.0, 0.46, 0.56);
const MAG = vec3f(0.78, 0.05, 0.18);
const WALL = vec3f(0.40, 0.04, 0.13);
const HORIZON = vec3f(0.45, 0.04, 0.14);
const BEAM_SIDE = vec3f(0.92, 0.26, 0.38);
const BEAM = vec3f(0.52, 0.06, 0.18);
const STAR0 = vec3f(1.0, 0.88, 0.92);
const STAR1 = vec3f(1.0, 0.66, 0.76);
const SLATE = vec3f(0.15, 0.04, 0.08);
const SKY0 = vec3f(0.58, 0.12, 0.24);
const SKY1 = vec3f(0.3, 0.03, 0.1);
const SHEEN = vec3f(0.95, 0.3, 0.42);
const RIM = vec3f(1.0, 0.88, 0.90);
const UNDER = vec3f(0.95, 0.24, 0.36);
const MIRROR = vec3f(0.8, 0.16, 0.3);
const APP = vec3f(0.030, 0.012, 0.020);
const DIMX = vec3f(1.0, 2.4, 1.9);
const TOP2 = vec3f(1.0, 0.92, 0.94);
const DAY_SPACE = vec3f(0.072, 0.01, 0.024);
const DAY_DEEP = vec3f(0.155, 0.022, 0.05);
const DAY_FLOOR = vec3f(0.088, 0.014, 0.03);
const DAY_AIR = vec3f(0.30, 0.07, 0.14);
const DAY_CORNER = vec3f(1.0, 0.50, 0.58);
const LIT0 = vec3f(0.98, 0.72, 0.74);
const LIT1 = vec3f(0.95, 0.6, 0.66);
const LIT2 = vec3f(0.74, 0.28, 0.42);
const LITW0 = vec3f(0.96, 0.62, 0.70);
const LITW1 = vec3f(0.58, 0.16, 0.32);
const LITTL = vec3f(0.36, 0.05, 0.16);
const LITR = vec3f(0.64, 0.20, 0.36);
const LITEDGE = vec3f(1.0, 0.90, 0.92);
const LITF0 = vec3f(0.96, 0.54, 0.60);
const LITF1 = vec3f(0.86, 0.36, 0.46);
const LITFR = vec3f(0.58, 0.16, 0.32);
const LITLINE = vec3f(1.0, 0.86, 0.88);
const POOL = vec3f(1.0, 0.90, 0.88);
const POOLR = vec3f(1.0, 0.76, 0.78);
const DUSK = vec3f(0.72, 0.46, 0.58);
const WARM = vec3f(1.02, 0.98, 0.97);
const WARM_ADD = vec3f(0.015, 0.006, 0.006);
const DAY_BEAM_SIDE = vec3f(0.98, 0.50, 0.56);
const DAY_BEAMS = vec3f(1.0, 0.90, 0.90);
const DAY_UNDER0 = vec3f(0.62, 0.10, 0.24);
const DAY_UNDER1 = vec3f(0.95, 0.56, 0.64);
const FLOOR_TINT = vec3f(1.0, 1.0, 1.0);

//# eclipse
const GROUND0 = vec3f(0.010, 0.008, 0.010);
const GROUND1 = vec3f(0.036, 0.012, 0.015);
const EDGE = vec3f(0.016, 0.021, 0.029);
const HOT = vec3f(1.0, 0.03, 0.04);
const HOT2 = vec3f(0.0, 0.06, 0.07);
const EMBERS = 0.10;
const HALO0 = vec3f(0.66, 0.03, 0.05);
const HALO1 = vec3f(0.22, 0.015, 0.025);
const SHINE = vec3f(0.92, 0.95, 1.0);
const FLARE_MUL = vec3f(1.0, 0.40, 0.42);
const FLARE_E = 0.3;
const FLARE_E2 = 1.3;
const SPACE = vec3f(0.008, 0.009, 0.012);
const DEEP = vec3f(0.040, 0.012, 0.016);
const FLOOR = vec3f(0.010, 0.010, 0.013);
const AIR = vec3f(0.16, 0.02, 0.03);
const CORNER = vec3f(1.0, 0.62, 0.60);
const MAG = vec3f(0.86, 0.04, 0.08);
const WALL = vec3f(0.16, 0.20, 0.26);
const HORIZON = vec3f(0.50, 0.03, 0.06);
const BEAM_SIDE = vec3f(0.95, 0.30, 0.30);
const BEAM = vec3f(0.25, 0.30, 0.38);
const STAR0 = vec3f(0.86, 0.90, 1.0);
const STAR1 = vec3f(1.0, 0.55, 0.55);
const SLATE = vec3f(0.07, 0.07, 0.085);
const SKY0 = vec3f(0.50, 0.55, 0.62);
const SKY1 = vec3f(0.18, 0.08, 0.10);
const SHEEN = vec3f(0.95, 0.12, 0.16);
const RIM = vec3f(0.88, 0.93, 1.0);
const UNDER = vec3f(0.95, 0.10, 0.14);
const MIRROR = vec3f(0.80, 0.08, 0.12);
const APP = vec3f(0.014, 0.012, 0.016);
const DIMX = vec3f(1.12, 1.06, 1.0);
const TOP2 = vec3f(0.94, 0.96, 1.0);
const DAY_SPACE = vec3f(0.016, 0.017, 0.021);
const DAY_DEEP = vec3f(0.044, 0.046, 0.054);
const DAY_FLOOR = vec3f(0.02, 0.02, 0.024);
const DAY_AIR = vec3f(0.25, 0.10, 0.12);
const DAY_CORNER = vec3f(1.0, 0.45, 0.45);
const LIT0 = vec3f(0.90, 0.88, 0.90);
const LIT1 = vec3f(0.84, 0.84, 0.88);
const LIT2 = vec3f(0.62, 0.64, 0.70);
const LITW0 = vec3f(0.92, 0.82, 0.84);
const LITW1 = vec3f(0.52, 0.55, 0.62);
const LITTL = vec3f(0.22, 0.24, 0.29);
const LITR = vec3f(0.40, 0.40, 0.46);
const LITEDGE = vec3f(1.0, 0.92, 0.92);
const LITF0 = vec3f(0.94, 0.46, 0.48);
const LITF1 = vec3f(0.80, 0.16, 0.20);
const LITFR = vec3f(0.46, 0.10, 0.14);
const LITLINE = vec3f(1.0, 0.82, 0.82);
const POOL = vec3f(1.0, 0.90, 0.88);
const POOLR = vec3f(0.98, 0.70, 0.70);
const DUSK = vec3f(0.66, 0.68, 0.74);
const WARM = vec3f(1.0, 0.99, 0.99);
const WARM_ADD = vec3f(0.01, 0.0, 0.0);
const DAY_BEAM_SIDE = vec3f(0.95, 0.40, 0.42);
const DAY_BEAMS = vec3f(0.95, 0.95, 1.0);
const DAY_UNDER0 = vec3f(0.70, 0.06, 0.10);
const DAY_UNDER1 = vec3f(0.92, 0.62, 0.66);
const FLOOR_TINT = vec3f(1.0, 1.0, 1.0);
