// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Extreme lyrics' music video (extreme/mv.rs), the page's VED_FS as the music video draws it: the video filling the
// screen (its overflow cut off), zoomed a little and drifting, the frame before a cut held and dissolving away, in its
// own colours (no grade, fringes or vignette) — over the backdrop at its opacity (the page's .vedit, fading over .6 s),
// under the words. The picture comes as Windows
// decodes it: its brightness (Y) and, at half size, its colour (U and V side by side: NV12).

struct U {
  S: vec2f, VS: vec2f,           // the screen (px); the video (px)
  off: vec2f, z: f32, hold: f32, // the drift, the zoom, how much the held frame shows
  fade: f32, m601: f32, HS: vec2f, // the opacity; an older video's colours (BT.601); the held frame's size
  dim: f32, qx: f32, qy: f32, p3: f32, // Your video's dimming (its lighter parts most); the panels' blurred copy (px)
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var sm: sampler;
@group(0) @binding(2) var Y: texture_2d<f32>;  // the frame showing
@group(0) @binding(3) var C: texture_2d<f32>;
@group(0) @binding(4) var HY: texture_2d<f32>; // the frame held over a cut
@group(0) @binding(5) var HC: texture_2d<f32>;

struct FV { @builtin(position) pos: vec4f };
@vertex fn vs_full(@builtin(vertex_index) k: u32) -> FV {
  let p = vec2f(f32((k << 1u) & 2u), f32(k & 2u));
  var o: FV;
  o.pos = vec4f(p * 2. - 1., 0., 1.);
  return o;
}

// (a point on the screen, 0…1 from the top left → the video's: filling the screen, its overflow cut off)
fn fit(p: vec2f, vs: vec2f) -> vec2f {
  let a = u.S.x / u.S.y;
  let va = vs.x / max(1., vs.y);
  let s = select(vec2f(a / va, 1.), vec2f(1., va / a), a > va);
  return (p - .5) * s + .5;
}
// (the video's own levels to the screen's: studio range, HD's colours — or SD's)
fn rgb(y: f32, c: vec2f) -> vec3f {
  let l = (y - 16. / 255.) * (255. / 219.);
  let d = (c - 128. / 255.) * (255. / 224.);
  if (u.m601 > .5) { return vec3f(l + 1.402 * d.y, l - .344136 * d.x - .714136 * d.y, l + 1.772 * d.x); }
  return vec3f(l + 1.5748 * d.y, l - .187324 * d.x - .468124 * d.y, l + 1.8556 * d.x);
}
fn tap(T: texture_2d<f32>, TC: texture_2d<f32>, q: vec2f) -> vec3f {
  let p = clamp(q, vec2f(.001), vec2f(.999));
  return rgb(textureSampleLevel(T, sm, p, 0.).r, textureSampleLevel(TC, sm, p, 0.).rg);
}
// (a video sharper than the screen — 4K on a 1080p one —: four taps across each pixel, not one, so its fine detail
// doesn't shimmer as it drifts)
fn px(T: texture_2d<f32>, TC: texture_2d<f32>, q: vec2f) -> vec3f {
  let dx = dpdx(q);
  let dy = dpdy(q);
  let ts = vec2f(textureDimensions(T));
  if (max(length(dx * ts), length(dy * ts)) <= 1.3) { return tap(T, TC, q); }
  let a = (dx + dy) * .25;
  let b = (dx - dy) * .25;
  return (tap(T, TC, q + a) + tap(T, TC, q - a) + tap(T, TC, q + b) + tap(T, TC, q - b)) * .25;
}

// (uv: the point on the screen, 0…1 from the top left)
fn video(uv: vec2f) -> vec4f {
  let asp = u.S.x / u.S.y;
  var p = uv - .5;
  p.x *= asp;
  p = p / u.z;
  p.x /= asp;
  p += .5 + u.off;
  var c = px(Y, C, fit(p, u.VS));
  if (u.hold > .001) { c = mix(c, px(HY, HC, fit(p, u.HS)), u.hold); }
  c = clamp(c, vec3f(0.), vec3f(1.));
  c *= 1. - u.dim * (.3 + .7 * dot(c, vec3f(.2126, .7152, .0722)));
  return vec4f(c * u.fade, u.fade);
}
@fragment fn fs_video(i: FV) -> @location(0) vec4f { return video(i.pos.xy / u.S); }
// (the same over the panels' blurred copy, at its quarter size: a panel frosts the video under it — gfx.rs' Under)
@fragment fn fs_frost(i: FV) -> @location(0) vec4f { return video(i.pos.xy / vec2f(u.qx, u.qy)); }
