// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What's new: what a version brought, under New, Changed and Fixed. After an update a panel says it, once for each
// version — after the agreement (asked for again only where its words changed) and the maker's Instagram —, and a box
// under Settings' Update button has it for good, scrolled inside itself. This version's words are built in
// (assets/about/news.md, which the release's own are made from); a newer one's, while it waits to be got, come in the
// answer the update check gets anyway (update.rs), and are shown as plain words: no link or picture of theirs.
use super::*;
use crate::themes::look;

const WORDS: &str = include_str!("../../assets/about/news.md");
const MINE: &str = env!("CARGO_PKG_VERSION");
const SEEN: &str = "netherflow.news"; // (the version whose news were seen)
/// The room between the Update button and its box.
pub(crate) const GAP: f32 = 12.;

/// What a version brought: its parts ("New", "Changed", "Fixed"), each one's points — what it is, and what's said of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub v: String,
    pub parts: Vec<(String, Vec<(String, String)>)>,
}

/// What it remembers while the app runs: App.about.news.
#[derive(Default)]
pub(super) struct State {
    due: bool,       // (this version's not seen yet)
    down: f32,       // (how far its panel is scrolled)
    scroll: f32,     // (… and Settings' box)
    of: String,      // (whose news the box has: another version's begin at their top)
    at: Option<(u64, Rect)>, // (the box as last drawn, if it scrolls, and when: the wheel over it is its own)
}

/// Out of a release's words: from "## What's new in 1.6.12" as far as the next heading, "### New" a part, "- **What it
/// is:** what's said of it" a point, a line two in going on with the one before; "### Earlier", the versions before it,
/// left out. None: nothing there.
pub fn read(text: &str) -> Option<News> {
    let mut lines = text.lines().map(str::trim_end).skip_while(|l| !l.starts_with("## What's new in "));
    let v = plain(lines.next()?.trim_start_matches("## What's new in "));
    let mut parts: Vec<(String, Vec<String>)> = vec![Default::default()];
    for l in lines.take_while(|l| !l.starts_with("## ") && !l.starts_with("### Earlier") && !l.starts_with("The full notes") && !l.starts_with('<')).take(600) {
        let last = parts.last_mut()?;
        if let Some(h) = l.strip_prefix("### ") {
            parts.push((plain(h), Vec::new()));
        } else if let Some(t) = l.strip_prefix("- ") {
            last.1.push(t.to_string());
        } else if let Some(t) = last.1.last_mut().filter(|_| !l.is_empty()) {
            *t = format!("{t} {}", l.trim_start());
        }
    }
    let point = |s: &String| {
        let (t, w) = s.strip_prefix("**").and_then(|s| s.split_once("**")).unwrap_or(("", s));
        let w = plain(w.trim());
        // (what stood after a colon, with no full stop: sentences of their own here)
        let mut c = w.chars();
        let s: String = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
        let end = if s.is_empty() || s.ends_with(['.', '!', '?']) { "" } else { "." };
        (plain(t).trim_end_matches(':').to_string(), s + end)
    };
    let parts: Vec<_> = parts.iter().map(|(h, l)| (h.clone(), l.iter().take(60).map(point).collect::<Vec<_>>())).filter(|p| !p.1.is_empty()).collect();
    (!parts.is_empty()).then_some(News { v, parts })
}

// words alone: no marks for bold or code, a link its words, nothing longer than a point ever is
fn plain(s: &str) -> String {
    let mut s = s.replace("**", "").replace('`', "");
    while let Some(j) = s.find("](") {
        let (Some(i), Some(z)) = (s[..j].rfind('['), s[j..].find(')')) else { break };
        s = format!("{}{}{}", &s[..i], &s[i + 1..j], &s[j + z + 1..]);
    }
    s.chars().filter(|c| !c.is_control()).take(1200).collect::<String>().trim().to_string()
}

fn mine() -> &'static News {
    static N: OnceLock<News> = OnceLock::new();
    N.get_or_init(|| read(WORDS).unwrap_or_default())
}

/// How tall Settings' box is, in a panel with `room`, the gap over it with it: what its page has left under the button and
/// the words at the most — none where that's too little to read in.
pub(crate) fn high(room: f32) -> f32 {
    let h = (0.36 * room).clamp(150., 236.).min(room - 220.);
    if h < 60. { 0. } else { GAP + h }
}

// some news laid out: what stands where, the lines between the parts, how tall it all is
type Put = (Vec<(Vec2, Arc<Galley>, Color32)>, Vec<f32>, f32);

impl App {
    /// As the app starts (about_start): due after an update; a new install has nothing to be told.
    pub(super) fn news_start(&mut self, test: bool) {
        let new = self.store.get(TERMS).is_empty();
        self.about.news.due = !test && !new && self.store.get(SEEN) != MINE && !mine().parts.is_empty();
        if new && !test {
            self.store.set(SEEN, MINE);
        }
    }

    /// The panel due: once, after an update, the agreement and the maker's Instagram out of the way.
    pub(crate) fn news_due(&self) -> bool {
        self.about.agreed && !self.about.insta && self.about.news.due
    }

    pub(super) fn news_act(&mut self, show: bool) {
        (self.about.news.due, self.about.news.down) = (show, 0.);
        if !show {
            self.store.set(SEEN, MINE);
            self.store.soon(); // (an app ended by force within half a minute showed it once more)
        }
    }

    /// Settings' box: a newer version's news while one is out, else this one's.
    fn news(&self) -> &News {
        self.update_news().unwrap_or_else(|| mine())
    }

    pub(super) fn news_log(&self) -> String {
        let (n, s) = (self.news(), &self.about.news);
        let of: Vec<String> = n.parts.iter().map(|(h, l)| format!("{h} {}", l.len())).collect();
        format!("   news {} | box {} | {} | down {:.0} | scroll {:.0}", if self.news_due() { "up" } else { "-" }, n.v, of.join(" | "), s.down, s.scroll)
    }

    // laid out `w` wide; in the panel (`big`) each part's name at the left of its points, where there's the room
    fn news_lay(&self, p: &egui::Painter, th: &ui::Th, n: &News, w: f32, big: bool) -> Put {
        let side = if big && w >= 430. { 112. } else { 0. };
        let w = w - side;
        let k = crate::themes::mono_k(); // (a theme's mono face set as large as it's read: Blocks')
        let small = |s, size: f32, bold, col| txt(s, size * k, Fam::Mono, col).w(bold).ls(0.02).lh(15. * k * crate::themes::lh_k()).wrap(w).galley(p);
        let (mut out, mut lines, mut y) = (Vec::new(), Vec::new(), 0.);
        for (part, points) in &n.parts {
            if y > 0. && big {
                lines.push(y + 8.);
                y += 30.;
            } else if y > 0. {
                y += 6.;
            }
            if !part.is_empty() {
                let g = lbl(part, th.a).lh(16.8).galley(p);
                let h = g.size().y;
                out.push((vec2(0., y + if side > 0. { 4. } else { 0. }), g, th.a));
                y += if side > 0. { 0. } else { h + if big { 12. } else { 7. } };
            }
            for (i, (t, s)) in points.iter().enumerate() {
                if i > 0 {
                    y += if big { 16. } else { 10. };
                }
                let t = if big { txt(t, 20., Fam::Serif, th.ink).lh(26.).wrap(w).galley(p) } else { small(t, 10., 500., th.ink) };
                let s = if big { self.galley(p.ctx(), &[Run { s: s.clone(), ..Default::default() }], &super::look(Face::Ui, 13.5, 400., 21.5, th.ink(0.72)), w) } else { small(s, 9.5, 300., th.ink(0.62)) };
                for (g, under) in [(t, if big { 3. } else { 2. }), (s, 0.)] {
                    if !g.is_empty() {
                        let h = g.size().y;
                        out.push((vec2(side, y), g, th.ink));
                        y += h + under;
                    }
                }
            }
        }
        (out, lines, y)
    }

    /// After an update, once: what it brought, in a box as the two before it (about_over, insta_over), its head and its
    /// button standing while the words between them scroll.
    pub fn news_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if !self.news_due() {
            return;
        }
        let (ctx, th, w, h, p) = (c.ctx.clone(), c.th, c.w, c.h, c.p.clone());
        let _k = crate::q::AsIs::new();
        self.about_face(&ctx);
        let ui = &mut self.kbd_modal(ui, "news");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("news-behind"), Sense::CLICK | Sense::DRAG);
        let dw = (w - 32.).min(640.);
        let iw = dw - 58.;
        let fs = (0.05 * w).clamp(32., 46.);
        let kick = lbl(&format!("NetherFlow {MINE}"), th.a).lh(16.8).galley(&p);
        let head = txt("What's new", fs, Fam::SerifI, th.ink).lh(fs).galley(&p);
        let (put, lines, tall) = self.news_lay(&p, &th, mine(), iw - 8., true);
        let (top, foot) = (29. + kick.size().y + 10. + head.size().y + 20., 20. + 38.8 + 29.);
        let r = Rect::from_center_size(pos2(w, h) * 0.5, vec2(dw, (top + tall + foot).min(h - 38.).min(700.)));
        shadow(&p, r, 22., 40., 120., 0.7);
        p.rect_filled(r, 22., th.bg);
        p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        let x = r.left() + 29.;
        p.galley(pos2(x, r.top() + 29.), kick.clone(), th.a);
        let at = pos2(x, r.top() + 39. + kick.size().y);
        ui::heading(ui, "news-head", Rect::from_min_size(at, head.size()), "What's new");
        p.galley(at, head, th.ink);
        // what scrolls: the wheel over the box, the arrows and their kin, the bar
        let view = Rect::from_min_max(pos2(r.left() + 1., r.top() + top), pos2(r.right() - 1., r.bottom() - foot));
        let most = (tall - view.height()).max(0.);
        let mut down = self.about.news.down;
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
            down -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let page = 0.85 * view.height();
        for (key, by) in [(egui::Key::ArrowDown, 48.), (egui::Key::ArrowUp, -48.), (egui::Key::PageDown, page), (egui::Key::PageUp, -page), (egui::Key::Home, -1e6), (egui::Key::End, 1e6)] {
            down += if ctx.input(|i| i.key_pressed(key)) { by } else { 0. };
        }
        down = down.clamp(0., most);
        bar(ui, &p, &th, view, most, &mut down, "news-bar");
        self.about.news.down = down;
        let pv = p.with_clip_rect(view.intersect(p.clip_rect()));
        let from = pos2(x, view.top() - down);
        for y in lines {
            pv.hline(x..=x + iw - 8., from.y + y, Stroke::new(1., th.hair()));
        }
        paint(&pv, view, from, put);
        if most > 0. {
            for (y, k) in [(view.top(), down), (view.bottom(), most - down)] {
                p.hline(x..=r.right() - 29., y, Stroke::new(1., fade(th.hair(), (k / 16.).min(1.)))); // (more that way)
            }
        }
        let words = "Continue";
        let okw = lbl(words, th.bg).w(500.).css_width(&p) + 40.;
        let okr = Rect::from_min_size(pos2(r.right() - 29. - okw, r.bottom() - 29. - 38.8), vec2(okw, 38.8));
        let ok = ui::hit(ui, "news-on", okr, words);
        crate::pages::pill(&p, &th, okr, words);
        if ok.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            acts.push(crate::Act::About(Act::News(false)));
        }
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))); // (no one's behind it)
    }

    /// As Settings begins a frame: the wheel over its box, as that last stood, moves the box, and nothing else.
    pub(crate) fn news_wheel(&mut self, ctx: &egui::Context) {
        let Some((pass, r)) = self.about.news.at else { return };
        if pass + 1 < ctx.cumulative_pass_nr() || !ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
            return;
        }
        ctx.input_mut(|i| {
            self.about.news.scroll -= std::mem::take(&mut i.smooth_scroll_delta.y);
            i.events.retain(|e| !matches!(e, egui::Event::MouseWheel { delta, .. } if delta.y.abs() >= delta.x.abs()));
        });
    }

    /// Settings' box, at `r`, its corners `rad`: whose news, then the points, scrolled inside it — the wheel, a drag, its
    /// bar, the keys once a Tab came to it. `view`: what of the panel shows.
    pub(crate) fn news_box(&mut self, ui: &mut egui::Ui, p: &egui::Painter, th: &ui::Th, view: Rect, r: Rect, rad: f32) {
        let seen = r.intersect(view);
        if !seen.is_positive() {
            return;
        }
        let ctx = ui.ctx().clone();
        let n = self.news();
        let inner = Rect::from_min_max(r.min + vec2(14., 37.), r.max - vec2(2., 2.));
        let (put, _, tall) = self.news_lay(p, th, n, r.width() - 34., false);
        let v = n.v.clone();
        if !look::piece(p, r, rad, Color32::TRANSPARENT, 0., 1.) {
            p.rect_stroke(r, rad, Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        lbl(&format!("What's new in {v}"), th.ink).line(p, r.min + vec2(14., 12.), 16.8);
        let hr = ui.interact(seen, egui::Id::unique("news-box"), Sense::click_and_drag());
        ui::keyring(ui, &hr, "What's new");
        let most = (tall + 14. - inner.height()).max(0.);
        let mut scroll = if self.about.news.of == v { self.about.news.scroll } else { 0. };
        let d = hr.drag_delta();
        if hr.dragged() && d.y.abs() > d.x.abs() {
            scroll -= d.y;
            crate::swipe::hold(&ctx);
        }
        let k = ui::slider_keys(ui, &hr, 40., 0.85 * inner.height()); // (a slider's: Home its least, End its most)
        scroll = (scroll - if k.abs() > 1e6 { -k } else { k }).clamp(0., most);
        bar(ui, p, th, inner, most, &mut scroll, "news-box-bar");
        paint(&p.with_clip_rect(inner.intersect(p.clip_rect())), inner, inner.min - vec2(0., scroll), put);
        p.hline(inner.left()..=r.right() - 14., inner.top(), Stroke::new(1., fade(th.hair(), (scroll / 16.).min(1.)))); // (more over it)
        let s = &mut self.about.news;
        (s.scroll, s.of, s.at) = (scroll, v, (most > 0.).then_some((ctx.cumulative_pass_nr(), seen)));
    }

    /// Settings' box as a phone's block (Blocks.kt: News): no taller than `n` dp, scrolled inside.
    pub(crate) fn news_block(&self) -> serde_json::Value {
        let n = self.news();
        blocks(240, &format!("What's new in {}", n.v), &n.parts)
    }

    /// … and this version's, a phone's panel of its own after an update: a block for each part, as long as it is.
    pub(crate) fn news_blocks(&self) -> (String, Vec<serde_json::Value>) {
        (format!("NetherFlow {MINE}"), mine().parts.chunks(1).map(|p| blocks(0, "", p)).collect())
    }
}

fn blocks(high: u32, name: &str, parts: &[(String, Vec<(String, String)>)]) -> serde_json::Value {
    // (each part's name with its first point)
    let items: Vec<_> = parts.iter().flat_map(|(h, l)| l.iter().enumerate().map(move |(i, (t, s))| serde_json::json!({ "t": t, "s": s, "x": if i == 0 { h.as_str() } else { "" } }))).collect();
    serde_json::json!({ "k": "news", "t": name, "n": high, "items": items })
}

fn paint(p: &egui::Painter, view: Rect, from: egui::Pos2, put: Vec<(Vec2, Arc<Galley>, Color32)>) {
    for (at, g, col) in put {
        let at = from + at;
        if at.y < view.bottom() && at.y + g.size().y > view.top() {
            p.galley(at, g, col);
        }
    }
}

// what scrolls in `view`, `most` further than it shows: its bar at the right, dragged or pressed (settings.rs's)
fn bar(ui: &egui::Ui, p: &egui::Painter, th: &ui::Th, view: Rect, most: f32, scroll: &mut f32, id: &str) {
    if most <= 0. {
        return;
    }
    let strip = Rect::from_min_max(pos2(view.right() - 11., view.top() + 4.), pos2(view.right() - 1., view.bottom() - 4.));
    let len = (strip.height() * view.height() / (view.height() + most)).max(24.);
    let room = strip.height() - len;
    let held = crate::settings::bar_drag(ui, egui::Id::unique(id), strip, room, len, most, scroll);
    let r = Rect::from_min_size(pos2(view.right() - 8., strip.top() + room * *scroll / most), vec2(4., len));
    let over = held || ui.ctx().input(|i| i.pointer.hover_pos()).is_some_and(|at| r.expand2(vec2(3., 0.)).contains(at));
    p.rect_filled(r, 2., fade(th.a, if over { 1. } else { 0.45 }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_releases_words_read() {
        let body = "Which one?\r\n\r\n## What's new in 9.1.0\r\n\r\n### New\r\n\r\n- **A box, in Settings:** it scrolls, see [the page](https://example.invalid/a)\r\n  and goes `on`\r\n- no title here\r\n\r\n### Fixed\r\n- **Boxes** (both): fit\r\n\r\n### Earlier\r\n- **New in 9.0:** old\r\n\r\nThe full notes for this release\r\n- **not this:** one\r\n";
        let n = read(body).unwrap();
        let p = |t: &str, s: &str| (t.to_string(), s.to_string());
        assert_eq!(n.v, "9.1.0");
        assert_eq!(n.parts, vec![
            ("New".to_string(), vec![p("A box, in Settings", "It scrolls, see the page and goes on."), p("", "No title here.")]),
            ("Fixed".to_string(), vec![p("Boxes", "(both): fit.")]),
        ]);
        // (1.6.11's own page had no parts: its points alone)
        let old = read("## What's new in 1.6.11\n\n- **Glass:** new\n- **More:** too\n\n<details>\n- x\n").unwrap();
        assert_eq!((old.parts.len(), old.parts[0].0.as_str(), old.parts[0].1.len()), (1, "", 2));
        assert_eq!((read("## What's new in 9.1.0\n\nnothing"), read("- **A:** b"), read("")), (None, None, None));
        assert_eq!(plain("a](b [c](d"), "a](b [c](d", "half a link: left as it is");
    }

    #[test]
    fn this_versions_news_are_built_in() {
        let n = mine();
        assert_eq!(n.v, MINE, "assets/about/news.md: this version's words");
        assert!(n.parts.iter().all(|(h, l)| ["New", "Changed", "Fixed"].contains(&h.as_str()) && l.iter().all(|(t, s)| !t.is_empty() && t.len() < 60 && s.len() > 20)), "{n:?}");
        assert!(!format!("{n:?}").contains("**") && n.parts.len() > 1);
    }
}
