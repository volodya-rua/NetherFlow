// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The island's own drawing helpers: a turn about a point, and Island beat's Wave. (Island look's Bubble, Dots and
//! Heat map taken out at the user's word, 21 Dec: "remove the dots and the thermal one", then "remove the bubble
//! dynamic island style too" — Island look is Floating or Edge.)

use super::*;
use std::f32::consts::PI;

/// A quarter (or any) turn of `deg` degrees about (cx, cy).
pub fn rot(deg: f32, cx: f32, cy: f32) -> Matrix3x2 {
    let (s, c) = deg.to_radians().sin_cos();
    Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: cx - c * cx + s * cy, M32: cy - s * cx - c * cy }
}

impl Ui {
    /// Island beat's Wave: a line waving through its middle as the song plays, as high at each place as its band is
    /// loud there, still at its two ends.
    pub(super) unsafe fn wave(&self, x: f32, cy: f32, w: f32, h: f32, a: [f32; 3], o: f32) {
        let v = |j: usize| if j == 0 || j == 8 { 0. } else { self.lv[j - 1] };
        let f = |u: f32| {
            let s = u * 8.;
            let i = (s as usize).min(7);
            let k = (1. - ((s - i as f32) * PI).cos()) / 2.;
            (h / 2. - 1.) * (0.12 + 0.88 * (v(i) + (v(i + 1) - v(i)) * k)) * (u * PI).sin().max(0.).sqrt()
        };
        const N: usize = 48;
        let ph = (self.t_now * 7.) as f32;
        let Ok(g) = self.d2d.CreatePathGeometry() else { return };
        let Ok(k) = g.Open() else { return };
        k.BeginFigure(Vector2 { X: x, Y: cy }, D2D1_FIGURE_BEGIN_HOLLOW);
        for n in 1..=N {
            let u = n as f32 / N as f32;
            k.AddLine(Vector2 { X: x + w * u, Y: cy + f(u) * (u * 4.5 * PI - ph).sin() });
        }
        k.EndFigure(D2D1_FIGURE_END_OPEN);
        let _ = k.Close();
        self.br.SetColor(&rgba(a[0], a[1], a[2], o));
        self.rt.DrawGeometry(&g, &self.br, 1.8, &self.round);
    }
}
