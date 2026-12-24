// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The search line atop the mood menu, Settings and the Equalizer (the user's: "add search in the mood, settings, equilizer
// sections"): as home's Search — a line with the magnifier at its left, lit while it's typed in, no box, no glow. What's
// typed lives here, per panel, and goes when the panel closes; each panel filters what it shows by it (settings.rs, eq.rs).
// Esc clears it before it closes the panel; Ctrl+F puts the typing in it, and so does a letter typed (takes).
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{icons, Panel};
use eframe::egui::{self, pos2, Align2, Rect, Stroke};
use std::collections::HashMap;
use std::sync::Mutex;

/// How tall the line stands, and the room it takes in its panel.
pub const H: f32 = 34.;

/// How long a row stays lit once jumped to (seconds), and how long it waits first (the pages gliding to it).
const LIT: (f32, f32, f32) = (0.3, 0.2, 2.2);

#[derive(Clone, Default)]
struct St {
    q: String,
    last: String, // (the words as the last frame had them: a change takes the pages back to the first)
    seen: u64,    // (the pass it was drawn in last: a gap says the panel was closed in between)
    n: usize,     // (how many it found, as the panel counted)
    lit: Option<(String, f64)>,
    row: Option<(f32, f32)>, // (where the a found row's section line and name were drawn last: the tests' log)
}

fn id(key: &str) -> egui::Id {
    egui::Id::unique(("pfind", key.to_string()))
}

fn st(ctx: &egui::Context, key: &str) -> St {
    ctx.data(|d| d.get_temp::<St>(id(key))).unwrap_or_default()
}

fn put(ctx: &egui::Context, key: &str, s: St) {
    ctx.data_mut(|d| d.insert_temp(id(key), s));
}

/// The header row beside Back (`at` its top left, `w` wide): Back's own height, `H` tall up from its baseline — the
/// search goes after Back and an upright hairline (`line`'s `back`).
pub fn beside_back(at: eframe::egui::Pos2, w: f32) -> Rect {
    let bottom = at.y + crate::settings::back_h();
    Rect::from_min_max(pos2(at.x, bottom - H), pos2(at.x + w, bottom))
}

/// The panel's key here, if it has a line.
pub fn key_of(p: Option<Panel>) -> Option<&'static str> {
    match p? {
        Panel::Settings => Some("settings"),
        Panel::Moods => Some("moods"),
        Panel::Eq => Some("eq"),
        _ => None,
    }
}

/// Whether `name` is what `words` (lower case, as `begin` gives them) look for: every word of them in it, case aside,
/// or near enough to one of its words (a slip of a letter in a word of 5 or more, two in one of 7 or more).
pub fn has(name: &str, words: &str) -> bool {
    let n = name.to_lowercase();
    words.split_whitespace().all(|w| word_in(&n, w))
}

/// One typed word in `n` (lower case already): in it as typed, or a word of it (or its start) a slip or two away.
fn word_in(n: &str, w: &str) -> bool {
    if n.contains(w) {
        return true;
    }
    let w: Vec<char> = w.chars().collect();
    let slips = match w.len() {
        0..=4 => return false,
        5..=6 => 1,
        _ => 2,
    };
    n.split(|c: char| !c.is_alphanumeric()).any(|t| {
        let t: Vec<char> = t.chars().collect();
        t.len() + slips >= w.len() && (apart(&w, &t) <= slips || apart(&w, &t[..t.len().min(w.len())]) <= slips)
    })
}

/// How many letters apart two words are (put in, left out, changed, or two side by side swapped).
fn apart(a: &[char], b: &[char]) -> usize {
    let (mut old, mut row): (Vec<usize>, Vec<usize>) = (vec![0; b.len() + 1], (0..=b.len()).collect());
    for i in 0..a.len() {
        let mut next = vec![i + 1; b.len() + 1];
        for j in 0..b.len() {
            next[j + 1] = (row[j] + (a[i] != b[j]) as usize).min(next[j] + 1).min(row[j + 1] + 1);
            if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
                next[j + 1] = next[j + 1].min(old[j - 1] + 1);
            }
        }
        (old, row) = (row, next);
    }
    row[b.len()]
}

/// How well a row answers `words`: none when it doesn't; more for the words in its name (`name`), less for those only in
/// its section, choices or everyday words (`rest`, slips allowed) or its note (`note`, as typed: long prose has every
/// near word) — the best shown first.
pub fn score(name: &str, rest: &str, note: &str, words: &str) -> Option<u32> {
    let (n, all, note) = (name.to_lowercase(), format!("{name} {rest}").to_lowercase(), note.to_lowercase());
    if !words.split_whitespace().all(|w| word_in(&all, w) || note.contains(w)) {
        return None;
    }
    let exact = (n == words) as u32 * 100;
    Some(exact + words.split_whitespace().map(|w| if n.contains(w) { 10 } else if word_in(&n, w) { 6 } else { 1 }).sum::<u32>())
}

/// The panel drawn once more: what's typed (trimmed, in lower case; none when the panel was closed since it was last
/// drawn), and whether it changed since the frame before.
pub fn begin(ctx: &egui::Context, key: &str) -> (String, bool) {
    begin_keep(ctx, key, false)
}

/// `begin`; `keep`: what's typed kept while the panel was closed (Settings' find box: knobs/setpanel.rs).
pub fn begin_keep(ctx: &egui::Context, key: &str, keep: bool) -> (String, bool) {
    let now = ctx.cumulative_pass_nr();
    let mut s = st(ctx, key);
    if now > s.seen + 1 {
        s = St { lit: s.lit, q: if keep { s.q } else { String::new() }, ..St::default() }; // (a row lit as the panel opens — Settings' search opening the mood menu's — kept)
    }
    s.seen = now;
    // (in lower case, its dashes and slashes spaces: "ai-karaoke", "skip back/forward")
    let words = s.q.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '%' { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let changed = words != s.last;
    s.last = words.clone();
    put(ctx, key, s);
    (words, changed)
}

/// What the panel found (for the tests' log, and "nothing found").
pub fn found(ctx: &egui::Context, key: &str, n: usize) {
    let mut s = st(ctx, key);
    s.n = n;
    put(ctx, key, s);
}

/// The tests' log: the open panel's words and how many it found.
pub fn log(ctx: &egui::Context, p: Option<Panel>) -> Option<String> {
    let key = key_of(p)?;
    let s = st(ctx, key);
    Some(format!("   find {key} {:?} | found {}{}", s.q, s.n, s.row.filter(|_| !s.q.is_empty()).map_or(String::new(), |(a, b)| format!(" | find row | section bottom {a:.1} | name top {b:.1}"))))
}

/// Esc: what's typed is cleared (true), else nothing and the panel closes as before (false).
pub fn esc(ctx: &egui::Context, p: Option<Panel>) -> bool {
    let Some(key) = key_of(p) else { return false };
    if key == "settings" && crate::settings::row_menu_shut(ctx) {
        return true; // (a row's menu open — Hide, Pin —: it closes first)
    }
    let mut s = st(ctx, key);
    let had = !s.q.is_empty();
    s.q.clear();
    put(ctx, key, s);
    had
}

/// A row jumped to: what's typed cleared, the row lit once the pages have glided to it, and the pages told to go there.
pub fn jump(ctx: &egui::Context, key: &str, label: &str) {
    let mut s = st(ctx, key);
    s.q.clear();
    s.lit = Some((label.to_string(), ctx.input(|i| i.time)));
    put(ctx, key, s);
    crate::swipe::want(label);
    ctx.request_repaint();
}

/// How lit the row `label` is (0 to 1): up, held, and down again, over its place — a plain fill, no glow.
pub fn lit(ctx: &egui::Context, key: &str, label: &str) -> f32 {
    let Some((_, t0)) = st(ctx, key).lit.filter(|(l, _)| l == label) else { return 0. };
    let t = (ctx.input(|i| i.time) - t0) as f32;
    let (wait, rise, end) = LIT;
    let k = if t < wait {
        0.
    } else if t < wait + rise {
        (t - wait) / rise
    } else {
        ((end - t) / (end - wait - rise)).clamp(0., 1.)
    };
    if t < end {
        ctx.request_repaint();
    }
    k
}

/// A set of choices kept as one slice for as long as the app runs (a row's choices, filtered: one entry per distinct set).
pub fn names(v: Vec<&'static str>) -> &'static [&'static str] {
    static KEPT: Mutex<Option<HashMap<Vec<&'static str>, &'static [&'static str]>>> = Mutex::new(None);
    let mut g = KEPT.lock().unwrap();
    g.get_or_insert_with(HashMap::new).entry(v.clone()).or_insert_with(|| Box::leak(v.into_boxed_slice()))
}

/// The line itself, across the header row `r` (as tall as `H`; its baseline the row's hairline): true when Enter was
/// pressed in it. `back`: Back's width when Back is at the row's left (the search then after it and an upright hairline);
/// `up`: how far the panel has faded in (the painter comes faded already; the typed words are faded by it here).
/// All of it in the rows' own label face: the hint, the words typed (shown in capitals, a letter for a letter), the count.
#[allow(clippy::too_many_arguments)]
pub fn line(ui: &mut egui::Ui, p: &egui::Painter, th: &Th, icons: &mut icons::Icons, key: &'static str, r: Rect, back: Option<f32>, hint: &str, up: f32) -> bool {
    let ctx = ui.ctx().clone();
    let fid = egui::Id::unique(("pfind-box", key));
    let (cy, base) = (r.bottom() - 0.5 * crate::settings::back_h() - 2., r.bottom() - 1.5); // (centred on Back's own words)
    let from = back.map_or(r.left(), |b| r.left() + b + 29.); // (Back, 14, the upright hairline, 14)
    let mut s = st(&ctx, key);
    let focus = ctx.memory(|m| m.has_focus(fid));
    let words = !s.q.is_empty();
    let ease = |id: &str, on: bool, t: f32| ctx.animate_bool_with_time_and_easing(egui::Id::unique(("pfind", key, id.to_string())), on, crate::cursor::secs(t), egui::emath::easing::cubic_out);
    let lit = ease("lit", focus, 0.3);
    let hint_k = ease("hint", !words, 0.15);
    // (Ctrl F's keycap out, then the count in: one after the other in the same place, 0.2 s each)
    let swap = ease("count", focus || words, 0.4);
    let (cap_k, count_k) = ((1. - 2. * swap).max(0.), (2. * swap - 1.).max(0.));
    let xk = ease("x", words, 0.2);
    // (one hairline under the whole row — Back's short accent line on top of it —; the upright one between Back and the search)
    p.hline(r.x_range(), base, Stroke::new(1., th.hair()));
    if back.is_some() {
        p.vline(from - 14.5, cy - 7.0..=cy + 7., Stroke::new(1., th.hair()));
    }
    // (typed in: an accent line grows over it from the magnifier; words left in it and the typing gone: held, quieter)
    let len = ease("len", focus || words, 0.3);
    if len > 0.001 {
        p.hline(from..=from + (r.right() - from) * len, base, Stroke::new(1.5, fade(th.a, 0.4 + 0.6 * lit)));
    }
    icons.paint(p, &icons::SEARCH, pos2(from + 7.5, cy), 15., ui::mix(th.ink(0.45), th.a, if words { 1. } else { lit }));
    // the right end: Ctrl F's keycap at rest; the count once it's typed in, and × to clear what's typed
    fn small(s: &str, c: egui::Color32) -> ui::Txt<'_> {
        txt(s, 9., Fam::Mono, c).ls(0.08).up()
    }
    let mut right = r.right();
    let x = if xk > 0.001 {
        let xr = Rect::from_center_size(pos2(right - 6., cy), egui::vec2(18., 18.));
        let hx = (xk > 0.5).then(|| ui.interact(xr, egui::Id::unique(("pfind-x", key)), egui::Sense::click()));
        let over = hx.as_ref().is_some_and(|h| h.hovered());
        if over {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (c, d) = (fade(if over { th.ink } else { th.ink(0.6) }, xk), 3.9);
        p.line_segment([xr.center() - egui::vec2(d, d), xr.center() + egui::vec2(d, d)], Stroke::new(1.2, c));
        p.line_segment([xr.center() + egui::vec2(-d, d), xr.center() + egui::vec2(d, -d)], Stroke::new(1.2, c));
        right -= 22. * xk;
        hx.is_some_and(|h| h.clicked())
    } else {
        false
    };
    let said = if s.n == 0 { "None found".to_string() } else { format!("{} found", s.n) };
    let mut end = right;
    if cap_k > 0.001 && !cfg!(target_os = "android") { // (no keys on a phone: the page hides its kbd on a touch screen)
        let cap = small("Ctrl F", th.ink(0.3));
        let kr = Rect::from_min_max(pos2(right - cap.css_width(p) - 10., cy - 7.5), pos2(right, cy + 7.5));
        let mut kp = p.clone();
        kp.multiply_opacity(cap_k);
        kp.rect_stroke(kr, 3., Stroke::new(1., th.ink(0.3)), egui::StrokeKind::Inside);
        cap.paint(&kp, kr.center(), Align2::CENTER_CENTER);
        end = kr.left();
    }
    if count_k > 0.001 {
        let t = small(&said, fade(if s.n == 0 { th.a } else { th.ink(0.5) }, count_k));
        end = end.min(t.paint(p, pos2(right, cy), Align2::RIGHT_CENTER).left());
    }
    let x0 = from + 25.; // (the magnifier's 15, then 10)
    // (the words typed: the rows' label face in capitals — a letter shown for a letter, so the caret keeps its place)
    let fmt = lbl("", th.ink).format();
    let caps = |t: &str| t.chars().map(|c| { let mut u = c.to_uppercase(); match (u.next(), u.next()) { (Some(u), None) => u, _ => c } }).collect::<String>();
    let mut face = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _w: f32| ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(caps(text.as_str()), fmt.clone())));
    let lh = ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section("A".into(), fmt.clone()))).size().y;
    let field = Rect::from_min_max(pos2(x0, cy - 0.5 * lh), pos2((end - 10.).max(x0 + 20.), cy + 0.5 * lh)); // (never under the count or ×: long words scroll in it)
    let hit = ui.interact(Rect::from_min_max(pos2(from, r.top()), pos2(end, r.bottom())), egui::Id::unique(("pfind-hit", key)), egui::Sense::click());
    // (typed with the panel open and the line not pressed first: the typing is in it, that letter its first, as if it had
    // been pressed — the user's "when i open mood, settings, equillizer and type it should automatically type rather than
    // clicking on it"; asked before the field is drawn, so it takes this frame's letter, and the app's letter keys
    // (screen.rs) see a box being typed in)
    if !focus && takes(&ctx) {
        ctx.memory_mut(|m| m.request_focus(fid));
    }
    let mut q = s.q.clone();
    let resp = ui
        .scope(|ui| {
            crate::pages::field_look(ui, th);
            let v = ui.visuals_mut();
            v.selection.bg_fill = fade(th.a, 0.3);
            v.selection.stroke = Stroke::new(1., th.ink);
            v.text_cursor.stroke = Stroke::new(1.5, th.a);
            ui.set_opacity(up);
            ui.put(field, egui::TextEdit::singleline(&mut q).id(fid).layouter(&mut face).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()))
        })
        .inner;
    // (a press on the line, or Ctrl+F: the typing is in it; × clears the words and keeps it there)
    if hit.clicked() || x || ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        resp.request_focus();
    }
    if x {
        q.clear();
    }
    // (the hint fading out: only right of the words typed, never under their first letters)
    if hint_k > 0.001 {
        let typed = if q.is_empty() { 0. } else { (ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(caps(&q), fmt.clone()))).size().x + 6.).min(field.width()) };
        lbl(hint, th.ink(0.38 * hint_k)).paint(&p.with_clip_rect(Rect::from_min_max(pos2(x0 + typed, r.top()), pos2(end, r.bottom())).intersect(p.clip_rect())), pos2(x0, cy), Align2::LEFT_CENTER);
    }
    let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
    if q != s.q {
        s.q = q;
        put(&ctx, key, s);
    }
    enter
}

/// Whether this frame's typing goes into a panel's line not being typed in: a letter or a digit typed. Space and Backspace
/// keep their own jobs till the line is typed in (Space plays and pauses — the review: once the line was left, words in it
/// took Space from play and pause). Never while another box is typed in, or one is up over everything (its sheet holds
/// the keys).
fn takes(ctx: &egui::Context) -> bool {
    if ctx.text_edit_focused() || ctx.memory(|m| m.top_modal_layer()).is_some() {
        return false;
    }
    ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t.chars().next().is_some_and(char::is_alphanumeric))))
}

/// Where a found row's small line (its section) and its name were drawn, for the tests' log.
pub fn row_at(ctx: &egui::Context, key: &str, section: f32, name: f32) {
    let mut s = st(ctx, key);
    s.row = Some((section, name));
    put(ctx, key, s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_all_found_in_a_name_case_aside() {
        assert!(has("Loudness at low volume", ""));
        assert!(has("Loudness at low volume", "low loud"));
        assert!(has("Black Hole", "hole"));
        assert!(!has("Black Hole", "hole x"));
    }

    #[test]
    fn a_letter_or_a_digit_starts_the_typing_never_a_space_or_backspace() {
        let ctx = egui::Context::default();
        let text = |s: &str| egui::Event::Text(s.into());
        let back = egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let got: Vec<bool> = [text("m"), text("7"), text("/"), text(" "), back]
            .into_iter()
            .map(|e| {
                let mut t = false;
                let _ = ctx.run_ui(egui::RawInput { events: vec![e], ..Default::default() }, |ui| t = takes(ui.ctx()));
                t
            })
            .collect();
        assert_eq!(got, [true, true, false, false, false]);
    }

    #[test]
    fn a_set_of_choices_is_kept_once() {
        let a = names(vec!["Smoke", "Tide"]);
        let b = names(vec!["Smoke", "Tide"]);
        assert!(std::ptr::eq(a, b));
        assert_eq!(a, ["Smoke", "Tide"]);
    }
}
