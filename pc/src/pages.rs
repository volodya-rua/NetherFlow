// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The pages that take the whole window — the library and its lists (Liked songs, a playlist) — and what opens over any
// screen: a song's options (⋯) and the small box that asks for a name. Laid out to the page's own measurements (its
// .search.apage.lib dialog: a top line, a head with the sleeve and its record, a list of tiles or of songs).
use crate::model::Track;
use crate::screen::{cover, cover_at, Cx};
use crate::themes::look::{self, B};
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{icons, Act, App, Ask, Menu, View};
use eframe::egui::epaint::{Mesh, RectShape};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};
use std::f32::consts::TAU;

// a box filled from one colour at its top to another at its foot
pub(crate) fn vgrad(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    for (at, col) in [(r.left_top(), top), (r.right_top(), top), (r.right_bottom(), bottom), (r.left_bottom(), bottom)] {
        m.colored_vertex(at, col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

// a glow: a colour at the middle of an ellipse, nothing at its edge (the page's radial gradients)
pub(crate) fn glow(p: &egui::Painter, c: Pos2, rx: f32, ry: f32, col: Color32) {
    const N: u32 = 32;
    let mut m = Mesh::default();
    m.colored_vertex(c, col);
    for i in 0..N {
        let a = i as f32 / N as f32 * TAU;
        m.colored_vertex(c + vec2(a.cos() * rx, a.sin() * ry), Color32::TRANSPARENT);
    }
    for i in 0..N {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    p.add(Shape::mesh(m));
}

// a soft shadow under a rounded box
pub(crate) fn shadow(p: &egui::Painter, r: Rect, radius: f32, dy: f32, blur: f32, alpha: f32) {
    if crate::smooth::software() && blur > 12. {
        return; // (software graphics: no wide soft shadow — smooth::software)
    }
    p.add(RectShape::filled(r.translate(vec2(0., dy)), radius, Color32::from_black_alpha((alpha * 255.) as u8)).with_blur_width(blur));
}

// the page's .link: capitals, a short line under it that runs its whole width under the pointer (at: its left, its middle;
// the line 1 px off its box's foot, a third of it at rest, all of it over .5 s, cubic-bezier(.7, 0, .2, 1))
pub(crate) fn link(ui: &mut egui::Ui, p: &egui::Painter, id: &str, at: Pos2, words: &str, col: Color32) -> egui::Response {
    link_lit(ui, p, id, at, words, |_| col)
}

// a .link whose colour depends on whether it's lit (under the pointer, or the keys'): its line 1 px from its foot, 30 % of
// its width, all of it when lit — in .5 s, on the page's curve
pub(crate) fn link_lit(ui: &mut egui::Ui, p: &egui::Painter, id: &str, at: Pos2, words: &str, col: impl Fn(bool) -> Color32) -> egui::Response {
    let tw = lbl(words, Color32::WHITE).css_width(p);
    let r = ui::hit(ui, id, Rect::from_min_size(pos2(at.x, at.y - 14.4), vec2(tw, 28.8)), words);
    let lit = r.hovered() || r.has_focus();
    let grow = crate::screen::css(ui.ctx(), egui::Id::unique((id, "u")), lit, 0.5, (0.7, 0., 0.2, 1.)); // (back on the same curve, as a browser turns it)
    let col = col(lit);
    lbl(words, col).paint(p, at, Align2::LEFT_CENTER);
    p.hline(at.x..=at.x + tw * (0.3 + 0.7 * grow), at.y + 12.9, Stroke::new(1., col));
    r
}

/// The page's .link underline's easing, cubic-bezier(.7, 0, .2, 1).
pub(crate) fn link_ease(x: f32) -> f32 {
    crate::island::bez((0.7, 0., 0.2, 1.), x)
}

// the page's other curves: its plain "ease", and the springs that go a little past (.3, 1.6, .5, 1) (a row's step in,
// (.2, .9, .2, 1), is given to screen::css where the row is drawn)
pub(crate) fn ease(x: f32) -> f32 {
    crate::island::bez(crate::island::EASE, x)
}
pub(crate) fn spring(x: f32) -> f32 {
    crate::island::bez((0.3, 1.6, 0.5, 1.), x)
}

// the page's .pill: the mood's colour, its words in the page's colour, 500 (the page changes nothing under the pointer)
pub(crate) fn pill(p: &egui::Painter, th: &Th, r: Rect, words: &str) {
    lbl(words, look::pill(p, th, r)).w(500.).paint(p, r.center(), Align2::CENTER_CENTER);
}

// a menu's row under the pointer (`on`, 0…1): its band, the ink at 14 %; back, its icon's colour — the mood's
pub(crate) fn menu_row(p: &egui::Painter, th: &Th, r: Rect, on: f32) -> Color32 {
    look::band(p, th, r, 10., on);
    th.a
}

// a card's name, as the page's .album b: the italic face at 17 px, 1.15 a line, and the 0.33 px between letters that the
// page's body gives all its words
pub(crate) fn card_name(s: &str, col: Color32) -> ui::Txt<'_> {
    txt(s, 17., Fam::SerifI, col).ls(0.33 / 17.).lh(19.55)
}

/// The page's p.empty, from `at` (its list's left, where it starts) across `w`: its margins (12), 26 over and under its
/// words and 12 before them (12 px, the ink at 55 %, 19.2 a line); how tall it came out.
pub(crate) fn empty_note(p: &egui::Painter, th: &Th, at: Pos2, w: f32, words: &str) -> f32 {
    let g = txt(words, 12., Fam::Mono, th.ink(0.55)).ls(0.02).lh(19.2).wrap(w - 24.).galley(p);
    let gh = g.size().y.max(19.2);
    p.galley(pos2(at.x + 12., at.y + 12. + 26.), g, th.ink(0.55));
    12. + 26. + gh + 26. + 12.
}

/// What a page's rows get of its list's width: all of it, less the scroll bar's 10 while there's more than shows (a
/// browser's bar takes its room only then) — as the list came out the frame before.
pub(crate) fn rows_room(ctx: &egui::Context, key: &str, list: Rect) -> f32 {
    list.width() - if ctx.data(|d| d.get_temp::<bool>(egui::Id::unique((key, "scrolls")))).unwrap_or(true) { 10. } else { 0. }
}

/// A list's end, `content` tall: the wheel stops there; while there's more than shows, the page's thin bar says where
/// (4 wide in its 10, 14 in from the list's ends, the mood's colour at 45 %, all of it under the pointer or held) — its
/// thumb dragged, or its track pressed (settings::bar_drag).
pub(crate) fn scroll_bar(ui: &egui::Ui, p: &egui::Painter, th: &Th, key: &str, list: Rect, content: f32, scroll: &mut f32) {
    let ctx = ui.ctx();
    let most = (content - list.height() + 1.).max(0.);
    *scroll = scroll.clamp(0., most);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique((key, "scrolls")), most > 0.));
    if most > 0. {
        let track = list.height() - 28.;
        let len = (track * list.height() / content).max(24.);
        let strip = Rect::from_min_max(pos2(list.right() - 10., list.top() + 14.), pos2(list.right(), list.bottom() - 14.));
        let held = crate::settings::bar_drag(ui, egui::Id::unique((key, "bar")), strip, track - len, len, most, scroll);
        let bar = Rect::from_min_size(pos2(list.right() - 10., list.top() + 14. + (track - len) * *scroll / most), vec2(10., len));
        let lit = held || ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| bar.contains(at));
        p.rect_filled(bar.shrink(3.), 2., if lit { th.a } else { fade(th.a, 0.45) });
    }
}

/// When a page's rows were laid out afresh — it opened, or what they show (`sig`) changed: the page makes them anew
/// then, and they come in again (come_in) — set for this frame's rows.
pub(crate) fn rows_at(ctx: &egui::Context, key: &str, sig: u64, now: f64, opened: f64) {
    let id = egui::Id::unique((key, "rows-sig"));
    let t = match ctx.data(|d| d.get_temp::<(u64, f64)>(id)) {
        Some((s, t)) if s == sig => t.max(opened),
        Some(_) => now,
        None => opened,
    };
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        d.insert_temp(id, (sig, t));
        d.insert_temp(egui::Id::unique("rows-at"), (t, pass));
    });
}

/// When what's drawn next came, for come_in: a part of a page that came at its own time (Search's, more of them each time
/// an answer's in — find.rs).
pub(crate) fn rows_since(ctx: &egui::Context, came: f64) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("rows-at"), (came, pass)));
}

/// How far in something laid out afresh this frame (rows_at) has come — the page's fade, `secs` long after `delay` —
/// eased; 1 once it's in, and where nothing set a time this frame (another area's rows).
pub(crate) fn come_in(ctx: &egui::Context, now: f64, delay: f32, secs: f32) -> f32 {
    let Some((t0, pass)) = ctx.data(|d| d.get_temp::<(f64, u64)>(egui::Id::unique("rows-at"))).filter(|_| crate::cursor::motion()) else { return 1. }; // (less motion: in at once)
    if pass != ctx.cumulative_pass_nr() {
        return 1.;
    }
    let k = (((now - t0) as f32 - delay) / secs).clamp(0., 1.);
    if k < 1. {
        ctx.request_repaint();
    }
    ease(k)
}

/// When home was last shown (its parts come in from then: home_stage) — the app opened, a song left it; not a page
/// closed over it, which it was under all along; the intro over it, as it goes (it covers the app till then: at every
/// start, and each time it's played again — intro.rs). Kept every frame by over(), and by home_stage the frame it shows.
fn home_in(ctx: &egui::Context, home: bool, now: f64) -> f64 {
    let id = egui::Id::unique("home-in");
    let (was, t0) = ctx.data(|d| d.get_temp::<(bool, f64)>(id)).unwrap_or((false, now));
    let t0 = if home && (!was || crate::intro::covers()) { now } else { t0 };
    ctx.data_mut(|d| d.insert_temp(id, (home, t0)));
    t0
}

/// How long home has been coming in (since home_in's `t0`): the real time, but a thirtieth of a second a frame at most —
/// a slow frame never makes its parts jump (smooth.rs's clock, the same way; software graphics: its most).
fn home_clock(ctx: &egui::Context, t0: f64, now: f64) -> f32 {
    let id = egui::Id::unique("home-clock");
    let (k0, acc, last) = ctx.data(|d| d.get_temp::<(f64, f64, f64)>(id)).unwrap_or((t0, 0., now));
    let acc = if k0 == t0 { acc + (now - last).clamp(0., crate::smooth::most()) } else { 0. };
    ctx.data_mut(|d| d.insert_temp(id, (t0, acc, now)));
    acc as f32
}

/// Home's part `k` (top to bottom), `since` seconds after home came: how much of it is seen and how far under its place
/// it still is — one after another, 50 ms apart, each faded in and risen 28 px on a critically damped spring (no swing
/// past, at its place in about .45 s: motion.rs's settle), on whole pixels so its letters stay crisp, and exactly at its
/// place at the end; less motion: all faded in at once, .15 s
fn home_part(since: f32, k: f32, ppp: f32) -> (f32, f32) {
    if !crate::cursor::motion() {
        return (ease((since / 0.15).min(1.)), 0.);
    }
    let q = crate::motion::settle((since - 0.05 * k) as f64, crate::motion::SETTLE);
    (q, ((1. - q) * 28. * ppp).round() / ppp)
}

/// Home's lines by the hour (the user's 36): [working days, the weekend] × [early morning 5–8, morning 8–12, afternoon
/// 12–17, evening 17–21, night 21–24, late night 0–5] × three: the headline (in capitals on the page) and the line under it.
const HOME_LINES: [[[(&str, &str); 3]; 6]; 2] = [
    [
        [("Eyes half open", "Ears wide open."), ("Too early?", "Not for a good song."), ("Getting ready?", "Ready in three songs.")],
        [("Hands busy?", "Your ears are free."), ("To-do list", "Step one: a good song."), ("Same routine?", "Change the song.")],
        [("Yawning again?", "Time for something faster."), ("Short break?", "Long enough for a song."), ("Counting hours?", "Count songs instead.")],
        [("Long day?", "Sit down. Press play."), ("Shoes off", "Music on."), ("What’s cooking?", "Add music. Stir well.")],
        [("Slow songs now", "The day was fast enough."), ("One last song", "Okay, two."), ("Done for today?", "Now just listen.")],
        [("Still awake?", "Half the world is too."), ("Shh", "Quiet songs for loud thoughts."), ("Night shift?", "We’ll keep you company.")],
    ],
    [
        [("Up early?", "Your body forgot the weekend."), ("First one up", "Picks the music."), ("Soft start", "Loud weekend.")],
        [("Cleaning day?", "Louder songs, cleaner floors."), ("Shower concert", "Starring you."), ("No plans?", "Now you have one.")],
        [("Heavy lunch?", "Light songs."), ("Do nothing", "But do it loudly."), ("Afternoon nap?", "A soft song first.")],
        [("Staying in?", "Front row, no ticket."), ("Sing along", "Wrong words still count."), ("Dance a little", "Or a lot.")],
        [("Louder", "It’s the weekend."), ("Party at home", "Even if it’s just you."), ("Any requests?", "We’re taking them tonight.")],
        [("Home safe?", "Good. Now, something gentle."), ("Eyes closing?", "Slow songs, this way."), ("Last one up", "Picks the last song.")],
    ],
];

/// Which of them for a day (days since 1970-01-01, on this computer's clock) and its hour: (the weekend, the slot). The
/// weekend runs from Friday 17:00 to Sunday 17:00.
fn home_slot(days: i64, hour: u32) -> (usize, usize) {
    let weekend = matches!(((days + 4).rem_euclid(7), hour), (5, 17..) | (6, _) | (0, ..17)); // (0 Sunday … 6 Saturday: 1970-01-01 was a Thursday)
    (weekend as usize, match hour { 5..=7 => 0, 8..=11 => 1, 12..=16 => 2, 17..=20 => 3, 21..=23 => 4, _ => 5 })
}

// (a test's clock: --clock "day of the week (0 Sunday),hour[,pick of three]" — main.rs)
static CLOCK: std::sync::OnceLock<(i64, u32, Option<usize>)> = std::sync::OnceLock::new();
pub fn clock(v: Option<String>) {
    let n: Vec<u32> = v.unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if let [d, h, ref more @ ..] = n[..] {
        let _ = CLOCK.set((d as i64 + 3, h, more.first().map(|&p| p as usize % 3))); // (1970-01-04, day 3, a Sunday)
    }
}

/// Home's big lines coming in, letter by letter (the user's "find a better animation and a smooth one"): each letter
/// rises into its place 32 ms after the one before, out of a soft mask — seen only as it nears its place, no edge —, the
/// letters drawing together from wider apart as they come (the spacing easing in), each with a short trail under it
/// while it moves (its blur: a fine smear, settling as it slows). The first line on its long curve, 1.2 s a letter (as the
/// line's was); the second (`spring`) on a spring that swings a little past its place and settles, 1.1 s. Each letter is
/// the line's own pixels (one_letter), moved by whole pixels; back false once all are in place — then the line is drawn
/// whole, the very same pixels: no last twitch.
fn letters_in(p: &egui::Painter, t: &ui::Txt, at: Pos2, since: f32, spring: bool, ppp: f32) -> bool {
    let g = t.galley(p);
    let n = g.rows.iter().map(|r| r.glyphs.len()).sum::<usize>();
    let (step, dur) = if spring { (0.028, 1.1) } else { (0.032, 1.2) };
    if since >= step * n as f32 + dur {
        return false;
    }
    // (where a letter is on its way, `x` seconds in: 0 → 1; the spring's ζ .7, a .75 s swing — 4.6 % past at most)
    let go = |x: f32| -> f32 {
        let x = x.clamp(0., dur);
        if x >= dur {
            1.
        } else if spring {
            let (z, w) = (0.7f32, std::f32::consts::TAU / 0.75);
            let wd = w * (1. - z * z).sqrt();
            1. - (-z * w * x).exp() * ((wd * x).cos() + z * w / wd * (wd * x).sin())
        } else {
            crate::island::bez((0.16, 1., 0.3, 1.), x / dur)
        }
    };
    let rise = if spring { 0.55 } else { 0.8 } * t.size;
    let px = |v: f32| (v * ppp).round() / ppp; // (whole pixels: the letter's own pixels never resampled)
    let mut k = 0usize;
    for (ri, r) in g.rows.iter().enumerate() {
        for (j, gl) in r.glyphs.iter().enumerate() {
            let tl = since - step * k as f32;
            k += 1;
            if gl.chr.is_whitespace() || tl <= 0. {
                continue;
            }
            let Some(lg) = one_letter(&g, ri, j) else { continue };
            let x = r.pos.x + gl.pos.x; // (how far into the line: the spacing eased in from 14 % wider)
            // (the letter, and its trail: where it was over the last three sixtieths of a second, a copy every 1.5 px of
            // the way — a smear, no steps —, fainter the further back; none once it has all but stopped)
            let now = go(tl);
            let m = ((now - go(tl - 3. / 60.)).abs() * rise.hypot(0.14 * x) / 1.5).floor().min(16.) as usize;
            for s in (0..=m).rev() {
                let lag = if s == 0 { 0. } else { 3. * s as f32 / m as f32 };
                let q = if s == 0 { now } else { go(tl - lag / 60.) };
                let a = if s == 0 { 1. } else { 0.55 * (-0.65 * lag).exp() * 3. / m as f32 };
                let left = 1. - q;
                let seen = (1. - (left / 0.85).min(1.)).powf(1.6) * a; // (the soft mask: clear below, whole at its place)
                if seen < 0.004 {
                    continue;
                }
                let pos = at + vec2(px(left * x * 0.14), px(left * rise));
                let mut pl = p.clone();
                pl.multiply_opacity(seen.min(1.));
                crate::themes::shadow(t, &pl, pos, &lg); // (as Txt::paint draws the line: a theme's shadow, Redline's lean)
                if !crate::themes::skew(t, &pl, pos, &lg) {
                    pl.galley(pos, lg.clone(), t.col);
                }
            }
        }
    }
    p.ctx().request_repaint();
    true
}

/// Letter `j` of row `ri` of the line `g` alone: the line's own galley with only that letter's pixels left in it — where,
/// and as, the whole line has them (its place to the fraction of a pixel kept), so a letter at its place is the line's own
fn one_letter(g: &std::sync::Arc<egui::Galley>, ri: usize, j: usize) -> Option<std::sync::Arc<egui::Galley>> {
    let pr = g.rows.get(ri)?;
    let row = &pr.row;
    let v0 = row.glyphs.get(j)?.first_vertex as usize;
    let v1 = row.glyphs.get(j + 1).map_or(row.visuals.glyph_vertex_range.end, |n| n.first_vertex as usize);
    if v1 <= v0 || v1 > row.visuals.mesh.vertices.len() {
        return None;
    }
    let src = &row.visuals.mesh;
    let mut mesh = Mesh::with_texture(src.texture_id);
    mesh.vertices.extend_from_slice(&src.vertices[v0..v1]);
    mesh.indices.extend(src.indices.iter().filter(|&&i| (v0..v1).contains(&(i as usize))).map(|&i| i - v0 as u32));
    let mut one = (**row).clone();
    let mut gj = row.glyphs[j];
    gj.first_vertex = 0;
    one.glyphs = vec![gj];
    one.visuals.mesh_bounds = mesh.calc_bounds();
    (one.visuals.glyph_index_start, one.visuals.glyph_vertex_range) = (0, 0..mesh.vertices.len());
    one.visuals.mesh = mesh;
    let mut lg = (**g).clone();
    lg.rows = vec![egui::epaint::text::PlacedRow { row: std::sync::Arc::new(one), ..pr.clone() }];
    Some(std::sync::Arc::new(lg))
}

/// Home's Search: a line under its words (the user's pick, 14 Dec: "the one with just a line below"), or none (a
/// picture without it: --search-look none — main.rs).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SearchLook {
    Line,
    None,
}
static SEARCH_LOOK: std::sync::OnceLock<SearchLook> = std::sync::OnceLock::new();
pub fn search_look_flag(v: Option<String>) {
    let _ = SEARCH_LOOK.set(match v.as_deref() {
        Some("none") => SearchLook::None,
        _ => SearchLook::Line,
    });
}
fn search_look() -> SearchLook {
    *SEARCH_LOOK.get().unwrap_or(&SearchLook::Line)
}

/// Whether the pointer is over an open panel (Settings and the mood menu, the Equalizer, Listen together, casting, Sync,
/// the queue): each takes the presses under it as one widget, whose rect egui keeps from the last pass — so home's rows
/// under one don't take its wheel too.
pub(crate) fn over_panel(ctx: &egui::Context) -> bool {
    let Some(at) = ctx.input(|i| i.pointer.hover_pos()) else { return false };
    ["settings-panel", "eq-panel", "together-panel", "cast-panel", "sync-panel", "queue-panel", "sounds"]
        .iter()
        .any(|k| ctx.read_response(egui::Id::unique(k)).is_some_and(|r| r.rect.contains(at)))
}

/// What home's Search offers to look for, one after another, 3.5 s each.
pub(crate) const TRY: [&str; 6] = ["Search any song", "An artist you love", "That song stuck in your head", "Something for a rainy night", "An album, a word, a feeling", "The song from last summer"];

// (which open of the app this is: counted in the store as it starts — main.rs —; a test's own: --opens n)
static OPENS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
pub fn opens_flag(v: Option<String>) {
    if let Some(n) = v.and_then(|v| v.trim().parse().ok()) {
        let _ = OPENS.set(n);
    }
}

/// The app opened: one more in its store (netherflow.opens).
pub fn opened(store: &mut crate::store::Store) {
    let n = store.json("netherflow.opens").as_u64().unwrap_or(0) + 1;
    store.set("netherflow.opens", n);
    let _ = OPENS.set(n);
}

/// Home's hint — "Press / to search | F for full screen" — on the app's first ten opens, then never (the user's word).
fn hint_shown() -> bool {
    !cfg!(target_os = "android") && OPENS.get().map_or(true, |&n| n <= 10)
}

/// Home's line now: the hour's, worked out when home was last shown afresh (home_in's `t0`) and kept while it's seen —
/// a new slot's comes in with home's own rise the next time. Which of its three: one picked as the app starts, kept.
pub(crate) fn home_line(ctx: &egui::Context, t0: f64) -> (&'static str, &'static str) {
    static PICK: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let id = egui::Id::unique("home-line");
    let (weekend, slot) = match ctx.data(|d| d.get_temp::<(f64, usize, usize)>(id)) {
        Some((t, w, s)) if t == t0 => (w, s),
        _ => {
            let (days, hour) = CLOCK.get().map_or_else(crate::explore::local_now, |c| (c.0, c.1));
            let (w, s) = home_slot(days, hour);
            ctx.data_mut(|d| d.insert_temp(id, (t0, w, s)));
            (w, s)
        }
    };
    let pick = CLOCK.get().and_then(|c| c.2).unwrap_or_else(|| {
        use std::hash::{BuildHasher, Hasher};
        *PICK.get_or_init(|| std::collections::hash_map::RandomState::new().build_hasher().finish() as usize % 3)
    });
    HOME_LINES[weekend][slot][pick]
}

/// What a box of colour (`e`) leaves seen through a list's find row (`band`; its 82 % aside): only what of it is under
/// the row, mirrored out past the row's edges as a backdrop-filter's blur reads it, blurred 16 px — epaint's soft edge,
/// a straight ramp 40 wide (2.5 × 16: as steep as the bell curve's at the box's edge), on the box made at least that
/// big and its colour thinned as much (a small box spreads as the blur spreads it).
fn frost_box(out: &mut Vec<Shape>, band: Rect, e: Rect, col: Color32) {
    let v = e.intersect(band);
    if !v.is_positive() || col.a() == 0 {
        return;
    }
    let mut s = v;
    if e.min.x <= band.min.x {
        s.min.x = 2. * band.min.x - v.max.x;
    }
    if e.max.x >= band.max.x {
        s.max.x = 2. * band.max.x - v.min.x;
    }
    if e.min.y <= band.min.y {
        s.min.y = 2. * band.min.y - v.max.y;
    }
    if e.max.y >= band.max.y {
        s.max.y = 2. * band.max.y - v.min.y;
    }
    let big = s.expand2((vec2(40., 40.) - s.size()).max(vec2(0., 0.)) * 0.5);
    out.push(RectShape::filled(big, 0., fade(col, s.area() / big.area())).with_blur_width(40.).into());
}

/// What something shows, in a number (to tell when it changed).
pub(crate) fn sig(x: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut s = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut s);
    s.finish()
}

/// What a card of the library shows over its name: a tile (its icon, the words round it, a count, an empty one's dashes)
/// or a playlist's own picture.
pub(crate) enum Pic {
    Tile(&'static icons::Icon, &'static str, Option<String>, bool),
    List(String),
    Song(Track),
    Round(Track), // (an artist's: their picture in a circle — artist.rs)
    Smart(Vec<Track>, usize, &'static icons::Icon, &'static str), // (a smart playlist's: its songs' covers, or its tile and count — follow.rs)
}

pub(crate) struct Card {
    pub(crate) pic: Pic,
    pub(crate) name: String,
    pub(crate) sub: String,
    pub(crate) act: Act,
}

// how far a card's ring has turned: it turns while the pointer's on its card (the frame's time is read first — egui's
// own state is locked while it's written, and reading it in there would wait for ever: it froze the app once)
pub(crate) fn turning(ctx: &egui::Context, key: &str, on: bool) -> f32 {
    let step = if on { ctx.input(|i| i.stable_dt) * TAU / 30. } else { 0. };
    ctx.data_mut(|d| {
        let a = d.get_temp_mut_or(egui::Id::unique((key, "t")), 0f32);
        *a += step;
        *a
    })
}

// a text box's colours: the mood's, on nothing; the page's selection (::selection: the mood's colour behind, the
// background's for the words) and its caret, 1 px of the mood's colour
pub(crate) fn field_look(ui: &mut egui::Ui, th: &Th) {
    let v = ui.visuals_mut();
    v.selection.bg_fill = th.a;
    v.selection.stroke = Stroke::new(1., th.bg);
    v.text_cursor.stroke = Stroke::new(1., th.a);
    v.extreme_bg_color = Color32::TRANSPARENT;
}

// the buttons under a page's name
enum Btn {
    Pill,
    Ghost(Option<&'static icons::Icon>),
    Link(bool),
    Words,
}

impl App {
    // the page's .pill.ghost: a line round it in the mood's colour, its words (500) 14 from its left, after an icon (15
    // across, 8 before the words); nothing changes under the pointer
    pub(crate) fn ghost(&mut self, p: &egui::Painter, th: &Th, r: Rect, ic: Option<&'static icons::Icon>, words: &str) {
        let ink = look::ghost(p, th, r);
        let mut tx = r.left() + 14.;
        if let Some(ic) = ic {
            self.icons.paint(p, ic, pos2(tx + 7.5, r.center().y), 15., ink);
            tx += 23.;
        }
        lbl(words, ink).w(500.).paint(p, pos2(tx, r.center().y), Align2::LEFT_CENTER);
    }

    // a tile (Liked songs, New playlist, a playlist with no covers yet): a line icon in the mood's colour, its
    // name running round it as the play button's ring does, a count in its corner
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tile(&mut self, p: &egui::Painter, th: &Th, r: Rect, icon: &'static icons::Icon, label: &str, count: Option<&str>, ghost: bool, turn: f32, card: Option<f32>) {
        let s = r.width();
        if ghost {
            p.rect_filled(r, 6., fade(th.bg, 0.4));
            let d = r.shrink(6.5);
            let dash = Stroke::new(1., th.ink(0.25));
            for (a, b) in [(d.left_top(), d.right_top()), (d.right_top(), d.right_bottom()), (d.right_bottom(), d.left_bottom()), (d.left_bottom(), d.left_top())] {
                p.extend(Shape::dashed_line(&[a, b], dash, 3., 3.));
            }
        } else if let Some((tex, uv)) = self.scene_cell(p.ctx(), p, r, label, false) {
            // (the background picked, live, this tile's own part of it — tiles.rs —, a veil over it for the words)
            p.add(RectShape::filled(r, 6., Color32::WHITE).with_texture(tex, uv));
            p.rect_filled(r, 6., Color32::from_black_alpha(70));
        } else {
            p.rect_filled(r, 6., ui::mix(th.bg, Color32::BLACK, 0.2));
            let pc = p.with_clip_rect(r.intersect(p.clip_rect()));
            glow(&pc, r.min + vec2(0.22 * s, 0.12 * s), 0.63 * s, 0.49 * s, fade(th.a, 0.3));
            glow(&pc, r.min + vec2(0.88 * s, s), 0.56 * s, 0.42 * s, fade(th.b, 0.24));
        }
        p.rect_stroke(r, 6., Stroke::new(1., th.hair()), StrokeKind::Inside);
        let words = format!("{} ✦ ", label.to_uppercase()).repeat(((34. / (label.chars().count() as f32 + 3.)).round() as usize).max(1));
        ui::ring(p, r.center(), 0.82 * s / 100., &words, 6.4, th.ink(0.55), turn);
        self.icons.paint_w(p, icon, r.center(), 0.34 * s, th.a, 1.3);
        if let Some(n) = count {
            // (in a card the page's count comes out as the card's name does — the library's .album b, 17 px in the italic
            // face, its line 1.15 tall, 4 % up from the tile's foot; home's small cards 13 px)
            match card {
                Some(k) if k < 17. => txt(n, k, Fam::SerifI, th.ink).paint(p, pos2(r.left() + 0.07 * s, r.bottom() - 4.), Align2::LEFT_BOTTOM),
                Some(k) => card_name(n, th.ink).size(k).lh(1.15 * k).paint(p, pos2(r.left() + 0.07 * s, r.bottom() - 0.04 * s), Align2::LEFT_BOTTOM),
                None => txt(n, 0.19 * s, Fam::Poster, th.ink).ls(0.01).paint(p, pos2(r.left() + 0.07 * s, r.bottom() - 0.03 * s), Align2::LEFT_BOTTOM),
            };
        }
    }

    // a list's picture: its songs' first four covers (one, when it has fewer); false: they have none (a tile instead)
    pub(crate) fn art(&mut self, ctx: &egui::Context, p: &egui::Painter, r: Rect, songs: &[Track], room: &mut u32) -> bool {
        let pics = self.covers4(ctx, songs, room).0;
        if pics.is_empty() {
            return false;
        }
        self.art_of(p, r, &pics);
        true
    }

    // a picture of covers (one, or four in quarters), its sheen over it
    pub(crate) fn art_of(&self, p: &egui::Painter, r: Rect, pics: &[(egui::TextureId, Rect)]) {
        if pics.len() < 4 {
            p.add(RectShape::filled(r, 6., Color32::WHITE.gamma_multiply(crate::smooth::seen(pics[0].0))).with_texture(crate::screen::level(p, pics[0].0, pics[0].1, r.width()), pics[0].1)); // (just come: fading in)
        } else {
            let (half, c) = (r.size() * 0.5, r.center());
            let no = CornerRadius::ZERO;
            let quarters = [(r.min, CornerRadius { nw: 6, ..no }), (pos2(c.x, r.top()), CornerRadius { ne: 6, ..no }), (pos2(r.left(), c.y), CornerRadius { sw: 6, ..no }), (c, CornerRadius { se: 6, ..no })];
            for ((at, corner), pic) in quarters.into_iter().zip(pics) {
                p.add(RectShape::filled(Rect::from_min_size(at, half), corner, Color32::WHITE.gamma_multiply(crate::smooth::seen(pic.0))).with_texture(crate::screen::level(p, pic.0, pic.1, half.x), pic.1));
            }
        }
        // (the page's sheen over a picture: light from its top, a little dark at its foot, a faint line round it)
        let mid = r.top() + r.height() * 0.4;
        vgrad(p, Rect::from_min_max(r.min + vec2(0., 2.), pos2(r.right(), mid)), Color32::from_white_alpha(18), Color32::TRANSPARENT);
        vgrad(p, Rect::from_min_max(pos2(r.left(), mid), r.max - vec2(0., 2.)), Color32::TRANSPARENT, Color32::from_black_alpha(70));
        p.rect_stroke(r, 6., Stroke::new(1., Color32::from_white_alpha(20)), StrokeKind::Inside);
    }

    // a card's picture in the tiles' look picked (Settings › Tiles: tiles.rs), cross-faded for a moment after a change —
    // home's small cards too, as the library's (the user's word: the folders picked, not the classic ones)
    #[allow(clippy::too_many_arguments)]
    fn pic(&mut self, ctx: &egui::Context, p: &egui::Painter, th: &Th, r: Rect, card: &Card, turn: f32, small: bool, room: &mut u32) {
        let (now, was, k) = crate::tiles::fade_looks(ctx, self.tiles_look(), self.t);
        for (look, o) in [(was, 1. - k), (now, k)] {
            if o <= 0. {
                continue;
            }
            let mut q = p.clone();
            q.multiply_opacity(o);
            if look == 0 || !self.tile_look(look, ctx, &q, th, r, card, turn, room) {
                self.pic_classic(ctx, &q, th, r, card, turn, small, room);
                // (a picture file held over it, dragged: a soft ring round it — folderpics.rs)
                let held = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("card-held", &card.name)), !small && self.folderpics_lit(ctx, card), crate::cursor::secs(0.25), ease);
                crate::tiles::ring(&q, th.a, held, |d| crate::tiles::rounded(r.expand(d), 6. + d, 8));
            }
        }
    }

    // a card's picture: a tile, a playlist's covers, a song's cover
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pic_classic(&mut self, ctx: &egui::Context, p: &egui::Painter, th: &Th, r: Rect, card: &Card, turn: f32, small: bool, room: &mut u32) {
        let (pic, cn) = (&card.pic, Some(if small { 13. } else { 17. })); // (a tile's count in a card: as big as its name — the page's .album b)
        if let Some((own, _)) = self.folder_pic(ctx, card, 0, room) {
            return self.art_of(p, r, &[own]); // (a place's own picture: folderpics.rs)
        }
        match pic {
            Pic::Tile(ic, ring, n, ghost) => self.tile(p, th, r, ic, ring, n.as_deref(), *ghost, turn, cn),
            Pic::List(id) => {
                let (songs, n) = self.lib.playlist(id).map_or((Vec::new(), 0), |l| (l.tracks.iter().take(12).cloned().collect::<Vec<_>>(), l.tracks.len()));
                if !self.art(ctx, p, r, &songs, room) {
                    self.tile(p, th, r, &icons::NOTE, &card.name, Some(&n.to_string()), false, turn, cn);
                }
            }
            Pic::Song(t) => {
                if !self.art(ctx, p, r, std::slice::from_ref(t), room) {
                    self.tile(p, th, r, &icons::NOTE, "", None, false, turn, cn);
                }
            }
            Pic::Round(t) => cover_at(p, th, r, r.width() * 0.5, cover(&mut self.covers, ctx, t, room)),
            Pic::Smart(songs, n, ic, ring) => {
                if !self.art(ctx, p, r, songs, room) {
                    self.tile(p, th, r, ic, ring, Some(&n.to_string()), false, turn, cn);
                }
            }
        }
    }

    /// What else there is to hear: Explore, podcasts, audiobooks, concerts, radio — each its page, and how many are kept.
    pub(crate) fn discover(&self) -> Vec<Card> {
        let tile = |ic: &'static icons::Icon, ring: &'static str, n: Option<String>, name: &str, sub: &str, act: Act| Card { pic: Pic::Tile(ic, ring, n, false), name: name.into(), sub: sub.into(), act };
        let discover = vec![
            tile(&icons::COMPASS, "Explore", None, "Explore", "Charts, new music, moods, your mixes", Act::Explore(crate::explore::Act::Open)),
            tile(&icons::MIC, "Podcasts", None, "Podcasts", "Shows, from where you left off", Act::Shows(crate::shows::Act::Open(View::Podcasts))),
            tile(&icons::BOOK, "Audiobooks", None, "Audiobooks", "Free classics, read by volunteers", Act::Shows(crate::shows::Act::Open(View::Audiobooks))),
            tile(&icons::SPEAKER, "Live concerts", None, "Live concerts", "Free shows, most taped by fans", Act::Shows(crate::shows::Act::Open(View::Concerts))),
            tile(&icons::RADIO, "Radio", None, "Radio", "Live stations from around the world", Act::Shows(crate::shows::Act::Open(View::Radio))),
        ];
        discover.into_iter().map(|mut c| { if let Some((act, n, sub)) = self.shows_tile(&c.name) { (c.act, c.sub) = (act, sub); if let Pic::Tile(_, _, count, _) = &mut c.pic { *count = n; } } c }).collect() // (Podcasts, Audiobooks, Live concerts, Radio: their pages, and how many are kept — shows.rs)
    }

    // a list's card: Liked songs, or a playlist (none: the playlist is gone)
    pub(crate) fn list_card(&self, v: View) -> Option<Card> {
        let (pic, name, n) = match &v {
            View::Liked => (Pic::Tile(&icons::LINE_HEART, "Liked songs", Some(self.lib.liked.len().to_string()), false), "Liked songs".to_string(), self.lib.liked.len()),
            View::Playlist(id) => {
                let l = self.lib.playlist(id)?;
                (Pic::List(l.id.clone()), l.name.clone(), l.tracks.len())
            }
            View::Library | View::Search | View::Explore | View::Import | View::About | View::Podcasts | View::Audiobooks | View::Concerts | View::Radio | View::Stats => return None,
            View::Saved => return Some(Card { pic: Pic::Tile(&icons::DOWN, "Downloads", Some(self.saved_n().to_string()), false), name: "Downloads".into(), sub: format!("{} offline", self.saved_n()), act: Act::Open(View::Saved) }),
            // ·
            View::Artist(_) | View::Album(_) => return None,
            View::Smart(_) => return None, // (follow.rs)
        };
        Some(Card { pic, name, sub: format!("{}{}{}", crate::ui::many(n, "song"), self.collab_card(&v), self.bridge_card(&v)), act: Act::Open(v) })
    }

    // the record slid half out of its sleeve: its grooves, a sheen (turning while a song plays), the label in the
    // mood's two colours
    pub(crate) fn vinyl(&self, p: &egui::Painter, th: &Th, c: Pos2, r: f32) {
        let k = |a: f32| Color32::from_black_alpha((a * 255.) as u8);
        ui::disc(p, c + vec2(0., 20.), None, &[(0., k(0.5)), (r - 20., k(0.5)), (r + 40., k(0.))]);
        p.circle_filled(c, r, Color32::from_rgb(0x14, 0x11, 0x11));
        ui::grooves(p, c, r);
        // the sheen: two soft wedges of light across it (the page's conic gradient, from 30°)
        const N: u32 = 60;
        let turn = if self.playing { self.spin[2] * 0.8 } else { 0. };
        let mut m = Mesh::default();
        for rr in [0.34 * r, r] {
            for i in 0..N {
                let f = i as f32 / N as f32;
                let a = if f < 0.12 { 1. - f / 0.12 } else if f < 0.5 { (f - 0.12) / 0.38 } else if f < 0.62 { 1. - (f - 0.5) / 0.12 } else { 0. };
                let at = (30f32 - 90.).to_radians() + f * TAU + turn;
                m.colored_vertex(c + vec2(at.cos(), at.sin()) * rr, Color32::from_white_alpha((a * 0.12 * 255.) as u8));
            }
        }
        for i in 0..N {
            let j = (i + 1) % N;
            m.add_triangle(i, N + i, N + j);
            m.add_triangle(i, N + j, j);
        }
        p.add(Shape::mesh(m));
        p.circle_stroke(c, 0.445 * r, Stroke::new(1.5, Color32::from_white_alpha(20)));
        p.circle_stroke(c, r - 0.5, Stroke::new(1., Color32::from_white_alpha(30)));
        // the label: the mood's two colours across it, the hole in its middle
        let lr = 0.34 * r;
        let mut m = Mesh::default();
        m.colored_vertex(c, ui::mix(th.a, th.b, 0.5));
        for i in 0..N {
            let a = i as f32 / N as f32 * TAU + turn;
            m.colored_vertex(c + vec2(a.cos(), a.sin()) * lr, ui::mix(th.a, th.b, 0.5 + 0.5 * (a - turn - TAU / 8.).cos()));
        }
        for i in 0..N {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
        }
        p.add(Shape::mesh(m));
        p.circle_filled(c, 0.1 * lr, th.bg);
    }

    /// Your stats' head (stats.rs): its sleeve with the record slid half out of it, as a list's, the chart's tile on it.
    pub(crate) fn stats_sleeve(&mut self, p: &egui::Painter, th: &Th, sleeve: Rect) {
        let art = sleeve.width();
        self.vinyl(p, th, pos2(sleeve.center().x + 0.92 * art * 0.45, sleeve.center().y), 0.46 * art);
        shadow(p, sleeve, 6., 30., 70., 0.6);
        self.tile(p, th, sleeve, &icons::CHART, "Your stats", None, false, self.t as f32 * TAU / 30., None);
    }

    /// The page open over the whole window: the library's front, or one of its lists.
    pub fn page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, room: &mut u32) {
        let Some(view) = self.page.clone() else { return };
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        // the page's colour over the backdrop, 30 % at its top to 55 % at its foot
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        vgrad(&p, c.s, fade(th.bg, 0.3), fade(th.bg, 0.55));

        // what this page is: its kind, its name, the line over its name, its songs
        let songs = self.page_songs(&view);
        let n = songs.len();
        let count = format!("{n} song{}", if n == 1 { "" } else { "s" });
        let length = if n > 0 { format!("{count} | {} min", (songs.iter().map(|t| t.dur).sum::<f64>() / 60.).round()) } else { count };
        let (kind, name, sub) = match &view {
            View::Library => ("Library", "Your library".to_string(), format!("{}{} | {} liked | {} saved", crate::ui::many(self.lib.playlists.len(), "playlist"), self.artist_albums_note(), self.lib.liked.len(), self.saved_n())),
            View::Liked => ("Liked songs", "Liked songs".to_string(), length),
            View::Playlist(id) => match self.lib.playlist(id) {
                Some(l) => ("Playlist", l.name.clone(), length),
                None => return acts.push(Act::Open(View::Library)), // (deleted while it was open)
            },
            View::Saved => ("Saved on this device", "Downloads".to_string(), if n > 0 { format!("{length} | {}", self.saved_mb()) } else { length }),
            View::Search | View::Artist(_) | View::Album(_) | View::Explore | View::Import | View::About | View::Podcasts | View::Audiobooks | View::Concerts | View::Radio | View::Stats => return, // (their own pages)
            View::Smart(_) => return, // (its own page: follow.rs)
        };
        let sub = self.collab_sub(&view, sub); // (edited together, and live: collab.rs)

        // ---------- the top line: back (Esc), the kind of page ----------
        let back = link(ui, &p, "page-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(Act::Back);
        }
        crate::ui::kind(&p, lbl(kind, th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the head: the sleeve with its record, the line over the name, the name, its buttons ----------
        let mut btns: Vec<(Btn, String, Act)> = Vec::new();
        match &view {
            View::Library => btns.push((Btn::Words, "Kept on this device only".into(), Act::MenuOff)),
            v => {
                let list = if let View::Playlist(id) = v { Some(id.clone()) } else { None };
                if n > 0 {
                    btns.push((Btn::Pill, "Play all".into(), Act::PlayList(v.clone(), 0)));
                    btns.push((Btn::Ghost(None), "Shuffle".into(), Act::ShuffleList(v.clone())));
                }
                if let Some(id) = &list {
                    btns.push((Btn::Ghost(Some(&icons::PLUS)), "Add songs".into(), Act::Artist(crate::artist::Act::AddSongs(id.clone()))));
                }
                if n > 0 && *v != View::Saved {
                    btns.push((Btn::Ghost(Some(&icons::QR)), "Share".into(), Act::People(crate::people::Act::Share(v.clone())))); // (people.rs)
                    let (words, press, stop) = self.saved_all(v, &songs); // (Download all: how far it's got, on the button — saved.rs)
                    btns.push((Btn::Ghost(Some(&icons::DOWN)), words, press));
                    btns.push((Btn::Ghost(Some(&icons::CAR)), "Road trip".into(), Act::Trip(crate::trip::Act::List(v.clone())))); // (trip.rs)
                    btns.extend(stop.map(|s| (Btn::Link(false), "Stop".to_string(), s)));
                }
                // (an import an earlier version cut short: the rest, on a press — bridge.rs)
                if let Some((words, press)) = list.as_ref().and_then(|id| self.bridge_finish(id)) {
                    btns.push((Btn::Pill, words, Act::Bridge(press)));
                }
                if let Some(id) = list {
                    let (words, press) = self.collab_btn(&id); // (Edit together, or Invite once it is: collab.rs)
                    btns.push((Btn::Ghost(Some(&icons::TOGETHER)), words, press));
                    btns.push((Btn::Link(false), "Rename".into(), Act::AskName(Ask { title: "Rename playlist", action: "Save", value: name.clone(), song: None, rename: Some(id.clone()), fresh: true })));
                    let armed = self.sure.as_ref().is_some_and(|(x, until)| *x == id && self.t < *until);
                    let stop = self.collab_stop(&id);
                    let add_files = Act::Own(crate::ownsongs::Act::Pick(id.clone()));
                    btns.push((Btn::Link(true), if armed { "Tap again to delete" } else { "Delete" }.into(), Act::DeleteList(id)));
                    btns.extend(stop.map(|s| (Btn::Link(false), "Stop editing together".to_string(), s)));
                    btns.push((Btn::Link(false), "Add song files".into(), add_files)); // (song files from this computer: ownsongs.rs)
                }
            }
        }
        // (upright: the sleeve over the words, both from the left — the page's phone .it-wrap, its sleeve 22 % of the height,
        // 110 to 180)
        let up = ui::upright(w, h);
        let art = if up { (0.22 * h).clamp(110., 180.) } else { (0.17 * w).clamp(104., 200.) };
        let x0 = if up { pad } else { pad + art * 1.45 + (0.03 * w).clamp(16., 36.) };
        let colw = if up { w - 2. * pad } else { (w - pad - x0).max(120.) };
        let fs = (0.08 * w).clamp(40., 116.);
        let lines = ui::poster_lines(&p, &name.to_uppercase(), fs, colw);
        let name_h = lines.len().max(1) as f32 * 0.92 * fs;
        // (the buttons: side by side, 18 apart, on as many rows as they need)
        let mut place: Vec<(f32, usize, f32, f32)> = Vec::new();
        let mut rows: Vec<f32> = vec![0.];
        let mut x = 0.;
        for (kind, words, _) in &btns {
            let tw = lbl(words, th.ink).w(if matches!(kind, Btn::Pill | Btn::Ghost(_)) { 500. } else { 300. }).el(if matches!(kind, Btn::Pill | Btn::Ghost(_)) { "btn" } else { "" }).width(&p); // (a button's words keep their size in a theme, a link's take the theme's: themes.rs)
            let (bw, bh) = match kind {
                Btn::Pill => (tw + 40. + look::wider(B::Pill).iter().sum::<f32>(), 38.8), // (Redline's slants wider: themes/look.rs)
                Btn::Ghost(ic) => (tw + 32. + if ic.is_some() { 23. } else { 0. } + look::wider(B::Ghost).iter().sum::<f32>(), 36.8),
                Btn::Link(_) => (tw, 28.8),
                Btn::Words => (tw, 16.8),
            };
            if x > 0. && x + bw > colw {
                x = 0.;
                rows.push(0.);
            }
            let row = rows.len() - 1;
            rows[row] = rows[row].max(bh);
            place.push((x, row, bw, bh));
            x += bw + 18.;
        }
        let btns_h = rows.iter().sum::<f32>() + 18. * (rows.len() - 1) as f32;
        let sub_gap = (0.024 * h).max(6.);
        let text_h = 16.8 + sub_gap + name_h + 14. + btns_h;
        let head_top = 64.8 + 0.015 * h;
        let head_h = if up { art + 18. + text_h } else { art.max(text_h) };
        let ty = head_top + head_h - text_h;
        let sleeve = Rect::from_min_size(pos2(pad, if up { head_top } else { head_top + head_h - art }), vec2(art, art));
        self.vinyl(&p, &th, pos2(sleeve.center().x + 0.92 * art * 0.45, sleeve.center().y), 0.46 * art);
        shadow(&p, sleeve, 6., 30., 70., 0.6);
        let turn = self.t as f32 * TAU / 30.;
        match &view {
            View::Library => self.tile(&p, &th, sleeve, &icons::SHELF, "Your library", None, false, turn, None),
            View::Liked => self.tile(&p, &th, sleeve, &icons::LINE_HEART, "Liked songs", Some(&n.to_string()), false, turn, None),
            View::Playlist(_) => {
                if !self.art(&ctx, &p, sleeve, &songs, room) {
                    self.tile(&p, &th, sleeve, &icons::NOTE, &name, Some(&n.to_string()), false, turn, None);
                }
            }
            View::Saved => self.tile(&p, &th, sleeve, &icons::DOWN, "Saved offline", Some(&n.to_string()), false, turn, None),
            View::Search | View::Artist(_) | View::Album(_) | View::Explore | View::Import | View::About | View::Podcasts | View::Audiobooks | View::Concerts | View::Radio | View::Stats => {}
            View::Smart(_) => {}
        }
        p.hline(x0..=x0 + 34., ty + 8.4, Stroke::new(1., th.a));
        lbl(&sub, th.a).max(colw - 46.).paint(&p, pos2(x0 + 46., ty + 8.4), Align2::LEFT_CENTER);
        ui::poster(&p, pos2(x0, ty + 16.8 + sub_gap), &lines, fs, th.ink, 0.92);
        let by = ty + 16.8 + sub_gap + name_h + 14.;
        for (i, ((kind, words, act), (bx, row, bw, bh))) in btns.into_iter().zip(place).enumerate() {
            let top = by + rows[..row].iter().sum::<f32>() + 18. * row as f32 + (rows[row] - bh) * 0.5;
            let r = Rect::from_min_size(pos2(x0 + bx, top), vec2(bw, bh));
            let id = format!("page-b{i}");
            let hit = match kind {
                Btn::Pill => {
                    let hr = ui::hit(ui, &id, r, &words);
                    let on = ctx.animate_bool_with_time(egui::Id::unique((&id, "h")), hr.hovered(), crate::cursor::secs(0.2));
                    match look::button(&p, &th, r, B::Pill, false, on, true) { // (a theme's own: themes/look.rs; else the page's .pill)
                        Some(k) => { k.words(&p, lbl(&words, th.bg).w(500.), r.center(), Align2::CENTER_CENTER); }
                        None => pill(&p, &th, r, &words),
                    }
                    hr
                }
                Btn::Ghost(ic) => {
                    let th = if act == Act::Saved(crate::saved::Act::Nothing) { Th { a: fade(th.a, 0.5), ..th } } else { th }; // (All downloaded: dimmed, as the page's :disabled)
                    let hr = ui::hit(ui, &id, r, &words);
                    let on = ctx.animate_bool_with_time(egui::Id::unique((&id, "h")), hr.hovered(), crate::cursor::secs(0.2));
                    match look::button(&p, &th, r, B::Ghost, false, on, act != Act::Saved(crate::saved::Act::Nothing)) { // (a theme's own: themes/look.rs)
                        Some(k) => {
                            let mut tx = r.left() + look::wider(B::Ghost)[0] + 14.;
                            if let Some(ic) = ic {
                                self.icons.paint(&p, ic, pos2(tx + 7.5, r.center().y) + k.at, 15., k.ink);
                                tx += 23.;
                            }
                            k.words(&p, lbl(&words, th.a).w(500.), pos2(tx, r.center().y), Align2::LEFT_CENTER);
                        }
                        None => self.ghost(&p, &th, r, ic, &words),
                    }
                    hr
                }
                Btn::Link(danger) => link(ui, &p, &id, r.left_center(), &words, if danger { th.a } else { th.ink }),
                Btn::Words => {
                    lbl(&words, th.ink).paint(&p, r.left_center(), Align2::LEFT_CENTER);
                    continue;
                }
            };
            if let (Act::PlayList(..), Some(t)) = (&act, songs.first()) {
                self.near(&hit, t);
            }
            if hit.clicked() {
                acts.push(act);
            }
        }

        // ---------- the list: the library's tiles, or the list's songs — scrolled by the wheel ----------
        let top = head_top + head_h + 14.;
        let list = Rect::from_min_max(pos2(pad, top), pos2(w - pad, h - 18.));
        if !crate::themes::look::frost(c, &p, list, 0., 1.) {
            p.rect_filled(list, 0., fade(th.bg, 0.35)); // (the page's .lib .results: a tint of its own over the backdrop)
        }
        p.hline(list.x_range(), top + 0.5, Stroke::new(1., th.hair()));
        let pl = p.with_clip_rect(list.intersect(p.clip_rect()));
        let inner = rows_room(&ctx, "page", list);
        let over = self.menu.is_none() && self.ask.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at));
        if over {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let mut y = list.top() + 1. - self.page_scroll;
        let y0 = y;
        if view != View::Library {
            y += self.bridge_loader(c, &pl, list, y, inner, &view); // (a list loading: how far, at the top — bridge/load.rs)
            y += self.saved_rows(ui, c, &pl, list, y, inner, &songs, acts, room); // (songs on their way here, first: saved.rs)
        }
        if view == View::Library {
            let tile = |ic: &'static icons::Icon, ring: &'static str, n: Option<String>, name: &str, sub: &str, act: Act| Card { pic: Pic::Tile(ic, ring, n, false), name: name.into(), sub: sub.into(), act };
            let discover = self.discover();
            let mut mine: Vec<Card> = self.list_card(View::Liked).into_iter().collect();
            mine.push(tile(&icons::DOWN, "Saved offline", Some(self.saved_n().to_string()), "Downloads", &self.saved_sub(), Act::Open(View::Saved)));
            mine.extend(self.lib.playlists.iter().filter_map(|l| self.list_card(View::Playlist(l.id.clone()))));
            mine.push(Card { pic: Pic::Tile(&icons::PLUS, "New playlist", None, true), name: "New playlist".into(), sub: "Name it, then add songs".into(), act: Act::AskName(Ask { title: "New playlist", action: "Create", value: String::new(), song: None, rename: None, fresh: true }) });
            mine.push(Card { pic: Pic::Tile(&icons::IMPORT, "Import", None, true), name: "Import".into(), sub: "Links, QR codes, all of Spotify".into(), act: Act::Bridge(crate::bridge::Act::Page) }); // (Import: its page, bridge.rs)
            let mins = self.stats_month(); // (Your stats: this month's minutes, its page opened — stats.rs)
            mine.push(tile(&icons::CHART, "Your stats", Some(mins.clone()), "Your stats", &format!("{mins} min this month"), Act::Open(View::Stats)));
            let albums: Vec<Card> = self.artist_saved().into_iter().map(|(t, name, sub, act)| Card { pic: Pic::Song(t), name, sub, act }).collect(); // (Albums: those saved — artist.rs)
            let smart: Vec<Card> = self.follow_cards().into_iter().map(|(songs, n, ic, ring, sub, act)| Card { pic: Pic::Smart(songs, n, ic, ring), name: ring.into(), sub, act }).collect(); // (Smart playlists: those with songs — follow.rs)
            for (title, cards, id) in [("Discover", discover, "d"), ("Playlists", mine, "p"), ("Albums", albums, "a"), ("Smart playlists", smart, "s")].into_iter().filter(|s| !s.1.is_empty()) {
                lbl(title, th.a).paint(&pl, pos2(list.left() + 12., y + 26.4), Align2::LEFT_CENTER);
                y += 42.8;
                y += self.cards(ui, c, &pl, list, pos2(list.left(), y), inner, cards, id, acts, room);
            }
            y += self.saved_rows(ui, c, &pl, list, y, inner, &songs, acts, room); // (songs on their way here, last: saved.rs)
        } else if songs.is_empty() {
            let empty = if view == View::Saved { "Nothing saved yet. Tap ••• on any song, then Save for offline." } else { "No songs yet. Tap ••• on any song to add it here." };
            y += empty_note(&pl, &th, pos2(list.left(), y), inner, empty);
        } else {
            let in_list = if let View::Playlist(id) = &view { Some(id.clone()) } else { None };
            let sort = self.sort_of(&view).to_string();
            let can_edit = n > 1 && in_list.is_some() && sort == "Custom" && self.find.trim().is_empty();
            // (the find box a row of its own, held at the top of the list as it scrolls, the songs going on under it —
            // seen through it, blurred: find_frost —: a long list's songs found from anywhere in it)
            let tools = n > 1 && view != View::Saved;
            let (fy, whole, fp) = (y.max(list.top() + 1.), list, pl.clone());
            let list = if tools { Rect::from_min_max(pos2(list.left(), fy + 53.7), list.max) } else { list };
            let pl = fp.with_clip_rect(list.intersect(fp.clip_rect()));
            let band = Rect::from_min_size(pos2(whole.left(), fy), vec2(inner, 53.7));
            let fb = fp.with_clip_rect(band.intersect(fp.clip_rect()));
            let frost = tools.then(|| fb.add(Shape::Noop)); // (made once the songs under it are laid out)
            if tools {
                // ---------- the list's tools: a song found as it's typed, the order, Edit order ----------
                let (bx, bw) = (list.left() + 12., inner - 24.);
                let chips: Vec<(&'static str, f32)> = ["Custom", "Title", "Artist", "Added", "Length"].into_iter().map(|s| (s, txt(s, 10., Fam::Mono, th.ink).ls(0.1).up().css_width(&pl) + 28. + look::wider(B::Seg).iter().sum::<f32>())).collect(); // (Redline's slants wider: themes/look.rs)
                let edit_words = if self.edit { "Done" } else { "Edit order" };
                let edit_w = lbl(edit_words, th.a).w(500.).el("btn").width(&pl) + 32. + look::wider(B::Ghost).iter().sum::<f32>();
                self.icons.paint(&fp, &icons::FIND, pos2(bx + 8., fy + 28.85), 16., fade(th.a, 0.75));
                let field = Rect::from_min_size(pos2(bx + 26., fy + 16.), vec2(bw - 26., 24.7));
                let hint = if in_list.is_some() { "Find in this playlist" } else { "Find in your liked songs" };
                // (the page's row is the box's label: a press anywhere on it is one in the box, the pointer a text one)
                let row = ui.interact(band.intersect(whole), egui::Id::unique("find-row"), Sense::CLICK).on_hover_cursor(egui::CursorIcon::Text);
                let fr = ui.scope(|ui| {
                    ui.set_clip_rect(whole.intersect(ui.clip_rect()));
                    field_look(ui, &th);
                    let find = egui::TextEdit::singleline(&mut self.find)
                        .font(egui::FontId::new(19., egui::FontFamily::Name("serif-i".into())))
                        .text_color(th.ink)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .hint_text(egui::RichText::new(hint).font(egui::FontId::new(19., egui::FontFamily::Name("serif-i".into()))).color(th.ink(0.45)));
                    ui.put(field, find)
                }).inner;
                if row.clicked() {
                    fr.request_focus();
                }
                fp.hline(field.left()..=field.right(), fy + 47.2, Stroke::new(1., if fr.has_focus() { th.a } else { th.hair() }));
                if fr.changed() && self.page_scroll > y - y0 {
                    self.page_scroll = y - y0; // (found from far down: the first found right under the box)
                }
                let line = if can_edit { 36.8 } else { 32. };
                let (mut cx, cy) = (bx, y + 53.7 + 4. + line * 0.5);
                for (name, cw) in chips {
                    let r = Rect::from_min_size(pos2(cx, cy - 16.), vec2(cw, 32.));
                    cx += cw + 6.;
                    // (pressed where it's seen; scrolled out of sight under the find box, Tab still reaches it, and given
                    // the keys it's brought into view)
                    let keys = ui::keys_at(&ctx);
                    let hr = ui::hit(ui, &format!("sort-{name}"), r.intersect(list), &format!("Order: {name}"));
                    if ui::keys_came(&ctx, keys) {
                        self.page_scroll += ui::into_view(r, list);
                    }
                    let over = ctx.animate_bool_with_time(egui::Id::unique(("sort-h", name)), hr.hovered(), crate::cursor::secs(0.2));
                    let lk = look::button(&pl, &th, r, B::Seg, sort == name, over, true); // (a theme's own: themes/look.rs)
                    if lk.is_none() {
                    pl.rect_stroke(r, crate::themes::look::ends(r), Stroke::new(1., if sort == name { th.a } else { th.hair() }), StrokeKind::Inside); // (the page's .seg: nothing under the pointer)
                    }
                    let t = txt(name, 10., Fam::Mono, if sort == name { th.a } else { th.ink }).ls(0.1).up();
                    match &lk { Some(k) => k.words(&pl, t, r.center(), Align2::CENTER_CENTER), None => t.paint(&pl, r.center(), Align2::CENTER_CENTER) };
                    if hr.clicked() {
                        acts.push(Act::Sort(crate::sort_key(&view), name));
                    }
                }
                let er = Rect::from_min_size(pos2(cx + 10., cy - 18.4), vec2(edit_w, 36.8));
                if can_edit {
                    let keys = ui::keys_at(&ctx);
                    let hr = ui::hit(ui, "edit-order", er.intersect(list), edit_words);
                    if ui::keys_came(&ctx, keys) {
                        self.page_scroll += ui::into_view(er, list);
                    }
                    let over = ctx.animate_bool_with_time(egui::Id::unique("edit-order-h"), hr.hovered(), crate::cursor::secs(0.2));
                    match look::button(&pl, &th, er, B::Ghost, false, over, true) { // (a theme's own: themes/look.rs)
                        Some(k) => { k.words(&pl, lbl(edit_words, th.a).w(500.), pos2(er.left() + 14. + look::wider(B::Ghost)[0], er.center().y), Align2::LEFT_CENTER); }
                        None => self.ghost(&pl, &th, er, None, edit_words),
                    }
                    if hr.clicked() {
                        acts.push(Act::EditOrder);
                    }
                }
                y += 53.7 + 4. + line + 8.;
            }

            // ---------- its songs, as found and sorted ----------
            let (shown, ids) = self.page_shown(&view, &songs);
            if shown.is_empty() {
                y += empty_note(&pl, &th, pos2(list.left(), y), inner, "No songs here match that.");
            }
            // (Edit order: the song held by its handle goes where the pointer is, the others make room; let go, it stays)
            let editing = self.edit && can_edit;
            // (drawn anew — opened, another order, a find, a song moved, Edit order: the page's drawRows — they come in again)
            rows_at(&ctx, "page", sig((crate::sort_key(&view), editing, ids)), self.t, self.page_at);
            let held = self.song_drag.filter(|&i| editing && i < shown.len());
            let mut order: Vec<usize> = (0..shown.len()).collect();
            if let (Some(from), Some(at)) = (held, ctx.input(|i| i.pointer.latest_pos())) {
                let to = (((at.y - y) / 77.).floor().max(0.) as usize).min(shown.len() - 1);
                let it = order.remove(from);
                order.insert(to, it);
                if let (true, Some(id)) = (ctx.input(|i| i.pointer.any_released()), &in_list) {
                    acts.push(Act::MoveSong(id.clone(), from, to));
                    ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("lgrip", to)))); // (the keys stay with the song)
                }
            }
            if !ctx.input(|i| i.pointer.any_down()) {
                self.song_drag = None;
            }
            let shift = if editing { 40. } else { 0. };
            let mut under = Vec::new(); // (the rows going on under the find row: find_frost)
            for (slot, &i) in order.iter().enumerate() {
                let t = &shown[i];
                let r = Rect::from_min_size(pos2(list.left(), y), vec2(inner, 77.));
                y += 77.;
                // (opened from the player's "from" link: scrolled so the song playing is in the middle of the list — once)
                if self.to_song.as_deref() == Some(t.id.as_str()) {
                    self.to_song = None;
                    self.page_scroll = (self.page_scroll + r.center().y - list.center().y).max(0.);
                    ctx.request_repaint();
                }
                let seen = r.intersect(list);
                // (what's in sight, and the row just past either edge, unseen: Tab reaches it, and given the keys it's
                // brought into view)
                if !seen.is_positive() && !r.intersect(list.expand2(vec2(0., 78.))).is_positive() {
                    if frost.is_some() && r.intersects(band) {
                        under.push((r, slot, t.clone(), held == Some(i), 0.));
                    }
                    continue;
                }
                let keys = ui::keys_at(&ctx);
                let (hit, more, on) = self.song_row(ui, c, &pl, list, r, &format!("row{i}"), slot + 1, t, shift, held == Some(i), held.is_some(), room);
                if ui::keys_came(&ctx, keys) {
                    self.page_scroll += ui::into_view(r, list);
                }
                if frost.is_some() && r.intersects(band) {
                    under.push((r, slot, t.clone(), held == Some(i), on));
                }
                if hit {
                    acts.push(Act::PlayList(view.clone(), i));
                }
                if let Some(by) = more {
                    acts.push(Act::SongMenu(Menu { t: t.clone(), by, list: in_list.clone(), lists: false }));
                }
                // (Edit order: its handle, at the row's end)
                let gc = pos2(r.right() - 28., r.top() + 38.5);
                if editing && list.contains(gc) {
                    let gr = ui.interact(Rect::from_center_size(gc, vec2(36., 36.)).intersect(list), egui::Id::unique(("lgrip", i)), Sense::drag()); // (pressed only where it's seen: not on what's past the list's edge)
                    if gr.hovered() || held == Some(i) {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    let lit = gr.hovered() || gr.has_focus() || held == Some(i);
                    self.icons.paint(&pl, &icons::GRIP, gc, 16., ui::mix(if lit { th.a } else { th.ink(0.6) }, th.bg, on));
                    if gr.drag_started() {
                        self.song_drag = Some(i);
                        gr.request_focus(); // (pressed, it has the keys — as the page's button has once pressed)
                    }
                    // (the page's keys on the handle that has them: ↑ ↓ move its song a place, the keys going with it and
                    // the row kept in view; egui's own move by the arrows put aside)
                    if gr.has_focus() && held.is_none() {
                        let (up, down) = ctx.input_mut(|k| (k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)));
                        let to = if up { i.checked_sub(1) } else if down { Some(i + 1).filter(|&j| j < shown.len()) } else { None };
                        if up || down {
                            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                        }
                        if let (Some(to), Some(id)) = (to, &in_list) {
                            acts.push(Act::MoveSong(id.clone(), i, to));
                            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("lgrip", to))));
                            let top = r.top() + (to as f32 - i as f32) * 77.;
                            self.page_scroll += (top + 77. - list.bottom()).max(0.) - (list.top() - top).max(0.);
                        }
                    }
                }
            }
            if let Some(slot) = frost {
                fb.set(slot, Shape::Vec(self.find_frost(c, whole, band, &under)));
            }
        }
        scroll_bar(ui, &p, &th, "page", list, y - y0, &mut self.page_scroll);
    }

    /// A list's find row (`band`), as the page's: the page's colour at 82 % over what's under it blurred 16 px — the
    /// list's own 35 % and the songs going on under it (`under`: each row's box, place, song, whether it's held, how far
    /// the pointer's colour has come over it) —, only what's under it counting, as a backdrop-filter's does. The backdrop
    /// through the panels' frost (gfx: a bare one, blurred the page's 16 px); the songs over it drawn soft (frost_box:
    /// what the blur leaves of their colour under the pointer, their covers' quarters, their names). ponytail: not the
    /// line under a name, its number or its length (each a few % of the ink, once blurred and 82 % covered). Software
    /// graphics: the colour over the list's, not blurred.
    fn find_frost(&self, c: &Cx, list: Rect, band: Rect, under: &[(Rect, usize, Track, bool, f32)]) -> Vec<Shape> {
        let (ctx, th) = (&c.ctx, c.th);
        if self.still {
            return vec![Shape::rect_filled(band, 0., fade(th.bg, 0.82))];
        }
        let (k, bg) = (ctx.pixels_per_point(), self.pal[0]);
        // (its 82 % over the list's 35 %: 88.3 % of the page's colour over the backdrop)
        let pane = crate::gfx::Pane { rect: [band.min.x * k, band.min.y * k, band.width() * k, band.height() * k], prm: [0., 1., -16. * k, 2.], tint: [bg[0], bg[1], bg[2], 1. - 0.18 * 0.65], ..Default::default() };
        let mut out = vec![look::again(c, list, 0.).unwrap_or_else(|| Shape::Callback(crate::gfx::Layer::new(None, vec![pane]).callback(c.s)))]; // (Glass: the list's own sheet)
        let fs = (0.022 * c.w).clamp(20., 30.);
        for (r, slot, t, held, on) in under {
            // (as song_row lays it out: come in as it does, moved in under the pointer)
            let e = come_in(ctx, self.t, (*slot).min(12) as f32 * 0.035, 0.5);
            let r = r.translate(vec2(0., (1. - e) * 0.3 * r.height()));
            let see = 0.18 * e; // (what the row's 82 % leaves seen of it)
            frost_box(&mut out, band, Rect::from_min_max(r.min, r.max - vec2(0., 1.)), fade(th.a, (if *held { 0.16 } else { *on }) * see));
            let x = r.left() + 12. + 14. * on;
            let pic = Rect::from_min_size(pos2(x + 52., r.top() + 10.), vec2(56., 56.));
            match crate::screen::cover_quarters(&self.covers, &t.id) {
                Some(q) => {
                    for (n, col) in q.into_iter().enumerate() {
                        frost_box(&mut out, band, Rect::from_min_size(pic.min + vec2((n % 2) as f32, (n / 2) as f32) * 28., vec2(28., 28.)), fade(col, see));
                    }
                }
                None => frost_box(&mut out, band, pic, fade(th.hair(), see)),
            }
            // (its name: the ink over its box, as much as its letters cover of it — about a quarter)
            let ink = ui::mix(th.ink, th.bg, *on);
            let len = if t.dur > 0. { ui::mmss(t.dur) } else { String::new() };
            let room = (r.right() - 58. - txt(&len, 11., Fam::Mono, ink).width(&c.p) - 18. - (x + 126.)).max(20.);
            let tw = txt(&t.title, fs, Fam::SerifI, ink).ls(-0.01).max(room).width(&c.p);
            let tt = r.top() + 10. + (56. - (1.05 * fs + 5. + 16.)) * 0.5;
            frost_box(&mut out, band, Rect::from_min_size(pos2(x + 126., tt), vec2(tw, 1.05 * fs)), fade(ink, 0.25 * see));
        }
        out
    }

    /// A song's row (77 tall, in `r`; `clip` what shows of its list): its number, cover, name, artist and album, length
    /// and ⋯. Back: it was pressed; its ⋯ was (that button's box); how far the pointer's colour has come over it.
    /// (shift: room kept at its end for another button; held: this one's carried about, or some other is.)
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn song_row(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, clip: Rect, r: Rect, key: &str, n: usize, t: &Track, shift: f32, held: bool, any_held: bool, room: &mut u32) -> (bool, Option<[f32; 4]>, f32) {
        let (ctx, th, w) = (c.ctx.clone(), c.th, c.w);
        self.bridge_seen(&t.id); // (a song imported and not matched yet, on screen: bridge.rs's matcher looks for it now)
        // (laid out afresh — rows_at — it comes in: the page's fade, .5 s, up from 30 % of its height, 35 ms after the
        // row over it, to the 12th)
        let e = come_in(&ctx, self.t, (n.max(1) - 1).min(12) as f32 * 0.035, 0.5);
        let mut faded = pl.clone();
        faded.multiply_opacity(e);
        let pl = &faded;
        let r = r.translate(vec2(0., (1. - e) * 0.3 * r.height()));
        let fs = (0.022 * w).clamp(20., 30.);
        let tt = r.top() + 10. + (56. - (1.05 * fs + 5. + 16.)) * 0.5; // (the name and the line under it, in the middle of the row's 56)
        let hr = ui::hit(ui, key, r.intersect(clip), &format!("Play {}", t.title));
        if !any_held {
            self.near(&hr, t); // (likely the next one played: ahead.rs)
        }
        // (under the pointer: the row in the mood's colour, its words in the page's — .25 s, CSS's ease —, moved in 14
        // — .4 s, cubic-bezier(.2, .9, .2, 1), as the page's .row)
        let lit = (hr.hovered() || hr.has_focus()) && !any_held;
        let on = crate::screen::css(&ctx, egui::Id::unique(("row-h", key)), lit, 0.25, crate::island::EASE);
        let inset = crate::screen::css(&ctx, egui::Id::unique(("row-x", key)), lit, 0.4, (0.2, 0.9, 0.2, 1.));
        let lk = look::row(pl, &th, r, if held { 0.16 } else { on }); // (a theme's own, and what its words turn to: themes/look.rs)
        if lk.is_none() {
            pl.rect_filled(Rect::from_min_max(r.min, r.max - vec2(0., 1.)), 0., fade(th.a, if held { 0.16 } else { on }));
            pl.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1., th.hair()));
        }
        let [to, to_i, to_m] = lk.unwrap_or([th.bg; 3]);
        let ink = ui::mix(th.ink, to, on);
        let ph = crate::ui::phone(w, c.h); // (a phone: no number, a smaller cover, the name further left — the page's phone rows)
        let x = r.left() + if ph { 4. } else { 12. } + 14. * inset;
        let cy = r.top() + 38.;
        if !ph {
            txt(&format!("{n:02}"), 11., Fam::Mono, ui::mix(th.a, to_i, on)).paint(pl, pos2(x, cy), Align2::LEFT_CENTER);
        }
        let pic = cover(&mut self.covers, &ctx, t, room);
        let was = self.finder.stand_in.get(&t.id).and_then(|id| crate::screen::had(&self.covers, id)); // (the picture it was shown with till now: find.rs)
        crate::screen::cover_over(pl, &th, if ph { Rect::from_min_size(pos2(x, r.top() + 14.), vec2(48., 48.)) } else { Rect::from_min_size(pos2(x + 52., r.top() + 10.), vec2(56., 56.)) }, look::corner("row img", 3.), was, pic);
        let (ti, end) = if ph { (60., 44.) } else { (126., 58.) }; // (the name from the row's left; the length from its right)
        let len = if t.dur > 0. { ui::mmss(t.dur) } else { String::new() };
        let lw = txt(&len, 11., Fam::Mono, ink).width(pl);
        txt(&len, 11., Fam::Mono, fade(ink, 0.5)).paint(pl, pos2(r.right() - end - shift, cy), Align2::RIGHT_CENTER);
        let mut tx = x + ti;
        let tw = (r.right() - end - shift - lw - 18. - tx).max(20.);
        if self.lib.is_liked(&t.id) {
            self.icons.paint(pl, &icons::HEART_ON, pos2(tx + 0.3 * fs, tt + 0.56 * fs), 0.6 * fs, ui::mix(th.a, to_i, on));
            tx += 0.9 * fs;
        }
        txt(&t.title, fs, Fam::SerifI, ink).ls(-0.01).el("row").max(tw - (tx - x - 126.)).paint(pl, pos2(tx, tt + 0.525 * fs), Align2::LEFT_CENTER);
        let by = format!("{} — {}", t.artist, if t.album.is_empty() { "Single" } else { &t.album }); // (the page's row: its artist as it is)
        let off = self.saved_mark(pl, t, pos2(x + ti, tt + 1.05 * fs + 5. + 8.), ui::mix(th.a, to_i, on)); // (saved on this device: its ↓ first — saved.rs)
        let off = if off > 0. { off } else { self.lyrics_mark(pl, t, pos2(x + ti, tt + 1.05 * fs + 5. + 8.), ink, ui::mix(th.a, to_i, on)) }; // (else whether it has lyrics — lyrics.rs)
        txt(&by, 10., Fam::Mono, fade(ink, 0.55)).ls(0.1).up().max(tw - off).paint(pl, pos2(x + ti + off, tt + 1.05 * fs + 5. + 8.), Align2::LEFT_CENTER);
        let mc = pos2(r.right() - if ph { 20. } else { 28. } - if self.adding().is_some() { 0. } else { shift }, r.top() + 38.5); // (adding songs: the + before it, artist.rs)
        let mut more = None;
        let (mr, col) = ui::round_in(ui, clip, &th, &format!("{key}-more"), mc, 36., &format!("Options for {}", t.title), true); // (pressed, and lit, only where it's seen: not on what's past the list's edge — Tab reaches it there too, with its row)
        if clip.contains(mc) {
            self.icons.paint(pl, &icons::MORE, mc, 16., ui::mix(col, to_m, on));
        }
        if mr.clicked() {
            more = Some([mr.rect.left(), mr.rect.top(), 36., 36.]);
        }
        (hr.clicked() && !any_held, more, on)
    }

    /// What the first openings of Library, Liked songs and Search would draw their letters for in their first frame —
    /// the pages' big names, Search's big hint, Liked songs' first rows and Search's cards of them —, laid out ahead
    /// (smooth::ahead: step `k`; false once there's no more). Only laid out, never drawn.
    pub(crate) fn first_words_ahead(&self, p: &egui::Painter, th: &Th, w: f32, h: f32, pad: f32, k: usize) -> bool {
        if k == 0 {
            for name in ["YOUR LIBRARY", "LIKED SONGS"] {
                ui::poster_lines(p, name, (0.08 * w).clamp(40., 116.), if ui::upright(w, h) { w - 2. * pad } else { w });
            }
            let fs = (0.10 * w).clamp(44., 160.);
            let font = egui::FontId::new(fs, egui::FontFamily::Name("poster".into()));
            p.ctx().fonts_mut(|f| f.layout_no_wrap("TYPE A SONG".into(), font, th.ink));
        } else if let Some(t) = self.lib.liked.get(k - 1) {
            txt(&t.title, (0.022 * w).clamp(20., 30.), Fam::SerifI, th.ink).ls(-0.01).el("row").galley(p);
            txt(&format!("{} — {}", t.artist, if t.album.is_empty() { "Single" } else { &t.album }), 10., Fam::Mono, th.ink).ls(0.1).up().galley(p);
            txt(&t.title, 17., Fam::SerifI, th.ink).ls(0.33 / 17.).lh(18.7).max(112.).galley(p);
            txt(&t.artist, 9.5, Fam::Mono, th.ink).ls(0.1).up().max(112.).galley(p);
        }
        k < self.lib.liked.len().min(20) // (the cards Search shows of them; the rows in sight are among them)
    }

    // a section's cards, in as many columns as fit (each 146 wide at least, 10 apart); how tall they came out
    #[allow(clippy::too_many_arguments)]
    fn cards(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, list: Rect, at: Pos2, inner: f32, cards: Vec<Card>, id: &str, acts: &mut Vec<Act>, room: &mut u32) -> f32 {
        let (ctx, th) = (c.ctx.clone(), c.th);
        let room_w = inner - 24.;
        let cols = (((room_w + 10.) / 156.).floor() as usize).max(1);
        let cw = (room_w - 10. * (cols - 1) as f32) / cols as f32;
        let mut y = at.y + 10.; // (the library's .albums: 10 over them)
        let mut k = 0;
        for row in cards.chunks(cols) {
            let subs: Vec<_> = row.iter().map(|card| txt(&card.sub, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().lh(15.2).wrap(cw - 16.).galley(pl)).collect();
            let names: Vec<_> = row.iter().map(|card| card_name(&card.name, th.ink).wrap(cw - 16.).el("card").galley(pl)).collect();
            let rh = (0..row.len()).map(|i| 8. + cw - 16. + 6. + ui::css_h(&names[i]).max(19.55) + 6. + ui::css_h(&subs[i]).max(15.2) + 8.).fold(0., f32::max);
            for (i, card) in row.iter().enumerate() {
                let r = Rect::from_min_size(pos2(at.x + 12. + i as f32 * (cw + 10.), y), vec2(cw, rh));
                let key = format!("card-{id}{k}");
                k += 1;
                let seen = r.intersect(list);
                // (what's in sight, and the row just past either edge, unseen: Tab reaches it, brought into view)
                if !r.intersect(list.expand2(vec2(0., rh + 11.))).is_positive() {
                    continue;
                }
                let keys = ui::keys_at(&ctx);
                let hr = ui::hit(ui, &key, seen, &card.name);
                self.folderpics_card(&ctx, seen, card, &hr); // (a place's own picture: right-clicked, or one dropped on it — folderpics.rs)
                if ui::keys_came(&ctx, keys) {
                    self.page_scroll += ui::into_view(r, list);
                }
                let held = self.folderpics_lit(&ctx, card); // (a picture file held over it, dragged: lit as under the pointer — folderpics.rs)
                let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique((&key, "h")), hr.hovered() || held, crate::cursor::secs(0.2), ease);
                look::band(&pl, &th, r, 10., on);
                let pic = Rect::from_min_size(r.min + vec2(8., 8.), vec2(cw - 16., cw - 16.));
                shadow(pl, pic, 6., 16., 40., 0.45);
                let turn = turning(&ctx, &key, hr.hovered());
                self.pic(&ctx, pl, &th, pic, card, turn, false, room);
                self.bridge_bar(pl, &th, pic, &card.act); // (a list loading: its bar over the picture — bridge/load.rs)
                pl.galley(pos2(pic.left(), ui::css_top(&names[i], pic.bottom() + 6., None)), names[i].clone(), th.ink); // (the letters where the page's are)
                pl.galley(pos2(pic.left(), ui::css_top(&subs[i], pic.bottom() + 6. + ui::css_h(&names[i]).max(19.55) + 6., None)), subs[i].clone(), th.ink(0.5));
                if hr.clicked() {
                    acts.push(card.act.clone());
                }
            }
            y += rh + 10.;
        }
        y - 10. + 22. - at.y
    }

    /// Home: the welcome — the big line, Search any song, the song playing, the hints — with the folders along its top
    /// (a choice) and what was played lately beside it (under it in a narrow window). The page's own layout: its grid,
    /// its headline's sizes, and the fitting it does when the welcome has no room (fitHome).
    /// What home shows, as its settings say: its rows (Settings › Home), its folders along its top, its daily lines, its search. Any
    /// of them changed, home as it was recedes and comes in afresh, part after part (screen.rs's stage, home_stage) — the
    /// user's word, 15 Dec: "add a smooth transition when i enable something for the home screen like they should come
    /// in a smooth and rich way" (before, its rows alone did; the rest jumped to their new places).
    pub(crate) fn home_shows(&self) -> String {
        format!("{}|{}|{}|{}", self.home_rows(), self.folders, self.store.get("netherflow.dailylines") != "Off", self.home_searching())
    }

    /// The songs home can draw frosted, told ahead (screen.rs's frost_want): the one playing (its Now playing's glass),
    /// and the cards' of its rows — the albums, what was played lately, the lists' first songs.
    pub(crate) fn frost_ahead(&self, ctx: &egui::Context) {
        let albums = self.artist_home();
        let lists: Vec<String> = self.lib.lists.iter().filter_map(|r| self.artist_card(r).map(|c| c.0.id)).take(8).collect();
        let listed = self.lib.lists.iter().filter_map(|r| self.lib.playlist(r["id"].as_str()?)).take(8).flat_map(|l| l.tracks.iter().take(4));
        let ids = self.pl.current.iter().chain(&self.lib.recent).chain(albums.iter().map(|a| &a.0)).chain(listed).map(|t| t.id.as_str());
        crate::screen::frost_want(ctx, &self.covers, ids.chain(lists.iter().map(String::as_str)));
    }

    pub fn home_stage(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, room: &mut u32, mid: Rect) {
        let (ctx, p, th, w, h, pad) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, mid.left()); // (its left line: the page's margin, or beside a layout's parts — place.rs's place_home)
        let song = self.pl.current.clone();

        // what was played lately: the albums (those played from, then those saved: artist.rs), the lists songs were picked
        // from (eight at most), the songs
        let albums: Vec<Card> = self.artist_home().into_iter().map(|(t, name, sub, act)| Card { pic: Pic::Song(t), name, sub, act }).collect();
        let mut lists: Vec<Card> = self
            .lib
            .lists
            .iter()
            .filter_map(|r| match r["k"].as_str()? {
                "liked" => self.list_card(View::Liked),
                "playlist" => self.list_card(View::Playlist(r["id"].as_str()?.to_string())),
                "saved" => self.list_card(View::Saved),
                _ => self.artist_card(r).map(|(t, round, name, sub, act)| Card { pic: if round { Pic::Round(t) } else { Pic::Song(t) }, name, sub, act }), // (an artist, an album: artist.rs; one of YouTube's lists: with streaming)
            })
            .take(8)
            .collect();
        let songs: Vec<Card> = self.lib.recent.iter().enumerate().map(|(i, t)| Card { pic: Pic::Song(t.clone()), name: t.title.clone(), sub: t.artist.clone(), act: Act::PlayRecent(i) }).collect();
        let wide = w >= 1000.;
        // (a row's height for its cards 4/5 the size a row `sh` tall and `rw` wide would hold, at the user's word ("make
        // them kinda small"): its heading's 24.8 over them, and the room they need)
        let small = |sh: f32, rw: f32| 24.8 + 18. + ((crate::carousel::fit(rw, sh - 24.8) * 0.8).round() * crate::carousel::TALL).round();
        let low = small(186.9, mid.width()); // (under the welcome)
        // (which of them, as Settings › Home says: both, one or none — none, the welcome has home to itself)
        let pick = self.home_rows();
        let (with_albums, with_songs) = (matches!(pick, "Albums and songs" | "Albums"), matches!(pick, "Albums and songs" | "Songs"));
        let mut strips: Vec<(&str, Vec<Card>)> = Vec::new();
        if h > 640. {
            if wide {
                if with_albums {
                    strips.push(("Albums", albums));
                }
                if with_songs {
                    strips.push(("Recently played", songs));
                }
            } else if with_albums && with_songs {
                lists.truncate(4);
                lists.extend(songs);
                strips.push(("Recently played", lists));
            } else if with_songs {
                strips.push(("Recently played", songs));
            } else if with_albums {
                strips.push(("Albums", albums));
            }
            strips.retain(|s| !s.1.is_empty());
        }
        // the sizes of the welcome's parts under its headline (the headline's own height for its size: its two lines at the
        // page's line-height, .88 or a theme's — themes.rs)
        let lh = crate::themes::msg_lh();
        let dh = 2. * lh + 0.046;
        let f = (0.03 * w).clamp(26., 42.);
        let f2 = (0.02 * w).clamp(18., 26.);
        let ll = lbl("Press", th.ink).lh_for(16.8); // (a .lbl's line: 16.8, a theme's its own — Blocks' 17 px at 1.25)
        // (the song playing: its name and its artist as the player has them — the name in the serif's italic, the artist in
        // the player's capitals (the user's own face there, if they've one: fonts::own) under it, 2 apart —, as tall as its
        // cover at least. On its glass, as much round it on every side — 12, less in a short window)
        let ns = (0.75 * f2).round().clamp(15., 20.);
        fn now_name(s: &str, ns: f32) -> ui::Txt<'_> {
            txt(s, (1.5 * ns).round(), Fam::SerifI, Color32::WHITE).ls(-0.015)
        }
        fn now_by(s: &str) -> ui::Txt<'_> {
            lbl(s, Color32::WHITE).el("artist").w(400.).size(11.)
        }
        let now_h = (now_name("A", ns).galley(&p).size().y + 2. + now_by("A").galley(&p).size().y).max(46.);
        let pd = (0.015 * h).clamp(8., 12.);
        // (Settings › Daily lines Off: no big lines, the rest in the middle on its own; the hint on the first ten opens only)
        let (lines, hint) = (self.store.get("netherflow.dailylines") != "Off", hint_shown() && !cfg!(target_os = "android")); // (its keys: none on a phone)
        // (Search on home: a field — home_search —, larger with no big lines over it; small, at the user's word ("make
        // the search in the home screen kinda small"))
        let search = if self.home_searching() { search_look() } else { SearchLook::None }; // (Settings › Search on Home)
        let sh = if search == SearchLook::None { 0. } else { (if lines { 1. } else { 1.3 } * f).round().max(34.) };
        let rest = if lines { 0.045 * h } else { 0. } + sh + if song.is_some() { 0.032 * h + now_h + 0.4 * pd } else { 0. } + 0.024 * h + if hint { ll + 0.035 * h } else { 0. } + ll;
        let fh = if self.folders { 168.1 } else { 0. };
        // (under the welcome only when there's room for both with the headline at its smallest: half a row of cards helps
        // nobody; beside it there's always room)
        if !wide && mid.height() - 24. - fh - strips.len() as f32 * low < dh * 28. + rest {
            strips.clear();
        }
        let rh = strips.len() as f32 * low;
        let beside = if wide && rh > 0. { (0.42 * mid.width()).min(600.) } else { 0. };
        let under = if beside > 0. { 0. } else { rh };

        // the headline's size: the page's rules, then smaller until the welcome fits what's left (three tries, as it does)
        let mut sz = if self.folders && (song.is_some() || beside == 0.) {
            (0.11 * w).min(0.16 * mid.height()).clamp(44., 190.)
        } else if beside > 0. {
            (0.075 * w).min(0.14 * h).clamp(44., 170.)
        } else if song.is_some() {
            (0.15 * w).min(0.24 * mid.height()).clamp(56., 240.)
        } else {
            crate::themes::msg_size(w).unwrap_or((0.15 * w).clamp(40., 240.)) // (a theme's own, where the page's rule for it wins: themes.rs)
        };
        let (msg, em, _, ek, ef) = self.theme_msg(); // (a theme's own big line: themes.rs)
        let deck_w = if beside > 0. { mid.width() - 56. - beside } else { mid.width() };
        // (no theme with a line of its own: the hour's — home_line — its headline on one line, as wide as the deck at
        // most: smaller till it is)
        let (themed, em_lh) = (self.theme().is_some(), crate::themes::msg_em_lh());
        // (what it shows changed — Settings › Home, its folders, its daily lines: home_shows —: what it showed recedes
        // first — screen.rs's stage —,
        // then it comes in afresh, its parts one after another as when it's shown; the two never seen together, its big
        // line never over itself)
        let (shows, sig) = (egui::Id::unique("home-shows"), self.home_shows());
        let was = ctx.data(|d| d.get_temp::<(String, f64)>(shows));
        if was.as_ref().is_some_and(|w| w.0 != sig) {
            ctx.data_mut(|d| d.remove::<(bool, f64)>(egui::Id::unique("home-in")));
        }
        let t0 = home_in(&ctx, true, self.t);
        let changed = match &was {
            Some((w, at)) if *w == sig => *at,
            Some(_) => t0,
            None => f64::NAN,
        };
        ctx.data_mut(|d| d.insert_temp(shows, (sig, changed)));
        // (its coming in after that change waits till what went is gone: 0.4 s on smooth.rs's Own spring, 2.5 % of it left)
        let hold = if changed == t0 && crate::cursor::motion() { 0.4 } else { 0. };
        let hour = !themed;
        let (msg, em) = if hour { home_line(&ctx, t0) } else { (msg, em) };
        let one = |mut sz: f32| {
            for _ in 0..4 {
                let wd = txt(msg, sz, Fam::Poster, th.ink).ls(0.005).up().el("msg").width(&p);
                if !hour || wd <= deck_w {
                    break;
                }
                sz *= deck_w / wd * 0.995;
            }
            sz
        };
        sz = one(sz);
        // (the hour's line under it: on one line where that takes 4/5 of its size or more, else on two, broken where the
        // two come nearest one width — never a word left alone under the rest)
        let em = if hour && txt(em, sz * ek, ef, th.a).ls(-0.035).el("msg-em").width(&p) * 0.8 > deck_w {
            let wd = |s: &str| txt(s, sz * ek, ef, th.a).ls(-0.035).el("msg-em").width(&p);
            let words: Vec<&str> = em.split(' ').collect();
            let two = |i: usize| (words[..i].join(" "), words[i..].join(" "));
            (1..words.len()).min_by(|&a, &b| { let ((a1, a2), (b1, b2)) = (two(a), two(b)); wd(&a1).max(wd(&a2)).total_cmp(&wd(&b1).max(wd(&b2))) }).map_or(em.to_string(), |i| { let (a, b) = two(i); format!("{a}\n{b}") })
        } else {
            em.to_string()
        };
        let rows = em.lines().count();
        // (its two lines each on as many as the deck's width takes, as the page's headline wraps — a wide theme face's
        // first line is wider than the window at the size for a song playing. The second's lines as the page's: the
        // first's line and the em's own box on one baseline, as tall as the two need — a theme's em is a face of its own,
        // larger or smaller; NetherFlow's own as measured from the page. Back: the two, how many lines each, how far the
        // second's words are below the first's lines, and the height of all)
        let big = |sz: f32| {
            let l = lh * sz;
            let t1 = txt(msg, sz, Fam::Poster, th.ink).ls(0.005).up().el("msg").wrap(deck_w).lh(l);
            let mut t2 = txt(&em, sz * ek, ef, crate::themes::msg_em(th.a)).ls(-0.035).el("msg-em").wrap(deck_w);
            // (the hour's: as wide as the deck at most — smaller till it is)
            let widest = ui::Txt { wrap: false, max: f32::INFINITY, ..t2.clone() }.width(&p);
            if hour && widest > deck_w {
                t2 = t2.size(sz * ek * deck_w / widest * 0.995);
            }
            for _ in 0..8 {
                if !hour || t2.galley(&p).rows.len() <= rows {
                    break;
                }
                let s = t2.size * 0.97;
                t2 = t2.size(s);
            }
            let m = |t: &ui::Txt| t.galley(&p).rows.first().and_then(|r| r.glyphs.first()).map_or([0.; 3], |g| [g.font_ascent, g.font_height, g.pos.y]);
            let ([ap, hp, _], [ae, he, _], le) = (m(&t1), m(&t2), em_lh * sz * ek);
            let b2 = (ap + 0.5 * (l - hp)).max(ae + 0.5 * (le - he));
            let h2 = b2 + (hp - ap + 0.5 * (l - hp)).max(he - ae + 0.5 * (le - he));
            // (on two lines, each as tall as its size — the first's letters where one line's would be, the second's clear of them)
            let l2 = if hour && t2.galley(&p).rows.len() > 1 { l.max(t2.size) } else { l };
            let (t2, h2, drop) = if themed { let t2 = t2.lh(h2); let d = b2 - m(&t2)[2]; (t2, h2, d) } else { (t2.lh(l2), l2 + 0.046 * sz, 0.052 * sz - 0.5 * (l2 - l)) };
            let n = [t1.galley(&p).rows.len() as f32, t2.galley(&p).rows.len() as f32];
            (t1, t2, n, drop, n[0] * l + n[1] * h2)
        };
        let room_h = mid.height() - 24. - fh - under;
        for _ in 0..if lines { 3 } else { 0 } {
            let hh = big(sz).4;
            let over = hh + rest - room_h;
            if over <= 1. {
                break;
            }
            sz = one((sz * (1. - over / hh).max(0.3)).max(28.));
        }
        let (t1, t2, n, drop, hh) = big(sz);
        let hh = if lines { hh } else { 0. };
        let row = Rect::from_min_max(pos2(mid.left(), mid.top() + fh), pos2(mid.right(), mid.bottom() - under));

        // ---------- the welcome, in the middle of what's left ----------
        // (no room even at its smallest — a short window with the folders on: it starts under them, cut at the stage's foot)
        let deck_h = hh + rest;
        let mut y = (row.center().y - deck_h * 0.5).max(row.top());
        let whole = p.clone();
        let p = p.with_clip_rect(Rect::from_min_max(pos2(0., mid.top()), pos2(w, mid.bottom().max(y + hh + 0.045 * h + f + 12.))));
        // (home shown afresh — Esc twice, its button, the app opened, a song left it —: its parts settle in one after
        // another, top to bottom — the folders, the big line, its second line, Search any song, the song playing, the
        // hints, what was played lately beside them —, each faded in and risen a little: home_part)
        let since = home_clock(&ctx, t0, self.t) - hold;
        let come = |k: f32| home_part(since, k, c.ppp);
        // (what's under the big lines comes once they've mostly come: .55 s on, 90 ms apart — Search, the song, the hint,
        // the name, the rows under; without them, at once, as before)
        let after = if lines && crate::cursor::motion() { 0.55 } else { 0. };
        let (f0, s0) = (self.folders as u8 as f32, song.is_some() as u8 as f32); // (the folders first; the song playing, if there is one)
        let under_in = |k: f32| home_part(since - after - 0.04 * (k - f0 - 2.).max(0.), k, c.ppp);
        if since < 2.5 {
            ctx.request_repaint();
        }
        // (Redline leans the two as one, about their middle — themes.rs)
        let (k, cy, y2) = (crate::themes::lean(), y + 0.5 * hh, y + n[0] * lh * sz + drop);
        let y1 = ui::css_top(&t1.galley(&p), y, None); // (the big line's letters where the page's are)
        let at = [pos2(pad + k * (cy - y - 0.5 * n[0] * lh * sz), y1), pos2(pad + k * (cy - y2 - 0.5 * t2.galley(&p).size().y), y2)];
        // (the big line and its second, letter by letter — letters_in —: the second .28 s after the first, on its spring;
        // exactly in place at the end, crisp; less motion: faded in and risen as the rest)
        let still = !crate::cursor::motion();
        for (i, (t, at)) in [(&t1, at[0]), (&t2, at[1])].into_iter().enumerate().filter(|_| lines) {
            if still {
                let (a, dy) = come(f0 + i as f32);
                let mut pm = p.clone();
                pm.multiply_opacity(a);
                t.paint(&pm, at + vec2(0., dy), Align2::LEFT_TOP);
            } else if !letters_in(&p, t, at, since - 0.05 * f0 - 0.28 * i as f32, i == 1, c.ppp) {
                t.paint(&p, at, Align2::LEFT_TOP);
            }
        }
        if lines {
            y += hh + 0.045 * h;
        }
        let sw = if lines { (0.26 * w).max(320.) } else { (0.34 * w).max(380.) }.min(deck_w).min(mid.width()); // (Search's width; the song playing's at most)
        if search != SearchLook::None {
            let (up, dy) = under_in(f0 + 2.);
            if let Some(a) = self.home_search(ui, c, Rect::from_min_size(pos2(pad, y), vec2(sw, sh)), up, dy, !lines) {
                acts.push(a);
            }
            y += sh;
        }
        if let Some(t) = &song {
            // the song playing, a tap back to it: its cover, then its name and its artist as the player has them (the user's
            // pick of three, 15 Dec: "Like the player") — the name in the serif's italic, the artist in the player's capitals
            // under it, white, a faint shadow a pixel and two down —, on its cover's glass (now_panel)
            y += 0.032 * h;
            // (the glass's own edge on the page's left line — the big lines', Search's, the hint's —, no wider than Search,
            // 6 more after the words than before them: a long name ends in "…" there, as the cards' do)
            let most = (sw - 60. - 2. * pd - 6.).max(80.);
            let g1 = now_name(&t.title, ns).max(most).galley(&p);
            let g2 = (!t.artist.is_empty()).then(|| now_by(&t.artist).max(most).galley(&p));
            // (restored at start and not played yet this run: the song last played; once it plays, paused too, the one playing)
            let said = if self.resume.is_some() { "Back to the song last played" } else { "Back to the song playing" };
            let tw = g1.size().x.max(g2.as_ref().map_or(0., |g| g.size().x));
            // (its corners the cover's and that much round it — pressed anywhere on it)
            let panel = Rect::from_min_size(pos2(pad, y - pd), vec2(2. * pd + 60. + tw + 6., now_h + 2. * pd));
            let r = ui::hit(ui, "home-now", panel, said);
            let (up, dy) = under_in(f0 + 3.);
            let mut p = p.clone();
            p.multiply_opacity(up);
            let yn = y + dy;
            let pic = cover(&mut self.covers, &ctx, t, room);
            self.now_panel(&p, &th, panel.translate(vec2(0., dy)), 10. + pd, t, pic);
            let cr = Rect::from_min_size(pos2(pad + pd, yn + 0.5 * (now_h - 46.)), vec2(46., 46.));
            cover_at(&p, &Th { ink: Color32::WHITE, ..th }, cr, 10., pic); // (its place till it comes: a light square on the dark glass, in every theme)
            p.rect_stroke(cr, 10., Stroke::new(1., Color32::from_black_alpha(90)), StrokeKind::Inside);
            // (the two lines in the block's middle, on whole pixels)
            let px = |v: f32| (v * c.ppp).round() / c.ppp;
            let bh = g1.size().y + g2.as_ref().map_or(0., |g| 2. + g.size().y);
            let (x, ya) = (px(pad + pd + 60.), px(yn + 0.5 * (now_h - bh)));
            let yb = px(ya + g1.size().y + 2.);
            for (o, col) in [(1., Color32::from_black_alpha(70)), (2., Color32::from_black_alpha(30)), (0., Color32::WHITE)] {
                p.galley_with_override_text_color(pos2(x, ya + o / c.ppp), g1.clone(), col);
                if let Some(g) = &g2 {
                    p.galley_with_override_text_color(pos2(x, yb + o / c.ppp), g.clone(), if o == 0. { Color32::from_white_alpha(190) } else { col });
                }
            }
            if r.clicked() {
                acts.push(Act::Home(false));
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique("np-fly"), (cr, self.t))); // (its cover flies into the stage: cover.rs's np_fly)
                self.note("now playing pressed".into());
            }
            y += now_h + 0.4 * pd; // (its glass reaches pd under it: as much clear under it as over it)
        }
        y += 0.024 * h;
        let (dim, acc) = (th.ink(0.5), fade(th.a, 0.5));
        if hint {
            let (a, dy) = under_in(f0 + 3. + s0);
            let mut ph = p.clone();
            ph.multiply_opacity(a);
            ui::row(&ph, pos2(pad, y + dy + 0.5 * ll), &[lbl("Press", dim), lbl("/", acc).w(500.), lbl("to search |", dim), lbl("F", acc).w(500.), lbl("for full screen", dim)], lbl(" ", dim).space(&p)); // (a space between, as the page's words)
            y += ll + 0.035 * h;
        }
        let (a, dy) = under_in(f0 + 3. + s0 + hint as u8 as f32);
        let mut ph = p.clone();
        ph.multiply_opacity(a);
        lbl("© 2026 Volodya.rua", dim).paint(&ph, pos2(pad, y + dy + 0.5 * ll), Align2::LEFT_CENTER); // (Terms, Privacy, Licenses: About's tabs, from the name up top)

        // ---------- the folders: Liked songs, Downloads, each playlist — along the top ----------
        if self.folders {
            let mut cards: Vec<Card> = self.list_card(View::Liked).into_iter().collect();
            cards.extend(self.list_card(View::Saved));
            cards.extend(self.lib.playlists.iter().filter_map(|l| self.list_card(View::Playlist(l.id.clone()))));
            self.strip(ui, c, Rect::from_min_size(mid.min, vec2(mid.width(), fh)), pos2(mid.left() + 2., mid.top() + 4.), 12., cards, "f", 0, come(0.), acts, room);
        }

        // ---------- played lately: beside the welcome (in the middle of its height), or under it — each a carousel
        // (carousel.rs), beside the welcome as tall as its room leaves them ----------
        let (x0, seen) = if beside > 0. { (mid.right() - beside, row) } else { (mid.left(), mid) };
        let sh = if beside > 0. && !strips.is_empty() { small(((row.height() - 16.) / strips.len() as f32).min(beside * 0.62).clamp(186.9, 340.).floor(), mid.right() - x0) } else { low };
        let rh = strips.len() as f32 * sh;
        let mut y = if beside > 0. { row.center().y - rh * 0.5 } else { mid.bottom() - rh };
        for (k, (title, cards)) in strips.into_iter().enumerate() {
            // (beside the welcome: in with its second line; under it: after the rest)
            let (up, dy) = if beside > 0. { come(k as f32 + f0 + 1.) } else { under_in(k as f32 + f0 + 4. + s0 + hint as u8 as f32) };
            let mut pr = whole.with_clip_rect(seen);
            pr.multiply_opacity(up);
            lbl(title, th.a).paint(&pr, pos2(x0 + 2., y + dy + 6. + 8.4), Align2::LEFT_CENTER);
            let area = Rect::from_min_max(pos2(x0, y + 24.8), pos2(mid.right(), y + sh));
            let column = Rect::from_min_max(pos2(x0, seen.top()), seen.max);
            self.carousel(ui, c, area, column, cards, if title == "Albums" { "a" } else { "b" }, (up, dy), acts, room); // (each row its own, whichever is shown)
            y += sh;
        }
    }

    /// Home's Now playing panel, `r`, as home's cards' glass at their foot (the user's picture of one, 15 Dec): the song's
    /// cover blurred (its strongest frosted copy: screen.rs's cover_frost), its foot cut to the panel's shape — never
    /// stretched —, darkened in its own deep colour as a card's is under its words (carousel.rs's deep_tint, by its lower
    /// quarters): its white words read on any cover, in every theme. Under it the mood's two colours, deep, alone till the
    /// cover comes (and for a song with none), the glass fading in over them as the cover does; a card's thin blackish
    /// border round it. In Glass a piece of it, coloured in that same deep colour.
    fn now_panel(&self, p: &egui::Painter, th: &Th, r: Rect, rad: f32, t: &Track, pic: Option<(egui::TextureId, Rect)>) {
        let own = crate::screen::cover_quarters(&self.covers, &t.id).map_or(ui::mix(th.a, th.b, 0.5), |q| ui::mix(q[2], q[3], 0.5));
        if look::piece(p, r, rad, fade(ui::mix(own, Color32::BLACK, 0.35), 0.72), 0., 1.) {
            return;
        }
        p.rect_filled(r, rad, ui::mix(ui::mix(th.a, th.b, 0.5), Color32::BLACK, 0.5));
        if let (Some((tex, uv)), Some(fr), Some(q)) = (pic, crate::screen::cover_frost(p.ctx(), &self.covers, &t.id), crate::screen::cover_quarters(&self.covers, &t.id)) {
            // (its foot as wide as the square, as tall for that as the panel; never brighter than .72 in any colour — what
            // its lower quarters come to, made fuller as the frost makes them —: a vivid cover's glass stays glass, not a lit
            // sign, a photograph's as it is)
            let half = 0.5 * uv.height() * r.height() / r.width();
            let band = Rect::from_min_max(pos2(uv.left(), uv.bottom() - 2. * half), uv.right_bottom());
            let tint = crate::carousel::deep_tint(q[2], q[3]);
            let e = ui::mix(q[2], q[3], 0.5);
            let e = [e.r(), e.g(), e.b()].map(|v| v as f32 / 255.);
            let l = 0.2126 * e[0] + 0.7152 * e[1] + 0.0722 * e[2];
            let most = (0..3).map(|j| (l + (e[j] - l) * crate::screen::FROSTS[4].2).clamp(0., 1.) * tint[j]).fold(0., f32::max);
            let k = (0.72 / most.max(1e-3)).min(1.);
            let m = tint.map(|v| (v * k * 255.).round() as u8);
            p.add(RectShape::filled(r, rad, Color32::from_rgb(m[0], m[1], m[2]).gamma_multiply(crate::smooth::seen(tex))).with_texture(fr[4], band));
        }
        p.rect_stroke(r, rad, Stroke::new(1., Color32::from_rgba_unmultiplied(36, 36, 40, 235)), StrokeKind::Inside);
    }

    /// Home's Search (the user's "make it better", then "no glow or anything and make it so that i can type in it and
    /// when i hit enter it should go to the search"): a field of dark glass with the mood's colour in it, the magnifier at
    /// its left, what to look for cycling in it while it's empty — each line rising in as the last rises away —, the '/'
    /// key at its right. Typed in where it is (a press on it, or '/'); Enter: Search, for what was typed (nothing typed:
    /// Search, its box taking the keys); Esc: emptied. `Line`: the words on a line, no box.
    #[allow(clippy::too_many_arguments)]
    fn home_search(&mut self, ui: &mut egui::Ui, c: &Cx, r: Rect, up: f32, dy: f32, big: bool) -> Option<Act> {
        let (ctx, th) = (c.ctx.clone(), c.th);
        let (id, qid) = (egui::Id::unique("home-q"), egui::Id::unique("home-q-text"));
        let hit = ui::hit(ui, "cta", r, "Search any song (/)");
        let mut p = c.p.clone();
        p.multiply_opacity(up);
        let r = r.translate(vec2(0., dy));
        let (h, t) = (r.height(), self.t as f32);
        let fs = (h * if big { 0.4 } else { 0.42 }).round();
        // (its edge lit while it's typed in, easing over .3 s each way — as Search's own line)
        let lit = ctx.animate_bool_with_time_and_easing(egui::Id::unique("home-q-lit"), ctx.memory(|m| m.has_focus(id)), crate::cursor::secs(0.3), ease);
        // (no box, at the user's word ("i just want the line", 15 Dec): a line under it, lit while it's typed in — no glow;
        // the magnifier at its left)
        p.hline(r.x_range(), r.bottom() - 1.5, Stroke::new(1., ui::mix(fade(th.a, 0.4), th.a, lit)));
        self.icons.paint(&p, &icons::SEARCH, pos2(r.left() + h * 0.22, r.center().y), h * 0.34, ui::mix(th.a, th.ink, 0.4));
        let x0 = r.left() + h * 0.55;
        let xr = r.right() - h * 0.95;
        let mut q: String = ctx.data_mut(|d| d.get_temp(qid)).unwrap_or_default();
        if q.is_empty() {
            // what to look for: one after another, the one going rising away as the next rises in (0.6 s, eased)
            let (n, k) = ((t / 3.5).floor() as usize, (t / 3.5).fract() * 3.5);
            let e = ease(((k - 2.9) / 0.6).clamp(0., 1.));
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(x0 - 2., r.top() + 2.), pos2(xr, r.bottom() - 2.)).intersect(p.clip_rect()));
            for (i, (a, off)) in [(1. - e, -e), (e, 1. - e)].into_iter().enumerate() {
                if a <= 0.004 {
                    continue;
                }
                let mut pw = clip.clone();
                pw.multiply_opacity(a);
                txt(TRY[(n + i) % TRY.len()], fs, Fam::SerifI, th.ink(0.62)).ls(-0.01).paint(&pw, pos2(x0, (r.center().y + off * 0.45 * h).round()), Align2::LEFT_CENTER);
            }
            if e > 0. && e < 1. {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f32((2.9 - k).max(0.02)));
            }
        }
        // the '/' key at its right
        let kc = pos2(r.right() - h * 0.3, r.center().y);
        let kr = Rect::from_center_size(kc, vec2(h * 0.46, h * 0.46));
        if !cfg!(target_os = "android") {
            p.rect_filled(kr, h * 0.12, fade(Color32::BLACK, 0.3));
            p.rect_stroke(kr, h * 0.12, Stroke::new(1., fade(th.ink, 0.28)), StrokeKind::Inside);
            txt("/", (h * 0.26).round(), Fam::Mono, th.ink(0.85)).paint(&p, kc, Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        // the words typed, in the field itself: '/' puts the caret there (taken here, so it's not Search's '/' — screen.rs
        // reads the keys after home is drawn; with a panel, a menu or the name box open, '/' is still Search's)
        let free = self.panel.is_none() && self.menu.is_none() && self.ask.is_none() && !ctx.text_edit_focused();
        let slash = free && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Slash));
        if slash {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(s) if s == "/")));
        }
        // (typed in the hint's own face and size — the user's own face too, when one's picked: fonts.rs)
        let fmt = txt("", fs, Fam::SerifI, th.ink).ls(-0.01).format();
        let mut face = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _w: f32| ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(text.as_str().to_owned(), fmt.clone())));
        let lh = ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section("A".into(), fmt.clone()))).size().y;
        let field = Rect::from_min_max(pos2(x0, r.center().y - 0.5 * lh), pos2(xr, r.center().y + 0.5 * lh));
        let resp = ui
            .scope(|ui| {
                field_look(ui, &th);
                ui.set_opacity(up);
                ui.put(field, egui::TextEdit::singleline(&mut q).id(id).layouter(&mut face).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()))
            })
            .inner;
        if slash || (hit.clicked() && !resp.has_focus()) {
            resp.request_focus();
        }
        let (enter, esc) = ctx.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        let mut go = None;
        if resp.lost_focus() && enter {
            let words = std::mem::take(&mut q).trim().to_string();
            go = Some(if words.is_empty() { Act::Open(View::Search) } else { Act::Find(words) });
        } else if resp.lost_focus() && esc {
            q.clear();
        }
        ctx.data_mut(|d| d.insert_temp(qid, q));
        go
    }

    // a row of home's small cards (112 wide, side by side), cut at its box; the wheel moves it along. come: how far in
    // it's come as home shows (its opacity, and how far under its place it still is)
    #[allow(clippy::too_many_arguments)]
    fn strip(&mut self, ui: &mut egui::Ui, c: &Cx, clip: Rect, at: Pos2, gap: f32, cards: Vec<Card>, id: &str, k: usize, come: (f32, f32), acts: &mut Vec<Act>, room: &mut u32) {
        let (ctx, th) = (c.ctx.clone(), c.th);
        if !clip.is_positive() {
            return;
        }
        let (clip, at) = (clip.translate(vec2(0., come.1)), at + vec2(0., come.1));
        let mut pl = c.p.with_clip_rect(clip);
        pl.multiply_opacity(come.0);
        let most = (cards.len() as f32 * (112. + gap) - gap - (clip.right() - at.x) + 2.).max(0.);
        self.strips[k] = self.strips[k].clamp(0., most);
        for (i, card) in cards.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(at.x + i as f32 * (112. + gap) - self.strips[k], at.y), vec2(112., 154.1));
            let seen = r.intersect(clip);
            // (in sight, and the card just past either side, unseen: Tab reaches it, and given the keys it's moved into view)
            if !r.intersect(clip.expand2(vec2(112. + gap, 0.))).is_positive() {
                continue;
            }
            let key = format!("s{id}{i}");
            let keys = ui::keys_at(&ctx);
            let hr = ui::hit(ui, &key, seen, &card.name);
            match &card.pic {
                Pic::Song(t) => self.near(&hr, t),
                _ => self.near_page(&hr, || card.act.clone()),
            }
            if ui::keys_came(&ctx, keys) {
                let side = (r.right() - clip.right()).max(0.) - (clip.left() - r.left()).max(0.);
                self.strips[k] = (self.strips[k] + side).clamp(0., most);
            }
            let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique((&key, "h")), hr.hovered(), crate::cursor::secs(0.2), ease);
            look::band(&pl, &th, r, 10., on);
            let pic = Rect::from_min_size(r.min + vec2(6., 6.), vec2(100., 100.));
            // (the first's and the last's whole too, past the row's ends; one going out there cut with its shade)
            let out = (clip.left() - pic.left()).max(pic.right() - clip.right()).clamp(0., 6.) / 6.;
            shadow(&crate::ui::whole(&pl, pic, pic.expand(20. * (1. - out))), pic, 6., 16., 40., 0.45);
            let turn = turning(&ctx, &key, hr.hovered());
            self.pic(&ctx, &pl, &th, pic, &card, turn, true, room);
            txt(&card.name, 13., Fam::SerifI, th.ink).ls(0.025).max(100.).line(&pl, pos2(pic.left(), pic.bottom() + 6.), 14.95); // (its line 1.15 its size, the letters where the page's are)
            txt(&card.sub, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().max(100.).paint(&pl, pos2(pic.left(), pic.bottom() + 6. + 14.9 + 6. + 7.6), Align2::LEFT_CENTER);
            if hr.clicked() {
                acts.push(card.act);
            }
        }
        // (arrows at its ends, the wheel, a drag: hrow.rs)
        let free = self.menu.is_none() && self.ask.is_none() && !over_panel(&ctx);
        let mut o = self.strips[k];
        crate::hrow::run(ui, &th, &format!("hs{id}{k}"), clip, at.y + 6. + 50., &mut o, most, free, come.0);
        self.strips[k] = o;
    }

    /// What opens over any screen: a song's options, the box that asks for a name.
    /// A song's options (⋯): its icon, its words, what it says at its end, what it does — or, `lists`, the playlists to add it to.
    pub(crate) fn song_menu(&self, m: &Menu, items: &mut Vec<(&'static icons::Icon, String, String, Act)>) {
        if m.lists {
            items.push((&icons::BACK, "Back".into(), String::new(), Act::SongMenu(Menu { lists: false, ..m.clone() })));
            for l in &self.lib.playlists {
                let has = l.tracks.iter().any(|x| x.id == m.t.id);
                items.push((if has { &icons::CHECK } else { &icons::PLUS }, l.name.clone(), l.tracks.len().to_string(), if has { Act::RemoveFrom(l.id.clone(), m.t.id.clone()) } else { Act::AddTo(l.id.clone(), m.t.clone()) }));
            }
            items.push((&icons::PLUS, "New playlist…".into(), String::new(), Act::AskName(Ask { title: "New playlist", action: "Create", value: String::new(), song: Some(m.t.clone()), rename: None, fresh: true })));
        } else {
            if self.pl.current.as_ref().is_none_or(|x| x.id != m.t.id) {
                items.push((&icons::PLAY_NEXT, "Play next".into(), String::new(), Act::Enqueue(m.t.clone(), true)));
                items.push((&icons::QUEUE, "Add to queue".into(), String::new(), Act::Enqueue(m.t.clone(), false)));
            }
            items.push((&icons::PLUS, "Add to playlist".into(), "›".into(), Act::SongMenu(Menu { lists: true, ..m.clone() })));
            self.saved_menu(&m.t, items);
            self.own_menu(&m.t, items); // (Edit song, for a song file: ownsongs.rs)
            if let Some(l) = m.list.as_ref().and_then(|id| self.lib.playlist(id)) {
                items.push((&icons::MINUS, format!("Remove from {}", l.name), String::new(), Act::RemoveFrom(l.id.clone(), m.t.id.clone())));
            }
            // ·
            self.artist_menu(&m.t, items);
            // ·
            self.radio_menu(&m.t, items);
            self.artist_source_menu(&m.t, items); // (Open on YouTube: artist.rs)
            self.story_menu(&m.t, items); // (Make a story: story.rs)
            // (Repeat a part before Go to artist, as the page orders them)
            let part = items.iter().position(|x| matches!(x.3, Act::Radio(crate::radio::Act::Part(_))));
            if let (Some(to), Some(at)) = (items.iter().position(|x| x.1 == "Go to artist"), part) {
                let x = items.remove(at);
                items.insert(to.min(at), x);
            }
        }
    }

    pub fn over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>) {
        let (ctx, p, th, w, h) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h);
        home_in(&ctx, self.home || self.pl.current.is_none(), self.t); // (whether home is shown, a page over it or not: home_stage)

        // ---------- a song's options (⋯): by the button that opened them, kept on the screen ----------
        // (opened, it fades in over 0.2 s, as the page's .smenu — not again for its playlists' page)
        if let Some(m) = self.menu.clone() {
            let t0 = crate::settings::since(&ctx, ("song-menu", m.t.id.as_str()), self.t);
            let shown = ((self.t - t0) / 0.2).clamp(0., 1.) as f32; // (it comes in as one layer: smooth.rs)
            if shown < 1. {
                ctx.request_repaint();
            }
            let mut items: Vec<(&'static icons::Icon, String, String, Act)> = Vec::new();
            self.song_menu(&m, &mut items);
            let mw = (w - 16.).min(300.);
            // (the page's .sm-head: 8 + 24.15 + 3 + 16.8 + 10, its line, 4 under it; then the grid's 2. Each .mi: 36.8 and 2)
            let head = if m.lists { 0. } else { 66.95 + 2. };
            let content = 16. + head + items.len() as f32 * 38.8 - 2.;
            let mh = content.min(440f32.min(h - 16.));
            let by = Rect::from_min_size(pos2(m.by[0], m.by[1]), vec2(m.by[2], m.by[3]));
            let left = (by.right() - mw).min(w - mw - 8.).max(8.);
            let top = if by.bottom() + 6. + mh <= h - 8. { by.bottom() + 6. } else { (by.top() - 6. - mh).max(8.) };
            let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
            // (pressed anywhere else: closed — the press still does what it lands on)
            if ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|at| !r.contains(at) && !by.contains(at)) {
                self.menu = None;
            }
            if !crate::themes::look::frost(c, &p, r, 16., 1.) {
                shadow(&p, r, 16., 30., 80., 0.6);
                p.rect_filled(r, 16., fade(th.bg, 0.96));
                p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
            }
            ui.interact(r, egui::Id::unique("song-menu"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
            // (taller than that: it scrolls, as the page's overflow-y — its bar taking 10 px of the width)
            let most = (content - mh).max(0.);
            let sid = egui::Id::unique(("song-menu-y", m.t.id.as_str(), m.lists));
            let mut sy = ctx.data(|d| d.get_temp::<f32>(sid)).unwrap_or(0.);
            if most > 0. && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
                sy -= ctx.input(|i| i.smooth_scroll_delta.y);
            }
            let sy = sy.clamp(0., most);
            ctx.data_mut(|d| d.insert_temp(sid, sy));
            let iw = mw - 16. - if most > 0. { 10. } else { 0. };
            let pm = p.with_clip_rect(r.shrink(1.));
            let mut y = r.top() + 8. - sy;
            // (the whole menu is the page's .lbl: its words small capitals, widely spaced)
            if !m.lists {
                txt(&m.t.title, 21., Fam::SerifI, th.ink).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y + 8. + 12.075), Align2::LEFT_CENTER);
                lbl(&m.t.artist, th.ink(0.55)).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y + 8. + 24.15 + 3. + 8.4), Align2::LEFT_CENTER);
                pm.hline(r.left() + 8.0..=r.left() + 8. + iw, y + 62.45, Stroke::new(1., th.hair()));
                y += head;
            }
            for (i, (ic, words, end, act)) in items.into_iter().enumerate() {
                let ir = Rect::from_min_size(pos2(r.left() + 8., y), vec2(iw, 36.8));
                y += 38.8;
                let seen = ir.intersect(r.shrink(1.));
                if !seen.is_positive() {
                    continue;
                }
                let hr = ui::hit(ui, &format!("mi{i}"), seen, &words);
                let on = crate::screen::css(&ctx, egui::Id::unique(("mi-h", i)), hr.hovered(), 0.2, crate::island::EASE); // (.mi: .2 s, CSS's ease)
                let mut pm = pm.clone(); // (a line that only says how far a song's saving is: dimmed, as the page's disabled one)
                pm.multiply_opacity(if act == Act::Saved(crate::saved::Act::Nothing) { 0.45 } else { 1. });
                let ink = menu_row(&pm, &th, ir, on);
                self.icons.paint(&pm, ic, pos2(ir.left() + 19., ir.center().y), 16., ink);
                let ew = if end.is_empty() { 0. } else { lbl(&end, th.ink(0.5)).paint(&pm, pos2(ir.right() - 10., ir.center().y), Align2::RIGHT_CENTER).width() + 12. };
                lbl(&words, th.ink).max(ir.width() - 50. - ew).paint(&pm, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
                if hr.clicked() {
                    acts.push(act);
                }
            }
            if most > 0. {
                // (its scroll bar: the page's thin thumb in the mood's colour, 14 px in from each end)
                let track = mh - 28.;
                let len = (track * mh / content).max(24.);
                p.rect_filled(Rect::from_min_size(pos2(r.right() - 8., r.top() + 14. + (track - len) * sy / most), vec2(4., len)), 2., fade(th.a, 0.45));
            }
        }

        // ---------- the box that asks for a name: near the top, the screen dimmed behind it ----------
        let Some(mut ask) = self.ask.take() else {
            ctx.data_mut(|d| d.remove::<f64>(egui::Id::unique("ask-at")));
            return;
        };
        // (it fades in as the page's dialog does, .4 s, CSS's ease)
        let t = self.t;
        let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(egui::Id::unique("ask-at"), || t));
        let k = if !crate::cursor::motion() { 1. } else { crate::island::bez(crate::island::EASE, ((t - since) / 0.4).clamp(0., 1.) as f32) };
        let mut p = p.clone();
        p.multiply_opacity(k);
        // (the page's modal dialog: the keys are its field's, Tab goes round its own, back on what opened it when it closes)
        let ui = &mut self.kbd_modal(ui, "ask");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("ask-behind"), Sense::CLICK | Sense::DRAG);
        // (560 wide at most, its 1 px border and 28 in from it)
        let bw = (w - 32.).min(560.);
        let fs = (0.06 * w).clamp(28., 40.);
        let r = Rect::from_min_size(pos2((w - bw) * 0.5, (0.08 * h).max(14.)), vec2(bw, 58. + 16.8 + 14. + 4. + 1.15 * fs + 9. + 4. + 22. + 38.8));
        if !crate::themes::look::frost(c, &p, r, 22., 1.) {
            shadow(&p, r, 22., 40., 120., 0.7);
            p.rect_filled(r, 22., th.bg);
            p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        let kick = lbl(ask.title, th.a);
        kick.paint(&p, pos2(r.left() + 29., r.top() + 29. + 8.4), Align2::LEFT_CENTER);
        let field = Rect::from_min_size(pos2(r.left() + 29., r.top() + 29. + 16.8 + 14. + 4.), vec2(bw - 58., 1.15 * fs));
        let (at, font, ink, hint) = (field, egui::FontId::new(fs, egui::FontFamily::Name("serif-i".into())), th.ink, th.ink(0.3));
        p.hline(field.x_range(), field.bottom() + 8.5, Stroke::new(1., th.a));
        let id = egui::Id::unique("ask-name");
        if ask.fresh {
            // (just opened: the keys are its field's — asked for before it's drawn, so a key typed the moment it opens
            // isn't lost — and a name already there is selected: typing replaces it)
            ask.fresh = false;
            ctx.memory_mut(|m| m.request_focus(id));
            let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
            let end = egui::text::CCursor::new(ask.value.chars().count());
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
            st.store(&ctx, id);
        }
        let word = ask.title == crate::word::ROW; // (Your word asked for: word.rs)
        let typed = ui
            .scope(|ui| {
                ui.multiply_opacity(k);
                field_look(ui, &th);
                let edit = egui::TextEdit::singleline(&mut ask.value)
                    .id(id)
                    .font(font.clone())
                    .text_color(ink)
                    .char_limit(if ask.title == crate::extreme::mv::LINK { 400 } else { 80 })
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .hint_text(egui::RichText::new(if word { "One word" } else if ask.title == crate::paused::YOURS { "Say something" } else if ask.title == crate::extreme::mv::LINK { "Paste a video's link" } else { "Name it" }).font(font).color(hint));
                ui.put(at, edit)
            })
            .inner;
        if word && crate::word::clean(&ask.value) != ask.value {
            ask.value = crate::word::clean(&ask.value); // (one word of 10 letters at most: a space or an 11th letter isn't taken)
        }
        let entered = typed.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
        // its buttons, from the right: the one that does it (the page's looks the same with no name: it just does nothing),
        // Cancel
        let ok = lbl(ask.action, th.bg).w(500.);
        let okr = Rect::from_min_size(pos2(r.right() - 29. - ok.css_width(&p) - 40., r.bottom() - 29. - 38.8), vec2(ok.css_width(&p) + 40., 38.8));
        let has = word || !ask.value.trim().is_empty(); // (your word left empty: the picture's)
        let cw = lbl("Cancel", th.ink).width(&p);
        let cancel = link(ui, &p, "ask-cancel", pos2(okr.left() - 24. - cw, okr.center().y), "Cancel", th.ink); // (made first: Tab goes to it, then the other, as the page's)
        let okh = ui::hit(ui, "ask-ok", okr, ask.action);
        look::pill(&p, &th, okr);
        ok.paint(&p, okr.center(), Align2::CENTER_CENTER);
        self.ask = Some(ask);
        if cancel.clicked() {
            acts.push(Act::AskDone(false));
        } else if (okh.clicked() || entered) && has {
            acts.push(Act::AskDone(true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // home's line by the hour: the slots' edges and the weekend's (Friday 17:00 to Sunday 17:00); the minutes don't
    // count, so 16:59 is hour 16
    #[test]
    fn home_line_by_the_hour() {
        let (fri, sat, sun, mon) = [11, 12, 13, 14].map(|d| crate::explore::days_from(2026, 12, d)).into();
        assert_eq!(home_slot(fri, 16), (0, 2)); // Fri 16:59: a working day's afternoon
        assert_eq!(home_slot(fri, 17), (1, 3)); // Fri 17:00: the weekend's evening
        assert_eq!(home_slot(sun, 16), (1, 2)); // Sun 16:59: the weekend still
        assert_eq!(home_slot(sun, 17), (0, 3)); // Sun 17:00: a working day's evening
        assert_eq!(home_slot(mon, 4), (0, 5)); // 04:59: late night
        assert_eq!(home_slot(mon, 5), (0, 0)); // 05:00: early morning
        assert_eq!(home_slot(sat, 0), (1, 5)); // 00:00 (Saturday): the weekend's late night
        assert_eq!(home_slot(mon, 0), (0, 5));
        assert_eq!(home_slot(sun, 23), (0, 4)); // 23:59 (Sunday): a working day's night
        assert_eq!(home_slot(sat, 23), (1, 4));
        assert_eq!([7, 8, 11, 12, 20, 21].map(|h| home_slot(mon, h).1), [0, 1, 1, 2, 3, 4]);
        // (--clock's day of the week: 0 a Sunday)
        assert_eq!((3 + 4) % 7, 0);
        for w in HOME_LINES {
            for s in w {
                for (a, b) in s {
                    assert!((1..=15).contains(&a.chars().count()) && (1..=30).contains(&b.chars().count()), "{a} / {b}"); // (as long as the longest, which the pictures showed fit)
                }
            }
        }
    }
}
