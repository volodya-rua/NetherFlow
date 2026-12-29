// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Rows that run sideways (Podcasts' row of shows, Explore's and home's rows of cards, the artist's chips), moved by hand
// the same way everywhere: an arrow at each end (under the pointer, and only where there is more that way), a click on one
// glides a screenful, the mouse wheel over the row moves it along, a press and drag moves it with a little glide after;
// a touchpad's or a touch's swipe works as it did. Plain: a thin ring and a line, the mood's colours, no glow.
// The row's place (`off`, how far it's moved along) stays where its page keeps it; what's kept here is only its glide.

use crate::ui::{self, fade, Th};
use eframe::egui::{self, pos2, vec2, Rect, Stroke};

#[derive(Clone, Copy, Default)]
struct St {
    vel: f32,                // (let go while moving: how fast it carries on, px a second)
    to: Option<f32>,         // (an arrow pressed: where it's gliding to)
    press: Option<(f32, f32)>, // (held: the pointer's x and the row's place when it was pressed)
    drag: bool,              // (held and moved past a click's reach: it's a drag, not a press on a card)
}

/// How far a click on an arrow goes: most of what's seen, a little left of the last card in view.
pub fn screenful(width: f32) -> f32 {
    (width * 0.85).max(60.)
}

/// Where an arrow's click ends up: a screenful on from `at` (the way given), within the row.
pub fn arrow_to(at: f32, most: f32, width: f32, right: bool) -> f32 {
    (at + if right { 1. } else { -1. } * screenful(width)).clamp(0., most.max(0.))
}

/// The part of a turn of the wheel's up-and-down a row takes: all of it while it can still move that way (the page's own
/// scrolling gets the rest, at the row's ends), else none. Up (positive) moves the row back.
pub fn wheel_taken(off: f32, most: f32, dy: f32) -> f32 {
    if (dy > 0. && off > 0.) || (dy < 0. && off < most) {
        dy
    } else {
        0.
    }
}

/// One arrow, `side` the way it points, its middle at `mid` down (kept inside what's seen of the row); `show` how much
/// of it is there (0 to 1: faded in as the pointer comes); pressed.
fn arrow(ui: &mut egui::Ui, th: &Th, id: &str, clip: Rect, mid: f32, right: bool, show: f32) -> bool {
    let d = 34f32.min(clip.height() - 6.).max(20.);
    let y = mid.min(clip.bottom() - d * 0.5).max(clip.top() + d * 0.5);
    let c = pos2(if right { clip.right() - 8. - d * 0.5 } else { clip.left() + 8. + d * 0.5 }, y);
    let name = format!("{id}-{}", if right { "right" } else { "left" });
    let r = ui::hit(ui, &name, Rect::from_center_size(c, vec2(d, d)).intersect(clip), if right { "Scroll right" } else { "Scroll left" });
    let ctx = ui.ctx().clone();
    let lit = ctx.animate_bool_with_time(egui::Id::unique((&name, "h")), r.hovered(), crate::cursor::secs(0.2));
    let p = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
    let mut q = p.clone();
    q.multiply_opacity(show);
    let ink = crate::themes::look::bead(&q, th, Rect::from_center_size(c, vec2(d, d)), false, lit, true).unwrap_or_else(|| {
        crate::themes::look::disc(&p, c, d * 0.5, fade(th.bg, 0.78 * show), Stroke::NONE);
        crate::themes::look::disc(&p, c, d * 0.5, egui::Color32::TRANSPARENT, Stroke::new(1., fade(ui::mix(th.ink(0.3), th.a, lit), show)));
        ui::mix(th.ink, th.a, lit)
    });
    let s = if right { 1. } else { -1. };
    let st = Stroke::new(1.6, fade(ink, show));
    p.line_segment([c + vec2(-3. * s, -6.), c + vec2(3. * s, 0.)], st);
    p.line_segment([c + vec2(3. * s, 0.), c + vec2(-3. * s, 6.)], st);
    r.clicked()
}

/// A row seen through `clip`, at `off` of its `most`: its arrows drawn (over its cards: call it after them) on `mid`, the
/// middle of its pictures down the screen (not of its cards with their words under them: the user's "make the arrow
/// centered to the cover images", 15 Dec), the wheel, a drag and an arrow's glide read, `off` moved. `free`: nothing
/// over it takes the pointer (no menu, panel or box open); `show`: how much of the row is there (home's rows come in).
/// Gives back the turn of the wheel's up-and-down it took: give it back to the page's scroll, which already took it this
/// frame.
#[allow(clippy::too_many_arguments)]
pub fn run(ui: &mut egui::Ui, th: &Th, id: &str, clip: Rect, mid: f32, off: &mut f32, most: f32, free: bool, show: f32) -> f32 {
    let ctx = ui.ctx().clone();
    let free = free && !crate::pages::over_panel(&ctx); // (a panel over the row takes the pointer)
    let key = egui::Id::unique(("hrow", id));
    let mut s: St = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    *off = off.clamp(0., most.max(0.));
    if most <= 0. || !clip.is_positive() || show <= 0. {
        seen(id, *off, most, clip);
        ctx.data_mut(|d| d.insert_temp(key, St::default()));
        return 0.;
    }
    let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
    let (at, down, pressed, wheel) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down(), i.pointer.primary_pressed(), i.smooth_scroll_delta));
    let hover = free && at.is_some_and(|p| clip.contains(p));
    let before = *off;

    // ---------- the wheel: sideways as it comes; up and down, while the row can still go that way ----------
    let mut took = 0.;
    if hover && wheel != egui::Vec2::ZERO {
        took = wheel_taken(*off, most, wheel.y);
        *off -= wheel.x + took;
        if wheel.x != 0. || took != 0. {
            (s.to, s.vel) = (None, 0.);
        }
    }

    // ---------- a press and drag (the pointer's, a finger's too): moved with it, let go, it carries on a little ----------
    // (an arrow's own press isn't a drag's start: they're 8 + 34 in from the ends, where there's more that way)
    let on_arrow = |p: egui::Pos2| (*off > 0.5 && p.x < clip.left() + 50.) || (*off < most - 0.5 && p.x > clip.right() - 50.);
    if pressed && hover && at.is_some_and(|p| !on_arrow(p)) {
        s = St { press: at.map(|p| (p.x, *off)), ..Default::default() };
    }
    if let Some((x0, o0)) = s.press {
        if !down {
            s.press = None;
            if !s.drag {
                s.vel = 0.;
            }
        } else if let Some(p) = at {
            let dx = p.x - x0;
            if !s.drag && dx.abs() > 6. {
                s.drag = true;
            }
            if s.drag {
                let new = (o0 - dx).clamp(0., most);
                let raw = (new - *off) / dt;
                s.vel = s.vel * 0.5 + raw * 0.5;
                *off = new;
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }
    }
    if s.press.is_none() {
        s.drag = false;
        let motion = crate::cursor::motion();
        if let Some(to) = s.to {
            if motion {
                *off += (to - *off) * (1. - (-9. * dt).exp());
                if (to - *off).abs() < 0.5 {
                    (*off, s.to) = (to, None);
                }
            } else {
                (*off, s.to) = (to, None); // (less motion: there at once)
            }
        } else if s.vel.abs() > 20. && motion {
            *off += s.vel * dt;
            s.vel *= (-4.5 * dt).exp();
        } else {
            s.vel = 0.;
        }
    }
    *off = off.clamp(0., most);
    if (*off == 0. || *off == most) && s.to.is_none() {
        s.vel = 0.;
    }

    // ---------- the arrows ----------
    let seeing = (hover || s.press.is_some()) && !s.drag;
    for right in [false, true] {
        let can = if right { *off < most - 0.5 } else { *off > 0.5 };
        let k = ctx.animate_bool_with_time(egui::Id::unique((id, right, "a")), seeing && can, crate::cursor::secs(0.2)) * show;
        // (drawn from the first bit of fade; a press counts once it's mostly there)
        if k > 0.01 && arrow(ui, th, id, clip, mid, right, k) && k > 0.3 {
            s.to = Some(arrow_to(s.to.unwrap_or(*off), most, clip.width(), right));
            s.vel = 0.;
        }
    }
    if s.to.is_some() || s.vel != 0. || s.press.is_some() || *off != before {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(key, s));
    seen(id, *off, most, clip);
    took
}

/// Where each row stands, for the tests' log: its id, how far it's moved along, how far it can go.
static SEEN: std::sync::Mutex<Vec<(String, f32, f32, Rect)>> = std::sync::Mutex::new(Vec::new());

fn seen(id: &str, off: f32, most: f32, clip: Rect) {
    let mut v = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    match v.iter_mut().find(|r| r.0 == id) {
        Some(r) => (r.1, r.2, r.3) = (off, most, clip),
        None => v.push((id.to_string(), off, most, clip)),
    }
}

pub fn log() -> Vec<String> {
    let v = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    v.iter().map(|r| format!("   hrow {} | at {:.0} of {:.0} | seen {:.0},{:.0} to {:.0},{:.0}", r.0, r.1, r.2, r.3.left(), r.3.top(), r.3.right(), r.3.bottom())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_goes_a_screenful_and_stops_at_the_ends() {
        assert_eq!(arrow_to(0., 1000., 400., true), 340.);
        assert_eq!(arrow_to(900., 1000., 400., true), 1000.);
        assert_eq!(arrow_to(100., 1000., 400., false), 0.);
        assert_eq!(arrow_to(500., 1000., 400., false), 160.);
    }

    #[test]
    fn the_wheel_is_the_rows_while_it_can_go_that_way() {
        assert_eq!(wheel_taken(0., 500., 30.), 0.); // up at the start: the page's
        assert_eq!(wheel_taken(0., 500., -30.), -30.);
        assert_eq!(wheel_taken(500., 500., -30.), 0.); // down at the end: the page's
        assert_eq!(wheel_taken(200., 500., 30.), 30.);
    }
}
