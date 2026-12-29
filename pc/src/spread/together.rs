// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Listen together as a page: the session's code is the poster, read across the room — and with none on, the place to type
//! one: each key fills a letter of it. Under it, run off the left edge, a block of colour for everyone in, all their names
//! as high as each other; the QR code on a field of ink; then your name, another code, the link, the reactions, Leave.
//! With no session: START A SESSION on the mood's colour — the block that's yours once it's on.
use super::*;
use crate::people::{draw, qr, share, together, Act as Do};
use crate::{icons, Act};
use egui::{Event, Key, Sense};
use together::{Role, PICK, TG_MAX};

#[derive(Default)]
pub struct State {
    frame: u64,
    on: bool, // (a session on, or on its way: since when it is, or isn't)
    since: f64,
    typing: bool,                  // (another code typed, a session on)
    cells: [(char, f64, bool); 9], // (the code's letters: each one, since when, whether it's there)
    seats: Vec<(String, usize)>,   // (who's in, and which colour is theirs for as long as they are)
    qr: (String, Vec<Vec<bool>>),  // (the QR code, and what of)
    tiles: Vec<(Rect, Color32)>,   // (everyone's blocks as last drawn, yours first)
}

const SHAPE: &str = "XXX-XXX-XXX";
/// Everyone's colours but yours (that's the mood's), as inks on paper.
const INKS: [u32; 12] = [0xff5a2b, 0x8ff0c4, 0xffd400, 0x6d86ff, 0xff9ccb, 0xc9ee3a, 0xa98bff, 0xffb27d, 0x3fc9e6, 0xf0434f, 0x45cf7c, 0xd9b8ff];
const DARK: Color32 = Color32::from_rgb(8, 6, 12);

/// A code as it's typed: its letters and digits, nine at most.
fn clean(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).take(9).collect::<String>().to_uppercase()
}

/// What this frame's keys make of the code: a letter or a digit fills its next place, Backspace takes one back, a code
/// pasted — or a session's link — is it. The keys used are taken out of the frame's (M is a letter here, not the next
/// mood). True: Enter.
fn take(events: &mut Vec<Event>, code: &mut String) -> bool {
    let mut enter = false;
    *code = clean(code);
    events.retain(|e| {
        match e {
            Event::Text(t) if !clean(t).is_empty() => *code = clean(&format!("{code}{t}")),
            Event::Paste(t) => match t.split_whitespace().find_map(share::kind) {
                Some(share::Kind::Together(c)) => *code = c,
                None if !t.contains("://") => *code = clean(t),
                _ => {}
            },
            Event::Key { key: Key::Backspace, pressed: true, .. } => {
                code.pop();
            }
            Event::Key { key: Key::Enter, pressed: true, .. } => {
                enter = true;
                return true;
            }
            Event::Key { key, modifiers, .. } if !(modifiers.ctrl || modifiers.command || modifiers.alt) && key.name().len() == 1 && key.name().as_bytes()[0].is_ascii_alphanumeric() => {}
            _ => return true,
        }
        false
    });
    enter
}

/// A name for its block: whole up to 16 letters, then the words of it that fit.
fn short(name: &str) -> String {
    let n = name.trim();
    if n.chars().count() <= 16 {
        return n.to_string();
    }
    let (ends, mut out) = ([' ', '-', ','], String::new());
    for w in n.split_inclusive(ends) {
        if out.chars().count() + w.trim_end_matches(ends).chars().count() > 16 {
            break;
        }
        out += w;
    }
    let out = out.trim_end_matches(ends);
    if out.is_empty() { format!("{}…", n.chars().take(15).collect::<String>()) } else { out.to_string() }
}

/// Everyone's blocks, `w` by `h` together: a row, two past six (or where one row's names would be tiny). How high all the
/// names are; each one's row, left, width and its name's own width. `a`: how wide each name is by nature, its capitals 1
/// high, and how wide what's written over it is; `m`: the room before a row's first, `pad` round the others, `over` and
/// `under` a name.
fn blocks(a: &[(f32, f32)], w: f32, h: f32, (m, pad, over, under): (f32, f32, f32, f32)) -> (f32, Vec<(usize, f32, f32, f32)>) {
    let free = |n: usize| w - m - pad * (2 * n - 1) as f32;
    // (a name's drawn up by a third at most: spread.rs's height)
    let want = |a: &(f32, f32), c: f32, n: usize| (a.0 * c / 1.35).max(a.1.min(0.7 * free(n) / n as f32));
    let high = |s: &[(f32, f32)], rows: usize| {
        let row = h / rows as f32;
        let (mut lo, mut hi) = (0., (0.66 * row).min(row - over - under));
        let fits = |c: f32| s.iter().map(|a| want(a, c, s.len())).sum::<f32>() <= free(s.len());
        if fits(hi) {
            return hi;
        }
        for _ in 0..16 {
            let c = 0.5 * (lo + hi);
            if fits(c) { lo = c } else { hi = c }
        }
        lo
    };
    let one = high(a, 1);
    // (two rows, broken where the names can be highest, as even as they get)
    let even = |j: usize| a.len().abs_diff(2 * j);
    let two = (1..a.len()).map(|j| (high(&a[..j], 2).min(high(&a[j..], 2)), j)).reduce(|b, t| if t.0 > b.0 + 0.01 || t.0 > b.0 - 0.01 && even(t.1) < even(b.1) { t } else { b });
    let (cap, cut) = two.filter(|t| a.len() > 6 || one < 0.14 * h && t.0 > 1.25 * one).unwrap_or((one, a.len()));
    let mut out = Vec::with_capacity(a.len());
    for (row, s) in [&a[..cut], &a[cut..]].into_iter().enumerate().filter(|s| !s.1.is_empty()) {
        let k = free(s.len()) / s.iter().map(|a| want(a, cap, s.len())).sum::<f32>(); // (the row filled: each one's share of what's left as wide as its name)
        let mut x = 0.;
        for (i, a) in s.iter().enumerate() {
            let room = want(a, cap, s.len()) * k;
            let wide = if i == 0 { m } else { pad } + room + pad;
            out.push((row, x, wide, room.min(a.0 * cap / 0.9)));
            x += wide;
        }
    }
    (cap, out)
}

/// A poster word, `to` wide and high at rest, on its way there `now`: one picture, drawn as large as it is just now.
fn on_way(p: &Painter, s: &str, at: Pos2, to: (f32, f32), now: (f32, f32), col: Color32) {
    if now.0 < 1. || now.1 < 1. {
        return;
    }
    let ppp = p.pixels_per_point();
    let at = pos2((at.x * ppp).round(), (at.y * ppp).round()) / ppp;
    let Some((tex, r)) = drawn(p.ctx(), s, to.0, to.1) else { return poster(p, s, at, now.0, now.1, col, 1.) };
    let (kx, ky) = (now.0 / to.0, now.1 / to.1);
    p.image(tex, Rect::from_min_max(at + vec2(r.min.x * kx, r.min.y * ky), at + vec2(r.max.x * kx, r.max.y * ky)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), col);
}

impl App {
    pub(super) fn spread_together(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>) {
        let (g, th, p, ctx, u, now) = (pg.g, pg.th, pg.p.clone(), c.ctx.clone(), pg.g.u, self.t);
        let tg = &self.people.tg;
        let on = tg.role != Role::Off || tg.coming != Role::Off;
        let host = tg.role == Role::Host || tg.coming == Role::Host;
        let joined = tg.role == Role::Host || tg.role == Role::Guest && !tg.host.is_empty();
        let nr = ctx.cumulative_frame_nr();
        let st = &mut self.spread.together;
        let fresh = st.frame + 1 < nr;
        if fresh {
            *st = State { on, since: now - 9., seats: std::mem::take(&mut st.seats), ..State::default() };
        }
        st.frame = nr;
        if st.on != on {
            (st.on, st.since, st.typing) = (on, now, false);
        }

        // ---------- the keys: with none on, or another wanted, what's typed is the code ----------
        let typing = !on || st.typing;
        let code_id = egui::Id::unique("tg-code");
        let mut enter = false;
        if joined && !typing {
            self.people.tg.code_in.clear();
        }
        if typing && !ctx.text_edit_focused() && ctx.memory(|m| m.top_modal_layer()).is_none() {
            let free = ctx.memory(|m| m.focused()).is_none_or(|f| f == code_id);
            let (was, code) = (clean(&self.people.tg.code_in), &mut self.people.tg.code_in);
            enter = ctx.input_mut(|i| take(&mut i.events, code)) && free;
            if was != *code {
                self.people.tg.status.clear(); // (what was wrong with the last one)
            }
        }
        let typed = clean(&self.people.tg.code_in);
        let whole = typed.len() == 9;
        if enter {
            acts.push(Act::People(Do::TgJoin(typed.clone())));
            self.spread.together.typing &= !whole;
        }

        // ---------- the top line: how many are in, and what there is to say ----------
        let label = if joined { format!("Listen together | {} of {TG_MAX} people", self.people.tg.members.len()) } else { "Listen together".into() };
        let t = pg.label(&label, th.ink);
        let x = g.m + t.width(&p) + (34. * u).max(20.);
        pg.rise(&p, &t, pos2(g.m, g.slug), Align2::LEFT_CENTER, pg.k(0));
        self.spread_close(ui, pg, th.ink);
        let say = match &self.people.tg.status {
            s if !s.is_empty() => s.as_str(),
            _ if !joined => "",
            _ if typing && host => "Joining another session ends this one for everyone.",
            _ if typing => "Joining another session leaves this one.",
            _ if host => "Friends scan this in NetherFlow, or type the code.",
            _ => "You're in. A song you pick plays next for everyone.",
        };
        let room = g.r - pg.label("Close", th.ink).width(&p) - (40. * u).max(24.) - x;
        let col = if self.people.tg.status.is_empty() { th.ink(0.68) } else { pg.acc };
        pg.rise(&p, &Txt { col, ..pg.note(say) }.max(room), pos2(x, g.slug), Align2::LEFT_CENTER, pg.k(1));

        // ---------- the poster: the code, or the place to type one ----------
        let w = g.r - g.m;
        let cap = height(SHAPE, w, 0.4 * g.s);
        let foot = g.t + (72. * u).max(54.) + cap;
        let shown = if typing { typed.clone() } else { self.people.tg.code.clone() };
        let ink = css_to(&ctx, code_id.with("ink"), if typing || joined { 0.9 } else { 0.45 }, 0.35, OUT, now);
        if typing {
            let re = ui.interact(Rect::from_min_max(pos2(g.m, foot - cap), pos2(g.r, foot)), code_id, Sense::click());
            if re.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Text);
            }
            ui::keyring(ui, &re, "Session code");
        }
        self.tg_poster(pg, &ctx, &shown, ink, typing, pos2(g.m, foot), w, cap);

        // ---------- under it: everyone in, or Start a session ----------
        let y = foot + 0.17 * cap;
        let h = g.b - y;
        let half = (0.5 * g.w).round();
        let since = self.spread.together.since;
        let low = Pg { p: p.clone(), age: pg.age.min((now - since) as f32), ..*pg };
        if low.age < 0.8 {
            ctx.request_repaint();
        }
        let slide = -half * (1. - pg.come(0., 0.55));
        let mut x = half;
        let picking = joined && ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("tg-picking"))).unwrap_or(false);
        // (a session just ended: the block that's yours takes the others' room, the code goes back under it)
        let back = if on { 0. } else { 1. - eased(now, since, 0.35) };
        if on || back > 0. {
            // (the QR code: on a field of ink, out from under the blocks; dark on light whatever the page is)
            let q = h.min(0.55 * g.s);
            let code = &self.people.tg.code;
            if on && self.spread.together.qr.0 != *code {
                self.spread.together.qr = (code.clone(), qr::qr(&format!("{}t.{code}", share::SHARE_URL)).unwrap_or_default());
            }
            let out = if on { low.come(0., 0.45) } else { back };
            let r = Rect::from_min_size(pos2(half - q * (1. - out) + slide, y), vec2(q, h));
            let (light, dark) = if contrast(th.ink, Color32::BLACK) > contrast(th.bg, Color32::BLACK) { (th.ink, th.bg) } else { (th.bg, th.ink) };
            p.rect_filled(r, 0., light);
            let k = css_to(&ctx, code_id.with("qr"), if joined { 1. } else { 0.16 }, 0.35, OUT, now);
            draw::code_on(&p, Rect::from_center_size(r.center(), vec2(q + 2., q + 2.)), &self.spread.together.qr.1, mix(light, mix(dark, Color32::BLACK, 0.5), k)); // (faint till there's one to come into)
            x += if on { q } else { 0. };
        }
        self.people.floated = on && !picking; // (what's sent rises on its sender's block, not over the page)
        if picking {
            self.spread.together.tiles.clear();
            self.tg_picker(ui, &low, Rect::from_min_max(pos2(g.m, y), pos2(half - (26. * u).max(14.), g.b)), acts);
        } else if on {
            self.tg_people(&low, &ctx, Rect::from_min_max(pos2(0., y), pos2(half, g.b)), slide, host, fresh);
        }
        // (its words sink into the block as it's pressed, and it's yours)
        let words = if !on { 1. } else if crate::cursor::motion() { 1. - ((now - since) as f32 / 0.14).clamp(0., 1.) } else { 0. };
        if words > 0. {
            if !on {
                let hr = ui::hit(ui, "tg-start", Rect::from_min_max(pos2(0., y), pos2(half, g.b)), "Start a session");
                let lit = css(&ctx, egui::Id::unique("tg-start-h"), hr.hovered(), 0.3, OUT);
                if hr.clicked() {
                    acts.push(Act::People(Do::TgStart(None)));
                }
                let mut r = Rect::from_min_max(pos2(slide, y), pos2(half + slide + 16. * u * lit, g.b));
                for (i, (tile, col)) in self.spread.together.tiles.iter().enumerate().filter(|_| back > 0.) {
                    pg.fill(&p, *tile, *col, 1.);
                    r = if i == 0 { tile.lerp_towards(&r, 1. - back) } else { r };
                }
                pg.fill(&p, r, pg.field, 1.);
            }
            let (pad, gap) = ((34. * u).max(15.), 0.03 * h);
            let by = wide("Session", 1.).max(wide("Start a", 1.));
            let mut c = 0.5 * (h - 2. * pad - gap);
            let nx = g.m + by * c + (40. * u).max(20.);
            let say = format!("Up to {TG_MAX} people hear\nthe same song at once.");
            let one = say.replace('\n', " ");
            let mut t = ital(&say, (31. * u).max(18.), fade(pg.on, 0.92 * if on { words } else { low.k(5) })).el("btn");
            let fits = (half - (30. * u).max(14.) - nx) / t.width(&p);
            if fits > 0.8 {
                t.size *= fits.min(1.);
                t.paint(&p, pos2(nx + slide, g.b - pad + 0.004 * h), Align2::LEFT_BOTTOM);
            } else {
                // (a theme's wide letters, no room beside them: over them, on a line)
                let w = half - g.m - pad;
                t.s = &one;
                t.size *= (w / t.width(&p)).min(1.);
                c = c.min(w / by).min(0.5 * (h - 2.6 * pad - gap - t.galley(&p).size().y));
                t.paint(&p, pos2(g.m + slide, y + pad), Align2::LEFT_TOP);
            }
            for (i, s) in ["Session", "Start a"].into_iter().enumerate() {
                let up = if on { words } else { low.come(0.08 + 0.05 * i as f32, 0.5) };
                poster(&p, s, pos2(g.m + slide, g.b - pad - i as f32 * (c + gap)), by * c, c, pg.on, up);
            }
        }

        // ---------- at the right: your name, and what there is to do ----------
        let x = x + if on { (52. * u).max(31.) } else { (64. * u).max(28.) };
        self.tg_rows(ui, &low, Rect::from_min_max(pos2(x, y), pos2(g.r, g.b)), (on, host, joined, whole, picking), &typed, acts);
    }

    // the code letter by letter: what's there in full, the places still to fill as X's in a fifth of the ink, a bar where
    // the next one goes. A letter grows from its foot as it comes, the others make room for it.
    #[allow(clippy::too_many_arguments)]
    fn tg_poster(&mut self, pg: &Pg, ctx: &egui::Context, code: &str, ink: f32, bar: bool, at: Pos2, w: f32, cap: f32) {
        let (p, now, id) = (&pg.p, self.t, egui::Id::unique("tg-code"));
        let there: Vec<char> = code.chars().take(9).collect();
        let cells = &mut self.spread.together.cells;
        let first = cells[0].0 == '\0';
        let mut late = 0;
        for (i, c) in cells.iter_mut().enumerate() {
            let is = there.get(i).copied();
            if first {
                *c = (is.unwrap_or('X'), now - 9., is.is_some());
            } else if is.map_or(c.2, |x| !c.2 || c.0 != x) {
                *c = (is.unwrap_or(c.0), now + 0.03 * late as f64, is.is_some());
                late += 1;
            }
        }
        // (each one's place: how far the word goes up to it)
        let shape: String = (0..9).map(|i| format!("{}{}", if i > 0 && i % 3 == 0 { "-" } else { "" }, there.get(i).unwrap_or(&'X'))).collect();
        let raw = |s: &str| word(&set_in(s)).map_or(1., |x| x.ink.width() as f32);
        let kx = w / raw(&shape);
        let up = pg.come(0.08, 0.5);
        let (mut i, mut end) = (0, 0.);
        for (j, ch) in shape.char_indices().filter(|c| c.1 != '-') {
            let (lw, right) = (raw(&ch.to_string()) * kx, raw(&shape[..=j]) * kx);
            let lx = css_to(ctx, id.with(("x", i)), right - lw, 0.22, OUT, now);
            let wn = css_to(ctx, id.with(("w", i)), lw, 0.22, OUT, now);
            if i > 0 && i % 3 == 0 {
                // (the dash: in the middle of the gap there is for it)
                let k = css(ctx, id.with(("dash", i)), i <= there.len(), 0.25, OUT);
                let d = Rect::from_center_size(pos2(at.x + 0.5 * (end + lx), at.y - 0.354 * cap * up), vec2((0.72 * (lx - end)).min(0.27 * cap), 0.132 * cap * up));
                p.rect_filled(d, 0., pg.th.ink(0.2 + (ink - 0.2) * k));
                end = d.right() - at.x;
            }
            if bar && i == there.len() {
                let bx = at.x + css_to(ctx, id.with("bar"), if i == 0 { -(14. * pg.g.u).max(8.) } else { 0.5 * (end + lx) }, 0.22, OUT, now);
                let bw = (3. * pg.g.u).max(2.);
                p.rect_filled(Rect::from_min_max(pos2(bx - 0.5 * bw, at.y - cap * up), pos2(bx + 0.5 * bw, at.y)), 0., pg.acc);
            }
            let (c, t0, is) = self.spread.together.cells[i];
            let k = if is { eased(now, t0, 0.32) } else { 1. - eased(now, t0, 0.2) };
            if now - t0 < 0.4 {
                ctx.request_repaint();
            }
            let at = pos2(at.x + lx, at.y);
            if k < 1. {
                on_way(p, "X", at, (lw, cap), (wn, cap * up), pg.th.ink(0.2 * (1. - k)));
            }
            if k > 0. {
                on_way(p, &c.to_string(), at, (lw, cap), (wn, cap * up * k), pg.th.ink(ink));
            }
            end = lx + wn;
            i += 1;
        }
    }

    // everyone in, in `at`: their colour, their name, what they do; past twelve (or names too long for blocks) narrow bars,
    // the names turned
    fn tg_people(&mut self, pg: &Pg, ctx: &egui::Context, at: Rect, slide: f32, host: bool, fresh: bool) {
        fn small<'a>(pg: &Pg, s: &'a str, col: Color32) -> Txt<'a> {
            Txt { size: (10.5 * pg.g.u).max(9.), ls: 0.06, ..pg.label(s, col) }.el("btn") // (no theme's shadow under them)
        }
        let (g, p, u, now) = (pg.g, &pg.p, pg.g.u, self.t);
        let tg = &self.people.tg;
        let started = if host { &tg.me } else { &tg.host };
        // (who, their name — yours as it's being typed —, whether it's you, whether they started it)
        let mut who: Vec<(String, String, bool, bool)> = tg.members.iter().map(|m| (m.id.clone(), if m.id == tg.me && !tg.name.trim().is_empty() { tg.name.clone() } else { m.name.clone() }, m.id == tg.me, m.id == *started)).collect();
        if who.is_empty() {
            who.push((tg.me.clone(), tg.name.clone(), true, host));
        }
        who.sort_by_key(|w| !w.2); // (you first: the block Start a session was)
        let seats = &mut self.spread.together.seats;
        seats.retain(|s| who.iter().any(|w| w.0 == s.0));
        let mut new = vec![fresh; who.len()];
        for (w, new) in who.iter().zip(&mut new) {
            if !seats.iter().any(|s| s.0 == w.0) {
                let free = (0..).find(|k| !seats.iter().any(|s| s.1 == *k)).unwrap_or(0);
                seats.push((w.0.clone(), free));
                *new = true;
            }
        }
        // (their colours, those near the mood's last: that's yours)
        let near = |c: Color32| [(c.r(), pg.field.r()), (c.g(), pg.field.g()), (c.b(), pg.field.b())].iter().map(|(a, b)| (*a as f32 - *b as f32).powi(2)).sum::<f32>() < 95f32.powi(2);
        let mut inks = INKS.map(ui::rgb);
        inks.sort_by_key(|c| near(*c));
        let does = |me: bool, did: bool| match (me, did) {
            (true, true) => "You | started it",
            (true, false) => "You",
            (false, true) => "Started it",
            _ => "Listening",
        };
        let names: Vec<String> = who.iter().map(|w| short(&w.1)).collect();
        let a: Vec<(f32, f32)> = names.iter().zip(&who).map(|(n, w)| (wide(n, 1.), small(pg, does(w.2, w.3), DARK).width(p))).collect();
        let (n, pad, under) = (who.len(), (20. * u).max(11.), (22. * u).max(12.));
        let (cap, mut put) = blocks(&a, at.width(), at.height(), (g.m, pad, (44. * u).max(26.), under));
        let bars = n > 12 || n > 6 && cap < 17.;
        let bw = (at.width() - g.m) / (n as f32 - 0.2);
        if bars {
            let left = |i: usize| if i == 0 { 0. } else { g.m + (i as f32 - 0.2) * bw };
            put = (0..n).map(|i| (0, left(i), left(i + 1) - left(i), 0.)).collect();
        }
        let rh = at.height() / (1 + put.last().map_or(0, |l| l.0)) as f32;
        // ("Listening" over everyone's name who is; a block too narrow for it: over nobody's)
        let roomy = (0..n).all(|i| who[i].2 || a[i].1 <= put[i].2 - if put[i].1 < 1. { g.m } else { pad } - 0.5 * pad);
        let says = css(ctx, egui::Id::unique("tg-listening"), roomy, 0.35, OUT);
        self.spread.together.tiles.clear();
        for (i, (id, name, me, did)) in who.iter().enumerate() {
            let (row, x, w, nw) = put[i];
            let key = egui::Id::unique(("tg-who", id.as_str()));
            // (everyone makes room for who comes, their block opening where it is)
            let go = |k: &str, to: f32, from: f32| {
                if new[i] {
                    ctx.data_mut(|d| d.insert_temp(key.with(k), (from, from, now - 1.)));
                }
                css_to(ctx, key.with(k), to, 0.35, OUT, now)
            };
            let top = row as f32 * rh;
            let (x, wn, y, hn, cn) = (go("x", x, x), go("w", w, if fresh || n == 1 { w } else { 0. }), go("y", top, top), go("h", rh, rh), go("c", cap, cap));
            if wn < 1. {
                continue;
            }
            let r = Rect::from_min_size(at.min + vec2(x + slide, y), vec2(wn + 0.7, hn));
            let seat = self.spread.together.seats.iter().find(|s| s.0 == *id).map_or(0, |s| s.1);
            let col = if *me { pg.field } else { inks[seat % inks.len()] };
            let ink = if *me { pg.on } else { reads(col, DARK, Color32::WHITE) };
            pg.fill(p, r, col, 1.);
            self.spread.together.tiles.push((r, col));
            let p = p.with_clip_rect(r.intersect(p.clip_rect()));
            // (what they just sent: how far it has risen, and how much of it there still is)
            let sent = if *me { "You" } else { name.as_str() };
            let sent = self.people.tg.floats.iter().rev().find(|f| f.1 == sent).map(|(e, _, t0, _)| (e, eased(now, *t0, 0.4), 1. - ((now - t0 - 2.) / 0.6).clamp(0., 1.) as f32));
            if bars {
                let say = format!("{}{}{}", name.trim(), if *me { " | you" } else { "" }, if *did { " | started it" } else { "" });
                let size = (0.62 * bw).clamp(11., 40. * u.max(0.6));
                let cx = r.right() - 0.5 * bw;
                let mut room = at.height() - 2. * under;
                if let Some((e, up, k)) = sent {
                    room -= bw;
                    txt(e, 0.8 * bw, Fam::Mono, fade(Color32::WHITE, up * k)).ls(0.).paint(&p, pos2(cx, r.top() + (1.3 - 0.6 * up) * bw), Align2::CENTER_CENTER);
                }
                let t = ital(&say, size, fade(ink, pg.k(i.min(8)))).max(room);
                p.add(egui::epaint::TextShape::new(pos2(cx - base(&t, &p) + 0.25 * size, r.bottom() - under), t.galley(&p), ink).with_angle(-std::f32::consts::FRAC_PI_2));
                continue;
            }
            let l = r.left() + if x < 1. { g.m } else { pad };
            on_way(&p, &names[i], pos2(l, r.bottom() - under), (nw, cap), (nw * wn / w, cn * pg.come(0.1, 0.5)), ink);
            let (sy, room) = (r.top() + (26. * u).max(15.), w - (l - r.left()) - 0.5 * pad);
            let mut t = small(pg, does(*me, *did), ink);
            if t.width(&p) > room {
                t.s = if *me { "You" } else { "Host" };
            }
            // (… risen from behind their name and standing on it; no room over the name: in the small line's place)
            let mut line = 1.;
            if let Some((e, up, k)) = sent {
                let top = r.bottom() - under - cn - 2.;
                let side = (0.72 * (top - sy)).min(0.7 * room).min(96. * u);
                let high = side > 44. * u.max(0.7);
                let (side, at) = if high { (side, pos2(l - 0.06 * side, top + (0.5 - up) * side)) } else { ((24. * u).max(17.), pos2(l - 2., sy + (1. - up) * 8.)) };
                txt(e, side, Fam::Mono, fade(Color32::WHITE, up * k)).ls(0.).paint(&p.with_clip_rect(Rect::from_min_max(r.min, pos2(r.right(), top))), at, Align2::LEFT_CENTER);
                line = if high { 1. } else { 1. - up * k };
            }
            t.col = fade(t.col, line * if *me || *did { 1. } else { says });
            pg.rise(&p, &t.max(room), pos2(l, sy), Align2::LEFT_CENTER, pg.k(2 + i.min(6)));
        }
    }

    // your own row of emojis, chosen: all there are, yours whole, a line in the mood's colour under each
    fn tg_picker(&mut self, ui: &mut egui::Ui, pg: &Pg, at: Rect, acts: &mut Vec<Act>) {
        let (p, u, mine) = (&pg.p, pg.g.u, self.tg_reacts());
        let head = (26. * u).max(18.);
        pg.rise(p, &pg.note("Tap to add | tap yours to take it out"), pos2(at.left(), at.top() + 0.42 * head), Align2::LEFT_CENTER, pg.k(1));
        let (cols, top) = (12, at.top() + head);
        let cell = vec2(at.width() / cols as f32, (at.bottom() - top) / PICK.len().div_ceil(cols) as f32);
        let size = (0.56 * cell.min_elem()).min(46. * u.max(0.7)).round();
        for (k, e) in PICK.iter().enumerate() {
            let r = Rect::from_min_size(pos2(at.left() + (k % cols) as f32 * cell.x, top + (k / cols) as f32 * cell.y), cell);
            let on = mine.iter().any(|m| m == e);
            let hr = ui::hit(ui, &format!("tg-pick-{k}"), r.shrink(1.), &format!("{e}{}", if on { ": take it out" } else { ": add it" }));
            let lit = css(ui.ctx(), hr.id.with("lit"), hr.hovered(), 0.2, EASE);
            let is = css(ui.ctx(), hr.id.with("on"), on, 0.35, OUT);
            let come = pg.k(1 + k / cols * 2);
            txt(e, size, Fam::Mono, fade(Color32::WHITE, come * (0.42 + 0.58 * is.max(lit)))).ls(0.).paint(p, r.center() - vec2(0., 0.06 * size + 3. * lit), Align2::CENTER_CENTER);
            let half = 0.42 * size * is * come;
            if half > 0.5 {
                p.hline(r.center().x - half..=r.center().x + half, r.center().y + 0.72 * size, Stroke::new((2.5 * u).max(2.), pg.acc));
            }
            if hr.clicked() {
                acts.push(Act::People(Do::TgEmoji(e.to_string())));
            }
        }
    }

    // the lines at the right: with no session your name, Join and Scan it; in one your name, another code, the link, the
    // reactions, Leave
    fn tg_rows(&mut self, ui: &mut egui::Ui, pg: &Pg, at: Rect, (on, host, joined, whole, picking): (bool, bool, bool, bool, bool), typed: &str, acts: &mut Vec<Act>) {
        let (p, ctx, th, u, now) = (&pg.p, ui.ctx().clone(), pg.th, pg.g.u, self.t);
        let say = |a: Do| Act::People(a);
        let names: &[&str] = if on { &["Your name", "Another code", "Copy", "React", "This session"] } else { &["Your name", "Have a code? Type it above", "Or"] };
        let rh = at.height() / names.len() as f32;
        let stacked = !on && rh >= 58.; // (its name over its words, when there's the room; else before them)
        let names: Vec<&str> = names.iter().map(|n| if stacked { n } else { n.split('?').next().unwrap_or(n) }).collect();
        let head = if stacked { (38. * u).max(24.) } else { 0. };
        let before = if stacked { 0. } else { names.iter().map(|n| pg.label(n, pg.acc).width(p)).fold(0., f32::max) + (28. * u).max(16.) };
        let join = Say { dim: !whole, ..Say::new("tg-join", "Join", whole) };
        let rows: [Vec<Say>; 5] = if !on {
            [vec![], vec![join], vec![Say::new("tg-scan", "Scan it", false)], vec![], vec![]]
        } else {
            [
                vec![],
                if self.spread.together.typing { vec![join, Say::new("tg-stay", "Stay here", false)] } else { vec![Say::new("tg-type", "Type it", false), Say::new("tg-scan", "Scan it", false)] },
                vec![Say::new("tg-link", "The link", false), Say::new("tg-copy", "The code", false)],
                vec![],
                vec![Say::new("tg-leave", if !joined { "Stop" } else if host { "End the session" } else { "Leave" }, false)],
            ]
        };
        let (x, w, lh) = (at.left() + before, at.width() - before, rh - head);
        let asks = !on || self.spread.together.typing; // (whether it's a code's row)
        let size = rows.iter().fold((0.68 * lh).min((58. * u).max(30.)), |s, r| fit(p, r, w, s, 1, 12.));
        for (i, (name, words)) in names.iter().zip(&rows).enumerate() {
            let y = at.top() + i as f32 * rh;
            let k = pg.k(2 + i);
            let w1 = if i == 1 { before } else { at.width() }; // (under your name its own line, in the mood's colour, is there)
            if w1 > 0. {
                p.hline(at.left()..=at.left() + w1 * k, y, Stroke::new(1., th.ink(0.16)));
            }
            pg.rise(p, &pg.label(name, pg.acc), pos2(at.left(), if stacked { y + 0.62 * head } else { y + 0.5 * rh }), Align2::LEFT_CENTER, k);
            let mut line = Rect::from_min_max(pos2(x, y + head), pos2(at.right(), y + rh));
            if i == 0 {
                line.max.y -= 1.; // (its own line where the next one's would be)
                let name = &mut self.people.tg.name;
                let size = size.min((0.98 * w / ems(p, name, false).max(0.1) / 2.).floor() * 2.); // (a long one smaller, so all of it shows)
                let mut fp = p.clone();
                fp.multiply_opacity(k);
                let re = ui.scope(|ui| { ui.multiply_opacity(k); field(ui, &Pg { p: fp, ..*pg }, egui::Id::unique("tg-name"), name, line, size, "Your name", p.clip_rect()) }).inner;
                if name.chars().count() > 30 {
                    *name = name.chars().take(30).collect();
                }
                if ctx.memory(|m| m.has_focus(re.id)) {
                    ui::keys_note(&ctx, &re, "Your name");
                }
                if re.lost_focus() {
                    acts.push(say(Do::TgName(name.clone())));
                }
                continue;
            }
            if on && i == 3 {
                self.tg_react_row(ui, pg, line, (joined, picking), k, acts);
                continue;
            }
            let got = run(ui, pg, p, name, words, line.min, w, size, lh, if whole && asks && i == 1 { pg.acc } else { th.ink }, 2 + i, p.clip_rect(), now);
            for (r, it) in got.iter().zip(words) {
                if !r.as_ref().is_some_and(|r| r.clicked()) {
                    continue;
                }
                match it.id.as_str() {
                    "tg-join" => {
                        self.spread.together.typing &= !whole;
                        acts.push(say(Do::TgJoin(typed.to_string())));
                    }
                    "tg-type" => {
                        self.spread.together.typing = true;
                        self.people.tg.code_in.clear();
                    }
                    "tg-stay" => self.spread.together.typing = false,
                    "tg-scan" => acts.push(say(Do::TgScan)),
                    "tg-link" => acts.push(say(Do::TgLink)),
                    "tg-copy" => acts.push(say(Do::TgCopy)),
                    _ => acts.push(say(Do::TgLeave)),
                }
            }
        }
    }

    // your own row of emojis: a press sends one; more than fit go round (swipe.rs); + chooses them. Faint, and pressed for
    // nothing, till the session's there
    fn tg_react_row(&mut self, ui: &mut egui::Ui, pg: &Pg, at: Rect, (joined, picking): (bool, bool), k: f32, acts: &mut Vec<Act>) {
        let k = k * css_to(ui.ctx(), egui::Id::unique("tg-reacts-k"), if joined { 1. } else { 0.28 }, 0.35, OUT, self.t);
        let (p, mine, cy) = (&pg.p, self.tg_reacts(), at.center().y);
        let n = mine.len();
        let step = (0.94 * at.height()).clamp(27., 58. * pg.g.u.max(0.8));
        let room = Rect::from_min_max(at.min - vec2(0.2 * step, 0.), pos2(at.right() - 34., at.bottom()));
        let step = step.min((room.width() / n as f32).max(0.66 * step)); // (a little closer when that shows them all)
        let size = (0.6 * step).round();
        let slots = ((room.width() / step).floor() as usize).max(1);
        let round = joined && n > slots;
        let pos = if round { crate::swipe::pager(ui, p, "tg-reacts", room, None, &mine, step, false, true, None, self.t).pos } else { 0. };
        for (j, e) in mine.iter().enumerate() {
            let d = if round { (j as f32 - pos).rem_euclid(n as f32) } else { j as f32 };
            for (lap, d) in [d, d - n as f32].into_iter().enumerate().take(if round { 2 } else { 1 }) {
                let c = pos2(room.left() + (d + 0.5) * step, cy);
                let seen = if n > slots { ((c.x - room.left()) / (0.5 * step)).clamp(0., 1.) * ((room.right() - c.x) / (0.5 * step)).clamp(0., 1.) } else { 1. };
                if seen <= 0. || d < -1. {
                    continue;
                }
                let mut lit = 0.;
                if joined {
                    let hr = ui::hit(ui, &format!("tg-react-{j}{}", if lap > 0 { "-round" } else { "" }), Rect::from_center_size(c, vec2(step, at.height())), e);
                    lit = css(ui.ctx(), hr.id.with("lit"), hr.hovered(), 0.2, OUT);
                    if hr.clicked() {
                        acts.push(Act::People(Do::TgReact(j)));
                    }
                }
                txt(e, size, Fam::Mono, fade(Color32::WHITE, seen * k)).ls(0.).paint(p, c - vec2(0., 0.06 * size + 0.16 * size * lit), Align2::CENTER_CENTER);
            }
        }
        if !joined {
            return;
        }
        let (icon, name, col) = if picking { (&icons::CHECK, "Done choosing emojis", pg.acc) } else { (&icons::PLUS, "Choose your emojis", pg.th.ink) };
        let x = (room.left() + (n as f32 + 0.35) * step).min(at.right() - 9.); // (after the last of them)
        if self.spread_tool(ui, p, "tg-react-edit", icon, pos2(x, cy), (22. * pg.g.u).max(17.), 0.8 * k, col, name, Sense::click()).clicked() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("tg-picking"), !picking));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the keys fill the code's nine places and no more, a code or a link pasted is it, and what isn't a letter stays the app's
    #[test]
    fn the_code_is_typed_or_pasted() {
        let key = |key: Key, modifiers: egui::Modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let (none, ctrl) = (egui::Modifiers::NONE, egui::Modifiers::CTRL);
        let mut code = "abc-d".to_string();
        let mut e = vec![key(Key::M, none), Event::Text("m".into()), key(Key::Space, none), Event::Text(" ".into()), key(Key::V, ctrl), key(Key::Num7, none), Event::Text("7".into())];
        assert!(!take(&mut e, &mut code) && code == "ABCDM7");
        assert_eq!(e, vec![key(Key::Space, none), Event::Text(" ".into()), key(Key::V, ctrl)]);
        assert!(take(&mut vec![key(Key::Backspace, none), Event::Text("ghjkmnp".into()), key(Key::Enter, none)], &mut code) && code == "ABCDMGHJK");
        for (paste, is) in [("abc-def-ghj", "ABCDEFGHJ"), ("Come in: https://volodya-rua.github.io/NetherFlow/p/#t.MNPQRSTUV", "MNPQRSTUV"), ("https://example.com/a", "MNPQRSTUV")] {
            take(&mut vec![Event::Paste(paste.into())], &mut code);
            assert_eq!(code, is);
        }
        let names = [("Ottilie", "Ottilie"), ("Bartholomew Christopher James", "Bartholomew"), ("Anna-Maria von der Leine", "Anna-Maria von"), ("Aaaaaaaaaaaaaaaaaaaa", "Aaaaaaaaaaaaaaa…")];
        assert!(names.iter().all(|n| short(n.0) == n.1));
    }

    // everyone's blocks fill their rows, the names as high as each other and in their blocks, one row to six people
    #[test]
    fn everyone_has_a_block() {
        for n in 1..=12usize {
            let a: Vec<(f32, f32)> = (0..n).map(|i| ([2.9, 1.7, 5.2, 0.6][i % 4], 72.)).collect();
            let (cap, put) = blocks(&a, 960., 371., (56., 20., 44., 22.));
            let rows = 1 + put[n - 1].0;
            assert!(rows == if n > 6 { 2 } else { 1 } && cap > 30. && cap <= 0.66 * 371. / rows as f32, "{n}: {cap} {rows}");
            for r in 0..rows {
                let mut end = 0.;
                for (p, a) in put.iter().zip(&a).filter(|p| p.0 .0 == r) {
                    let edges = if end == 0. { 76. } else { 40. };
                    assert!((p.1 - end).abs() < 0.1 && p.3 <= p.2 - edges + 0.1 && p.3 >= a.0 * cap / 1.36 && p.3 <= a.0 * cap / 0.89, "{n}: {p:?} {a:?} {cap}");
                    end += p.2;
                }
                assert!((end - 960.).abs() < 0.5, "{n}: {end}");
            }
        }
    }
}
