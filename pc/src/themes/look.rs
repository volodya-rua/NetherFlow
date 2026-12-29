// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The themes' own looks for the app's pieces, as the page's .skin-<name> rules draw them: the panels (.moods, .smenu,
// .eq, .consent), the buttons (.seg button, .stepper .step, .pill, .pill.ghost, .nudge button), the play button (.core),
// a row under the pointer (.row:hover), the round buttons (.skip, .icon-btn), the covers' corners and the toasts — in each
// theme's own shapes (hand-drawn corners, cut corners, slants, a burst) and textures (stone, halftone, carbon), every
// number the page's. With no theme on, each says so (None, false) and the app draws its own.
use super::on;
use crate::screen::Cx;
use crate::ui::{fade, mix, rgb, Th, Txt};
use eframe::egui::emath::Rot2;
use eframe::egui::epaint::{Mesh, RectShape, Vertex, WHITE_UV};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId, Vec2};
use std::f32::consts::{FRAC_PI_4, PI, SQRT_2, TAU};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

fn name() -> &'static str {
    on().map_or("", |s| s.name)
}

// (CSS's colours with an alpha, as the page writes them)
fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a * 255.).round() as u8)
}

// ---------- shapes ----------

// (Stickman's hand-drawn corners, the page's --hand (panels) and --hand2 (buttons): each corner's horizontal and vertical
// radii, top left, top right, bottom right, bottom left)
const HAND: [[f32; 2]; 4] = [[255., 14.], [14., 225.], [225., 14.], [14., 255.]];
const HAND2: [[f32; 2]; 4] = [[14., 255.], [225., 14.], [14., 225.], [255., 14.]];
// (its play button: 52% 48% 55% 45% / 47% 55% 45% 53%, shares of its box)
const BLOB: [[f32; 2]; 4] = [[0.52, 0.47], [0.48, 0.55], [0.55, 0.45], [0.45, 0.53]];
// (Spider's play button, a burst: its clip-path's points, shares of its box)
const BURST: [(f32, f32); 16] = [(0.5, 0.), (0.61, 0.26), (0.9, 0.12), (0.77, 0.4), (1., 0.52), (0.74, 0.62), (0.86, 0.92), (0.58, 0.76), (0.46, 1.), (0.39, 0.74), (0.1, 0.88), (0.25, 0.6), (0., 0.46), (0.25, 0.36), (0.13, 0.08), (0.41, 0.24)];

/// CSS's border-radius on `r`: each corner's horizontal and vertical radii (top left, top right, bottom right, bottom
/// left), all made smaller alike where two along a side are more than it (CSS's own rule). Its outline, clockwise,
/// `inset` in from the edge (a border's middle).
pub fn radii(r: Rect, c: [[f32; 2]; 4], inset: f32) -> Vec<Pos2> {
    let (w, h) = (r.width(), r.height());
    let f = [w / (c[0][0] + c[1][0]), h / (c[1][1] + c[2][1]), w / (c[2][0] + c[3][0]), h / (c[3][1] + c[0][1])].into_iter().filter(|f| f.is_finite()).fold(1f32, f32::min);
    let r = r.shrink(inset);
    let c = c.map(|[x, y]| [(x * f - inset).max(0.), (y * f - inset).max(0.)]);
    let mid = [pos2(r.left() + c[0][0], r.top() + c[0][1]), pos2(r.right() - c[1][0], r.top() + c[1][1]), pos2(r.right() - c[2][0], r.bottom() - c[2][1]), pos2(r.left() + c[3][0], r.bottom() - c[3][1])];
    let mut out: Vec<Pos2> = Vec::new();
    for k in 0..4 {
        let n = (c[k][0].max(c[k][1]).sqrt() * 3.).ceil().clamp(1., 24.) as usize;
        for i in 0..=n {
            let a = PI * (1. + 0.5 * k as f32) + 0.5 * PI * i as f32 / n as f32;
            let q = mid[k] + vec2(c[k][0] * a.cos(), c[k][1] * a.sin());
            if out.last().is_none_or(|l| l.distance(q) > 0.05) {
                out.push(q);
            }
        }
    }
    // (its last point back on its first: a line of no length there, which egui's stroke turns into a spike as long as
    // the screen — Stickman's black lines down Settings)
    if out.len() > 2 && out[0].distance(*out.last().unwrap()) <= 0.05 {
        out.pop();
    }
    out
}

fn round(r: Rect, k: f32) -> Vec<Pos2> {
    radii(r, [[k, k]; 4], 0.)
}

fn corners(r: Rect) -> Vec<Pos2> {
    vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// Tactical's cut (the page's --cut): the top right and bottom left corners cut, `k` px.
pub fn cut(r: Rect, k: f32) -> Vec<Pos2> {
    vec![r.left_top(), pos2(r.right() - k, r.top()), pos2(r.right(), r.top() + k), r.right_bottom(), pos2(r.left() + k, r.bottom()), pos2(r.left(), r.bottom() - k)]
}

/// Redline's slant (the page's --slant): leaning right, `k` px.
pub fn slant(r: Rect, k: f32) -> Vec<Pos2> {
    vec![pos2(r.left() + k, r.top()), r.right_top(), pos2(r.right() - k, r.bottom()), r.left_bottom()]
}

fn circle(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..64).map(|i| c + Rot2::from_angle(i as f32 / 64. * TAU) * vec2(r, 0.)).collect()
}

fn turned(pts: Vec<Pos2>, c: Pos2, a: f32) -> Vec<Pos2> {
    pts.into_iter().map(|q| c + Rot2::from_angle(a) * (q - c)).collect()
}

fn fill(p: &Painter, pts: Vec<Pos2>, col: Color32) {
    p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
}

/// A convex outline `pts` filled from `top` at `r`'s top to `bot` at its bottom (Tactical's and Ops' lit metal and glass).
pub(super) fn vfill(p: &Painter, pts: &[Pos2], r: Rect, top: Color32, bot: Color32) {
    let mut m = Mesh::default();
    for q in pts {
        m.colored_vertex(*q, mix(top, bot, ((q.y - r.top()) / r.height().max(1.)).clamp(0., 1.)));
    }
    for i in 1..pts.len().saturating_sub(1) as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(Shape::mesh(m));
}

// (a HUD's corner bracket at `c`, its two arms `len` long towards `d` (±1, ±1))
fn bracket(p: &Painter, c: Pos2, d: Vec2, len: f32, st: Stroke) {
    p.line_segment([c, c + vec2(d.x * len, 0.)], st);
    p.line_segment([c, c + vec2(0., d.y * len)], st);
}

// (how far from c along d to the outline pts (a closed shape about c): its nearest crossing)
fn hit(c: Pos2, d: Vec2, pts: &[Pos2]) -> f32 {
    let mut best = f32::INFINITY;
    for i in 0..pts.len() {
        let (a, e) = (pts[i], pts[(i + 1) % pts.len()] - pts[i]);
        let den = d.x * e.y - d.y * e.x;
        if den.abs() < 1e-9 {
            continue;
        }
        let w = a - c;
        let (t, u) = ((w.x * e.y - w.y * e.x) / den, (w.x * d.y - w.y * d.x) / den);
        if t > 0. && (0. ..=1.).contains(&u) {
            best = best.min(t);
        }
    }
    best
}

// (what's seen of a round layer inside the play button: out from `c` along each angle to where `edge` or `own` ends,
// whichever is nearer — rings (radius, colour) from the middle, over the cover (its texture, its square's uv, turned, its
// half size) if there's one; its edge fading over a pixel)
fn seen(p: &Painter, c: Pos2, edge: &[Pos2], own: &[Pos2], rings: &[(f32, Color32)], art: Option<(TextureId, Rect, f32, f32)>) {
    const N: u32 = 160;
    let mut m = art.map_or_else(Mesh::default, |a| Mesh::with_texture(crate::screen::level(p, a.0, a.1, 2. * a.3))); // (the cover's copy nearest its size)
    let uv = |q: Pos2| {
        art.map_or(WHITE_UV, |(_, r, turn, half)| {
            let v = Rot2::from_angle(-turn) * (q - c) / (2. * half);
            pos2(r.min.x + (v.x + 0.5) * r.width(), r.min.y + (v.y + 0.5) * r.height())
        })
    };
    let px = 1. / p.ctx().pixels_per_point();
    let n = rings.len() as u32 + 1;
    for i in 0..N {
        let a = i as f32 / N as f32 * TAU;
        let d = vec2(a.cos(), a.sin());
        let lim = hit(c, d, edge).min(hit(c, d, own));
        for &(r, col) in rings {
            let q = c + d * r.min(lim);
            m.vertices.push(Vertex { pos: q, uv: uv(q), color: col });
        }
        let q = c + d * (rings.last().map_or(0., |x| x.0).min(lim) + px);
        m.vertices.push(Vertex { pos: q, uv: uv(q), color: Color32::TRANSPARENT });
    }
    for i in 0..N {
        let j = (i + 1) % N;
        for b in 0..n - 1 {
            let (o, q) = (i * n + b, j * n + b);
            m.add_triangle(o, o + 1, q + 1);
            m.add_triangle(o, q + 1, q);
        }
    }
    p.add(Shape::mesh(m));
}

// ---------- the textures ----------

// (a tile `size` px of the page a side, at the screen's pixels: each pixel the premultiplied colour `f` gives at its
// place, 16 looks a pixel)
fn tile(size: f32, ppp: f32, f: impl Fn(f32, f32) -> [f32; 4]) -> egui::ColorImage {
    let n = (size * ppp).round().max(1.) as usize;
    let k = size / n as f32;
    let px = (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f32, (i / n) as f32);
            let mut acc = [0f32; 4];
            for j in 0..16 {
                let c = f((x + (j % 4) as f32 * 0.25 + 0.125) * k, (y + (j / 4) as f32 * 0.25 + 0.125) * k);
                for q in 0..4 {
                    acc[q] += c[q] / 16.;
                }
            }
            let b = |v: f32| (v * 255.).round().clamp(0., 255.) as u8;
            Color32::from_rgba_premultiplied(b(acc[0]), b(acc[1]), b(acc[2]), b(acc[3]))
        })
        .collect();
    egui::ColorImage::new([n, n], px)
}

/// (`tex`'s, made once; let go with the graphics card they were made for: State::gone)
pub(super) static TILES: Mutex<Option<(f32, Vec<TextureHandle>)>> = Mutex::new(None);

// (the themes' textures, each a tile repeated — Blocks' stone (the page's pixTex: 16 × 16 squares from its seed, a tile
// 48 px), Spider's halftone (a dot in each 7 px square: rgba(255,45,85,.12) to 25 %, gone at 27 %), Redline's carbon (on
// #101114, stripes at -45° in black at 35 % and at 45° in white at 3.5 %, 2 px and 2 px) — made for the screen's pixels,
// again if they change)
fn tex(ctx: &egui::Context, k: usize) -> TextureId {
    let ppp = ctx.pixels_per_point();
    let mut t = TILES.lock().unwrap_or_else(|e| e.into_inner());
    if t.as_ref().is_none_or(|t| t.0 != ppp) {
        let mut s = 11u64;
        let greys = [0x7b7b7b, 0x6f6f6f, 0x868686, 0x747474, 0x6a6a6a, 0x818181, 0x5f5f5f];
        let stone = egui::ColorImage::new([16, 16], (0..256).map(|_| {
            s = s * 16807 % 2147483647;
            rgb(greys[(s % 7) as usize])
        }).collect());
        let dots = tile(7., ppp, |x, y| {
            let a = 0.12 * ((1.336 - ((x - 3.5).powi(2) + (y - 3.5).powi(2)).sqrt()) / 0.099).clamp(0., 1.);
            [a, a * 45. / 255., a * 85. / 255., a]
        });
        let carbon = tile(4. * SQRT_2, ppp, |x, y| {
            let mut c = [16. / 255., 17. / 255., 20. / 255.];
            if ((-x - y) / SQRT_2).rem_euclid(4.) < 2. {
                c = c.map(|v| v * 0.65);
            }
            if ((x - y) / SQRT_2).rem_euclid(4.) < 2. {
                c = c.map(|v| v * 0.965 + 0.035);
            }
            [c[0], c[1], c[2], 1.]
        });
        let (near, lin) = (egui::TextureOptions::NEAREST_REPEAT, egui::TextureOptions::LINEAR_REPEAT);
        *t = Some((ppp, vec![ctx.load_texture("theme-stone", stone, near), ctx.load_texture("theme-dots", dots, lin), ctx.load_texture("theme-carbon", carbon, lin)]));
    }
    t.as_ref().map_or(TextureId::default(), |t| t.1[k].id())
}

// (a texture's tile repeated over the outline `pts` (convex), from `at`, `size` px a tile, tinted: multiplied by it)
fn tiled(p: &Painter, pts: &[Pos2], at: Pos2, size: f32, k: usize, tint: Color32) {
    let mut m = Mesh::with_texture(tex(p.ctx(), k));
    for q in pts {
        m.vertices.push(Vertex { pos: *q, uv: ((*q - at) / size).to_pos2(), color: tint });
    }
    for i in 1..pts.len().saturating_sub(1) as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(Shape::mesh(m));
}

// (CSS's inset box-shadows of a bevel inside `r`: the light one along its top and left (`l`: px across, px down), the
// dark one along its right and bottom (`d`), the light over the dark where they meet, each drawn once)
fn bevel(p: &Painter, r: Rect, l: [f32; 2], light: Color32, d: [f32; 2], dark: Color32) {
    p.rect_filled(Rect::from_min_max(pos2(r.right() - d[0], r.top()), r.max), 0., dark);
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - d[1]), pos2(r.right() - d[0], r.bottom())), 0., dark);
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.right(), r.top() + l[1])), 0., light);
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.top() + l[1]), pos2(r.left() + l[0], r.bottom())), 0., light);
}

// ---------- the panels ----------

// (the panels drawn in this pass of the screen: Blocks' words have no shadow in them — themes.rs)
static PANELS: Mutex<(u64, Vec<Rect>)> = Mutex::new((0, Vec::new()));

/// Whether `at` is in a theme's panel drawn so far in this pass.
pub fn in_panel(p: &Painter, at: Pos2) -> bool {
    let k = PANELS.lock().unwrap();
    k.0 == p.ctx().cumulative_pass_nr() && k.1.iter().any(|r| r.contains(at))
}

/// The words' colour in a theme's light panel; None where a panel's words are the theme's own ink (every theme's now:
/// Blocks' panel went dark slate).
pub fn panel_ink() -> Option<Color32> {
    None
}

/// Settings › Frosted panels, as this frame has it: on, and the graphics card drawing (set by screen.rs's draw).
pub static FROST: AtomicBool = AtomicBool::new(false);

/// The frosted background's look (the panel behind the controls and the icons: screen.rs plate) — the backdrop and what's
/// over it blurred under the page's colour `bg`, deep at the top and clearer towards the foot, a hairline lit from above,
/// a light shadow — at `rect` (physical pixels), its corners `rad` px, `kind` a pane's (2 whole … 2.4 gone); a sheet of
/// glass in Glass (glass.wgsl).
pub fn frost_pane(rect: [f32; 4], rad: f32, kind: f32, bg: [f32; 4]) -> crate::gfx::Pane {
    let (what, shade, a) = if glass() { (of(3.), 0., 1.) } else { (2., 0.6, 0.55) };
    crate::gfx::Pane { rect, prm: [rad, what, shade, kind], tint: [bg[0], bg[1], bg[2], a], ..Default::default() }
}

/// The mood menu's Glass, as this frame has it (screen.rs's draw): 0 Frost, 1 Clear, 2 Smoke.
pub static KIND: AtomicU8 = AtomicU8::new(0);

// (a pane's `what`, which glass it is in its fraction: glass.wgsl)
fn of(what: f32) -> f32 {
    what + 0.25 * KIND.load(Relaxed) as f32
}

/// The Glass theme on, where a graphics card draws (themes.rs, screen.rs's draw): every panel, menu and button of glass,
/// everything else NetherFlow's own — the background, the mood, the words' faces, the timeline.
pub fn glass() -> bool {
    crate::gfx::LENS.load(Relaxed)
}
/// Hide controls, how far, and how far down what it fades has moved, while that's drawn (screen.rs; hide_now ends it): a pane
/// can be neither faded nor moved afterwards.
static HIDE: [std::sync::atomic::AtomicU32; 2] = [const { std::sync::atomic::AtomicU32::new(0) }; 2];
pub fn hiding(k: f32, dy: f32) {
    HIDE[0].store(k.to_bits(), Relaxed);
    HIDE[1].store((k * dy).to_bits(), Relaxed);
}

/// Where a pane at `r` is on the screen: a pane is drawn at a place of its own, the whole window its rect — so what moves the
/// shapes round it later leaves it where it was. In a part a layout has moved (place.rs), and with the controls as they hide.
pub fn there(r: Rect) -> Rect {
    crate::place::to(r).translate(vec2(0., f32::from_bits(HIDE[1].load(Relaxed))))
}

// (a pane of glass at `r`, its corners `rad`: `what` it is (3 a panel, 4 a button, 5 the light on a dome of it over what's
// drawn there: glass.wgsl), `on` how much the pointer is on it, `k` of it come in, `tint` a panel's page colour, a button's
// light in it)
fn glass_at(p: &Painter, r: Rect, rad: f32, what: f32, on: f32, k: f32, tint: Color32) {
    let (s, t, k) = (p.ctx().pixels_per_point(), egui::Rgba::from(tint).to_srgba_unmultiplied(), k * p.opacity() * (1. - 2. * f32::from_bits(HIDE[0].load(Relaxed))).max(0.));
    if k <= 0. || !p.clip_rect().intersects(r.expand(110.)) {
        return; // (its shadow's reach and all, out of sight)
    }
    let (r, rad) = (there(r), rad * crate::place::scale());
    let pane = crate::gfx::Pane { rect: [r.min.x * s, r.min.y * s, r.width() * s, r.height() * s], prm: [rad * s, of(what), on, 2. + 0.4 * (1. - k)], tint: t.map(|v| v as f32 / 255.), ..Default::default() };
    p.add(crate::gfx::Layer::new(None, vec![pane]).callback(p.ctx().viewport_rect()));
}

/// Settings › Button shape: the capsule, or a box with its corners rounded.
pub const SHAPE: &str = "Button shape";
pub const SHAPES: &[&str] = &["Capsule", "Box"];
/// … as this frame has it (screen.rs's draw).
pub static BOX: AtomicBool = AtomicBool::new(false);

/// The corners of a button at `r`: its ends round, or a box's.
pub fn ends(r: Rect) -> f32 {
    if BOX.load(Relaxed) { (0.3 * r.height()).clamp(6., 14.) } else { 999. }
}

/// A round button's disc about `c`, or a box as wide.
pub fn disc(p: &Painter, c: Pos2, r: f32, fill: Color32, line: Stroke) {
    let at = Rect::from_center_size(c, Vec2::splat(2. * r));
    if BOX.load(Relaxed) { p.rect(at, ends(at), fill, line, StrokeKind::Middle) } else { p.circle(c, r, fill, line) };
}

// (a button of glass — button's, with Glass on: its own shape and size kept; picked, or the page's .pill, lit in the mood's
// colour)
fn glass_button(p: &Painter, th: &Th, r: Rect, kind: B, sel: bool, over: f32, live: bool) -> Look {
    let k = if live { 1. } else { 0.4 };
    let lit = kind == B::Pill || sel && kind == B::Seg;
    glass_at(p, r, ends(r), 4., if live { over } else { 0. }, k, fade(th.a, if lit { 1. } else { 0. }));
    let ink = if lit { th.bg } else if matches!(kind, B::Step | B::Nudge) { mix(th.ink, th.a, over) } else { th.ink };
    Look { ink: fade(ink, k), at: Vec2::ZERO, shadow: None }
}

/// Glass: a button the app draws its own box of, at `r`, as a bead of it — `sel`: lit in the mood's colour —, and the
/// colour its words take. None with Glass off: its owner draws its own.
pub fn bead(p: &Painter, th: &Th, r: Rect, sel: bool, over: f32, live: bool) -> Option<Color32> {
    glass().then(|| glass_button(p, th, r, if sel { B::Pill } else { B::Seg }, sel, over, live).ink)
}

/// The app's own .pill at `r`, full of the mood's colour (a bead of glass lit in it, with Glass); its words' colour.
pub fn pill(p: &Painter, th: &Th, r: Rect) -> Color32 {
    bead(p, th, r, true, 0., true).unwrap_or_else(|| {
        p.rect_filled(r, ends(r), th.a);
        th.bg
    })
}

/// … its .pill.ghost, a ring of that colour (a clear bead).
pub fn ghost(p: &Painter, th: &Th, r: Rect) -> Color32 {
    bead(p, th, r, false, 0., true).unwrap_or_else(|| {
        p.rect_stroke(r, ends(r), Stroke::new(1., th.a), StrokeKind::Inside);
        th.a
    })
}

/// What's under the pointer, a menu's row or a card (`k` of it come in), its corners `rad`: a band, the ink at 14 %; a
/// strip of glass with Glass.
pub fn band(p: &Painter, th: &Th, r: Rect, rad: f32, k: f32) {
    if glass() {
        glass_at(p, r, rad, 4., 1., k, Color32::TRANSPARENT);
    } else {
        p.rect_filled(r, rad, fade(th.hair(), k));
    }
}

/// Glass: a card, a box or a switch at `r`, `k` of it come in, as a piece of it with `lit` in it (its alpha: how much).
/// False with Glass off: its owner draws its own.
pub fn piece(p: &Painter, r: Rect, rad: f32, lit: Color32, over: f32, k: f32) -> bool {
    if glass() {
        glass_at(p, r, rad, 4., over, k, lit);
    }
    glass()
}

/// … a panel of it, for what has no Cx at hand.
pub fn slab(p: &Painter, th: &Th, r: Rect, rad: f32, k: f32) -> bool {
    if glass() {
        glass_at(p, r, rad, 3., 0., k, th.bg);
    }
    glass()
}

/// Glass: the panel at `r` once more, over what has been drawn on it since — a list's find row (pages.rs), which its songs
/// go on under —: the very picture it is there, cut to where it's put. None with Glass off.
pub fn again(c: &Cx, r: Rect, rad: f32) -> Option<egui::Shape> {
    let (s, bg) = (c.ppp, egui::Rgba::from(c.th.bg).to_srgba_unmultiplied());
    let pane = crate::gfx::Pane { rect: [r.min.x * s, r.min.y * s, r.width() * s, r.height() * s], prm: [rad * s, of(6.), 0., 2.], tint: bg.map(|v| v as f32 / 255.), ..Default::default() };
    glass().then(|| egui::Shape::Callback(crate::gfx::Layer::new(None, vec![pane]).callback(c.s)))
}

/// A piece of glass whatever theme is on: the theme's own card (cards.rs, the mood page's).
pub fn sample(p: &Painter, r: Rect, rad: f32, over: f32) {
    glass_at(p, r, rad, 4., over, 1., Color32::TRANSPARENT);
}

/// Glass: a disc about `c`, `r` its radius, under a dome of it — the play button (over the cover turning in it), a slider's
/// knob; `rad` its corners (999: round).
pub fn dome(p: &Painter, c: Pos2, r: f32, rad: f32) {
    if glass() {
        glass_at(p, Rect::from_center_size(c, Vec2::splat(2. * r)), rad, 5., 0., 1., Color32::TRANSPARENT);
    }
}

/// With Settings › Frosted panels on, a panel or a menu the app draws its own of at `r` (corners `rad`, `k` of it come in)
/// in that same look, so they and the frosted background are one family — Settings, the mood menu, Sound, Listen
/// together, Play on, Sync, the queue, the boxes, the menus, the lists' grounds, Search (the user's word, 22 Dec). True
/// when drawn; false (off, or software graphics): its owner draws its own, as before.
pub fn frost(c: &Cx, p: &Painter, r: Rect, rad: f32, k: f32) -> bool {
    if !FROST.load(Relaxed) && !glass() {
        return false;
    }
    let (s, bg) = (c.ppp, c.th.bg);
    let tint = [bg.r() as f32 / 255., bg.g() as f32 / 255., bg.b() as f32 / 255., 1.];
    p.add(crate::gfx::Layer::new(None, vec![frost_pane([r.min.x * s, r.min.y * s, r.width() * s, r.height() * s], rad * s, 2. + 0.4 * (1. - k), tint)]).callback(c.s));
    true
}

/// A theme's own panel at `r` (the page's .moods, .smenu, .eq, .consent under it), drawn in place of the app's frosted
/// one — a box inside it the tests' layout sweep reads as solid — and the colours its contents take back: Blocks'
/// panel is light, its words dark. None: no theme on, the app's own panel. (`still`: software graphics,
/// Ops' frost a plain tint.)
pub fn panel(c: &Cx, p: &Painter, r: Rect, still: bool) -> Option<Th> {
    let s = on()?;
    let th = c.th;
    let mut k = PANELS.lock().unwrap();
    let n = c.ctx.cumulative_pass_nr();
    if k.0 != n {
        *k = (n, Vec::new());
    }
    k.1.push(r);
    drop(k);
    match s.name {
        // (a sheet of notebook paper: a soft shadow and a hard one under it, faint blue rules across it, a strip of tape
        // holding its top, its ink line gone over twice by hand)
        "Stickman" => {
            let pts = radii(r, HAND, 0.);
            crate::pages::shadow(p, r, 18., 10., 30., 0.22);
            fill(p, pts.iter().map(|q| *q + vec2(4., 5.)).collect(), rgba(29, 27, 24, 0.18));
            fill(p, pts, rgb(0xfbf8ef));
            p.rect_filled(r.shrink(16.), 0., rgb(0xfbf8ef));
            let mut y = r.top() + 40.;
            while y < r.bottom() - 14. {
                p.hline(r.left() + 12.0..=r.right() - 12., y, Stroke::new(1., rgba(90, 140, 210, 0.13)));
                y += 26.;
            }
            p.add(Shape::closed_line(radii(r, HAND, 1.).iter().map(|q| *q + vec2(1.3, -0.9)).collect(), Stroke::new(1., fade(th.ink, 0.45))));
            p.add(Shape::closed_line(radii(r, HAND, 1.), Stroke::new(2., th.ink)));
            let tape = Rect::from_center_size(pos2(r.center().x + r.width() * 0.18, r.top() + 1.), vec2(76., 20.));
            p.add(RectShape::filled(tape, 1., rgba(236, 222, 168, 0.62)).with_angle(-3f32.to_radians()));
            p.add(RectShape::stroke(tape, 1., Stroke::new(1., rgba(160, 140, 90, 0.25)), StrokeKind::Inside).with_angle(-3f32.to_radians()));
            Some(th)
        }
        // (night glass over the city: frosted deep violet, a cool hairline round it catching the moon, the accent along
        // its top, a deep soft shadow)
        "Spider" => {
            crate::pages::shadow(p, r, 6., 28., 70., 0.65);
            if still {
                p.rect_filled(r, 6., rgba(14, 10, 26, 0.92));
            } else {
                let k = c.ppp;
                p.add(crate::gfx::Layer::new(None, vec![crate::gfx::Pane { rect: [r.min.x * k, r.min.y * k, r.width() * k, r.height() * k], prm: [6. * k, 1., 0., 2.], tint: [14. / 255., 10. / 255., 26. / 255., 0.86], ..Default::default() }]).callback(c.s));
            }
            // (a sheen down its top, comic halftone printed into its far corner, a web caught in its near one)
            let sh = Rect::from_min_max(r.min + vec2(1., 2.), pos2(r.right() - 1., r.top() + (r.height() * 0.35).min(120.)));
            let mut m = Mesh::default();
            for (q, col) in [(sh.left_top(), rgba(200, 190, 255, 0.07)), (sh.right_top(), rgba(200, 190, 255, 0.07)), (sh.right_bottom(), Color32::TRANSPARENT), (sh.left_bottom(), Color32::TRANSPARENT)] {
                m.colored_vertex(q, col);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(m);
            let d = (r.width().min(r.height()) * 0.45).min(150.);
            tiled(p, &[r.right_top() + vec2(-1., 2.), r.right_top() + vec2(-1., d), r.right_top() + vec2(-d, 2.)], r.min, 7., 1, Color32::WHITE);
            let o = r.min + vec2(2., 3.);
            let web = rgba(200, 210, 255, 0.11);
            let rays: Vec<Vec2> = (0..5).map(|k| Vec2::angled(k as f32 * PI / 8.)).collect();
            for v in &rays {
                p.line_segment([o, o + *v * d * 0.62], Stroke::new(1., web));
            }
            for ring in [0.22, 0.38, 0.55] {
                let pts: Vec<Pos2> = rays.windows(2).flat_map(|w| [o + w[0] * d * ring, o + (w[0] + w[1]) * 0.5 * d * ring * 0.9, o + w[1] * d * ring]).collect();
                p.add(Shape::line(pts, Stroke::new(1., web)));
            }
            p.rect_stroke(r, 6., Stroke::new(1., rgba(190, 205, 255, 0.16)), StrokeKind::Inside);
            if !crate::smooth::software() {
                p.add(RectShape::filled(Rect::from_min_max(r.min + vec2(20., 0.), pos2(r.right() - 20., r.top() + 3.)), 2., fade(th.a, 0.55)).with_blur_width(14.));
            }
            p.rect_filled(Rect::from_min_max(r.min + vec2(1., 1.), pos2(r.right() - 1., r.top() + 2.)), CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, th.a);
            Some(th)
        }
        // (a slab of dark slate at dusk: a deep shadow and a hard block one under it, a near-black rim, stone grain in
        // its face, the sky's gold catching its top edge and fading down it, its foot in shade, iron studs in its corners)
        "Blocks" => {
            crate::pages::shadow(p, r, 0., 16., 50., 0.6);
            p.rect_filled(r.translate(vec2(0., 6.)), 0., rgba(0, 0, 0, 0.5));
            p.rect_filled(r, 0., rgb(0x0e0b09));
            let face = r.shrink(2.);
            tiled(p, &corners(face), r.min, 48., 0, rgb(0x55483d));
            down(p, face, &[(0., fade(th.b, 0.16)), (0.25, rgba(0, 0, 0, 0.)), (1., rgba(0, 0, 0, 0.3))]);
            bevel(p, face, [2., 3.], fade(th.b, 0.75), [2., 3.], rgba(0, 0, 0, 0.55));
            p.rect_filled(Rect::from_min_max(face.min + vec2(2., 3.), pos2(face.right() - 2., face.top() + 4.)), 0., rgba(255, 255, 255, 0.12));
            for q in [r.left_top() + vec2(8., 9.), r.right_top() + vec2(-14., 9.), r.left_bottom() + vec2(8., -14.), r.right_bottom() + vec2(-14., -14.)] {
                p.rect_filled(Rect::from_min_size(q, vec2(6., 6.)), 0., rgb(0x0e0b09));
                p.rect_filled(Rect::from_min_size(q, vec2(4., 4.)), 0., rgb(0x6e5f4f));
                p.rect_filled(Rect::from_min_size(q, vec2(2., 2.)), 0., rgb(0xc9b28a));
            }
            Some(th)
        }
        // (a game's menu slab: deep navy lit from above, its corners cut, a deep shadow under it, a hairline round it,
        // the accent along its top with a glow under it, a cool sheen inside its top, white brackets at two corners and
        // a strip of ticks down its left)
        "Tactical" => {
            crate::pages::shadow(p, r, 0., 26., 64., 0.62);
            let bg = mix(th.a, Color32::from_rgb(15, 25, 35), 0.96);
            let pts = cut(r, 12.);
            p.rect_filled(r.shrink(12.), 0., bg);
            vfill(p, &pts, r, mix(bg, rgb(0x2a3a4c), 0.55), mix(bg, Color32::BLACK, 0.35));
            vfill(p, &[pos2(r.left(), r.top() + 3.), pos2(r.right() - 9., r.top() + 3.), pos2(r.right() - 9., r.top() + 30.), pos2(r.left(), r.top() + 30.)], Rect::from_min_max(pos2(r.left(), r.top() + 3.), pos2(r.right(), r.top() + 30.)), fade(th.a, 0.16), Color32::TRANSPARENT);
            fill(p, vec![r.left_top(), pos2(r.right() - 12., r.top()), pos2(r.right() - 9., r.top() + 3.), pos2(r.left(), r.top() + 3.)], th.a);
            p.hline(r.left() + 1.0..=r.right() - 10., r.top() + 3.5, Stroke::new(1., rgba(255, 255, 255, 0.10)));
            let hl = Stroke::new(1., rgba(236, 232, 225, 0.16));
            let (l, t, rr, b) = (r.left() + 0.5, r.top() + 0.5, r.right() - 0.5, r.bottom() - 0.5);
            for seg in [[pos2(r.left(), t), pos2(r.right() - 12.5, t)], [pos2(rr, r.top() + 12.5), pos2(rr, r.bottom())], [pos2(r.left() + 12.5, b), pos2(r.right(), b)], [pos2(l, r.top()), pos2(l, r.bottom() - 12.5)]] {
                p.line_segment(seg, hl);
            }
            let br = Stroke::new(2., rgba(236, 232, 225, 0.55));
            bracket(p, pos2(r.right() - 4., r.bottom() - 4.), vec2(-1., -1.), 14., br);
            bracket(p, pos2(r.left() + 4., r.top() + 8.), vec2(1., 1.), 10., Stroke::new(1., rgba(236, 232, 225, 0.35)));
            let mut y = r.top() + 28.;
            while y < r.bottom() - 24. {
                p.hline(r.left() + 2.0..=r.left() + 5., y, Stroke::new(1., rgba(236, 232, 225, 0.14)));
                y += 8.;
            }
            Some(th)
        }
        // (dark glass with an amber line along its top, a faint edge, a deep soft shadow)
        "Ops" => {
            crate::pages::shadow(p, r, 4., 24., 60., 0.6);
            if still {
                p.rect_filled(r, 4., rgba(13, 17, 21, 0.9));
            } else {
                let k = c.ppp;
                p.add(crate::gfx::Layer::new(None, vec![crate::gfx::Pane { rect: [r.min.x * k, r.min.y * k, r.width() * k, r.height() * k], prm: [4. * k, 1., 0., 2.], tint: [13. / 255., 17. / 255., 21. / 255., 0.9], ..Default::default() }]).callback(c.s));
            }
            // (lit from above like brushed gunmetal, a bright lip under the amber, a dark foot, a screw in each corner)
            let top = Rect::from_min_max(r.min + vec2(1., 3.), pos2(r.right() - 1., r.top() + 64.));
            vfill(p, &corners(top), top, Color32::from_white_alpha(14), Color32::TRANSPARENT);
            p.rect_stroke(r, 4., Stroke::new(1., Color32::from_white_alpha(23)), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_max(r.min + vec2(1., 1.), pos2(r.right() - 1., r.top() + 3.)), CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, th.a);
            p.hline(r.left() + 1.0..=r.right() - 1., r.top() + 3.5, Stroke::new(1., Color32::from_white_alpha(30)));
            p.hline(r.left() + 4.0..=r.right() - 4., r.bottom() - 1.5, Stroke::new(1., Color32::from_black_alpha(140)));
            for q in [pos2(r.left() + 8., r.top() + 11.), pos2(r.right() - 8., r.top() + 11.), pos2(r.left() + 8., r.bottom() - 8.), pos2(r.right() - 8., r.bottom() - 8.)] {
                p.circle_filled(q, 2.6, Color32::from_black_alpha(150));
                p.circle_filled(q - vec2(0., 0.4), 1.8, rgb(0x5a6068));
                p.line_segment([q - vec2(1.2, 1.2), q + vec2(1.2, 1.2)], Stroke::new(0.8, Color32::from_black_alpha(170)));
            }
            Some(th)
        }
        // (carbon fibre, the accent along its top, a faint ring and a deep soft shadow)
        // (a race dash's carbon: a lacquer sheen down from the top, a red livery stripe leaning across its top right
        // corner, a bright edge catching the light over a dark rim, the accent along its top with its glow)
        "Redline" => {
            crate::pages::shadow(p, r, 4., 30., 80., 0.7);
            p.rect_filled(r.expand(1.), 5., Color32::from_white_alpha(20));
            p.rect_filled(r, 4., rgb(0x101114));
            tiled(p, &round(r, 4.), r.min, 4. * SQRT_2, 2, Color32::WHITE);
            down(p, r.shrink(1.), &[(0., Color32::from_white_alpha(16)), (0.35, Color32::from_white_alpha(3)), (1., rgba(0, 0, 0, 0.25))]);
            let (x, y) = (r.right() - 4., r.top() + 3.);
            fill(p, vec![pos2(x - 64., y), pos2(x - 44., y), pos2(x - 60., y + 8.), pos2(x - 80., y + 8.)], fade(th.a, 0.6));
            fill(p, vec![pos2(x - 38., y), pos2(x - 30., y), pos2(x - 46., y + 8.), pos2(x - 54., y + 8.)], fade(th.a, 0.35));
            p.rect_stroke(r, 4., Stroke::new(1., Color32::from_white_alpha(14)), StrokeKind::Inside);
            p.hline(r.left() + 6.0..=r.right() - 6., r.bottom() - 1.5, Stroke::new(1., Color32::from_white_alpha(10)));
            p.add(RectShape::filled(Rect::from_min_max(r.min, pos2(r.right(), r.top() + 3.)), 2., fade(th.a, 0.6)).with_blur_width(10.));
            p.rect_filled(Rect::from_min_max(r.min, pos2(r.right(), r.top() + 3.)), CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, th.a);
            p.hline(r.left() + 4.0..=r.right() - 4., r.top() + 3.5, Stroke::new(1., rgba(255, 255, 255, 0.35)));
            Some(th)
        }
        _ => None,
    }
}

// ---------- the buttons ----------

/// Which of the page's buttons: .seg button (and .presets button, .chip, .mchip), .stepper .step, .pill, .pill.ghost,
/// .nudge button.
#[derive(Clone, Copy, PartialEq)]
pub enum B {
    Seg,
    Step,
    Pill,
    Ghost,
    Nudge,
}

/// How a theme's button came out: the colour of its words, how far they moved with it (Spider's lift under the
/// pointer), and the shadow under them (Blocks': 2 px, #3f3f3f).
pub struct Look {
    pub ink: Color32,
    pub at: Vec2,
    pub shadow: Option<Color32>,
}

impl Look {
    /// Its words drawn on it: `t` (in the colour it came out), at `pos` as `al` has it, the shadow under them.
    pub fn words(&self, p: &Painter, t: Txt, pos: Pos2, al: Align2) -> Rect {
        if let Some(s) = self.shadow {
            Txt { col: s, el: "btn", ..t.clone() }.paint(p, pos + self.at + vec2(2., 2.), al);
        }
        Txt { col: self.ink, el: "btn", ..t }.paint(p, pos + self.at, al)
    }
}

/// How much more room a theme gives a button's words than the app does, on its left and on its right (Redline's slants:
/// 16 px a side for a .seg button and 26 for a .pill, its ghost too — the page's 13, 20, and 14 and 18 otherwise; Stickman's,
/// Spider's and Blocks' borders 2 px).
pub fn wider(kind: B) -> [f32; 2] {
    match (name(), kind) {
        ("Redline", B::Seg) => [3., 3.],
        ("Redline", B::Pill) => [6., 6.],
        ("Redline", B::Ghost) => [12., 8.],
        ("Stickman" | "Spider" | "Blocks", B::Seg) => [1., 1.], // (their 2 px borders, for the app's 1)
        ("Stickman" | "Spider" | "Blocks", B::Pill | B::Ghost) => [2., 2.], // (and for none)
        _ => [0., 0.],
    }
}

/// How much taller than the app's a theme's .seg and .presets buttons are: Stickman's, Spider's and Blocks' 2 px borders
/// for the app's 1, and Blocks' lines 1.25 their size, not 1.6 (.skin-blocks).
pub fn seg_taller() -> f32 {
    let border = if matches!(name(), "Stickman" | "Spider" | "Blocks") { 2. } else { 0. };
    border + 10. * 1.6 * (crate::themes::lh_k() - 1.)
}

/// A theme's button at `r` (the page's .seg button, .stepper .step, .pill, .pill.ghost, .nudge button under it): picked
/// (`sel`), under the pointer (`over`, 0…1), faint where it can't be pressed (`live` false). Its box drawn; back, how its
/// words go on it. None: no theme on, the app's own.
pub fn button(p: &Painter, th: &Th, r: Rect, kind: B, sel: bool, over: f32, live: bool) -> Option<Look> {
    if glass() {
        return Some(glass_button(p, th, r, kind, sel, over, live));
    }
    let s = on()?;
    let (ink, a, white) = (th.ink, th.a, Color32::WHITE);
    // (faint: the page's :disabled — .stepper .step .35, .pill.ghost .5, Settings' .pill .6; .nudge itself at .75)
    let k = match (live, kind) {
        (false, B::Pill) => 0.6,
        (false, B::Ghost) => 0.5,
        (false, _) => 0.35,
        (true, B::Nudge) => 0.75,
        _ => 1.,
    };
    let f = |c: Color32| fade(c, k);
    let over = if live { over } else { 0. };
    let hov = if kind == B::Nudge { 0. } else { over }; // (the themes' own :hover rules leave .nudge out)
    let own = if matches!(kind, B::Step | B::Nudge) { mix(ink, a, over) } else { ink }; // (the page's .step and .nudge :hover: the accent)
    let picked = sel && kind == B::Seg;
    let look = |ink: Color32| Some(Look { ink: f(ink), at: Vec2::ZERO, shadow: None });
    match s.name {
        // (an ink line, drawn by hand; picked, highlighted; the pill the accent)
        "Stickman" => {
            let (back, line, words) = match kind {
                B::Seg => (sel.then_some(rgb(0xfff27a)), ink, ink),
                B::Step => (None, own, own),
                B::Pill => (Some(a), ink, white),
                B::Ghost => (None, a, a),
                B::Nudge => (None, ink, own),
            };
            if kind == B::Pill && live {
                fill(p, radii(r, HAND2, 0.).iter().map(|q| *q + vec2(2., 3.)).collect(), f(ink));
            }
            if let Some(b) = back {
                // (a highlighter's stroke: a little past the line, skewed)
                let shift = if kind == B::Seg { vec2(1.5, 1.) } else { Vec2::ZERO };
                fill(p, radii(r, HAND2, 0.).iter().map(|q| *q + shift).collect(), f(b));
            }
            p.add(Shape::closed_line(radii(r, HAND2, 1.).iter().map(|q| *q + vec2(-1., 0.8)).collect(), Stroke::new(1., f(fade(line, 0.4 + 0.4 * hov)))));
            p.add(Shape::closed_line(radii(r, HAND2, 1.), Stroke::new(2., f(line))));
            look(words)
        }
        // (dark glass with a cool hairline that warms to the accent under the pointer; picked or a pill, the accent glass
        // with white words; a ghost, the line alone)
        "Spider" => {
            let lit = sel && kind == B::Seg || kind == B::Pill;
            let back = if lit { mix(rgba(14, 10, 26, 0.85), a, 0.85) } else if kind == B::Ghost { rgba(0, 0, 0, 0.) } else { mix(rgba(14, 10, 26, 0.7), rgba(40, 30, 70, 0.8), over) };
            let line = mix(rgba(190, 205, 255, 0.22), a, over);
            if (over > 0. || lit) && !crate::smooth::software() {
                crate::ui::whole(p, r, r.expand(8.)).add(RectShape::filled(r, 4., f(fade(a, if lit { 0.35 } else { 0.3 * over }))).with_blur_width(16.)); // (whole at its list's edge)
            }
            p.rect_filled(r, 4., f(back));
            if kind != B::Ghost {
                p.rect_filled(Rect::from_min_max(r.min + vec2(1., 1.), pos2(r.right() - 1., r.center().y)), CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, f(rgba(255, 255, 255, if lit { 0.12 } else { 0.045 })));
            }
            p.rect_stroke(r, 4., Stroke::new(1., f(if lit { mix(a, white, 0.3) } else { line })), StrokeKind::Inside);
            let words = if lit { white } else if kind == B::Step { mix(rgb(0xece6ff), a, over) } else { rgb(0xece6ff) };
            Some(Look { ink: f(words), at: Vec2::ZERO, shadow: None })
        }
        // (a block of the panel's slate, its top lit and its foot in shade, a near-black rim; under the pointer it warms
        // and its rim and words turn gold; picked or the pill, mossy green lit from the top; pressed down a pixel)
        "Blocks" => {
            let green = picked || kind == B::Pill;
            let r = r.translate(vec2(0., if green { 1. } else { 0. }));
            p.rect_filled(r, 0., f(rgb(0x0e0b09)));
            let face = if kind == B::Ghost { None } else { Some(r.shrink(2.)) };
            if let Some(face) = face {
                tiled(p, &corners(face), r.min, 48., 0, f(if green { mix(rgb(0x4a7f1c), rgb(0x5f9a26), hov) } else { mix(rgb(0x6a5a4a), rgb(0x8a7458), hov) }));
                bevel(p, face, [2., 2.], f(rgba(255, 255, 255, if green { 0.32 } else { 0.22 })), [2., 3.], f(rgba(0, 0, 0, 0.45)));
            }
            p.rect_stroke(r, 0., Stroke::new(2., f(mix(rgb(0x0e0b09), th.b, if green { 0. } else { hov }))), StrokeKind::Inside);
            let words = if green { white } else { mix(rgb(0xf2e8d8), th.b, hov) };
            Some(Look { ink: f(words), at: vec2(0., if green { 1. } else { 0. }), shadow: Some(f(rgba(0, 0, 0, 0.55))) })
        }
        // (square, a faint line round it; under the pointer, the accent; picked, filled in the ink. Its pills: the accent,
        // a corner cut)
        "Tactical" => match kind {
            B::Pill => {
                let pts = vec![r.left_top(), r.right_top(), pos2(r.right(), r.bottom() - 8.), pos2(r.right() - 8., r.bottom()), r.left_bottom()];
                if !crate::smooth::software() {
                    p.add(RectShape::filled(r.translate(vec2(0., 4.)), 0., f(fade(a, 0.35 + 0.25 * hov))).with_blur_width(14.));
                }
                vfill(p, &pts, r, f(mix(a, white, 0.16 + 0.12 * hov)), f(mix(a, Color32::BLACK, 0.22)));
                p.hline(r.left() + 1.0..=r.right() - 1., r.top() + 0.5, Stroke::new(1., f(rgba(255, 255, 255, 0.45))));
                look(ink)
            }
            B::Ghost => {
                let st = Stroke::new(1., f(ink));
                let (l, t, rr, b) = (r.left() + 0.5, r.top() + 0.5, r.right() - 0.5, r.bottom() - 0.5);
                for seg in [[pos2(r.left(), t), pos2(r.right(), t)], [pos2(rr, r.top()), pos2(rr, r.bottom() - 8.)], [pos2(r.left(), b), pos2(r.right() - 8., b)], [pos2(l, r.top()), pos2(l, r.bottom())]] {
                    p.line_segment(seg, st);
                }
                look(ink)
            }
            // (a game menu's tab: lit glass, the accent rising into it under the pointer with a bar of it along its
            // foot; picked, the ink lit from above with the accent's bar under it)
            _ => {
                let pts = corners(r);
                if picked {
                    vfill(p, &pts, r, f(ink), f(mix(ink, rgb(0x8f97a0), 0.35)));
                } else {
                    vfill(p, &pts, r, f(mix(rgba(236, 232, 225, 0.07), fade(a, 0.10), hov)), f(mix(rgba(236, 232, 225, 0.015), fade(a, 0.30), hov)));
                    p.hline(r.left() + 1.0..=r.right() - 1., r.top() + 1.5, Stroke::new(1., f(rgba(255, 255, 255, 0.06))));
                }
                let line = if picked { ink } else { mix(rgba(236, 232, 225, 0.28), a, hov) };
                p.rect_stroke(r, 0., Stroke::new(1., f(line)), StrokeKind::Inside);
                let bar = if picked { 1. } else { hov };
                if bar > 0. {
                    let w = r.width() * (0.4 + 0.6 * bar);
                    p.rect_filled(Rect::from_min_max(pos2(r.center().x - w * 0.5, r.bottom() - 2.), pos2(r.center().x + w * 0.5, r.bottom())), 0., f(fade(a, bar)));
                }
                look(if picked { th.bg } else { mix(ink, a, over) })
            }
        },
        // (square-ish, a faint fill and line, brighter under the pointer; picked and the pill, amber with dark words)
        "Ops" => {
            let rad = if kind == B::Nudge { 4. } else { 3. };
            match kind {
                // (amber lit from above, a bright lip along its top and a dark one under it, a warm glow under it)
                B::Pill => {
                    amber(p, r, rad, a, 1., f);
                    Some(Look { ink: f(rgb(0x111111)), at: Vec2::ZERO, shadow: None })
                }
                B::Ghost => {
                    p.rect_stroke(r, rad, Stroke::new(1., f(a)), StrokeKind::Inside);
                    look(a)
                }
                _ if picked => {
                    amber(p, r, rad, a, 0.6, f);
                    look(rgb(0x111111))
                }
                // (a gunmetal key: lighter at its top, a lip of light, brighter under the pointer)
                _ => {
                    p.rect_filled(r, rad, f(Color32::from_white_alpha((12.75 + 12.75 * hov) as u8)));
                    let up = Rect::from_min_max(r.min + vec2(1., 1.), pos2(r.right() - 1., r.center().y));
                    vfill(p, &corners(up), up, f(Color32::from_white_alpha((10. + 12. * hov) as u8)), Color32::TRANSPARENT);
                    p.hline(r.left() + 2.0..=r.right() - 2., r.top() + 1.5, Stroke::new(1., f(Color32::from_white_alpha((22. + 20. * hov) as u8))));
                    p.rect_stroke(r, rad, Stroke::new(1., f(Color32::from_white_alpha((30.6 + 45.9 * hov) as u8))), StrokeKind::Inside);
                    look(own)
                }
            }
        }
        // (slanted, a faint fill, red under the pointer; picked and the pills, the accent with white words)
        "Redline" => {
            let pts = slant(r, 10.);
            let (back, words) = match kind {
                B::Pill => (a, white),
                B::Ghost => (Color32::from_white_alpha(20), white),
                _ if picked => (a, white),
                _ => (mix(Color32::from_white_alpha(18), rgba(255, 30, 45, 0.28), hov), own),
            };
            fill(p, pts, f(back));
            look(words)
        }
        _ => None,
    }
}

// (Ops' amber key at `r`: lit from above, a bright lip along its top, a dark one along its foot, its glow `glow` strong)
fn amber(p: &Painter, r: Rect, rad: f32, a: Color32, glow: f32, f: impl Fn(Color32) -> Color32) {
    if !crate::smooth::software() {
        p.add(RectShape::filled(r.translate(vec2(0., 3.)), rad, f(fade(a, 0.3 * glow))).with_blur_width(12.));
    }
    p.rect_filled(r, rad, f(a));
    vfill(p, &corners(r.shrink2(vec2(1., 1.))), r, f(mix(a, Color32::WHITE, 0.22)), f(mix(a, Color32::BLACK, 0.16)));
    p.hline(r.left() + 2.0..=r.right() - 2., r.top() + 0.5, Stroke::new(1., f(rgba(255, 245, 220, 0.7))));
    p.hline(r.left() + 2.0..=r.right() - 2., r.bottom() - 0.5, Stroke::new(1., f(rgba(60, 30, 0, 0.55))));
}

// ---------- the play button ----------

/// The play button's disc in a theme's shape (the page's .core under it) about `c`, `k` its scale now (the beat, the
/// pointer): its rings and glow, its colour, the song's cover turning in it (`art`: its texture and square, turned by
/// `turn`) and the shade over the cover's middle. False: no theme on, the app's own.
pub fn core(p: &Painter, th: &Th, c: Pos2, k: f32, art: Option<(TextureId, Rect)>, turn: f32) -> bool {
    let Some(s) = on() else { return false };
    let sq = |d: f32| Rect::from_center_size(c, vec2(d, d) * k);
    let blob = |r: Rect| radii(r, BLOB.map(|[x, y]| [x * r.width(), y * r.height()]), 0.);
    // (its outline; the cover's own box (half its size) and its outline, turning with it)
    let (edge, half, own) = match s.name {
        "Stickman" => (blob(sq(54.)), 27. * k, circle(c, 27. * k)),
        "Spider" => {
            let r = sq(70.);
            (BURST.iter().map(|&(x, y)| pos2(r.left() + x * r.width(), r.top() + y * r.height())).collect(), 35. * k, circle(c, 35. * k))
        }
        "Blocks" => (corners(sq(54.)), 27. * k, turned(corners(sq(54.)), c, turn)),
        "Tactical" => (turned(corners(sq(50.)), c, FRAC_PI_4), 35. * k, turned(corners(sq(70.)), c, turn)),
        "Ops" => (round(sq(54.), 8. * k), 27. * k, turned(round(sq(54.), 8. * k), c, turn)),
        _ => (circle(c, 27. * k), 27. * k, circle(c, 27. * k)),
    };
    // its rings and glow, under it (the page's box-shadows, the last one lowest)
    match s.name {
        "Stickman" => {
            fill(p, edge.iter().map(|q| *q + vec2(3., 4.) * k).collect(), rgba(29, 27, 24, 0.25));
            fill(p, blob(sq(54.).expand(2. * k)), th.ink);
        }
        "Blocks" => {
            p.rect_filled(sq(54.).expand(3. * k), 0., Color32::BLACK);
        }
        "Tactical" => {
            for (grow, col, blur) in [(0., rgba(255, 70, 85, 0.5), 24.), (3., th.a, 0.), (1., th.bg, 0.)] {
                p.add(RectShape::filled(sq(50.).expand(grow * k), 0., col).with_angle(FRAC_PI_4).with_blur_width(blur * k));
            }
        }
        "Ops" => {
            p.rect_filled(sq(54.).expand(3. * k), 11. * k, rgba(240, 168, 48, 0.35));
            p.rect_filled(sq(54.).expand(k), 9. * k, rgba(0, 0, 0, 0.5));
        }
        "Redline" => {
            p.add(RectShape::filled(sq(54.), 27. * k, rgba(255, 30, 45, 0.55)).with_blur_width(26. * k));
            p.circle_filled(c, 32. * k, Color32::from_white_alpha(41));
            p.circle_filled(c, 30. * k, rgb(0x0b0c0e));
        }
        _ => {}
    }
    // its colour (Spider's burst isn't convex: from its middle, its edge smoothed by a line of the same colour), and
    // Blocks' bevel in it
    if s.name == "Spider" {
        seen(p, c, &edge, &edge, &[(0., th.a), (99. * k, th.a)], None);
        p.add(Shape::closed_line(edge.clone(), Stroke::new(1., th.a)));
    } else {
        fill(p, edge.clone(), th.a);
    }
    if s.name == "Blocks" {
        bevel(p, sq(54.), [3. * k, 3. * k], rgba(255, 255, 255, 0.4), [3. * k, 4. * k], rgba(0, 0, 0, 0.35));
    }
    // the cover, turning, and the shade over its middle (32 % of the way to its box's corner, then 33 %, gone at 70 %;
    // Tactical's shade 20 % bigger again on each side than its cover)
    if let Some((tex, uv)) = art {
        seen(p, c, &edge, &own, &[(0., Color32::WHITE), (2. * half, Color32::WHITE)], Some((tex, uv, turn, half)));
        let far = if s.name == "Tactical" { 1.4 * half } else { half } * SQRT_2;
        let b = |a: f32| Color32::from_black_alpha((a * 255.) as u8);
        seen(p, c, &edge, &own, &[(0., b(0.6)), (0.32 * far, b(0.6)), (0.33 * far, b(0.12)), (0.7 * far, b(0.))], None);
    }
    true
}

// ---------- a row, the round buttons, the covers ----------

/// A song's row in a theme (the page's .row, .row:hover under it), `on` how strongly the pointer's look is on it (0…1):
/// its back and its line drawn; back, what its words, its number and its ⋯ turn to under the pointer. None: no theme
/// on, the app's own.
pub fn row(p: &Painter, th: &Th, r: Rect, on: f32) -> Option<[Color32; 3]> {
    if glass() {
        p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1., th.hair()));
        glass_at(p, Rect::from_min_max(r.min, r.max - vec2(0., 1.)), 0., 4., 0., on, th.a); // (a bar of glass lit in the mood's colour)
        return Some([th.bg; 3]);
    }
    let s = super::on()?;
    let (ink, a, bg, white) = (th.ink, th.a, th.bg, Color32::WHITE);
    let body = Rect::from_min_max(r.min, r.max - vec2(0., 1.));
    let line = |p: &Painter| p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1., th.hair()));
    Some(match s.name {
        // (highlighted, the ink kept; its line dashed)
        "Stickman" => {
            p.rect_filled(body, 0., fade(rgb(0xfff27a), on));
            p.extend(Shape::dashed_line(&[pos2(r.left(), r.bottom() - 0.5), pos2(r.right(), r.bottom() - 0.5)], Stroke::new(1., th.ink(0.3)), 3., 3.));
            [ink, a, a]
        }
        // (the accent's glass, a bright hairline round it, white words)
        "Spider" => {
            p.rect_filled(body, 0., fade(a, on * 0.85));
            p.rect_stroke(body, 0., Stroke::new(1., fade(rgba(255, 255, 255, 0.35), on)), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(body.min, vec2(3., body.height())), 0., fade(rgb(0xffe14d), on));
            line(p);
            [white, bg, bg]
        }
        // (warm light over it, framed in the sky's gold, a gold block at its left, its number gold)
        "Blocks" => {
            down(p, body, &[(0., fade(fade(th.b, 0.2), on)), (1., fade(fade(th.b, 0.06), on))]);
            p.rect_stroke(body, 0., Stroke::new(2., fade(th.b, on * 0.85)), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(body.min + vec2(2., 2.), vec2(6., body.height() - 4.)), 0., fade(th.b, on));
            line(p);
            [white, th.b, th.b]
        }
        // (the accent fading out to the right from a bar of it at the left)
        "Tactical" => {
            gradient(p, body, 90., &[(0., fade(rgba(255, 70, 85, 0.22), on)), (0.7, Color32::TRANSPARENT)]);
            p.rect_filled(Rect::from_min_size(body.min, vec2(4., body.height())), 0., fade(a, on));
            line(p);
            [ink, a, a]
        }
        // (a faint amber, a bar of it at the left)
        "Ops" => {
            p.rect_filled(body, 0., fade(rgba(240, 168, 48, 0.13), on));
            p.rect_filled(Rect::from_min_size(body.min, vec2(3., body.height())), 0., fade(a, on));
            line(p);
            [ink, a, a]
        }
        // (the accent, leaning, fading out past the middle; white words)
        "Redline" => {
            gradient(p, body, 100., &[(0., fade(a, on)), (0.55, fade(a, on)), (1., Color32::TRANSPARENT)]);
            down(p, body, &[(0., fade(Color32::from_white_alpha(30), on)), (0.5, Color32::TRANSPARENT)]);
            fill(p, slant(Rect::from_min_size(body.min, vec2(10., body.height())), 4.), fade(white, on * 0.9));
            line(p);
            [white, white, white]
        }
        _ => return None,
    })
}

// (CSS's linear-gradient at `deg` over `r`, its stops (where, colour): strips between the lines where the stops fall,
// the colour exact in each)
fn gradient(p: &Painter, r: Rect, deg: f32, stops: &[(f32, Color32)]) {
    let a = deg.to_radians();
    let d = vec2(a.sin(), -a.cos());
    let len = r.width() * a.sin().abs() + r.height() * a.cos().abs();
    let start = r.center() - d * len * 0.5;
    let t = |q: Pos2| (q - start).dot(d) / len;
    let at = |s: f32, y: f32| (start.x + (s * len - (y - start.y) * d.y) / d.x).clamp(r.left(), r.right()); // (where stop s crosses the line y)
    let col = |s: f32| match stops.iter().position(|x| x.0 >= s) {
        None => stops[stops.len() - 1].1,
        Some(0) => stops[0].1,
        Some(i) => mix(stops[i - 1].1, stops[i].1, (s - stops[i - 1].0) / (stops[i].0 - stops[i - 1].0).max(1e-6)),
    };
    let mut xs: Vec<(f32, f32)> = vec![(r.left(), r.left())];
    xs.extend(stops.iter().map(|&(s, _)| (at(s, r.top()), at(s, r.bottom()))));
    xs.push((r.right(), r.right()));
    let mut m = Mesh::default();
    for w in xs.windows(2) {
        let i = m.vertices.len() as u32;
        for v in [pos2(w[0].0, r.top()), pos2(w[1].0, r.top()), pos2(w[1].1, r.bottom()), pos2(w[0].1, r.bottom())] {
            m.colored_vertex(v, col(t(v)));
        }
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    }
    p.add(Shape::mesh(m));
}

// (a gradient straight down `r`, its stops (where, colour): a band between each two)
fn down(p: &Painter, r: Rect, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for (k, &(s, c)) in stops.iter().enumerate() {
        let y = r.top() + s * r.height();
        m.colored_vertex(pos2(r.left(), y), c);
        m.colored_vertex(pos2(r.right(), y), c);
        if k > 0 {
            let i = 2 * k as u32;
            m.add_triangle(i - 2, i - 1, i + 1);
            m.add_triangle(i - 2, i + 1, i);
        }
    }
    p.add(Shape::mesh(m));
}

// ---------- the toast ----------

/// A toast's words in a theme (the page's .toast under it): their size, weight and spacing, the room either side of
/// them in the box, and each line's height (0: the face's own).
pub fn toast_font() -> (f32, f32, f32, f32, f32) {
    match name() {
        "Tactical" => (10.5, 500., 0.14, 18., 14.175),
        "Redline" => (12., 700., 0.14, 29., 0.), // (its font shorthand: the line its face's own)
        _ => (10.5, 500., 0.1, 18., 14.175), // (.toast's 10.5px/1.35)
    }
}

/// A toast in a theme: its box at `r` (the app's own corners: `round`) and its words `g` in it, `pad` in from its left,
/// all `k` faded in. False: no theme on, the app's own.
pub fn toast(p: &Painter, th: &Th, r: Rect, round: f32, g: &std::sync::Arc<egui::Galley>, k: f32, pad: f32) -> bool {
    let f = |c: Color32| fade(c, k);
    let at = r.min + vec2(pad, 11.);
    let words = |col: Color32, at: Pos2, turn: f32| p.add(egui::epaint::TextShape::new(at, g.clone(), col).with_override_text_color(f(col)).with_angle(turn));
    if slab(p, th, r, round, k) {
        words(th.ink, pos2(r.center().x - g.size().x * 0.5, at.y), 0.);
        return true;
    }
    let Some(s) = on() else { return false };
    match s.name {
        // (highlighter yellow, a little askew, a soft shadow)
        "Stickman" => {
            let turn = -1.5f32.to_radians();
            p.add(RectShape::filled(r.translate(vec2(2., 6.)), 2., f(rgba(0, 0, 0, 0.18))).with_blur_width(14.).with_angle(turn));
            p.add(RectShape::filled(r, 2., f(rgb(0xfff27a))).with_angle(turn));
            words(th.ink, r.center() + Rot2::from_angle(turn) * (at - r.center()), turn);
        }
        // (night glass, round, its tail at the bottom left, a cool hairline and a soft shadow)
        "Spider" => {
            let x = r.left() + 33.;
            let tail = vec![pos2(x, r.bottom() - 1.), pos2(x + 18., r.bottom() - 1.), pos2(x + 1.8, r.bottom() + 11.)];
            p.add(RectShape::filled(r.translate(vec2(0., 8.)), 22., f(rgba(0, 0, 0, 0.45))).with_blur_width(22.));
            p.rect_filled(r, 22., f(rgba(18, 12, 32, 0.94)));
            fill(p, tail, f(rgba(18, 12, 32, 0.94)));
            p.rect_stroke(r, 22., Stroke::new(1., f(rgba(190, 205, 255, 0.22))), StrokeKind::Inside);
            words(rgb(0xece6ff), at, 0.);
        }
        // (a slab of the panels' slate: a hard block shadow, its top edge lit gold, a green block down its left, warm
        // white words with a dark shadow)
        "Blocks" => {
            p.rect_filled(r.translate(vec2(0., 6.)), 0., f(rgba(0, 0, 0, 0.5)));
            p.rect_filled(r, 0., f(rgb(0x0e0b09)));
            let face = r.shrink(2.);
            tiled(p, &corners(face), r.min, 48., 0, f(rgb(0x55483d)));
            bevel(p, face, [0., 2.], f(fade(th.b, 0.8)), [0., 2.], f(rgba(0, 0, 0, 0.5)));
            p.rect_filled(Rect::from_min_size(face.min + vec2(0., 2.), vec2(6., face.height() - 4.)), 0., f(th.a));
            words(rgba(0, 0, 0, 0.7), at + vec2(1., 1.), 0.);
            words(rgb(0xf2e8d8), at, 0.);
        }
        // (the page's colour, its corners cut, a hairline round it and the accent down its left)
        "Tactical" => {
            crate::pages::shadow(p, r, 0., 8., 24., 0.5 * k);
            vfill(p, &cut(r, 12.), r, f(mix(th.bg, rgb(0x2a3a4c), 0.5)), f(th.bg));
            fill(p, vec![r.left_top(), pos2(r.left() + 4., r.top()), pos2(r.left() + 4., r.bottom() - 8.), pos2(r.left(), r.bottom() - 12.)], f(th.a));
            let hl = Stroke::new(1., f(rgba(236, 232, 225, 0.2)));
            let (l, t, rr, b) = (r.left() + 0.5, r.top() + 0.5, r.right() - 0.5, r.bottom() - 0.5);
            for seg in [[pos2(r.left(), t), pos2(r.right() - 12.5, t)], [pos2(rr, r.top() + 12.5), pos2(rr, r.bottom())], [pos2(r.left() + 12.5, b), pos2(r.right(), b)], [pos2(l, r.top()), pos2(l, r.bottom() - 12.5)]] {
                p.line_segment(seg, hl);
            }
            words(th.ink, at, 0.);
        }
        // (a dark see-through box, a red edge and a dark ring round it)
        "Ops" => {
            p.rect_stroke(r.expand(1.), 4., Stroke::new(1., f(rgba(0, 0, 0, 0.6))), StrokeKind::Inside);
            p.rect_filled(r, 3., f(rgba(0, 0, 0, 0.62)));
            p.rect_stroke(r, 3., Stroke::new(1., f(rgb(0xd83a3a))), StrokeKind::Inside);
            words(Color32::WHITE, at, 0.);
        }
        // (black, slanted, yellow words)
        "Redline" => {
            p.add(RectShape::filled(r.shrink2(vec2(10., 2.)).translate(vec2(0., 8.)), 4., f(rgba(0, 0, 0, 0.5))).with_blur_width(20.));
            fill(p, slant(r, 10.), f(Color32::BLACK));
            fill(p, slant(Rect::from_min_size(r.min, vec2(16., r.height())), 10.), f(th.a));
            fill(p, vec![r.left_top() + vec2(10., 0.), r.right_top(), pos2(r.right() - 1., r.top() + 1.), pos2(r.left() + 10., r.top() + 1.)], f(Color32::from_white_alpha(40)));
            words(rgb(0xffd400), at, 0.);
        }
        _ => return false,
    }
    true
}

/// The round buttons' disc under the pointer (the page's .skip, .icon-btn), `h` of it come in: a square in Blocks and
/// Tactical, 4 px corners in Ops, a bead of glass in Glass, round otherwise (Settings › Button shape: or a box).
pub fn round_back(p: &Painter, th: &Th, c: Pos2, d: f32, h: f32) {
    let r = Rect::from_center_size(c, vec2(d, d));
    if glass() {
        return glass_at(p, r, ends(r), 4., 1., h, Color32::TRANSPARENT);
    }
    let col = fade(th.hair(), h);
    match name() {
        "Blocks" | "Tactical" => p.rect_filled(r, 0., col),
        "Ops" => p.rect_filled(r, 4., col),
        _ if BOX.load(Relaxed) => p.rect_filled(r, ends(r), col),
        _ => p.circle_filled(c, d * 0.5, col),
    };
}

/// The same made to fit words, as wide as `r` (the header's tools by their names: Settings › Top buttons): a pill — a
/// box in Blocks and Tactical, 4 px corners in Ops; a square `r` round_back's own.
pub fn pill_back(p: &Painter, th: &Th, r: Rect, h: f32) {
    if (r.width() - r.height()).abs() < 0.01 {
        return round_back(p, th, r.center(), r.width(), h);
    }
    if glass() {
        return glass_at(p, r, ends(r), 4., 1., h, Color32::TRANSPARENT);
    }
    let round = match name() {
        "Blocks" | "Tactical" => 0.,
        "Ops" => 4.,
        _ => ends(r).min(r.height() * 0.5),
    };
    p.rect_filled(r, round, fade(th.hair(), h));
}

/// A cover's corners in a theme (`what`: the page's class — row img, now-cover, album img, acard i, ap-art): square in
/// Blocks, and in Tactical but for a list's own picture; the app's own (`own`) otherwise.
pub fn corner(what: &str, own: f32) -> f32 {
    match (name(), what) {
        ("Blocks", _) | ("Tactical", "row img" | "now-cover" | "album img" | "acard i") => 0.,
        _ => own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // CSS's border-radius: radii too big for the box made smaller alike, the outline through each corner's ends; a ray
    // from the middle meets the outline where it should
    #[test]
    fn hand_outline_has_no_line_of_no_length() {
        // (a line of no length in a closed outline is a spike down the screen: Stickman's buttons in Settings)
        for w in [40., 63., 74., 100.] {
            for pts in [radii(Rect::from_min_size(pos2(1506., 300.), vec2(w, 34.)), HAND2, 1.), radii(Rect::from_min_size(pos2(0., 0.), vec2(380., 880.)), HAND, 1.)] {
                assert!((0..pts.len()).all(|i| pts[i].distance(pts[(i + 1) % pts.len()]) > 0.05), "{w}");
            }
        }
    }

    #[test]
    fn shapes_as_css_draws_them() {
        let r = Rect::from_min_size(pos2(0., 0.), vec2(60., 32.));
        let pts = radii(r, HAND2, 0.);
        let f = 32. / 269.; // (the left side: 14 + 255 against 32 px)
        assert!(pts.iter().all(|q| r.expand(0.01).contains(*q)), "inside its box");
        assert!(pts.iter().any(|q| (q.x - 14. * f).abs() < 0.01 && q.y.abs() < 0.01), "the top left corner ends 14 × f along the top");
        let sq = corners(Rect::from_center_size(pos2(0., 0.), vec2(54., 54.)));
        assert!((hit(pos2(0., 0.), vec2(1., 0.), &sq) - 27.).abs() < 1e-4);
        assert!((hit(pos2(0., 0.), vec2(1., 1.).normalized(), &sq) - 27. * SQRT_2).abs() < 1e-3);
        let d = turned(sq, pos2(0., 0.), FRAC_PI_4);
        assert!((hit(pos2(0., 0.), vec2(1., 0.), &d) - 27. * SQRT_2).abs() < 1e-3, "a diamond reaches its corner along the axis");
        assert_eq!(slant(r, 10.)[0], pos2(10., 0.));
        assert_eq!(cut(r, 12.)[2], pos2(60., 12.));
    }
}
