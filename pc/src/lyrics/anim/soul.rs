// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Soul (the user's word, 17 Dec: "a new lyrics style which uses soul background to show the lyrics"): the line in the
// place of the Soul background's word — each row of the line white-hot as it's reached (the user's word, 20 Dec: "for the
// entire line rather than every single word"; 21 Dec: not "both the lines ... at the same time"), light pouring from inside
// its letters, down and fanning out to the window's foot, as long as it's sung, the words sung settling back and dimming,
// their light too, behind the one being sung; as a row ends its light lets go of it and falls while the next one's comes.
// The light is the backdrop's (wgsl/scenes-word.wgsl: Soul Lyrics), there while timed words are on the stage (lyrics.rs:
// soul_in). Here: the line, and for each of its rows what its letters' feet pour, column by column, and its glow, both
// read from the font's own picture of them — made once a line, small, and the light itself is as sharp as the window.
use super::*;
use crate::gfx;
use crate::lyrics::timing::LEAD;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The backdrop's scene for it.
pub const SCENE: &str = "Soul Lyrics";
const LEVELS: usize = 12; // (how many rows a word's light has, and how deep the last is: the scene's LV and DEEP)
const TILL: usize = LEVELS + 1; // (the picture's row with when each column's word is sung: the scene's TILL)
const DEEP: f32 = 0.6;
const DOTS: usize = 11; // (each word's numbers: the picture's dots for them, the scene's DOTS)
const GLOW: usize = LEVELS + 3; // (the rows the glows begin at: the scene's GLOW)
const ROOM: usize = 17; // (dots round a word its glow reaches)
const GO: f64 = 0.25; // (a line's letters are gone this long after they begin to go)
const FALL: f64 = 1.3; // (a line's light is gone this long after it ends: the scene's)
const MOST: usize = 12; // (rows of words lit at once, the last ones: a line's few and the one's before still falling)

#[derive(Default)]
pub struct St {
    lines: Lines<X>,
    hz: Option<f32>, // (where the haze is: eased after the singer)
}

/// A line's own: how long it waits for the one before to be gone; where each word is, in what window (its size, its
/// pixels a point), how large they are, right to left or not, and what each pours.
#[derive(Default)]
pub struct X {
    wait: f32,
    laid: Vec<Pos2>,
    win: (eframe::egui::Vec2, f32),
    px: f32,
    rtl: bool,
    pours: Vec<Arc<Pour>>, // (one a row)
    rows: Vec<std::ops::Range<usize>>, // (its words: each row's)
    span: Vec<(f64, f64)>, // (each word's row: from its first word's start to its last one's end)
}

/// What a word's letters pour: LEVELS rows of `w` numbers from x[0] to x[1], softer row by row; where its ink is; its
/// baseline, its letters' middle, and where the rows under it end (None: none); for each column, when its word's sung, in
/// ms after the row's first word begins (65535: never). And its glow, `gw` dots wide: its letters
/// softened, near and wide, as Soul's are; where it lies: left, right, top, and a dot's height. All in the window's shares.
#[derive(Clone)]
struct Pour {
    w: usize,
    rows: Vec<u8>,
    x: [f32; 2],
    ink: [f32; 2],
    base: f32,
    mid: f32,
    under: Option<f32>,
    till: Vec<u16>,
    gw: usize,
    glow: Vec<[u8; 2]>,
    lies: [f32; 4],
}

/// A row of a line's words with a light of its own: what it pours, when the row is sung (from its first word's start to
/// its last one's end), when its letters are gone, whether it's read right to left.
#[derive(Clone)]
struct Word {
    p: Arc<Pour>,
    on: f64,
    off: f64,
    dark: f64,
    rtl: bool,
}

/// The light on the backdrop: whose lyrics', its words, their picture, where the haze is.
struct Light {
    key: usize,
    words: Vec<Word>,
    pic: Arc<gfx::Pic>,
    hz: f32,
}
static LIGHT: Mutex<Option<Light>> = Mutex::new(None);
static IDS: AtomicU64 = AtomicU64::new((6 << 56) + 1); // (after Soul's own word's: word.rs)

static REST: Mutex<(f32, f64)> = Mutex::new((0., 0.)); // (how settled the light is, as last drawn, and when)

/// The backdrop's frame (screen.rs): the light of the words on the stage (`key`: whose) at song time `t`. `rest`: how
/// far it settles, eased there by the app's clock `now` — 0 playing, 1 paused (none, nor its glow). true: still
/// settling, to be drawn again.
pub fn frame(key: usize, t: f64, rest: f32, now: f64, pic: &mut Option<Arc<gfx::Pic>>, g: &mut gfx::Globals) -> bool {
    let mut r = REST.lock().unwrap_or_else(|e| e.into_inner());
    let dt = (now - r.1).clamp(0., 0.1) as f32;
    r.1 = now;
    r.0 += (rest - r.0) * (1. - (-dt / 0.3).exp());
    if (r.0 - rest).abs() < 0.004 {
        r.0 = rest;
    }
    let l = LIGHT.lock().unwrap_or_else(|e| e.into_inner());
    let l = l.as_ref().filter(|l| l.key == key);
    let (from, n) = l.map_or((0, 0), |l| lit(&l.words, t));
    let mut k = 0f64; // (how much of it there is: the haze with it)
    if let Some(l) = l {
        *pic = Some(l.pic.clone());
        g.pic = 1.;
        k = l.words[from..from + n].iter().map(|w| ((t - w.on) / 0.3).min((w.off + FALL - t) / FALL).clamp(0., 1.)).fold(0., f64::max);
        k *= (1. - r.0) as f64; // (paused: the haze settles with the light)
    }
    // (how settled: c1.w's fraction — the rows lit are whole)
    (g.c0[3], g.c1[3], g.c2[3], g.ink[3]) = (t as f32, (from * 16 + n) as f32 + r.0 * 0.99, l.map_or(0., |l| l.hz), (0.6 + 0.4 * k * k * (3. - 2. * k)) as f32);
    r.0 != rest
}

/// Which picture its light is now, where its haze, how settled: another one, and a still backdrop is drawn again
/// (lyrics.rs).
pub fn is() -> (u64, f32, f32) {
    let r = REST.lock().unwrap_or_else(|e| e.into_inner()).0;
    LIGHT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or((0, 0., r), |l| (l.pic.id, l.hz, r))
}

// the rows of words lit at `t`: the first, and how many (none further back than the last MOST)
fn lit(words: &[Word], t: f64) -> (usize, usize) {
    let on = |w: &Word| t >= w.on && t < w.off + FALL;
    let Some(last) = words.iter().rposition(on) else { return (0, 0) };
    let from = words.iter().position(on).unwrap_or(last).max((last + 1).saturating_sub(MOST));
    (from, last + 1 - from)
}

pub fn draw(st: &mut St, fx: &Fx, key: usize, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, true, GO);
    let Lines { cur, old } = &mut st.lines;
    let Some(c) = cur else { return };
    if fx.fresh {
        c.x.wait = if old.as_ref().is_some_and(|o| going(fx, o) < 1.) { 0.12 } else { 0. };
    }
    let made = lay(fx, c, said);
    for ln in old.iter().chain(Some(&*c)) {
        show(fx, ink, ln);
    }
    // (the haze glides to the line being sung)
    let at = (!c.x.pours.is_empty()).then(|| c.x.pours.iter().map(|p| across(fx.s, (p.ink[0] + p.ink[1]) * 0.5)).sum::<f32>() / c.x.pours.len() as f32);
    let hz = match (st.hz, at) {
        (Some(h), Some(a)) => h + (a - h) * fx.k(0.06),
        (h, a) => h.or(a).unwrap_or(0.),
    };
    st.hz = Some(hz);
    let mut l = LIGHT.lock().unwrap_or_else(|e| e.into_inner());
    let mine = l.as_ref().is_some_and(|l| l.key == key);
    if made || fx.fresh || !mine {
        // (the lines' before too, what of their light still falls: let go of as this one came, if not before)
        let was = l.take().filter(|_| mine && fx.fresh).map_or(vec![], |l| l.words);
        let mut words: Vec<Word> = was.into_iter().map(|w| Word { off: w.off.min(c.t), dark: w.dark.min(c.t + GO), ..w }).filter(|w| w.on <= c.t && w.off + FALL > c.t).collect();
        let dark = (goes(fx, c) + GO).min(16_000.); // (no line after it: never — as the picture can say it)
        if c.d.rest {
            // (a gap's dots light one after another, as a countdown to the next line: each its own light)
            for (i, p) in c.x.pours.iter().enumerate() {
                let (a, b) = c.tt(i);
                if a.is_finite() {
                    words.push(Word { p: p.clone(), on: a, off: b.max(a + 0.12), dark, rtl: c.x.rtl });
                }
            }
        } else if let Some((on, off)) = span(&c.d.times) {
            // (only the row being sung pours: each lit as its first word is sung, letting go of its light as its last one
            // is — it falls from behind the singer)
            let row = |r: &std::ops::Range<usize>| c.x.span.get(r.start).copied().filter(|s| s.0.is_finite()).unwrap_or((on, off));
            words.extend(c.x.pours.iter().zip(&c.x.rows).map(|(p, r)| { let (on, off) = row(r); Word { p: p.clone(), on, off, dark, rtl: c.x.rtl } }));
        }
        *l = Some(Light { key, pic: Arc::new(picture(&words)), words, hz });
    } else if let Some(l) = l.as_mut() {
        l.hz = hz;
    }
}

/// When a line's light is on: from its first word's start to its last one's end (none: no times).
fn span(times: &[(f64, f64)]) -> Option<(f64, f64)> {
    let on = times.iter().map(|t| t.0).filter(|t| t.is_finite()).fold(f64::INFINITY, f64::min);
    let off = times.iter().map(|t| t.1).filter(|t| t.is_finite()).fold(on, f64::max);
    on.is_finite().then_some((on, off.max(on + 0.12)))
}

// a share of the window's width, in the light's own measure (the scene's px)
fn across(s: &Stage, x: f32) -> f32 {
    let a = s.win.x / s.win.y;
    (x - 0.5) * a / (a / (1080. / 810.)).max(1.)
}

/// The line laid out: in the window's middle where the stage has the room, as Soul's word is, and a little above the
/// stage's. true: anew, its light to be made again.
fn lay(fx: &Fx, ln: &mut Ln<X>, said: &mut String) -> bool {
    let s = fx.s;
    let (c, mid) = (s.win.x * 0.5, s.room.center().x);
    let c = if (c - mid).abs() < 0.12 * s.win.x { c } else { mid };
    let w = 2. * (c - s.room.left()).min(s.room.right() - c).min(750.);
    let (gap, w100) = (fx.gap(), widths100(s, ln, false, false));
    let of = |w: f32, max: f32| flow(s, ln, gap, &w100, c - w * 0.5, w, max, 0.5 * s.room.height(), false, false, 0.5);
    let mut f = of(w, most(s, 0.15, 150., 0.095, 80.));
    if f.rows > 1 {
        f = of(even(&w100, gap, f.px, f.rows, w), f.px);
    }
    let up = (0.11 * s.room.height()).min(f.cur.top() - s.room.top()).max(0.);
    let at: Vec<Pos2> = f.at.iter().map(|p| *p - vec2(0., up)).collect();
    *said = format!("NFF: {} words in {} rows, {:.0} px", at.len(), f.rows, f.px);
    let win = (s.win, s.p.ctx().pixels_per_point());
    let new = ln.x.laid != at || ln.x.px != f.px || ln.x.win != win;
    if new {
        let foot = f.cur.bottom() - up;
        // (a row's words pour as one: its letters side by side; a gap's dots each their own)
        // (a row's words: those beside each other, the accent's bigger letters with them)
        let mid = |i: usize| f.bx[i].center().y;
        let sp: Vec<_> = (0..at.len()).map(|i| span(&(0..at.len()).filter(|&j| (mid(j) - mid(i)).abs() < 0.5 * f.bx[i].height()).map(|j| ln.tt(j)).collect::<Vec<_>>()).unwrap_or((f64::INFINITY, f64::INFINITY))).collect();
        let rows = (0..at.len()).collect::<Vec<_>>();
        let rest = ln.d.rest;
        (ln.x.pours, ln.x.rows) = rows.chunk_by(|a, b| !rest && (f.bx[*a].bottom() - f.bx[*b].bottom()).abs() < 1.).filter_map(|r| {
            let ws: Vec<_> = r.iter().map(|&i| (ln.face(s, i, f.px, false).galley(&s.p), at[i])).collect();
            // (when each word's sung, after its row begins: a gap's dots never settle so)
            let ends: Vec<f64> = r.iter().map(|&i| if rest { f64::INFINITY } else { ln.tt(i).1 - sp[r[0]].0 }).collect();
            pour(s, &ws, &ends, f.px, (f.bx[r[0]].bottom() - f.cur.bottom()).abs() > 1., foot).map(|p| (Arc::new(p), r[0]..r[r.len() - 1] + 1))
        }).unzip();
        ln.x.span = sp;
    }
    (ln.x.laid, ln.x.win, ln.x.px, ln.x.rtl) = (at, win, f.px, f.rtl);
    new
}

// the narrowest box as many rows still fit: they come out about as long as each other, no word left over by itself
fn even(w100: &[f32], gap: f32, px: f32, rows: usize, w: f32) -> f32 {
    let takes = |w: f32| {
        let (mut n, mut x) = (1, -gap * px);
        for a in w100.iter().map(|a| a * px / 100.) {
            x += gap * px + a;
            if x > w {
                (n, x) = (n + 1, a);
            }
        }
        n
    };
    let (mut lo, mut hi) = (w100.iter().fold(0f32, |a, b| a.max(*b)) * px / 100., w);
    for _ in 0..12 {
        let m = (lo + hi) * 0.5;
        (lo, hi) = if takes(m) <= rows { (lo, m) } else { (m, hi) };
    }
    hi + 0.5
}

/// When a line begins to go: as its last word is sung, to be out of the next one's way as that comes; sung right up to
/// it, as that comes.
fn goes(fx: &Fx, ln: &Ln<X>) -> f64 {
    let next = fx.lines.get(ln.idx + 1).map_or(f64::INFINITY, |l| l.t - LEAD);
    ln.d.times.last().map_or(next, |t| (t.1 + 0.1).max(next - GO)).min(next)
}

/// How far it's gone, 0…1.
fn going(fx: &Fx, ln: &Ln<X>) -> f32 {
    ((ln.t - goes(fx, ln)).max(0.) / GO) as f32 + ln.lp(fx.now, GO as f32)
}

/// The line's words: coming in one after another, dim till their row is sung, then the row white-hot together (the word being
/// sung a little brighter), calm after it; and as the line goes they run down into their light.
fn show(fx: &Fx, ink: &mut Ink, ln: &Ln<X>) {
    let u = going(fx, ln);
    if u >= 1. {
        return;
    }
    let th = fx.s.th;
    let apart = (0.2 / ln.x.laid.len().max(1) as f32).min(0.025); // (a long line's words in as soon as a short one's)
    let row = places(&ln.x.laid);
    for (i, at) in ln.x.laid.iter().enumerate() {
        // (lit along its row in the light's own 0.3 s, word after word as the light behind runs; a gap's dots: each as
        // it's sung, and calm after it)
        let (on, off) = ln.x.span.get(i).copied().unwrap_or((f64::INFINITY, f64::INFINITY));
        let (prog, off) = if ln.d.rest { (ln.p(i), ln.tt(i).1) } else { (lights(ln.t - on, row[i]), off) };
        let g = ln.face(fx.s, i, ln.x.px, false).galley(&fx.s.p);
        let e = bez(0.16, 1., 0.3, 1., (ln.since(fx.now) - ln.x.wait - i as f32 * apart) / 0.4);
        // (the word being sung white-hot; the ones sung settle back behind it, so the eye knows where the singer is, and a
        // row sung recedes further)
        let (a, b) = ln.turns(i, 0.4, EASE);
        let back = if ln.d.rest { 0. } else { ln.after(ln.tt(i).1, 0.9, EASE) };
        let hot = mix(mix(th.ink, Color32::WHITE, 0.5 + 0.45 * (a - b)), fade(th.ink, 0.42), back);
        let lit = mix(mix(hot, fade(th.ink, if ln.d.rest { 0.62 } else { 0.22 }), ln.after(off, 1.1, EASE)), th.a, u);
        let dim = crate::lyrics::stage::come(crate::fonts::to_come(lit, fade(th.ink, 0.3), 0.3)); // (the words to come as Customize › Lyrics has them)
        let m = |q: Pos2| pos2(q.x, at.y + (q.y - at.y) * (1. + 0.5 * u * u) + (1. - e) * 0.1 * ln.x.px);
        word(ink, &g, *at, &m, ln.x.px, Lit { prog, lit, dim, rtl: ln.x.rtl }, 0., None, e * (1. - u) * (1. - u), Color32::TRANSPARENT);
    }
}

/// Each word's place in its row, and how many are in it.
fn places(at: &[Pos2]) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(at.len());
    for r in (0..at.len()).collect::<Vec<_>>().chunk_by(|a, b| (at[*a].y - at[*b].y).abs() < 1.) {
        out.extend((0..r.len()).map(|i| (i, r.len())));
    }
    out
}

/// How far a word's letters are lit `dt` after its line begins, from its place in its row: in step with the light.
fn lights(dt: f64, (i, n): (usize, usize)) -> f32 {
    if dt.is_finite() { (dt / 0.3 * n as f64 - i as f64).clamp(0., 1.) as f32 } else { 0. }
}

// what a row of words' letters pour: their ink, from their middles down, summed column by column (a counter stays dark, its
// lower bowl lit), then softened for each depth as Soul's is, its brightest strand full; for each column when its word's
// sung (`ends`: each word's, after the row begins); and their glow (`em`: their size)
fn pour(s: &Stage, ws: &[(Arc<Galley>, Pos2)], ends: &[f64], em: f32, over: bool, foot: f32) -> Option<Pour> {
    let ppp = s.p.ctx().pixels_per_point();
    let (ww, wh) = (s.win.x * ppp, s.win.y * ppp);
    let unit = wh * (s.win.x / s.win.y / (1080. / 810.)).max(1.); // (a picture's height: the scene's measure)
    let quads: Vec<_> = ws.iter().flat_map(|(g, at)| glyph_quads(g, *at)).collect();
    let x0 = quads.iter().map(|q| q.0[0].0.x).fold(f32::INFINITY, f32::min) * ppp;
    let x1 = quads.iter().map(|q| q.0[1].0.x).fold(f32::NEG_INFINITY, f32::max) * ppp;
    let top = quads.iter().map(|q| q.0[0].0.y).fold(f32::INFINITY, f32::min) * ppp;
    let end = quads.iter().map(|q| q.0[2].0.y).fold(f32::NEG_INFINITY, f32::max) * ppp;
    let base = ws.first().map_or(0., |(g, at)| at.y + baseline(g)) * ppp;
    if !(x1 > x0 && base > top) {
        return None;
    }
    let mid = base - 0.5 * (base - top);
    let soft = |d: f32| (unit * (0.003 + 0.008 * d) + 0.5) / 2.; // (the strands' softness at depth d, in columns: one is 2 pixels)
    let pad = (3. * soft(DEEP)).ceil() as usize + 1;
    let n = ((x1 - x0) / 2.).ceil() as usize + 2 * pad + 1;
    let mut col = vec![0f32; n];
    let dot = (em * ppp / 18.).round().max(1.); // (the glow's, in pixels: a soft thing needs few)
    let (gw, gh) = (((x1 - x0) / dot).ceil() as usize + 2 * ROOM, ((end - top) / dot).ceil() as usize + 2 * ROOM);
    let mut mask = vec![0f32; gw * gh];
    s.p.ctx().fonts_mut(|f| {
        let img = f.atlas();
        for (c, _) in &quads {
            let (a, b) = (c[0], c[2]); // (its top left and bottom right: on the screen, in the font's picture)
            for v in a.1.y as usize..(b.1.y as usize).min(img.size[1]) {
                let y = a.0.y * ppp + (v as f32 - a.1.y) + 0.5;
                let u = ((y - mid) / (base - mid)).clamp(0., 1.);
                let k = u * u * (3. - 2. * u);
                let row = ((y - top) / dot) as usize + ROOM;
                for h in a.1.x as usize..(b.1.x as usize).min(img.size[0]) {
                    let x = (a.0.x * ppp + (h as f32 - a.1.x) + 0.5 - x0).max(0.);
                    let ink = img.pixels[v * img.size[0] + h].a() as f32 / 255.;
                    if let Some(c) = col.get_mut((x / 2.) as usize + pad) {
                        *c += ink * k;
                    }
                    if let Some(m) = mask.get_mut(row * gw + (x / dot) as usize + ROOM) {
                        *m += ink / (dot * dot);
                    }
                }
            }
        }
    });
    let mut rows = Vec::with_capacity(n * LEVELS);
    for l in 0..LEVELS {
        let r = soft(DEEP * l as f32 / (LEVELS - 1) as f32);
        let reach = (3. * r).ceil() as i32;
        let ks: Vec<f32> = (-reach..=reach).map(|k| (-0.5 * (k as f32 / r).powi(2)).exp()).collect();
        let row: Vec<f32> = (0..n as i32).map(|x| ks.iter().zip(-reach..).map(|(k, d)| k * col.get((x + d) as usize).copied().unwrap_or(0.)).sum()).collect();
        let most = row.iter().fold(1e-3f32, |a, b| a.max(*b));
        rows.extend(row.iter().map(|v| (v / most * 255. + 0.5) as u8));
    }
    // (each column its nearest word's)
    let ext: Vec<_> = ws.iter().zip(ends).map(|((g, at), e)| {
        let q = glyph_quads(g, *at);
        (q.iter().map(|q| q.0[0].0.x).fold(f32::INFINITY, f32::min) * ppp, q.iter().map(|q| q.0[1].0.x).fold(f32::NEG_INFINITY, f32::max) * ppp, *e)
    }).collect();
    let till = (0..n).map(|j| {
        let x = x0 + 2. * (j as f32 - pad as f32) + 1.;
        let far = |e: &(f32, f32, f64)| (e.0 - x).max(x - e.1).max(0.);
        ext.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map_or(65535, |e| (e.2 * 1000.).round().clamp(0., 65535.) as u16)
    }).collect();
    let soft = |r| crate::word::blurred(&mask, gw, gh, (ROOM, ROOM, gw - ROOM, gh - ROOM), r);
    let glow = soft(1).iter().zip(soft(5)).map(|(a, b)| [*a, b].map(|v| (v.min(1.) * 255. + 0.5) as u8)).collect();
    let left = x0 - dot * ROOM as f32;
    Some(Pour {
        w: n,
        rows,
        x: [x0 - 2. * pad as f32, x0 + 2. * (n - pad) as f32].map(|x| x / ww),
        ink: [x0 / ww, x1 / ww],
        base: base / wh,
        mid: mid / wh,
        under: over.then_some(foot * ppp / wh),
        till,
        gw,
        glow,
        lies: [left / ww, (left + dot * gw as f32) / ww, (top - dot * ROOM as f32) / wh, dot / wh],
    })
}

// the light's picture: its first row each word's numbers (DOTS dots a word), the rows under it what they pour, then their
// glows, both side by side
fn picture(words: &[Word]) -> gfx::Pic {
    let wide = |f: fn(&Pour) -> usize| words.iter().map(|w| f(&w.p) + 2).sum::<usize>();
    let tall = words.iter().map(|w| w.p.glow.len() / w.p.gw).max().unwrap_or(0);
    // (no wider than a graphics card takes: a word past that, in a line longer than any sung, has no light)
    let (w, h) = (wide(|p| p.w).max(wide(|p| p.gw)).max(words.len() * DOTS).clamp(1, 8192), GLOW + tall + 2);
    let mut rgba = vec![0u8; w * h * 4];
    let (mut x, mut gx) = (0, 0);
    for (k, Word { p, on, off, dark, rtl }) in words.iter().enumerate().take(w / DOTS) {
        if x.max(gx) + p.w.max(p.gw) > w {
            break;
        }
        let pair = |a: u16, b: u16| { let (a, b) = (a.to_be_bytes(), b.to_be_bytes()); [a[0], a[1], b[0], b[1]] };
        let n = |v: f32| ((v + 0.5) * 0.5 * 65535.).round().clamp(0., 65535.) as u16; // (a share of the window, from half of it before to half after)
        let sh = |a, b| pair(n(a), n(b));
        let ms = |t: f64| { let b = ((t * 1000.).round().clamp(0., 16_777_215.) as u32).to_be_bytes(); [b[1], b[2], b[3], 255] };
        let own = ((k * 7 % 61) * 2 + *rtl as usize) as u16; // (its own number, odd: read right to left)
        let [l, r, top, dot] = p.lies;
        let nums: [[u8; 4]; DOTS] = [
            pair(x as u16, p.w as u16), sh(p.x[0], p.x[1]), sh(p.base, p.mid), sh(p.ink[0], p.ink[1]), ms(*on), ms(*off),
            pair(p.under.map_or(0, n), own), pair(gx as u16, p.gw as u16), sh(l, r), sh(top, top + dot * tall as f32), ms(*dark),
        ];
        rgba[k * DOTS * 4..][..DOTS * 4].copy_from_slice(nums.as_flattened());
        for (l, row) in p.rows.chunks_exact(p.w).enumerate() {
            for (j, v) in row.iter().enumerate() {
                rgba[((l + 1) * w + x + j) * 4] = *v;
            }
        }
        for (j, v) in p.till.iter().enumerate() {
            rgba[(TILL * w + x + j) * 4 + 2..][..2].copy_from_slice(&v.to_be_bytes());
        }
        for (l, row) in p.glow.chunks_exact(p.gw).enumerate() {
            for (j, v) in row.iter().enumerate() {
                rgba[((GLOW + l) * w + gx + j) * 4..][..2].copy_from_slice(v);
            }
        }
        (x, gx) = (x + p.w + 2, gx + p.gw + 2);
    }
    gfx::Pic { id: IDS.fetch_add(1, Relaxed), w: w as u32, h: h as u32, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_lit_are_the_ones_sung_and_just_sung() {
        let p = Arc::new(Pour { w: 1, rows: vec![], x: [0.; 2], ink: [0.; 2], base: 0., mid: 0., under: None, till: vec![], gw: 1, glow: vec![], lies: [0.; 4] });
        let of = |t: &[(f64, f64)]| t.iter().map(|t| Word { p: p.clone(), on: t.0, off: t.1, dark: 99., rtl: false }).collect::<Vec<_>>();
        let t = of(&[(1., 2.), (2., 2.5), (2.5, 4.), (9., 10.)]);
        assert_eq!(lit(&t, 0.5), (0, 0));
        assert_eq!(lit(&t, 1.), (0, 1));
        assert_eq!(lit(&t, 3.), (0, 3), "the first one's light still falling");
        assert_eq!(lit(&t, 4.5), (2, 1));
        assert_eq!(lit(&t, 7.), (0, 0));
        let fast = of(&(0..20).map(|k| (k as f64 * 0.1, k as f64 * 0.1 + 0.1)).collect::<Vec<_>>());
        assert_eq!(lit(&fast, 1.55), (4, 12), "twelve at most, the last ones");
    }

    #[test]
    fn each_row_is_lit_from_its_own_words() {
        assert_eq!(span(&[(2., 2.5), (2.5, 3.), (3.1, 4.)]), Some((2., 4.)), "from its first word to its last");
        assert_eq!(span(&[(5., 5.)]), Some((5., 5.12)));
        assert_eq!(span(&[(f64::INFINITY, f64::INFINITY)]), None, "no times: no light");
        // (two rows of a line, each from its own words, and the next line's one: the row not reached is dark; a row sung
        // lets go of its light, falling while the next one's comes)
        let times = [(1., 1.5), (1.5, 2.), (2., 2.5), (2.5, 3.), (3., 3.5), (3.5, 4.)];
        let (a, b) = (span(&times[..3]).unwrap(), span(&times[3..]).unwrap());
        assert_eq!((a, b), ((1., 2.5), (2.5, 4.)));
        let p = Arc::new(Pour { w: 1, rows: vec![], x: [0.; 2], ink: [0.; 2], base: 0., mid: 0., under: None, till: vec![], gw: 1, glow: vec![], lies: [0.; 4] });
        let w = |(on, off)| Word { p: p.clone(), on, off, dark: 99., rtl: false };
        let t = [w(a), w(b), w((4.2, 6.))];
        assert_eq!(lit(&t, 1.5), (0, 1), "the first row only: the second not reached");
        assert_eq!(lit(&t, 3.), (0, 2), "the second row, the first's light still falling");
        assert_eq!(lit(&t, 4.5), (1, 2), "the first row's light gone, the second's falling as the next one's comes");
        assert_eq!(lit(&t, 5.5), (2, 1));
    }

    #[test]
    fn letters_light_along_the_row_with_the_light() {
        let at = [pos2(0., 10.), pos2(50., 10.), pos2(0., 40.)];
        assert_eq!(places(&at), vec![(0, 2), (1, 2), (0, 1)]);
        assert_eq!(lights(0.15, (0, 2)), 1., "the first word lit by the light's middle");
        assert_eq!(lights(0.15, (1, 2)), 0., "the second just beginning");
        assert_eq!(lights(0.3, (1, 2)), 1., "all of it lit in the light's 0.3 s");
        assert_eq!(lights(f64::INFINITY, (0, 1)), 0., "no times: dark");
        assert_eq!(lights(-1., (0, 1)), 0.);
    }

    #[test]
    fn rows_come_out_even() {
        // (four words, two rows: two and two, never three and one — and a word as wide as the box is left to it)
        let w = even(&[300., 250., 320., 250.], 0.2, 100., 2, 1000.);
        assert!((590. ..592.).contains(&w), "{w}");
        assert!((900. ..901.).contains(&even(&[900.], 0.2, 100., 1, 1000.)));
    }

    #[test]
    fn a_words_numbers_come_back_as_the_scene_reads_them() {
        let p = Arc::new(Pour { w: 3, rows: (0..3 * LEVELS as u8).collect(), x: [0.1, 0.4], ink: [0.12, 0.38], base: 0.42, mid: 0.4, under: Some(0.6), till: vec![1000, 65535, 7], gw: 2, glow: vec![[7, 9]; 6], lies: [0.05, 0.45, 0.3, 0.01] });
        let pic = picture(&[Word { p: p.clone(), on: 1.5, off: 2.25, dark: 4., rtl: false }, Word { p, on: 3600.001, off: 3601., dark: 16_000., rtl: true }]);
        assert_eq!((pic.w, pic.h), (2 * DOTS as u32, (GLOW + 3 + 2) as u32));
        let two = |k: usize, j: usize| { let a = &pic.rgba[(k * DOTS + j) * 4..]; [a[0] as f32 * 256. + a[1] as f32, a[2] as f32 * 256. + a[3] as f32] };
        let share = |v: f32| v / 65535. * 2. - 0.5;
        assert!((share(two(0, 1)[1]) - 0.4).abs() < 1e-4 && (share(two(1, 2)[0]) - 0.42).abs() < 1e-4 && (share(two(0, 6)[0]) - 0.6).abs() < 1e-4);
        let secs = |k: usize, j: usize| { let a = &pic.rgba[(k * DOTS + j) * 4..]; (a[0] as f32 * 65536. + a[1] as f32 * 256. + a[2] as f32) / 1000. };
        assert_eq!((secs(0, 4), secs(0, 5), secs(1, 4), secs(0, 10), secs(1, 10)), (1.5, 2.25, 3600.001, 4., 16_000.));
        assert_eq!((two(0, 6)[1] % 2., two(1, 6)[1] % 2.), (0., 1.), "odd: read right to left");
        assert_eq!((two(1, 0), pic.rgba[(2 * DOTS + 5) * 4]), ([5., 3.], 0), "its light after the first one's");
        assert_eq!((two(1, 7), &pic.rgba[(GLOW * 2 * DOTS + 4) * 4..][..2]), ([4., 2.], &[7u8, 9][..]), "its glow too");
        assert!((share(two(1, 9)[1]) - 0.33).abs() < 1e-4, "three dots tall");
        let till = |j: usize| { let a = &pic.rgba[(TILL * pic.w as usize + j) * 4..]; a[2] as u32 * 256 + a[3] as u32 };
        assert_eq!((till(0), till(1), till(2), till(5)), (1000, 65535, 7, 1000), "when each column's word is sung");
    }

    #[test]
    fn a_word_sung_keeps_no_light() {
        // (the scene itself: every light a word gives — its glow, its strands, its share of the wash — goes all the way
        // once it's sung, never a part of it kept)
        let src = include_str!("../../wgsl/scenes-word.wgsl");
        let scene = src.split("//# Soul Lyrics").nth(1).unwrap().split("\n//# ").next().unwrap();
        let uses: Vec<_> = scene.match_indices("settled(k,").map(|(i, _)| &scene[i.saturating_sub(8)..i]).collect();
        assert_eq!(uses.len(), 2, "the glow's and the pour's");
        assert!(uses.iter().all(|u| u.ends_with("(1. - ") || u.ends_with("= 1. - ")), "all of it let go, to nothing: {uses:?}");
        let pour = scene.split("let left = 1. - settled(").nth(1).unwrap();
        let under = pour.find("life *= left;").expect("the light's life under it");
        assert!(under < pour.find("let inside").unwrap() && under < pour.find("* life);").unwrap(), "the wash and the strands both under it");
        // (and it drains smoothly, in its letters' own 0.9 s from the word's end, to all of it)
        assert!(scene.contains("smoothstep(0., .9, g.c0.w - on - (a.z * 256. + a.w) / 1000.) * select(.25, .5, i == 0)"), "three looks weighing 1 in all: settled reaches 1");
    }
}
