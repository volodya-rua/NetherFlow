// The intro (intro.rs), after head.wgsl. Its numbers in G: res the window (px), bres the name's picture at rest (px),
// c0.xy where the name's middle rests (px), c0.z whether its picture is there and c0.w 1 by day, time its clock (s),
// f.x how much of it shows (a skip's fade), calm 1 for the short, still one. ta: the name — r crisp, g / b / a blurred
// (bevel, soft focus, glow). Every colour of it made from the logo's own — the crimson marble record's reds, its ember
// orange, its dark veins and its cream — out of its palette's table at the end (intro.rs keeps the one it plays). Act 1
// (0 - 3.8 s) the logo, spun out of light: threads by the hundred in three depths, silk in a slow wind (0 - 0.5 s); a
// whirl draws them in round the window's middle, and each lays itself down as a groove of the record, the outermost
// first (0.4 - 1.5 s); as the rest are reeled in, what they covered comes up out of the dark: black and crimson liquid
// in folds of satin, wound about the record, a wave of light running out over it (1.3 - 2.5 s); the last threads close
// its label's ring, its hole's and, the brightest, its rim (1.25 - 1.95 s); its colours soak out through the grooves, its
// lower rim sags and runs down as its drips and its drop (1.55 - 2.55 s), a lamp's two wedges of light turning over it
// till they lie where its picture has them; then we go into its hole, the satin on through it (3.1 - 3.72 s). Every
// line's light is heat: white-hot in its core, cooling through the palette's colours to its deepest red at the edge of
// its glow, hotter where lines meet. ta is the record's picture there (its colours times how much of it there is), c1.xy
// its size (px), c1.z whether it's there, c1.w one of the record's own pixels in it; tb how far each place is from its
// outline. Act 2 (3.8 - 7.1 s) the name in glass in a universe: by night near-black deep space full of small stars, the
// floor's light low at its edges and along its horizon, faint beams rising from it, held to the end; by day (6:00 -
// 17:59) every move the same, its colours a lit room's: flooding from dark into the palette's light, deeper toward its
// top, a pool of light by its floor, the name in dark glass. Every move eased.

// (Act 2's times are this much later than they're written, since the logo's part was made longer — intro.rs's LEN has it
// too)
const SHIFT = 0.6;

fn win(t: f32, a: f32, b: f32) -> f32 { return clamp((t - a) / (b - a), 0., 1.); }
fn eo(x: f32) -> f32 { let t = clamp(x, 0., 1.); return 1. - (1. - t) * (1. - t) * (1. - t); }
fn eo4(x: f32) -> f32 { let t = 1. - clamp(x, 0., 1.); return 1. - t * t * t * t; }
fn eio(x: f32) -> f32 { let t = clamp(x, 0., 1.); return t * t * t * (t * (t * 6. - 15.) + 10.); }
fn sq(x: f32) -> f32 { return x * x; }
fn d2(v: vec2f) -> f32 { return dot(v, v); }

// (light as heat, e how much: at its faintest the palette's deepest red, then its reds and its hot colours, white-hot at
// the most — HOT how quickly red, green and blue fill up with it, HOT2 the white heat's)
fn heat(e: f32) -> vec3f { return 1. - exp(-(HOT * e + HOT2 * e * e)); }

// (a line's heat, px from it, lw its width: its core, and its glow — hot close to it, a faint red haze farther out)
fn line_heat(d: f32, lw: f32) -> f32 { return (1. - smoothstep(lw * 0.5, lw * 0.5 + 1.2, d)) * 3.5 + exp(-d / lw) * 2. + exp(-d / (6. * lw)) * 0.5; }

// (a light's reflection, c how nearly it's turned to us, n how sharp: never sharper than the surface turns within a px,
// so a thin crest is a line of light, not a row of dots)
fn shine(c: f32, n: f32, turns: f32) -> f32 {
  let k = 1. / (1. + n * turns * 0.05);
  return pow(c, n * k) * sqrt(k);
}

// (a light's crest on a fold: a soft one, how much of it, with a needle in it)
fn crest(c: f32, turns: f32, soft: f32) -> f32 {
  return shine(c, 90., turns) * soft + shine(c, 420., turns) * 1.2;
}

// (a surface under the lamp at L, s its slope: how nearly its reflection is turned to us, what it takes of its light)
fn lamped(s: vec2f, L: vec3f) -> vec2f {
  let nn = normalize(vec3f(-s, 1.));
  return vec2f(max(dot(nn, normalize(L + vec3f(0., 0., 1.))), 0.), sq(max(dot(nn, L), 0.)));
}

// ---------- Act 1: the logo ----------
// (the record in its own pixels, 610 x 1113: its ring's middle and half-axes; its hole's middle, where we go in; the room
// round it in the picture of its outline (tb: 665 x 916, each of its pixels 2 of the record's): tools/record.py)
const PIC = vec2f(610., 1113.);
const RING = vec2f(305., 325.);
const RAX = vec2f(302., 325.);
const HOLE = vec2f(319., 325.);
const LABEL_AT = vec2f(317.4, 324.7);
const LABEL = vec2f(98., 103.7);
const SPINDLE_AT = vec2f(318.4, 324.7);
const SPINDLE = vec2f(17.2, 18.9);
const AROUND = 360.;
const UNIT = 300.;
const TAU = 6.28318;

// (how far r is from its outline, below 0 inside; past the picture's edges, on from there)
fn outline(r: vec2f) -> f32 {
  let c = clamp(r, vec2f(1. - AROUND), PIC + AROUND - 1.);
  return textureSampleLevel(tb, smp, (c + AROUND) / (PIC + 2. * AROUND), 0.).r + length(r - c);
}

// (its picture at r, nothing past its edges)
fn picture(r: vec2f) -> vec4f {
  let uv = r / PIC;
  return textureSampleLevel(ta, smp, uv, 0.) * select(0., 1., all(uv > vec2f(0.)) && all(uv < vec2f(1.)));
}

// (the nearer of two shapes, run together where they meet)
fn melt(a: f32, b: f32, k: f32) -> f32 {
  let h = max(1. - abs(a - b) / k, 0.);
  return min(a, b) - h * h * k * 0.25;
}

// (picked by number, not from arrays: an array read by a number that changes is kept in memory, one a pixel, and a
// phone's graphics take many times as long over it)
fn three(i: i32, a: vec4f, b: vec4f, c: vec4f) -> vec4f { return select(select(c, b, i == 1), a, i == 0); }

// (as far out as the last threads still are, the others drawn in to the rim)
fn reeled(t: f32) -> f32 { return mix(9., 0.70, eo(win(t, 0.9, 2.15))); }

// (the threads, in three depths: the far ones fine and dim, the near ones soft. Each depth is one spiral, v counting its
// turns — a sheaf of threads to a turn, told apart by where in it they lie: hundreds, and no loop over them. Loose, its
// middle is far outside the window and the wind bends it: long sheaves of silk. Gathered, its middle is the disc's: its
// turns close up on the rim from outside, and inside it they're laid evenly, a groove a turn, from the rim in to `eye`.
// X from the disc's middle, its rim 1, Xx and Xy how it changes from a pixel to the next; fix what its shape has more
// than a circle, and how that changes; W2 half the window, in the same; L where the lamp is; lw a thread's width (px).
// Its light, as heat)
fn sweep(X: vec2f, Xx: vec2f, Xy: vec2f, fix: vec3f, t: f32, W2: vec2f, L: vec2f, lw: f32) -> f32 {
  let s = eio(win(t, 0.03, 1.12));
  let loose = 1. - s;
  let eye = mix(1.25, 0.30, eio(win(t, 0.42, 1.5)));
  let reel = reeled(t);
  let laid = 19.4 * eio(win(t, 0.3, 1.15)); // (its grooves: 58 in the three)
  let edge = mix(0.4, 0.012, eo(win(t, 0.4, 1.5)));
  let wound = 2.6 * eio(win(t, 0.7, 2.2)); // (how many turns more are drawn up against the rim)
  // (how far it all goes in one frame: a thread that runs across the screen is drawn as wide and as faint as a film
  // would have it, half the frame open — a thin line hopping from place to place would flicker)
  let ds = s - eio(win(t - 1. / 60., 0.03, 1.12));
  let dw = wound - 2.6 * eio(win(t - 1. / 60., 0.7, 2.2));
  let still = eio(win(t, 1.1, 1.8));
  let under = t > 2.6 && t < 3.3; // (the record lies on them)
  let gathered = s >= 1.; // (the three a third of a turn from each other: the first draws the grooves of all)
  let turn = 0.36 * (1. - eio(win(t, 0.25, 1.5)));
  let open = win(t, 0.9, 1.3);
  let hot = 1.2 * (1. - eio(win(t, 1.3, 2.0)));
  var e = 0.;
  // (its count read from the frame's numbers: a loop the shader compiler keeps a loop, not three copies — its program
  // made quickly)
  for (var i = 0; i < select(3, 1, t > 2.2) + i32(g.f.y); i++) {
    // its middle at first (half windows from the disc's), how much nearer us (its log), how soft (px at 1080)
    let a = three(i, vec4f(-0.90, -2.40, 0.1, 0.9), vec4f(-1.30, -1.90, 0.3, 1.0), vec4f(-1.60, -2.30, 0.9, 12.));
    // how steeply it winds, the folds in a turn, how bright, its seed
    let b = three(i, vec4f(0.38, 5., 0.7, 1.), vec4f(0.50, 4., 1.0, 2.), vec4f(0.34, 5., 0.9, 3.));
    let silk = i == 0;
    let near = exp(-a.z * loose);
    var x = (X - a.xy * W2 * loose) * near;
    let wind = vec3f(x.y * 1.5 + t * 1.3 + b.w, x.x * 0.95 + t * 1.6 + b.w * 2., x.x * 2.5 - t * 2.2 + b.w * 5. + x.y * 2.);
    if (loose > 0.) { x += loose * vec2f(0.14 * sin(wind.x), 0.36 * sin(wind.y) + 0.10 * sin(wind.z)); }
    let il = inverseSqrt(max(dot(x, x), 1e-6));
    let r = max(dot(x, x) * il + fix.x * s, 1e-3);
    // (nothing in the eye while it's open, on the label, past the last of them, under the record)
    if (r > max(0.9 * eye * near, 0.32) && (r < 1.02 || r < 1.4 * reel) && (r > 1. || !(under || (gathered && !silk)))) {
      // (how x, r and v change from a pixel to the next, worked out: v itself jumps a whole turn where the angle does)
      var bend = vec3f(0.);
      if (loose > 0.) { bend = loose * near * vec3f(0.21 * cos(wind.x), 0.342 * cos(wind.y) + 0.25 * cos(wind.z), 0.20 * cos(wind.z)); }
      let xx = Xx * near + vec2f(bend.x * Xx.y, bend.y * Xx.x + bend.z * Xx.y);
      let xy = Xy * near + vec2f(bend.x * Xy.y, bend.y * Xy.x + bend.z * Xy.y);
      let rr = vec2f(dot(x, xx), dot(x, xy)) * il + fix.yz * s;
      let ph = atan2(x.y, x.x);
      var up = step(r, 1.);
      if (!silk && wound > 0.) { up = exp(-(max(r, 1.) - 1.) / 0.45); }
      var lay = vec2f(0.); // (how many grooves are laid from there in, and how close)
      if (laid > 0.) {
        let sp = exp(min((1. - r) / edge, 80.));
        lay = laid * vec2f(edge * log(1. + sp), sp / (1. + sp));
      }
      let m = select(1., 3., gathered && r < 1.);
      let K = select(b.x * loose, b.x, r > 1.);
      let lr = log(r);
      var v = m * (K * lr - wound * up - lay.x + ph / TAU + f32(i) / 3. + turn);
      let gr = m * ((K / r + select(0., wound * up / 0.45, r > 1.) + lay.y) * rr + vec2f(x.x * xx.y - x.y * xx.x, x.x * xy.y - x.y * xy.x) * (il * il / TAU));
      // its folds: a sheaf's threads drawn together at one edge of it, thinning out to the other
      let free = select(loose, max(loose, 0.8 * smoothstep(1., 1.6, r)), silk);
      let steep = max(length(gr), 1e-6);
      let soft = max(lw, a.w * loose * g.res.y / 1080.); // (a thread's width, px; thin: in turns)
      var gl = steep;
      var co = 0.;
      var env = 1.;
      if (free > 0.) {
        let th = v * b.y * TAU + (6. - b.y) * ph + t * 1.1 + b.w * 2.;
        let bu = free * (0.62 + 0.32 * cos(ph * 3. - t * 0.9 + b.w));
        co = cos(th);
        v += bu / (b.y * TAU) * sin(th);
        gl *= abs(1. + bu * co);
        let tx = fract(th / TAU);
        env = mix(1., smoothstep(0., max(0.02, (soft + 0.7) * steep * b.y), tx) * (1. - tx) * sqrt(1. - tx), free);
      }
      let f = fract(v);
      let thin = soft * gl;
      let iw = inverseSqrt(d2(vec2f(thin, 0.08 * (dot(gr, a.xy * g.res) * 0.5 * ds - m * dw * up)))); // (one over its width as it runs)
      // a groove: a turn's one bright thread. Then its finer ones, eight to one before them, till they're too close to be
      // told apart (and the finest of all in the far ones only): from there on their mean
      var l = 0.;
      if (r < 1.02) {
        let d = (f - 0.5) * iw;
        l = mix(1.5 * thin, exp(-d * d * 1.4) * thin * iw, smoothstep(3.5, 7., m * iw)) * 1.1 * smoothstep(eye * 0.97, eye * 1.03, r) * smoothstep(1.02, 0.98, r);
      }
      let mean = 0.22 * m * smoothstep(4., 90., m / gl);
      let free_end = r < 1.;
      let last = select(0.72, 0.72 * (1. - still), silk);
      var J = 7.;
      var iwj = iw / 7.;
      var am = vec2f(1., 1.85 + last); // (this one's share of the light, and all those still to come)
      let n = select(2, 3, silk);
      for (var j = 0; j < n + i32(g.f.y); j++) {
        let vis = smoothstep(2.4, 5., iwj);
        var hh = vec2f(0.5);
        var one = mean * am.y;
        if (vis > 0.) {
          let z = f * J;
          let id = floor(z);
          let h1 = hl(vec2f(id + 40., b.w + J));
          let h2 = fract(h1 * 97.31);
          let d = (z - id - 0.5) * iwj - (h2 - 0.5) * 0.9 * max(iwj - 3.2, 0.);
          var run = 1.;
          if (loose > 0.) { run += loose * (0.4 * sin(9. * ph + TAU * 3. * h2 - t * 6. * (0.6 + h1)) - 0.1); } // (light running along it)
          one = am.x * mix(mean, exp(-d * d * 1.4) * thin * iw * (0.14 + 1.9 * h1 * h1 * h1 * h1) * run, vis) + select(0., mean * (am.y - am.x), j == n - 1);
          hh = mix(hh, vec2f(h1, h2), vis);
        }
        if (r < 1.45 * eye * near) { one *= smoothstep(eye * (0.9 + 0.25 * hh.y), eye * (1.05 + 0.4 * hh.y), r / near); }
        if (r > 0.8 * reel && !free_end) { one *= smoothstep(reel * (1.05 + 0.35 * hh.x), reel * (0.8 + 0.25 * hh.x), r); }
        l += one;
        if (vis <= 0.) { break; }
        J *= 8.;
        iwj *= 0.125;
        am = vec2f(select(0.85, last, j == 1), am.y - am.x);
      }
      // the lamp: a thread shines where it runs across its light — a sheen on the silk, on the grooves its two wedges
      let ld = abs(dot(gr, L)) / steep;
      let ld6 = ld * ld * ld * ld * ld * ld;
      let sh = ld6 * ld6 * ld * ld;
      l *= env * mix(1.0 + 0.6 * co + 1.7 * ld6, 0.22 + 2.2 * sh, s);
      if (abs(r - 1.) < 0.1) { l *= mix(1., smoothstep(0., 4.5, abs(r - 1.) / max(length(rr), 1e-5)), open); } // (the rim: a dark line till it's closed)
      // (hotter the closer they run to the rim)
      var bright = b.z;
      if (m > 1.) {
        let which = fmod(v, 3.);
        bright = 0.7 + 0.3 * step(which, 1.) + 0.2 * step(2., which);
      }
      e = e * (1. - 0.6 * env * loose) + l * bright * (1. + hot * exp(-abs(r - 1.) * 1.3)) * smoothstep(0.32, 0.335, r);
    }
  }
  return e;
}

// ---- the liquid ----
// What lies at a place of the window: where in the still marble it came from (s), how that changes across the screen
// (dx, dy: known, not asked of the pixels beside it — how far it's drawn out there), its waves' slope (g).
struct Flow { s: vec2f, dx: vec2f, dy: vec2f, g: vec2f };

// (stirred, a how much: five waves pushing it aside one after another, each finer and across the one before, its hole
// where it was)
fn stirred(x: vec2f, t: f32, a: f32) -> Flow {
  var f: Flow;
  f.s = x;
  f.dx = vec2f(1., 0.);
  f.dy = vec2f(0., 1.);
  f.g = vec2f(0.);
  var d = vec2f(0.45, 0.893);
  var k = 1.25;
  var w = 0.50;
  var ph = 5.1 + t * 0.35;
  // (its count read from the frame's numbers: a loop the shader compiler keeps a loop, its program made quickly)
  for (var i = 0; i < 5 + i32(g.f.y); i++) {
    let v = dot(f.s, d) * k + ph;
    let gv = vec2f(dot(f.dx, d), dot(f.dy, d)) * k;
    let c = cos(v);
    let e = vec2f(-d.y, d.x) * w * a;
    f.g += w * c * gv;
    f.s += e * (sin(v) - sin(ph));
    f.dx += e * c * gv.x;
    f.dy += e * c * gv.y;
    d = vec2f(-0.737 * d.x - 0.676 * d.y, 0.676 * d.x - 0.737 * d.y);
    k *= 1.42;
    w *= 0.70;
    ph += 1.9;
  }
  return f;
}

// (then drawn in by k, the more the farther out, and wound into a spiral as it is; turned; whirled close round the hole.
// gk, gt: how k and turn themselves change with the place)
fn coiled(f0: Flow, k: f32, gk: vec2f, turn: f32, gt: vec2f, whirl: f32) -> Flow {
  var f = f0;
  let r2 = dot(f.s, f.s);
  let q = 1. / (1. + k * r2);
  let r3 = r2 * q; // (how far out it came from, squared)
  let we = whirl * exp(-r3 / 0.055);
  let a = log(1. + k * r2) + turn + we;
  let to = mat2x2f(cos(a), sin(a), -sin(a), cos(a)) * sqrt(q);
  f.s = to * f0.s;
  let across = vec2f(-f.s.y, f.s.x);
  let pull = across * (2. * k * q - we * 2. / 0.055 * q * q) - f.s * k * q; // (how it moves as r2 / 2 grows)
  let more = across * r3 - f.s * 0.5 * r3; // (as k does)
  f.dx = to * f0.dx + pull * dot(f0.s, f0.dx) + more * gk.x + across * gt.x;
  f.dy = to * f0.dy + pull * dot(f0.s, f0.dy) + more * gk.y + across * gt.y;
  return f;
}

// The folds it lies in: three sizes, the finer following the larger, each gone before it's finer than the screen can show
// (te: one px of it, in the liquid's measure). g their slope; o how high on the largest we are (0 - 1), go how that
// changes; v how far from a fine one's crease (px); w how much the slope turns within a px; op how much light gets down
// here, on the marble and in the pool: little between the largest, less in a sharp bottom.
struct Folds { g: vec2f, o: f32, go: vec2f, v: f32, w: f32, op: vec2f };
fn folds(f: Flow, t: f32, te: f32) -> Folds {
  let a = vec2f(0.8, 0.6);
  let b = vec2f(-0.5, 0.86);
  let e = vec2f(0.28, 0.96);
  let ga = vec2f(dot(f.dx, a), dot(f.dy, a));
  let gb = vec2f(dot(f.dx, b), dot(f.dy, b));
  let gc = vec2f(dot(f.dx, e), dot(f.dy, e));
  let v0 = dot(f.s, b) * 4. + t * 0.5;
  let v1 = dot(f.s, a) * 12. + 1.6 * sin(v0);
  let g1 = ga * 12. + 6.4 * cos(v0) * gb;
  let v2 = dot(f.s, b) * 31. + 2.2 * sin(v1 * 0.7 + 1.);
  let g2 = gb * 31. + 1.54 * cos(v1 * 0.7 + 1.) * g1;
  let v3 = dot(f.s, e) * 97. + 1.7 * sin(v2) + 2.1 * sin(v1);
  let g3 = gc * 97. + 1.7 * cos(v2) * g2 + 2.1 * cos(v1) * g1;
  let l1 = length(g1);
  let l2 = length(g2);
  // (how steep each could be hereabouts at the most)
  let m1 = length(ga) * 12. + length(gb) * 6.4;
  let m2 = length(gb) * 31. + m1 * 1.54;
  let k1 = smoothstep(2.4, 1.2, m1 * te);
  let k2 = smoothstep(2.0, 1.0, m2 * te);
  let k3 = smoothstep(1.6, 0.7, (length(gc) * 97. + m2 * 1.7 + m1 * 2.1) * te);
  // (round on top, sharp at the bottom: each slope goes as s / d)
  let l = vec3f(l1, l2, length(g3));
  let k = vec3f(0.62 * k1, 0.30 * k2, 0.18 * k3);
  let s = sin(vec3f(v1, v2, v3));
  let c = cos(vec3f(v1, v2, v3));
  let d = vec3f(1.12 + l1 * te, 1.3 + l2 * te * 1.5, 1.25) + c;
  let back = vec3f(26. * dot(gb, gb), 1.1 * l1 * l1, 1.7 * l2 * l2 + 2.1 * l1 * l1); // (how soon each turns back on itself)
  let slope = s / d * k / (l + vec3f(1.5, 6., 9.) + vec3f(2., 1., 1.) * back * te);
  let sharp = max(-(c * d + s * s) / (d * d) * k * l * te, vec3f(0.));
  var o: Folds;
  o.g = -slope.x * g1 - slope.y * g2 - slope.z * g3;
  o.o = 0.5 + 0.43 * c.x * k1 + 0.07 * c.y * k2;
  o.go = -0.43 * s.x * g1 * k1 - 0.07 * s.y * g2 * k2;
  o.v = abs(fract(v2 / 6.28318) - 0.5) * 6.28318 / max(l2 * te * k2, 1e-3);
  o.w = 0.0012 + te * te * (0.6 * (l1 * l1 + back.x) + 0.1 * (l2 * l2 + back.y));
  o.op = vec2f(0.06, 0.135) + vec2f(0.94, 0.865) * smoothstep(0.02, 0.5, o.o);
  o.op /= 1. + dot(sharp * sharp, vec3f(60., 15., 15.));
  return o;
}

// ---- the pool ----
// What the record hangs over once the threads are drawn in: black liquid in folds of satin, wound about it, ember on their
// ridges — lit by the lamp (L), by a second one low and across from it, by the record's own glow, and by a wave of light
// that runs out over it as the rim closes. x the place, from the hole, in UNITs; te one px of the screen in that; tp its
// clock; far how many of the disc's radii out, gf which way; own how far outside the record (px), r where in its picture.
struct Pool { c: vec3f, hot: f32, op: f32, sheen: f32 };
fn pool(x: vec2f, te: f32, tp: f32, into: bool, far: f32, gf: vec2f, own: f32, r: vec2f, px: f32, L: vec3f, big: f32, t: f32) -> Pool {
  // (z how much of it is stirred: none close to the record, all of it farther out, and closer and closer as it goes)
  let under = 0.45 * eio(win(t, 1.62, 3.));
  let z0 = mix(1.03, 0.4, under);
  let z1 = mix(2., 0.95, under) - z0;
  let zt = select(clamp((far - z0) / z1, 0., 1.), 1., into);
  let z = zt * zt * (3. - 2. * zt);
  let gz = 6. * zt * (1. - zt) / z1 * UNIT * gf / RAX / max(far, 1e-3);
  let az = 0.8 * z;
  var f0 = stirred(x, tp, az);
  let drift = (f0.s - x) / max(az, 1e-3) * 0.8; // (how it moves as z grows)
  f0.dx += drift * gz.x;
  f0.dy += drift * gz.y;
  let turn = 1.8 * eo(tp / 3.4);
  let f = coiled(f0, 2.2 * z, 2.2 * gz, turn * z + select(0., 3., into), turn * gz, select(0., 2.8, into));
  let fo = folds(f, tp, te);
  let gl = fo.go * te;
  let fold = f0.g * 0.35 + fo.g - gl / (length(gl) + fo.w) * 0.8;
  let at = lamped(fold, L);
  let low = max(dot(normalize(vec3f(-fold, 1.)), normalize(vec3f(-L.xy, 1.62))), 0.);
  let glow = select(exp(-max(far - 1., 0.)), 0.4, into);
  let front = mix(0.4, 7., win(t, 1.45, 2.45));
  let wave = exp(-sq((far - front) / 0.7)) * smoothstep(1.45, 1.65, t) * (1. - smoothstep(2.1, 2.5, t));
  // (at first only what light the threads still about the disc throw on it, the rest in the dark; lit where the wave has been)
  let day = select(max(1.2 * exp(-max(far - reeled(t), 0.) * 1.1), smoothstep(front + 0.9, front - 0.9, far)) * 0.8 + 0.2, 1., into || t > 2.6);
  let lamp = 0.30 + exp(-d2((x - vec2f(0.1, 0.35)) * vec2f(0.30, 0.42)));
  let lit = fo.op.y * (shine(at.x, 30., fo.w) * 0.75 + at.y * 0.2 + shine(low, 12., fo.w) * 0.38) * ((0.75 + 1.45 * glow) * day + 1.3 * wave);
  // (darker close under the record and in its shadow, which turns with the lamp)
  var dark = 1.;
  if (!into) {
    dark = 1. - 0.7 * exp(-max(own, 0.) / (86. * px)) * smoothstep(1.65, 2.3, t);
    if (t > 1.9) { dark *= 1. - 0.7 * smoothstep(34., -20., outline(r + L.xy * 34.)) * smoothstep(1.9, 2.6, t); }
  }
  // (gold threads in the creases of the fine folds; a haze on the largest ones' ridges; the last of the record's glow
  // lying on the folds under its drop)
  let mo = n(x * 2.3 + vec2f(t * 0.9, -t * 0.6)); // (its heat is never even)
  let crease = (exp(-fo.v / big / 1.1) * 1.6 + exp(-fo.v / big / 5.) * 0.5) * smoothstep(0.35, 0.8, fo.o) * smoothstep(0.5, 0.85, mo);
  let haze = exp(-max(1.03 - fo.o, 0.) / max(length(gl), 0.003) / (26. * big)) * 0.22;
  var last = 0.;
  if (!into) {
    last = exp(-sq((r.x - 285.) / 330.) - max(r.y - PIC.y, 0.) / 340.) * smoothstep(960., 1130., r.y) * smoothstep(1.8, 2.6, t)
      * (0.10 + fo.op.x * (0.45 + 2.2 * shine(at.x, 14., fo.w)));
  }
  var o: Pool;
  o.c = (GROUND + 1. - exp(-(SATIN * lit + HOT2 * lit * lit))) * dark;
  o.hot = ((crest(at.x, fo.w, 3.) * fo.op.x * (1. + 0.8 * wave) + crease * 2.4 * (0.3 + glow + 1.5 * wave)) * lamp * dark + haze) * day * smoothstep(1.28, 1.7, t) + last;
  o.op = fo.op.x;
  o.sheen = shine(at.x, 14., fo.w);
  return o;
}

// (a ring drawn round by the last thread to come to it: d how far from its line (px), x from its middle, u of it drawn
// from an angle, its tip hot)
fn closing(d: f32, x: vec2f, from_: f32, u: f32, w: f32) -> f32 {
  let a = fract((atan2(x.y, x.x) - from_) / TAU);
  let v = u * 1.07; // (on past where it began, which fades in: no seam)
  let on = mix(smoothstep(v + 0.01, v - 0.01, a + 1.), smoothstep(v + 0.01, v - 0.01, a), smoothstep(0., 0.05, a)) * step(0.001, u);
  let at = (fract(a - v + 0.5) - 0.5) * 26.;
  let tip = exp(-at * at) * smoothstep(0., 0.1, u) * (1. - smoothstep(0.9, 1., u));
  let dd = d * d / (w * w);
  return exp(-dd * 1.4) * 1.6 * (on + tip * 3.) + exp(-d / (3. * w)) * 0.25 * on + exp(-dd * 0.1) * 0.6 * tip;
}

// (how far ahead of the others the colour is in groove i, at an angle)
fn soak(a: f32, i: f32) -> f32 {
  let k = hl(vec2f(i, 5.)) * TAU;
  return 0.075 * sin(a * 2. + k * 3.) + 0.05 * sin(a * 3. - k * 7.) + 0.035 * sin(a * 7. + k * 11.);
}

// (its drips: each as long as c.x, between the columns c.y and c.z of its picture; how far down they've run, how far r is
// from one)
fn runs(len: f32, t: f32) -> f32 { return eio(win(t, 1.55 + 0.15 * (1. - len / 328.), 2.5)); }
fn drip(r: vec2f, c: vec3f, t: f32) -> f32 {
  let x = clamp(r.x, c.y, c.z);
  let y = r.y + (c.x + 48.) * (1. - runs(c.x, t)) - 712. - c.x;
  return outline(vec2f(x, 712. + c.x + min(y, 0.))) + max(y, 0.) + abs(r.x - x);
}
fn column(x: f32, between: f32) -> vec3f {
  let c = select(select(vec3f(82., 90., 183.), vec3f(213., 183., between), x > 183.), vec3f(328., between, 348.), x > between);
  return select(select(c, vec3f(141., 348., 428.), x > 348.), vec3f(31., 428., 520.), x > 428.);
}

fn record(fp: vec2f, t: f32) -> vec3f {
  let p = vec2f(fp.x - g.res.x * 0.5, g.res.y * 0.5 - fp.y) / g.res.y;
  // the ground: the palette's dark, a little lighter in its middle, its own colour at the very edges
  var c = mix(GROUND0, GROUND1, exp(-d2(p * vec2f(0.7, 1.0)) * 2.4));
  c = mix(c, EDGE, smoothstep(0.42, 1.0, length(p * vec2f(0.56, 1.0))));
  // the record's place: its corner on whole pixels; its disc in the window's middle and nearer us till it melts; the
  // flare: we go into its hole, which comes to the middle of the window
  let flare = win(t, 3.1, 3.72);
  let k = exp(3.2 * pow(flare, 1.8));
  let u = g.c1.w;
  let o = floor((g.res - g.c1.xy) * 0.5);
  let eye = o + HOLE * u;
  let mid = o + RING * u;
  let back = eio(win(t, 0.9, 2.4));
  let zoom = mix(1.3, 1., back);
  let at = mix(eye, g.res * 0.5, eio(flare));
  let r = (eye + (mid + (fp - mix(g.res * 0.5, mid, back)) / zoom - at) / k - o) / u;
  let px = u * k * zoom;
  // (its hole: how far outside it (px) as it opens, whether we see through it)
  let hd = (length((r - HOLE) / vec2f(0.9, 1.)) - 5. - 165. * eio(win(flare, 0.15, 0.92))) * px;
  let into = flare > 0. && hd < 0.;
  let lw = max(1.1, g.c1.y / 708.);
  let big = max(g.c1.y / 777., 0.5); // (its light reaches as far for its size, whatever that is)
  // the disc's own coordinates, its rim 1 and its label's middle its own: round at first, its lower half sagging as it
  // melts till it's the record's shape (worked out from its outline: 7 of its pixels off at most)
  let sag = eio(win(t, 1.25, 2.3));
  let far = length((r - RING) / RAX);
  var X = (r - RING - vec2f(18.2, -0.4) * (1. - min(far, 1.))) / RAX;
  let y2 = max(X.y, 0.) * max(X.y, 0.);
  let low = y2 * y2 / (y2 * y2 + 1.6);
  X.y -= 0.364 * low * sag;
  var rho = length(X);
  if (sag > 0.) {
    let off = max(far - 1., 0.) * 2.5;
    let nx = 2. + 1.72 * sag * pow(low, 0.66) / (1. + off * off);
    rho = pow(pow(abs(X.x), nx) + pow(abs(X.y), nx), 1. / nx);
  }
  let y1 = r.y + 172. * low * (1. - sag);
  let R = 313. * px;
  let body = (rho - 1.) * 313.;
  var rim = body;
  var od = 1e3;
  var hang = 1e3;
  var len = 0.;
  var rd = r;
  let settled = t >= 2.55; // (all of it where it stays: as its outline is)
  if (t > 1.25 && !settled) {
    if (rho > 0.75 && rho < 1.4 && y1 < 680.) { rim = mix(body, outline(vec2f(r.x, y1)), smoothstep(0.75, 1., rho) * sag * (1. - smoothstep(480., 680., y1))); }
    if (y1 > 640.) {
      // its drips run down out of it, the longest first; its drop let go by that one, slowing to where it hangs
      let between = 247. + 17. * smoothstep(1.95, 2.25, t) * (1. - smoothstep(780., 880., y1));
      let col = column(r.x, between);
      len = col.x;
      let held = 1. - eio(win(t, 2.0, 2.55));
      rd = vec2f(r.x - 16. * held, y1 + (83. + 376. * (1. - eio(win(t, 1.55, 2.5)))) * held);
      od = outline(vec2f(rd.x, max(rd.y, 1046.))) + max(1046. - rd.y, 0.);
      let ry = vec2f(r.x, y1);
      hang = min(drip(ry, col, t), drip(ry, column(select(col.z + 1., col.y - 1., r.x - col.y < col.z - r.x), between), t));
      let over = max(716. - y1, 0.);
      rim = melt(rim, min(hang, od) + 0.03 * over * over, 26.);
    }
  }
  if (t > 2.3) { rim = mix(rim, mix(body, outline(r), smoothstep(0.75, 1., rho)), eio(win(t, 2.3, 2.55))); }
  // the lamp, going round it once and slowing to where the record's own light lies
  let la = 1.033 - 6.34 * pow(1. - win(t, 0., 3.1), 2.);
  let L = vec2f(cos(la), sin(la));
  let up = vec2f(dpdx(rho), dpdy(rho));
  let wl = abs(dot(up, L)) / max(length(up), 1e-6);
  let Xr = X * (rho / max(length(X), 1e-4));
  let fix = (rim - body) / 313. * select(smoothstep(40., 0., rim) * smoothstep(640., 600., y1), 1., rim < 0.);
  let Xx = dpdx(Xr);
  let Xy = dpdy(Xr);
  let fixed = vec3f(fix, dpdx(fix), dpdy(fix));
  let own = rim * px;
  let sl = vec2f(dpdx(own), dpdy(own));
  var e = 0.;
  if (t < 2.6) { e = sweep(Xr, Xx, Xy, fixed, t, g.res * 0.5 / R, L, lw); }
  // the disc dark under its grooves; round it, where the threads are gone, the pool
  let there = eio(win(t, 1.0, 1.9));
  let inside = smoothstep(1., -1., own);
  c *= 1. - 0.75 * there * inside;
  e *= 1.6 * smoothstep(0., 0.12, t);
  let bare = select(smoothstep(0.9, 1.35, far / reeled(t)) * smoothstep(1.3, 1.6, t), 1., into);
  var pl = Pool(vec3f(0.), 0., 0., 0.);
  if (bare > 0.004 && (into || own > -3.)) {
    let te = select(1. / (UNIT * px), mix(1.5, 0.75, flare) / (UNIT * u), into); // (one px of the screen, in its measure)
    pl = pool(select((r - HOLE) / UNIT, (fp - at) * te, into), te, select(t, 0.12 + 0.45 * (t - 3.1), into), into, far, (r - RING) / RAX, own, r, px, normalize(vec3f(-L * 0.83, 0.62)), big, t);
    let s = bare * (1. - select(inside, 0., settled));
    c = mix(c, pl.c, s);
    e += pl.hot * s;
  }
  // (down a drip only the outermost of them: its middle is dark)
  e *= 1. - eio(win(t, 1.5, 1.8)) * smoothstep(672., 692., y1) * smoothstep(-7., -13., rim);
  // the last threads: the rim's, the label's ring, the hole's
  if (t > 1.25 && t < 2.5) {
    let lit = pow(wl, 4.);
    if (abs(rim) * px < 18. * lw) { e += closing(abs(rim) * px, X, 2.2, eio(win(t, 1.45, 1.95)), lw) * (0.35 + 1.1 * lit) * (1. - eio(win(t, 2.0, 2.5))); }
    if (rho < 0.5) {
      let lx = (r - LABEL_AT) / LABEL;
      let hx = (r - SPINDLE_AT) / SPINDLE;
      let two = closing(abs(length(lx) - 1.) * 101. * px, lx, 5.0, eio(win(t, 1.25, 1.65)), lw)
        + closing(abs(length(hx) - 1.) * 18. * px, hx, 1.0, eio(win(t, 1.4, 1.7)), lw);
      e += two * (0.6 + 1.8 * lit) * (1. - eio(win(t, 1.8, 2.2)));
    }
  }
  if (t > 1.5 && rim < 6. && !into) {
    // its colours soak out from its hole along its grooves, each its own way ahead or behind, then down its drips
    let rm = vec2f(r.x, y1 + (len + 48.) * (1. - runs(len, t)) * (1. - exp(-pow(max(y1 - 690., 0.) / 25., 2.))));
    let gv = rho * 58.2;
    let gw = R / 58.2;
    let ga = clamp(0.5 + (fract(gv) - 1.) * gw, 0., 0.5) - clamp(0.5 - fract(gv) * gw, 0., 0.5);
    let ang = atan2(X.y, X.x);
    let ahead = mix(soak(ang, floor(gv)), soak(ang, floor(gv) + sign(ga)), abs(ga)) * smoothstep(0.30, 0.45, rho);
    let behind = 2.415 * eio(win(t, 1.55, 2.45)) - 0.14 - select(rho, 1. + (rm.y - 700.) / 400., rm.y > 700.)
      + select(ahead, 0.05 * sin(r.x * 0.62) + 0.05 * sin(r.x * 0.27 + 1.), y1 > 700.);
    let in_it = all(rm > vec2f(0.)) && all(rm < vec2f(PIC.x, select(718. + len, PIC.y, settled)));
    var pic = textureSampleLevel(ta, smp, rm / PIC, 0.) * select(0., 1., in_it);
    if (od < 4. && rd.y < PIC.y) {
      let drop = textureSampleLevel(ta, smp, rd / PIC, 0.) * smoothstep(-8., 0., hang);
      pic = pic * (1. - drop.a) + drop;
    }
    pic *= g.c1.z * smoothstep(6., 3., rim) * smoothstep(0., 0.05, behind);
    if (flare > 0.) {
      // (in the dive, drawn out from the hole as far as it grows while a frame is up)
      pic = vec4f(0.);
      let st = (HOLE - r) * 0.007 * pow(flare, 0.8);
      for (var i = 0; i < 6 + i32(g.f.y); i++) { pic += picture(r + st * f32(i)); }
      pic *= g.c1.z / 6.;
    }
    // (wet at their edge: dark, the threads still glowing through)
    let wet = exp(-max(behind, 0.) / 0.10) * (1. - eio(win(t, 2.3, 2.6)));
    // the lamp's two wedges turning over it
    let lamp = pow(wl, 16.) * (0.75 + 0.25 * cos(gv * TAU)) * smoothstep(0.335, 0.36, rho) * (1. - smoothstep(0.94, 0.985, rho))
      * eio(win(t, 1.9, 2.3)) * (1. - eio(win(t, 2.75, 3.2)));
    c = c * (1. - pic.a) + pic.rgb * (1. - 0.6 * wet) + SHINE * lamp * pic.a * 0.34;
    e *= 1. - pic.a * (1. - wet * 0.9);
    // a light sliding down each drip, on the side that faces the lamp
    e += exp(-sq((rm.y - mix(660., 1230., eio(win(t, 1.95, 3.05)))) / 40.)) * smoothstep(700., 740., rm.y) * smoothstep(1.95, 2.1, t)
      * exp(-sq((own / big + 5.) / 3.)) * max(-sl.x / max(length(sl), 1e-3), 0.) * inside * 6.;
  }
  c = 1. - (1. - c) * (1. - heat(e));
  // the dive: the record lit by what's through its hole, whose edge is hot; through it, its heat all about us, never white
  if (flare > 0.) {
    var h = line_heat(abs(hd), 3. * big) * smoothstep(0., 0.3, flare);
    if (into) {
      let middle = exp(-d2(p * vec2f(0.75, 1.1)) * 3.);
      h += eio(win(t, 3.15, 3.65)) * (FLARE_E + FLARE_E2 * middle * eio(win(t, 3.4, 3.66))) * (0.25 + 1.3 * pl.op * (0.3 + pl.sheen));
      c *= mix(vec3f(1.), vec3f(1., 0.35, 0.2), smoothstep(3.54, 3.70, t));
    } else {
      let near = smoothstep(0.2, 0.75, flare);
      let by = exp(-hd / (0.12 * g.res.y));
      c *= mix(vec3f(1.), FLARE_MUL * (0.22 + 1.1 * by), near) + vec3f(0.5, 0.3, 0.1) * by * smoothstep(0.05, 0.3, flare);
      h += near * (0.04 + exp(-hd / (0.032 * g.res.y)));
    }
    c = 1. - (1. - c) * (1. - heat(h));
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
// Act 1: its ground (at the edges, in its middle, at the very edges of the window), its heat (HOT, HOT2: see heat), the
// record's warmth on the silk behind it, the lamp's light on it; the flare: the record as we go in, its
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
const GROUND = vec3f(0.0084, 0.0028, 0.0035);
const SATIN = vec3f(1.0, 0.034, 0.040);
const GROUND0 = vec3f(0.024, 0.008, 0.010);
const GROUND1 = vec3f(0.060, 0.016, 0.019);
const EDGE = vec3f(0.012, 0.004, 0.006);
const HOT = vec3f(1.0, 0.06, 0.045);
const HOT2 = vec3f(0.0, 0.045, 0.012);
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
const GROUND = vec3f(0.0091, 0.0021, 0.0046);
const SATIN = vec3f(1.0, 0.020, 0.072);
const GROUND0 = vec3f(0.026, 0.006, 0.013);
const GROUND1 = vec3f(0.068, 0.014, 0.030);
const EDGE = vec3f(0.013, 0.003, 0.008);
const HOT = vec3f(1.0, 0.035, 0.085);
const HOT2 = vec3f(0.0, 0.035, 0.030);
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
const GROUND = vec3f(0.0035, 0.0028, 0.0035);
const SATIN = vec3f(1.0, 0.022, 0.034);
const GROUND0 = vec3f(0.010, 0.008, 0.010);
const GROUND1 = vec3f(0.036, 0.012, 0.015);
const EDGE = vec3f(0.016, 0.021, 0.029);
const HOT = vec3f(1.0, 0.03, 0.04);
const HOT2 = vec3f(0.0, 0.06, 0.07);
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
