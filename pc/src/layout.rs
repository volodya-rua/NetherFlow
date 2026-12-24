// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The tests' layout sweep (tests/monkey/sweep.py): with NETHERFLOW_LAYOUT set, the frame a picture is taken in is also
// written to the log as boxes — each place to press, each piece of words (and what it says), each solid panel — in the
// order they're drawn, so what's off the window, cut short or over something else is measured, not looked for by eye.
use eframe::egui::{self, Rect, Shape};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("NETHERFLOW_LAYOUT").is_some())
}

// (the panels' glass is drawn by the graphics card, not egui: each layer's panels as it's made — the last few kept, a
// frame's own among them, in the order the frame lays them)
static PANES: Mutex<VecDeque<Vec<[f32; 4]>>> = Mutex::new(VecDeque::new());

pub fn panes(rects: impl FnOnce() -> Vec<[f32; 4]>) {
    if on() {
        let mut q = PANES.lock().unwrap();
        q.push_back(rects());
        if q.len() > 32 {
            q.pop_front();
        }
    }
}

pub fn dump(ctx: &egui::Context) -> Vec<String> {
    if !on() {
        return Vec::new();
    }
    let b = |r: Rect| format!("{:.1} {:.1} {:.1} {:.1}", r.min.x, r.min.y, r.max.x, r.max.y);
    let mut out = Vec::new();
    let mut layers = vec![egui::LayerId::background()];
    ctx.viewport(|v| {
        for (layer, ws) in v.this_pass.widgets.layers() {
            layers.push(*layer);
            for w in ws.iter().filter(|w| w.enabled && (w.sense.senses_click() || w.sense.senses_drag())) {
                out.push(format!("layout press {} | {} | {:?}", b(w.rect), b(w.interact_rect), layer.order));
            }
        }
    });
    layers.extend(ctx.memory(|m| m.layer_ids().collect::<Vec<_>>()));
    layers.sort_by_key(|l| l.order);
    layers.dedup();
    let ppp = ctx.pixels_per_point();
    ctx.graphics(|g| {
        let all: Vec<_> = layers.iter().filter_map(|l| g.get(*l)).flat_map(|list| list.all_entries()).collect();
        // (one in a group of shapes too, as they're read below: a list's find row)
        let calls = all.iter().map(|c| match &c.shape { Shape::Vec(v) => v.iter().filter(|s| matches!(s, Shape::Callback(_))).count(), s => matches!(s, Shape::Callback(_)) as usize }).sum::<usize>();
        let laid: Vec<Vec<[f32; 4]>> = {
            let q = PANES.lock().unwrap();
            q.iter().skip(q.len().saturating_sub(calls)).cloned().collect()
        };
        let (mut n, mut k) = (0, 0);
        for c in all {
            let shapes: Vec<&Shape> = match &c.shape {
                Shape::Vec(v) => v.iter().collect(),
                s => vec![s],
            };
            for s in shapes {
                n += 1;
                match s {
                    Shape::Text(t) if t.angle == 0. && !t.galley.is_empty() && t.galley.mesh_bounds.is_finite() => {
                        let f = t.galley.job.sections.first().map(|s| &s.format);
                        let col = t.override_text_color.or(f.map(|f| f.color)).unwrap_or(t.fallback_color);
                        let a = col.a() as f32 / 255. * t.opacity_factor;
                        let words: String = t.galley.text().chars().map(|c| if c == '\n' { ' ' } else { c }).take(60).collect();
                        // (the letters' own box, not the line's: a big face's line is far taller than its letters)
                        out.push(format!("layout text {n} | {} | {} | {:.2} | {:.1} | {} | {words}", b(t.galley.mesh_bounds.translate(t.pos.to_vec2())), b(c.clip_rect), a, f.map_or(0., |f| f.font_id.size), t.galley.rows.len()));
                    }
                    Shape::Rect(r) if r.fill.a() >= 200 && r.rect.area() >= 2000. => out.push(format!("layout solid {n} | {} | {}", b(r.rect), b(c.clip_rect))),
                    Shape::Callback(_) => {
                        for p in laid.get(k).into_iter().flatten() {
                            out.push(format!("layout solid {n} | {} | {}", b(Rect::from_min_size(egui::pos2(p[0], p[1]) / ppp, egui::vec2(p[2], p[3]) / ppp)), b(c.clip_rect)));
                        }
                        k += 1;
                    }
                    _ => {}
                }
            }
        }
    });
    out
}
