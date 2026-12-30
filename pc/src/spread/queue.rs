// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The queue as a page: the next song is its cover, printed off the window's edge with its name on it in wood type; beside
//! it the rest, the sooner a song plays the bigger it's set — a row's size belongs to its place on the page, so songs
//! grow as they come up. A press plays, the handle moves (dropped on the cover: next), × takes out.
use super::*;
use crate::model::Track;
use crate::screen::{big_cover, cover, cover_at, Item};
use crate::ui::fade;
use crate::{icons, Act};
use egui::Sense;

#[derive(Default)]
pub struct State {
    covers: Vec<(String, Track, f64)>, // (what's on the cover, and while it changes the one before it: its key, since when)
    rows: Vec<(String, Track, f32, f32)>, // (the rows as last drawn: key, song, top, height)
    gone: Vec<(Track, f32, f32, f64)>,
    born: Vec<(String, f64)>,
    frame: u64,
    hold: f32, // (a row held by its handle: how far under its middle it was taken)
}

const HIGH: [f32; 10] = [88., 70., 62., 57., 53., 50., 48., 46., 45., 44.];

/// The rows' heights by their place: the ten together filling `room` when they can, a sixth more at most.
fn highs(u: f32, room: f32) -> [f32; 10] {
    let k = ((room / (HIGH.iter().sum::<f32>() * u)).clamp(1., 1.16) * 50.).floor() / 50.; // (in steps, as Geo's own)
    HIGH.map(|h| (h * u * k).max(34.))
}
fn high(hs: &[f32; 10], q: f32) -> f32 {
    let q = q.clamp(0., 9.);
    let i = q as usize;
    hs[i] + (hs[(i + 1).min(9)] - hs[i]) * q.fract()
}

/// Where the lines are, scrolled `s` past `y0`: each one's top and its height. `kinds`: a line's own height, or none: a
/// song's, by its place. (`s` counts every song at the first one's size: it goes up smoothly through the sizes.)
fn walk(kinds: &[Option<f32>], hs: &[f32; 10], s: f32, y0: f32) -> Vec<(f32, f32)> {
    let unit = |k: &Option<f32>| k.unwrap_or(hs[0]);
    let (mut acc, mut i, mut before) = (0., 0, 0.);
    while i < kinds.len() && acc + unit(&kinds[i]) <= s {
        acc += unit(&kinds[i]);
        before += kinds[i].is_none() as u8 as f32;
        i += 1;
    }
    let mut out = vec![(y0, 0.); kinds.len()];
    let Some(first) = kinds.get(i) else { return out };
    let part = (s - acc) / unit(first);
    let from = y0 - part * unit(first);
    let past = before + if first.is_none() { part } else { 0. };
    let (mut y, mut song) = (from, before);
    for (k, o) in kinds.iter().zip(&mut out).skip(i) {
        let h = k.unwrap_or_else(|| high(hs, song - past));
        *o = (y, h);
        y += h;
        song += k.is_none() as u8 as f32;
    }
    if first.is_none() {
        out[i] = (y0, (1. - part) * hs[0]); // (the one leaving folds flat at the top: never cut through its letters)
    }
    y = from;
    for j in (0..i).rev() {
        y -= unit(&kinds[j]);
        out[j] = (y, unit(&kinds[j]));
    }
    out
}
/// How far they scroll: till the last line's foot is at the room's.
fn most(kinds: &[Option<f32>], hs: &[f32; 10], room: f32) -> f32 {
    let foot = |s: f32| walk(kinds, hs, s, 0.).last().map_or(0., |l| l.0 + l.1);
    if foot(0.) <= room {
        return 0.;
    }
    let (mut lo, mut hi) = (0., kinds.iter().map(|k| k.unwrap_or(hs[0])).sum::<f32>());
    for _ in 0..18 {
        let mid = 0.5 * (lo + hi);
        if foot(mid) > room { lo = mid } else { hi = mid }
    }
    hi
}

struct Song {
    k: usize, // (its number among the queue's lines: what a press of it is called)
    t: Track,
    play: Act,
    drop: Option<Act>,
    grip: Option<(bool, usize)>,
}
enum Line {
    Head(usize, String, Option<(&'static str, Act)>),
    Song(Box<Song>),
    Note(String),
}

// (the right page's columns)
struct Cols {
    x: f32,
    cover: f32, // (where the covers end: they hang from there)
    title: f32,
    len: f32, // (where the lengths end)
    r: f32,
}

impl App {
    pub(super) fn spread_queue(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>, room: &mut u32) {
        let (g, th, p, ctx, u, now) = (pg.g, pg.th, pg.p.clone(), c.ctx.clone(), pg.g.u, self.t);
        let nr = ctx.cumulative_frame_nr();
        let fresh = self.spread.queue.frame + 1 < nr;
        if fresh {
            self.spread.queue = State::default();
        }
        self.spread.queue.frame = nr;

        // ---------- what there is: the song playing, the next one (the cover), the rest in its parts, Autoplay's line ----------
        let (mut lines, mut auto, mut playing, mut next) = (Vec::<Line>::new(), None, None, None);
        let up_n = self.pl.up_next.len();
        for (k, it) in self.queue_items().into_iter().enumerate() {
            match it {
                Item::Head("Now playing", _) => {}
                Item::Row { t, play, .. } if k == 1 && self.pl.current.is_some() => playing = Some(Song { k, t, play, drop: None, grip: None }),
                Item::Head(words, Some((say, a @ Act::Radio(_)))) => {
                    auto = Some((k, words.to_string(), say, a));
                    lines.push(Line::Head(k, "Then songs like these".into(), None));
                }
                Item::Head("Next in queue", a) => lines.push(Line::Head(k, format!("You added | {up_n}"), a)),
                Item::Head(words, a) => lines.push(Line::Head(k, words.replace("Next from", "From"), a)),
                Item::Row { t, play, drop, grip } => {
                    let s = Song { k, t, play, drop, grip };
                    if next.is_none() { next = Some(s) } else { lines.push(Line::Song(Box::new(s))) }
                }
                Item::Note(n) => match auto.as_mut().filter(|a| a.1.starts_with("Autoplay |")) {
                    Some(a) => a.1 = format!("Autoplay | {}", n.trim_end_matches('.')),
                    None => lines.push(Line::Note(n)),
                },
            }
        }
        // (a part with nothing left under its name — its one song is the cover —: no name)
        let bare: Vec<bool> = (0..lines.len()).map(|i| matches!(lines[i], Line::Head(..)) && !matches!(lines.get(i + 1), Some(Line::Song(_)))).collect();
        let mut it = bare.into_iter();
        lines.retain(|_| !it.next().unwrap_or(false));

        // ---------- the cover ----------
        let cw = (0.46 * g.w).min(g.s);
        let slab = Rect::from_min_max(pos2(0., g.t), pos2(cw, g.b)).translate(vec2(-cw * (1. - pg.come(0., 0.55)), 0.));
        let pad = (40. * u).max(24.);
        let pc = p.with_clip_rect(slab);
        let lone = next.is_none(); // (nothing after it: the song playing has the cover)
        let up = self.drag;
        if let Some(s) = next.as_ref().or(playing.as_ref()) {
            let key = format!("{}{lone}", s.t.id);
            let q = &mut self.spread.queue.covers;
            if q.last().is_none_or(|l| l.0 != key) {
                let t0 = if q.is_empty() { now - 1. } else { now };
                q.push((key, s.t.clone(), t0));
                let n = q.len();
                q.drain(..n.saturating_sub(2));
            }
            // (no picture anywhere, or not here yet: the mood's colour is the cover, its name printed on that)
            pg.fill(&pc, slab, pg.field, 1.);
            let mut seen = 0f32;
            for (_, t, t0) in self.spread.queue.covers.clone() {
                let k = bez(EASE, ((now - t0) / 0.45).clamp(0., 1.) as f32);
                if k < 1. {
                    ctx.request_repaint();
                }
                match big_cover(&mut self.covers, &ctx, &t, room).filter(|_| !crate::screen::is_bare(&t.id)) {
                    Some(pic) => {
                        let k = k * crate::smooth::seen(pic.0);
                        picture(&pc, pic, slab, k);
                        seen += (1. - seen) * k;
                    }
                    None => {
                        pg.fill(&pc, slab, pg.field, k);
                        seen *= 1. - k;
                    }
                }
            }
            // (a bright cover on a dark page, or a dark one on a light page: its words in the page's own colour, on the cover's)
            let foot = [format!("{} 600", s.t.id), s.t.id.clone()].iter().find_map(|i| crate::screen::cover_quarters(&self.covers, i)).map(|q| mix(q[2], q[3], 0.5));
            let turned = foot.filter(|&f| contrast(f, th.bg) > 9. && contrast(f, th.ink) < 2.);
            let (ground, name) = turned.map_or((th.bg, th.ink), |f| (mix(f, reads(th.bg, Color32::WHITE, Color32::BLACK), 0.4), th.bg));
            let ink = mix(pg.on, name, seen);
            ui::scrim(&pc, Rect::from_min_max(slab.min, pos2(slab.right(), slab.top() + 0.26 * g.s)), ground, 0.66 * seen, 0.);
            ui::scrim(&pc, Rect::from_min_max(pos2(slab.left(), slab.top() + 0.26 * g.s), slab.max), ground, 0., 0.84 * seen);
            let over = up.is_some() && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|a| slab.contains(a));
            let top_y = slab.top() + 0.5 * pad + 8.;
            let tools = Rect::from_min_max(pos2(slab.right() - pad - 72., slab.top()), pos2(slab.right(), top_y + 20.));
            let pr = ui::hit(ui, &format!("qp{}", s.k), Rect::from_min_max(slab.min, pos2(slab.right(), slab.bottom())), &format!("Play {}", s.t.title));
            if next.is_some() {
                self.near(&pr, &s.t);
            }
            let lit = css(&ctx, egui::Id::unique("spread-cover-h"), pr.hovered() && up.is_none(), 0.3, EASE);
            // its name, in wood type from the foot up: grown out of it, line after line
            let t0 = self.spread.queue.covers.last().map_or(0., |l| l.2);
            let age = if now - t0 < pg.age as f64 { (now - t0) as f32 } else { pg.age };
            let (wood, gap) = wood(&s.t.title, cw - 2. * pad, 0.6 * g.s, 0.7 * g.s);
            let mut y = slab.bottom() - pad;
            let n = wood.len();
            for (i, (say, cap, w)) in wood.iter().enumerate().rev() {
                let k = if crate::cursor::motion() { bez(OUT, ((age - 0.08 - 0.05 * (n - 1 - i) as f32) / 0.5).clamp(0., 1.)) } else { 1. };
                if k < 1. {
                    ctx.request_repaint();
                }
                poster(&pc, say, pos2(slab.left() + pad, y), *w, *cap, fade(mix(ink, if seen > 0.5 { pg.acc } else { pg.field }, 0.22 * lit), 0.94), k);
                y -= cap + gap;
            }
            let by = ital(&s.t.artist, 62. * u.max(0.66), ink).max(cw - 2. * pad);
            pg.rise(&pc, &by, pos2(slab.left() + pad, y + gap - 42. * u.max(0.72)), Align2::LEFT_CENTER, pg.k(3));
            // over it: when it comes, and whose it is; the handle and ×
            let (t, d) = self.clock();
            let mut say = if lone { "Now".to_string() } else { "Next".to_string() };
            if !lone && d > 1. && self.pl.repeat != crate::Repeat::One {
                say += &format!(" | in {}", ui::mmss(d - t));
            }
            if s.grip.is_some_and(|g| g.0) {
                say += " | You added";
            }
            if over {
                say = "Let go: next".into();
            }
            pg.rise(&pc, &pg.label(&say, ink), pos2(slab.left() + pad, top_y), Align2::LEFT_CENTER, pg.k(1));
            let mut tx = slab.right() - pad - 6.;
            let mut pressed = false;
            if let Some(a) = &s.drop {
                if self.spread_tool(ui, &pc, &format!("qx{}", s.k), &icons::X, pos2(tx, top_y), 15., 0.8, ink, &format!("Remove {} from the queue", s.t.title), Sense::click()).clicked() {
                    acts.push(a.clone());
                    pressed = true;
                }
                tx -= 46.;
            }
            if let Some((u_, i)) = s.grip {
                let r = self.spread_tool(ui, &pc, &format!("qg-cover-{}", s.t.id), &icons::GRIP, pos2(tx, top_y), 17., 0.8, ink, &format!("Move {}: drag it", s.t.title), Sense::drag());
                if r.drag_started() {
                    (self.drag, self.spread.queue.hold) = (Some((u_, i)), 0.);
                }
            }
            if pr.clicked() && !pressed && !ctx.input(|i| i.pointer.interact_pos()).is_some_and(|a| tools.contains(a) && s.drop.is_some()) {
                acts.push(s.play.clone());
            }
        } else {
            // (nothing playing at all: the page's name, on the mood's colour)
            pg.fill(&pc, slab, pg.field, 1.);
            let w = cw - 2. * pad;
            poster(&pc, "Queue", pos2(slab.left() + pad, slab.bottom() - pad), w, height("Queue", w, 0.5 * g.s), pg.on, pg.come(0.08, 0.5));
        }

        // ---------- the page beside it: its top line, the song playing ----------
        let x = cw + (64. * u).max(36.);
        let cols = {
            let hs0 = high(&highs(u, 0.), 0.);
            let cover = x + (62. * u).max(34.) + hs0 * 1.16 - (8. * u).max(6.);
            Cols { x, cover, title: cover + 24. * u, len: g.r - (100. * u).max(84.), r: g.r }
        };
        let (songs, secs) = self.queue_ahead();
        let mut top = vec!["Queue".to_string()];
        if songs > 0 {
            top.push(ui::many(songs, "song"));
        }
        if let Some(m) = secs.map(|s| (s / 60.).round() as u64).filter(|m| *m > 0) {
            top.push(if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") });
        }
        pg.rise(&p, &pg.label(&top.join(" | "), th.ink), pos2(x, g.slug), Align2::LEFT_CENTER, pg.k(0));
        self.spread_close(ui, pg, th.ink);
        let mut y = g.slug + 26. * u + 4.;
        let hair = Stroke::new(1., th.ink(0.16));
        let drawn = |y: f32, n: usize| p.hline(x..=x + (g.r - x) * pg.k(n), y, hair); // (a line drawn from its left)
        drawn(y, 1);
        if let Some(s) = playing.as_ref().filter(|_| !lone) {
            let h = (66. * u).max(46.);
            let r = Rect::from_min_max(pos2(x, y), pos2(g.r, y + h));
            let pr = ui::hit(ui, &format!("qp{}", s.k), r, &format!("{}, playing now", s.t.title));
            let lit = css(&ctx, egui::Id::unique("spread-now-h"), pr.hovered(), 0.2, EASE);
            pg.rise(&p, &pg.label("Now", pg.acc), pos2(x, r.center().y), Align2::LEFT_CENTER, pg.k(1));
            self.spread_song(ui, c, pg, &p, &cols, r, 0.7 * h, None, &s.t, (th.ink, pg.acc), lit, pg.k(1), room);
            if pr.clicked() {
                acts.push(s.play.clone());
            }
            y += h;
        }

        // ---------- the rest ----------
        let foot = if auto.is_some() { g.b - (46. * u).max(34.) } else { g.b };
        let view = Rect::from_min_max(pos2(x - 24., y), pos2(g.r + 24., foot));
        let head_h = (36. * u).max(28.);
        fn note(s: &str, u: f32, col: Color32, w: f32) -> Txt<'_> {
            ital(s, 34. * u.max(0.72), col).wrap(w)
        }
        let kinds: Vec<Option<f32>> = lines
            .iter()
            .map(|l| match l {
                Line::Head(..) => Some(head_h),
                Line::Song(_) => None,
                Line::Note(s) => Some(note(s, u, th.ink, g.r - x).galley(&p).size().y + 44. * u),
            })
            .collect();
        let heads: f32 = kinds.iter().flatten().sum();
        let hs = highs(u, view.height() - heads.min(3. * head_h));
        let keys: Vec<String> = {
            let mut seen = HashMap::<String, usize>::new();
            lines
                .iter()
                .map(|l| match l {
                    Line::Head(_, w, _) => format!("h {}", w.split(" | ").next().unwrap_or("")),
                    Line::Note(_) => "n".into(),
                    Line::Song(s) => {
                        let n = seen.entry(s.t.id.clone()).or_insert(0);
                        *n += 1;
                        format!("{}#{n}", s.t.id)
                    }
                })
                .collect()
        };
        // (one held by its handle: the rows of its part, where it would land among them, the others making room)
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let grip = |l: &Line| if let Line::Song(s) = l { s.grip } else { None };
        let held_at = up.and_then(|h| lines.iter().position(|l| grip(l) == Some(h)));
        let on_cover = up.is_some() && pointer.is_some_and(|a| slab.contains(a));
        let from_cover = up.is_some() && next.as_ref().is_some_and(|n| n.grip == up);
        let mut order: Vec<usize> = (0..lines.len()).filter(|i| Some(*i) != held_at).collect();
        let kind = |i: usize| kinds.get(i).copied().unwrap_or(None);
        self.scroll = if pointer.is_some_and(|a| view.contains(a)) { self.scroll - ctx.input(|i| i.smooth_scroll_delta.y) } else { self.scroll };
        self.scroll = self.scroll.clamp(0., most(&kinds, &hs, view.height()));
        let mut land = None;
        if let Some(h) = up.filter(|_| held_at.is_some() || from_cover) {
            let still = walk(&order.iter().map(|&i| kind(i)).collect::<Vec<_>>(), &hs, self.scroll, view.top());
            let mine: Vec<usize> = (0..order.len()).filter(|&j| grip(&lines[order[j]]).is_some_and(|g| g.0 == h.0)).collect();
            let at = pointer.map_or(view.top(), |a| a.y);
            let n = mine.iter().filter(|&&j| still[j].0 + 0.5 * still[j].1 < at).count();
            if on_cover {
                land = Some(0);
            } else {
                let place = mine.get(n).copied().or(mine.last().map(|j| j + 1)).unwrap_or(0);
                order.insert(place, usize::MAX);
                land = Some(n + next.as_ref().is_some_and(|x| !from_cover && x.grip.is_some_and(|g| g.0 == h.0)) as usize);
            }
        }
        let tops = walk(&order.iter().map(|&i| kind(i)).collect::<Vec<_>>(), &hs, self.scroll, view.top());
        let at = |q: f32| -> (f32, f32) {
            let i = (q.max(0.) as usize).min(tops.len().saturating_sub(1));
            let (a, b) = (tops[i], tops[(i + 1).min(tops.len() - 1)]);
            let f = (q - i as f32).clamp(0., 1.);
            (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
        };
        // (what's no longer listed fades away where it was; what's new fades in)
        let was = std::mem::take(&mut self.spread.queue.rows);
        for (key, t, y, h) in &was {
            if !keys.contains(key) {
                self.spread.queue.gone.push((t.clone(), *y, *h, now));
            }
        }
        self.spread.queue.gone.retain(|g| now - g.3 < 0.2);
        self.spread.queue.born.retain(|b| now - b.1 < 0.3);
        for (t, y, h, since) in self.spread.queue.gone.clone() {
            ctx.request_repaint();
            let r = Rect::from_min_max(pos2(x, y), pos2(g.r, y + h));
            if view.intersects(r) {
                let mut pg_ = p.with_clip_rect(view);
                pg_.multiply_opacity(1. - bez(EASE, ((now - since) / 0.2) as f32));
                self.spread_song(ui, c, pg, &pg_, &cols, r, high_of(&hs, h), None, &t, (th.ink, pg.acc), 0., 1., room);
            }
        }
        if self.scroll > 0. {
            p.hline(x..=g.r, view.top() + 0.5, Stroke::new(1., th.ink(0.16 * (self.scroll / 26.).min(1.)))); // (the line it goes under)
        }
        let count = |i: usize| lines[..i].iter().filter(|l| matches!(l, Line::Song(_))).count();
        let mut dy = 0.;
        for i in 0..lines.len() {
            let Some(to) = order.iter().position(|&o| o == i) else { continue };
            let id = egui::Id::unique(("spread-q", keys[i].as_str()));
            let new = !matches!(lines[i], Line::Song(_)) && fresh || matches!(lines[i], Line::Song(_)) && !was.iter().any(|w| w.0 == keys[i]);
            if new {
                ctx.data_mut(|d| d.insert_temp(id, (to as f32, to as f32, now - 1.)));
                if !fresh {
                    self.spread.queue.born.push((keys[i].clone(), now));
                }
            }
            let (y, h) = at(css_to(&ctx, id, to as f32, 0.35, OUT, now));
            let r = Rect::from_min_max(pos2(x, y), pos2(g.r, y + h));
            if let Line::Song(s) = &lines[i] {
                self.spread.queue.rows.push((keys[i].clone(), s.t.clone(), y, h));
            }
            if !r.intersects(view.expand2(vec2(0., 60.))) {
                continue;
            }
            // (never cut through its letters: one that doesn't fit whole fades away, all of it, over its last 26)
            let over = (r.bottom() - view.bottom()).max(view.top() - r.top()).max(0.);
            let mut k = (1. - over / 26f32.min(0.6 * h).max(1.)).clamp(0., 1.);
            if kinds[i].is_none() && h < hs[9] {
                k *= ((h - 12.) / (hs[9] - 12.)).max(0.); // (the one folding away at the top)
                if k <= 0. {
                    continue;
                }
            }
            if let Some(b) = self.spread.queue.born.iter().find(|b| b.0 == keys[i]) {
                k *= bez(EASE, ((now - b.1) / 0.3) as f32);
                ctx.request_repaint();
            }
            let mut pr = p.with_clip_rect(view);
            pr.multiply_opacity(k);
            let come = pg.k(2 + to);
            let before = ui::keys_at(&ctx);
            match &lines[i] {
                Line::Head(k, words, act) => {
                    pr.hline(x..=x + (g.r - x) * come, r.top() + 0.5, hair);
                    let cy = r.center().y + 1.;
                    pg.rise(&pr, &pg.label(words, pg.acc), pos2(x, cy), Align2::LEFT_CENTER, come);
                    if let Some((say, a)) = act {
                        if self.spread_word(ui, pg, &pr, &format!("qh{k}"), say, pos2(g.r, cy), come, view) {
                            acts.push(a.clone());
                        }
                    }
                }
                Line::Note(words) => {
                    let t = note(words, u, th.ink(0.8), g.r - x);
                    pg.rise(&pr, &t, pos2(x, r.center().y), Align2::LEFT_CENTER, come);
                }
                Line::Song(s) => {
                    let seen = r.intersect(view);
                    let hr = ui::hit(ui, &format!("qp{}", s.k), Rect::from_min_max(seen.min, pos2(cols.len + 12., seen.bottom())), &format!("Play {}", s.t.title));
                    self.near(&hr, &s.t);
                    let lit = css(&ctx, id.with("h"), hr.hovered() && up.is_none(), 0.2, EASE);
                    self.spread_song(ui, c, pg, &pr, &cols, r, high_of(&hs, h), Some(count(i) + 2), &s.t, (th.ink, pg.acc), lit, come, room);
                    if hr.clicked() {
                        acts.push(s.play.clone());
                    }
                    let gone = hr.has_focus() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete));
                    let (cy, all) = (r.center().y, k > 0.5);
                    if let Some(a) = s.drop.as_ref().filter(|_| all) {
                        let x = self.spread_tool(ui, &pr, &format!("qx{}", s.k), &icons::X, pos2(g.r - 5., cy), 13., 0.55 * come, th.ink, &format!("Remove {} from the queue", s.t.title), Sense::click());
                        if x.clicked() || gone {
                            acts.push(a.clone());
                        }
                    }
                    if let Some((u_, j)) = s.grip.filter(|_| all) {
                        let gx = g.r - 46. * u.max(0.85);
                        let gr = self.spread_tool(ui, &pr, &format!("qg-{u_}-{}", s.t.id), &icons::GRIP, pos2(gx, cy), 16., 0.5 * come, th.ink, &format!("Move {}: drag it, or up and down", s.t.title), Sense::drag());
                        // (the keys on the handle: ↑ ↓ move its song a place in its part)
                        if gr.has_focus() && up.is_none() {
                            let (u1, d1) = ctx.input_mut(|k| (k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)));
                            if u1 || d1 {
                                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                            }
                            let (lo, hi) = if u_ { (0, self.pl.up_next.len()) } else { (self.pl.qi + 1, self.pl.queue.len()) };
                            let to = if u1 { j.checked_sub(1).filter(|&t| t >= lo) } else if d1 { Some(j + 1).filter(|&t| t < hi) } else { None };
                            if let Some(to) = to {
                                acts.push(Act::Move { up: u_, from: j, to });
                                dy += ui::into_view(r.translate(vec2(0., (to as f32 - j as f32) * h)), view) * hs[0] / h;
                            }
                        }
                        if gr.drag_started() {
                            self.drag = Some((u_, j));
                            self.spread.queue.hold = ctx.input(|i| i.pointer.press_origin().map_or(0., |a| a.y - cy));
                        }
                    }
                }
            }
            if ui::keys_came(&ctx, before) {
                // (the keys came to it: brought into view; scrolled, a song counts as the first one's height, wherever it is)
                dy += ui::into_view(r, view) * hs[0] / if kinds[i].is_none() { h.max(1.) } else { hs[9] };
            }
        }
        self.scroll += dy;

        // (the one held: a strip of the mood's colour, with the pointer)
        if let (Some(h), Some(land)) = (up, land) {
            let s = held_at.and_then(|i| if let Line::Song(s) = &lines[i] { Some(&**s) } else { None }).or(next.as_ref().filter(|_| from_cover));
            if let (Some(s), Some(at)) = (s, pointer) {
                let slot = order.iter().position(|&o| o == usize::MAX).map_or(hs[0], |i| tops[i].1);
                let slot = css_to(&ctx, egui::Id::unique("spread-q-held"), slot, 0.2, OUT, now);
                let cy = (at.y - self.spread.queue.hold).clamp(view.top(), view.bottom());
                let r = Rect::from_center_size(pos2(0.5 * (x + g.r), cy), vec2(g.r - x, slot)).translate(vec2(if on_cover { at.x - g.r + 46. } else { 0. }, 0.));
                let ph = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("spread-held")));
                let off = r.left() - x;
                pg.fill(&ph, r.expand2(vec2(24., 0.)), pg.field, 1.);
                let cols = Cols { x: cols.x + off, cover: cols.cover + off, title: cols.title + off, len: cols.len + off, r: cols.r + off };
                self.spread_song(ui, c, pg, &ph, &cols, r, high_of(&hs, slot), None, &s.t, (pg.on, pg.on), 0., 1., room);
                self.icons.paint(&ph, &icons::GRIP, pos2(cols.r - 46. * u.max(0.85), r.center().y), 16., pg.on);
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if ctx.input(|i| i.pointer.any_released()) {
                let sect: Vec<usize> = next.iter().filter_map(|n| n.grip).chain(lines.iter().filter_map(grip)).filter(|g| g.0 == h.0).map(|g| g.1).collect();
                match (on_cover, next.as_ref().and_then(|n| n.grip)) {
                    // (a song of the list let go on one you added: it's what plays next now, ahead of it)
                    (true, Some(n)) if n.0 != h.0 => {
                        if let Some(Line::Song(s)) = held_at.map(|i| &lines[i]) {
                            acts.push(Act::DropRest(h.1));
                            acts.push(Act::Enqueue(s.t.clone(), true));
                        }
                    }
                    _ => acts.extend(sect.get(land).filter(|&&to| to != h.1).map(|&to| Act::Move { up: h.0, from: h.1, to })),
                }
            }
        }
        if ctx.input(|i| !i.pointer.any_down()) {
            self.drag = None;
        }

        // ---------- how far down one is; Autoplay's line, always there ----------
        let all = most(&kinds, &hs, view.height());
        if all > 0. {
            let k = view.height() / (view.height() + all);
            let len = (view.height() * k).max(40.);
            let y = view.top() + (view.height() - len) * (self.scroll / all).clamp(0., 1.);
            p.vline(g.w - 18., y..=y + len, Stroke::new(2., th.ink(0.45 * pg.k(4))));
        }
        if let Some((k, words, say, a)) = auto {
            drawn(foot, 5);
            let cy = 0.5 * (foot + g.b) + 1.;
            let room = g.r - x - pg.label(say, th.ink).width(&p) - 40.;
            pg.rise(&p, &pg.label(&words, pg.acc).max(room), pos2(x, cy), Align2::LEFT_CENTER, pg.k(6));
            if self.spread_word(ui, pg, &p, &format!("qh{k}"), say, pos2(g.r, cy), pg.k(6), Rect::EVERYTHING) {
                acts.push(a);
            }
        }
    }

    // a song's row: its number, its cover hanging from the column's end, its name in italics as high as the row, the artist
    // after it on the same line, its length (`slot`: the size its words are laid out at — its place's —, sized to the row)
    #[allow(clippy::too_many_arguments)]
    fn spread_song(&mut self, ui: &egui::Ui, c: &Cx, pg: &Pg, p: &Painter, cols: &Cols, r: Rect, slot: f32, no: Option<usize>, t: &Track, (ink, lit_ink): (Color32, Color32), lit: f32, come: f32, room: &mut u32) {
        let (u, h) = (pg.g.u, r.height());
        let k = if no.is_none() && slot != h && slot < 0.8 * h { 1. } else { h / slot };
        let size = 0.86 * slot;
        let down = (1. - come) * h;
        let p = &p.with_clip_rect(p.clip_rect().intersect(r.expand2(vec2(30., 0.12 * h))));
        let foot = r.center().y + 0.29 * size * k + down;
        let dim = |a: f32| fade(ink, a);
        if let Some(n) = no {
            let s = n.to_string();
            let t = txt(&s, 0.5 * slot, Fam::Poster, mix(dim(0.55), lit_ink, lit));
            sized(ui, p, &t, pos2(cols.x, r.center().y + 0.215 * slot * k + down), k);
        }
        let side = h - (8. * u).max(6.) * if slot < 0.8 * h { 1.9 } else { 1. };
        let at = Rect::from_center_size(pos2(cols.cover - 0.5 * side, r.center().y + down), vec2(side, side));
        let pic = cover(&mut self.covers, &c.ctx, t, room);
        cover_at(p, &pg.th, at, 3., pic);
        let len = ui::mmss(t.dur);
        let len = txt(&len, (12. * u).max(10.), Fam::Mono, dim(0.72)).w(500.).ls(0.);
        let lw = if t.dur > 0. { len.width(p) } else { 0. };
        if lw > 0. {
            on_base(&len, p, cols.len - lw, foot);
        }
        // (a long name: the artist gives way first, then the name's size, and then its end)
        let avail = cols.len - lw - (36. * u).max(20.) - cols.title;
        let title = ital(&t.title, size, ink);
        let tw = title.width(p) * k;
        let gap = (20. * u).max(12.);
        let by = pg.note(&t.artist);
        let by = Txt { col: dim(0.72), ls: 0.11, up: true, ..by };
        // (what the artist has at the least: room for a short name, as long as the name leaves it half the line)
        let least = (by.width(p) + gap).min(0.26 * avail);
        let most = if t.artist.is_empty() { avail } else { avail - least };
        let floor = (24. * u / (size * k)).clamp(0.5, 0.7); // (a big row's name goes down to half: a marker's letters, Stickman, are wide)
        let kt = k * (most / tw.max(1.)).clamp(floor, 1.);
        let tw = (tw * kt / k).min(most);
        let left = avail - tw - gap;
        let title = title.max(tw / kt + 0.5);
        sized(ui, p, &title, pos2(cols.title + 6. * u * lit, foot), kt);
        if !t.artist.is_empty() {
            on_base(&by.max(left), p, cols.title + tw + gap + 6. * u * lit, foot);
        }
    }

    // a small tool — ×, a handle —: quiet, whole under the pointer
    #[allow(clippy::too_many_arguments)]
    pub(super) fn spread_tool(&mut self, ui: &mut egui::Ui, p: &Painter, id: &str, icon: &'static icons::Icon, at: Pos2, size: f32, quiet: f32, ink: Color32, name: &str, sense: Sense) -> Response {
        let r = ui.interact(Rect::from_center_size(at, vec2(34., 34.)), egui::Id::unique(id), sense);
        ui::keyring(ui, &r, name);
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(if !sense.senses_drag() { egui::CursorIcon::PointingHand } else if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        let k = css(ui.ctx(), egui::Id::unique((id, "h")), r.hovered(), 0.2, EASE);
        self.icons.paint(p, icon, at, size, fade(ink, quiet + (1. - quiet) * k * quiet.min(0.02) * 50.));
        r
    }

    // a small word to press at a line's right end, a line under it as the pointer's on it: true when it is
    #[allow(clippy::too_many_arguments)]
    pub(super) fn spread_word(&mut self, ui: &mut egui::Ui, pg: &Pg, p: &Painter, id: &str, say: &str, right: Pos2, come: f32, view: Rect) -> bool {
        let t = pg.label(say, pg.th.ink);
        let w = t.width(p);
        let r = Rect::from_min_max(pos2(right.x - w - 10., right.y - 16.), pos2(right.x + 10., right.y + 16.)).intersect(view);
        let h = ui::hit(ui, id, r, say);
        let k = css(ui.ctx(), egui::Id::unique((id, "h")), h.hovered(), 0.3, EASE);
        pg.rise(p, &t, right, Align2::RIGHT_CENTER, come);
        if k > 0. {
            p.hline(right.x - w * k..=right.x, right.y + 10., Stroke::new(1., pg.th.ink));
        }
        h.clicked()
    }

    /// How many songs are to come, and how long they are together (none: some of them it doesn't know).
    fn queue_ahead(&self) -> (usize, Option<f64>) {
        let rest: Vec<&Track> = (if self.pl.shuffling() { &[][..] } else { self.pl.rest() }).iter().chain(self.radio_ahead()).collect();
        let n = self.pl.up_next.len() + rest.len() + if self.pl.shuffling() { self.pl.round_left() } else { 0 };
        let all = !self.pl.shuffling() && self.pl.up_next.iter().chain(rest.iter().copied()).all(|t| t.dur > 0.);
        (n, all.then(|| self.pl.up_next.iter().chain(rest).map(|t| t.dur).sum()))
    }
}

// (the size a row's words are laid out at: the smallest of the places' sizes it's no higher than)
fn high_of(hs: &[f32; 10], h: f32) -> f32 {
    hs.iter().copied().filter(|x| *x >= h - 0.3).fold(hs[0], f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    // the rows go up through the sizes without a jump, the parts' names keep theirs, and the list ends at its foot
    #[test]
    fn rows_grow_as_they_come_up_and_never_jump() {
        let hs = highs(1., 700.);
        assert!(hs.windows(2).all(|w| w[0] >= w[1]) && hs[9] >= 34. && (high(&hs, 0.5) - 0.5 * (hs[0] + hs[1])).abs() < 0.01);
        let mut kinds = vec![None; 24];
        (kinds[0], kinds[5]) = (Some(36.), Some(36.));
        let end = most(&kinds, &hs, 500.);
        let foot = walk(&kinds, &hs, end, 0.).last().map(|l| l.0 + l.1).unwrap();
        assert!(end > 0. && (foot - 500.).abs() < 1., "{end} {foot}");
        let mut last = walk(&kinds, &hs, 0., 0.);
        for i in 1..=(end as usize) {
            let l = walk(&kinds, &hs, i as f32, 0.);
            for (a, b) in l.iter().zip(&last) {
                let folds = a.0 == 0. || b.0 == 0.; // (the one at the top, folding away as the next comes)
                assert!(folds || (a.0 - b.0).abs() < 2.6 && (a.1 - b.1).abs() < 1.5, "at {i}: {a:?} {b:?}");
            }
            assert!(l.windows(2).all(|w| w[1].0 == 0. || (w[0].0 + w[0].1 - w[1].0).abs() < 0.01));
            last = l;
        }
        assert_eq!(most(&kinds[..3], &hs, 500.), 0.);
        assert_eq!((high_of(&hs, hs[3]), high_of(&hs, hs[3] + 2.)), (hs[3], hs[2]));
    }
}
