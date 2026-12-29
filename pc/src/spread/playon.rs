// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Play on a TV or speaker as a page: where the song plays is the poster — this computer, or the TV's name —, the others
//! under it in italics, a line each; at the right, run off the edge, the cover of what plays. One pressed rises and stands
//! up in capitals, faint till it's reached, and the one before it steps down into the list.
use super::*;
use crate::cast::Act as To;
use crate::model::Track;
use crate::screen::{big_cover, is_bare};
use crate::Act;

#[derive(Default)]
pub struct State {
    frame: u64,
    on: (String, String),  // (the poster: whose it is, and its words)
    was: (String, String), // (the one before it)
    since: f64,            // (since when it's this one)
    rows: Vec<(String, f64, f32)>, // (the others as last drawn: whose, since when, their top)
    up: Option<f32>,       // (where the one just pressed rises from)
    down: bool,            // (which way the list was last turned)
    covers: Vec<(String, Track, f64)>, // (what's on the cover, and while it changes the one before it: since when)
}

impl App {
    pub(super) fn spread_playon(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>, room: &mut u32) {
        let (g, th, p, ctx, u, now) = (pg.g, pg.th, pg.p.clone(), c.ctx.clone(), pg.g.u, self.t);
        let nr = ctx.cumulative_frame_nr();
        let fresh = self.spread.playon.frame + 1 < nr;
        if fresh {
            self.spread.playon = State { since: now - 9., ..State::default() };
        }
        self.spread.playon.frame = nr;
        let (rows, note, looking) = self.cast_rows();
        let whose = |a: &To| if let To::Pick(id) = a { id.clone() } else { String::new() };
        let coming = self.cast.coming.clone();
        // (what's being reached is the poster already)
        let on = rows.iter().position(|r| !coming.is_empty() && whose(&r.3) == coming).or_else(|| rows.iter().position(|r| r.2)).unwrap_or(0);
        let st = &mut self.spread.playon;
        let who = (whose(&rows[on].3), rows[on].0.clone());
        if st.on != who {
            if !fresh {
                st.up = st.rows.iter().find(|r| r.0 == who.0).map(|r| r.2);
                (st.was, st.since) = (std::mem::take(&mut st.on), now);
            }
            st.on = who;
        }
        let (since, was) = (st.since, st.was.clone());
        if now - since < 0.7 {
            ctx.request_repaint();
        }

        // ---------- the top line: its name, Look again, a word on how it goes; Close ----------
        let t = pg.label("Play on", th.ink);
        let mut x = g.m + t.width(&p) + (56. * u).max(30.);
        pg.rise(&p, &t, pos2(g.m, g.slug), Align2::LEFT_CENTER, pg.k(0));
        if !looking {
            let t = pg.label("Look again", pg.acc);
            let w = t.width(&p);
            let hr = ui::hit(ui, "cast-look", Rect::from_min_max(pos2(x - 10., g.slug - 18.), pos2(x + w + 10., g.slug + 18.)), "Look again");
            let k = css(&ctx, egui::Id::unique("cast-look-h"), hr.hovered(), 0.3, EASE);
            pg.rise(&p, &t, pos2(x, g.slug), Align2::LEFT_CENTER, pg.k(0));
            if k > 0. {
                p.hline(x..=x + w * k, g.slug + 11., Stroke::new(1., pg.acc));
            }
            if hr.clicked() {
                acts.push(Act::Cast(To::Look));
            }
            x += w + (34. * u).max(20.);
        }
        let alone = rows.len() == 1; // (nothing found: the word goes where the list would be)
        if !alone {
            let room = g.r - pg.label("Close", th.ink).width(&p) - (40. * u).max(24.) - x;
            pg.rise(&p, &pg.note(&note).wrap(room), pos2(x, g.slug), Align2::LEFT_CENTER, pg.k(1));
        }
        self.spread_close(ui, pg, th.ink);

        // ---------- the poster: where it plays; one just picked grows once the one before it has sunk ----------
        let w = g.r - g.m;
        let cap = (0.38 * g.s).min(1.35 * nat(&rows[0].0, w)); // (a theme's wide letters lower: the list starts higher)
        let foot = g.t + (72. * u).max(54.) + cap;
        let ink = css_to(&ctx, egui::Id::unique("cast-ink"), if coming.is_empty() { 0.9 } else { 0.45 }, 0.35, OUT, now);
        let sink = if crate::cursor::motion() { ((now - since) as f32 / 0.16).clamp(0., 1.) } else { 1. };
        let (say, up) = if sink < 1. { (was.1.clone(), 1. - sink * sink) } else { (rows[on].0.clone(), eased(now, since + 0.16, 0.42)) };
        let (lines, gap) = wood(&say, w, cap, cap);
        let gaps = gap * lines.len().saturating_sub(1) as f32;
        let k = ((cap - gaps) / lines.iter().map(|l| l.1).sum::<f32>().max(1.)).clamp(1., 1.35); // (a long name drawn up, as spread.rs's height has it)
        ui::hit(ui, &format!("cast-dev-{on}"), Rect::from_min_max(pos2(g.m, foot - cap), pos2(g.r, foot)), &format!("{}, {}", rows[on].0, if coming.is_empty() { "playing here" } else { "being reached" }));
        let mut y = foot;
        for (i, (s, c, w)) in lines.iter().rev().enumerate() {
            poster(&p, s, pos2(g.m, y), *w, c * k, th.ink(ink), up * pg.come(0.08 + 0.05 * i as f32, 0.5));
            y -= c * k + gap;
        }

        // ---------- the cover of what plays ----------
        let y = foot + (40. * u).max(24.);
        let h = g.b - y;
        let mut x1 = g.r;
        if let Some(t) = self.pl.current.clone() {
            x1 = g.w - h - (60. * u).max(34.);
            let q = &mut self.spread.playon.covers;
            if q.last().is_none_or(|l| l.0 != t.id) {
                q.push((t.id.clone(), t, if q.is_empty() { now - 1. } else { now }));
                let n = q.len();
                q.drain(..n.saturating_sub(2));
            }
            let r = Rect::from_min_size(pos2(g.w - h * pg.come(0., 0.55), y), vec2(h, h));
            let pc = p.with_clip_rect(r.intersect(p.clip_rect()));
            for (_, t, t0) in self.spread.playon.covers.clone() {
                let k = bez(EASE, ((now - t0) / 0.45).clamp(0., 1.) as f32);
                if k < 1. {
                    ctx.request_repaint();
                }
                let pic = big_cover(&mut self.covers, &ctx, &t, room).filter(|_| !is_bare(&t.id));
                let seen = pic.map_or(0., |i| crate::smooth::seen(i.0));
                if seen < 1. {
                    // (none, or not here yet: its name on the mood's colour)
                    pg.fill(&pc, r, pg.field, k);
                    let pad = (30. * u).max(16.);
                    let (lines, gap) = wood(&t.title, h - 2. * pad, 0.7 * h, h - 2. * pad);
                    let mut y = r.bottom() - pad;
                    for (s, c, w) in lines.iter().rev().filter(|_| pic.is_none()) {
                        poster(&pc, s, pos2(r.left() + pad, y), *w, *c, fade(pg.on, k), 1.);
                        y -= c + gap;
                    }
                }
                if let Some(pic) = pic {
                    picture(&pc, pic, r, k * seen);
                }
            }
        }

        // ---------- the others ----------
        let rh = h / 3.;
        let view = Rect::from_min_max(pos2(0., y), pos2(x1 + 10., g.b));
        if alone {
            let t = ital(&note, 0.6 * rh, th.ink(0.8)).wrap(x1 - g.m);
            p.hline(g.m..=g.m + (x1 - g.m) * pg.k(2), y, Stroke::new(1., th.ink(0.16)));
            pg.rise(&p, &t, pos2(g.m, y + 0.5 * rh.max(t.galley(&p).size().y + 0.2 * rh)), Align2::LEFT_CENTER, pg.k(2));
        }
        let most = ((rows.len() - 1) as f32 * rh - h).max(0.);
        let (by, dt) = ctx.input(|i| (if i.pointer.hover_pos().is_some_and(|a| view.contains(a)) { i.smooth_scroll_delta.y } else { 0. }, i.stable_dt.min(0.05)));
        if by != 0. {
            self.spread.playon.down = by < 0.;
            self.scroll -= by;
        } else {
            // (it comes to rest on a whole line, on the way it was going)
            let at = self.scroll / rh;
            let rest = rh * if self.spread.playon.down { (at - 0.05).ceil() } else { (at + 0.05).floor() };
            if (rest - self.scroll).abs() > 0.3 && crate::cursor::motion() {
                self.scroll += (rest - self.scroll) * (1. - (-14. * dt).exp());
                ctx.request_repaint();
            } else {
                self.scroll = rest;
            }
        }
        self.scroll = self.scroll.clamp(0., most);
        let last = std::mem::take(&mut self.spread.playon.rows);
        let size = 0.8 * rh;
        let mut dy = 0.;
        for (j, i) in (0..rows.len()).filter(|i| *i != on).enumerate() {
            let (name, sub, _, a) = &rows[i];
            let key = whose(a);
            let id = egui::Id::unique(("cast-row", key.as_str()));
            let had = last.iter().find(|l| l.0 == key);
            // (one that steps down comes from just under the poster; one just found comes up in its own place)
            let down = !fresh && now - since < 0.5 && was.0 == key;
            let born = had.map_or(if fresh { now - 9. } else { now }, |l| l.1);
            if had.is_none() {
                let from = j as f32 - if down { 0.5 } else { 0. };
                ctx.data_mut(|d| d.insert_temp(id, (from, from, now - 1.)));
            }
            let top = y + css_to(&ctx, id, j as f32, 0.42, OUT, now) * rh - self.scroll;
            self.spread.playon.rows.push((key, born, top));
            let r = Rect::from_min_size(pos2(g.m, top), vec2(x1 - g.m, rh));
            let come = pg.k(2 + j) * eased(now, born, 0.42);
            if come < 1. {
                ctx.request_repaint();
            }
            let seen = if down { come } else { shows(r, view) };
            let before = ui::keys_at(&ctx);
            if seen > 0. || r.intersects(view.expand(rh)) {
                let hr = ui::hit(ui, &format!("cast-dev-{i}"), r.intersect(view), name);
                let lit = css(&ctx, id.with("lit"), hr.hovered(), 0.25, OUT);
                let mut p = p.clone();
                p.multiply_opacity(seen);
                p.hline(r.left()..=r.left() + r.width() * come, top, Stroke::new(1., th.ink(0.16)));
                let what = self.cast_what(a);
                let what = if sub.starts_with("Open") { format!("{what} | {sub}") } else { what.to_string() };
                let t = pg.label(&what, mix(th.ink(0.72), pg.acc, lit));
                let room = r.width() - t.width(&p) - (40. * u).max(20.);
                pg.rise(&p, &t, pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, come);
                pg.rise(&p, &ital(name, size, th.ink).max(room), pos2(r.left() - 2. + 14. * u * lit, r.center().y - 0.03 * rh), Align2::LEFT_CENTER, if down { 1. } else { come });
                if hr.clicked() {
                    acts.push(Act::Cast(a.clone()));
                }
            }
            if ui::keys_came(&ctx, before) {
                dy += ui::into_view(r, view); // (the keys came to it: brought into view)
            }
        }
        self.scroll += dy;
        // (the one pressed, on its way up out of the list)
        if let Some(top) = self.spread.playon.up {
            let k = eased(now, since, 0.3);
            if k < 1. {
                ital(&rows[on].0, size, th.ink((1. - k).powi(2))).max(x1 - g.m).paint(&p.with_clip_rect(view), pos2(g.m - 2., top + (0.47 - 0.6 * k) * rh), Align2::LEFT_CENTER);
            } else {
                self.spread.playon.up = None;
            }
        }
        // (how far down the list one is)
        if most > 0. {
            let len = (h * h / (h + most)).max(40.);
            let y = y + (h - len) * (self.scroll / most).clamp(0., 1.);
            p.vline(x1 + (24. * u).max(13.), y..=y + len, Stroke::new(2., th.ink(0.45 * pg.k(4))));
        }
    }
}
