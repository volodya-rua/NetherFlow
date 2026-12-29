// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The equalizer as a page: the preset's own name, as wide as the window, its letters bent to the curve it makes; the
//! points on the curve are dragged, the letters go along. Under it, everything else the Equalizer panel has. Scrolled
//! down, the word lies down first (still there to use), then the rest goes by under it.
use super::*;
use crate::eq::{self, band_name, Act as Eq, LABELS};
use crate::Act;
use egui::epaint::Vertex;
use egui::{Mesh, Sense, Shape};

#[derive(Default)]
pub struct State {
    word: String, // (the word standing, the one before it, and since when)
    was: String,
    since: f64,
    list: f32, // (the headphones' list, how far it's scrolled)
}

// (which column a part goes in, in this order down it: the presets' wide one, then the three beside it; one not named
// here goes under the shortest)
const PLACES: [&[&str]; 4] = [
    &["Drift off", "Wake up", "Play on"],
    &["360 sound", "Singer close", "Crossfeed", "Feel the bass"],
    &["Audio profile", "Quality", "Loudness", "By style"],
    &["Dream mode", "Night mode", "Clarity", "Loudness at low volume"],
];

/// The curve's height at `f` bands from the first (a Catmull-Rom line through them, level past the two ends; `straight`:
/// from point to point).
fn along(g: &[f32; 10], f: f32, straight: bool) -> f32 {
    let f = f.clamp(-0.5, 9.5);
    let i = f.floor();
    let t = f - i;
    let at = |j: f32| g[j.clamp(0., 9.) as usize];
    let (a, b, c, d) = (at(i - 1.), at(i), at(i + 1.), at(i + 2.));
    if straight {
        return b + (c - b) * t;
    }
    b + 0.5 * t * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
}

/// A word as often as its letters come nearest their own width: "ROCK ROCK ROCK", but "ELECTRONIC" once.
fn often(s: &str, w: f32, cap: f32) -> String {
    let off = |n: usize| (wide(&vec![s; n].join(" "), cap) / w).ln().abs();
    let n = (1..=6).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(1);
    vec![s; n].join(" ")
}

/// A poster word whose letters reach from `foot` up to `top` at each place across: one picture in upright strips, two
/// pixels wide.
#[allow(clippy::too_many_arguments)]
fn bent(p: &Painter, s: &str, x: f32, w: f32, foot: f32, cap: f32, top: impl Fn(f32) -> f32, col: Color32) {
    let Some((tex, r)) = drawn(p.ctx(), s, w, cap) else { return };
    let n = (r.width() / 2.).ceil().max(2.) as u32;
    let mut m = Mesh::with_texture(tex);
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let px = x + r.min.x + k * r.width();
        let h = ((foot - top(px)) / cap).max(0.);
        m.vertices.push(Vertex { pos: pos2(px, foot + r.min.y * h), uv: pos2(k, 0.), color: col });
        m.vertices.push(Vertex { pos: pos2(px, foot + r.max.y * h), uv: pos2(k, 1.), color: col });
        if i > 0 {
            let j = 2 * i;
            m.indices.extend_from_slice(&[j - 2, j - 1, j, j - 1, j + 1, j]);
        }
    }
    p.add(Shape::mesh(m));
}

impl App {
    pub(super) fn spread_sound(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>) {
        let (g, th, ctx, u, now) = (pg.g, pg.th, c.ctx.clone(), pg.g.u, self.t);
        let (x0, w) = (g.m, g.r - g.m);
        let pass = ctx.cumulative_pass_nr();
        let opened = self.eq.drawn == 0 || pass > self.eq.drawn;
        if opened {
            (self.eq.naming, self.eq.renaming, self.eq.menu) = (None, None, None);
            self.spread.sound = State::default();
        }
        if opened || now - self.eq.looked > 3. {
            self.eq.looked = now;
            self.eq_look_up_outputs(); // (a speaker plugged in or out is noticed)
        }
        self.eq.drawn = pass + 1;
        let cv = self.eq_curve(&th);
        let col = if cv.col == th.a { pg.acc } else { cv.col };

        // ---------- the top line: its name, On or Off, what's playing at what quality; the search line; Close ----------
        let on = self.eq.on;
        let label = pg.label("Sound", th.ink);
        let lw = label.width(&pg.p);
        pg.rise(&pg.p, &label, pos2(x0, g.slug), Align2::LEFT_CENTER, pg.k(0));
        let size = (38. * u).max(26.);
        let both = [Say::new(if on { "eq-switch-on" } else { "eq-switch" }, "On", on), Say::new(if on { "eq-switch" } else { "eq-switch-off" }, "Off", !on)];
        let got = run(ui, pg, &pg.p, "eq-on", &both, pos2(x0 + lw + 38. * u, g.slug - 22.), 400., size, 44., th.ink, 0, Rect::EVERYTHING, now);
        if got.get(on as usize).is_some_and(|r| r.as_ref().is_some_and(|r| r.clicked())) {
            acts.push(Act::Eq(Eq::Switch));
        }
        let (words, _) = crate::pfind::begin(&ctx, "eq"); // (what's typed: presets and bands named so stand, the rest is faint)
        let has = |n: &str| words.is_empty() || crate::pfind::has(n, &words);
        let after = x0 + lw + 38. * u + lay(&pg.p, &both, 400., size).0.last().map_or(0., |l| l.1 + l.2) + 40. * u;
        let close = pg.label("Close", th.ink).width(&pg.p);
        let find = Rect::from_min_max(pos2(g.r - close - 64. * u - (0.225 * w).max(264.), g.slug - 17.), pos2(g.r - close - 64. * u, g.slug + 19.));
        let playing = self.quality_now();
        if !playing.is_empty() {
            let t = format!("Playing now: {playing}");
            pg.rise(&pg.p, &pg.note(&t).max(find.left() - after - 24.), pos2(after, g.slug), Align2::LEFT_CENTER, pg.k(1));
        }
        crate::pfind::line(ui, &pg.p, &th, &mut self.icons, "eq", find, None, "Find a preset or band", pg.k(1));
        self.spread_close(ui, pg, th.ink);

        // ---------- what's under the word, measured: how far the page goes ----------
        let shown = self.knob_list("Built-in presets");
        let mine: Vec<String> = self.eq_mine().into_iter().map(|m| m.0).collect();
        let naming = self.eq.naming.is_some();
        let preset = self.eq.preset.clone();
        let say = |id: String, n: &'static str| Say { dim: !has(n), ..Say::new(id, n, preset == n) };
        let mut presets: Vec<Say> = eq::PRESETS.iter().filter(|p| shown.contains(&p.0)).map(|p| say(format!("eq-preset-{}", p.0), p.0)).collect();
        let own = presets.len();
        presets.extend(mine.iter().map(|n| Say { dim: !has(n), ..Say::new(format!("eq-mine-{n}"), n, preset == *n) }));
        let bands = if words.is_empty() { 0 } else { (0..10).filter(|i| has(&band_name(*i))).count() };
        crate::pfind::found(&ctx, "eq", bands + if words.is_empty() { presets.len() + 1 } else { presets.iter().filter(|s| !s.dim).count() }); // (as its card counts them)
        presets.push(Say::new("eq-add", "+ Add", false));
        let gap = (48. * u).max(26.);
        let cols = [0.37, 0.2, 0.205, 0.225].map(|f| f * (w - 3. * gap));
        let size = fit(&pg.p, &presets, cols[0], (42. * u).max(24.), 3, 18.);
        let lh = 1.13 * size;
        let rows = self.eq_rows();
        let knobs = self.tune_knobs();
        let hp = self.store.json("netherflow.hp").clone();
        let has_hp = hp["filters"].as_array().is_some_and(|f| !f.is_empty());
        let hp_name = hp["name"].as_str().unwrap_or("").to_string();
        let hp_note = if has_hp {
            format!("Measured by {} | {} | preamp {} dB", hp["by"].as_str().unwrap_or(""), ui::many(hp["filters"].as_array().map_or(0, Vec::len), "filter"), hp["pre"].as_f64().unwrap_or(0.))
        } else {
            "Evens out your headphones' own sound (AutoEQ).".into()
        };
        // (each part, by its column: its name, its choices, its note, and what else is under them)
        enum More {
            None,
            Tune,
            Own(bool), // (Drift off's minutes, or Wake up's hour)
            Naming,
            Strength,
        }
        struct Bit<'a> {
            part: Part<'a>,
            label: &'static str,
            more: More,
            high: f32,
        }
        let row_h = (58. * u).max(44.);
        let mut stacks: [Vec<Bit>; 4] = Default::default();
        stacks[0].push(Bit { part: Part { name: "Presets", words: presets, note: "Drag a point, or a letter." }, label: "", more: if naming { More::Naming } else { More::None }, high: 0. });
        let part = |r: &'_ (&'static str, Vec<String>, String, String)| -> (Vec<(String, String, bool)>, String) { (r.1.iter().map(|n| (format!("eq-{}-{n}", r.0), n.clone(), *n == r.2)).collect(), r.3.clone()) };
        let made: Vec<(&'static str, Vec<(String, String, bool)>, String, bool)> = rows.iter().map(|r| { let (a, b) = part(r); (r.0, a, b, r.2 == crate::mood::OWN) }).collect();
        let hp_words = if has_hp { vec![("eq-hp-pick".to_string(), hp_name.clone(), true), ("eq-hp-off".into(), "Off".into(), false)] } else { vec![("eq-hp-pick".to_string(), "Find yours".to_string(), false)] };
        let named: Vec<&str> = PLACES.iter().flat_map(|c| c.iter().copied()).collect();
        for (i, labels) in PLACES.iter().enumerate() {
            for l in labels.iter() {
                let Some(m) = made.iter().find(|m| m.0 == *l) else { continue };
                let more = if *l == "Audio profile" && !knobs.is_empty() { More::Tune } else if m.3 { More::Own(*l == "Drift off") } else { More::None };
                stacks[i].push(Bit { part: Part { name: m.0, words: m.1.iter().map(|w| Say::new(w.0.clone(), &w.1, w.2)).collect(), note: &m.2 }, label: m.0, more, high: 0. });
                if *l == "Dream mode" {
                    stacks[i].push(Bit { part: Part { name: "Headphones", words: hp_words.iter().map(|w| Say::new(w.0.clone(), &w.1, w.2)).collect(), note: &hp_note }, label: "Headphones", more: if has_hp { More::Strength } else { More::None }, high: 0. });
                }
            }
        }
        for m in made.iter().filter(|m| !named.contains(&m.0)) {
            stacks[0].push(Bit { part: Part { name: m.0, words: m.1.iter().map(|w| Say::new(w.0.clone(), &w.1, w.2)).collect(), note: &m.2 }, label: m.0, more: More::None, high: 0. });
        }
        for (s, w) in stacks.iter_mut().zip(cols) {
            for b in s {
                let extra = match b.more {
                    More::None => 0.,
                    More::Tune => knobs.len() as f32 * row_h,
                    More::Own(_) | More::Naming => row_h,
                    More::Strength => row_h + 8. * u,
                };
                b.high = b.part.high(pg, w, size, lh) + extra + 22. * u;
            }
        }

        // ---------- the word: its foot goes up as the page is scrolled ----------
        let top = g.t + (98. * u).max(76.);
        let (band_h, foot0) = ((30. * u).max(20.), g.t + 0.66 * g.s);
        let bh0 = foot0 - band_h - top;
        let shrink = 0.62 * bh0;
        let under = (26. * u).max(14.);
        let tall = stacks.iter().map(|s| s.iter().map(|b| b.high).sum::<f32>()).fold(0., f32::max);
        let most = (foot0 + under + tall - g.b).max(0.);
        let open = css(&ctx, egui::Id::unique("spread-hp-open"), self.eq.hp_open, 0.35, OUT);
        let over_list = self.eq.hp_open;
        if !over_list && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|a| a.y > g.t && a.y < g.b) {
            self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.scroll = self.scroll.clamp(0., most);
        let lay_down = self.scroll.min(shrink).max(open * shrink);
        let foot = foot0 - lay_down; // (its bands' names' foot)
        let base = foot - band_h;
        let bh = base - top;
        let zero = top + 0.42 * bh;
        let k = 0.42 * bh / 12.;
        let off = (13. * u).max(7.);
        let x_of = |i: usize| x0 + (i as f32 + 0.5) * w / 10.;
        let lit = css(&ctx, egui::Id::unique("spread-eq-on"), on, 0.35, OUT);
        // (each band glides to a preset's place for it; the one held is under the pointer)
        let mut v = [0f32; 10];
        for (i, v) in v.iter_mut().enumerate() {
            let id = egui::Id::unique(("spread-band", i));
            if self.eq.drag == Some(i) || opened {
                ctx.data_mut(|d| d.insert_temp(id, (self.eq.g[i], self.eq.g[i], now - 1.)));
            }
            *v = css_to(&ctx, id, self.eq.g[i], 0.35, OUT, now) * lit;
        }
        let at = |x: f32| zero - along(&v, (x - x0) / (w / 10.) - 0.5, cv.straight) * k;
        let word = often(if self.eq.preset == "Custom" { "Yours" } else { &self.eq.preset }, w, 0.58 * bh0);
        let st = &mut self.spread.sound;
        if st.word != word {
            (st.was, st.since) = (std::mem::replace(&mut st.word, word.clone()), if opened { now - 9. } else { now });
        }
        // (the lines at +12, 0 and −12, the window across, behind it all)
        for (db, s) in [(12., "+12"), (0., "0"), (-12., "\u{2212}12")] {
            let y = zero - db * k;
            pg.p.hline(0.0..=g.w * pg.k(1), y, Stroke::new(1., th.ink(0.18)));
            pg.note(s).paint(&pg.p, pos2(g.w - 12., y - 10.), Align2::RIGHT_CENTER);
        }
        let ink = fade(th.ink, 0.3 + 0.62 * lit);
        let cap = 0.8 * bh0;
        let since = (now - self.spread.sound.since) as f32;
        let (sink, grow) = if crate::cursor::motion() { ((since / 0.16).clamp(0., 1.), bez(OUT, ((since - 0.16) / 0.42).clamp(0., 1.))) } else { (1., 1.) };
        if grow < 1. {
            ctx.request_repaint();
        }
        let up = pg.come(0., 0.55);
        if sink < 1. {
            let was = self.spread.sound.was.clone();
            bent(&pg.p, &was, x0, w, base, cap, |x| base - (base - at(x)) * (1. - sink * sink) * up, ink);
        } else {
            bent(&pg.p, &word, x0, w, base, cap, |x| base - (base - at(x)) * grow * up, ink);
        }
        // the headphones' own correction, dashed
        if has_hp {
            let f: Vec<(String, f64, f64, f64)> = hp["filters"].as_array().map_or(Vec::new(), |a| a.iter().map(|x| (x[0].as_str().unwrap_or("").to_string(), x[1].as_f64().unwrap_or(1000.), x[2].as_f64().unwrap_or(0.), x[3].as_f64().unwrap_or(0.7))).collect());
            let pts: Vec<Pos2> = eq::hp_curve(hp["pre"].as_f64().unwrap_or(0.), &f).into_iter().map(|q| pos2(x0 + (q.x - eq::eqx(0)) / (eq::eqx(1) - eq::eqx(0)) * w / 10. + 0.05 * w, zero - (95. - q.y) / 6.25 * k)).filter(|q| q.x >= x0 && q.x <= x0 + w).collect();
            pg.p.extend(Shape::dashed_line(&pts, Stroke::new((1.6 * u).max(1.2), fade(col, 0.8)), 6. * u, 7. * u));
        }
        // the curve once more, as a line over the letters, and a point on each band
        let line: Vec<Pos2> = (0..=(w / 4.) as usize).map(|i| (x0 + i as f32 * 4.).min(x0 + w)).map(|x| pos2(x, base - (base - at(x)) * up - off)).collect();
        pg.p.line(line, Stroke::new((2.4 * u).max(1.6), fade(col, lit)));
        let area = Rect::from_min_max(pos2(x0, g.slug + 24.), pos2(x0 + w, foot));
        self.eq.graph = Some(area);
        let pointer = ctx.input(|i| i.pointer.hover_pos()).filter(|a| area.contains(*a));
        let band = |x: f32| ((x - x0) / (w / 10.)).floor().clamp(0., 9.) as usize;
        for i in 0..10 {
            let q = pos2(x_of(i), base - (base - (zero - v[i] * k)) * up - off);
            let fr = ui.interact(Rect::from_center_size(q, vec2(44., 44.)), egui::Id::unique(("eq-band", i)), Sense::focusable_noninteractive());
            if fr.has_focus() {
                ctx.memory_mut(|m| m.set_focus_lock_filter(fr.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
                let (a, b, home, big) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::Home), i.modifiers.shift));
                let step = if a { 1. } else if b { -1. } else { 0. } * if big { 3. } else { 1. };
                if step != 0. || home {
                    acts.push(Act::Eq(Eq::Band(i, if home { 0. } else { (self.eq.g[i] + step).clamp(-12., 12.) }, true)));
                }
            }
            ui::keyring(ui, &fr, &band_name(i));
            let named = has(&band_name(i));
            let hot = fr.has_focus() || self.eq.drag == Some(i) || pointer.is_some_and(|a| band(a.x) == i) || !words.is_empty() && named;
            let h = css(&ctx, egui::Id::unique(("spread-band-h", i)), hot, 0.2, EASE);
            let a = lit * if named { 1. } else { 0.25 };
            let r = (8.5 * u).max(6.) * cv.point.0 / 8.;
            pg.p.circle_filled(q, r * (1. + 0.35 * h), fade(mix(col, th.ink, 0.25 * h), a));
            let seen = [0., h, 1.][cv.values.min(2) as usize];
            if seen > 0. {
                let g = self.eq.g[i];
                txt(&format!("{}{g}", if g > 0. { "+" } else { "" }), (24. * u).max(15.), Fam::Poster, fade(th.ink, a * seen * pg.k(4))).paint(&pg.p, pos2(q.x, q.y - r - (18. * u).max(13.)), Align2::CENTER_CENTER);
            }
            let t = pg.note(LABELS[i]);
            Txt { col: th.ink(if named { 0.55 + 0.45 * h } else { 0.25 }), ..t }.paint(&pg.p, pos2(q.x, base + (19. * u).max(12.)), Align2::CENTER_CENTER);
        }
        let gr = ui.interact(area, egui::Id::unique("eq-graph"), Sense::CLICK | Sense::DRAG);
        if gr.hovered() || gr.dragged() {
            ctx.set_cursor_icon(if gr.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        if gr.double_clicked() {
            if let Some(a) = ctx.input(|i| i.pointer.latest_pos()) {
                acts.push(Act::Eq(Eq::Band(band(a.x), 0., true))); // (pressed twice: back to 0)
            }
            self.eq.drag = None;
        } else if gr.is_pointer_button_down_on() {
            if let Some(a) = ctx.input(|i| i.pointer.latest_pos()) {
                let i = *self.eq.drag.get_or_insert(band(a.x));
                let to = ((zero - a.y - off) / k * 2.).round().clamp(-24., 24.) / 2.;
                if to != self.eq.g[i] || self.eq.preset != "Custom" || !on {
                    acts.push(Act::Eq(Eq::Band(i, to, false)));
                }
            }
        } else if let Some(i) = self.eq.drag.take() {
            acts.push(Act::Eq(Eq::Band(i, self.eq.g[i], true))); // (let go: kept)
        }

        // ---------- everything else, under it ----------
        let view = Rect::from_min_max(pos2(0., foot + 2.), pos2(g.w, g.b));
        let mut p = pg.p.with_clip_rect(view);
        p.multiply_opacity(1. - open);
        let y0 = foot + under - (self.scroll - lay_down.min(self.scroll));
        let mut menu_at = None;
        let mut x = x0;
        let mut dy = 0.;
        for (i, stack) in stacks.into_iter().enumerate().filter(|_| open < 1.) {
            let mut y = y0;
            for b in stack {
                let (from, bottom) = (y, y + b.high);
                y = bottom;
                if from > view.bottom() || bottom < view.top() {
                    continue;
                }
                let before = ui::keys_at(&ctx);
                let (got, mut end) = b.part.draw(ui, pg, &p, pos2(x, from), cols[i], size, lh, 2 + i, view, now);
                for (r, it) in got.iter().zip(&b.part.words) {
                    let Some(r) = r else { continue };
                    match b.label {
                        // the presets: a press picks, a right-click has its own menu, yours have an × of their own
                        "" => {
                            let j = b.part.words.iter().position(|w| std::ptr::eq(w, it)).unwrap_or(0);
                            if it.id == "eq-add" {
                                if r.clicked() {
                                    acts.push(Act::Eq(Eq::Name(if naming { None } else { Some(self.eq_new_name()) })));
                                }
                                continue;
                            }
                            if r.secondary_clicked() {
                                acts.push(Act::Eq(Eq::Menu(Some(it.say.to_string()))));
                            }
                            if self.eq.menu.as_deref() == Some(it.say) {
                                menu_at = Some(r.rect);
                            }
                            if j >= own {
                                let at = pos2(r.rect.right() - 0.06 * size, r.rect.center().y - 0.3 * size);
                                if self.spread_tool(ui, &p, &format!("eq-mine-x-{}", it.say), &crate::icons::X, at, 0.26 * size, 0.7, th.ink, &format!("Remove {}", it.say), Sense::click()).clicked() {
                                    acts.push(Act::Eq(Eq::Remove(it.say.to_string())));
                                    continue;
                                }
                            }
                            if r.clicked() {
                                acts.push(Act::Eq(Eq::Preset(it.say.to_string())));
                            }
                        }
                        "Headphones" if r.clicked() => acts.push(Act::Eq(if it.id == "eq-hp-off" { Eq::HpOff } else { Eq::HpOpen })),
                        l if r.clicked() => acts.push(Act::Set(l, it.say.to_string())),
                        _ => {}
                    }
                }
                match b.more {
                    More::None => {}
                    More::Naming => {
                        // (Add: a line to name it on, and Add or Cancel)
                        let r = Rect::from_min_size(pos2(x, end + 6. * u), vec2(0.5 * cols[i], 0.72 * row_h));
                        let mut name = self.eq.naming.clone().unwrap_or_default();
                        let f = field(ui, pg, egui::Id::unique("eq-name"), &mut name, r, 0.8 * size, "Name it", view);
                        if std::mem::take(&mut self.eq.name_focus) {
                            f.request_focus();
                            dy += ui::into_view(r.expand(8.), view);
                        }
                        if f.changed() {
                            acts.push(Act::Eq(Eq::Name(Some(name.chars().take(30).collect()))));
                        }
                        let enter = f.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                        let say = [Say::new("eq-name-add", if self.eq.renaming.is_some() { "Rename" } else { "Add" }, true), Say::new("eq-name-cancel", "Cancel", false)];
                        let got = run(ui, pg, &p, "eq-naming", &say, pos2(r.right() + 28. * u, r.top()), 0.5 * cols[i], 0.8 * size, r.height(), th.ink, 0, view, now);
                        let hit = |j: usize| got.get(j).is_some_and(|r| r.as_ref().is_some_and(|r| r.clicked()));
                        if hit(0) || enter {
                            acts.push(Act::Eq(Eq::Keep));
                        } else if hit(1) {
                            acts.push(Act::Eq(Eq::Name(None)));
                        }
                    }
                    More::Tune => {
                        for (kn, val) in &knobs {
                            let foot = end + row_h;
                            let shown = match kn.unit {
                                "%" => format!("{:.0} %", val * 100.),
                                "ratio" => format!("{val:.1} : 1"),
                                _ => format!("{val:+.1} dB"),
                            };
                            let r = Rect::from_min_max(pos2(x, end), pos2(x + cols[i], foot));
                            let kk = shows(r, view);
                            let mut pk = p.clone();
                            pk.multiply_opacity(kk);
                            pg.note(&kn.name).paint(&pk, pos2(x, end + (15. * u).max(11.)), Align2::LEFT_CENTER);
                            let f = ((val - kn.lo) / (kn.hi - kn.lo)).clamp(0., 1.) as f32;
                            if let Some(to) = ruler(ui, pg, &p, egui::Id::unique(("eq-tune", kn.key)), &format!("Audio profile: {}", kn.name), pos2(x, foot - 4. * u), cols[i], f, &shown, (kn.step / (kn.hi - kn.lo)) as f32, 0.46, view) {
                                let to = ((kn.lo + to as f64 * (kn.hi - kn.lo)) / kn.step).round() * kn.step;
                                if (to - val).abs() > kn.step * 0.5 {
                                    acts.push(Act::Set(eq::TUNE, format!("{}={to}", kn.key)));
                                }
                            }
                            end = foot;
                        }
                    }
                    More::Strength => {
                        let val = self.hp_strength() as f32;
                        pg.note("How much to correct").paint(&p, pos2(x, end + (15. * u).max(11.)), Align2::LEFT_CENTER);
                        if let Some(to) = ruler(ui, pg, &p, egui::Id::unique("eq-hp-strength"), "Correction strength", pos2(x, end + row_h), cols[i], val, &format!("{:.0} %", val * 100.), 0.01, 0.46, view) {
                            acts.push(Act::Set("Correction strength", ((to * 100.).round() as i32).to_string()));
                        }
                    }
                    More::Own(drift) => {
                        // (Your own: the timer's minutes, or the hour and minute to wake up at, stepped)
                        let (mins, at) = self.mood_own();
                        let parts = if drift { vec![(mins.round(), format!("{} min", mins.round()))] } else { vec![((at / 60) as f64, format!("{:02}", at / 60)), ((at % 60) as f64, format!("{:02}", at % 60))] };
                        let mut sx = x;
                        for (j, (val, shown)) in parts.iter().enumerate() {
                            let (by, sw) = steps(ui, pg, &p, &format!("eq-own-{}-{j}", b.label), b.label, pos2(sx, end + 0.5 * row_h), shown, 0.9 * size, view, now);
                            sx += sw + 30. * u;
                            if by != 0 {
                                let to = val + by as f64;
                                acts.push(Act::Set(b.label, match (drift, j) {
                                    (true, _) => format!("{} {} min", crate::mood::OWN, to.clamp(1., 600.)),
                                    (_, 0) => format!("{} {}", crate::mood::OWN, crate::mood::hhmm(to.rem_euclid(24.) as u32 * 60 + at % 60)),
                                    _ => format!("{} {}", crate::mood::OWN, crate::mood::hhmm(at / 60 * 60 + to.rem_euclid(60.) as u32)),
                                }));
                            }
                        }
                    }
                }
                if ui::keys_came(&ctx, before) && !over_list {
                    dy += ui::into_view(Rect::from_min_max(pos2(x, from), pos2(x + cols[i], bottom)), view);
                }
            }
            x += cols[i] + gap;
        }
        self.scroll += dy;
        if open > 0. {
            self.sound_list(ui, pg, acts, Rect::from_min_max(pos2(x0, foot + under), pos2(g.r, g.b)), size, open);
        }
        // (how far down the page one is)
        if most > 0. && !over_list {
            let (y, h) = (g.slug + 26. * u + 4., g.b - g.slug - 26. * u - 4.);
            let len = (h * h / (h + most)).max(40.);
            let y = y + (h - len) * (self.scroll / most);
            pg.p.vline(g.w - 4., y..=y + len, Stroke::new(2., th.ink(0.45 * pg.k(6))));
        }
        match (self.eq.menu.clone(), menu_at) {
            (Some(name), Some(at)) => self.eq_menu(ui, c, &th, Rect::from_min_max(pos2(0., g.t), pos2(g.w, g.b + 60.)), at, &name, acts),
            (Some(_), None) => self.eq.menu = None,
            _ => {}
        }
    }

    // the headphones' list, in the place of all that's under the word: a line to type their name on at the left, the models
    // found at the right, in two columns; a press picks one, its star keeps it here
    fn sound_list(&mut self, ui: &mut egui::Ui, pg: &Pg, acts: &mut Vec<Act>, r: Rect, size: f32, open: f32) {
        let (ctx, th, u) = (ui.ctx().clone(), pg.th, pg.g.u);
        let mut p = pg.p.with_clip_rect(Rect::from_min_max(pos2(0., r.top() - 2.), pos2(pg.g.w, r.bottom())));
        p.multiply_opacity(open);
        let left = 0.32 * r.width();
        let list = self.hp_list();
        let note = match (&self.eq.hp_note, &self.eq.hp_index) {
            (Some(n), _) => n.clone(),
            (None, Some(Ok(all))) if self.eq.hp_q.trim().is_empty() => format!("{} headphones. Type yours, star it to keep it here.", eq::grouped(all.len())),
            (None, Some(Ok(_))) => if list.is_empty() { "None of that name. Try just the model (WH-1000XM4, HD 600)." } else { "Press yours: the sound is evened out for them." }.to_string(),
            (None, Some(Err(_))) if !crate::net::on() => "You're offline: the list needs the internet.".into(),
            (None, Some(Err(_))) => "The list didn't load: try again in a moment.".into(),
            (None, None) => "Loading the list\u{2026}".into(),
        };
        p.hline(r.left()..=r.left() + left * open, r.top(), Stroke::new(1., th.ink(0.16)));
        pg.label("Headphones", pg.acc).paint(&p, pos2(r.left(), r.top() + (24. * u).max(17.)), Align2::LEFT_CENTER);
        let box_ = Rect::from_min_size(pos2(r.left(), r.top() + (44. * u).max(32.)), vec2(left, 1.2 * size));
        let mut q = self.eq.hp_q.clone();
        let f = field(ui, pg, egui::Id::unique("eq-hp-box"), &mut q, box_, size, "Sony WH-1000XM5\u{2026}", r.expand(4.));
        if std::mem::take(&mut self.eq.hp_focus) {
            f.request_focus();
        }
        if f.changed() {
            (self.eq.hp_q, self.eq.hp_note, self.spread.sound.list) = (q, None, 0.);
            if matches!(self.eq.hp_index, Some(Err(_))) {
                self.hp_ask_index(); // (each letter typed asks again, till it comes)
            }
        }
        let t = pg.note(&note).lh((17. * u).max(14.5)).wrap(left);
        t.paint(&p, pos2(r.left(), box_.bottom() + 16. * u), Align2::LEFT_TOP);
        let words = [Say::new("eq-hp-close", "Back to the sound", false)];
        let y = r.bottom() - 1.2 * size;
        if run(ui, pg, &p, "eq-hp-close", &words, pos2(r.left(), y), left, size, 1.13 * size, th.ink, 0, r.expand(4.), self.t).iter().flatten().any(|r| r.clicked()) {
            acts.push(Act::Eq(Eq::HpOpen));
        }
        // the models
        let (lx, high) = (r.left() + left + 64. * u, (46. * u).max(36.));
        let cw = (r.right() - lx - 48. * u) / 2.;
        let view = Rect::from_min_max(pos2(lx - 10., r.top()), r.max + vec2(10., 0.));
        let rows = list.len().div_ceil(2);
        let most = (rows as f32 * high - r.height()).max(0.);
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|a| view.contains(a)) {
            self.spread.sound.list -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.spread.sound.list = self.spread.sound.list.clamp(0., most);
        let fav = self.hp_favs();
        for (i, m) in list.iter().enumerate() {
            let at = Rect::from_min_size(pos2(lx + (i % 2) as f32 * (cw + 48. * u), r.top() + (i / 2) as f32 * high - self.spread.sound.list), vec2(cw, high));
            let k = shows(at, view);
            if k <= 0. {
                continue;
            }
            let mut p = p.with_clip_rect(p.clip_rect().intersect(view));
            p.multiply_opacity(k);
            let keys = ui::keys_at(&ctx);
            let hr = ui.interact(Rect::from_min_max(at.min, pos2(at.right() - 40., at.bottom())).intersect(view), egui::Id::unique(("eq-hp-item", &m.1)), Sense::click());
            ui::keyring(ui, &hr, &m.0);
            crate::cursor::hand(&hr);
            let lit = css(&ctx, egui::Id::unique(("eq-hp-item-h", &m.1)), hr.hovered(), 0.2, EASE);
            p.hline(at.x_range(), at.top(), Stroke::new(1., th.ink(0.14)));
            let by = pg.note(&m.2);
            let bw = by.width(&p);
            by.paint(&p, pos2(at.right() - 48., at.center().y), Align2::RIGHT_CENTER);
            ital(&m.0, 0.62 * high, mix(th.ink, pg.acc, lit)).max(at.width() - bw - 70.).paint(&p, pos2(at.left() + 5. * lit, at.center().y), Align2::LEFT_CENTER);
            if hr.clicked() {
                acts.push(Act::Eq(Eq::HpPick(m.clone())));
            }
            let star = fav.iter().any(|f| f.0 == m.0);
            if self.spread_tool(ui, &p, &format!("eq-hp-star-{}", m.1), if star { &eq::STARRED } else { &eq::STAR }, pos2(at.right() - 12., at.center().y), 16., if star { 1. } else { 0.45 }, if star { pg.acc } else { th.ink }, &format!("Star {}", m.0), Sense::click()).clicked() {
                acts.push(Act::Eq(Eq::HpStar(m.clone())));
            }
            if ui::keys_came(&ctx, keys) {
                self.spread.sound.list += ui::into_view(at, view);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the curve goes through every band's own point, level past the ends; a short word is said as often as it fits
    #[test]
    fn the_curve_goes_through_the_points() {
        let g = [5.5, 7., 3., -2.5, -6., -1., 3.5, 1.5, 7.5, 4.5];
        for straight in [false, true] {
            assert!((0..10).all(|i| (along(&g, i as f32, straight) - g[i]).abs() < 1e-4));
            assert!((along(&g, -0.5, straight) - g[0]).abs() < 1.5 && (along(&g, 9.5, straight) - g[9]).abs() < 1.5);
        }
        assert_eq!(along(&g, 0.5, true), 6.25);
        assert_eq!(often("Electronic", 1808., 400.), "Electronic");
        assert!(often("Pop", 1808., 245.).starts_with("Pop Pop"));
    }
}
