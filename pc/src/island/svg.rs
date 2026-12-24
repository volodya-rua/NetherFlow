// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The island's icons, island.html's own SVG paths, turned into Direct2D geometry: the path commands those use (M L H V C
// S A Z, relative and absolute). Direct2D's arc takes SVG's own form (end point, radii, rotation, the two flags).
use windows::Win32::Graphics::Direct2D::Common::{D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_SIZE_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1PathGeometry, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE};
use windows_numerics::Vector2;

struct Rd<'a> {
    s: &'a [u8],
    i: usize,
}

impl Rd<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',') {
            self.i += 1;
        }
    }
    fn cmd(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            return Some(c);
        }
        None
    }
    fn more(&mut self) -> bool {
        self.skip();
        self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'-' || *c == b'+' || *c == b'.')
    }
    fn num(&mut self) -> f32 {
        self.skip();
        let st = self.i;
        if matches!(self.s.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let mut dot = false;
        while let Some(&c) = self.s.get(self.i) {
            if c.is_ascii_digit() || (c == b'.' && !dot) {
                dot |= c == b'.';
                self.i += 1;
            } else {
                break;
            }
        }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.s.get(self.i), Some(b'-' | b'+')) {
                self.i += 1;
            }
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        std::str::from_utf8(&self.s[st..self.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0.)
    }
    // (an arc's flags: one digit each, with or without anything between them)
    fn flag(&mut self) -> bool {
        self.skip();
        let f = self.s.get(self.i) == Some(&b'1');
        self.i += 1;
        f
    }
}

pub fn path(f: &ID2D1Factory, d: &str, filled: bool) -> windows::core::Result<ID2D1PathGeometry> {
    let g = unsafe { f.CreatePathGeometry()? };
    let k = unsafe { g.Open()? };
    let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let mut r = Rd { s: d.as_bytes(), i: 0 };
    let (mut x, mut y, mut sx, mut sy, mut c2) = (0f32, 0f32, 0f32, 0f32, None::<(f32, f32)>);
    let (mut open, mut cmd) = (false, b'M');
    let begin = if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
    unsafe {
        loop {
            match r.cmd() {
                Some(c) => cmd = c,
                None if r.more() => {} // (the same command again, its next numbers)
                None => break,
            }
            let rel = cmd.is_ascii_lowercase();
            let (ox, oy) = if rel { (x, y) } else { (0., 0.) };
            match cmd.to_ascii_uppercase() {
                b'M' => {
                    if open {
                        k.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    (x, y) = (ox + r.num(), oy + r.num());
                    (sx, sy) = (x, y);
                    k.BeginFigure(v(x, y), begin);
                    open = true;
                    cmd = if rel { b'l' } else { b'L' }; // (more pairs after a move: lines)
                    c2 = None;
                }
                b'L' => {
                    (x, y) = (ox + r.num(), oy + r.num());
                    k.AddLine(v(x, y));
                    c2 = None;
                }
                b'H' => {
                    x = ox + r.num();
                    k.AddLine(v(x, y));
                    c2 = None;
                }
                b'V' => {
                    y = oy + r.num();
                    k.AddLine(v(x, y));
                    c2 = None;
                }
                b'C' | b'S' => {
                    let (x1, y1) = if cmd.to_ascii_uppercase() == b'C' {
                        (ox + r.num(), oy + r.num())
                    } else {
                        c2.map_or((x, y), |(px, py)| (2. * x - px, 2. * y - py)) // (the last control point, mirrored)
                    };
                    let (x2, y2, ex, ey) = (ox + r.num(), oy + r.num(), ox + r.num(), oy + r.num());
                    k.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(x2, y2), point3: v(ex, ey) });
                    c2 = Some((x2, y2));
                    (x, y) = (ex, ey);
                }
                b'A' => {
                    let (rx, ry, rot) = (r.num(), r.num(), r.num());
                    let (large, sweep) = (r.flag(), r.flag());
                    (x, y) = (ox + r.num(), oy + r.num());
                    k.AddArc(&D2D1_ARC_SEGMENT {
                        point: v(x, y),
                        size: D2D_SIZE_F { width: rx, height: ry },
                        rotationAngle: rot,
                        sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    });
                    c2 = None;
                }
                b'Z' => {
                    if open {
                        k.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                    (x, y) = (sx, sy);
                    c2 = None;
                }
                _ => break,
            }
        }
        if open {
            k.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        k.Close()?;
    }
    Ok(g)
}
