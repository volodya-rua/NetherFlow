// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The mood menu as a page: the moods are a wall of colour from edge to edge, a bar each in its own colours with its name
//! down it, one run round the hues; the picked one stands open, its name the poster word. Rested on, a mood is tried on —
//! the whole app wears it till the pointer goes —; pressed, it's kept. Under the wall a column each: the themes, the
//! backgrounds, what's your own, how it all moves.
use super::*;
use crate::extreme::mv;
use crate::moods::{self, Mood};
use crate::settings::{Kind, Row};
use crate::themes::{self, Skin};
use crate::{knobs, pfind, swipe, Act};
use egui::epaint::TextShape;
use egui::{Id, Mesh, Sense, Shape};
use std::sync::OnceLock;

/// What the page keeps while it's open (spread.rs: gone as it closes).
#[derive(Default)]
pub struct State {
    turn: usize, // (the page just opened: a column more each frame, so none of them waits for it all to be set)
    want: Option<String>, // (what's jumped to, till they're all there)
    from: Vec<f32>, // (each bar's width, and last how far the wall has walked: from these to those, since when)
    to: Vec<f32>,
    since: f64,
    w: f32,
    pick: usize,
    words: String,
    at: Option<(usize, f64)>, // (the bar pointed at, and since when)
    keys: Option<usize>,      // (… by the keys)
    held: bool,               // (the wall, by the pointer)
    put: (Option<Pos2>, Option<usize>), // (where the pointer and the keys were as one was picked or the page opened: nothing's tried on till they move)
    tried: Option<Mood>,
    skin: Option<&'static Skin>, // (the theme last on: its field goes with its name still on it)
    face: usize, // (the theme the page's words were set in)
    scroll: [f32; 4], // (each column, and where it last rested)
    rest: [f32; 4],
    born: Vec<(&'static str, f64)>, // (the rows there are, each since when: a new one fades in)
    tip: String,
    pics: Vec<([u16; 2], egui::TextureHandle)>,
}
impl State {
    fn shown(&self, now: f64) -> Vec<f32> {
        let k = if crate::cursor::motion() { bez(OUT, ((now - self.since) / 0.35).clamp(0., 1.) as f32) } else { 1. };
        self.from.iter().zip(&self.to).map(|(a, b)| a + (b - a) * k).collect()
    }
}

const COLS: [&str; 4] = ["Themes", "Backgrounds", "Your own", "Motion"];
/// The rows that are your own, in their order; but for the backgrounds', every other is how it moves.
const OWN: [&str; 6] = ["Your colours", crate::word::ROW, "Your pictures", "Picture dim", "Picture blur", "Picture change"]; // (the Video link stays right under Extreme lyrics: the user's word, 21 Dec)
const LEAST: f32 = 40.; // (a bar's width, at the least: in a large window more, as its name's size)
const THIN: f32 = 6.; // (… of one that isn't what's typed)

/// The wall's bars, in order: the cover's colours, every colour in turn, the moods in one run round the hues from blue on
/// (those with next to none after them), your own.
pub(crate) fn bars() -> &'static [&'static str] {
    static LIST: OnceLock<Vec<&'static str>> = OnceLock::new();
    LIST.get_or_init(|| {
        let hue = |m: &Mood| {
            let c = egui::ecolor::Hsva::from(ui::rgb(m.a));
            (c.h - 205. / 360.).rem_euclid(1.) + (c.s < 0.2) as u8 as f32
        };
        let mut all = moods::MOODS.to_vec();
        all.sort_by(|a, b| hue(a).total_cmp(&hue(b)));
        ["Auto", moods::SWING_NAME].into_iter().chain(all.iter().map(|m| m.name)).chain(["Custom"]).collect()
    })
}

/// How wide each bar is, together the window's `w` or more: the picked one `big`, the others `least` or more, those not
/// `found` by what's typed thin, the one pointed at (`hot`) 1.8 times what it was, all the rest giving way for it.
fn widths(w: f32, big: f32, least: f32, found: &[bool], pick: usize, hot: Option<usize>) -> Vec<f32> {
    let n = found.len();
    let open = found[pick] as usize;
    let many = found.iter().filter(|f| **f).count() - open;
    let thin = n - open - many;
    let room = w - big * open as f32;
    let each = ((room - THIN * thin as f32) / many.max(1) as f32).clamp(least, big);
    let rest = ((room - each * many as f32) / thin.max(1) as f32).max(THIN);
    let mut v: Vec<f32> = (0..n).map(|i| if !found[i] { rest } else if i == pick { big } else { each }).collect();
    if let Some(h) = hot.filter(|&h| h != pick && v[h] < 0.5 * big) {
        let more = 0.8 * v[h];
        for (_, x) in v.iter_mut().enumerate().filter(|(i, _)| *i != pick && *i != h) {
            *x -= more / (n - 2) as f32;
        }
        v[h] += more;
    }
    v
}

/// What's written on a mood's colour: its own dark one or white, whichever reads.
fn inked(ground: Color32, dark: Color32) -> Color32 {
    let c = reads(ground, dark, Color32::WHITE);
    if contrast(c, ground) >= 4.5 { c } else { reads(ground, Color32::BLACK, Color32::WHITE) }
}

/// A name as wood type over `w` by `tall`, as large as it goes: two words rather on two lines a little narrower than on
/// one low one.
fn title(name: &str, w: f32, tall: f32) -> (Vec<(String, f32, f32)>, f32) {
    let ink = |t: &(Vec<(String, f32, f32)>, f32)| t.0.iter().map(|l| l.1 * l.2).sum::<f32>();
    [1., 0.92, 0.84].map(|k| wood(name, k * w, tall, tall)).into_iter().max_by(|a, b| ink(a).total_cmp(&ink(b))).unwrap_or_default()
}

/// Where a column comes to rest: one of its lines' `tops` (in their order) at its top, from `was` to `s` the next at least.
fn rest(tops: &[f32], was: f32, s: f32) -> f32 {
    let mut on = tops.iter().copied();
    if s < was { on.rfind(|t| *t <= s + 0.5) } else { on.find(|t| *t >= s - 0.5) }.unwrap_or(0.)
}

/// Gliding to `to` over .35 s; `there`: at once.
fn glide(ctx: &egui::Context, id: Id, to: f32, now: f64, there: bool) -> f32 {
    if there {
        ctx.data_mut(|d| d.insert_temp(id, (to, to, now - 1.))); // (css_to's own)
    }
    css_to(ctx, id, to, 0.35, OUT, now)
}

/// A row's choices, as a run's words.
fn says(r: &Row) -> Vec<Say<'static>> {
    let one = |n: &'static str, on: bool| Say { dim: !r.live || r.soon.contains(&n), ..Say::new(format!("set-{}-{n}", r.label), n, on) };
    match r.kind {
        Kind::Seg(ns) => ns.iter().map(|n| one(n, r.cur == *n)).collect(),
        Kind::Ticks(ns) => ns.iter().map(|n| one(n, r.cur.split(" | ").any(|t| t == *n))).collect(),
        Kind::Order(ns) => ns.iter().map(|n| one(n, false)).collect(),
        Kind::Pill(n) => vec![Say::new(format!("set-{}", r.label), n, false)],
        Kind::Step(..) | Kind::Slide(..) => Vec::new(),
    }
}

/// A theme on: the app's colours are its own, so the wall is one field of them with its name on it, `k` of it across.
fn skin_field(pg: &Pg, wall: Rect, s: &Skin, k: f32) {
    let (g, th, u, h) = (pg.g, pg.th, pg.g.u, wall.height());
    let p = pg.p.with_clip_rect(Rect::from_min_max(wall.min, pos2(g.w * k, wall.bottom())));
    let down = pg.come(0., 0.55);
    for (f, c) in [(1., th.bg), (0.895, th.b), (0.8, th.a)] {
        p.rect_filled(Rect::from_min_size(wall.min, vec2(g.w, (f * h * down).round())), 0., c);
    }
    let (ink, inner) = (inked(th.a, th.bg), (28. * u).max(16.));
    let says = [s.note, ". The moods come with NetherFlow's own look: pick NetherFlow under Themes to have them back."].concat();
    let t = Txt { col: ink, ..pg.note(&says).max(g.r - g.m) }.galley(&p);
    p.add(TextShape::new(pos2(g.m, (wall.top() + inner).round()), t, ink).with_opacity_factor(pg.come(0.2, 0.4))); // (without the shadow a theme has under its words: that's for its scene)
    // (a face whose letters stand higher than its capitals, Spider's, or off their foot, Blocks')
    let (over, low) = word(&set_in(s.name)).map_or((1., 0.), |x| (((x.ink.y1.min(x.foot) - x.ink.y0) / x.cap).max(1.) as f32, ((x.foot - x.ink.y1) / x.cap).max(0.) as f32));
    let most = (0.8 * h - 2. * inner - (32. * u).max(23.)) / over;
    let w = wide(s.name, most).min(g.r - g.m);
    let cap = height(s.name, w, most);
    poster(&p, s.name, pos2(g.m, wall.top() + 0.8 * h * down - inner + low * cap), w, cap, ink, k * pg.come(0.08, 0.5));
}

impl App {
    /// The mood tried on in the mood menu (rested on, not pressed): worn in the picked one's place, kept nowhere.
    pub(crate) fn mood_tried(&self) -> Option<Mood> {
        self.spread.moods.tried.filter(|_| self.panel == Some(Panel::Moods))
    }

    pub(super) fn spread_moods(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>, room: &mut u32) {
        let (g, th, ctx, u, now) = (pg.g, pg.th, c.ctx.clone(), pg.g.u, self.t);
        let all = g.r - g.m;
        let mut tip = None; // (what's said of what's pointed at)

        // ---------- the top line: what's looked for; Close ----------
        let (words, _) = pfind::begin(&ctx, "moods");
        let want = swipe::wanted().or(self.spread.moods.want.take());
        let find = Rect::from_min_max(pos2(g.m, g.slug - 17.), pos2(g.m + (0.27 * all).max(300.), g.slug + 19.));
        pfind::line(ui, &pg.p, &th, &mut self.icons, "moods", find, None, "Find a mood or background", pg.k(0));
        self.spread_close(ui, pg, th.ink);

        // ---------- the wall: the moods, or in their place the theme that's on ----------
        let wall = Rect::from_min_size(pos2(0., (g.t + (56. * u).max(44.)).round()), vec2(g.w, (0.5 * g.s).round()));
        let skin = self.theme();
        if skin.is_some() {
            (self.spread.moods.skin, self.spread.moods.tried) = (skin, None);
        }
        let k = css(&ctx, Id::unique("spread-skin"), skin.is_some(), 0.35, OUT);
        let mut found = 0;
        if k < 1. {
            found = self.mood_wall(ui, pg, acts, room, wall, &words, want.as_deref(), &mut tip) * skin.is_none() as usize;
        }
        if let Some(s) = self.spread.moods.skin.filter(|_| k > 0.) {
            skin_field(pg, wall, s, k);
        }

        // ---------- under it, four columns ----------
        let rows = self.menu_rows(&words);
        found += rows.iter().map(|r| says(r).len().max(1)).sum::<usize>();
        let col = |r: &Row| if OWN.contains(&r.label) { 2 } else if r.label == "Background" { 1 } else if r.label == crate::gallery::ROW || r.label == themes::GLASS { 0 } else { 3 };
        // (what has more in it has more room: Extreme lyrics' rows, your own pictures' or colours')
        let mine = rows.iter().any(|r| col(r) == 2 && !matches!(r.kind, Kind::Seg(ns) if ns.len() == 1));
        let mut share = match (self.extreme_on(), mine) {
            (false, false) => [0.29, 0.42, 0.13, 0.16],
            (false, true) => [0.28, 0.36, 0.2, 0.16],
            (true, false) => [0.24, 0.27, 0.13, 0.36],
            (true, true) => [0.22, 0.24, 0.2, 0.34],
        };
        if g.s < 430. {
            share = [share[0] + 0.03, share[1] - 0.04, share[2], share[3] + 0.01]; // (a small window: the themes' names still to be read)
        }
        let gap = (52. * u).max(28.);
        let wide = all - 3. * gap;
        let y = wall.bottom() + (38. * u).max(22.);
        let y1 = y + Part::head(u);
        let bg = rows.iter().find(|r| r.label == "Background").map_or(self.kept_bg().to_string(), |r| r.cur.clone());
        let turn = if crate::cursor::motion() { (self.spread.moods.turn + 1).min(5) } else { 5 };
        let was = std::mem::replace(&mut self.spread.moods.turn, turn);
        let page = std::mem::take(&mut self.scroll); // (Page Up and Down: the column pointed at, or the backgrounds)
        let over = (0..4).map(|i| share[..i].iter().sum::<f32>() * wide + i as f32 * gap + g.m).rposition(|x| ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.y > y && p.x >= x));
        let st = &mut self.spread.moods;
        let cut = std::mem::replace(&mut st.face, themes::on_at()) != themes::on_at(); // (other faces: every word at its new place at once)
        st.scroll[over.unwrap_or(1)] += page;
        st.born.retain(|b| rows.iter().any(|r| r.label == b.0));
        for r in &rows {
            if !st.born.iter().any(|b| b.0 == r.label) {
                st.born.push((r.label, if was == 0 || cut { now - 1. } else { now }));
            }
        }
        let mut x = g.m;
        for i in 0..turn - 1 {
            let new = i + 2 >= was || cut; // (its first two frames — the first finds how far it's scrolled —: everything in its place at once)
            let (w, k) = ([glide(&ctx, Id::unique(("spread-mood-w", i)), share[i], now, new), share[i]].map(|s| s * wide), pg.k(2 + i)); // (as wide as it is, and will be)
            let its: Vec<&Row> = rows.iter().filter(|r| col(r) == i).collect();
            pg.p.hline(x..=x + w[0] * k, y, Stroke::new(1., th.ink(0.16)));
            let ny = y + (24. * u).max(17.);
            let name = pg.rise(&pg.p, &pg.label(COLS[i], pg.acc), pos2(x, ny), Align2::LEFT_CENTER, k);
            // (what's on, beside it where there's room: it stands in capitals under it too)
            let value = ["| ", if i == 0 { self.theme_name() } else { &bg }].concat();
            let (value, by) = (pg.label(&value, th.ink(0.72)), (9. * u).max(7.));
            let end = w[1] - if i == 0 { pg.label(crate::gallery::ROW, th.ink).width(&pg.p) + 2. * by } else { 0. };
            if i < 2 && name.width() + by + value.width(&pg.p) <= end {
                pg.rise(&pg.p, &value, pos2(name.right() + by, ny), Align2::LEFT_CENTER, k);
            }
            if want.as_deref() == Some(COLS[i]) {
                self.spread.moods.scroll[i] = 0.;
            }
            if i == 0 {
                if its.iter().any(|r| r.label == crate::gallery::ROW) && self.spread_word(ui, pg, &pg.p, "set-Gallery-Backgrounds", crate::gallery::ROW, pos2(x + w[0], ny), k, Rect::EVERYTHING) {
                    acts.push(Act::Set(crate::gallery::ROW, "Backgrounds".into()));
                }
                // (which glass, on the column's last line while Glass is on)
                let glass = its.iter().find(|r| r.label == themes::GLASS);
                let (size, lh) = ((31. * u).max(18.), (46. * u).max(34.));
                let foot = g.b - if glass.is_some() { lh } else { 0. };
                found += self.mood_skins(ui, pg, acts, new, x, w, [y1, foot], gap, &words, want.as_deref(), &mut tip);
                if let Some(r) = glass {
                    let its = says(r);
                    for (say, re) in its.iter().zip(run(ui, pg, &pg.p, r.label, &its, pos2(x, foot), w[1], size, lh, th.ink, 4, Rect::EVERYTHING, now)) {
                        let Some(re) = re else { continue };
                        if re.hovered() {
                            tip = Some(r.note.clone());
                        }
                        if re.clicked() {
                            acts.push(Act::Set(r.label, say.say.to_string()));
                        }
                    }
                }
            } else {
                self.mood_col(ui, pg, acts, i, new, x, w, y1, gap, &its, want.as_deref(), &mut tip);
            }
            x += w[0] + gap;
        }
        if turn < 5 {
            self.spread.moods.want = want;
        }
        pfind::found(&ctx, "moods", found);

        // ---------- what's pointed at, said on the top line ----------
        let said = css(&ctx, Id::unique("spread-mood-tip"), tip.is_some(), 0.25, EASE);
        let st = &mut self.spread.moods;
        if let Some(t) = tip {
            st.tip = t;
        }
        if said > 0. {
            let from = find.right() + gap;
            let t = pg.note(&st.tip).max(g.r - pg.label("Close", th.ink).width(&pg.p) - gap - from);
            Txt { col: fade(t.col, said), ..t }.paint(&pg.p, pos2(from, g.slug), Align2::LEFT_CENTER);
        }
        let say = format!("   moodwall walk {:.0} | at {} | tried {} | columns {:.0?}", st.to.last().unwrap_or(&0.), st.at.map_or("-", |a| bars()[a.0]), st.tried.map_or("-", |m| m.name), st.scroll);
        swipe::note(&ctx, "moodwall", say);
    }

    // the menu's rows, as its card has them (settings.rs), without those that aren't what's typed; and the two that ask for
    // something of yours while their background isn't on
    fn menu_rows(&self, words: &str) -> Vec<Row> {
        let mut rows = self.extreme_rows(self.themes_rows(self.pictures_rows(self.mood_rows()), true), "Background quality");
        if let Some(a) = rows.iter().position(|r| r.label == "Extreme look") {
            let look = rows.remove(a);
            let to = rows.iter().position(|r| r.label == "Background beat").or_else(|| rows.iter().rposition(|r| crate::extreme::LABELS.contains(&r.label))).map_or(rows.len(), |j| j + 1);
            rows.insert(to, look);
        }
        self.knobs_take(&mut rows);
        let ask = |label, say, note: &str| Row { label, kind: Kind::Seg(say), cur: String::new(), note: note.into(), live: true, soon: vec![] };
        for r in [ask(crate::word::ROW, &["Write it"], "One word, on the GoFlow background."), ask("Your pictures", &["Add"], "Your own, as the background.")] {
            if !rows.iter().any(|x| x.label == r.label) {
                rows.push(r);
            }
        }
        rows.sort_by_key(|r| OWN.iter().position(|o| *o == r.label)); // (the rest as they come, before them)
        if !words.is_empty() {
            rows.retain(|r| r.label == "Background" || pfind::score(r.label, "", &r.note, words).is_some());
            if let Some(r) = rows.iter_mut().find(|r| r.label == "Background") {
                if let Kind::Seg(ns) = r.kind {
                    r.kind = Kind::Seg(pfind::names(ns.iter().copied().filter(|n| pfind::has(n, words)).collect()));
                }
            }
            rows.retain(|r| !matches!(r.kind, Kind::Seg(ns) if ns.is_empty()));
        }
        rows
    }

    // the wall itself; how many of its moods are what's typed
    #[allow(clippy::too_many_arguments)]
    fn mood_wall(&mut self, ui: &mut egui::Ui, pg: &Pg, acts: &mut Vec<Act>, room: &mut u32, wall: Rect, words: &str, want: Option<&str>, tip: &mut Option<String>) -> usize {
        let (g, ctx, u, now, p) = (pg.g, ui.ctx().clone(), pg.g.u, self.t, &pg.p);
        let names = bars();
        let n = names.len();
        let place = |s: &str| names.iter().position(|x| *x == s);
        let pick = place(self.mood_pref()).unwrap_or(0);
        let hit: Vec<bool> = names.iter().map(|x| pfind::has(x, words)).collect();

        // (what the three that aren't moods of their own look like now: the cover's colours, the clock's, yours — those,
        // none kept yet, the picked mood's: never the one tried on)
        let tried = self.spread.moods.tried.take();
        let mine = self.custom_mood();
        self.spread.moods.tried = tried;
        let song = self.pl.current.as_ref();
        let cover = song.and_then(|t| crate::screen::big_cover(&mut self.covers, &ctx, t, room));
        let auto = song.and_then(|t| self.covers.get(&t.id)?.as_ref()?.1).unwrap_or(moods::MOODS[song.map_or(0, |t| moods::hash(&t.title) as usize % moods::AUTO)]);
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
        let look = |i: usize| match names[i] {
            "Auto" => auto,
            moods::SWING_NAME => moods::swing(clock),
            s => moods::find(s).map_or(mine, |k| moods::MOODS[k]),
        };

        // ---------- how wide each is, how far the wall has walked ----------
        let (big, least) = (0.235 * g.w, LEAST * u.max(1.));
        let drag = ui.interact(wall, Id::unique("spread-wall"), Sense::DRAG); // (under the bars: a press is theirs)
        let held = drag.dragged() && ctx.input(|i| i.pointer.is_decidedly_dragging());
        let st = &mut self.spread.moods;
        let fresh = st.w != g.w; // (just opened, or the window's another size: there at once)
        let mut to = widths(g.w, big, least, &hit, pick, st.at.map(|a| a.0).filter(|_| !held));
        let most = (to.iter().sum::<f32>() - g.w).max(0.);
        let left = |i: usize| to[..i].iter().sum::<f32>();
        let middle = |i: usize| left(i) + 0.5 * (to[i] - g.w);
        let mut walk = st.to.last().copied().unwrap_or(0.);
        if fresh || st.words != words {
            // (from its start on if the picked one, or the first that's typed, is whole in sight there; else that one in the middle)
            let i = if hit[pick] { pick } else { hit.iter().position(|h| *h).unwrap_or(pick) };
            walk = if left(i) + to[i] + 1.5 * least > g.w { middle(i) } else { 0. };
        } else if let Some(i) = want.and_then(place) {
            walk = middle(i);
        } else if let Some(i) = Some(pick).filter(|i| st.pick != *i).or(st.keys) {
            // (picked, or come to by the keys: whole in sight, and the next beside it)
            walk = walk.min(left(i) - 1.5 * least).max(left(i) + to[i] + 1.5 * least - g.w);
        }
        let by = if held {
            drag.drag_delta().x
        } else if ui.rect_contains_pointer(wall) {
            ctx.input(|i| i.smooth_scroll_delta.x + i.smooth_scroll_delta.y)
        } else {
            0.
        };
        if by != 0. && !fresh {
            // (dragged, the wheel: with the hand)
            let x = (walk - by).clamp(0., most);
            (st.from[n], st.to[n], walk) = (st.from[n] + x - walk, x, x);
            st.keys = None;
        }
        if std::mem::replace(&mut st.held, held) && drag.drag_stopped() {
            walk -= 0.18 * ctx.input(|i| i.pointer.velocity().x); // (let go: on a little)
        }
        to.push(walk.clamp(0., most));
        if fresh {
            (st.from, st.to, st.since) = (to.clone(), to, now - 1.);
        } else if st.to != to {
            (st.from, st.to, st.since) = (st.shown(now), to, now);
        }
        let hand = ctx.input(|i| i.pointer.hover_pos());
        if fresh || st.pick != pick {
            (st.put, st.at, st.tried) = ((hand, st.keys), None, None);
        }
        (st.w, st.pick) = (g.w, pick);
        if st.words != words {
            st.words = words.to_string();
        }
        if now - st.since < 0.35 {
            ctx.request_repaint();
        }
        let v = st.shown(now);
        let ppp = ctx.pixels_per_point();
        let snap = |x: f32| (x * ppp).round() / ppp;
        let mut x = -v[n];
        let mut at = Vec::with_capacity(n);
        for w in &v[..n] {
            at.push(Rect::from_min_max(pos2(snap(x), wall.top()), pos2(snap(x + w), wall.bottom())));
            x += w;
        }

        // ---------- their blocks ----------
        let (h, pad, inner, fs) = (wall.height(), (18. * u).max(12.), (28. * u).max(16.), (28. * u).max(15.));
        let mut m = Mesh::default();
        let mut over = Vec::new(); // (what goes on them: which bar, how far it's open and down, its first block's foot)
        for i in (0..n).filter(|&i| at[i].right() > 0. && at[i].left() < g.w) {
            let (r, mood, q) = (at[i], look(i), i as f32);
            let k = css(&ctx, Id::unique(("spread-bar", i)), i == pick && hit[i], 0.35, OUT);
            let down = pg.come(0.014 * i.abs_diff(pick).min(18) as f32, 0.5); // (from the top, from the picked one outwards)
            // (three flat blocks, their feet in two slow waves along the wall; open, both level)
            let wave = 0.5 * ((0.62 * q).sin() + (0.23 * q + 1.).sin());
            let name = ital(names[i], fs, Color32::WHITE).width(p) + 2. * pad;
            let one = if i < 2 { name } else { ((0.66 + 0.13 * wave) * h).max(name) };
            let two = ((0.87 + 0.06 * (0.9 * q).sin()) * h).max(one + 0.05 * h).min(h);
            let feet = [one + (0.8 * h - one) * k, two + (0.895 * h - two) * k];
            let mut flat = |x: [f32; 2], y: [f32; 2], c: Color32| m.add_colored_rect(Rect::from_min_max(pos2(snap(x[0]), wall.top() + snap(y[0] * down)), pos2(snap(x[1]), wall.top() + snap(y[1] * down))), c);
            let across = [r.left(), r.right()];
            flat(across, [0., h], ui::rgb(if i == n - 1 { mood.ink } else { mood.bg }));
            flat(across, [0., feet[1]], ui::rgb(mood.b));
            flat(across, [0., if i == 0 { (feet[0] / down.max(0.01)).min(h) } else { feet[0] }], ui::rgb(if i == 0 { mood.ink } else { mood.a })); // (Auto's whole at once: the cover comes down from it)
            // (every colour in turn, and a cover there isn't: twelve of them under its name; open, along its foot)
            if i == 1 || i == 0 && cover.is_none() {
                let dots = if i == 1 { moods::swing_dots() } else { vec![0xff4a1c, 0xd4ff1a, 0x5ce9ff, 0xa066ff] };
                for j in 0..12 {
                    let (c, f) = (ui::rgb(dots[j * dots.len() / 12]), [j as f32 / 12., (j + 1) as f32 / 12.]);
                    flat(across, f.map(|f| one + (h - one) * f), fade(c, 1. - k));
                    flat(f.map(|f| r.left() + r.width() * f), [0.8 * h, 0.895 * h], fade(c, k));
                }
            }
            over.push((i, k, down, one));
        }
        p.add(Shape::mesh(m));

        // ---------- … and what's on them: the cover, the names ----------
        for (i, k, down, one) in over {
            let (r, mood) = (at[i], look(i));
            let p = &p.with_clip_rect(r.intersect(Rect::from_min_size(wall.min, vec2(g.w, h * down))));
            let dark = ui::rgb(mood.bg);
            let ink = inked(ui::rgb(if i == 0 { mood.ink } else { mood.a }), dark);
            // (its name down it: gone from a thin one, before its poster word stands, and before the window's edge cuts it.
            // Found by what's typed and with room for it: along its first block's foot, larger)
            let along = if words.is_empty() { 0. } else { ((r.width() / big - 0.45) / 0.2).clamp(0., 1.) };
            let edge = ((r.center().x.min(g.w - r.center().x) - 0.42 * fs) / 6.).clamp(0., 1.);
            let see = (1. - 2.5 * k).max(0.) * ((r.width() / least - 0.65) / 0.2).clamp(0., 1.) * pg.come(0.2, 0.4);
            if let Some(pic) = cover.filter(|_| i == 0) {
                // (the song's cover under its name; open, all of its first block, darker where the words are)
                let f = Rect::from_min_max(pos2(r.left(), wall.top() + snap(one * (1. - k))), pos2(r.right(), wall.top() + snap(h - 0.2 * h * k)));
                picture(p, pic, f, 1.);
                ui::scrim(p, Rect::from_min_size(f.min, vec2(f.width(), 0.3 * f.height())), dark, 0.62 * k, 0.);
                ui::scrim(p, Rect::from_min_max(pos2(f.left(), f.top() + 0.3 * f.height()), f.max), dark, 0., 0.78 * k);
            }
            if see * edge * (1. - along) > 0. {
                let t = ital(names[i], fs, ink).galley(p);
                let half = 0.5 * t.size(); // (its letters' pixels on the screen's, turned)
                let mid = pos2(snap(r.center().x + half.y) - half.y, snap(wall.top() + pad) + half.x);
                p.add(TextShape::new(mid - half, t, ink).with_angle_and_anchor(std::f32::consts::FRAC_PI_2, Align2::CENTER_CENTER).with_opacity_factor(see * edge * (1. - along)));
            }
            if see * along > 0. {
                let size = ((r.width() - 2. * inner) / ems(p, names[i], false)).min((62. * u).max(34.)).floor();
                on_base(&ital(names[i], size, fade(ink, see * along)), p, r.left() + inner, wall.top() + one - inner);
            }
            if k > 0.2 {
                let ink = fade(if i == 0 && cover.is_some() { ui::rgb(mood.ink) } else { ink }, ((k - 0.2) / 0.4).min(1.));
                let said = match i {
                    0 => "From the cover",
                    1 => "Every colour",
                    _ if i == n - 1 => "Your colours",
                    _ => "",
                };
                pg.label(said, ink).paint(p, pos2(r.left() + inner, wall.top() + inner), Align2::LEFT_TOP);
                let tall = 0.8 * h - 2. * inner - if said.is_empty() { 0. } else { (32. * u).max(23.) };
                let (lines, gap) = title(names[i], big - 2. * inner, tall);
                let room = tall - gap * lines.len().saturating_sub(1) as f32;
                let up = (room / lines.iter().map(|l| l.1).sum::<f32>().max(1.)).clamp(1., 1.35);
                let mut y = wall.top() + (one + (0.8 * h - one) * k) * down - inner;
                for (line, cap, lw) in lines.iter().rev() {
                    poster(p, line, pos2(r.left() + inner, y), *lw, cap * up, ink, k * pg.come(0.08, 0.5));
                    y -= cap * up + gap;
                }
            }
        }
        if most > 0. {
            let len = (g.w * g.w / (g.w + most)).max(40.);
            let x = (g.w - len) * (v[n] / most).clamp(0., 1.);
            p.hline(x..=x + len, wall.bottom() + (6. * u).max(4.), Stroke::new(2., pg.th.ink(0.45 * pg.k(6))));
        }

        // ---------- pointed at, rested on, pressed ----------
        let (mut here, mut press, mut focus) = (None, None, None);
        for (i, r) in at.iter().enumerate().filter(|(i, _)| hit[*i]) {
            let hr = ui.interact(*r, Id::unique(("mood", names[i])), Sense::click()); // (one out of the window: only the keys reach it)
            ui::keyring(ui, &hr, names[i]);
            crate::cursor::hand(&hr);
            here = here.or(hr.hovered().then_some(i));
            press = press.or(hr.clicked().then_some(i));
            focus = focus.or(ctx.memory(|m| m.has_focus(hr.id)).then_some(i));
        }
        let st = &mut self.spread.moods;
        let step = swipe::step(&ctx);
        if step != 0 {
            let from = st.keys.or(here).unwrap_or(pick);
            st.keys = if step > 0 { (from + 1..n).find(|&i| hit[i]) } else { (0..from).rfind(|&i| hit[i]) }.or(st.keys);
        } else if ctx.memory(|m| m.focused()).is_some() {
            st.keys = focus;
        } else if ctx.input(|i| i.pointer.is_moving() || i.pointer.any_pressed()) {
            st.keys = None;
        }
        if focus.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            press = press.or(st.keys);
        }
        st.keys = st.keys.filter(|&i| hit[i]);
        st.put = (st.put.0.filter(|q| hand.is_some_and(|p| p.distance(*q) < 3.)), st.put.1.filter(|_| st.keys == st.put.1));
        let is = st.keys.filter(|_| st.put.1.is_none()).or(here.filter(|_| st.put.0.is_none())).filter(|_| !held);
        if st.at.map(|a| a.0) != is {
            st.at = is.map(|i| (i, now));
            ctx.request_repaint();
        }
        st.tried = st.tried.filter(|_| is.is_some());
        if let Some((i, since)) = st.at {
            if now - since >= 0.25 {
                st.tried = Some(look(i)); // (from one to the next: the first stays on till that one's rested on too)
                if i == 1 {
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(0.26 - (now - since)));
            }
            let what = match names[i] {
                "Auto" => "Auto | each song's own, from its cover",
                moods::SWING_NAME => "Mood swing | every colour in turn",
                "Custom" => "Custom | your own three colours",
                s => s,
            };
            *tip = Some(if i == pick { what.to_string() } else { format!("{what} | press to keep it") });
        }
        if let Some(i) = press {
            st.tried = None; // (the picked one's again till it's kept: Custom's Reset goes back to that)
            acts.push(Act::Set("Mood", names[i].to_string()));
            if names[i] == "Custom" {
                swipe::want("Your colours");
            }
        }
        hit.iter().filter(|h| **h).count()
    }

    // how far a column of `tall` is scrolled, and where it comes to rest (rest(), above): by the wheel over it, Page Up and
    // Down, the keys; at `right` a line showing how far that is
    #[allow(clippy::too_many_arguments)]
    fn mood_scroll(&mut self, ui: &egui::Ui, pg: &Pg, i: usize, new: bool, view: Rect, tall: f32, tops: &[f32], right: f32) -> (f32, f32) {
        let (ctx, most) = (ui.ctx(), (tall - view.height()).max(0.));
        let tops = &tops[..tops.iter().position(|t| *t >= most - 0.5).map_or(tops.len(), |n| n + 1)]; // (no further than its end in sight)
        let last = tops.last().copied().unwrap_or(0.);
        let by = if ui.rect_contains_pointer(view) { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0. };
        let st = &mut self.spread.moods;
        let s = (st.scroll[i] - by).clamp(0., last);
        let to = rest(tops, st.rest[i], s);
        st.scroll[i] = s;
        if by == 0. {
            (st.scroll[i], st.rest[i]) = (to, to); // (the wheel at rest: the next notch goes on from here)
        }
        let at = glide(ctx, Id::unique(("spread-mood-col", i)), to, self.t, new);
        if last > 0. {
            let len = (view.height() * view.height() / tall).max(24.);
            let y = view.top() + (view.height() - len) * (at / last).clamp(0., 1.);
            pg.p.vline(right, y..=y + len, Stroke::new(2., pg.th.ink(0.45 * pg.k(6))));
        }
        (at, to)
    }

    // the themes: each one's little picture and its name, the one on in capitals; how many are what's typed
    #[allow(clippy::too_many_arguments)]
    fn mood_skins(&mut self, ui: &mut egui::Ui, pg: &Pg, acts: &mut Vec<Act>, new: bool, x: f32, w: [f32; 2], [y1, foot]: [f32; 2], gap: f32, words: &str, want: Option<&str>, tip: &mut Option<String>) -> usize {
        let (th, ctx, u, ppp) = (pg.th, ui.ctx().clone(), pg.g.u, ui.ctx().pixels_per_point());
        let names = crate::settings::theme_names();
        let on = self.theme_name();
        let (gp, under) = ((12. * u).max(8.), (38. * u).max(24.));
        // (every name whole under its picture and large enough to read: four a row, or as many as that leaves)
        let longest = names.iter().map(|n| ems(&pg.p, n, *n == on)).fold(0.1, f32::max);
        let of = |w: f32, n: usize| (w - (n - 1) as f32 * gp) / n as f32;
        let per = (2..=4).rev().find(|n| of(w[1], *n) >= 13. * longest).unwrap_or(2);
        let ([tw, tw_to], rows) = (w.map(|w| of(w, per)), names.len().div_ceil(per));
        let size = (tw_to / longest).min((31. * u).max(18.));
        // (two rows of them; where those would be too low, one at a time)
        let room = foot - y1 + 4. * u;
        let high = if 0.5 * room > 0.42 * tw_to + under { 0.5 * room } else { room };
        let view = Rect::from_min_max(pos2(x - 6., y1), pos2(x + w[0] + 6., foot));
        let tops: Vec<f32> = (0..rows).map(|r| r as f32 * high).collect();
        let (off, _) = self.mood_scroll(ui, pg, 0, new, view, rows as f32 * high - 4. * u, &tops, x + w[0] + 0.25 * gap);
        let px = [tw_to, high - under].map(|v| (v * ppp).round().max(1.) as u16);
        let (mut made, mut found) = (0, 0);
        for (k, name) in names.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(x + (k % per) as f32 * (tw + gp), y1 - off + (k / per) as f32 * high), vec2(tw, high - 4. * u));
            let is = pfind::has(name, words);
            found += (is && !words.is_empty()) as usize;
            let before = ui::keys_at(&ctx);
            let hr = ui.interact(cell.intersect(view), Id::unique(("skin-card", k)), Sense::click());
            ui::keyring(ui, &hr, name);
            crate::cursor::hand(&hr);
            if ui::keys_came(&ctx, before) || want == Some(*name) {
                self.spread.moods.scroll[0] = (k / per) as f32 * high;
            }
            if hr.hovered() {
                *tip = Some(Self::theme_says(name).to_string());
            }
            if hr.clicked() {
                acts.push(Act::Set("Theme", name.to_string()));
            }
            // (their pictures: two a frame, so the page never waits for them)
            let pics = &mut self.spread.moods.pics;
            if k <= pics.len() && pics.get(k).is_none_or(|p| p.0 != px) {
                if made < 2 {
                    let t = (px, Self::theme_picture(&ctx, k, px, px[0] as f64 / 116.));
                    if k < pics.len() { pics[k] = t } else { pics.push(t) }
                    made += 1;
                } else {
                    ctx.request_repaint();
                }
            }
            let (seen, come) = (shows(cell, view), pg.k(3 + k));
            if seen * come <= 0. {
                continue;
            }
            let mut p = pg.p.with_clip_rect(view);
            p.multiply_opacity(seen * come * if is { 1. } else { 0.28 });
            let lit = css(&ctx, Id::unique(("skin-card-h", k)), hr.hovered(), 0.2, EASE);
            let r = Rect::from_min_size(crate::icons::snap(cell.min + vec2(0., (1. - come) * 14.), ppp), vec2(tw, px[1] as f32 / ppp));
            if let Some(t) = pics.get(k) {
                p.image(t.1.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
            }
            if *name == themes::GLASS && !self.still {
                themes::look::sample(&p, r, 0., lit); // (a piece of it, over your own background)
            }
            self.card_icon(&p, k, r.center(), r.height().min(r.width()) / 52.);
            p.rect_stroke(r, 0., Stroke::new(1., th.ink(0.14 + 0.7 * lit)), egui::StrokeKind::Inside);
            // (its name: italics, or risen from behind its line's foot in capitals)
            let sel = css(&ctx, Id::unique(("skin-card-on", k)), *name == on, 0.35, OUT);
            let foot = r.bottom() + 0.5 * (under - 4. * u) + 0.34 * size;
            let line = p.with_clip_rect(Rect::from_min_max(pos2(r.left() - 6., r.bottom()), pos2(r.right() + 6., foot + 0.3 * size)).intersect(view));
            if sel < 1. {
                on_base(&ital(name, size, th.ink((0.8 + 0.2 * lit) * (1. - sel))), &line, r.left(), foot + 0.5 * sel * size);
            }
            if sel > 0. {
                on_base(&caps(name, size, th.ink), &line, r.left(), foot + (1. - sel) * 1.1 * size);
            }
        }
        found
    }

    // one of the other columns: its rows, each its name small over its choices, beside one another where there's room; the
    // backgrounds' choices alone, by whole lines. Your own say their notes there, and the video's row that it takes data;
    // the others' are said on the top line, pointed at (in a low window your own's too)
    #[allow(clippy::too_many_arguments)]
    fn mood_col(&mut self, ui: &mut egui::Ui, pg: &Pg, acts: &mut Vec<Act>, i: usize, new: bool, x: f32, [w_now, w]: [f32; 2], y1: f32, gap: f32, rows: &[&Row], want: Option<&str>, tip: &mut Option<String>) {
        let (g, th, ctx, u, now) = (pg.g, pg.th, ui.ctx().clone(), pg.g.u, self.t);
        let [big, bigh] = [(36.5 * u).max(23.), (44. * u).max(32.)];
        let sizes = |r: &Row, n: usize| match i {
            3 if n > 12 => [(28. * u).max(19.), (35. * u).max(27.)], // (a long list among the rest: smaller)
            2 if r.label == OWN[0] => [big, bigh + (10. * u).max(7.)], // (room for a line of its colour under each)
            _ => [big, bigh],
        };
        let (lab, line, foot) = (if i == 1 { 0. } else { (20. * u).max(15.) }, (46. * u).max(36.), [0., 0., 20., 14.][i] * u.max(0.55));
        let noted = |r: &Row| (i == 2 && g.s >= 430. || r.label == "Music video") && !r.note.is_empty();
        let note = |r: &Row| noted(r).then(|| pg.note(&r.note).lh((17. * u).max(14.5)).wrap(w).galley(&pg.p));

        // ---------- where each goes ----------
        let room = g.b - y1;
        let mut spots: Vec<Rect> = Vec::with_capacity(rows.len());
        let (mut to, mut high) = (Pos2::ZERO, 0f32); // (the next one's place, and how high this line of them is)
        let (mut tops, mut ends) = (Vec::new(), Vec::new()); // (where its lines begin and end: it rests with whole ones at both edges)
        for r in rows {
            let (words, bare) = (says(r), matches!(r.kind, Kind::Slide(..) | Kind::Step(..)));
            let [size, lh] = sizes(r, words.len());
            let long = if bare { (240. * u).max(170.) } else { lay(&pg.p, &words, f32::INFINITY, size).0.last().map_or(0., |l| l.1 + l.2 + 0.5) }; // (a hair more: never on two lines for a rounding)
            let ww = if i == 3 && !noted(r) { long.max(pg.note(r.label).width(&pg.p)).min(w) } else { w };
            if to.x > 0. && to.x + ww > w {
                (to, high) = (pos2(0., to.y + high), 0.);
            }
            let (n, lh) = if bare { (1, line) } else { (lines(&pg.p, &words, ww, size), lh) };
            let foots = (1..=n).map(|j| to.y + lab + j as f32 * lh);
            tops.extend(std::iter::once(to.y).chain(foots.clone().take(n.saturating_sub(1))));
            let spot = Rect::from_min_size(to, vec2(ww, lab + n as f32 * lh + note(r).map_or(0., |n| n.size().y + 4. * u) + foot));
            // (its note goes with its last line, where there's room for both: the page never ends between them)
            ends.extend(foots.take(n - usize::from(n > 0 && noted(r) && spot.height() - foot <= room)));
            ends.push(spot.bottom() - foot);
            (to.x, high) = (spot.right() + (52. * u).max(30.), high.max(spot.height()));
            spots.push(spot);
        }
        tops.sort_by(f32::total_cmp);
        let view = Rect::from_min_size(pos2(x - 0.4 * gap, y1), vec2(w_now + 0.8 * gap, room));
        let (off, rest) = self.mood_scroll(ui, pg, i, new, view, to.y + high - foot, &tops, x + w_now + 0.25 * gap);
        let end = ends.into_iter().filter(|e| *e <= rest + room + 0.5).fold(rest, f32::max) - rest;
        let view = view.with_max_y(y1 + glide(&ctx, Id::unique(("spread-mood-end", i)), end, now, new));
        let page = pg.p.with_clip_rect(view);
        if rows.is_empty() && i == 1 {
            on_base(&ital("Nothing found", big, th.ink(0.5)), &pg.p, x, y1 + 0.5 * bigh + 0.3 * big);
        }

        // ---------- the rows ----------
        for (r, spot) in rows.iter().zip(&spots) {
            // (one that came or went: the others glide to their places, a new one fades in)
            let slide = |k, to| glide(&ctx, Id::unique(("spread-mood-row", r.label, k)), to, now, new);
            let at = pos2(x + slide("x", spot.left()), y1 - off + slide("y", spot.top()));
            let block = Rect::from_min_size(at, spot.size() - vec2(0., foot));
            let born = self.spread.moods.born.iter().find(|b| b.0 == r.label).map_or(1., |b| ((now - b.1) / 0.35) as f32);
            let mut p = page.clone();
            if born < 1. && crate::cursor::motion() {
                p.multiply_opacity(bez(OUT, born));
                ctx.request_repaint();
            }
            let lit = pfind::lit(&ctx, "moods", r.label);
            if lit > 0. {
                p.rect_filled(block.expand2(vec2(10., 4.)), 0., fade(th.a, 0.16 * lit));
            }
            if i != 1 {
                let t = pg.note(r.label);
                let k = shows(Rect::from_min_size(at, vec2(block.width(), lab)), view);
                pg.rise(&p, &Txt { col: fade(t.col, k), ..t }, at + vec2(0., 0.5 * lab), Align2::LEFT_CENTER, pg.k(3 + i));
            }
            let (words, at, w) = (says(r), at + vec2(0., lab), block.width());
            let [size, lh] = sizes(r, words.len());
            let before = ui::keys_at(&ctx);
            let mut to = *spot; // (what's brought into view as it's jumped to, or the keys come to it: its place in the column)
            match r.kind {
                Kind::Slide(from, end, step, unit) => {
                    let (v, span) = (r.cur.parse::<i32>().unwrap_or(from).clamp(from, end), (end - from).max(1) as f32);
                    let id = Id::unique(format!("set-{}-line", r.label));
                    if let Some(f) = ruler(ui, pg, &p, id, r.label, at + vec2(0., line - 8. * u), w, (v - from) as f32 / span, &format!("{v}{unit}"), step as f32 / span, 0.46, view) {
                        let n = from + (f * span / step as f32).round() as i32 * step;
                        if n != v {
                            acts.push(Act::Set(r.label, n.clamp(from, end).to_string()));
                        }
                    }
                }
                Kind::Step(min, max, unit) => {
                    let v = r.cur.parse::<i32>().unwrap_or(min);
                    let (by, _) = steps(ui, pg, &p, &format!("set-{}", r.label), r.label, at + vec2(0., 0.5 * line), &format!("{v}{unit}"), size, view, now);
                    if by != 0 {
                        acts.push(Act::Set(r.label, (v + by).clamp(min, max).to_string()));
                    }
                }
                _ => {
                    let got = run(ui, pg, &p, self.theme().map_or("", |s| s.name), &words, at, w, size, lh, th.ink, 2 + i, view, now);
                    // (the choice jumped to, or come to by the keys: its own line; the page just opened: the one that's on)
                    let aim = |s: &Say| ctx.memory(|m| m.has_focus(Id::unique(s.id.as_str()))) || want == Some(s.say) || i == 1 && new && s.on;
                    if let Some(j) = words.iter().position(aim).filter(|_| want != Some(r.label)) {
                        let laid = lay(&p, &words, w, size).0;
                        let l = laid[j].0;
                        to = Rect::from_min_size(spot.min + vec2(0., if l == 0 { 0. } else { lab + l as f32 * lh }), vec2(w, lh + if l == 0 { lab } else { 0. }));
                        if noted(r) && laid.last().is_some_and(|e| e.0 == l) {
                            to.max.y = spot.bottom() - foot; // (its note goes with its last line)
                        }
                    }
                    for (say, re) in words.iter().zip(got) {
                        let Some(re) = re else { continue };
                        // (a colour of your own: its word stands on a line of it)
                        let dot = if r.label == OWN[0] { self.custom_dot(say.say) } else if say.say == "Yours" { self.knob_dot(r.label) } else { None };
                        if let Some(c) = dot {
                            let b = re.rect.shrink2(vec2(0.3 * size, 0.));
                            p.hline(b.x_range(), b.center().y + 0.64 * size, Stroke::new((4. * u).max(3.), fade(c, shows(b, view) * pg.k(3 + i))));
                        }
                        if re.hovered() && !noted(r) {
                            *tip = Some(r.note.clone());
                        }
                        if !re.clicked() {
                            continue;
                        }
                        match (r.kind, say.say) {
                            // (their background first: it asks for them itself)
                            (_, "Write it") => acts.extend([Act::Set("Background", "GoFlow".into()), Act::Set(r.label, "Change".into())]),
                            (_, "Add") => acts.push(Act::Set("Background", "Pictures".into())),
                            (Kind::Ticks(_) | Kind::Order(_), n) => acts.extend(knobs::find(r.label).and_then(|k| knobs::press(k, &r.cur, n)).map(|v| Act::Set(r.label, v))),
                            (Kind::Pill(_), _) => acts.push(Act::Set(r.label, String::new())),
                            (_, n) => acts.push(Act::Set(r.label, n.to_string())),
                        }
                    }
                }
            }
            if let Some(n) = note(r) {
                let r = Rect::from_min_size(block.left_bottom() - vec2(0., n.size().y), n.size());
                let k = 1. - (r.bottom() - view.bottom()).max(view.top() - r.top()).max(0.) / 12.; // (small lines: gone before an edge cuts them)
                p.multiply_opacity(k.clamp(0., 1.) * pg.k(4 + i));
                p.galley(r.min, n, th.ink);
            }
            let wanted = want.is_some_and(|n| r.label == n || words.iter().any(|s| s.say == n)) || i == 1 && new;
            if ui::keys_came(&ctx, before) || wanted {
                to.max.y = to.bottom().min(to.top() + room);
                self.spread.moods.scroll[i] = rest + ui::into_view(to, Rect::from_min_size(pos2(0., rest), vec2(w, room)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a column rests on a line of it: a touch of the wheel is the next one or the one before, never past either end
    #[test]
    fn a_column_rests_on_whole_lines() {
        let tops = [0., 78., 156., 270.];
        for (was, s, to) in [(0., 0., 0.), (0., 3., 78.), (0., 79., 156.), (156., 150., 78.), (156., 156., 156.), (78., 0., 0.), (156., 270., 270.), (90., 90., 156.)] {
            assert_eq!(rest(&tops, was, s), to, "{was} to {s}");
        }
        assert_eq!(rest(&[], 0., 0.), 0.);
    }

    // every mood is on the wall once, round the hues; the wall is as wide as the window or wider whatever's picked, pointed
    // at or typed, and pointing at a bar never moves its ends; every name reads on its colour
    #[test]
    fn the_wall_holds_every_mood_and_fills_the_window() {
        let b = bars();
        assert_eq!((b.len(), b[0], b[1], b[b.len() - 1]), (moods::MOODS.len() + 3, "Auto", moods::SWING_NAME, "Custom"));
        assert!(moods::MOODS.iter().all(|m| b.iter().filter(|n| **n == m.name).count() == 1));
        let sum = |v: &[f32]| v.iter().sum::<f32>();
        for w in [900., 1920., 3440., 6000.] {
            let (big, all) = (0.235 * w, vec![true; b.len()]);
            let still = widths(w, big, LEAST, &all, 20, None);
            assert!(sum(&still) > w - 0.1 && still[20] == big && still.iter().all(|x| *x >= LEAST - 0.01));
            for hot in [0, 19, 21, b.len() - 1] {
                let v = widths(w, big, LEAST, &all, 20, Some(hot));
                assert!((sum(&v) - sum(&still)).abs() < 0.1 && (v[hot] - 1.8 * still[hot]).abs() < 0.01 && v[20] == big);
            }
            for typed in ["rose", "ember", "no such mood"] {
                let found: Vec<bool> = b.iter().map(|n| pfind::has(n, typed)).collect();
                let v = widths(w, big, LEAST, &found, 20, None);
                assert!(sum(&v) > w - 0.1 && v.iter().zip(&found).all(|(x, f)| *x >= if *f { LEAST } else { THIN }), "{w} {typed}");
            }
        }
        assert!(moods::MOODS.iter().all(|m| contrast(inked(ui::rgb(m.a), ui::rgb(m.bg)), ui::rgb(m.a)) >= 4.5));
    }
}
