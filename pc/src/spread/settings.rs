// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Settings (and Customize, its fourth way) as a page: at the left, on a field of the mood's colour, its pages as one run
//! of words, broken by the open one, which stands in it as the poster word; at the right that page's rows, each under a
//! line, as large as the page has room for. Typed in the find line, the words typed are the poster word, and what they
//! find fills the page. The pages of the lyrics keep the line being sung on them, moving as it's set there.
use super::*;
use crate::settings::{self as set, Kind, Row};
use crate::{pfind, swipe, Act};
use egui::Sense;

/// A poster word's lines as they stand: each one's words, its left on its foot, its width, its capitals' height.
type Block = Vec<(String, Pos2, f32, f32)>;

#[derive(Default)]
pub struct State {
    seen: u64, // (the pass it was drawn in last)
    id: &'static str,
    open: String, // (the page open — or the words typed —, and since when)
    since: f64,
    find: bool,
    word: Block, // (the word standing, the one before it sinking)
    was: Block,
    glide: Option<(f32, f32, f64)>, // (the rows on their way to a place: from, to, since)
    laid: (u64, f32, Vec<Put>, f32), // (the rows as put on the page: for what, their words' size, how high they are)
}

/// The pages with the line being sung over their rows, by their names (Settings', Customize's).
const SUNG: &[&str] = &["Lyrics", "Lyric extras", "Fonts"];

/// How long the rows take to scroll to one of them.
const GLIDE: f32 = 0.45;

fn is_face(l: &str) -> bool {
    l == "Lyrics font" || l == "Overlay font"
}

// a run's words, each so many ems wide, in `w`: each one's line and left, how many lines, whether the last is a word alone
fn flow(ems: &[f32], w: f32, size: f32) -> (Vec<(usize, f32)>, usize, bool) {
    let (mut out, mut line, mut x, mut on) = (Vec::with_capacity(ems.len()), 0, 0., 0);
    for e in ems {
        if x > 0. && x + e * size > w {
            (line, x, on) = (line + 1, 0., 0);
        }
        out.push((line, x));
        x += (e + BAR.0 + BAR.1) * size;
        on += 1;
    }
    let n = if ems.is_empty() { 0 } else { line + 1 };
    (out, n, n > 1 && on == 1)
}

/// The pages as one run, `w` wide and `room` high, broken by the open one (`open`; none: the word first, all of them under
/// it), which stands there as `word`, a poster word with all the height they leave: the run as large as leaves the word its
/// own (a little smaller where that saves its last line from a word alone), its line, each page's left and line's top, and
/// the word's lines.
struct Index {
    size: f32,
    lh: f32,
    put: Vec<Option<Pos2>>,
    word: Block,
}
#[allow(clippy::too_many_arguments)]
fn index(p: &Painter, names: &[&str], open: Option<usize>, word: &str, at: Pos2, w: f32, room: f32, u: f32) -> Index {
    let wide: Vec<f32> = names.iter().map(|n| ems(p, n, false)).collect();
    let cut = open.unwrap_or(0);
    let rest = (cut + usize::from(open.is_some())).min(wide.len());
    let (over, under) = ((16. * u).max(9.), (30. * u).max(16.));
    let wants = (1.16 * nat(word, w)).min(0.62 * room);
    let step = (2. * u).max(1.);
    // (this large: a line's height, the lines over the word and under it, what they leave it, a word alone at the end)
    let try_ = |size: f32| {
        let lh = (1.13 * size).max(size + 4.);
        let ((_, na, _), (_, nb, alone)) = (flow(&wide[..cut], w, size), flow(&wide[rest..], w, size));
        (lh, na, nb, room - (na + nb) as f32 * lh - if na > 0 { over } else { 0. } - if nb > 0 { under } else { 0. }, alone)
    };
    let mut size = (84. * u).max(27.);
    while size > 19. && try_(size).3 < wants {
        size -= step;
    }
    size = (0..).map(|k| size - k as f32 * step).take_while(|s| *s > 0.76 * size).find(|s| !try_(*s).4).unwrap_or(size);
    let (mut lh, na, nb, left, _) = try_(size);
    // (its words broken into lines that fill the height, drawn up by three fifths at most; what's left even so opens the
    // run's lines a little)
    let (lines, gap) = wood(word, w, left.max(20.), left.max(20.));
    let gaps = gap * lines.len().saturating_sub(1) as f32;
    let sum: f32 = lines.iter().map(|l| l.1).sum();
    let k = ((left - gaps) / sum.max(1.)).clamp(1., 1.6);
    lh += ((left - gaps - sum * k) / (na + nb).max(1) as f32).clamp(0., 0.18 * size);
    let mut y = at.y + na as f32 * lh + if na > 0 { over } else { 0. };
    let mut block = Block::new();
    for (s, cap, wl) in lines {
        y += cap * k;
        block.push((s, pos2(at.x, y), wl, cap * k));
        y += gap;
    }
    let foot = block.last().map_or(y, |l| l.1.y) + under;
    let line = |words: &[f32], top: f32| flow(words, w, size).0.into_iter().map(|(l, x)| Some(pos2(at.x + x, top + l as f32 * lh))).collect::<Vec<_>>();
    let mut put = line(&wide[..cut], at.y);
    if open.is_some() {
        put.push(None);
    }
    put.extend(line(&wide[rest..], foot));
    Index { size, lh, put, word: block }
}

// a row's choices as a run (its presses as the cards have them); `lift`: a word of an order held, its place left faint
fn words<'a>(r: &'a Row, lift: Option<&str>) -> Vec<Say<'a>> {
    match r.kind {
        Kind::Seg(ns) | Kind::Ticks(ns) | Kind::Order(ns) => ns
            .iter()
            .map(|n| {
                let on = match r.kind {
                    Kind::Ticks(_) => r.cur.split(" | ").any(|t| t == *n),
                    Kind::Order(_) => false,
                    _ => r.cur == *n,
                };
                Say { dim: !(on || r.live && !r.soon.contains(n)) || lift == Some(*n), ..Say::new(format!("set-{}-{n}", r.label), n, on) }
            })
            .collect(),
        Kind::Pill(w) => vec![Say { dim: !r.live, ..Say::new(format!("set-{}", r.label), w, false) }],
        _ => Vec::new(),
    }
}

/// The fonts' rows: where each name goes in its own face, from the row's left and its first line's top; how high they are;
/// and how many of the faces are open yet. (Measured at one size, as `ems`.)
fn faces(p: &Painter, names: &[&'static str], w: f32, size: f32) -> (Vec<Rect>, f32, usize) {
    const AT: f32 = 32.;
    let (gap, lh) = (0.95 * size, 1.62 * size);
    let (mut out, mut x, mut y, mut open) = (Vec::with_capacity(names.len()), 0., 0., 0);
    for n in names {
        let g = crate::fonts::face(p, n, AT, Color32::PLACEHOLDER);
        open += usize::from(g.is_some());
        let ww = g.map_or_else(|| ital(n, 1.2 * AT, Color32::WHITE).width(p), |g| g.size().x) * size / AT;
        if x > 0. && x + ww > w {
            (x, y) = (0., y + lh);
        }
        out.push(Rect::from_min_size(pos2(x, y), vec2(ww, lh)));
        x += ww + gap;
    }
    (out, y + lh, open)
}

/// Where a row stands on its page: its place from the rows' top, `w` wide and `h` high.
#[derive(Clone, Copy, Debug)]
struct Put {
    row: usize,
    at: Pos2,
    w: f32,
    h: f32,
}

/// The rows put beside one another: those that ask for it on a line of their own, the others up to `across` to a line, one
/// left alone as wide as the page; each line as high as the highest on it. `high(row, width)`: how high it is that wide,
/// `alone(row, width)`: whether it wants the line to itself. `spare` (the page's height, the most a line takes of it): a
/// page with room left spreads its lines over it.
fn arrange(n: usize, across: usize, w: f32, gap: f32, high: impl Fn(usize, f32) -> f32, alone: impl Fn(usize, f32) -> bool, spare: Option<(f32, f32)>) -> (Vec<Put>, f32) {
    let of = |k: usize| (w - gap * (k as f32 - 1.)) / k as f32;
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut open = false; // (the last line takes more)
    for i in 0..n {
        let own = across < 2 || alone(i, of(across));
        match lines.last_mut().filter(|l| !own && open && l.len() < across) {
            Some(l) => l.push(i),
            None => lines.push(vec![i]),
        }
        open = !own;
    }
    let hs: Vec<f32> = lines.iter().map(|l| l.iter().map(|&i| high(i, of(l.len()))).fold(0., f32::max)).collect();
    let all: f32 = hs.iter().sum();
    let more = spare.map_or(0., |(room, most)| ((room - all) / lines.len().max(1) as f32).clamp(0., most));
    let (mut out, mut y) = (Vec::with_capacity(n), 0.);
    for (l, h) in lines.iter().zip(&hs) {
        let cw = of(l.len());
        for (j, &row) in l.iter().enumerate() {
            out.push(Put { row, at: pos2(j as f32 * (cw + gap), y), w: cw, h: h + more });
        }
        y += h + more;
    }
    (out, y)
}

impl App {
    // Settings' rows (Customize's) by their pages; or what the words typed find, the best first, and what each is in
    #[allow(clippy::type_complexity)]
    fn settings_pages(&self, cz: bool, words: &str) -> (Vec<Row>, Vec<(String, Vec<usize>)>, HashMap<usize, &'static str>) {
        let mut on: HashMap<&'static str, &'static str> = HashMap::new(); // (Customize: each row's page)
        let mut rows: Vec<Row> = if cz {
            self.setpanel_custom(self.custom_pages()).into_iter().map(|(g, r)| { on.insert(r.label, g); r }).collect()
        } else {
            self.themes_rows(if words.is_empty() { self.setting_rows() } else { self.search_rows() }, false)
        };
        self.knobs_take(&mut rows);
        if words.is_empty() {
            let pages = if cz {
                let mut out: Vec<(String, Vec<usize>)> = Vec::new();
                for (i, r) in rows.iter().enumerate() {
                    let g = on.get(r.label).copied().unwrap_or(crate::knobs::START);
                    match out.iter_mut().find(|p| p.0 == g) {
                        Some(p) => p.1.push(i),
                        None => out.push((g.into(), vec![i])),
                    }
                }
                out
            } else {
                // (its first two rows — Classic | Advanced | Yours, and Customize — stand over its pages already)
                let here = |r: &&Row| self.set_mode() == set::YOURS || !["Settings", crate::knobs::ROW].contains(&r.label);
                let i = |r: &Row| rows.iter().position(|x| std::ptr::eq(x, r)).unwrap_or(0);
                set::joined(self.set_sections(&rows)).into_iter().map(|(g, rs)| (g.to_string(), rs.into_iter().filter(here).map(i).collect::<Vec<_>>())).filter(|p| !p.1.is_empty()).collect()
            };
            return (rows, pages, HashMap::new());
        }
        set::narrow(&mut rows, words);
        let hit: Vec<(usize, &'static str)> = if cz {
            let mut v: Vec<(u32, usize, &'static str)> = rows.iter().enumerate().filter_map(|(i, r)| { let g = on.get(r.label).copied()?; Some((pfind::score(r.label, &set::hay(r, g), &r.note, words)?, i, g)) }).collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.0));
            v.into_iter().map(|x| (x.1, x.2)).collect()
        } else {
            set::found(&rows, words)
        };
        let sect: HashMap<usize, &'static str> = hit.iter().copied().collect();
        (rows, vec![("Found".into(), hit.into_iter().map(|x| x.0).collect())], sect)
    }

    pub(super) fn spread_settings(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>, room: &mut u32) {
        let (g, th, ctx, u, now, cz) = (pg.g, pg.th, c.ctx.clone(), pg.g.u, self.t, self.custom);
        let id = if cz { "customize" } else { "settings" };
        let pass = ctx.cumulative_pass_nr();
        let opened = self.spread.settings.seen + 1 < pass;
        if opened || self.spread.settings.id != id {
            let word = if opened { Block::new() } else { std::mem::take(&mut self.spread.settings.word) };
            self.spread.settings = State { id, word, ..Default::default() };
        }
        self.spread.settings.seen = pass;
        self.news_wheel(&ctx);
        let (typed, _) = pfind::begin_keep(&ctx, "settings", self.knob(set::FIND_ROW) == "Keeps it");
        let find = !typed.is_empty();
        let (rows, pages, sect) = self.settings_pages(cz, &typed);
        let best = pages.first().and_then(|p| p.1.first()).copied().filter(|_| find);
        pfind::found(&ctx, "settings", if find { pages[0].1.len() } else { rows.len() });
        let long = !find && self.knob(set::LIST_ROW) == "One long list";

        // ---------- which page is open: a word pressed, ← →, the wheel over them, one wanted (found, "page:", Update's) ----------
        let names: Vec<String> = pages.iter().map(|p| p.0.clone()).collect();
        let n = names.len().max(1);
        let edge = (0.355 * g.w).clamp(400., 820.).round(); // (where the field ends)
        let field = Rect::from_min_max(pos2(0., g.t), pos2(edge, g.b));
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let mut open = 0;
        let mut bring: Option<&'static str> = None; // (a row to scroll to; the long list: a page's first)
        if !find {
            self.setpanel_opens(&ctx, id, &names);
            open = swipe::at(&ctx, id).min(n - 1);
            let was = &self.spread.settings.open;
            if let Some(i) = names.iter().position(|x| x == was).filter(|_| names[open] != *was && !opened && swipe::count(&ctx, id) != n) {
                open = i; // (pages came or went: still the one it was on)
            }
            let by = swipe::turned(&ctx, pointer.is_some_and(|a| field.contains(a)));
            let mut to = (by != 0).then(|| (open as i32 + by).rem_euclid(n as i32) as usize);
            if let Some(w) = swipe::wanted().or_else(|| (!cz && self.update_into_view("Update")).then(|| "Update".into())) {
                let has = |i: &usize, choice: bool| rows[*i].label == w || choice && matches!(rows[*i].kind, Kind::Seg(ns) if ns.contains(&w.as_str()));
                let of = |choice: bool| pages.iter().enumerate().find_map(|(k, p)| Some((k, rows[*p.1.iter().find(|i| has(i, choice))?].label)));
                to = names.iter().position(|x| *x == w).or(to);
                if to.is_none() || names.iter().all(|x| *x != w) {
                    if let Some((k, l)) = of(false).or_else(|| of(true)) {
                        (to, bring) = (Some(k), Some(l));
                    }
                }
            }
            if let Some(k) = to {
                open = k;
                if long && bring.is_none() {
                    bring = pages[k].1.first().map(|i| rows[*i].label);
                }
            }
            swipe::keep(&ctx, id, open, n);
        }

        // ---------- the field: Settings' ways, its pages, the open one's word ----------
        let come = pg.come(0., 0.55);
        let fr = field.translate(vec2(-(1. - come) * edge, 0.));
        pg.fill(&pg.p, fr, pg.field, 1.);
        let pf = pg.p.with_clip_rect(fr.intersect(pg.p.clip_rect()));
        let (x0, iw) = (g.m, edge - g.m - (44. * u).max(26.));
        let mode = if cz { crate::knobs::ROW } else { self.set_mode() };
        let ways: Vec<Say> = ["Classic", "Advanced", set::YOURS, crate::knobs::ROW].iter().map(|m| Say::new(format!("set-way-{m}"), m, *m == mode)).collect();
        let ws = fit(&pf, &ways, iw, (30. * u).max(19.), 1, 13.);
        let got = run(ui, pg, &pf, "set-ways", &ways, pos2(x0, g.slug - 0.6 * ws), iw + ws, ws, 1.2 * ws, pg.on, 0, field, now);
        for (w, _) in ways.iter().zip(&got).filter(|(_, r)| r.as_ref().is_some_and(|r| r.clicked())) {
            pfind::esc(&ctx, Some(Panel::Settings));
            if w.say == crate::knobs::ROW {
                acts.push(Act::Set(crate::knobs::ROW, "Open".into()));
            } else {
                self.custom = false;
                acts.push(Act::Set("Settings", w.say.to_string()));
            }
        }
        // (the words typed found something: where, each a word to press)
        let mut within: Vec<&'static str> = Vec::new();
        for s in pages.iter().filter(|_| find).flat_map(|p| p.1.iter()).filter_map(|i| sect.get(i)) {
            if !within.contains(s) {
                within.push(s);
            }
        }
        let said: Vec<String> = within.iter().map(|g| g.replace(" | ", ", ")).collect();
        let list: Vec<&str> = if find { said.iter().map(String::as_str).collect() } else { names.iter().map(String::as_str).collect() };
        let top = g.slug + (40. * u).max(24.);
        let word = if find { typed.clone() } else { names.get(open).cloned().unwrap_or_default() };
        let ix = index(&pf, &list, (!find).then_some(open), &word, pos2(x0, top), iw, g.b - top - (28. * u).max(16.), u);
        let st = &mut self.spread.settings;
        if st.open != word {
            let typing = find && st.find; // (a letter more or less: there at once)
            (st.since, st.was, st.glide) = (if opened || typing { now - 9. } else { now }, std::mem::take(&mut st.word), st.glide.filter(|_| long)); // (the long list: only its word changes, the glide to a page pressed goes on)
            st.open = word.clone();
            if !long {
                self.scroll = 0.;
            }
        }
        (st.word, st.find) = (ix.word.clone(), find);
        let since = (now - st.since) as f32;
        let (sink, grow) = if crate::cursor::motion() { ((since / 0.16).clamp(0., 1.), bez(OUT, ((since - 0.12) / 0.4).clamp(0., 1.))) } else { (1., 1.) };
        if grow < 1. {
            ctx.request_repaint();
        }
        for (k, block) in [(1. - sink * sink, &st.was), (grow * pg.come(0.1, 0.5), &ix.word)] {
            for (s, at, w, cap) in block {
                poster(&pf, s, *at, *w, *cap, pg.on, k);
            }
        }
        let over = |r: Rect| ix.word.iter().any(|(_, at, w, cap)| r.intersects(Rect::from_min_max(pos2(at.x, at.y - cap), pos2(at.x + w, at.y)).shrink(2.)));
        let mut go = None;
        for (i, name) in list.iter().enumerate() {
            let Some(at) = ix.put[i] else { continue };
            let wid = egui::Id::unique(("set-index", id, *name));
            let (x, y) = (css_to(&ctx, wid.with("x"), at.x, 0.35, OUT, now), css_to(&ctx, wid.with("y"), at.y, 0.35, OUT, now));
            let k = css_to(&ctx, wid.with("s"), ix.size, 0.35, OUT, now) / ix.size;
            let t = ital(name, ix.size, pg.on);
            let r = Rect::from_min_size(pos2(x, y), vec2(t.width(&pf) * k, ix.lh));
            let hr = ui::hit(ui, &format!("set-page-{name}"), r.expand2(vec2(0.2 * ix.size, 0.)).intersect(field), name);
            let lit = css(&ctx, wid.with("lit"), hr.hovered(), 0.2, EASE);
            let up = pg.k(1 + i / 3);
            // (on its way past the word: gone while it's over it, never a word across another)
            let seen = css(&ctx, wid.with("seen"), !over(r.shrink2(vec2(0., 0.2 * ix.lh))), 0.12, EASE);
            let foot = pos2(x, y + 0.5 * ix.lh + 0.3 * ix.size + (1. - up) * 1.1 * ix.size);
            let line = Rect::from_min_max(pos2(fr.left(), r.top() - 0.2 * ix.lh), pos2(fr.right(), r.bottom() + 0.1 * ix.lh));
            let pl = pf.with_clip_rect(line.intersect(pf.clip_rect()));
            sized(ui, &pl, &Txt { col: fade(pg.on, (0.8 + 0.2 * lit) * seen), ..t }, foot, k);
            if ix.put.get(i + 1).copied().flatten().is_some_and(|b| b.y == at.y) {
                let (bx, cy) = (r.right() + BAR.0 * ix.size, foot.y - 0.2 * ix.size);
                pl.vline(bx, cy - 0.25 * ix.size..=cy + 0.25 * ix.size, Stroke::new((1.5 * u).max(1.), fade(pg.on, 0.45 * up * seen)));
            }
            if hr.clicked() {
                go = Some(i);
            }
        }
        if let Some(i) = go {
            if find {
                if let Some(l) = pages[0].1.iter().find(|r| sect.get(r) == Some(&within[i])).map(|r| rows[*r].label) {
                    self.open_found(&ctx, acts, l); // (the best one found there)
                }
            } else {
                swipe::keep(&ctx, id, i, n);
                bring = pages[i].1.first().filter(|_| long).map(|r| rows[*r].label);
            }
        }

        // ---------- the rows' side: the find line, Close, the line being sung ----------
        let x = edge + (64. * u).max(34.);
        let w = g.r - x;
        let line = Rect::from_min_max(pos2(x, g.slug - 17.), pos2(x + (0.5 * w - 20. * u).max(230.), g.slug + 19.));
        let enter = pfind::line(ui, &pg.p, &th, &mut self.icons, "settings", line, None, if cz { "Find a choice" } else { "Find a setting" }, pg.k(1));
        if let (true, Some(i)) = (enter, best) {
            self.open_found(&ctx, acts, rows[i].label);
        }
        self.spread_close(ui, pg, th.ink);
        let head = g.slug + (56. * u).max(32.);
        let mut view = Rect::from_min_max(pos2(x - 12., head), pos2(g.w, g.b));
        // (the rows come in with the page, and afresh with each one opened; the long list's only scroll by)
        let pr = Pg { age: if long { pg.age } else { pg.age.min(since) }, ..pg.clone() };
        if g.s >= 460. && !find && !long && SUNG.contains(&word.as_str()) {
            let h = (0.2 * g.s).clamp(92., 190.);
            if self.lyrics_band(ui, c, acts, room, Rect::from_min_size(pos2(x, head), vec2(w, h)), pr.come(0.1, 0.5)) {
                view.min.y += h + (14. * u).max(8.);
            }
        }

        // ---------- the rows on show (a page's; the long list's, every page's under its name), put on the page ----------
        let notes = self.knob(set::NOTES_ROW);
        let (shown, tips) = (notes == "Shown", notes == "Only for the row you point at");
        let (mut show, mut heads): (Vec<usize>, HashMap<usize, &str>) = (Vec::new(), HashMap::new());
        for (k, p) in pages.iter().enumerate().filter(|(k, _)| long || *k == open) {
            if long {
                heads.insert(show.len(), names[k].as_str());
            }
            show.extend(&p.1);
        }
        let air = 2. * self.row_gap() * u.max(0.8);
        let (name_y, body_y, pad) = ((26. * u).max(18.), (48. * u).max(33.), (30. * u).max(18.) + air);
        let head_h = (92. * u).max(60.);
        let lead = |size: f32| (1.15 * size).max(size + 5.);
        let area = view.height() - (10. * u).max(6.);
        let news = crate::about::news::high(view.height()); // (Update's box: what's new)
        let faced: usize = show.iter().map(|&i| match rows[i].kind { Kind::Seg(ns) if is_face(rows[i].label) => faces(&pg.p, ns, w, 32.).2, _ => 0 }).sum();
        let mut key = std::collections::hash_map::DefaultHasher::new();
        (id, w.to_bits(), area.to_bits(), news.to_bits(), shown, long, find, faced, air.to_bits(), crate::themes::on_at()).hash(&mut key);
        for &i in &show {
            let r = &rows[i];
            (r.label, &r.cur, &r.note, r.live).hash(&mut key);
            if let Kind::Seg(ns) | Kind::Ticks(ns) | Kind::Order(ns) = r.kind {
                ns.hash(&mut key);
            }
        }
        let key = key.finish();
        if self.spread.settings.laid.0 != key {
            // (its note at the name's right where both fit, else under the choices)
            let under = |i: usize, w: f32| {
                let r = &rows[i];
                let names = pg.label(r.label, th.ink).width(&pg.p) + sect.get(&i).map_or(0., |s| pg.label(s, th.ink).width(&pg.p) + 22.);
                shown && !r.note.is_empty() && names + 28. + pg.note(&r.note).width(&pg.p) >= w
            };
            let note = |i: usize, w: f32| if under(i, w) { pg.note(&rows[i].note).lh((17. * u).max(14.5)).wrap(w).galley(&pg.p).size().y + (6. * u).max(4.) } else { 0. };
            let body = |r: &Row, w: f32, size: f32| match r.kind {
                Kind::Slide(..) => 1.32 * size.max(38.),
                Kind::Step(..) => lead(size),
                Kind::Seg(ns) if is_face(r.label) => faces(&pg.p, ns, w, 0.56 * size).1,
                _ => lines(&pg.p, &words(r, None), w, size) as f32 * lead(size) + if r.label == "Update" { news } else { 0. },
            };
            let widest = |r: &Row| words(r, None).iter().map(|s| ems(&pg.p, s.say, s.on)).fold(0., f32::max);
            let most = if w < 520. { 1 } else if w > 1500. || show.len() > 6 && w > 1000. { 3 } else { 2 };
            let lay_out = |size: f32, across: usize, spare: bool| {
                let high = |k: usize, w: f32| heads.get(&k).map_or(0., |_| head_h) + body_y + body(&rows[show[k]], w, size) + note(show[k], w) + pad;
                let alone = |k: usize, w: f32| {
                    let r = &rows[show[k]];
                    let many = matches!(r.kind, Kind::Seg(ns) | Kind::Ticks(ns) | Kind::Order(ns) if ns.len() > 6) || is_face(r.label);
                    heads.contains_key(&k) || many || widest(r) * size > w || lines(&pg.p, &words(r, None), w, size) > 2
                };
                arrange(show.len(), across, w, (56. * u).max(28.), high, alone, spare.then_some((area, 200. * u)))
            };
            // (as large as the page's rows have room for, as few beside one another; more than fit even so: a size to read, and
            // they scroll)
            let sizes = [124., 104., 88., 78., 68., 62., 56., 51., 46., 42., 38., 34., 31.].map(|s| (s * u).max(23.));
            let mut tried = sizes.into_iter().filter(|_| !long && !find).flat_map(|s| (1..=most).map(move |k| (s, k)));
            let fits = tried.find(|(s, k)| {
                let (put, tall) = lay_out(*s, *k, false);
                tall <= area && put.iter().all(|b| widest(&rows[show[b.row]]) * s <= b.w)
            });
            let (size, across) = fits.unwrap_or(((46. * u).max(23.), most.min(2)));
            let (put, tall) = lay_out(size, across, !long && !find);
            self.spread.settings.laid = (key, size, put, tall);
        }
        let (_, size, put, tall) = self.spread.settings.laid.clone();

        // ---------- scrolled: the wheel, a row wanted, the keys ----------
        let most = (tall - area).max(0.);
        if pointer.is_some_and(|a| a.x > edge && a.y > g.t && a.y < g.b) {
            let d = ctx.input(|i| i.smooth_scroll_delta.y);
            if d != 0. {
                self.scroll -= d;
                self.spread.settings.glide = None;
            }
        }
        if let Some(b) = bring.and_then(|l| put.iter().find(|b| rows[show[b.row]].label == l)) {
            let r = Rect::from_min_size(pos2(x, view.top() + b.at.y - self.scroll), vec2(w, b.h));
            let to = if long { b.at.y } else { self.scroll + ui::into_view(r, view) };
            self.spread.settings.glide = Some((self.scroll, to.clamp(0., most), now));
        }
        if let Some((a, b, t0)) = self.spread.settings.glide {
            let k = if crate::cursor::motion() { ((now - t0) as f32 / GLIDE).clamp(0., 1.) } else { 1. };
            self.scroll = a + (b - a) * bez(OUT, k);
            if k >= 1. {
                self.spread.settings.glide = None;
            }
            ctx.request_repaint();
        }
        self.scroll = self.scroll.clamp(0., most);
        // (the long list: the word at the left is the page at the rows' top)
        if long && self.spread.settings.glide.is_none() && bring.is_none() {
            let k = put.iter().filter(|b| b.at.y <= self.scroll + 0.3 * view.height() && heads.contains_key(&b.row)).count().max(1) - 1;
            swipe::keep(&ctx, id, k.min(n - 1), n);
        }

        // ---------- the rows ----------
        if find && show.is_empty() {
            pr.rise(&pg.p, &ital("Nothing found", (66. * u).max(38.), th.ink(0.8)), pos2(x, head + (70. * u).max(44.)), Align2::LEFT_CENTER, pg.k(2));
        }
        let (mut dy, mut tip) = (0., None);
        let pv = pg.p.with_clip_rect(view.intersect(pg.p.clip_rect()));
        for b in &put {
            let (i, r) = (show[b.row], &rows[show[b.row]]);
            let mut at = pos2(x + b.at.x, view.top() + b.at.y - self.scroll);
            let whole = Rect::from_min_size(at, vec2(b.w, b.h));
            if !whole.expand2(vec2(0., 70.)).intersects(view) {
                continue; // (past an edge by more than a line: not there for the keys either)
            }
            if let Some(h) = heads.get(&b.row) {
                let hr = Rect::from_min_size(at, vec2(b.w, head_h));
                let mut p = pv.clone();
                p.multiply_opacity(shows(hr, view));
                on_base(&caps(h, (64. * u).max(36.), th.ink), &p, at.x, hr.bottom() - (24. * u).max(14.));
                at.y += head_h;
            }
            let page = if find { "Found" } else { pages.iter().find(|p| p.1.contains(&i)).map_or("", |p| p.0.as_str()) };
            if self.setpanel_hit(&ctx, r.label, page, whole.intersect(view)) && tips {
                tip = Some((r.label, r.note.clone(), whole));
            }
            let before = ui::keys_at(&ctx);
            let n = 1 + (b.at.y / (0.1 * g.s)) as usize;
            self.settings_row(ui, c, &pr, &pv, acts, r, sect.get(&i).copied(), at, b.w, (size, lead(size), name_y, body_y), shown, n, view);
            if ui::keys_came(&ctx, before) {
                dy += ui::into_view(whole, view); // (the keys came to it: brought into view)
            }
        }
        if dy != 0. {
            self.spread.settings.glide = Some((self.scroll, (self.scroll + dy).clamp(0., most), now));
        }
        if most > 0. {
            let len = (view.height() * view.height() / tall).max(40.);
            let y = view.top() + (view.height() - len) * (self.scroll / most);
            pg.p.rect_filled(Rect::from_min_size(pos2(g.w - 18., y), vec2(2., len)), 0., th.ink(0.45));
        }
        let menu = self.settings_menu(ui, c, pg, view, acts);
        if let Some((_, words, row)) = tip.as_ref().filter(|t| !t.1.is_empty() && menu == "-") {
            // (the note of the row pointed at: a slip of the mood's colour under it)
            let t = Txt { col: pg.on, ..pg.note(words) }.lh((17. * u).max(14.5)).wrap((row.width() - 28.).min(460.));
            let size = t.galley(&pg.p).size() + vec2(28., 18.);
            let y = if row.bottom() - 10. + size.y < g.b { row.bottom() - 10. } else { row.top() - size.y };
            let b = Rect::from_min_size(pos2(row.left(), y), size);
            pg.fill(&pg.p, b, pg.field, 1.);
            t.paint(&pg.p, b.min + vec2(14., 9.), Align2::LEFT_TOP);
        }
        self.setpanel_log(&ctx, id, &names, format!(" | open {word} | size {size:.0} | tall {tall:.0} | scroll {:.0} | tip {} | menu {menu}", self.scroll, tip.map_or("-", |t| t.0)));
    }

    /// A row of the page from `at` down, `w` wide: the line over it, its name (found: and where it is), its note, its
    /// choices. `m`: its words' size and line, how far down its name and its choices are.
    #[allow(clippy::too_many_arguments)]
    fn settings_row(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, p: &Painter, acts: &mut Vec<Act>, r: &Row, sect: Option<&'static str>, at: Pos2, w: f32, m: (f32, f32, f32, f32), notes: bool, n: usize, view: Rect) {
        let (ctx, th, u, now) = (c.ctx.clone(), pg.th, pg.g.u, self.t);
        let (size, lh, name_y, body_y) = m;
        let head = Rect::from_min_size(at, vec2(w, name_y + 10.));
        let lit = pfind::lit(&ctx, "settings", r.label); // (a row just jumped to: its line and name in the mood's colour, and out again)
        let name = pg.label(r.label, mix(th.ink, pg.acc, lit));
        let more: Vec<(&str, Color32)> = sect.map(|s| (s, pg.acc)).into_iter().chain((!r.live).then_some(("not built yet", th.ink(0.5)))).collect();
        let end = at.x + name.width(p) + more.iter().map(|m| 22. + pg.label(m.0, m.1).width(p)).sum::<f32>();
        let note = pg.note(&r.note);
        let beside = end + 28. + note.width(p) < at.x + w;
        let k = shows(head, view);
        if k > 0. {
            let mut p = p.clone();
            p.multiply_opacity(k);
            p.hline(at.x..=at.x + w * pg.k(n), at.y + 0.5, Stroke::new(1. + 2. * lit, mix(th.ink(0.16), pg.acc, lit)));
            let mid = at.y + name_y;
            let mut x = pg.rise(&p, &name, pos2(at.x, mid), Align2::LEFT_CENTER, pg.k(n)).right();
            for (s, col) in more {
                p.vline(x + 11., mid - 5.0..=mid + 5., Stroke::new(1., th.ink(0.4 * pg.k(n))));
                x = pg.rise(&p, &pg.label(s, col), pos2(x + 22., mid), Align2::LEFT_CENTER, pg.k(n)).right();
            }
            if sect.is_some() {
                // (found: a press on its name goes to it, where it is)
                let hr = ui.interact(Rect::from_min_max(head.min, pos2(end + 8., head.bottom())).intersect(view), egui::Id::unique(("find-row", r.label)), Sense::click());
                if hr.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if hr.clicked() {
                    self.open_found(&ctx, acts, r.label);
                }
            }
            if notes && beside {
                pg.rise(&p, &note, pos2(at.x + w, mid), Align2::RIGHT_CENTER, pg.k(n));
            }
        }
        let top = pos2(at.x, at.y + body_y);
        let mut foot = top.y;
        let mut pk = p.clone(); // (a ruler, a value to step: in with its line)
        pk.multiply_opacity(pg.k(n + 1));
        match r.kind {
            Kind::Slide(from, to, step, unit) => {
                let v = r.cur.parse::<i32>().unwrap_or(from).clamp(from, to);
                let (span, step) = ((to - from).max(1) as f32, step.max(1));
                foot += 1.32 * size.max(38.);
                let hold = egui::Id::unique(format!("set-{}-line", r.label));
                if let Some(f) = ruler(ui, pg, &pk, hold, r.label, pos2(at.x, foot - 0.2 * size), w, (v - from) as f32 / span, &format!("{v}{unit}"), step as f32 / span, (size / (66. * u.max(0.72))).clamp(0.6, 1.1), view) {
                    let to_v = (from + (f * span / step as f32).round() as i32 * step).clamp(from, to);
                    if r.live && to_v != v {
                        acts.push(Act::Set(r.label, to_v.to_string()));
                    }
                }
            }
            Kind::Step(min, max, unit) => {
                let v = r.cur.parse::<i32>().unwrap_or(min);
                let (by, _) = steps(ui, pg, &pk, &format!("set-{}", r.label), r.label, pos2(at.x, top.y + 0.5 * lh), &format!("{v}{unit}"), size, view, now);
                if by != 0 && r.live && (v + by).clamp(min, max) != v {
                    acts.push(Act::Set(r.label, (v + by).clamp(min, max).to_string()));
                }
                foot += lh;
            }
            Kind::Seg(ns) if is_face(r.label) => {
                let (put, h, _) = faces(p, ns, w, 0.56 * size);
                let pc = p.with_clip_rect(view.intersect(p.clip_rect()));
                for (name, b) in ns.iter().zip(put) {
                    let b = b.translate(top.to_vec2());
                    let k = shows(b, view) * pg.k(n + 1);
                    if k <= 0. {
                        continue;
                    }
                    let hr = ui::hit(ui, &format!("set-{}-{name}", r.label), b.expand2(vec2(0.3 * size, 0.)).intersect(view), name);
                    let on = css(&ctx, egui::Id::unique(("set-face", r.label, *name)), r.cur == *name, 0.35, OUT);
                    let over = css(&ctx, egui::Id::unique(("set-face-h", r.label, *name)), hr.hovered(), 0.2, EASE);
                    let col = fade(mix(th.ink(0.74 + 0.26 * over), pg.acc, on), k);
                    match crate::fonts::face(p, name, 0.56 * size, Color32::PLACEHOLDER) {
                        Some(g) => {
                            pc.galley(pos2(b.left(), b.center().y - 0.5 * g.size().y), g, col);
                        }
                        None => {
                            ital(name, 0.67 * size, col).paint(&pc, b.left_center(), Align2::LEFT_CENTER);
                        }
                    }
                    pc.hline(b.left()..=b.left() + b.width() * on, b.bottom() - 0.08 * size, Stroke::new((3. * u).max(2.), fade(pg.acc, k * on)));
                    if hr.clicked() {
                        acts.push(Act::Set(r.label, name.to_string()));
                    }
                }
                foot += h;
            }
            Kind::Seg(ns) | Kind::Ticks(ns) | Kind::Order(ns) => {
                let lift = ctx.data(|d| d.get_temp::<&'static str>(egui::Id::unique(("order-lift", r.label))));
                let say = words(r, lift);
                let got = run(ui, pg, p, r.label, &say, top, w, size, lh, th.ink, n + 1, view, now);
                foot += lines(p, &say, w, size) as f32 * lh;
                let inner = |re: &Response| re.rect.shrink2(vec2(0.3 * size, 0.));
                let boxes: Vec<Rect> = got.iter().map(|g| g.as_ref().map_or(Rect::NOTHING, inner)).collect();
                for (name, re) in ns.iter().zip(got) {
                    let Some(mut re) = re else { continue };
                    let b = inner(&re);
                    // (a colour: a line of it under its word)
                    let dot = match r.label {
                        "Your rim colours" => Some(self.rim_dot(&th, *name == "Primary")),
                        "Your colours" => self.custom_dot(name),
                        "Island colour" => self.island_dot(),
                        l if *name == "Yours" => self.knob_dot(l),
                        _ => None,
                    };
                    if let Some(col) = dot {
                        let y = b.center().y + 0.42 * size;
                        p.rect_filled(Rect::from_min_max(pos2(b.left(), y), pos2(b.right(), y + (5. * u).max(3.))), 0., fade(col, shows(b, view) * pg.k(n + 1)));
                    }
                    if matches!(r.kind, Kind::Order(_)) {
                        // (held: the word goes with the pointer, its place left faint)
                        re = re.interact(Sense::click_and_drag());
                        let to = self.order_drag(&ctx, r, ns, &boxes, name, &re, b, acts);
                        if re.dragged() {
                            on_base(&caps(name, size, pg.acc), &pg.p, to.left(), to.center().y + 0.3 * size);
                        }
                    }
                    if re.clicked() {
                        match r.kind {
                            Kind::Seg(_) => acts.push(Act::Set(r.label, name.to_string())),
                            _ => acts.extend(crate::knobs::find(r.label).and_then(|k| crate::knobs::press(k, &r.cur, name)).map(|v| Act::Set(r.label, v))),
                        }
                    }
                }
            }
            Kind::Pill(_) => {
                let say = words(r, None);
                if run(ui, pg, p, r.label, &say, top, w, size, lh, th.ink, n + 1, view, now).into_iter().flatten().any(|re| re.clicked()) {
                    acts.push(Act::Set(r.label, String::new()));
                }
                foot += lines(p, &say, w, size) as f32 * lh;
            }
        }
        if notes && !beside && !r.note.is_empty() {
            let t = note.lh((17. * u).max(14.5)).wrap(w);
            let b = Rect::from_min_size(pos2(at.x, foot + (2. * u).max(1.)), t.galley(p).size());
            foot = b.bottom();
            let k = (1. - (b.bottom() - view.bottom()).max(view.top() - b.top()) / 12.).clamp(0., 1.) * pg.k(n + 4);
            if k > 0. {
                let mut p = p.clone();
                p.multiply_opacity(k);
                t.paint(&p, b.min, Align2::LEFT_TOP);
            }
        }
        if r.label == "Update" {
            let (from, to) = (foot + crate::about::news::GAP, foot + crate::about::news::high(view.height()));
            self.news_box(ui, &pk, &th, view, Rect::from_min_max(pos2(at.x, from), pos2(at.x + w.min(680.), to)), 0.);
        }
    }

    /// The line being sung, in `r`, as it's set here: its look, its size, its face, moving with the song. False: no words
    /// in time with a song now.
    fn lyrics_band(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, room: &mut u32, r: Rect, k: f32) -> bool {
        if self.view() != "Lyrics" || !self.sung_now() {
            return false;
        }
        let mut p = c.p.with_clip_rect(r.intersect(c.p.clip_rect()));
        p.multiply_opacity(k);
        let c = Cx { ctx: c.ctx.clone(), p, th: c.th, s: c.s, w: 1.05 * r.width(), h: 3.4 * r.height(), ppp: c.ppp, pad: c.pad, kick: c.kick, dt: c.dt };
        let near = std::mem::replace(&mut self.phone.stage[5], 0.); // (that line alone: as a phone held sideways has it)
        let there = self.lyrics_stage(ui, &c, acts, room, r, None);
        self.phone.stage[5] = near;
        there
    }

    /// A row's menu (a right press on it): a slip of the mood's colour there, its name and what can be done with it. Its
    /// log: the row and each item's middle ("-": none open).
    fn settings_menu(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, view: Rect, acts: &mut Vec<Act>) -> String {
        let (ctx, g, u) = (c.ctx.clone(), pg.g, pg.g.u);
        let Some((label, page, at)) = ctx.data(|d| d.get_temp::<set::RowMenu>(set::row_menu_id())) else { return "-".into() };
        let items = self.row_menu_items(label, &page);
        let (size, pad) = ((38. * u).max(25.), (22. * u).max(14.));
        let lh = 1.24 * size;
        let name = caps(label, size, pg.on);
        let wide = items.iter().map(|i| ital(i.1, size, pg.on).width(&pg.p)).fold(name.width(&pg.p), f32::max);
        let all = vec2(wide + 2. * pad, (items.len() + 1) as f32 * lh + 1.6 * pad);
        let r = Rect::from_min_size(pos2(at.x.min(g.w - all.x - 8.), if at.y + all.y < view.bottom() { at.y } else { (at.y - all.y).max(g.t) }), all);
        if items.is_empty() || ctx.input(|i| if i.pointer.primary_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|a| !r.contains(a)) {
            set::row_menu_shut(&ctx);
            return "-".into();
        }
        pg.fill(&pg.p, r, pg.field, 1.);
        ui.interact(r, egui::Id::unique("setpanel-menu-box"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let row = |i: usize| Rect::from_min_size(pos2(r.left() + pad, r.top() + 0.8 * pad + i as f32 * lh), vec2(wide, lh));
        on_base(&name, &pg.p, r.left() + pad, row(0).center().y + 0.3 * size);
        let (mut log, mut done) = (Vec::new(), false);
        for (i, (_, words, what, v)) in items.into_iter().enumerate() {
            let ir = row(i + 1);
            log.push(format!("{words}@{:.0}:{:.0}", ir.center().x, ir.center().y));
            pg.p.hline(ir.x_range(), ir.top(), Stroke::new(1., fade(pg.on, 0.25)));
            let hr = ui::hit(ui, &format!("setpanel-mi{i}"), ir.expand2(vec2(pad, 0.)), words);
            let on = css(&ctx, egui::Id::unique(("setpanel-mi-h", i)), hr.hovered(), 0.2, EASE);
            on_base(&ital(words, size, fade(pg.on, 0.8 + 0.2 * on)), &pg.p, ir.left(), ir.center().y + 0.3 * size);
            if hr.clicked() {
                acts.push(Act::Set(what, v));
                done = true;
            }
        }
        if done {
            set::row_menu_shut(&ctx);
        }
        format!("{label}: {}", log.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the rows put beside one another: every one once and in order, none past the page's width, none over another; one that
    // asks for a line of its own has it, one left alone is as wide as the page; room to spare is shared out, never past it
    #[test]
    fn the_rows_fill_their_lines() {
        let long = [1, 4];
        for across in 1..=3 {
            let (put, tall) = arrange(8, across, 1000., 50., |i, w| 100. + i as f32 + if w < 500. { 40. } else { 0. }, |i, _| long.contains(&i), Some((3000., 60.)));
            assert_eq!(put.iter().map(|b| b.row).collect::<Vec<_>>(), (0..8).collect::<Vec<_>>());
            for (i, b) in put.iter().enumerate() {
                assert!(b.at.x + b.w <= 1000.5 && (!long.contains(&i) || b.w == 1000.), "{across}: {b:?}");
                let r = |b: &Put| Rect::from_min_size(b.at, vec2(b.w, b.h));
                assert!(put[..i].iter().all(|o| !r(o).shrink(0.5).intersects(r(b).shrink(0.5))), "{across}: {b:?}");
            }
            assert!(tall <= 3000.5 && (tall - put.iter().map(|b| b.at.y + b.h).fold(0., f32::max)).abs() < 0.5);
        }
        let (a, n, alone) = flow(&[2., 2., 2.], 60., 10.);
        assert_eq!((a.len(), n, alone), (3, 2, true));
    }
}
