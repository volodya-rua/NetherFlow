// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The player's sound button's menu, the pages' way: steps standing on the timeline over the button — one for each of its
//! rows (sounds.rs: HAS), as high as it has choices, and a low last one to all of the sound —, each a little darker than
//! the one before; what's on stands in capitals. They rise from their foot one after another and sink back into it.
//! sounds.rs calls it, and draws a menu of its own in Cards.
use super::*;
use crate::eq::ROWS;
use crate::sounds::HAS;
use crate::Act;
use egui::Sense;

#[derive(Default)]
pub struct State {
    open: bool, // (as last seen, and since when)
    since: f64,
}

const ALL: [&str; 2] = ["All of", "the sound"]; // (the last step's words, on two lines)

/// The steps' grounds, from the mood's colour on, and the colour of the words on all four: the page's dark while it reads
/// on the darkest of them (4.5 to 1), else the pale one, the first step then as dark as that needs.
fn grounds(th: &Th) -> ([Color32; 4], Color32) {
    let (dark, pale) = if light(th.bg) <= light(th.ink) { (th.bg, Color32::WHITE) } else { (th.ink, th.bg) };
    let go = |from: f32, by: f32| [0., 1., 2., 3.].map(|i| mix(th.a, dark, from + by * i));
    if let Some(g) = [0.12, 0.09, 0.06].map(|by| go(0.12, by)).into_iter().find(|g| contrast(dark, g[3]) >= 4.5) {
        return (g, dark);
    }
    let from = (6..45).map(|i| 0.02 * i as f32).find(|k| contrast(pale, mix(th.a, dark, *k)) >= 4.5).unwrap_or(0.9);
    (go(from, 0.12), pale)
}

/// Where the steps stand on `foot`, `ws` wide and `hs` high: the first one's middle over the button at `x`, all of them
/// between `m` and `r`.
fn stairs(x: f32, m: f32, r: f32, foot: f32, ws: [f32; 4], hs: [f32; 4]) -> [Rect; 4] {
    let mut left = (x - 0.5 * ws[0]).min(r - ws.iter().sum::<f32>()).max(m).round();
    std::array::from_fn(|i| {
        left += ws[i];
        Rect::from_min_max(pos2(left - ws[i], foot - hs[i]), pos2(left, foot))
    })
}

/// Its button gone from the screen with them up: down at once, not still sinking as it comes back.
pub(crate) fn down(ctx: &egui::Context) -> Rect {
    ctx.data_mut(|d| (0..4).for_each(|i| d.remove::<(f32, f32, f64, f32)>(egui::Id::unique(("spread-quick", i)))));
    Rect::NOTHING
}

impl App {
    /// The steps, while they're there; where they stand (NOTHING: not there).
    pub(crate) fn spread_quick(&mut self, ui: &mut egui::Ui, c: &Cx, by: Rect, acts: &mut Vec<Act>) -> Rect {
        let (ctx, now, open) = (c.ctx.clone(), self.t, self.sounds.open);
        let st = &mut self.spread.quick;
        if st.open != open {
            (st.open, st.since) = (open, now);
        }
        // (how far up each is: 25 ms after the one before it, all of them down together)
        let late = |i: usize| crate::cursor::motion() && now - st.since < 0.025 * i as f64;
        let up: [f32; 4] = std::array::from_fn(|i| css(&ctx, egui::Id::unique(("spread-quick", i)), open && !late(i), if open { 0.45 } else { 0.3 }, OUT));
        if !open && up.iter().all(|k| *k <= 0.) {
            return Rect::NOTHING;
        }
        let mut pg = Pg::of(c, 9.);
        pg.g.u = pg.g.u.min(1.); // (of one size on a big window, as the bar they stand on: there's room then from the button to the margin)
        let (g, p) = (pg.g, &pg.p);
        let rows = HAS.map(|l| (l, ROWS.iter().find(|r| r.0 == l).map_or(&[][..], |r| r.1)));
        // (a low window: the words smaller. ponytail: they never have to scroll — the pages need 600, and there the
        // highest step is whole at 26 px; a step of more than ten choices would)
        let most = rows.iter().map(|r| r.1.len()).max().unwrap_or(1) as f32;
        let k = 1f32.min((g.s - 8.) / (37. * most + 64.));
        let (size, lh, pad) = (28. * k, 37. * k, 20. * k);
        let wide = |i: usize| match rows.get(i) {
            Some((l, names)) => names.iter().map(|n| ems(p, n, false).max(ems(p, n, true)) * size).fold(pg.label(l, c.th.ink).width(p).max(108. * k), f32::max),
            None => ALL.iter().map(|l| ems(p, l, false) * size).fold(0., f32::max),
        };
        let ws = std::array::from_fn(|i| (wide(i) + 2. * pad).round());
        let hs = std::array::from_fn(|i| (rows.get(i).map_or(100. * k, |r| r.1.len() as f32 * lh + 64. * k)).round());
        let at = stairs(by.center().x, g.m, g.r, g.b, ws, hs);
        // (pressed anywhere else: closed — the press still does what it lands on; on the button, its press closes it; Esc)
        if open {
            let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let press = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
            if esc || press.is_some_and(|q| !by.contains(q) && !at.iter().any(|r| r.contains(q))) {
                self.sounds.open = false;
                ctx.request_repaint();
            }
        }
        let (ground, ink) = grounds(&c.th);
        // (a line from the first down to its button)
        if by.top() > g.b {
            p.vline(by.center().x.round() + 0.5, g.b..=g.b + (by.top() - 4. - g.b) * up[0], Stroke::new(1., c.th.ink(0.7)));
        }
        for i in 0..4 {
            let r = at[i];
            let seen = Rect::from_min_max(pos2(r.left(), r.bottom() - up[i] * r.height()), r.max);
            if up[i] <= 0. {
                continue;
            }
            // (each goes on a pixel under the next: no seam between two)
            p.rect_filled(Rect::from_min_max(seen.min, seen.max + vec2(if i < 3 { 1. } else { 0. }, 0.)), 0., ground[i]);
            if open {
                let id = if i == 0 { egui::Id::unique("sounds") } else { egui::Id::unique(("sounds", i)) };
                ui.interact(seen, id, Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
            }
            let p = p.with_clip_rect(seen.intersect(p.clip_rect()));
            let x = r.left() + pad;
            let Some((label, names)) = rows.get(i) else {
                let hr = open.then(|| ringed(ui, ink, |ui| ui::hit(ui, "snd-all", seen, "All of the sound")));
                let lit = css(&ctx, egui::Id::unique("snd-all-h"), hr.as_ref().is_some_and(|h| h.hovered()), 0.2, EASE);
                for (j, l) in ALL.iter().enumerate() {
                    ital(l, size, fade(ink, 0.84 + 0.16 * lit)).paint(&p, pos2(x, seen.top() + 0.5 * r.height() + (j as f32 - 0.5) * 1.06 * size), Align2::LEFT_CENTER);
                }
                if hr.is_some_and(|h| h.clicked()) {
                    self.sounds.open = false;
                    if self.panel != Some(Panel::Eq) {
                        acts.push(Act::Panel(Panel::Eq));
                    }
                }
                continue;
            };
            pg.label(label, ink).paint(&p, pos2(x, seen.top() + 22. * k), Align2::LEFT_CENTER);
            if i == 0 {
                Txt { col: ink, ..pg.note("On headphones") }.paint(&p, pos2(x, seen.top() + 38. * k), Align2::LEFT_CENTER);
            }
            let cur = self.eq_choice(label);
            for (j, name) in names.iter().enumerate() {
                let row = Rect::from_min_size(pos2(r.left(), seen.top() + 50. * k + j as f32 * lh), vec2(r.width(), lh)).intersect(seen);
                if !row.is_positive() {
                    continue;
                }
                let id = egui::Id::unique(("spread-quick", *label, *name));
                let hr = open.then(|| ringed(ui, ink, |ui| ui::hit(ui, &format!("snd-{label}-{name}"), row.shrink2(vec2(6., 0.)), &format!("{label}: {name}"))));
                let on = css(&ctx, id.with("on"), cur == *name, 0.35, OUT);
                let lit = css(&ctx, id.with("lit"), hr.as_ref().is_some_and(|h| h.hovered()), 0.2, EASE);
                // (as a run's words: the italics sink behind the line's foot as the capitals stand up)
                let foot = seen.top() + 50. * k + (j as f32 + 0.5) * lh + 0.3 * size;
                let p = p.with_clip_rect(Rect::from_min_max(pos2(r.left(), foot - lh), pos2(r.right(), foot + 0.3 * size)).intersect(p.clip_rect()));
                if on < 1. {
                    on_base(&ital(name, size, fade(ink, (0.84 + 0.16 * lit) * (1. - on))), &p, x, foot + 0.5 * on * size);
                }
                if on > 0. {
                    let put = on_base(&caps(name, size, ink), &p, x, foot + (1. - on) * 1.1 * size);
                    // (the two themes written by hand have nearly one hand for both: a line under what's on)
                    if matches!(crate::themes::poster_face(), Some("Permanent Marker" | "Sedgwick Ave Display")) {
                        p.hline(x..=x + on * put.width(), (foot + 0.18 * size).round() + 0.5, Stroke::new(1., ink));
                    }
                }
                if hr.is_some_and(|h| h.clicked()) && cur != *name {
                    acts.push(Act::Set(label, name.to_string()));
                }
            }
        }
        at.iter().fold(Rect::NOTHING, |a, r| a.union(*r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the words read on every step in every mood (and on a theme's light page), each step darker than the last; the steps
    // over their button where there's room, always between the margins, side by side on their foot
    #[test]
    fn the_steps_read_and_stay_inside() {
        let paper = Th { bg: ui::rgb(0xf2eee4), a: ui::rgb(0xe0362a), b: ui::rgb(0x2a5bd7), ink: ui::rgb(0x1d1b18) };
        for th in crate::moods::MOODS.iter().map(|m| Th { bg: ui::rgb(m.bg), a: ui::rgb(m.a), b: ui::rgb(m.b), ink: ui::rgb(m.ink) }).chain([paper]) {
            let (g, ink) = grounds(&th);
            assert!(g.iter().all(|c| contrast(*c, ink) >= 4.45), "{g:?} {ink:?}");
            assert!(g.windows(2).all(|w| light(w[1]) < light(w[0])), "{g:?}");
        }
        let (ws, hs) = ([164., 151., 148., 110.], [350., 242., 170., 94.]);
        for (x, m, r) in [(1341., 56., 1864.), (569., 41., 983.), (60., 36., 864.)] {
            let s = stairs(x, m, r, 905., ws, hs);
            assert!(s[0].left() >= m && s[3].right() <= r && s.iter().all(|c| c.bottom() == 905.), "{s:?}");
            assert!(s.windows(2).all(|w| w[0].right() == w[1].left() && w[0].top() < w[1].top()), "{s:?}");
        }
        assert_eq!(stairs(1341., 56., 1864., 905., ws, hs)[0].center().x, 1341.);
    }
}
