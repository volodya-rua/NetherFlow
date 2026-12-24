// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The backdrop's frame: the scene before this (scene(uv, t, fc): uv from the middle, a screen's height 1 unit, times the
// mood's zoom; t the slow clock; fc the pixel, y up), darker to the corners and a breath brighter on each beat for the
// backgrounds (VIG; a theme's own scene lights itself), and a hair of dither against banding.
@fragment fn fs_bg(i: VO) -> @location(0) vec4f {
  let R = g.bres;
  let fc = vec2f(i.pos.x, R.y - i.pos.y);
  var uv = (fc - .5 * R) / R.y * g.f.x;
  uv *= 1. - g.bass * .05;
  var col = scene(uv, g.time * .05, fc);
  if (VIG) {
    col *= (1. - smoothstep(.1, 1.35, length(uv / g.f.x * vec2f(.8, 1.)))) * .85 + .15;
    col *= 1. + g.bass * .45;
  }
  col += (h(fc + fract(g.time * 7.) * 91.) - .5) * g.dither;
  return vec4f(col, 1.);
}
