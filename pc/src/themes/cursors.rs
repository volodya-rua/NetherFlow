// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The themes' own cursors (the page's setCursors: own[skin]), drawn as its SVGs draw them, 24 units a side: Stickman a
// pencil, its lead red over something to press; Spider a white arrow in black ink with a shadow, red over a button;
// Blocks a pixel arrow, yellow over a button; Tactical a red arrow edged in white, white edged in red over a button;
// Redline a red dart, white over a button; Ops a green crosshair, a dot in it over a button. The I-beam stays the app's.
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Circle, Join, Shape as _, Stroke};

const ARROW: &str = "M4.6 2.6v16.7c0 .5.6.8 1 .4l3.7-3.5 2.4 5.6c.2.5.8.7 1.3.5l1.5-.7c.5-.2.7-.8.5-1.3l-2.4-5.4h5.1c.5 0 .8-.6.4-1z";
const PIX: &str = "M1 1h1v1h1v1h1v1h1v1h1v1h1v1h1v1h1v1h1v1h1v1h1v1H8v2h1v2H7v-2H6v-1H5v1H4v1H3v1H2v1H1z";
const DART: &str = "M3 3l17.5 7.2-7.6 2.4-2.5 7.7z";
const TAC: &str = "M4 2v17.2l4.6-4.4 3 6.6 2.6-1.1-3-6.6H17z";

// a piece of a drawing: its path, its fill, its edge (colour, width, round joins), moved by, how opaque, turned (°)
struct Piece {
    d: &'static str,
    fill: Option<u32>,
    edge: Option<(u32, f64, bool)>,
    at: (f64, f64),
    op: f32,
    turn: f64,
}
const fn pc(d: &'static str, fill: Option<u32>, edge: Option<(u32, f64, bool)>) -> Piece {
    Piece { d, fill, edge, at: (0., 0.), op: 1., turn: 0. }
}

// (Stickman's pencil, turned 45° about the middle: its lead in the colour given)
fn pencil(tip: u32) -> Vec<Piece> {
    let ink = Some((0x1d1b18, 1.1, false));
    [pc("M9.6 1.5h4.8v14.6H9.6z", Some(0xf4c13d), ink), pc("M9.6 1.5h4.8v2.8H9.6z", Some(0xef8f8f), ink), pc("M9.6 16.1 12 22l2.4-5.9z", Some(0xf2d7a8), Some((0x1d1b18, 1.1, true))), pc("M11.2 20 12 22l.8-2z", Some(tip), None)]
        .into_iter()
        .map(|p| Piece { turn: 45., ..p })
        .collect()
}

// a theme's drawing for the arrow or over something to press, and its hot spot
fn drawing(name: &str, hit: bool) -> (Vec<Piece>, [f32; 2]) {
    match name {
        "Stickman" => (pencil(if hit { 0xe0362a } else { 0x1d1b18 }), [5., 19.]),
        "Spider" if hit => (vec![Piece { at: (1.6, 1.6), ..pc(ARROW, Some(0x000000), None) }, pc(ARROW, Some(0xff2d55), Some((0, 1.8, true)))], [4., 2.]),
        "Spider" => (vec![Piece { at: (1.2, 1.2), op: 0.9, ..pc(ARROW, Some(0xffffff), Some((0, 2.6, true))) }, pc(ARROW, Some(0xffffff), Some((0, 1.8, true)))], [4., 2.]),
        "Blocks" => (vec![pc(PIX, Some(if hit { 0xffff55 } else { 0xffffff }), Some((0, 1., false)))], [1., 1.]),
        "Tactical" if hit => (vec![pc(TAC, Some(0xece8e1), Some((0xff4655, 1.4, false)))], [4., 2.]),
        "Tactical" => (vec![pc(TAC, Some(0xff4655), Some((0xece8e1, 1.2, false)))], [4., 2.]),
        "Redline" if hit => (vec![pc(DART, Some(0xffffff), Some((0xff1e2d, 1.5, true)))], [3., 3.]),
        "Redline" => (vec![pc(DART, Some(0xff1e2d), Some((0xffffff, 1.3, true)))], [3., 3.]),
        // Ops: the crosshair, black under green
        _ => (vec![pc("M12 2.5v6.5M12 15v6.5M2.5 12H9M15 12h6.5", None, Some((0, 3.6, false))), pc("M12 3v6M12 15v6M3 12h6M15 12h6", None, Some((0x4cff4c, 1.7, false)))], [12., 12.]),
    }
}

/// A theme's cursor px × px (premultiplied RGBA) and its hot spot in its 24-unit drawing.
pub fn picture(name: &str, hit: bool, px: u16) -> (Vec<u8>, [f32; 2]) {
    let (pieces, hot) = drawing(name, hit);
    let col = |h: u32, a: f32| AlphaColor::<Srgb>::from_rgba8((h >> 16) as u8, (h >> 8) as u8, h as u8, (a * 255.).round() as u8);
    // (Blocks: its pixels whole — drawn a unit a pixel, its edges on the pixels' middles, then made larger square by square)
    let n = if name == "Blocks" { 24 } else { px };
    let k = n as f64 / 24.;
    let mut cx = vello_cpu::RenderContext::new(n, n);
    for p in &pieces {
        let path = BezPath::from_svg(p.d).unwrap_or_default();
        let base = Affine::scale(k) * Affine::translate(p.at) * Affine::rotate_about(p.turn.to_radians(), vello_cpu::kurbo::Point::new(12., 12.));
        cx.set_transform(if name == "Blocks" { Affine::translate((0.5, 0.5)) * base } else { base });
        if let Some(f) = p.fill {
            cx.set_paint(col(f, p.op));
            cx.fill_path(&path);
        }
        if let Some((c, w, round)) = p.edge {
            cx.set_paint(col(c, p.op));
            cx.set_stroke(Stroke::new(w).with_join(if round { Join::Round } else { Join::Miter }).with_caps(Cap::Butt));
            cx.stroke_path(&path);
        }
    }
    if name == "Ops" && hit {
        cx.set_transform(Affine::scale(k));
        let dot = Circle::new((12., 12.), 1.6).to_path(0.05);
        cx.set_paint(col(0x4cff4c, 1.));
        cx.fill_path(&dot);
        cx.set_paint(col(0, 1.));
        cx.set_stroke(Stroke::new(0.8).with_caps(Cap::Butt));
        cx.stroke_path(&dot);
    }
    let mut pm = vello_cpu::Pixmap::new(n, n);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    let mut out = pm.data_as_u8_slice().to_vec();
    if n != px {
        let s = n as usize;
        out = (0..px as usize * px as usize).flat_map(|i| {
            let (x, y) = (i % px as usize * s / px as usize, i / px as usize * s / px as usize);
            let j = (y * s + x) * 4;
            [out[j], out[j + 1], out[j + 2], out[j + 3]]
        }).collect();
    }
    (out, hot)
}

#[cfg(test)]
mod tests {
    // every theme's two cursors drawn, at the screen's sharpness, with something in them at their hot spot's side
    #[test]
    fn each_cursor_draws() {
        for name in ["Stickman", "Spider", "Blocks", "Tactical", "Ops", "Redline"] {
            for hit in [false, true] {
                for px in [24u16, 30, 48] {
                    let (pm, hot) = super::picture(name, hit, px);
                    assert_eq!(pm.len(), px as usize * px as usize * 4);
                    assert!(pm.chunks(4).filter(|c| c[3] > 0).count() > px as usize * 2, "{name} {hit} {px}: hardly drawn");
                    assert!(hot[0] < 24. && hot[1] < 24.);
                }
            }
        }
    }
}
