// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The island's own shape, on its own: what takes the pointer. Only the black island itself (a hair round it) does; its
// glow, its shadow and the rest of its window let presses, the wheel and the pointer through to what's under it
// (win.rs makes the window see-through for the pointer — WS_EX_TRANSPARENT — whenever the pointer is off this shape).

/// How far past its outline the pointer is still the island's.
pub const SLACK: f32 = 1.;

/// A rounded box (the pill, the open player, the island being moved with its ring), in the window's units.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

/// Does the island take the pointer at (x, y)? (Else it goes through to what's under it.)
pub fn takes(s: &Round, x: f32, y: f32) -> bool {
    let r = s.r.min(s.w / 2.).min(s.h / 2.).max(0.);
    // (max then min, never clamp: a capsule as wide as it's tall puts its two ends a float's hair the wrong way round,
    // and clamp then panics — the island fell over mid-turn by a side)
    let (cx, cy) = (x.max(s.x + r).min(s.x + s.w - r), y.max(s.y + r).min(s.y + s.h - r));
    (x - cx).hypot(y - cy) <= r + SLACK
}

// ---- the Edge look: a black tab on the top, left or right edge of the screen, melting into it ----

/// Which edge of the screen it's on (never the bottom).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Top,
    Left,
    Right,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Left => "left",
            Side::Right => "right",
        }
    }
    pub fn from(s: &str) -> Option<Side> {
        [Side::Top, Side::Left, Side::Right].into_iter().find(|x| x.name() == s)
    }
}

/// How far each flare runs along the edge past the tab's side, and as deep (the window's units).
pub const FLARE: f32 = 14.;
/// Where the flare's two handles sit: this share of it from the corner (lower: the curve meets the edge and the side
/// more gently; a circle's quarter would be ~0.45).
const HANDLE: f32 = 0.32;

/// The Edge look's tab: its box (in the window's units) flush with the window's `side`, the two corners away from the
/// edge rounded `r`; past both ends a flare (`fl` along the edge and as deep) curving smoothly into the edge.
#[derive(Clone, Copy, Debug)]
pub struct Tab {
    pub side: Side,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub fl: f32,
}

/// A piece of an outline: a line, or a cubic curve (its two handles and its end).
#[derive(Clone, Copy, Debug)]
pub enum Seg {
    Line([f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
}

impl Tab {
    /// Its outline, from one flare's end on the edge round to the other's (closing it runs back along the edge).
    pub fn outline(&self) -> ([f32; 2], Vec<Seg>) {
        // (worked out as if on the top edge — u along it from the tab's middle, v out from it —, then turned onto its side)
        let (len, dep) = if self.side == Side::Top { (self.w, self.h) } else { (self.h, self.w) };
        let (a, f) = (len / 2., self.fl.min(dep * 0.45).max(0.));
        let r = self.r.min(a).min(dep - f).max(0.);
        let (k, q) = (0.5523 * r, HANDLE * f);
        let to = |u: f32, v: f32| -> [f32; 2] {
            match self.side {
                Side::Top => [self.x + self.w / 2. + u, self.y + v],
                Side::Left => [self.x + v, self.y + self.h / 2. + u],
                Side::Right => [self.x + self.w - v, self.y + self.h / 2. + u],
            }
        };
        let segs = vec![
            Seg::Cubic(to(-a - q, 0.), to(-a, q), to(-a, f)),
            Seg::Line(to(-a, dep - r)),
            Seg::Cubic(to(-a, dep - r + k), to(-a + r - k, dep), to(-a + r, dep)),
            Seg::Line(to(a - r, dep)),
            Seg::Cubic(to(a - r + k, dep), to(a, dep - r + k), to(a, dep - r)),
            Seg::Line(to(a, f)),
            Seg::Cubic(to(a, q), to(a + q, 0.), to(a + f, 0.)),
        ];
        (to(-a - f, 0.), segs)
    }

    /// Its outline as points (each curve in 12 straight steps), closed by the edge.
    pub fn points(&self) -> Vec<[f32; 2]> {
        let (mut at, segs) = self.outline();
        let mut out = vec![at];
        for s in segs {
            match s {
                Seg::Line(p) => out.push(p),
                Seg::Cubic(c1, c2, p) => {
                    for i in 1..=12 {
                        let t = i as f32 / 12.;
                        let m = 1. - t;
                        let b = |k: usize| m * m * m * at[k] + 3. * m * m * t * c1[k] + 3. * m * t * t * c2[k] + t * t * t * p[k];
                        out.push([b(0), b(1)]);
                    }
                }
            }
            at = *out.last().unwrap();
        }
        out
    }

    /// Does the tab take the pointer at (x, y)? Its black (the flares too), and a hair round it.
    pub fn takes(&self, x: f32, y: f32) -> bool {
        let p = self.points();
        let mut inside = false;
        let mut near = false;
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                inside = !inside;
            }
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0., 1.);
            near |= (x - a[0] - t * dx).hypot(y - a[1] - t * dy) <= SLACK;
        }
        inside || near
    }
}

/// Where a drop at (x, y) (the screen's pixels) puts the Edge look: on the nearest of the top, left and right edges of
/// `wa` — the work area of the screen under it (left, top, right, bottom: the screen less its taskbar) —, never the
/// bottom; along that edge where it was let go, kept whole on the screen and `gap` from its corners — `half`: how far
/// it reaches from its middle along the top edge, and along a side.
pub fn snap(wa: [i32; 4], x: i32, y: i32, half: (i32, i32), gap: i32) -> (Side, i32) {
    let [l, t, r, b] = wa;
    let side = [(Side::Left, x - l), (Side::Right, r - x), (Side::Top, y - t)].into_iter().min_by_key(|s| s.1).map_or(Side::Top, |s| s.0);
    let along = if side == Side::Top { keep(x, l, r, half.0, gap) } else { keep(y, t, b, half.1, gap) };
    (side, along)
}

/// A place along an edge running from `lo` to `hi`, kept `half` plus `gap` from both ends (too short: its middle).
pub fn keep(v: i32, lo: i32, hi: i32, half: i32, gap: i32) -> i32 {
    if lo + gap + half <= hi - gap - half {
        v.clamp(lo + gap + half, hi - gap - half)
    } else {
        (lo + hi) / 2
    }
}

/// A spring's way from 0 to 1, `t` seconds in: `w` how quick (radians a second), `z` its damping (under 1: a hair
/// past, then back).
pub fn spring(t: f32, w: f32, z: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let wd = w * (1. - z * z).sqrt();
    1. - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    // (the pill as win.rs lays it: 180 wide, 36 high, at the top middle of its 600-wide window, 8 down)
    const PILL: Round = Round { x: 210., y: 8., w: 180., h: 36., r: 18. };
    const OPEN: Round = Round { x: 110., y: 8., w: 380., h: 212., r: 42. };

    #[test]
    fn the_pill_takes_its_own_black_and_a_hair() {
        assert!(takes(&PILL, 300., 26.)); // (its middle)
        assert!(takes(&PILL, 215., 26.)); // (its rounded end)
        assert!(takes(&PILL, 300., 44.5)); // (half a pixel past its bottom)
        assert!(!takes(&PILL, 300., 46.)); // (2 px past: the shadow's)
        assert!(!takes(&PILL, 211., 9.)); // (inside its box, outside its round end)
    }

    #[test]
    fn the_open_player_takes_its_panel() {
        assert!(takes(&OPEN, 120., 120.));
        assert!(takes(&OPEN, 300., 219.));
        assert!(!takes(&OPEN, 112., 10.)); // (the box's corner, outside the 42 px rounding)
        assert!(!takes(&OPEN, 492., 120.));
    }

    #[test]
    fn the_glow_and_the_shadow_pass() {
        // the glow: up to 16 px round it; the shadow: 9 px round it, 4 down
        for (x, y) in [(300., 8. + 36. + 4.), (300., 8. + 36. + 12.), (210. - 8., 26.), (390. + 12., 26.), (300., 8. - 6.)] {
            assert!(!takes(&PILL, x, y), "({x}, {y})");
        }
        for (x, y) in [(300., 220. + 6.), (110. - 10., 100.), (490. + 3., 100.)] {
            assert!(!takes(&OPEN, x, y), "({x}, {y})");
        }
    }

    // the closed tab on the top edge of a 600 × 260 window: 190 × 30 in its middle
    fn top() -> Tab {
        Tab { side: Side::Top, x: 205., y: 0., w: 190., h: 30., r: 10., fl: FLARE }
    }
    fn left() -> Tab {
        Tab { side: Side::Left, x: 0., y: 55., w: 30., h: 190., r: 10., fl: FLARE }
    }
    fn right() -> Tab {
        Tab { side: Side::Right, x: 450., y: 55., w: 30., h: 190., r: 10., fl: FLARE }
    }

    #[test]
    fn the_edge_tab_takes_its_black_and_its_flares_on_each_edge() {
        let t = top();
        assert!(t.takes(300., 15.)); // (its middle)
        assert!(t.takes(300., 30.5)); // (a hair past its bottom)
        assert!(!t.takes(300., 33.)); // (its glow)
        assert!(t.takes(205. - 3., 0.5)); // (the flare, by the edge)
        assert!(t.takes(205. - 1.5, 2.5) && t.takes(395. + 1.5, 2.5)); // (inside the flare's curve, by the corner)
        assert!(t.takes(395. + 3., 0.5));
        assert!(!t.takes(205. - 10., 10.)); // (outside the flare's curve)
        assert!(!t.takes(205. - FLARE - 3., 0.5)); // (past the flare's end)
        assert!(!t.takes(206., 29.)); // (outside its far corner's rounding)
        let (l, r) = (left(), right());
        assert!(l.takes(15., 150.) && r.takes(465., 150.));
        assert!(l.takes(0.5, 55. - 3.) && l.takes(0.5, 245. + 3.)); // (the flares, above and below)
        assert!(r.takes(479.5, 55. - 3.) && r.takes(479.5, 245. + 3.));
        assert!(!l.takes(34., 150.) && !r.takes(446., 150.)); // (the glow)
        assert!(!l.takes(0.5, 55. - FLARE - 3.) && !r.takes(479.5, 245. + FLARE + 3.));
        assert!(!l.takes(10., 55. - 10.) && !r.takes(470., 245. + 10.));
    }

    #[test]
    fn the_flare_meets_the_edge_and_the_side_smoothly() {
        for t in [top(), left(), right(), Tab { side: Side::Top, x: 90., y: 0., w: 420., h: 150., r: 24., fl: FLARE }] {
            let (start, segs) = t.outline();
            let Seg::Cubic(c1, c2, end) = segs[0] else { panic!("the flare is a curve") };
            // in the top edge's terms: along it (from the corner) and out from it
            let uv = |p: [f32; 2]| match t.side {
                Side::Top => (p[0] - t.x, p[1] - t.y),
                Side::Left => (p[1] - t.y, p[0] - t.x),
                Side::Right => (p[1] - t.y, t.x + t.w - p[0]),
            };
            let (s, h1, h2, e) = (uv(start), uv(c1), uv(c2), uv(end));
            assert_eq!(s.1, 0., "it starts on the edge: no gap");
            assert_eq!(h1.1, 0., "it leaves the edge along it: no kink");
            assert_eq!(h2.0, 0., "it meets the side along it: no kink");
            assert_eq!(e.0, 0., "it ends on the tab's side");
            assert!((e.1 - FLARE.min(t.w.min(t.h) * 0.45)).abs() < 1e-4);
            // in between: always further out and further along, never past the corner — no spike
            let p = t.points();
            let mut last = (f32::MIN, f32::MIN);
            for q in &p[..13] {
                let (u, v) = uv(*q);
                assert!(u >= last.0 - 1e-3 && v >= last.1 - 1e-3 && u <= 1e-3 && v >= -1e-3, "{q:?}");
                last = (u, v);
            }
        }
    }

    #[test]
    fn a_drop_goes_to_the_nearest_of_the_top_left_and_right_edges() {
        let wa = [0, 0, 1920, 1040]; // (a taskbar along the bottom)
        let half = (224, 109);
        assert_eq!(snap(wa, 900, 1000, half, 24), (Side::Left, 1040 - 24 - 109)); // (near the bottom middle: the left's nearer than the top)
        assert_eq!(snap(wa, 1020, 1000, half, 24).0, Side::Right);
        assert_eq!(snap(wa, 60, 1030, half, 24), (Side::Left, 1040 - 24 - 109)); // (a bottom corner: that side)
        assert_eq!(snap(wa, 1880, 1035, half, 24).0, Side::Right);
        assert_eq!(snap(wa, 960, 80, half, 24), (Side::Top, 960));
        assert_eq!(snap(wa, 10, 5, half, 24), (Side::Top, 24 + 224)); // (kept off the corner)
        assert_eq!(snap(wa, 300, 500, half, 24), (Side::Left, 500));
        // a taskbar on the left, and one on the top: their edge is the work area's
        assert_eq!(snap([48, 0, 1920, 1080], 60, 500, half, 24), (Side::Left, 500));
        assert_eq!(snap([0, 40, 1920, 1080], 960, 50, half, 24), (Side::Top, 960));
        // a second screen to the right of the first
        assert_eq!(snap([1920, 0, 3840, 1080], 3800, 700, half, 24), (Side::Right, 700));
        // a screen too small to keep it off both corners: its middle
        assert_eq!(snap([0, 0, 400, 300], 100, 10, half, 24), (Side::Top, 200));
    }

    #[test]
    fn the_spring_overshoots_a_hair_and_settles() {
        let at = |t: f32| spring(t, 26.7, 0.75);
        assert!((at(0.06) - 0.56).abs() < 0.05); // (~60% at 60 ms, as the video)
        assert!(at(0.12) > 0.93);
        let top = (0..60).map(|i| at(i as f32 / 200.)).fold(0f32, f32::max);
        assert!(top > 1.005 && top < 1.05, "{top}");
        assert!((at(0.4) - 1.).abs() < 0.005);
    }
}
