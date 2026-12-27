// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Scroll (the user's word, 19 Dec: "like the normal lyrics shown in spotify and all the lyrics the whole para or just
// continuous and glows on the line it is on"): every line of the song in one column, in a bold sans, gliding up as the
// song goes on a spring (never a jump, however quick the lines come) — the line being sung white and glowing, each of
// its words lit as it's sung (a soft edge sweeping across it); the lines sung dim, the ones to come in the mood's light
// colour; a break three dots lighting one by one. The column fades out toward the stage's top and bottom.
use super::*;
use std::sync::Arc;

/// Where the line being sung stands: this share of the stage down.
const ANCHOR: f32 = 0.32;

#[derive(Default)]
pub struct St {
    key: (usize, u32, u32, bool, u32, usize, u32), // (whose lines, laid out how wide, how large, in Latin letters or not, in which font atlas and pair, at which pixel scale)
    lay: Vec<Lay>,
    y: f32, // (the column's top, and how fast it's moving: a critically damped spring)
    v: f32,
    on: bool,
}

/// A line laid out: its words (each at its place from the line's top left) — none for a break —, its top in the column
/// and its height.
struct Lay {
    words: Vec<(Pos2, Arc<Galley>)>,
    top: f32,
    h: f32,
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    let (s, th, n) = (fx.s, fx.s.th, fx.lines.len());
    if n == 0 {
        return;
    }
    let px = (if crate::phone::tv() { 0.06 } else { 0.045 } * s.win.y).clamp(22., 54.) * s.ls; // (a TV: read from the sofa)
    let w = s.room.width().min(24. * px); // (a line no longer than reads easily)
    let (lh, gap) = (1.2 * px, 0.62 * px);
    let fam = if crate::fonts::now().script { Fam::Lyr(0) } else { Fam::Sans }; // (a script of its own: the lyrics' face for it)
    let face = |w: &str| crate::lyrics::stage::caps(txt(w, px, fam, th.ink).w(700.).ls(-0.012)).galley(&s.p);
    // (laid out once for these lines at this size: the rows as they wrap, right to left where the line reads so)
    let key = (fx.lines.as_ptr() as usize, w.to_bits(), px.to_bits(), crate::roman::on(), crate::fonts::atlas(s.p.ctx()), crate::fonts::in_use(), s.p.ctx().pixels_per_point().to_bits());
    if st.key != key || st.lay.len() != n {
        let space = crate::lyrics::stage::caps(txt("a", px, fam, th.ink).w(700.).ls(-0.012)).space(&s.p);
        let mut top = 0.;
        st.lay = (0..n)
            .map(|j| {
                let d = timing::deck(fx.lines, j, fx.dur, fx.pace);
                if d.rest || d.words.is_empty() {
                    let l = Lay { words: Vec::new(), top, h: 0.9 * px };
                    top += l.h + gap;
                    return l;
                }
                let gs: Vec<Arc<Galley>> = d.words.iter().map(|x| face(x)).collect();
                let mut rows: Vec<Vec<(f32, usize)>> = vec![Vec::new()];
                let mut x = 0.;
                for (k, g) in gs.iter().enumerate() {
                    if x > 0. && x + g.size().x > w {
                        rows.push(Vec::new());
                        x = 0.;
                    }
                    rows.last_mut().unwrap().push((x, k));
                    x += g.size().x + space;
                }
                let rtl = crate::fonts::rtl(&fx.lines[j].text);
                let mut words = vec![(Pos2::ZERO, gs[0].clone()); gs.len()];
                for (r, row) in rows.iter().enumerate() {
                    let rw = row.last().map_or(0., |&(x, k)| x + gs[k].size().x);
                    for &(x, k) in row {
                        let x = if rtl { rw - x - gs[k].size().x } else { x };
                        words[k] = (pos2((w - rw) * s.al + x, r as f32 * lh), gs[k].clone());
                    }
                }
                let l = Lay { words, top, h: rows.len() as f32 * lh };
                top += l.h + gap;
                l
            })
            .collect();
        st.key = key;
        st.on = false;
    }
    let i = fx.i.min(n.saturating_sub(1));
    // (the column: on a critically damped spring toward the sung line at its place — a long seek glides the last
    // screen and a half of it only)
    let want = s.room.top() + ANCHOR * s.room.height() - st.lay[i].top;
    if !st.on || !crate::cursor::motion() {
        (st.y, st.v, st.on) = (want, 0., true);
    } else {
        let far = 1.5 * s.room.height();
        st.y = st.y.clamp(want - far, want + far);
        let (x, k, dt) = (st.y - want, 7.5, fx.dt);
        let e = (-k * dt).exp();
        (st.y, st.v) = (want + (x + (st.v + k * x) * dt) * e, (st.v - k * (st.v + k * x) * dt) * e);
    }
    // (the colours: sung dim, to come in the mood's light colour, the sung line the ink, glowing)
    let t = s.t;
    let past = fade(th.ink, 0.3);
    let coming = fade(mix(th.ink, th.a, 0.4), 0.58);
    let wait = crate::lyrics::stage::come(fade(mix(th.ink, th.a, 0.5), 0.34)); // (the sung line's words still to come: dim — the lit part is the one that shows)
    let lk = crate::lyrics::stage::lk(); // (Customize › Lyrics: the lines around the sung one, its sweep's edge)
    let since = |j: usize, d: f64| (((t - fx.lines[j].t) / d) as f32).clamp(0., 1.);
    let ez = |k: f32| k * k * (3. - 2. * k);
    let zone = 0.18 * s.room.height();
    let edge = |y: f32| ez(((y - s.room.top()) / zone).clamp(0., 1.)) * ez(((s.room.bottom() - y) / zone).clamp(0., 1.));
    let x0 = s.room.left() + (s.room.width() - w) * s.al;
    let d = timing::deck(fx.lines, i, fx.dur, fx.pace);
    let phone = crate::phone::on(); // (its lines wrap to several rows: each row fades by itself, none over the head or the timeline)
    for (j, l) in st.lay.iter().enumerate() {
        let y = st.y + l.top;
        if y + l.h < s.room.top() - px || y > s.room.bottom() + px {
            continue;
        }
        let all = edge(y + 0.5 * l.h);
        if all <= 0.01 && !phone {
            continue;
        }
        // (how much it's the sung line: coming in as it starts, going as the next one does)
        let (now, base) = match j.cmp(&i) {
            std::cmp::Ordering::Less if j + 1 == i => (1. - ez(since(i, 0.45)), past),
            std::cmp::Ordering::Less => (0., past),
            std::cmp::Ordering::Equal => (ez(since(i, 0.35)), coming),
            std::cmp::Ordering::Greater => (0., coming),
        };
        let vis = match j.cmp(&i) {
            std::cmp::Ordering::Less if !lk.prev => if j + 1 == i { now } else { 0. },
            std::cmp::Ordering::Greater if !lk.next => 0.,
            std::cmp::Ordering::Equal if !lk.next => now,
            _ => 1.,
        };
        if vis <= 0.01 {
            continue;
        }
        let all = all * vis;
        if l.words.is_empty() {
            // a break: three dots, each lit as its share of it goes by, breathing while it's on
            let breath = if j == i { 1. + 0.12 * (t as f32 * TAU / 1.6).sin() } else { 1. };
            for k in 0..3 {
                let lit = if j == i { d.times.get(k).map_or(0., |&(a0, a1)| (((t - a0) / (a1 - a0).max(0.01)) as f32).clamp(0., 1.)) } else { 0. };
                let c = fade(mix(mix(base, wait, now), th.ink, lit), all);
                let o = pos2(x0 + (w - 1.4 * px) * s.al + (0.25 + 0.45 * k as f32) * px, y + 0.45 * l.h);
                let r = 0.13 * px * breath * (1. + 0.15 * lit);
                ink.fan((o, c), &(0..20).map(|q| q as f32 * TAU / 20.).map(|q| (o + vec2(q.cos(), q.sin()) * r, c)).collect::<Vec<_>>());
            }
            continue;
        }
        for (k, (at, g)) in l.words.iter().enumerate() {
            let a = if phone { edge(y + at.y + 0.5 * lh) * vis } else { all };
            if a <= 0.01 {
                continue;
            }
            let glow = fade(mix(th.ink, th.a, 0.4), 0.5 * now * a * (1. + 0.25 * fx.kick));
            let o = pos2(x0, y) + at.to_vec2();
            let place = |q: Pos2| q + o.to_vec2();
            // (the sung line's words still to come: dim, so the lit part stands out at a glance — and glow as they're sung)
            let p = if j == i { d.times.get(k).map_or(1., |&(a0, a1)| (((t - a0) / (a1 - a0).max(0.01)) as f32).clamp(0., 1.)) } else { 1. };
            if now > 0.01 {
                ink.bloom(g, &place, fade(glow, 0.2 + 0.8 * p), 0.4 * px);
            }
            if j != i {
                ink.plain(g, &place, fade(mix(base, th.ink, now), a));
                continue;
            }
            // (the sung line: each word lit as it's sung, a soft edge sweeping across it)
            let (lit, unlit) = (fade(th.ink, a), fade(mix(base, wait, now), a));
            let (gw, e) = (g.size().x, 0.16 * px * (lk.edge / 0.18)); // (today's: times exactly 1)
            let cut = p * (gw + 2. * e) - e;
            ink.text(g, &place, &|x| mix(lit, unlit, ((x - cut + e) / (2. * e)).clamp(0., 1.)), &[cut - e, cut + e]);
        }
    }
    // (for the log: the sung line's first word as kept, against the same word laid out now — egui's own say of where its
    // letters are in this frame's atlas and at which pixel scale; a kept one from an old atlas or scale differs)
    let fresh = st.lay[i].words.first().zip(d.words.first()).is_none_or(|((_, g), w)| {
        let now = face(w);
        let uv = |g: &Galley| g.rows.iter().flat_map(|r| r.glyphs.iter().map(|x| x.uv_rect)).collect::<Vec<_>>();
        g.pixels_per_point == now.pixels_per_point && uv(g) == uv(&now)
    });
    *said = format!("Scroll: {n} lines | line {i} at {:.0}% | {} words lit | letters fresh {fresh} | atlas {}", 100. * (st.y + st.lay[i].top - s.room.top()) / s.room.height(), d.times.iter().filter(|x| x.0 <= t).count(), st.key.4);
}
