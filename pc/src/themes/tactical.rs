// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Tactical: its timeline (the page's Tactical) — a thin rail with ticks, the part played a glowing red line, a diamond
// at now; its agent by the lyrics, the round timer up top and its round banners.
// The agents are the page's own six (AGENTS, since 16 Oct 2026: nothing is fetched from anyone): each a silhouette of
// no one in particular, a bust turned three-quarters to the lyrics, cel-shaded in deep navy and lit from behind in its
// colours (a hot rim on one side, a cool one on the other, a glow round it), its eyes, lights and powers glowing — drawn
// here from the page's own recipe (its agentArt: the same shapes, the same lights), on a thread of its own, once a size.
// A new one each song (by the song's name), or always the one picked (Settings › Agent: netherflow.agent).
use super::{bez, keys, word, Bar};
use crate::screen::Cx;
use crate::timeline::{halo, lit};
use crate::ui::{fade, rgb};
use crate::App;
use eframe::egui::epaint::{Mesh, RectShape};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::sync::mpsc::{channel, Receiver};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Circle, Join, Shape as _, Stroke as KStroke};
use vello_cpu::{Pixmap, RenderContext, Resources};

/// An agent: its name, its two colours (its light, and the cool rim), lit from the left (flip).
pub struct Agent {
    pub name: &'static str,
    pub c: [u32; 2],
    pub flip: bool,
}

pub const AGENTS: [Agent; 6] = [
    Agent { name: "Vanta", c: [0xff4655, 0xffd6d9], flip: false },
    Agent { name: "Onyx", c: [0x9d7bff, 0xe6dcff], flip: false },
    Agent { name: "Kestrel", c: [0x2ee6b6, 0xd9fff4], flip: false },
    Agent { name: "Solstice", c: [0xffb238, 0xfff1d6], flip: true },
    Agent { name: "Halcyon", c: [0x49a8ff, 0xe0f0ff], flip: false },
    Agent { name: "Tempest", c: [0xff4fa8, 0xffe0f0], flip: false },
];

/// Settings › Agent's choices.
pub static AGENT_ROW: [&str; 7] = ["Each song", "Vanta", "Onyx", "Kestrel", "Solstice", "Halcyon", "Tempest"];

// ---------- the timeline ----------

pub(super) fn bar(o: &Bar) {
    let (w, mid, px, kick, a, i) = (o.w, o.mid, o.px, o.kick, o.a, o.i);
    o.line(&[(px, mid), (w, mid)], 1., fade(i, 0.22));
    for k in 1..20 {
        let x = w * k as f32 / 20.;
        let tall = if k % 5 == 0 { 6. } else { 3. };
        o.rect(x.round(), mid - tall, 1., tall, fade(i, if x < px { 0.55 } else { 0.25 }));
    }
    if px > 0. {
        lit(o.p, vec![o.at(0., mid), o.at(px, mid)], 2., a, Some((a, 8.)));
    }
    let s = 6. + kick * 2.5;
    halo(o.p, Rect::from_center_size(o.at(px, mid), vec2(s * 1.4, s * 1.4)), s * 0.7, a, 12. + kick * 10.);
    let d = [o.at(px, mid - s), o.at(px + s, mid), o.at(px, mid + s), o.at(px - s, mid)];
    o.p.add(Shape::convex_polygon(d.to_vec(), a, Stroke::NONE));
    o.p.add(Shape::closed_line(d.to_vec(), Stroke::new(1.2, i)));
    o.rect(px - 0.5, 0., 1., mid - s - 3., fade(i, 0.5));
    o.rect(px - 0.5, mid + s + 3., 1., o.h, fade(i, 0.5));
}

// ---------- the round banners (Tactical's and Ops') ----------

/// A banner's motion `u` of the way through its 2.7 s (the page's rbanner): how opaque, how large, how far up.
pub(super) fn banner_motion(u: f32) -> (f32, f32, f32) {
    let e = |s| bez(0.16, 1., 0.3, 1., s);
    let op = keys(&[(0., 0.), (0.07, 1.), (0.82, 1.), (1., 0.)], u, e);
    let k = keys(&[(0., 1.5), (0.07, 1.), (0.82, 1.), (1., 1.)], u, e);
    let ty = keys(&[(0., 0.), (0.07, 0.), (0.82, 0.), (1., -14.)], u, e);
    (op.clamp(0., 1.), k, ty)
}

/// Tactical's banner: its word huge in the tall face, white, over a stripe of red (gold every fifth: `kind` 1), 9 % down.
pub(super) fn banner(p: &Painter, c: &Cx, words: &str, kind: u8, u: f32) {
    let (op, k, ty) = banner_motion(u);
    if op <= 0. {
        return;
    }
    let size = (0.09 * c.w).clamp(56., 128.) * k;
    let g = word(p, words, "Anton", size, 0.05, Color32::WHITE);
    let (bw, bh) = (g.size().x + 0.7 * size, 1.05 * size);
    let top = 0.09 * c.h + ty + 1.05 * size / k * (1. - k) * 0.5;
    let r = Rect::from_min_size(pos2(c.w * 0.5 - bw * 0.5, top), vec2(bw, bh));
    p.add(RectShape::filled(r.shrink2(vec2(size * 0.4, size * 0.2)).translate(vec2(0., 6.)), 0., fade(Color32::BLACK, 0.35 * op)).with_blur_width(36.));
    let band = if kind == 1 { rgb(0xf2c260) } else { rgb(0xff4655) };
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.top() + bh * 0.64), pos2(r.right(), r.top() + bh * 0.8)), 0., fade(band, op));
    p.galley(pos2(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5), word(p, words, "Anton", size, 0.05, fade(Color32::WHITE, op)), Color32::WHITE);
}

// ---------- the agents' pictures ----------

// (a list of numbers, as the page writes them)
macro_rules! v {
    ($($x:expr),* $(,)?) => { &[$($x as f64),*] };
}

// a smooth closed outline through the points [x, y, x, y…] (Catmull-Rom, as Béziers)
fn cr(pts: &[f64]) -> BezPath {
    let p: Vec<(f64, f64)> = pts.chunks(2).map(|c| (c[0], c[1])).collect();
    let n = p.len() as isize;
    let at = |i: isize| p[(((i % n) + n) % n) as usize];
    let mut b = BezPath::new();
    b.move_to(p[0]);
    for i in 0..n {
        let (a, q, c, e) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        b.curve_to((q.0 + (c.0 - a.0) / 6., q.1 + (c.1 - a.1) / 6.), (c.0 - (e.0 - q.0) / 6., c.1 - (e.1 - q.1) / 6.), c);
    }
    b.close_path();
    b
}

// a limb, a lock of hair, a scarf's tail: along its middle [x, y, width, (lean, + to its left)…], rounded at the ends
fn limb(c: &[&[f64]]) -> BezPath {
    let n = c.len();
    let dir = |i: usize| {
        let (a, b) = (c[i.saturating_sub(1)], c[(i + 1).min(n - 1)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        (dx / l, dy / l)
    };
    let (mut l, mut r) = (Vec::new(), Vec::new());
    for (i, q) in c.iter().enumerate() {
        let (x, y, w, o) = (q[0], q[1], q[2], q.get(3).copied().unwrap_or(0.));
        let (tx, ty) = dir(i);
        let (cx, cy) = (x - ty * o, y + tx * o);
        l.extend([cx - ty * w / 2., cy + tx * w / 2.]);
        r.push([cx + ty * w / 2., cy - tx * w / 2.]);
    }
    let ((ex, ey), (sx, sy), e, s) = (dir(n - 1), dir(0), c[n - 1], c[0]);
    l.extend([e[0] + ex * e[2] * 0.42, e[1] + ey * e[2] * 0.42]);
    l.extend(r.iter().rev().flatten());
    l.extend([s[0] - sx * s[2] * 0.42, s[1] - sy * s[2] * 0.42]);
    cr(&l)
}

// the shoulders and chest, s their breadth
fn bust(s: f64) -> BezPath {
    let x = |v: f64| 480. + (v - 480.) * s;
    let mut b = BezPath::new();
    b.move_to((x(130.), 1000.));
    b.curve_to((x(134.), 900.), (x(140.), 800.), (x(160.), 740.));
    b.curve_to((x(176.), 692.), (x(210.), 664.), (x(262.), 648.));
    b.curve_to((x(330.), 628.), (x(400.), 606.), (484., 596.));
    b.curve_to((x(570.), 602.), (x(652.), 622.), (x(716.), 646.));
    b.curve_to((x(770.), 668.), (x(806.), 712.), (x(822.), 770.));
    b.curve_to((x(836.), 830.), (x(842.), 900.), (x(848.), 1000.));
    b.close_path();
    b
}

fn svg(d: &str) -> BezPath {
    BezPath::from_svg(d).unwrap_or_default()
}

// a head in profile (to the chin) and its neck
const HEAD: &str = "M372,190 C410,150 470,136 530,146 C600,158 640,214 644,290 C646,340 636,372 624,400 C614,424 600,440 590,452 L604,560 L436,572 L430,504 L350,490 L330,470 L336,444 L322,430 L330,420 L318,410 L326,398 L320,380 L304,366 L334,322 L344,300 L338,284 L346,240 C350,220 358,204 372,190 Z";
const CREASE: &str = r##"<path stroke="#1c2836" stroke-width="3" fill="none" d="M214,770 C236,850 242,930 240,1000 M744,750 C732,830 730,920 732,1000"/>"##;

// a shape's own flat fill (unlit): a colour, or Halcyon's visor
#[derive(Clone, Copy)]
enum Flat {
    Col(u32),
    Visor,
}

// an agent's drawing: its shapes back to front, what's behind it, its seams and folds, what glows (its colours in)
struct Drawing {
    parts: Vec<(BezPath, Option<Flat>)>,
    back: String,
    lines: String,
    fx: String,
}

fn drawing(k: usize) -> Drawing {
    let lit = |d: BezPath| (d, None);
    let flat = |d: BezPath, c: u32| (d, Some(Flat::Col(c)));
    let (parts, back, lines, fx): (Vec<(BezPath, Option<Flat>)>, String, String, &str) = match k {
        // Vanta: hooded, a mask in the dark, red smoke rising
        0 => (
            vec![
                lit(bust(1.06)),
                lit(svg("M150,780 C176,700 236,650 330,618 L470,598 L612,604 C704,622 784,664 834,736 L850,812 L640,846 L560,890 L520,848 L170,850 Z")),
                lit(svg("M640,640 L760,654 L842,724 L852,800 L780,790 L700,736 L630,700 Z")),
                lit(cr(v![320, 600, 360, 540, 440, 520, 560, 522, 650, 548, 690, 600, 640, 650, 540, 664, 430, 660, 350, 640])),
                lit(svg("M316,214 C350,150 420,104 520,108 C600,112 650,170 662,250 C672,320 668,380 684,440 C700,500 730,540 760,590 C700,612 620,616 560,610 L420,604 C370,600 330,580 318,540 C304,500 300,450 302,400 C304,330 306,270 316,214 Z")),
                flat(cr(v![318, 226, 384, 204, 466, 226, 524, 288, 542, 372, 524, 462, 462, 518, 380, 522, 330, 486, 306, 404, 300, 306]), 0x0d141d),
                flat(cr(v![322, 238, 380, 220, 450, 238, 500, 292, 516, 372, 500, 452, 450, 502, 382, 507, 336, 472, 314, 400, 308, 310]), 0x020408),
                flat(svg("M322,392 L410,382 L496,398 L490,450 L440,494 L372,496 L332,462 Z"), 0x0a0f16),
            ],
            concat!(
                r##"<g fill="none" stroke="@1" stroke-linecap="round"><g filter="url(#sw)" opacity=".35"><path stroke-width="90" d="M110,1000 C130,860 90,760 150,640"/><path stroke-width="80" d="M820,1000 C850,880 800,800 850,700"/></g>"##,
                r##"<g filter="url(#sm)" opacity=".6"><path stroke-width="10" d="M70,1000 C120,880 60,800 110,700 C150,620 110,560 150,480 C170,440 160,400 180,360"/><path stroke-width="5" d="M150,1000 C190,900 140,820 190,740 C220,690 200,640 230,590"/><path stroke-width="8" d="M840,1000 C880,900 820,830 860,740 C890,670 860,620 880,560 C890,520 880,480 900,440"/><path stroke-width="4" d="M760,1000 C790,920 760,860 790,800"/></g></g>"##
            )
            .to_string(),
            format!("{CREASE}{}", r##"<g stroke="#1c2836" stroke-width="3"><path d="M560,140 C620,200 640,300 630,420 M600,540 C640,500 660,450 664,390 M380,560 C420,590 520,600 600,580"/></g>"##),
            concat!(
                r##"<path stroke="@1" stroke-width="8" fill="none" d="M322,350 L392,330 L488,344"/><path stroke="#fff" stroke-width="2.5" fill="none" d="M330,349 L392,333 L478,344"/>"##,
                r##"<g stroke="@1" stroke-width="3" opacity=".7"><path d="M350,420 L380,418 M352,436 L384,434 M420,420 L460,424 M418,438 L456,442"/></g>"##,
                r##"<path stroke="@1" stroke-width="3" fill="none" opacity=".85" d="M184,836 L520,834 L560,872 L640,830 L836,800"/><path fill="@1" d="M716,664 L790,676 L800,692 L728,682 Z"/>"##,
                r##"<g fill="@1"><circle cx="150" cy="560" r="3"/><circle cx="196" cy="470" r="2"/><circle cx="830" cy="520" r="3"/><circle cx="780" cy="430" r="2.5"/><circle cx="110" cy="640" r="2"/><circle cx="240" cy="400" r="1.8"/><circle cx="720" cy="360" r="1.8"/></g>"##
            ),
        ),
        // Onyx: armoured — a helmet with a crest, a visor, a vent, an ear and its aerial; shards floating
        1 => (
            vec![
                lit(bust(1.1)),
                lit(svg("M290,660 L470,630 L640,660 L670,820 L620,1000 L300,1000 L270,820 Z")),
                lit(svg("M400,500 L590,490 L650,540 L640,600 L470,622 L380,602 L360,550 Z")),
                lit(svg("M90,860 L110,780 L230,760 L360,720 L370,780 L240,840 Z")),
                lit(svg("M100,780 L130,690 L220,630 L350,610 L400,650 L360,720 L230,760 Z")),
                lit(svg("M600,700 L730,760 L846,800 L856,880 L710,856 L612,780 Z")),
                lit(svg("M560,620 L700,600 L810,650 L866,760 L846,800 L730,760 L600,700 Z")),
                lit(svg("M352,262 C360,170 430,118 510,118 C590,118 650,170 664,250 C676,320 668,400 640,450 L600,500 L500,520 L420,512 L380,470 L372,420 L352,392 L340,330 Z")),
                lit(svg("M470,112 C540,102 612,132 652,194 L638,210 C598,158 540,130 472,130 Z")),
                lit(svg("M352,262 L470,250 L520,280 L530,400 L500,520 L420,512 L380,470 L372,420 L352,392 L340,330 Z")),
                lit(svg("M564,360 a48,48 0 1,0 96,0 a48,48 0 1,0 -96,0 Z")),
                lit(svg("M640,320 L712,236 L724,246 L660,334 Z")),
            ],
            String::new(),
            format!("{CREASE}{}", r##"<g stroke="#26364a" stroke-width="3"><path d="M420,606 L430,560 M520,612 L526,566 M600,596 L612,550 M470,630 L470,1000 M290,760 L470,740 L655,760"/></g>"##),
            concat!(
                r##"<path fill="@1" d="M342,318 L478,304 L528,316 L530,350 L478,346 L346,356 Z"/><path stroke="#fff" stroke-width="3" d="M352,334 L478,324 L522,332"/>"##,
                r##"<g stroke="@1" stroke-width="4" opacity=".75"><path d="M392,452 L450,448 M396,470 L452,466 M400,488 L454,484"/></g>"##,
                r##"<circle cx="612" cy="360" r="26" fill="none" stroke="@1" stroke-width="4"/><circle cx="612" cy="360" r="7" fill="#fff"/>"##,
                r##"<path fill="@1" d="M700,622 L790,662 L798,680 L708,640 Z M150,700 L236,648 L246,664 L160,716 Z"/>"##,
                r##"<path d="M470,690 L500,707 L500,742 L470,759 L440,742 L440,707 Z" fill="none" stroke="@1" stroke-width="4"/><path d="M470,708 L484,716 L484,733 L470,741 L456,733 L456,716 Z" fill="#fff"/>"##,
                r##"<g fill="@1" opacity=".9"><path d="M180,330 L200,392 L182,470 L162,396 Z"/><path d="M790,300 L812,350 L796,420 L776,352 Z"/><path d="M120,560 L134,594 L122,640 L108,598 Z"/><path d="M840,470 L852,498 L842,536 L830,500 Z"/><path d="M250,210 L260,236 L251,268 L241,238 Z"/></g>"##,
                r##"<g stroke="#fff" stroke-width="2" opacity=".8"><path d="M180,336 L182,464 M790,306 L796,414"/></g>"##
            ),
        ),
        // Kestrel: a visor, hair swept back in blades, a scarf out in the wind
        2 => (
            vec![
                lit(limb(&[v![596, 520, 70], v![680, 480, 64, 6], v![760, 470, 56, -8], v![840, 420, 50, 6], v![940, 376, 44]])),
                lit(limb(&[v![606, 566, 56], v![700, 560, 50, -6], v![790, 540, 44, 6], v![870, 520, 40, -4], v![950, 500, 36]])),
                lit(bust(1.)),
                lit(svg("M330,640 L366,560 L450,600 L540,600 L640,548 L680,640 L560,700 L420,700 Z")),
                lit(svg(HEAD)),
                lit(limb(&[v![520, 226, 16], v![590, 226, 54], v![660, 248, 34], v![740, 286, 3]])),
                lit(limb(&[v![560, 180, 14], v![630, 190, 46], v![700, 214, 22], v![770, 236, 2]])),
                lit(limb(&[v![450, 170, 14], v![530, 136, 50], v![620, 118, 36], v![700, 106, 16], v![760, 96, 2]])),
                lit(limb(&[v![372, 200, 12], v![430, 160, 54], v![530, 130, 48], v![640, 124, 26], v![730, 130, 3]])),
                lit(limb(&[v![380, 236, 14], v![420, 196, 56], v![520, 166, 58], v![620, 170, 36], v![720, 196, 3]])),
                lit(svg("M558,330 a30,38 0 1,0 60,0 a30,38 0 1,0 -60,0 Z")),
                lit(cr(v![416, 520, 520, 498, 612, 474, 656, 536, 646, 612, 540, 646, 428, 636, 396, 574])),
                lit(limb(&[v![450, 610, 64], v![432, 690, 58, -6], v![420, 780, 50, 4], v![416, 860, 44]])),
            ],
            String::new(),
            format!("{CREASE}{}", r##"<g stroke="#22313f" stroke-width="3"><path d="M430,540 C500,580 560,520 636,500 M420,600 C500,620 590,560 650,560 M410,720 L440,700 M404,800 L432,782 M520,700 L520,1000"/></g>"##),
            concat!(
                r##"<path fill="@1" d="M332,282 L470,270 L548,296 L470,296 L336,304 Z"/><path stroke="#fff" stroke-width="2.5" d="M342,290 L468,281"/>"##,
                r##"<circle cx="588" cy="330" r="12" fill="@1"/><circle cx="470" cy="770" r="9" fill="#fff"/><circle cx="470" cy="770" r="20" fill="none" stroke="@1" stroke-width="3"/>"##,
                r##"<g fill="none" stroke="@1"><path stroke-width="4" d="M40,720 C160,640 280,650 360,720"/><path stroke-width="2" opacity=".7" d="M80,770 C190,710 280,720 340,770"/><path stroke-width="3" d="M740,190 C830,220 880,290 880,370"/><path stroke-width="2" opacity=".6" d="M780,160 C870,190 906,250 906,310"/><path stroke-width="3" d="M150,300 C200,240 270,220 320,226"/></g>"##
            ),
        ),
        // Solstice: long hair in the wind, a lens over one eye, a sun behind; lit from the left
        3 => (
            vec![
                lit(svg("M430,150 C560,120 660,190 700,300 C740,400 800,470 880,520 C840,540 800,540 770,530 C820,600 850,660 900,720 C840,720 790,690 750,660 C760,740 790,800 820,860 C740,830 690,760 660,690 C640,620 620,560 600,520 Z")),
                lit(limb(&[v![640, 330, 60], v![700, 450, 54, 10], v![780, 560, 40, -10], v![880, 640, 4]])),
                lit(bust(0.9)),
                lit(cr(v![450, 476, 520, 460, 574, 428, 590, 520, 604, 610, 520, 630, 432, 616, 440, 540])),
                lit(cr(v![428, 580, 520, 566, 606, 532, 628, 610, 618, 672, 520, 692, 424, 684, 414, 630])),
                lit(svg("M420,160 C500,140 580,170 610,240 C630,290 624,350 600,400 C580,440 540,470 490,480 L430,484 C400,484 380,478 368,466 L362,450 L356,428 L344,420 L346,410 L340,402 L344,394 L338,386 L344,376 L330,364 L326,354 L340,326 L344,296 L348,262 C352,220 376,176 420,160 Z")),
                lit(svg("M342,256 C346,190 400,138 476,130 C566,124 636,172 656,244 C668,294 660,356 648,410 C632,360 612,300 572,262 C522,222 452,212 400,232 C378,240 358,248 342,256 Z")),
                lit(limb(&[v![560, 200, 56], v![640, 270, 48, 6], v![690, 380, 34, -6], v![720, 500, 4]])),
            ],
            {
                // (its sun: two rings, and 36 rays round them, every third one long)
                let rd = |v: f64| (v * 10.).round() / 10.;
                let rays: String = (0..36)
                    .map(|i| {
                        let t = i as f64 / 36. * std::f64::consts::TAU;
                        let r = if i % 3 != 0 { 286. } else { 320. };
                        format!(r#"<path d="M{},{}L{},{}"/>"#, rd(490. + t.cos() * 262.), rd(320. + t.sin() * 262.), rd(490. + t.cos() * r), rd(320. + t.sin() * r))
                    })
                    .collect();
                format!(r##"<circle cx="490" cy="320" r="250" fill="none" stroke="@1" stroke-width="5" opacity=".75"/><circle cx="490" cy="320" r="226" fill="none" stroke="@1" stroke-width="1.5" opacity=".5"/><g stroke="@1" stroke-width="3" opacity=".5">{rays}</g>"##)
            },
            CREASE.to_string(),
            concat!(
                r##"<circle cx="372" cy="300" r="7" fill="#fff"/><circle cx="372" cy="300" r="20" fill="none" stroke="@1" stroke-width="4"/><path stroke="@1" stroke-width="2" fill="none" d="M392,300 L560,330"/>"##,
                r##"<g fill="@1"><circle cx="200" cy="600" r="3"/><circle cx="240" cy="520" r="2"/><circle cx="760" cy="420" r="2.5"/><circle cx="180" cy="420" r="2"/><circle cx="820" cy="600" r="2"/></g>"##,
                r##"<path fill="@1" d="M490,720 L500,760 L540,770 L500,780 L490,820 L480,780 L440,770 L480,760 Z"/>"##
            ),
        ),
        // Halcyon: a pilot's helmet, fins, its visor, a harness; lightning
        4 => (
            vec![
                lit(bust(1.04)),
                lit(svg("M300,660 L400,620 L470,700 L440,1000 L380,1000 L400,720 Z")),
                lit(svg("M560,620 L680,660 L620,1000 L560,1000 L600,700 Z")),
                lit(svg("M400,500 L580,496 L630,560 L600,620 L470,640 L380,620 L360,560 Z")),
                lit(svg("M552,166 L726,96 L708,146 L604,220 Z")),
                lit(svg("M606,316 L776,250 L760,298 L646,378 Z")),
                lit(cr(v![470, 120, 580, 136, 650, 200, 676, 300, 664, 410, 624, 480, 548, 520, 440, 522, 370, 494, 334, 420, 322, 320, 344, 220, 400, 150])),
                (svg("M340,232 C390,206 470,206 534,230 C560,282 562,380 542,450 C490,482 410,488 356,462 C334,402 328,300 340,232 Z"), Some(Flat::Visor)),
            ],
            String::new(),
            format!("{CREASE}{}", r##"<path stroke="#26364a" stroke-width="3" d="M420,620 L428,580 M520,628 L522,584 M600,612 L610,570"/>"##),
            concat!(
                r##"<path stroke="@1" stroke-width="3" fill="none" d="M560,150 C630,180 668,250 676,330 M664,410 L640,456"/><path stroke="#fff" stroke-width="6" fill="none" opacity=".5" d="M358,256 C410,232 470,230 516,242"/><path stroke="#fff" stroke-width="3" fill="none" opacity=".3" d="M520,270 C536,320 538,380 528,430"/><path stroke="@1" stroke-width="2" fill="none" opacity=".85" d="M360,340 L440,336 M360,356 L410,354 M480,380 a22,22 0 1,0 1,0 M380,420 L470,420"/>"##,
                r##"<circle cx="470" cy="770" r="14" fill="#fff"/><circle cx="470" cy="770" r="30" fill="none" stroke="@1" stroke-width="3"/>"##,
                r##"<g fill="none" stroke="@1" stroke-width="5"><path d="M120,560 L170,480 L150,450 L210,380 L186,350 L240,280"/><path d="M170,480 L110,450"/><path d="M800,580 L770,500 L810,460 L780,400 L820,340"/><path d="M780,400 L840,410"/></g>"##,
                r##"<g fill="none" stroke="#fff" stroke-width="1.6"><path d="M120,560 L170,480 L150,450 L210,380 L186,350 L240,280"/><path d="M800,580 L770,500 L810,460 L780,400 L820,340"/></g>"##
            ),
        ),
        // Tempest: wild hair, headphones on, the sound coming off them, a meter on the chest
        _ => (
            vec![
                lit(bust(1.)),
                lit(cr(v![330, 640, 350, 570, 430, 530, 560, 532, 660, 572, 700, 646, 600, 644, 430, 654])),
                lit(svg(HEAD)),
                lit(limb(&[v![540, 244, 14], v![620, 232, 50], v![690, 246, 26], v![766, 262, 2]])),
                lit(limb(&[v![480, 200, 14], v![560, 166, 54], v![650, 152, 30], v![740, 138, 2]])),
                lit(limb(&[v![420, 196, 14], v![480, 140, 52], v![550, 104, 34], v![624, 70, 2]])),
                lit(limb(&[v![440, 210, 12], v![490, 150, 40], v![540, 100, 22], v![590, 60, 2]])),
                lit(limb(&[v![380, 226, 12], v![410, 170, 44], v![450, 120, 30], v![500, 70, 2]])),
                lit(limb(&[v![586, 288, 26], v![584, 210, 26], v![548, 150, 24], v![480, 124, 22], v![410, 140, 20]])),
                lit(svg("M530,344 a58,70 0 1,0 116,0 a58,70 0 1,0 -116,0 Z")),
            ],
            String::new(),
            format!("{CREASE}{}", r##"<g stroke="#22313f" stroke-width="3"><path d="M470,616 L470,1000"/></g>"##),
            concat!(
                r##"<path fill="@1" d="M346,292 L392,284 L382,302 Z"/><path fill="#fff" d="M356,292 L382,288 L378,296 Z"/>"##,
                r##"<g stroke="@1" stroke-width="7"><path d="M392,760 L392,800 M414,736 L414,800 M436,750 L436,800 M458,720 L458,800 M480,744 L480,800 M502,730 L502,800 M524,756 L524,800"/></g>"##,
                r##"<circle cx="588" cy="344" r="36" fill="none" stroke="@1" stroke-width="5"/><circle cx="588" cy="344" r="12" fill="#fff"/>"##,
                r##"<g fill="none" stroke="@1" stroke-width="3"><path d="M684,264 C724,304 724,384 684,424"/><path d="M724,234 C784,294 784,394 724,454" opacity=".7"/><path d="M764,204 C844,284 844,404 764,484" opacity=".45"/></g>"##,
                r##"<g fill="@1"><circle cx="200" cy="520" r="3"/><circle cx="160" cy="420" r="2"/><circle cx="820" cy="560" r="2.5"/><circle cx="250" cy="300" r="2"/></g>"##
            ),
        ),
    };
    let [c1, c2] = AGENTS[k].c.map(|c| format!("#{c:06x}"));
    let col = |s: &str| s.replace("@1", &c1).replace("@2", &c2);
    Drawing { parts, back: col(&back), lines: col(&lines), fx: col(fx) }
}

// ---- the little SVG the page writes them in: groups, paths, circles; a fill, a stroke, its width and ends, how
// opaque, blurred (the page's filters: its smoke's 2.5 — ponytail: the smoke's ripple (feTurbulence) left out — and its
// wide glow's 24) ----

enum El {
    G(Vec<(String, String)>, Vec<El>),
    Shape(Vec<(String, String)>, bool), // (its attributes; a circle)
}

fn parse(s: &str) -> Vec<El> {
    let mut stack: Vec<(Vec<(String, String)>, Vec<El>)> = vec![(Vec::new(), Vec::new())];
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        let Some(j) = rest[i..].find('>').map(|j| i + j) else { break };
        let tag = rest[i + 1..j].trim_end_matches('/').trim();
        rest = &rest[j + 1..];
        if tag.starts_with("/g") {
            if stack.len() > 1 {
                let (a, kids) = stack.pop().unwrap_or_default();
                if let Some(top) = stack.last_mut() {
                    top.1.push(El::G(a, kids));
                }
            }
            continue;
        }
        let (name, at) = tag.split_once(' ').unwrap_or((tag, ""));
        let mut attrs = Vec::new();
        let mut r = at;
        while let Some(eq) = r.find("=\"") {
            let key = r[..eq].trim().to_string();
            let after = &r[eq + 2..];
            let Some(end) = after.find('"') else { break };
            attrs.push((key, after[..end].to_string()));
            r = &after[end + 1..];
        }
        match name {
            "g" => stack.push((attrs, Vec::new())),
            "path" | "circle" => {
                if let Some(top) = stack.last_mut() {
                    top.1.push(El::Shape(attrs, name == "circle"));
                }
            }
            _ => {}
        }
    }
    while stack.len() > 1 {
        let (a, kids) = stack.pop().unwrap_or_default();
        if let Some(top) = stack.last_mut() {
            top.1.push(El::G(a, kids));
        }
    }
    stack.pop().map(|x| x.1).unwrap_or_default()
}

fn get<'a>(a: &'a [(String, String)], k: &str) -> Option<&'a str> {
    a.iter().find(|x| x.0 == k).map(|x| x.1.as_str())
}

// (#rgb or #rrggbb; none: None)
fn hex(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    match h.len() {
        3 => u32::from_str_radix(h, 16).ok().map(|v| ((v >> 8 & 15) * 0x110000) | ((v >> 4 & 15) * 0x1100) | ((v & 15) * 0x11)),
        6 => u32::from_str_radix(h, 16).ok(),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Style {
    fill: Option<u32>,
    stroke: Option<u32>,
    sw: f64,
    cap: bool,  // (round ends)
    join: bool, // (round corners)
}

impl Style {
    // (SVG's own: filled black, no stroke)
    const SVG: Style = Style { fill: Some(0), stroke: None, sw: 1., cap: false, join: false };
    fn with(mut self, a: &[(String, String)]) -> Self {
        if let Some(v) = get(a, "fill") {
            self.fill = hex(v);
        }
        if let Some(v) = get(a, "stroke") {
            self.stroke = hex(v);
        }
        if let Some(v) = get(a, "stroke-width").and_then(|v| v.parse().ok()) {
            self.sw = v;
        }
        if let Some(v) = get(a, "stroke-linecap") {
            self.cap = v == "round";
        }
        if let Some(v) = get(a, "stroke-linejoin") {
            self.join = v == "round";
        }
        self
    }
}

fn vcol(c: u32, a: f32) -> AlphaColor<Srgb> {
    AlphaColor::<Srgb>::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, (a.clamp(0., 1.) * 255.).round() as u8)
}

// (src over dst, both premultiplied: a whole picture, `op` of it)
fn over_buf(dst: &mut [f32], src: &[f32], op: f32) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let k = 1. - s[3] * op;
        for c in 0..4 {
            d[c] = s[c] * op + d[c] * k;
        }
    }
}

// (one pass of a box 2r + 1 wide along a line of n samples `step` apart, `ch` channels each: what's past its ends clear)
fn box_line(b: &mut [f32], start: usize, step: usize, n: usize, ch: usize, r: usize, tmp: &mut Vec<f32>) {
    tmp.clear();
    for i in 0..n {
        let o = start + i * step;
        tmp.extend_from_slice(&b[o..o + ch]);
    }
    let k = 1. / (2 * r + 1) as f32;
    for c in 0..ch {
        let mut acc: f32 = (0..=r.min(n - 1)).map(|i| tmp[i * ch + c]).sum();
        for i in 0..n {
            b[start + i * step + c] = acc * k;
            if i + r + 1 < n {
                acc += tmp[(i + r + 1) * ch + c];
            }
            if i >= r {
                acc -= tmp[(i - r) * ch + c];
            }
        }
    }
}

/// A gaussian blur, near enough (three boxes each way), of σ pixels over a w × h picture of `ch` channels.
fn blur(b: &mut [f32], ch: usize, w: usize, h: usize, sigma: f64) {
    if sigma < 0.35 || w == 0 || h == 0 {
        return;
    }
    let r = ((((4. * sigma * sigma + 1.).sqrt() - 1.) / 2.).round() as usize).max(1);
    let mut tmp = Vec::with_capacity(w.max(h) * ch);
    for _ in 0..3 {
        for y in 0..h {
            box_line(b, y * w * ch, ch, w, ch, r, &mut tmp);
        }
        for x in 0..w {
            box_line(b, x * ch, w * ch, h, ch, r, &mut tmp);
        }
    }
}

// a part of the picture: its corner and size, in pixels
#[derive(Clone, Copy)]
struct Win {
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
}

// the elements drawn into a picture (premultiplied, 4 floats a pixel) through its transform: as many at once as can be
struct Svg<'a> {
    w: usize,
    h: usize,
    base: Affine,
    s: f64,
    cx: Option<RenderContext>,
    out: &'a mut [f32],
}

impl Svg<'_> {
    fn flush(&mut self) {
        let Some(mut cx) = self.cx.take() else { return };
        let mut pm = Pixmap::new(self.w as u16, self.h as u16);
        cx.flush();
        cx.render(&mut pm, &mut Resources::new());
        for (d, s) in self.out.chunks_exact_mut(4).zip(pm.data_as_u8_slice().chunks_exact(4)) {
            let k = 1. - s[3] as f32 / 255.;
            for c in 0..4 {
                d[c] = s[c] as f32 / 255. + d[c] * k;
            }
        }
    }
    fn ctx(&mut self) -> &mut RenderContext {
        let (w, h, base) = (self.w, self.h, self.base);
        self.cx.get_or_insert_with(|| {
            let mut c = RenderContext::new(w as u16, h as u16);
            c.set_transform(base);
            c
        })
    }
    fn els(&mut self, els: &[El], st: Style) {
        for e in els {
            let (a, kids) = match e {
                El::G(a, k) => (a, Some(k)),
                El::Shape(a, _) => (a, None),
            };
            let st = st.with(a);
            let op: f32 = get(a, "opacity").and_then(|v| v.parse().ok()).unwrap_or(1.);
            let blurred = match get(a, "filter") {
                Some("url(#sw)") => 24.,
                Some("url(#sm)") => 2.5,
                _ => 0.,
            };
            if blurred > 0. {
                // (a blurred group: drawn by itself, blurred, laid on)
                self.flush();
                let mut layer = vec![0f32; self.w * self.h * 4];
                let mut sub = Svg { w: self.w, h: self.h, base: self.base, s: self.s, cx: None, out: &mut layer };
                match kids {
                    Some(k) => sub.els(k, st),
                    None => sub.shape(e, st),
                }
                sub.flush();
                blur(&mut layer, 4, self.w, self.h, blurred * self.s);
                over_buf(self.out, &layer, op);
                continue;
            }
            if op < 1. {
                self.ctx().push_opacity_layer(op);
            }
            match kids {
                Some(k) => self.els(k, st),
                None => self.shape(e, st),
            }
            if op < 1. {
                self.ctx().pop_layer();
            }
        }
    }
    fn shape(&mut self, e: &El, st: Style) {
        let El::Shape(a, circle) = e else { return };
        let path = if *circle {
            let n = |k: &str| get(a, k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.);
            Circle::new((n("cx"), n("cy")), n("r")).to_path(0.05)
        } else {
            svg(get(a, "d").unwrap_or(""))
        };
        let cx = self.ctx();
        if let Some(f) = st.fill {
            cx.set_paint(vcol(f, 1.));
            cx.fill_path(&path);
        }
        if let Some(sc) = st.stroke {
            cx.set_paint(vcol(sc, 1.));
            cx.set_stroke(KStroke::new(st.sw).with_caps(if st.cap { Cap::Round } else { Cap::Butt }).with_join(if st.join { Join::Round } else { Join::Miter }));
            cx.stroke_path(&path);
        }
    }
}

// a linear gradient over the drawing: from, to, its stops (where, colour and how opaque), and the box it's measured in
// (Halcyon's visor: its own box; the rest: the drawing's units)
struct Grad {
    a: (f64, f64),
    b: (f64, f64),
    stops: Vec<(f32, u32, f32)>,
    bbox: Option<(f64, f64, f64, f64)>,
}

impl Grad {
    // (its colour at a place in the drawing, premultiplied)
    fn at(&self, x: f64, y: f64) -> [f32; 4] {
        let (x, y) = match self.bbox {
            Some((x0, y0, w, h)) => ((x - x0) / w, (y - y0) / h),
            None => (x, y),
        };
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let t = (((x - self.a.0) * dx + (y - self.a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.) as f32;
        let k = self.stops.iter().position(|s| s.0 >= t).unwrap_or(self.stops.len() - 1);
        let (lo, hi) = (&self.stops[k.saturating_sub(1)], &self.stops[k]);
        let f = if hi.0 > lo.0 { (t - lo.0) / (hi.0 - lo.0) } else { 1. };
        let ch = |c: u32, sh: u32| (c >> sh & 255) as f32 / 255.;
        let mix = |sh: u32| ch(lo.1, sh) + (ch(hi.1, sh) - ch(lo.1, sh)) * f;
        let al = lo.2 + (hi.2 - lo.2) * f;
        [mix(16) * al, mix(8) * al, mix(0) * al, al]
    }
}

// (two colours mixed, as the page's mix: t of the second)
fn mixc(a: u32, b: u32, t: f64) -> u32 {
    let ch = |sh: u32| (((a >> sh & 255) as f64 * (1. - t) + (b >> sh & 255) as f64 * t).round() as u32) << sh;
    ch(16) | ch(8) | ch(0)
}

/// An agent's picture, `w` × `h` pixels of its drawing's `vb` (x, y, width, height; the whole is 0 0 900 1000), lit as the
/// page lights it: a glow round it in its colour; each shape a dark fill with a shadow on what's behind it, its lit side
/// (the shape less itself moved away from the light: cel shading), the light's rim with a white-hot hairline, and the cool
/// light's rim on the other side; then its seams, and what glows. Premultiplied RGBA, 0…1.
fn art(k: usize, vb: [f64; 4], w: usize, h: usize) -> Vec<f32> {
    let ag = &AGENTS[k];
    let d = drawing(k);
    let s = w as f64 / vb[2];
    let f = if ag.flip { -1. } else { 1. };
    let base = Affine::scale(s) * Affine::translate((-vb[0], -vb[1]));
    let mut out = vec![0f32; w * h * 4];
    if w == 0 || h == 0 {
        return out;
    }
    // (a path's coverage in a part of the picture, moved by (dx, dy) in the drawing's units)
    let cover = |paths: &[&BezPath], win: Win, dx: f64, dy: f64| -> Vec<f32> {
        let mut cx = RenderContext::new(win.w as u16, win.h as u16);
        cx.set_transform(Affine::translate((-(win.x0 as f64), -(win.y0 as f64))) * base * Affine::translate((dx, dy)));
        cx.set_paint(vcol(0xffffff, 1.));
        for p in paths {
            cx.fill_path(p);
        }
        let mut pm = Pixmap::new(win.w as u16, win.h as u16);
        cx.flush();
        cx.render(&mut pm, &mut Resources::new());
        pm.data_as_u8_slice().chunks_exact(4).map(|c| c[3] as f32 / 255.).collect()
    };
    let px = |c: u32, a: f32| {
        let ch = |sh: u32| (c >> sh & 255) as f32 / 255. * a;
        [ch(16), ch(8), ch(0), a]
    };
    let put = |o: &mut [f32], i: usize, c: [f32; 4], k: f32| {
        let k1 = 1. - c[3] * k;
        for j in 0..4 {
            o[i * 4 + j] = c[j] * k + o[i * 4 + j] * k1;
        }
    };
    let whole = Win { x0: 0, y0: 0, w, h };
    // the glow round it, behind everything: every lit shape in its colour, moved toward the light, blurred
    let lit: Vec<&BezPath> = d.parts.iter().filter(|p| p.1.is_none()).map(|p| &p.0).collect();
    let mut g = cover(&lit, whole, 18. * f, -8.);
    blur(&mut g, 1, w, h, 26. * s);
    let c1 = px(ag.c[0], 1.);
    for (i, a) in g.iter().enumerate() {
        put(&mut out, i, c1, a * 0.5);
    }
    // what's behind it
    Svg { w, h, base, s, cx: None, out: &mut out }.els(&parse(&d.back), Style::SVG);
    {
        let mut b = Svg { w, h, base, s, cx: None, out: &mut out };
        b.flush();
    }
    // each shape, lit
    let dark = Grad { a: (250., 80.), b: (560., 1000.), stops: vec![(0., 0x101822, 1.), (0.45, 0x0a1018, 1.), (1., 0x05080c, 1.)], bbox: None };
    let side = Grad { a: (300., 80.), b: (700., 1000.), stops: vec![(0., mixc(0x24344a, ag.c[0], 0.14), 1.), (0.6, mixc(0x16212f, ag.c[0], 0.1), 1.), (1., 0x0a1018, 1.)], bbox: None };
    let rim = Grad { a: (0., 40.), b: (0., 1000.), stops: vec![(0., 0xffffff, 1.), (0.1, ag.c[0], 1.), (0.75, ag.c[0], 1.), (1., ag.c[0], 0.2)], bbox: None };
    let (c2, white) = (px(ag.c[1], 1.), px(0xffffff, 1.));
    for (path, flat) in &d.parts {
        let bb = base.transform_rect_bbox(path.bounding_box());
        let m = (42. + 21.) * s + 3.; // (the farthest move, and three times the widest blur)
        let (x0, y0) = ((bb.x0 - m).floor().max(0.) as usize, (bb.y0 - m).floor().max(0.) as usize);
        let (x1, y1) = (((bb.x1 + m).ceil().max(0.) as usize).min(w), ((bb.y1 + m).ceil().max(0.) as usize).min(h));
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let win = Win { x0, y0, w: x1 - x0, h: y1 - y0 };
        let sc = cover(&[path], win, 0., 0.);
        let at = |j: usize| (vb[0] + ((win.x0 + j % win.w) as f64 + 0.5) / s, vb[1] + ((win.y0 + j / win.w) as f64 + 0.5) / s);
        let idx = |j: usize| (win.y0 + j / win.w) * w + win.x0 + j % win.w;
        match flat {
            Some(Flat::Col(c)) => {
                let c = px(*c, 1.);
                for (j, a) in sc.iter().enumerate() {
                    if *a > 0. {
                        put(&mut out, idx(j), c, *a);
                    }
                }
            }
            Some(Flat::Visor) => {
                let pb = path.bounding_box();
                let vz = Grad { a: (0., 0.), b: (0.4, 1.), stops: vec![(0., 0x2a6cb0, 1.), (0.35, 0x0d2440, 1.), (1., 0x03070d, 1.)], bbox: Some((pb.x0, pb.y0, pb.width(), pb.height())) };
                for (j, a) in sc.iter().enumerate() {
                    if *a > 0. {
                        let (x, y) = at(j);
                        put(&mut out, idx(j), vz.at(x, y), *a);
                    }
                }
            }
            None => {
                let moved = |dx: f64, dy: f64, sigma: f64| {
                    let mut c = cover(&[path], win, dx, dy);
                    blur(&mut c, 1, win.w, win.h, sigma * s);
                    c
                };
                let (shadow, l, kk, e, ff) = (moved(-7. * f, 8., 7.), moved(-42. * f, 30., 1.2), moved(-10. * f, 7., 3.5), moved(-2.5 * f, 2., 0.), moved(6. * f, -1., 3.5));
                for j in 0..sc.len() {
                    let (a, i) = (sc[j], idx(j));
                    if shadow[j] > 0. {
                        put(&mut out, i, [0., 0., 0., 1.], 0.55 * shadow[j]);
                    }
                    if a <= 0. {
                        continue;
                    }
                    let (x, y) = at(j);
                    put(&mut out, i, dark.at(x, y), a);
                    put(&mut out, i, side.at(x, y), a * (1. - l[j]));
                    put(&mut out, i, rim.at(x, y), a * (1. - kk[j]));
                    put(&mut out, i, white, 0.85 * a * (1. - e[j]));
                    put(&mut out, i, c2, 0.32 * a * (1. - ff[j]));
                }
            }
        }
    }
    // its seams and folds, then what glows (twice its blur, then itself)
    let round = Style { fill: None, stroke: None, sw: 1., cap: true, join: true };
    {
        let mut l = Svg { w, h, base, s, cx: None, out: &mut out };
        l.els(&parse(&d.lines), round);
        l.flush();
    }
    let mut fx = vec![0f32; w * h * 4];
    {
        let mut x = Svg { w, h, base, s, cx: None, out: &mut fx };
        x.els(&parse(&d.fx), Style { fill: Some(0), ..round });
        x.flush();
    }
    let mut glow = fx.clone();
    blur(&mut glow, 4, w, h, 6. * s);
    over_buf(&mut out, &glow, 1.);
    over_buf(&mut out, &glow, 1.);
    over_buf(&mut out, &fx, 1.);
    out
}

/// The agent's picture as it's shown by the lyrics, `h` pixels tall: its shadow under it (0 18 px 40 px, 55 %), its
/// lowest quarter fading away (the page's mask), at `ppp` pixels a point. Premultiplied RGBA8.
fn shown(k: usize, h: usize, ppp: f32) -> (usize, Vec<u8>) {
    let w = (h as f64 * 0.9).round() as usize;
    let a = art(k, [0., 0., 900., 1000.], w, h);
    let dy = (18. * ppp).round() as usize;
    let mut sh: Vec<f32> = (0..w * h).map(|i| if i / w >= dy { a[(i - dy * w) * 4 + 3] } else { 0. }).collect();
    blur(&mut sh, 1, w, h, 20. * ppp as f64);
    let out = (0..w * h)
        .flat_map(|i| {
            let y = (i / w) as f32;
            let mask = ((h as f32 - y) / (0.24 * h as f32)).clamp(0., 1.);
            let sa = 0.55 * sh[i] * (1. - a[i * 4 + 3]);
            let px = [a[i * 4], a[i * 4 + 1], a[i * 4 + 2], a[i * 4 + 3] + sa];
            px.map(|v| (v * mask * 255.).round().clamp(0., 255.) as u8)
        })
        .collect();
    (w, out)
}

// ---------- the agent by the lyrics, and the round timer ----------

/// What the agents' part remembers (App.themes.agent): their pictures made (agent, height in pixels; a face for the
/// round timer: height 0 + its size), the one being made on its thread, and the one by the lyrics, with when its
/// picture came (it slides in then).
#[derive(Default)]
pub struct Made {
    pics: Vec<((usize, u32), egui::TextureHandle)>,
    job: Option<((usize, u32), Receiver<(usize, Vec<u8>)>)>,
    pub cur: Option<(usize, f64)>,
    /// Where its picture was drawn last, still (the tests' log: on whole pixels, at its own size).
    pub still: Option<Rect>,
}

impl Made {
    /// Its picture is sliding in, or one is being made.
    pub fn moving(&self, now: f64) -> bool {
        self.job.is_some() || self.cur.is_some_and(|c| c.1.is_finite() && now - c.1 < 0.9)
    }
    /// The agent by the lyrics is shown (its picture came).
    pub fn drawn(&self) -> bool {
        self.cur.is_some_and(|c| c.1.is_finite())
    }
}

// (the page's kinRand: a song's own dice)
fn kin_rand(mut s: u32) -> impl FnMut() -> f64 {
    move || {
        s = (s ^ (s >> 15)).wrapping_mul(2246822507) ^ (s ^ (s >> 13)).wrapping_mul(3266489909);
        s as f64 / 4294967296.
    }
}

impl App {
    // (the agent for the song: the one picked, else the song's own by its name)
    fn agent_now(&self) -> usize {
        let v = self.store.get("netherflow.agent");
        AGENTS.iter().position(|a| a.name == v).unwrap_or_else(|| {
            let title = self.pl.current.as_ref().map_or("", |c| c.title.as_str());
            crate::moods::hash(if title.is_empty() { "NetherFlow" } else { title }) as usize % AGENTS.len()
        })
    }

    // (a picture's texture, if it's made: the big ones on a thread, the faces at once)
    fn agent_pic(&mut self, ctx: &egui::Context, key: (usize, u32), ppp: f32) -> Option<egui::TextureId> {
        let m = &mut self.themes.agent;
        if let Some(t) = m.pics.iter().find(|p| p.0 == key) {
            return Some(t.1.id());
        }
        if key.1 >= 1 << 16 {
            // (a face: 26 px of its head and shoulders, the page's '290 100 440 440')
            let n = (key.1 - (1 << 16)) as usize;
            let a = art(key.0, [290., 100., 440., 440.], n, n);
            let rgba: Vec<u8> = a.iter().map(|v| (v * 255.).round().clamp(0., 255.) as u8).collect();
            let t = ctx.load_texture("agent-face", egui::ColorImage::from_rgba_premultiplied([n, n], &rgba), egui::TextureOptions::LINEAR);
            let id = t.id();
            m.pics.push((key, t));
            return Some(id);
        }
        if let Some((k, rx)) = &m.job {
            match rx.try_recv() {
                Ok((w, rgba)) => {
                    let t = ctx.load_texture("agent", egui::ColorImage::from_rgba_premultiplied([w, k.1 as usize], &rgba), egui::TextureOptions::LINEAR);
                    let k = *k;
                    m.job = None;
                    // (the pictures kept: this one, the faces, and a few more)
                    let big: Vec<usize> = m.pics.iter().enumerate().filter(|p| p.1 .0 .1 < 1 << 16).map(|p| p.0).collect();
                    if big.len() >= 4 {
                        let _ = m.pics.remove(big[0]);
                    }
                    m.pics.push((k, t));
                    return (k == key).then(|| m.pics.last().map(|p| p.1.id())).flatten();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(_) => m.job = None,
            }
        }
        if m.job.is_none() {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(shown(key.0, key.1 as usize, ppp));
                ctx.request_repaint();
            });
            m.job = Some((key, rx));
        }
        None
    }

    /// The agent by the lyrics (the page's .agent): at the window's right, 94 % of its height, a glow in its colour behind,
    /// its name three times over in giant letters behind that, sliding in once its picture is made.
    pub(super) fn agent_draw(&mut self, _ui: &mut egui::Ui, c: &Cx) {
        // (one's own pictures or video behind: nobody stands before them, unless an agent is picked by name)
        if ["Pictures", crate::extreme::mv::OWN].contains(&self.background()) && self.agent_pref() == AGENT_ROW[0] {
            self.themes.agent.cur = None;
            return;
        }
        let (p, w, h, ppp, now) = (&c.p, c.w, c.h, c.ppp, self.t);
        let a = self.agent_now();
        if self.themes.agent.cur.is_none_or(|x| x.0 != a) {
            self.themes.agent.cur = Some((a, f64::INFINITY));
        }
        let small = w <= 720.;
        let (bh, right) = if small { (0.72 * h, -0.24 * w) } else { (0.94 * h, 0.03 * w) };
        let bw = bh * 0.9;
        let boxr = Rect::from_min_size(pos2(w - right - bw, h - bh), vec2(bw, bh));
        let all = if small { 0.5 } else { 1. };
        let ag = &AGENTS[a];
        let c1 = rgb(ag.c[0]);
        // (its glow: an ellipse in its colour, from 22 % down)
        let gl = Rect::from_min_max(pos2(boxr.left(), boxr.top() + 0.22 * bh), boxr.max);
        let mut m = Mesh::default();
        m.colored_vertex(gl.center(), fade(c1, 0.6 * 0.5 * all));
        for k in 0..=48 {
            let t = k as f32 / 48. * std::f32::consts::TAU;
            m.colored_vertex(gl.center() + vec2(t.cos() * gl.width() * 0.5, t.sin() * gl.height() * 0.5), Color32::TRANSPARENT);
        }
        for k in 0..48 {
            m.add_triangle(0, k + 1, k + 2);
        }
        p.add(Shape::mesh(m));
        let hpx = (bh * ppp).round().max(16.) as u32;
        let tex = self.agent_pic(&c.ctx, (a, hpx), ppp).or_else(|| {
            // (the window resized: the picture made for another size, while this one's made)
            self.themes.agent.pics.iter().rev().find(|x| x.0 .0 == a && x.0 .1 < 1 << 16).map(|x| x.1.id())
        });
        let Some(tex) = tex else { return };
        let cur = self.themes.agent.cur.get_or_insert((a, now));
        if !cur.1.is_finite() {
            cur.1 = now;
        }
        let since = (now - cur.1) as f32;
        // its name behind it, three times, in giant letters (the middle one filled, moved left)
        let name_op = (since / 0.8).clamp(0., 1.) * 0.2 * all;
        let bg = Rect::from_min_max(pos2(boxr.left() - 0.12 * bw, boxr.top() + 0.04 * bh), pos2(boxr.right() + 0.12 * bw, boxr.bottom() - 0.16 * bh));
        let pc = p.with_clip_rect(bg.intersect(p.clip_rect()));
        let size = 0.26 * h;
        let up = ag.name.to_uppercase();
        for k in 0..3 {
            // ponytail: the page's letters are hollow (a 2 px outline); drawn filled, faint, till glyph outlines are read
            let col = if k == 1 { fade(c1, 0.3 * name_op) } else { fade(c1, 0.35 * name_op) };
            let g = word(&pc, &up, "Anton", size, 0., col);
            let cy = bg.center().y + (k as f32 - 1.) * 0.8 * size;
            let cx = bg.center().x - if k == 1 { 0.08 * g.size().x } else { 0. };
            pc.galley(pos2(cx - g.size().x * 0.5, cy - g.size().y * 0.5), g, col);
        }
        // the picture: sliding in from the right as it fades in
        let op = bez(0.25, 0.1, 0.25, 1., since / 0.5) * 0.95 * all;
        let slide = bez(0.16, 1., 0.3, 1., since / 0.8);
        let r = boxr.translate(vec2(bw * 0.15 * (1. - slide), 0.));
        // (still: on whole pixels, at the picture's own size when it's the one made for this one — each of its pixels one
        // of the screen's; the box is a fraction of a pixel off it)
        let made = self.themes.agent.pics.iter().find(|x| x.1.id() == tex && x.0 .1 == hpx).map(|x| vec2(x.1.size()[0] as f32, x.1.size()[1] as f32) / ppp);
        let r = if slide < 0.999 { r } else { Rect::from_min_size(crate::icons::snap(r.min, ppp), made.unwrap_or(r.size())) };
        p.image(tex, r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), fade(Color32::WHITE, op));
        self.themes.agent.still = (slide >= 0.999).then_some(r);
    }

    /// The round timer in the mood button's place (the page's .hud in Tactical): five agents' faces (the one by the
    /// lyrics first), this team's score, the time left in the song in a cut box (red under 30 s), the other team's, their
    /// five. Drawn from `at` (its left, the header's middle) when given; how wide, always.
    pub(super) fn tactical_hud(&mut self, c: &Cx, at: Option<Pos2>) -> f32 {
        let p = &c.p;
        let (t, dur) = self.clock();
        let left = (dur - t).max(0.);
        let timer = format!("{}:{:02}", (left / 60.).floor() as i64, (left % 60.).floor() as i64);
        let low = dur > 0. && left < 30.;
        let (sl, sr) = ((if self.pl.queue.is_empty() { 0 } else { self.pl.qi + 1 }).to_string(), self.pl.queue.len().to_string());

        let gt = word(p, &timer, "Anton", 24., 0.04, if low { rgb(0xff4655) } else { rgb(0xece8e1) });
        let gl = word(p, &sl, "Anton", 26., 0., rgb(0x5ff5c4));
        let gr = word(p, &sr, "Anton", 26., 0., rgb(0xff4655));
        let (lw, tw, rw) = (gl.size().x.max(34.), (gt.size().x + 24.).max(76.), gr.size().x.max(34.));
        // (the faces: none in a small window, as the page has it, nor where they'd cover the header's tools: the
        // page's header wraps them onto a row of their own there)
        let faces = !(c.w <= 720. || c.h <= 400.) && lw + tw + rw + 12. + 2. * (5. * 26. + 4. * 3. + 6.) <= self.themes.room;
        let team_w = if faces { 5. * 26. + 4. * 3. + 6. } else { 0. };
        let total = team_w * 2. + lw + 6. + tw + 6. + rw;
        let Some(at) = at else { return total };
        let (mut x, y) = (at.x, at.y);
        // (a game's score plate under it all: slate glass lit from above, its ends slanted in, a shadow under it, a light
        // along its top, and each team's colour along its foot, flaring with the beat)
        let ph = 42.;
        let pr = Rect::from_min_max(pos2(x - 18., y - ph * 0.5), pos2(x + total + 18., y + ph * 0.5));
        crate::pages::shadow(p, pr.shrink2(vec2(10., 0.)), 0., 6., 18., 0.55);
        let plate = [pr.left_top(), pr.right_top(), pos2(pr.right() - 12., pr.bottom()), pos2(pr.left() + 12., pr.bottom())];
        super::look::vfill(p, &plate, pr, Color32::from_rgba_unmultiplied(38, 52, 66, 214), Color32::from_rgba_unmultiplied(9, 14, 20, 232));
        p.hline(pr.left() + 1.0..=pr.right() - 1., pr.top() + 0.5, Stroke::new(1., Color32::from_white_alpha(46)));
        let beat = 0.55 + 0.45 * c.kick;
        let mid = x + team_w + lw + 6. + tw * 0.5;
        for (x0, x1, col) in [(pr.left() + 12., mid - tw * 0.5, rgb(0x5ff5c4)), (mid + tw * 0.5, pr.right() - 12., rgb(0xff4655))] {
            p.rect_filled(Rect::from_min_max(pos2(x0, pr.bottom() - 2.), pos2(x1, pr.bottom())), 0., fade(col, beat));
            if !crate::smooth::software() {
                p.add(RectShape::filled(Rect::from_min_max(pos2(x0, pr.bottom() - 3.), pos2(x1, pr.bottom() + 1.)), 0., fade(col, 0.3 * beat)).with_blur_width(10.));
            }
        }
        // (the teams: this one and four others, against five — the same each time for a song)
        let a = self.agent_now();
        let title = self.pl.current.as_ref().map_or("", |c| c.title.as_str());
        let mut r = kin_rand(crate::moods::hash(if title.is_empty() { "x" } else { title }) | 1);
        let mut shuffle = |l: Vec<usize>| {
            let mut keyed: Vec<(f64, usize)> = l.into_iter().map(|x| (r(), x)).collect();
            keyed.sort_by(|p, q| p.0.total_cmp(&q.0));
            keyed.into_iter().map(|p| p.1).collect::<Vec<_>>()
        };
        let mut ours = vec![a];
        ours.extend(shuffle((0..AGENTS.len()).filter(|k| *k != a).collect()).into_iter().take(4));
        let theirs: Vec<usize> = shuffle((0..AGENTS.len()).collect()).into_iter().take(5).collect();
        let n = (26. * c.ppp).round() as u32;
        let mut team = |x0: f32, who: &[usize], ours: bool| {
            for (k, ag) in who.iter().enumerate() {
                let b = Rect::from_min_size(pos2(x0 + k as f32 * 29., y - 13.), vec2(26., 26.));
                let (bg, line) = if ours { (Color32::from_rgba_unmultiplied(95, 245, 196, 46), rgb(0x5ff5c4)) } else { (Color32::from_rgba_unmultiplied(255, 70, 85, 51), rgb(0xff4655)) };
                super::look::vfill(p, &[b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom()], b, bg, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                if let Some(tex) = self.agent_pic(&c.ctx, (*ag, (1 << 16) + n), c.ppp) {
                    let uv = if ours { Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)) } else { Rect::from_min_max(pos2(1., 0.), pos2(0., 1.)) };
                    p.image(tex, Rect::from_min_size(crate::icons::snap(b.min, c.ppp), b.size()), uv, Color32::WHITE);
                }
                p.rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() - 2.), b.max), 0., line);
                p.rect_stroke(b, 0., Stroke::new(1., Color32::from_white_alpha(28)), egui::StrokeKind::Inside);
            }
        };
        if faces {
            team(x, &ours, true);
            x += team_w;
        }
        let drop = |at: Pos2, g: &std::sync::Arc<egui::Galley>| {
            let sh = Color32::from_black_alpha(150);
            p.add(egui::epaint::TextShape::new(at + vec2(0., 2.), g.clone(), sh).with_override_text_color(sh));
            p.galley(at, g.clone(), Color32::WHITE);
        };
        drop(pos2(x + (lw - gl.size().x) * 0.5, y - gl.size().y * 0.5), &gl);
        x += lw + 6.;
        let bh = gt.size().y.max(24.) + 11.;
        let tb = Rect::from_min_size(pos2(x, y - bh * 0.5), vec2(tw, bh));
        // (the timer's box: dark metal lit from above, red-tinted under 30 s, a bright edge along its top pulsing with the beat)
        let tpts = [tb.left_top(), tb.right_top(), pos2(tb.left() + tw * 0.88, tb.bottom()), pos2(tb.left() + tw * 0.12, tb.bottom())];
        let hot = if low { rgb(0xff4655) } else { rgb(0xece8e1) };
        super::look::vfill(p, &tpts, tb, if low { Color32::from_rgba_unmultiplied(80, 22, 30, 235) } else { Color32::from_rgba_unmultiplied(44, 58, 72, 235) }, Color32::from_rgba_unmultiplied(8, 12, 17, 245));
        p.add(Shape::closed_line(tpts.to_vec(), Stroke::new(1., Color32::from_white_alpha(30))));
        p.rect_filled(Rect::from_min_max(tb.left_top(), pos2(tb.right(), tb.top() + 2.)), 0., fade(hot, 0.5 + 0.5 * c.kick));
        drop(pos2(tb.center().x - gt.size().x * 0.5, tb.top() + 5. + (bh - 11. - gt.size().y) * 0.5), &gt);
        x += tw + 6.;
        drop(pos2(x + (rw - gr.size().x) * 0.5, y - gr.size().y * 0.5), &gr);
        x += rw + 6.;
        if faces {
            team(x, &theirs, false);
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // every agent's drawing is whole (its shapes read, its SVG's colours in), and its picture lit: something drawn in its
    // colour round it, dark inside it, and nothing left of its @-colours
    #[test]
    fn every_agent_is_drawn() {
        for k in 0..AGENTS.len() {
            let d = drawing(k);
            assert!(d.parts.iter().all(|p| p.0.elements().len() > 2), "{}", AGENTS[k].name);
            assert!(!d.fx.contains('@') && !d.back.contains('@') && !d.lines.contains('@'));
            assert!(!parse(&d.fx).is_empty());
            let (w, h) = (90, 100);
            let a = art(k, [0., 0., 900., 1000.], w, h);
            let seen = a.chunks(4).filter(|p| p[3] > 0.5).count();
            assert!(seen > w * h / 5, "{}: hardly drawn ({seen})", AGENTS[k].name);
            assert!(a.iter().all(|v| v.is_finite() && *v >= -1e-3 && *v <= 1.001));
            // (its middle, low down: the dark of its chest)
            let i = (90 * w + 45) * 4;
            assert!(a[i + 3] > 0.9 && a[i] < 0.5, "{}: {:?}", AGENTS[k].name, &a[i..i + 4]);
        }
        assert_eq!(hex("#fff"), Some(0xffffff));
        assert_eq!(hex("#1c2836"), Some(0x1c2836));
        assert_eq!(hex("none"), None);
        let mut r = kin_rand(7 | 1);
        let first = r();
        assert!((0. ..1.).contains(&first));
    }
}
