// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What every screen is drawn with: the colours in use (the mood's, eased), words in the app's faces (a label's capitals
// and spacing, a weight, a width to end in "…"), and the small round buttons.
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, TextureId, Ui};
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::epaint::text::VariationCoords;
use std::sync::Arc;

/// The colours the screen is drawn in: the page's, the two accents, the ink (words and lines).
#[derive(Clone, Copy)]
pub struct Th {
    pub bg: Color32,
    pub a: Color32,
    pub b: Color32,
    pub ink: Color32,
}

impl Th {
    /// The ink, part see-through — in Glass a little less: words lie on what shows through it (a hairline as ever; more and
    /// more from there on, so nothing that fades steps).
    pub fn ink(&self, k: f32) -> Color32 {
        fade(self.ink, if crate::themes::look::glass() { k + (1. - k) * 0.3 * ((k - 0.14) / 0.26).clamp(0., 1.) } else { k })
    }
    /// A hairline, a quiet fill: the ink at 14 %.
    pub fn hair(&self) -> Color32 {
        fade(self.ink, 0.14)
    }
    /// The quiet shade that keeps things readable on a bright background (the header's scrim): the mood's deep colour,
    /// darkened — on a dark picture it isn't seen.
    pub fn shade(&self) -> Color32 {
        mix(self.bg, Color32::BLACK, 0.55)
    }
}

/// The phone's layout, as the page's phone styles: a phone always (upright or sideways), and a window smaller than the
/// desktop's own least layout — narrower than 720, or shorter than 460 (the least window at a big Interface size). At
/// a desktop's sizes, never: everything there as it always was.
pub fn phone(w: f32, h: f32) -> bool {
    cfg!(target_os = "android") || w < 720. || h < 460.
}

/// A page's kind at the right of its top line (Search | all catalogs, Artist…): left of the window's buttons. On a
/// phone, never over the Back at the left — shortened with "…" if it must be — and at the edge where there are no window
/// buttons (Android).
pub fn kind(p: &Painter, t: Txt, w: f32, h: f32, pad: f32, full_k: f32) {
    let right = if cfg!(target_os = "android") { w - pad } else { w - pad - 150. * (1. - full_k) };
    let t = if phone(w, h) { t.max(right - pad - 130.) } else { t };
    t.paint(p, pos2(right, 36.4), Align2::RIGHT_CENTER);
}

/// The phone's layout now, by the window's own size (for what isn't given it: a panel's pages, a menu).
pub fn phone_now(ctx: &egui::Context) -> bool {
    let r = ctx.content_rect();
    phone(r.width(), r.height())
}

/// "3 songs", "1 song".
pub fn many(k: usize, w: &str) -> String {
    format!("{k} {w}{}", if k == 1 { "" } else { "s" })
}

/// A phone held sideways, 400 or shorter: the page's shortest layout — a small play button, the bar and the timeline low,
/// the sung line alone, no song map — so the words keep their room.
pub fn low(h: f32) -> bool {
    cfg!(target_os = "android") && h <= 400.
}

/// Where a panel (Settings, the queue, People…) starts, and how tall it may be: under the header and down to the bar's
/// top, 6 over its time, Sync and volume at the right (a tall panel's foot went over them: the checks', 23 Dec); held
/// upright, under the tools' own row and clear of the bar's three rows (they're drawn over panels).
pub fn panel_top(w: f32, h: f32) -> f32 {
    if upright(w, h) { 112. } else { 64. }
}
pub fn panel_max(w: f32, h: f32) -> f32 {
    if upright(w, h) { h - 112. - 222. } else { h - 64. - if low(h) { 68. } else { 98. } } // (the bar's row at h − 68, or 38 low: its time 24 over that)
}

/// … held upright: taller than wide (the header's tools on a row of their own, the bar in three rows).
pub fn upright(w: f32, h: f32) -> bool {
    phone(w, h) && h > w
}

pub fn fade(c: Color32, k: f32) -> Color32 {
    c.gamma_multiply(k.clamp(0., 1.))
}

/// Between two colours: k of the second.
pub fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k.clamp(0., 1.)).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

pub fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

pub fn rgbf(h: u32) -> [f32; 4] {
    [(h >> 16 & 255) as f32 / 255., (h >> 8 & 255) as f32 / 255., (h & 255) as f32 / 255., 1.]
}

pub fn col(c: [f32; 4]) -> Color32 {
    Color32::from_rgb((c[0] * 255.).round() as u8, (c[1] * 255.).round() as u8, (c[2] * 255.).round() as u8)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fam {
    Mono,
    Poster,
    Serif,
    SerifI,
    Sans, // (home's cards: Inter, its 700 when w asks 600 or more, else its 500 — fonts.rs)
    Lyr(u8), // (the lyrics' own: Settings › Lyrics font's pair — its big face 0, its second 1, that in italic 2: fonts.rs)
}

/// Some words to draw: in a face, a size and a colour; ls their letters' spacing (in ems), w the mono face's weight,
/// max the width they end in "…" at, up capitals, ws more room between their words (in ems).
#[derive(Clone)]
pub struct Txt<'a> {
    pub s: &'a str,
    pub size: f32,
    pub fam: Fam,
    pub col: Color32,
    pub ls: f32,
    pub w: f32,
    pub max: f32,
    pub up: bool,
    pub wrap: bool,
    pub lh: f32, // (each line's height; 0: the face's own)
    pub center: bool, // (wrapped lines: each in the middle, about the place it's drawn at)
    pub ws: f32,
    pub el: &'static str, // (which of the page's elements it is — .title, .brand…: what a theme changes in it, themes.rs)
}

pub fn txt(s: &str, size: f32, fam: Fam, col: Color32) -> Txt<'_> {
    Txt { s, size, fam, col, ls: if fam == Fam::Mono { 0.03 } else { 0. }, w: 300., max: f32::INFINITY, up: false, wrap: false, lh: 0., center: false, ws: 0., el: "" }
}

/// A label, as the page's .lbl: small capitals of the mono face, widely spaced.
pub fn lbl(s: &str, col: Color32) -> Txt<'_> {
    Txt { s, size: 10.5, fam: Fam::Mono, col, ls: 0.12, w: 300., max: f32::INFINITY, up: true, wrap: false, lh: 0., center: false, ws: 0., el: "" }
}

impl Txt<'_> {
    pub fn ls(mut self, em: f32) -> Self {
        self.ls = em;
        self
    }
    pub fn w(mut self, w: f32) -> Self {
        self.w = w;
        self
    }
    pub fn max(mut self, w: f32) -> Self {
        self.max = w;
        self
    }
    /// On as many lines as it takes, none wider than w.
    pub fn wrap(mut self, w: f32) -> Self {
        self.max = w;
        self.wrap = true;
        self
    }
    pub fn up(mut self) -> Self {
        self.up = true;
        self
    }
    pub fn center(mut self) -> Self {
        self.center = true;
        self
    }
    /// Each line this tall, the words in its middle (the page's line-height).
    pub fn lh(mut self, px: f32) -> Self {
        self.lh = px;
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    /// More room between its words (ems: the page's word-spacing — a lyrics pair's own, Disco's).
    pub fn ws(mut self, em: f32) -> Self {
        self.ws = em;
        self
    }
    /// Which of the page's elements it is (its class: "title", "brand"…), for a theme's rules on it (themes.rs).
    pub fn el(mut self, el: &'static str) -> Self {
        self.el = el;
        self
    }
    pub(crate) fn format(&self) -> TextFormat {
        let family = match self.fam {
            Fam::Mono => FontFamily::Proportional,
            Fam::Poster => FontFamily::Name("poster".into()),
            Fam::Serif => FontFamily::Name("serif".into()),
            Fam::SerifI => FontFamily::Name("serif-i".into()),
            Fam::Sans => FontFamily::Name(if self.w >= 600. { "sans-b" } else { "sans" }.into()),
            Fam::Lyr(role) => crate::fonts::family(role, self.s),
        };
        let (family, size, ls) = crate::themes::face(self, family); // (a theme's faces over the app's: themes.rs)
        // (its line as tall for the theme's size: the page's line-heights are the face's size times a number)
        let mut f = TextFormat { font_id: FontId::new(size, family), color: self.col, extra_letter_spacing: ls * size, line_height: (self.lh > 0.).then_some(scale_lh(self.lh, size, self.size)), ..Default::default() };
        if self.fam == Fam::Mono {
            f.coords = VariationCoords::new([(b"wght", self.w)]);
        }
        // (lyrics in another script: no tracking — joined letters and a headline would come apart, the page's [data-sc])
        if matches!(self.fam, Fam::Lyr(_)) && crate::fonts::script(self.s).is_some() {
            f.extra_letter_spacing = 0.;
        }
        crate::fonts::own(self, f) // (the user's own face, if they've one: fonts.rs)
    }
    /// These words laid out — kept while they're asked for the same: a page asks for each of its words two or three times a
    /// frame, frame after frame, and making the asking alone (its face's name, its copy of the words) was half of Settings'
    /// work. The lyrics' words and an artist's (the user's own face there), among others: laid out each time,
    /// what they come to isn't only what's here. Dropped with egui's own whenever the fonts change (generation), and all
    /// once there are many (colours on their way make new ones each frame).
    pub fn galley(&self, p: &Painter) -> Arc<Galley> {
        use std::hash::{Hash, Hasher};
        type Kept = ((u64, u32, usize), std::collections::HashMap<u64, Arc<Galley>>);
        thread_local!(static KEPT: std::cell::RefCell<Kept> = Default::default());
        if matches!(self.fam, Fam::Lyr(_)) || self.el == "artist" || crate::q::set() {
            return self.laid(p);
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let f = [self.size, self.ls, self.w, self.max, self.lh, self.ws].map(f32::to_bits);
        (self.s, self.el, f, std::mem::discriminant(&self.fam), self.col, self.up, self.wrap, self.center).hash(&mut h);
        let key = h.finish();
        let now = || (egui::epaint::text::generation(), p.pixels_per_point().to_bits(), crate::themes::on_at());
        let at = now();
        if let Some(g) = KEPT.with_borrow(|k| if k.0 == at { k.1.get(&key).cloned() } else { None }) {
            return g;
        }
        let g = self.laid(p);
        KEPT.with_borrow_mut(|k| {
            if k.0 != at || k.1.len() > 4096 {
                *k = (at, Default::default());
            }
            if now() == at {
                k.1.insert(key, g.clone());
            }
        });
        g
    }
    fn laid(&self, p: &Painter) -> Arc<Galley> {
        let s = crate::q::shown(self.s.to_string());
        let s = if (self.up || crate::themes::upper(self)) && !(matches!(self.fam, Fam::Lyr(_)) && crate::fonts::now().script) { s.to_uppercase() } else { s }; // (a script face, Waltz: never in capitals)
        // (a lyric line read right to left: egui lays words out left to right — so they're turned round, on each of its
        // rows when it's on several, the rows as they break; each word's own letters the shaper sets right to left)
        let s = if matches!(self.fam, Fam::Lyr(_)) && crate::fonts::rtl(&s) {
            let rows = if self.wrap { crate::fonts::turned(rows(&p.ctx().fonts_mut(|f| f.layout_job(self.job(s.clone()))), &s)) } else { vec![s] };
            rows.iter().map(|r| r.split(' ').rev().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
        } else {
            s
        };
        let s = if self.wrap { self.kept_breaks(p, s) } else { s };
        chrome_rows(p.ctx().fonts_mut(|f| f.layout_job(self.job(s))))
    }
    // (s laid out: in its face, on rows or ended in "…", the rows in the middle when it's centred; the room between
    // words widened before each space, so a row still breaks there)
    fn job(&self, s: String) -> LayoutJob {
        let mut job = if self.ws > 0. {
            let mut job = LayoutJob::default();
            for (i, w) in s.split(' ').enumerate() {
                job.append(&format!("{}{w}", if i > 0 { " " } else { "" }), if i > 0 { self.ws * self.size } else { 0. }, self.format());
            }
            job
        } else {
            LayoutJob::single_section(s, self.format())
        };
        job.wrap = if self.wrap {
            TextWrapping { max_width: self.max, ..Default::default() }
        } else if self.max.is_finite() { TextWrapping { max_width: self.max.max(1.), max_rows: 1, break_anywhere: true, overflow_character: Some('…') } } else { TextWrapping::no_max_width() };
        if self.center {
            job.halign = egui::Align::Center;
        }
        job
    }
    // where a browser breaks the lines: each takes every word that ends inside the width, the space after its last
    // hanging past it (egui counts that space, and broke such a line a word early: a card's line under its name came out
    // on three lines, not the page's two). A word longer than the width is left to egui's own wrap.
    // breaks() lays a note out once for every word it takes in — dozens of layouts for one note, every frame (Settings'
    // rows: most of its frame) — the same lines while the words, their face, the width and the fonts are: kept. Dropped
    // with egui's own galleys whenever the fonts change (epaint's generation), and all once there are many.
    fn kept_breaks(&self, p: &Painter, s: String) -> String {
        use std::hash::{Hash, Hasher};
        static KEPT: std::sync::LazyLock<std::sync::Mutex<(u64, std::collections::HashMap<u64, String>)>> = std::sync::LazyLock::new(Default::default);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let plain = Txt { col: Color32::WHITE, ..self.clone() }; // (the colour breaks nothing: one kept for every colour the words come in)
        LayoutJob { wrap: TextWrapping::no_max_width(), ..plain.job(s.clone()) }.hash(&mut h);
        (self.max.to_bits(), p.ctx().pixels_per_point().to_bits()).hash(&mut h);
        let (key, gen) = (h.finish(), egui::epaint::text::generation());
        {
            let mut k = KEPT.lock().unwrap();
            if k.0 != gen || k.1.len() > 4096 {
                *k = (gen, Default::default());
            }
            if let Some(v) = k.1.get(&key) {
                return v.clone();
            }
        }
        let v = self.breaks(p, s);
        let mut k = KEPT.lock().unwrap();
        if k.0 == gen {
            k.1.insert(key, v.clone());
        }
        v
    }
    fn breaks(&self, p: &Painter, s: String) -> String {
        let fits = |line: &str| p.ctx().fonts_mut(|x| x.layout_job(LayoutJob { wrap: TextWrapping::no_max_width(), ..self.job(line.to_string()) })).size().x <= self.max;
        let mut out = String::with_capacity(s.len() + 8);
        for (k, para) in s.split('\n').enumerate() {
            if k > 0 {
                out.push('\n');
            }
            let mut line: Option<String> = None;
            for word in para.split(' ') {
                line = Some(match line {
                    None => word.to_string(),
                    Some(l) if fits(&format!("{l} {word}")) => format!("{l} {word}"),
                    Some(l) => {
                        out.push_str(&l);
                        out.push('\n');
                        word.to_string()
                    }
                });
            }
            out.push_str(&line.unwrap_or_default());
        }
        out
    }
    pub fn width(&self, p: &Painter) -> f32 {
        self.galley(p).size().x
    }
    /// Its width as the page's browser takes it: the letter spacing after its last letter too (egui's is only between
    /// letters) — for buttons in a row, placed as the page places them.
    pub fn css_width(&self, p: &Painter) -> f32 {
        self.width(p) + self.trail()
    }
    /// The letter spacing the page's browser puts after its last letter (egui puts it only between letters).
    pub fn trail(&self) -> f32 {
        self.format().extra_letter_spacing
    }
    /// A space in these words' face, as the page's browser takes it: its own width and its letter spacing — the room
    /// between two pieces of words on one line with a space between them (after the first's css_width).
    pub fn space(&self, p: &Painter) -> f32 {
        let w = |s: &'static str| Txt { s, max: f32::INFINITY, wrap: false, ..self.clone() }.width(p);
        w("a a") - w("aa")
    }
    /// Drawn as the page's browser sets a line of it: `at` the line's top left, `lh` its height (for the app's size: a
    /// theme's size scales it) — its letters where Chrome puts them (css_top); its box back.
    pub fn line(&self, p: &Painter, at: Pos2, lh: f32) -> Rect {
        let y = css_top(&self.galley(p), at.y, Some(self.lh_for(lh)));
        self.paint(p, pos2(at.x, y), Align2::LEFT_TOP)
    }
    /// A line's height given for the app's size, for the size a theme sets these words in.
    pub fn lh_for(&self, lh: f32) -> f32 {
        scale_lh(lh, self.format().font_id.size, self.size)
    }
    /// Drawn with `al` of its box at `pos`; its box back.
    pub fn paint(&self, p: &Painter, pos: Pos2, al: Align2) -> Rect {
        let g = self.galley(p);
        let mut r = al.anchor_size(pos, g.size());
        // (one line of the mono face set in the middle of its place: as the page sets it in its line of 1.6 its size —
        // a pixel higher than egui's own centring, as often as not: css_top)
        if al.y() == egui::Align::Center && self.lh == 0. && self.fam == Fam::Mono && g.rows.len() == 1 {
            let lh = scale_lh(1.6 * self.size, g.job.sections.first().map_or(self.size, |s| s.format.font_id.size), self.size); // (its size from its own layout: lh_for's, made again, every frame)
            r = r.translate(vec2(0., css_top(&g, pos.y - 0.5 * lh, Some(lh)) - r.top()));
        }
        crate::themes::shadow(self, p, r.min, &g); // (a theme's shadow under them: themes.rs)
        if crate::themes::skew(self, p, r.min, &g) {
            return r; // (Redline's leaning words: themes.rs)
        }
        p.galley(r.min, g, self.col);
        r
    }
    /// The page's ghost words (.msg.ghost): clear letters, only a 1.5 px line round each in its colour — the poster
    /// face's own curves (fonts.rs); filled, a quarter as strong, if a letter isn't in that face, or the words aren't
    /// (the lyrics' face is the poster face only while Settings › Lyrics font is Poster).
    pub fn ghost(&self, p: &Painter, pos: Pos2, al: Align2) -> Rect {
        let g = self.galley(p);
        let r = al.anchor_size(pos, g.size());
        let poster = self.fam == Fam::Poster || self.fam == Fam::Lyr(0) && crate::fonts::now().name == "Poster";
        match poster.then(|| crate::fonts::outlines(&g, r.min, self.size)).flatten() {
            Some(lines) => p.extend(lines.into_iter().map(|l| Shape::closed_line(l, egui::Stroke::new(1.5, self.col)))),
            None => p.galley(r.min, g, self.col.gamma_multiply(0.26)),
        }
        r
    }
}

/// Words round a circle, as the page's ring (an SVG text on a path, r = 40 in a box of 100, spread to go all the way
/// round): `k` the box's size over 100, `size` the letters' in that box, from the left going clockwise, turned by `turn`.
// ponytail: letter by letter — a name in an Indian script isn't joined up on its ring; shaped runs when one is seen
pub fn ring(p: &Painter, c: Pos2, k: f32, words: &str, size: f32, col: Color32, turn: f32) {
    let letter = |ch: &str| txt(ch, size * k, Fam::Mono, col).w(500.).ls(0.).galley(p);
    let place = |turn: f32| {
        let glyphs: Vec<_> = words.chars().map(|ch| letter(&ch.to_string())).collect();
        let extra = (250. * k - glyphs.iter().map(|g| g.size().x).sum::<f32>()) / glyphs.len().max(1) as f32;
        let mut at = 0.;
        let mut placed = Vec::with_capacity(glyphs.len());
        for g in glyphs {
            let (gw, gh) = (g.size().x, g.size().y);
            let asc = g.rows.first().and_then(|r| r.glyphs.first()).map_or(gh * 0.8, |gl| gl.font_ascent);
            let a = std::f32::consts::PI + (at + gw * 0.5) / (40. * k) + turn;
            let mid = c + vec2(a.cos(), a.sin()) * (40. * k + asc - gh * 0.5);
            placed.push((g, mid, a + std::f32::consts::TAU / 4.));
            at += gw + extra;
        }
        placed
    };
    if crate::settings::phone_card() {
        // (a phone: drawn once, the picture turned — letters.rs's spun. The words' look: one letter laid out has it all —
        // its face, its size, its weight, as a theme has them —, but its colour, put on as it's shown)
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let f = letter("N").job.sections[0].format.clone();
        (words, &f.font_id, &f.coords, k.to_bits(), p.pixels_per_point().to_bits(), egui::epaint::text::generation()).hash(&mut h);
        if crate::letters::spun(p, c, h.finish(), || place(0.), col, turn) {
            return;
        }
    }
    let placed = place(turn);
    // (each letter's outline at its angle, as the page's: letters.rs)
    if !crate::letters::ring(p, c, &placed, col) {
        for (g, mid, a) in placed {
            let wh = g.size();
            p.add(egui::epaint::TextShape::new(mid - wh * 0.5, g, col).with_angle_and_anchor(a, Align2::CENTER_CENTER));
        }
    }
}

/// A wrapped galley's rows, each what of `s` (what was laid out) is on it: its glyphs read back where they say its
/// letters as written; where they don't — a right-to-left word's are in the order they're drawn, a cluster's marks all
/// say its first letter — its words, row by row (a word broken across two rows, the first one's).
pub fn rows(g: &Galley, s: &str) -> Vec<String> {
    let read: Vec<String> = g.rows.iter().map(|r| r.glyphs.iter().map(|g| g.chr).collect::<String>().trim_end().to_string()).collect();
    let bare = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if bare(&read.concat()) == bare(s) {
        return read;
    }
    let mut words = s.split_whitespace();
    let mut open = false; // (the row before ended inside a word)
    g.rows
        .iter()
        .map(|r| {
            let gs = &r.glyphs;
            let n = (0..gs.len()).filter(|&i| !gs[i].chr.is_whitespace() && if i == 0 { !open } else { gs[i - 1].chr.is_whitespace() }).count();
            open = !r.ends_with_newline && gs.last().is_some_and(|x| !x.chr.is_whitespace());
            words.by_ref().take(n).collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// Words in the poster face, broken into lines none wider than `w` (in a word only when the word alone is too long):
/// each line's words as written (rows) — read back from its glyphs, a Hindi heading's vowel signs said the letter before
/// them, "मेरी सूची" drawn as "ममरर ससचच".
pub fn poster_lines(p: &Painter, s: &str, size: f32, w: f32) -> Vec<String> {
    rows(&txt(s, size, Fam::Poster, Color32::WHITE).ls(0.005).wrap(w).galley(p), s)
}

/// Those lines drawn from `pos` (the first one's top left), each on a line of the page's own height (`lh` ems).
pub fn poster(p: &Painter, pos: Pos2, lines: &[String], size: f32, col: Color32, lh: f32) {
    for (i, line) in lines.iter().enumerate() {
        txt(line, size, Fam::Poster, col).ls(0.005).line(p, pos2(pos.x, pos.y + i as f32 * lh * size), lh * size); // (its letters where the page's are)
    }
}

/// How tall a galley's lines are as the page's browser takes them: its rows times its line height (egui makes each
/// row a whole pixel tall; one with no line height of its own: its size).
pub fn css_h(g: &Galley) -> f32 {
    g.job.sections.first().and_then(|s| s.format.line_height).map_or(g.size().y, |lh| g.rows.len() as f32 * lh)
}

/// A galley's rows its line height apart, as the page's browser sets lines (each one's top to the pixel): egui makes
/// each row a whole pixel tall (17 for 16.8), so a note of six rows ran a pixel long, every row below it too.
fn chrome_rows(g: Arc<Galley>) -> Arc<Galley> {
    let Some(lh) = g.job.sections.first().and_then(|s| s.format.line_height).filter(|lh| lh.fract() != 0.) else { return g };
    if g.rows.len() < 2 || g.job.sections.iter().any(|s| s.format.line_height != Some(lh)) {
        return g;
    }
    let mut g = Arc::unwrap_or_clone(g); // (egui's cache keeps its own)
    let (y0, n) = (g.rows[0].pos.y, g.rows.len());
    let moved = y0 + ((n - 1) as f32 * lh).round() - g.rows[n - 1].pos.y;
    for (i, r) in g.rows.iter_mut().enumerate() {
        r.pos.y = y0 + (i as f32 * lh).round();
    }
    g.rect.max.y = g.rect.min.y + n as f32 * lh;
    g.mesh_bounds.max.y += moved;
    Arc::new(g)
}

/// A line's height for words a theme sets at `size` for the app's `own`: the page's line-heights are the size times a
/// number (a theme's own: themes.rs).
fn scale_lh(lh: f32, size: f32, own: f32) -> f32 {
    if size == own { lh } else { lh * size / own * crate::themes::lh_k() }
}

/// Where a galley's top goes for its first line's letters to sit where Chrome puts them: `top` that line's top, `lh` its
/// height (None: the galley's own, else the face's natural one). Chrome takes the face's ascent and descent each to a
/// whole pixel and rounds the leading's upper half down (Blink's CalculateLeadingSpace); egui centres it unrounded — a
/// pixel lower, as often as not.
pub fn css_top(g: &Galley, top: f32, lh: Option<f32>) -> f32 {
    // (a letter of the face itself, not of one standing in for it — an arrow, an emoji: egui sets those a little apart)
    let own = |gl: &&egui::epaint::text::Glyph| gl.font_face_ascent == gl.font_ascent && gl.font_face_height == gl.font_height;
    let Some((row, gl)) = g.rows.first().and_then(|r| Some((r, r.glyphs.iter().find(own).or(r.glyphs.first())?))) else { return top };
    let (asc, desc) = (gl.font_ascent.round(), (gl.font_height - gl.font_ascent).round());
    let lh = lh.or_else(|| g.job.sections.first()?.format.line_height).unwrap_or(asc + desc);
    (top + ((lh - asc - desc) * 0.5).floor() + asc).round() - row.pos.y - gl.pos.y
}

/// Several pieces of words on one line, one after the other from `pos` (its left, the line's middle), `gap` after each
/// one's width as the page's browser takes it (css_width: a flex gap, or a space — Txt::space); the line's box back.
pub fn row(p: &Painter, pos: Pos2, parts: &[Txt], gap: f32) -> Rect {
    let mut x = pos.x;
    let mut r = Rect::from_min_size(pos, vec2(0., 0.));
    for t in parts {
        let b = t.paint(p, pos2(x, pos.y), Align2::LEFT_CENTER);
        x = b.right() + t.trail() + gap;
        r = r.union(b);
    }
    r
}

/// A place to press: its response, ringed while it has the keys.
pub fn hit(ui: &mut Ui, id: &str, rect: Rect, name: &str) -> Response {
    let r = ui.interact(crate::place::to(rect), egui::Id::unique(id), Sense::click()); // (in a part of the song's page that's moved: there — place.rs)
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    keyring(ui, &r, name);
    r
}

/// (where the ring's colour is kept for the frame — the mood's: kbd.rs — and what has the keys, for the tests' log)
pub const RING: &str = "kb-ring";

/// What has the keys (Tab, the arrows): the page's ring round it, 2 px of the mood's colour 3 px out (`.kb
/// :focus-visible`). A press of the mouse never gives a button the keys here, so it shows only when keys are used. (egui's
/// own record of what has them: Response::has_focus asks the window to be in front too — a browser's ring stays.)
pub fn keyring(ui: &Ui, r: &Response, name: &str) {
    if !ui.ctx().memory(|m| m.has_focus(r.id)) {
        return;
    }
    let ctx = ui.ctx();
    let a = ring_colour(ctx);
    let at = crate::place::from(r.rect);
    if at.is_positive() && a != Color32::TRANSPARENT {
        let round = if at.height() <= 44. { crate::themes::look::ends(at).min(at.height() * 0.5) } else { 12. } + 3.; // (a pill's, a disc's: round — or a box's —; a row's: its corners)
        ui.painter().rect_stroke(at.expand(3.), round, egui::Stroke::new(2., a), egui::StrokeKind::Outside);
    }
    keys_note(ctx, r, name);
}

fn ring_colour(ctx: &egui::Context) -> Color32 {
    ctx.data(|d| d.get_temp::<Color32>(egui::Id::unique(RING))).unwrap_or(Color32::TRANSPARENT)
}

/// Going round by Tab (the page's .kb): the rings, and the lights of what has the keys, shown.
pub fn tabbing(ctx: &egui::Context) -> bool {
    ring_colour(ctx) != Color32::TRANSPARENT
}

/// What has the keys, noted (the log; a scrolled list's row it's in brought into view: keys_came) — a ringed control's
/// (keyring), and what has them with no ring (a heading, a text field).
pub fn keys_note(ctx: &egui::Context, r: &Response, name: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(RING), (r.id, name.to_string(), r.rect)));
}

/// A row of buttons ending at `right`, `gap` apart (their widths, in order): each one's right side — placed from the
/// right, so they can be made from the left, the order Tab goes through them (the page's).
pub fn from_right(widths: &[f32], right: f32, gap: f32) -> Vec<f32> {
    let mut x = right;
    let mut out: Vec<f32> = widths
        .iter()
        .rev()
        .map(|w| {
            x -= w + gap;
            x + w + gap
        })
        .collect();
    out.reverse();
    out
}

/// A box's heading, where the keys go as it opens (the page's h2 tabindex="-1"): no ring, as the page's.
pub fn heading(ui: &Ui, id: &str, rect: Rect, words: &str) -> Response {
    let r = ui.interact(rect, egui::Id::unique(id), Sense::focusable_noninteractive());
    if ui.ctx().memory(|m| m.has_focus(r.id)) {
        keys_note(ui.ctx(), &r, words);
    }
    r
}

/// What has the keys, as far as this frame has drawn (ring's record): taken before a row of a scrolled list is drawn,
/// to tell after it whether the keys came to it (keys_came).
pub fn keys_at(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data(|d| d.get_temp::<(egui::Id, String, Rect)>(egui::Id::unique(RING))).map(|k| k.0)
}

/// After a row of a scrolled list: the keys have just come to it (Tab, Shift+Tab, the arrows) — the row just past
/// either edge of the list is drawn too, unseen, so they can — `before` being keys_at before it was drawn.
pub fn keys_came(ctx: &egui::Context, before: Option<egui::Id>) -> bool {
    let now = keys_at(ctx);
    now != before && now.is_some_and(|id| ctx.memory(|m| m.has_focus(id) && !m.had_focus_last_frame(id)))
}

/// How far a list scrolls to bring a row (`r`) whole into its `view`.
pub fn into_view(r: Rect, view: Rect) -> f32 {
    (r.bottom() - view.bottom()).max(0.) - (view.top() - r.top()).max(0.)
}

/// The painter for what's lifted or grown out of its place `at` (to `now`: under the pointer, pressed) in a list cut at
/// `p`'s edges: it's drawn whole, past an edge as far as it came out of its place there — the user's word of the
/// Gallery's cards, 22 Dec: "when i hover over them they chip out on the top" —; as its place goes under that edge, cut
/// with it again.
pub fn whole(p: &Painter, at: Rect, now: Rect) -> Painter {
    let c = p.clip_rect();
    // (a side's room: how far it came out of its place there, less how far its place is from that edge, in or under it)
    let room = |out: f32, gap: f32| (out - gap.abs()).max(0.);
    let mut w = p.clone();
    w.set_clip_rect(Rect::from_min_max(
        c.min - vec2(room(at.left() - now.left(), at.left() - c.left()), room(at.top() - now.top(), at.top() - c.top())),
        c.max + vec2(room(now.right() - at.right(), c.right() - at.right()), room(now.bottom() - at.bottom(), c.bottom() - at.bottom())),
    ));
    w
}

/// A box that holds the keys while it's up (the page's modal dialog): what's pressed in it goes in a layer of its own,
/// over the rest, and nothing under it can be pressed, have the keys or be Tabbed to (egui's modal layer: from the box's
/// next frame on). Its Ui, for what's pressed in it.
pub fn modal(ui: &mut Ui, id: &str) -> Ui {
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(("modal", id)));
    ui.ctx().memory_mut(|m| m.set_modal_layer(layer));
    ui.new_child(egui::UiBuilder::new().layer_id(layer))
}

/// A slider that has the keys (the page's range input): the arrows a step, Page Up and Down `page`, Home and End its ends
/// (±1e9: its owner clamps it), egui's own moving of the keys by the arrows put aside while it has them. How far it moved.
pub fn slider_keys(ui: &Ui, r: &Response, step: f32, page: f32) -> f32 {
    if !r.has_focus() {
        return 0.;
    }
    let ctx = ui.ctx();
    ctx.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
    ctx.input_mut(|i| {
        use egui::Key::*;
        let mut d = 0.;
        for (k, s) in [(ArrowRight, step), (ArrowUp, step), (ArrowLeft, -step), (ArrowDown, -step), (PageUp, page), (PageDown, -page), (Home, -1e9), (End, 1e9)] {
            if i.consume_key(egui::Modifiers::NONE, k) {
                d += s;
            }
        }
        d
    })
}

/// A quiet shade behind the controls, so a button reads on any background (the user's "the search button is not even
/// visible"): `col` going from `top` to `bottom` see-through down `r`, eased so it has no edge; on a dark picture it is
/// not seen, on a bright one it takes the glare down. The mood's own deep colour, a touch darker.
pub fn scrim(p: &Painter, r: Rect, col: Color32, top: f32, bottom: f32) {
    const N: usize = 12;
    let mut m = Mesh::default();
    for i in 0..=N {
        let k = i as f32 / N as f32;
        let e = k * k * (3. - 2. * k); // (smoothstep: the shade's slope is 0 at both ends)
        let c = fade(col, top + (bottom - top) * e);
        let y = r.top() + r.height() * k;
        m.vertices.push(Vertex { pos: pos2(r.left(), y), uv: WHITE_UV, color: c });
        m.vertices.push(Vertex { pos: pos2(r.right(), y), uv: WHITE_UV, color: c });
        if i > 0 {
            let b = (i * 2) as u32;
            m.indices.extend_from_slice(&[b - 2, b - 1, b, b - 1, b + 1, b]);
        }
    }
    p.add(Shape::mesh(m));
}

/// The page's round button (.icon-btn, .skip, the header's): a quiet disc under the pointer. Back: its response, and
/// the colour its icon takes (the ink at 72 %, whole under the pointer; faint when it can't be pressed).
pub fn round(ui: &mut Ui, th: &Th, id: &str, c: Pos2, d: f32, name: &str, on: bool) -> (Response, Color32) {
    if !on {
        let r = ui.interact(crate::place::to(Rect::from_center_size(c, vec2(d, d))), egui::Id::unique(id), Sense::hover());
        return (r, th.ink(0.72 * 0.22));
    }
    let r = hit(ui, id, Rect::from_center_size(c, vec2(d, d)), name);
    let keys = tabbing(ui.ctx()) && ui.ctx().memory(|m| m.has_focus(r.id)); // (lit with the keys on it too, going round by Tab)
    let h = crate::screen::css(ui.ctx(), egui::Id::unique((id, "h")), r.hovered() || keys, 0.2, crate::island::EASE); // (.icon-btn's .2 s, CSS's ease)
    // (square in some themes: themes/look.rs)
    if h > 0. {
        crate::themes::look::round_back(ui.painter(), th, c, d, h);
    }
    (r, th.ink(0.72 + 0.28 * h))
}

/// `round` pressed, and lit, only inside `clip`: a row's button half out of its list isn't pressed on what's past the
/// list's edge (the clip set and put back, not a scope of its own: that would move the ids of what comes after it).
#[allow(clippy::too_many_arguments)]
pub fn round_in(ui: &mut Ui, clip: Rect, th: &Th, id: &str, c: Pos2, d: f32, name: &str, on: bool) -> (Response, Color32) {
    let all = ui.clip_rect();
    ui.set_clip_rect(clip.intersect(all));
    let r = round(ui, th, id, c, d, name, on);
    ui.set_clip_rect(all);
    r
}

/// `round` made to fit words: under the pointer a pill as wide as `r`, a disc where `r` is square — round's own, the same
/// press and the same ease (the header's tools by their names: Settings › Top buttons). Its response.
pub fn pill(ui: &mut Ui, th: &Th, id: &str, r: Rect, name: &str) -> Response {
    let hr = hit(ui, id, r, name);
    let keys = tabbing(ui.ctx()) && ui.ctx().memory(|m| m.has_focus(hr.id));
    let h = crate::screen::css(ui.ctx(), egui::Id::unique((id, "h")), hr.hovered() || keys, 0.2, crate::island::EASE);
    if h > 0. {
        crate::themes::look::pill_back(ui.painter(), th, r, h);
    }
    hr
}

pub fn mmss(s: f64) -> String {
    let s = s.max(0.) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// Rings about `c`, each (its radius, its colour), blended from one to the next — a disc when the first radius is 0, soft
/// at its edge when the last colour is clear. pic: a picture over it (its square, turned by an angle, filling a radius) —
/// a cover just come fading in where it is (smooth.rs), drawn from its copy nearest the size it's shown (screen.rs's level:
/// a 300 cover squeezed into the 54 px play button sparkled). Sides enough that its edge strays from a true circle by a
/// tenth of a pixel at most, the record's too.
pub fn disc(p: &Painter, c: Pos2, pic: Option<(TextureId, Rect, f32, f32)>, rings: &[(f32, Color32)]) {
    let most = rings.iter().fold(0f32, |a, r| a.max(r.0)) * p.pixels_per_point();
    let n = (std::f32::consts::PI * (5. * most).sqrt()).ceil().max(48.) as u32;
    let mut m = pic.map_or_else(Mesh::default, |t| Mesh::with_texture(crate::screen::level(p, t.0, t.1, 2. * t.3)));
    let seen = pic.map_or(1., |t| crate::smooth::seen(t.0));
    for &(r, color) in rings {
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let uv = pic.map_or(WHITE_UV, |(_, uv, turn, full)| uv.center() + vec2((a - turn).cos() * uv.width(), (a - turn).sin() * uv.height()) * 0.5 * (r / full).min(1.));
            m.vertices.push(Vertex { pos: c + vec2(a.cos(), a.sin()) * r, uv, color: color.gamma_multiply(seen) });
        }
    }
    for b in 0..rings.len() as u32 - 1 {
        for i in 0..n {
            let (j, o, q) = ((i + 1) % n, b * n, (b + 1) * n);
            m.add_triangle(o + i, q + i, q + j);
            m.add_triangle(o + i, q + j, o + j);
        }
    }
    p.add(Shape::mesh(m));
}

/// A record's grooves about `c`, out to `r`: a line a point wide each three points from the middle. On a phone one round
/// sheet with them across it — each a soft-edged line as drawn, but a hundred corners in all, not ten thousand.
pub fn grooves(p: &Painter, c: Pos2, r: f32) {
    const FROM: f32 = 2.5;
    const STEP: f32 = 3.;
    let col = Color32::from_rgb(0x22, 0x1d, 0x1d);
    if !crate::settings::phone_card() {
        let mut g = FROM;
        while g < r {
            p.circle_stroke(c, g, Stroke::new(1., col));
            g += STEP;
        }
        return;
    }
    if r <= FROM {
        return;
    }
    // (one line and the gap to the next, over and over from the middle out: how much of a pixel it covers there)
    let (id, ppp) = (egui::Id::unique("grooves"), p.pixels_per_point());
    let kept = p.ctx().data(|d| d.get_temp::<(f32, egui::TextureHandle)>(id)).filter(|k| k.0 == ppp);
    let tex = kept.map(|k| k.1).unwrap_or_else(|| {
        const N: usize = 96;
        let px = (0..N).map(|i| Color32::from_white_alpha((((0.5 - ((i as f32 + 0.5) / N as f32 * STEP - FROM).abs()) * ppp + 0.5).clamp(0., 1.) * 255.).round() as u8)).collect();
        let t = p.ctx().load_texture("grooves", egui::ColorImage::new([N, 1], px), egui::TextureOptions::LINEAR_REPEAT);
        p.ctx().data_mut(|d| d.insert_temp(id, (ppp, t.clone())));
        t
    });
    let out = FROM + STEP * (((r - FROM) / STEP).ceil() - 1.) + 1.; // (past the last one, before the next would be)
    const N: u32 = 128;
    let mut m = Mesh::with_texture(tex.id());
    m.vertices.push(Vertex { pos: c, uv: pos2(0., 0.5), color: col });
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        m.vertices.push(Vertex { pos: c + vec2(a.cos(), a.sin()) * out, uv: pos2(out / STEP, 0.5), color: col });
        m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    p.add(Shape::mesh(m));
}

/// A small disc whose colours go round it (the page's conic-gradient: from the top, clockwise), turned by an angle.
pub fn conic(p: &Painter, c: Pos2, r: f32, cols: &[Color32], turn: f32) {
    const N: u32 = 48;
    let mut m = Mesh::default();
    for (rr, k) in [(0.2, 1.), (r - 0.5, 1.), (r + 0.5, 0.)] {
        for i in 0..N {
            let f = i as f32 / N as f32 * (cols.len() - 1) as f32;
            let at = (f as usize).min(cols.len() - 2);
            let a = i as f32 / N as f32 * std::f32::consts::TAU + turn - std::f32::consts::FRAC_PI_2;
            m.colored_vertex(c + vec2(a.cos(), a.sin()) * rr, fade(mix(cols[at], cols[at + 1], f - at as f32), k));
        }
    }
    for b in 0..2 {
        for i in 0..N {
            let (j, o, q) = ((i + 1) % N, b * N, (b + 1) * N);
            m.add_triangle(o + i, q + i, q + j);
            m.add_triangle(o + i, q + j, o + j);
        }
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    // (a big heading's lines say its words as written: a Hindi one's vowel signs read back from its glyphs said the letter
    // before them — "मेरी सूची" drawn as "ममरर ससचच" —; an English one's lines as before, broken where they were)
    #[test]
    fn a_hindi_heading_keeps_its_letters() {
        use eframe::egui::{Context, FontFamily, LayerId, RawInput};
        use eframe::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
        let ctx = Context::default();
        crate::fonts::install(&ctx, None);
        // (the poster face has no Hindi: the app's comes from the system's faces, which tests haven't — a Hindi face of the
        // app's own in its place, after the poster's)
        let deva = crate::fonts::opened("AnekDevanagari-800-w75-devanagari.woff2").expect("built in");
        ctx.add_font(FontInsert::new("deva", deva, vec![InsertFontFamily { family: FontFamily::Name("poster".into()), priority: FontPriority::Lowest }]));
        let _ = ctx.run_pass(RawInput::default(), |_| {});
        let _ = ctx.run_pass(RawInput::default(), |ctx| {
            let p = ctx.layer_painter(LayerId::background());
            assert_eq!(super::poster_lines(&p, "मेरी सूची", 80., 2000.), ["मेरी सूची"]);
            let two = super::poster_lines(&p, "मेरी सूची मेरी सूची मेरी सूची", 80., 500.);
            assert!(two.len() > 1 && two.join(" ") == "मेरी सूची मेरी सूची मेरी सूची", "{two:?}");
            let en = super::poster_lines(&p, "LATE NIGHT DRIVE SONGS", 80., 500.);
            assert!(en.len() > 1 && en.join(" ") == "LATE NIGHT DRIVE SONGS", "{en:?}");
        });
    }

    // (the phone's layout: never at a desktop's sizes — those stay exactly as they were —, always at a phone's, either way up)
    #[test]
    fn phone_layout_only_at_a_phones_sizes() {
        for (w, h) in [(960., 600.), (1200., 750.), (1280., 800.), (1920., 1080.), (900., 560.), (768., 480.)] {
            assert!(!super::phone(w, h) || cfg!(target_os = "android"), "{w}x{h}");
        }
        for (w, h) in [(412., 915.), (360., 780.), (480., 1040.), (915., 412.), (640., 400.)] {
            assert!(super::phone(w, h), "{w}x{h}");
        }
        assert!(super::upright(412., 915.) && !super::upright(915., 412.));
    }

    // (lifted or grown at a list's edge: drawn whole; far from it, or gone under it, cut where the list is)
    #[test]
    fn lifted_whole_at_a_lists_edge() {
        use eframe::egui::{pos2, vec2, Context, LayerId, Painter, Rect};
        let list = Rect::from_min_max(pos2(0., 100.), pos2(400., 500.));
        let p = Painter::new(Context::default(), LayerId::background(), list);
        let clip = |top: f32, up: f32| {
            let at = Rect::from_min_size(pos2(10., top), vec2(100., 60.));
            super::whole(&p, at, at.translate(vec2(0., -up))).clip_rect()
        };
        assert_eq!(clip(100., 3.).top(), 97.); // (the first row's card, lifted 3: all of it)
        assert_eq!(clip(101., 3.).top(), 98.);
        assert_eq!(clip(150., 3.), list); // (further down: the list as it is)
        assert_eq!(clip(99., 3.).top(), 98.); // (going under the edge: cut with it again)
        assert_eq!(clip(90., 3.), list);
        assert_eq!(clip(100., 0.), list); // (at rest)
        let r = |right: f32| super::whole(&p, Rect::from_min_max(pos2(380., 200.), pos2(398., 260.)), Rect::from_min_max(pos2(380., 200.), pos2(398. + right, 260.))).clip_rect();
        assert_eq!((r(7.).right(), r(1.).right()), (405., 400.)); // (grown 7 past its place, 2 from the edge: 5 past it)
    }
}
