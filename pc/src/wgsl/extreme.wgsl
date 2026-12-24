// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Extreme lyrics (extreme.rs), the page's two passes: the cards — each a word, a letter or a shape from the atlas,
// seen through the camera — drawn into a picture of their own (fs_card), then that picture laid on the look's ground
// with the words' own glow (fs_film; no film over it: no grain, lines, flicker, fringes, leaks or vignette), over the
// backdrop and under everything else; and a picture's smaller levels, each from the one before (fs_half: what
// WebGL's generateMipmap made).

struct U {
  R: vec2f, S: vec2f,           // the words' picture (px); the screen's (px)
  C: vec2f, time: f32, kick: f32, // the lyrics' middle (0…1 from the top left), the clock (s), the beat
  burst: f32, ground: f32, seed: f32, glow: f32,
  invert: f32, flash: f32, vid: f32, dark: f32, // (dark: how dark the night ground is — .3 today)
  cA: vec4f, cB: vec4f,          // the song's two colours
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var sc: sampler;  // (smooth, clamped at the edges, through the smaller levels)
@group(0) @binding(2) var sm: sampler;  // (the cover's: mirrored past its edges)
@group(0) @binding(3) var A: texture_2d<f32>;  // the atlas: red the letters' fill, green their outline
@group(0) @binding(4) var E: texture_2d<f32>;  // the emoji, in colour
@group(0) @binding(5) var CV: texture_2d<f32>; // the album cover
@group(0) @binding(6) var T: texture_2d<f32>;  // the words as drawn (the film's), or the level above (fs_half's)

// (the page's h1 and n2, the noise's corners from whole numbers alone — as head.wgsl's hl: a sine's last bits differ
// from a compiler's rearranging, and every cell's edge would show)
fn h1(p: vec2f) -> f32 {
  let q = vec2u(vec2i(floor(p)));
  var x = (q.x * 1597334677u) ^ (q.y * 3812015801u);
  x = (x ^ (x >> 16u)) * 2246822519u;
  x = (x ^ (x >> 13u)) * 3266489917u;
  x = x ^ (x >> 16u);
  return f32(x >> 8u) * (1. / 16777216.);
}
fn n2(p: vec2f) -> f32 {
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(h1(i), h1(i + vec2f(1., 0.)), f.x), mix(h1(i + vec2f(0., 1.)), h1(i + vec2f(1., 1.)), f.x), f.y);
}

// ---- the cards: p its corner (already seen through the camera: x·w, y·w, w), l where in the card (0…1), m: how much
// shows, how worn, what it's made of (0 ink, 1 chrome, 2 neon, 4 an emoji, 5 the cover, 6 an emoji's glow, 7 foil,
// 8 dots), a seed; b how blurred (0…1)
struct SV {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
  @location(1) l: vec2f,
  @location(2) fill: vec3f,
  @location(3) line: vec3f,
  @location(4) @interpolate(flat) m: vec4f, // (flat: its kind compared exactly, even on a tilted card)
  @location(5) b: f32,
};
@vertex fn vs_card(@location(0) p: vec3f, @location(1) uv: vec2f, @location(2) l: vec2f, @location(3) fill: vec3f, @location(4) line: vec3f, @location(5) m: vec4f, @location(6) b: f32) -> SV {
  var o: SV;
  o.pos = vec4f(p.xy, 0., p.z);
  o.uv = uv;
  o.l = l;
  o.fill = fill;
  o.line = line;
  o.m = m;
  o.b = b;
  return o;
}
@fragment fn fs_card(i: SV) -> @location(0) vec4f {
  // (the slopes first, where every pixel of a quad is still together: the samples below are taken in branches)
  let dx = dpdx(i.uv);
  let dy = dpdy(i.uv);
  let gl = vec2f(i.pos.x, u.R.y - i.pos.y); // (where WebGL's gl_FragCoord is: from the bottom)
  if (i.m.z == 4.) { return textureSampleGrad(E, sc, i.uv, dx, dy) * i.m.x; } // (an emoji: as it is)
  if (i.m.z == 6.) { let s = textureSampleLevel(E, sc, i.uv, i.b * 5.).a * i.m.x; return vec4f(i.fill * s, s); } // (its soft shadow or glow)
  var m = textureSampleGrad(A, sc, i.uv, dx, dy);
  if (i.b > .01) { m = textureSampleLevel(A, sc, i.uv, i.b * 5.); } // (blurred: a smaller level of the atlas, stretched)
  var f = m.r;
  var l = m.g;
  let w = i.m.y;
  if (w > 0.) { // worn print: the edges eaten into, specks gone
    let p = gl + i.m.w * 97.;
    let z = n2(p / 2.6) * .6 + n2(p / 13.) * .4 - .5;
    f = smoothstep(.32, .68, f + z * w);
    l = smoothstep(.2, .6, l + z * w * .6);
  }
  var fc = i.fill;
  if (i.m.z == 1.) { // chrome: sky above its horizon, dark ground below, a bright line between, sliding a little
    let y = i.l.y + sin(i.l.x * 4. + u.time * .8) * .05;
    fc = mix(mix(vec3f(.97, .98, 1.), i.fill, .35), i.fill * .22, smoothstep(.42, .56, y));
    fc += smoothstep(.07, 0., abs(y - .5)) * .8 + vec3f(.6, .7, 1.) * smoothstep(.75, 1., y) * .45;
  }
  if (i.m.z == 7.) { // holographic foil: rainbow bands sliding over it (across the screen: a word's letters share them), a sheen sweeping by
    let q = gl / u.R.y;
    let t = q.x * 1.1 + q.y * .6 + i.l.x * .3 - u.time * .3;
    fc = mix(.6 + .4 * cos(6.2832 * (t + vec3f(0., .33, .67))), vec3f(1.), .28) + smoothstep(.05, 0., abs(fract(q.x * .35 - q.y * .25 - u.time * .2) - .5)) * .6;
  }
  if (i.m.z == 8.) { // printed in dots, as a comic's colour is: darker dots, larger toward the bottom
    let d = length(fract(mat2x2f(.97, -.26, .26, .97) * gl / 7.) - .5);
    let r = .22 + i.l.y * .2;
    fc = mix(i.fill, i.fill * .55, smoothstep(r + .07, r - .07, d));
  }
  if (i.m.z == 5.) { // the cover through the letters (laid square over the middle of the screen)
    fc = textureSampleLevel(CV, sm, vec2f((i.pos.x - u.R.x * .5) / u.R.y + .5, i.pos.y / u.R.y), 0.).rgb * 1.12;
  }
  var c = mix(fc, i.line, l);
  if (i.m.z == 2.) { c = mix(i.line, i.fill, f); } // (neon: the colour round a white-hot core)
  let a = max(f, l) * i.m.x;
  return vec4f(c * a, a);
}

// ---- the words laid on the ground (with the music video under them: the words and their glow alone)
struct FV { @builtin(position) pos: vec4f };
@vertex fn vs_full(@builtin(vertex_index) k: u32) -> FV {
  let p = vec2f(f32((k << 1u) & 2u), f32(k & 2u));
  var o: FV;
  o.pos = vec4f(p * 2. - 1., 0., 1.);
  return o;
}
fn inside(v: vec2f) -> bool { return v.x >= 0. && v.x <= 1. && v.y >= 0. && v.y <= 1.; }
fn tx(v: vec2f, lod: f32) -> vec4f {
  let c = textureSampleLevel(T, sc, v, lod);
  return select(vec4f(0.), c, inside(v));
}
@fragment fn fs_film(i: FV) -> @location(0) vec4f { return film(i.pos.xy / u.S, 0.); }
// (the same over the panels' blurred copy, at its quarter size — the screen's, rounded down: gfx.rs' Under —, the
// words read from their level a quarter the size, so none of them is lost between its pixels)
@fragment fn fs_film_q(i: FV) -> @location(0) vec4f { return film(i.pos.xy / max(floor(u.S * .25), vec2f(1.)), 2.); }
// (uv: the point on the screen, 0…1 from the top left; lod: the words' level read)
fn film(uv: vec2f, lod: f32) -> vec4f {
  let px = uv * u.R; // (the words' picture's pixels)
  let g = u.ground;
  // the zoom burst of a cut: a blur along the line to the middle
  let zb = u.burst * .09 + u.kick * .015;
  var W = vec4f(0.);
  if (zb > .004) {
    for (var k = 0; k < 8; k++) { W += tx(mix(uv, u.C, zb * f32(k) / 7.), .5 + lod); }
    W /= 8.;
  } else {
    W = tx(uv, lod);
  }
  // glow round the letters, from their blurred levels (the beat lifts it, never washes it out)
  let emit = tx(uv, 4.5).rgb * u.glow * (.55 + u.kick * .45 + u.burst * .6);
  let light = g == 2. || g == 3. || g == 7.; // (paper, white, lime: dark ink, unreadable straight over the video)
  if (u.vid > .5 && !light) { // (the music video under them: the words and their own glow alone — nothing else over the video)
    let V = vec4f(W.rgb + emit, max(W.a, min(1., max(emit.r, max(emit.g, emit.b)))));
    return vec4f(clamp(V.rgb, vec3f(0.), vec3f(V.a)), V.a);
  }
  // the ground
  var col = vec3f(.03, .012, .02); // night: the backdrop through, darker and warmer
  var a = u.dark;
  let mott = n2(uv * vec2f(3., 2.) + u.seed) * .6 + n2(uv * 11. + u.seed) * .4;
  let fib = n2(px * vec2f(.9, .08) + u.seed) * .5 + n2(px / 3.) * .5;
  if (g == 1.) {
    col = mix(vec3f(.16, .01, .025), vec3f(.5, .045, .06), (1. - length(uv - .5) * 1.1) * (.7 + mott * .5));
    col = mix(col, u.cA.rgb * .35, .15);
    a = .9;
  } else if (g == 2.) {
    col = vec3f(.47, .455, .44) * (.9 + fib * .14) - vec3f(.02, .04, .06) * smoothstep(.55, .9, mott);
    a = .93;
  } else if (g == 3.) {
    col = vec3f(.87, .85, .81) * (.93 + fib * .08) - vec3f(.03, .045, .06) * smoothstep(.6, .95, mott);
    a = .96;
  } else if (g == 4.) {
    col = mix(vec3f(.07, .11, .55), vec3f(.86, .24, .7), smoothstep(0., 1., uv.x * .8 + uv.y * .4 + (mott - .5) * .35));
    col += .14 * smoothstep(.025, 0., abs(uv.y - .28 - .05 * sin(uv.x * 6. + u.time * .3)));
    a = .92;
  } else if (g == 6.) { // the cover's colours, drifting round one another, dimmed (a music app's lyrics screen)
    let t2 = u.time * .07;
    col = mix(u.cA.rgb * .5, u.cB.rgb * .55, smoothstep(.15, .85, n2(uv * 1.5 + vec2f(t2, -t2 * .7))));
    col = mix(col, u.cA.rgb * .3 + u.cB.rgb * .25, smoothstep(.2, .9, n2(uv * 2.4 - vec2f(t2 * .8, t2)))) * (.75 + mott * .2);
    a = .95;
  } else if (g == 5.) {
    col = vec3f(.03, .028, .034) * (.8 + mott * .4);
    a = .96;
  } else if (g == 7.) { // lime, flat
    col = vec3f(.54, .81, 0.) * (.96 + mott * .06);
    a = 1.;
  } else if (g == 8.) { // clear
    col = vec3f(0.);
    a = 0.;
  }
  if (u.vid > .5) { a *= .8; } // (a light ground over the music video: kept, at 80 %, so its ink stays readable)
  var P = vec4f(col * a, a) * (1. - W.a) + W;
  P = vec4f(P.rgb + emit, max(P.a, min(1., max(emit.r, max(emit.g, emit.b)))));
  P += vec4f(.95, .9, .85, 1.) * u.flash * .3;
  if (u.invert > .5) { P = vec4f(P.a - P.rgb, P.a); }
  P.a = clamp(P.a, 0., 1.);
  return vec4f(clamp(P.rgb, vec3f(0.), vec3f(P.a)), P.a);
}

// ---- a picture's next smaller level: the four pixels under each of its own, averaged
@fragment fn fs_half(i: FV) -> @location(0) vec4f {
  let d = max(vec2f(textureDimensions(T) / 2u), vec2f(1.));
  return textureSampleLevel(T, sc, i.pos.xy / d, 0.);
}
