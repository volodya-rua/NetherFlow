// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › setpanel: Settings itself: its pages, order, rows (settings.rs). Your own order of its pages (dragged);
//! pages and rows hidden ("Show hidden" at the foot brings them back), Customize's pages too; rows pinned to a first page
//! called Yours, and Yours as a mode beside Classic and Advanced; one long list in place of pages; the strip over the
//! pages; the page it opens on; the notes under rows; the room between them; the find box. Hidden and pinned are kept as
//! names with " | " between: netherflow.k.setpanel.hidden (a row's name, "page:<a page of Settings>", "custom:<a page of
//! Customize>") and netherflow.k.setpanel.pinned (rows, in the order pinned). Nothing kept is today's Settings.
use super::*;
use crate::settings::{self as s};
use crate::ui::{fade, lbl, txt, Fam, Th};
use crate::Act;
use eframe::egui::{pos2, vec2, Align2, Pos2, Rect, Stroke, StrokeKind};

const HIDDEN: &str = "netherflow.k.setpanel.hidden";
const PINNED: &str = "netherflow.k.setpanel.pinned";
const AT: &str = "netherflow.k.setpanel.at."; // (and the panel's id: the page it was on — Kept across restarts)
const ORDER: &str = "netherflow.k.setpanel.order";

// a new one of Settings' own: it rides Theme and look's codes, presets and "Before …", as every knob does by its group
const fn sp(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { label, key, kind, today, note, group: Some(0), ..BASE }
}

pub(super) const TABLE: &[Knob] = &[
    sp(s::ORDER_ROW, ORDER, Kind::Order(s::PAGES), s::PAGES_TODAY, "Drag a page to its place, or press it to move it up one."),
    sp(s::LIST_ROW, "netherflow.k.setpanel.list", Kind::Seg(&["Pages", "One long list"]), "Pages", "One long list: every page under its name, scrolled."),
    // (the phone's own sliding pages follow these two: Leaves.kt. The strip, and the room between the rows: the Classic panels' alone)
    Knob { kt: true, when: CLASSIC, ..sp(s::STRIP_ROW, "netherflow.k.setpanel.strip", Kind::Seg(&["Names and dots", "Names only", "Dots only"]), "Names and dots", "The strip over the pages.") },
    Knob { kt: true, ..sp(s::OPENS_ROW, "netherflow.k.setpanel.opens", Kind::Seg(&["The page you left", "The first page", "Kept across restarts"]), "The page you left", "The page Settings opens on.") },
    sp(s::NOTES_ROW, "netherflow.k.setpanel.notes", Kind::Seg(&["Shown", "Hidden", "Only for the row you point at"]), "Shown", "The small words under each row. On a phone a long press on a row shows them."),
    Knob { pc: true, when: CLASSIC, ..sp(s::SPACING_ROW, "netherflow.k.setpanel.spacing", Kind::Seg(&["Normal", "Compact", "Roomy"]), "Normal", "The room between the rows.") },
    Knob { pc: true, ..sp(s::FIND_ROW, "netherflow.k.setpanel.find", Kind::Seg(&["Clears on close", "Keeps it"]), "Clears on close", "What you typed in Find, once Settings closes.") },
];

// names kept with " | " between ("": none)
fn list(v: &str) -> Vec<String> {
    v.split(" | ").map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
}

// a hidden page's name as Show hidden says it ("Island page"); a row's as it is
fn chip(h: &str) -> String {
    h.strip_prefix("page:").or_else(|| h.strip_prefix("custom:")).map_or_else(|| h.to_string(), |p| format!("{p} page"))
}

// a word kept for as long as the app runs, once however often it's asked for (Show hidden's chips)
fn keep(w: String) -> &'static str {
    static K: std::sync::Mutex<Option<std::collections::HashSet<&'static str>>> = std::sync::Mutex::new(None);
    let mut g = K.lock().unwrap();
    let set = g.get_or_insert_with(Default::default);
    if let Some(k) = set.get(w.as_str()) {
        return k;
    }
    let k: &'static str = Box::leak(w.into_boxed_str());
    set.insert(k);
    k
}

// whether a page of Settings is one you hid
fn off(hidden: &[String], g: &str) -> bool {
    hidden.iter().any(|h| h.strip_prefix("page:") == Some(g))
}

// a page of one row (as settings.rs's joined puts it on the page before)
fn lone<T>(g: &str, rs: &[T]) -> bool {
    rs.len() == 1 && g != "Fonts"
}

/// The pages as Settings shows them: `rows` cut into its sections (settings.rs's GROUPS), your pinned rows taken out of
/// theirs onto a first page, Yours, in the order pinned; the rest in your `order` (a page it doesn't name — the mood
/// menu's while searching — after); a page you hid gone, and with it each page of one row after it (the rows that were
/// on it as you hid it: settings.rs's joined); Show hidden on the last. Yours as the mode: one page, as the rows come.
fn arrange<'a>(rows: &'a [Row], order: &[&str], pinned: &[String], hidden: &[String], yours: bool) -> Vec<(&'static str, Vec<&'a Row>)> {
    if yours {
        return vec![(s::YOURS, rows.iter().collect())];
    }
    let pin: Vec<&Row> = pinned.iter().filter_map(|l| rows.iter().find(|r| r.label == l)).collect();
    let show = rows.iter().find(|r| r.label == s::SHOW);
    let mut pages: Vec<(&'static str, Vec<&Row>)> = s::sections(rows)
        .into_iter()
        .map(|(g, rs)| (g, rs.into_iter().filter(|r| r.label != s::SHOW && !pin.iter().any(|p| std::ptr::eq(*p, *r))).collect::<Vec<_>>()))
        .filter(|(_, rs)| !rs.is_empty())
        .collect();
    pages.sort_by_key(|(g, _)| order.iter().position(|o| o == g).unwrap_or(order.len())); // (stable: the app's order among the rest)
    let mut follow = false;
    pages.retain(|(g, rs)| {
        let gone = off(hidden, g) || follow && lone(g, rs);
        follow = gone;
        !gone
    });
    if !pin.is_empty() {
        pages.insert(0, (s::YOURS, pin));
    }
    match (show, pages.last_mut()) {
        (Some(r), Some(last)) => last.1.push(r),
        (Some(r), None) => pages.push(("Hidden", vec![r])),
        _ => {}
    }
    pages
}

/// Settings' rows as they show: the mode's `rows`, less the ones you hid, your pinned ones in (from `all` — Advanced's,
/// Customize's — when the mode hasn't them), Show hidden last while any of Settings' is hidden. Nothing hidden or
/// pinned: the rows as they came.
fn shown(mut rows: Vec<Row>, all: impl FnOnce() -> Vec<Row>, hidden: &[String], pinned: &[String]) -> Vec<Row> {
    if hidden.is_empty() && pinned.is_empty() {
        return rows;
    }
    rows.retain(|r| pinned.iter().any(|p| p == r.label) || !hidden.iter().any(|h| h == r.label));
    let missing: Vec<&String> = pinned.iter().filter(|p| !rows.iter().any(|r| r.label == p.as_str())).collect();
    if !missing.is_empty() {
        let mut more = all();
        for p in missing {
            if let Some(i) = more.iter().position(|r| r.label == p.as_str()) {
                rows.push(more.remove(i));
            }
        }
    }
    rows.extend(show_row(hidden, false));
    rows
}

/// Show hidden: a chip for each of Settings' hidden rows and pages (`cz`: Customize's pages), All with two or more.
fn show_row(hidden: &[String], cz: bool) -> Option<Row> {
    let mut chips: Vec<&'static str> = hidden.iter().filter(|h| h.starts_with("custom:") == cz).map(|h| keep(chip(h))).collect();
    if chips.is_empty() {
        return None;
    }
    if chips.len() > 1 {
        chips.push("All");
    }
    Some(Row { label: s::SHOW, kind: Kind::Seg(crate::pfind::names(chips)), cur: String::new(), note: "Brings back what you hid.".into(), live: true, soon: vec![] })
}

// a chip of Show hidden pressed: that one shown again (`cz`: Customize's pages), All every one of that side's
fn unhide(hidden: &mut Vec<String>, v: &str, cz: bool) {
    if v == "All" {
        hidden.retain(|h| h.starts_with("custom:") != cz);
        return;
    }
    hidden.retain(|h| h.starts_with("custom:") != cz || chip(h) != v);
}

// the hidden page that takes a row with it: the one it's on, or — on a page of one row — the one it sits on (arrange)
fn page_off(pages: &[(&'static str, Vec<&Row>)], hidden: &[String], label: &str) -> Option<&'static str> {
    let i = pages.iter().position(|(_, rs)| rs.iter().any(|r| r.label == label))?;
    for j in (0..=i).rev() {
        if off(hidden, pages[j].0) {
            return Some(pages[j].0);
        }
        if !lone(pages[j].0, &pages[j].1) {
            break;
        }
    }
    None
}

impl App {
    fn sp_hidden(&self) -> Vec<String> {
        list(self.store.get(HIDDEN))
    }

    fn sp_pinned(&self) -> Vec<String> {
        list(self.store.get(PINNED))
    }

    // every row Settings can show: Advanced's, then Customize's new ones (a pinned one comes from them)
    fn every_row(&self) -> Vec<Row> {
        let mut v = self.setting_rows_in(true);
        v.extend(self.knob_rows(Door::Customize));
        v
    }

    /// A row's note by its name (a row's menu on a phone says it).
    pub(crate) fn row_note(&self, label: &str) -> String {
        self.every_row().into_iter().find(|r| r.label == label).map(|r| r.note).unwrap_or_default()
    }

    /// Settings' mode as picked: Classic, Advanced or Yours.
    pub(crate) fn set_mode(&self) -> &'static str {
        match self.store.get("netherflow.setmode") {
            "Advanced" => "Advanced",
            "Yours" => s::YOURS,
            _ => "Classic",
        }
    }

    /// Settings' rows as they show now (settings.rs's setting_rows): the mode's, your hidden ones out, your pinned ones
    /// in, Show hidden last; Yours: Settings' own row, then your pinned ones in the order pinned.
    pub(crate) fn setpanel_rows(&self) -> Vec<Row> {
        let (mode, pinned) = (self.set_mode(), self.sp_pinned());
        if mode == s::YOURS {
            let mut more = self.every_row();
            let mut out: Vec<Row> = more.iter().position(|r| r.label == "Settings").map(|i| more.remove(i)).into_iter().collect();
            for r in out.iter_mut() {
                r.cur = s::YOURS.into();
            }
            for p in &pinned {
                if let Some(i) = more.iter().position(|r| r.label == p.as_str()) {
                    out.push(more.remove(i));
                }
            }
            return out;
        }
        shown(self.setting_rows_in(mode == "Advanced"), || self.every_row(), &self.sp_hidden(), &pinned)
    }

    /// Settings' pages as they show (settings.rs, the phone's sheet; then joined): Yours first, your order, your hidden
    /// pages gone, Show hidden on the last.
    pub(crate) fn set_sections<'a>(&self, rows: &'a [Row]) -> Vec<(&'static str, Vec<&'a Row>)> {
        arrange(rows, &self.knob_list(s::ORDER_ROW), &self.sp_pinned(), &self.sp_hidden(), self.set_mode() == s::YOURS)
    }

    /// Customize's rows as they show (settings.rs, the phone's sheet): your hidden pages out (never its first), Reset page
    /// order under the pages' order, Show hidden last while any of its pages is hidden.
    pub(crate) fn setpanel_custom(&self, mut out: Vec<(&'static str, Row)>) -> Vec<(&'static str, Row)> {
        let hidden = self.sp_hidden();
        out.retain(|(pg, _)| *pg == START || !hidden.iter().any(|h| h.strip_prefix("custom:") == Some(pg)));
        if let Some(i) = out.iter().position(|(_, r)| r.label == s::ORDER_ROW) {
            let (pg, row) = (out[i].0, Row { label: s::REORDER, kind: Kind::Seg(&["Reset"]), cur: String::new(), note: "The pages back in the app's order.".into(), live: true, soon: vec![] });
            out.insert(i + 1, (pg, row));
        }
        if let Some(r) = show_row(&hidden, true) {
            let pg = out.last().map_or(START, |l| l.0);
            out.push((pg, r));
        }
        out
    }

    /// Settings' own presses for it (settings.rs's set, first): Hide (a row, page:<page>, custom:<page>), Pin (pinned, or
    /// unpinned if it was), Show hidden (a chip, or All), Reset page order; the resets of Customize clear what's hidden
    /// and pinned too, then do the rest (false). False: none of them.
    pub(crate) fn setpanel_set(&mut self, label: &str, v: &str) -> bool {
        let (mut hidden, mut pinned) = (self.sp_hidden(), self.sp_pinned());
        match label {
            s::HIDE if !v.is_empty() => {
                if !hidden.iter().any(|h| h == v) {
                    hidden.push(v.to_string());
                }
                pinned.retain(|p| p != v);
            }
            s::PIN if !v.is_empty() => match pinned.iter().position(|p| p == v) {
                Some(i) => drop(pinned.remove(i)),
                None => {
                    pinned.push(v.to_string());
                    hidden.retain(|h| h != v);
                }
            },
            s::SHOW => unhide(&mut hidden, v, self.custom),
            s::REORDER => {
                self.store.set(ORDER, String::new());
                self.note("setpanel order reset".into());
                return true;
            }
            l if l == ALL || l == format!("Reset {}", page("setpanel").to_lowercase()) => {
                for k in [HIDDEN, PINNED] {
                    self.store.set(k, String::new());
                }
                for id in ["settings", "customize"] {
                    self.store.set(&format!("{AT}{id}"), String::new());
                }
                return false;
            }
            _ => return false,
        }
        self.store.set(HIDDEN, hidden.join(" | "));
        self.store.set(PINNED, pinned.join(" | "));
        self.note(format!("setpanel hidden {} | pinned {}", hidden.join(", "), pinned.join(", ")));
        true
    }

    /// A row found by Settings' search that you hid, or whose page you did: what shows it again, as Show hidden's chips.
    pub(crate) fn setpanel_back(&self, label: &str) -> Vec<String> {
        let hidden = self.sp_hidden();
        if hidden.is_empty() {
            return vec![];
        }
        let mut back: Vec<String> = hidden.iter().filter(|h| h.as_str() == label).map(|h| chip(h)).collect();
        let rest: Vec<String> = hidden.iter().filter(|h| h.as_str() != label).cloned().collect();
        let (mode, pinned) = (self.set_mode(), self.sp_pinned());
        if mode != s::YOURS {
            let rows = shown(self.setting_rows_in(mode == "Advanced"), || self.every_row(), &rest, &pinned);
            let pages = arrange(&rows, &self.knob_list(s::ORDER_ROW), &pinned, &[], false);
            back.extend(page_off(&pages, &rest, label).map(|g| format!("{g} page")));
        }
        back
    }

    /// How much more room (or less) each row of Settings and Customize has, above its name and under it: Row spacing's
    /// (none in the mood menu).
    pub(crate) fn row_gap(&self) -> f32 {
        if self.panel == Some(Panel::Moods) {
            return 0.;
        }
        match self.knob(s::SPACING_ROW).as_str() {
            "Compact" => -4.,
            "Roomy" => 6.,
            _ => 0.,
        }
    }

    /// Where Settings opens (`id` the pages', `names` theirs): The first page, every time it opens; Kept across restarts,
    /// the page it was on, kept, as it opens after a start; else the page it was left on (the pages keep it). As it opens:
    /// a row's menu closed, the long list at its top.
    pub(crate) fn setpanel_opens(&mut self, ctx: &egui::Context, id: &'static str, names: &[String]) {
        if id == "moods" {
            return;
        }
        let (key, nr) = (egui::Id::unique(("setpanel-open", id)), ctx.cumulative_pass_nr());
        let was: Option<u64> = ctx.data(|d| d.get_temp(key));
        ctx.data_mut(|d| d.insert_temp(key, nr));
        let just = was.is_none_or(|w| w + 1 < nr);
        if just {
            ctx.data_mut(|d| d.remove::<s::RowMenu>(s::row_menu_id()));
            self.scroll = 0.;
        }
        let at = format!("{AT}{id}");
        match self.knob(s::OPENS_ROW).as_str() {
            "The first page" if just => crate::swipe::put(ctx, id, 0),
            "Kept across restarts" if was.is_none() => {
                if let Some(i) = names.iter().position(|n| n == self.store.get(&at)) {
                    crate::swipe::put(ctx, id, i);
                }
            }
            "Kept across restarts" => {
                if let Some(n) = names.get(crate::swipe::at(ctx, id)).filter(|n| n.as_str() != self.store.get(&at)) {
                    self.store.set(&at, n.clone());
                }
            }
            _ => {}
        }
    }

    /// A row's menu (a right press on it; a long press on a phone), `page` the page it's on: Hide this row (Settings'),
    /// Hide this page (not Yours, Found, Customize's first), Pin to Yours | Unpin (in Customize: Settings' rows and its new
    /// ones). Each: whether it adds (its icon), its words, the press (a row's name and its value).
    pub(crate) fn row_menu_items(&self, label: &'static str, page: &str) -> Vec<(bool, &'static str, &'static str, String)> {
        let cz = self.custom;
        let pinned = self.sp_pinned().iter().any(|p| p == label);
        let mut items = Vec::new();
        if !cz {
            items.push((false, "Hide this row", s::HIDE, label.to_string()));
        }
        if !["Found", s::YOURS, START, "Hidden", ""].contains(&page) {
            items.push((false, "Hide this page", s::HIDE, format!("{}{page}", if cz { "custom:" } else { "page:" })));
        }
        if !cz || pinned || crate::knobs::tag(label).is_some() || self.setting_rows_in(true).iter().any(|r| r.label == label) {
            items.push(if pinned { (false, "Unpin", s::PIN, label.to_string()) } else { (true, "Pin to Yours", s::PIN, label.to_string()) });
        }
        items
    }

    /// A row on a page of Settings or Customize, its block `r` as drawn (`page` its page's name): a right press on it opens
    /// its menu there. Whether the pointer is over it (Only for the row you point at: its note shown).
    pub(crate) fn setpanel_hit(&self, ctx: &egui::Context, label: &'static str, page: &str, r: Rect) -> bool {
        if label == s::SHOW || label == s::REORDER || !r.is_positive() {
            return false;
        }
        if let Some(at) = ctx.input(|i| if i.pointer.secondary_clicked() { i.pointer.interact_pos() } else { None }).filter(|p| r.contains(*p)) {
            if !self.row_menu_items(label, page).is_empty() {
                ctx.data_mut(|d| d.insert_temp::<s::RowMenu>(s::row_menu_id(), (label, page.to_string(), at)));
            }
        }
        ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p))
    }

    /// Only for the row you point at: the row's note in a small box under it (over it, near the panel's foot).
    pub(crate) fn setpanel_tip(&self, p: &egui::Painter, th: &Th, view: Rect, note: &str, row: Rect, tw: f32) {
        if note.is_empty() {
            return;
        }
        let g = txt(note, 8.75, Fam::Mono, fade(crate::themes::look::panel_ink().unwrap_or(th.ink), 0.6)).ls(0.02).lh(14.).wrap(tw).galley(p);
        let size = g.size() + vec2(20., 16.);
        let below = row.bottom() + 2.;
        let top = if below + size.y <= view.bottom() - 4. { below } else { (row.top() - size.y - 2.).max(view.top() + 4.) };
        let b = Rect::from_min_size(pos2(row.left() + 4., top), size);
        let p = p.with_clip_rect(view);
        if !crate::themes::look::piece(&p, b, 10., fade(th.bg, 0.6), 0., 1.) {
            p.rect_filled(b, 10., fade(th.bg, 0.97));
            p.rect_stroke(b, 10., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        p.galley(pos2(b.left() + 10., crate::ui::css_top(&g, b.top() + 8., None)), g, th.ink(0.6));
    }

    /// The row's menu over the panel (`panel`), where it was pressed. A press on an item does it; a press anywhere else,
    /// Esc or Back closes it. Its log: the row and each item's middle ("-": none open).
    pub(crate) fn setpanel_menu(&mut self, ui: &mut egui::Ui, c: &crate::screen::Cx, th: &Th, panel: Rect, acts: &mut Vec<Act>) -> String {
        let ctx = c.ctx.clone();
        let Some((label, page, at)) = ctx.data(|d| d.get_temp::<s::RowMenu>(s::row_menu_id())) else { return "-".into() };
        let items = self.row_menu_items(label, &page);
        // (the song menu's look, smaller: the row's name, its page; then its items, 36.8 tall and 2 apart — folderpics.rs)
        let mw = (panel.width() - 24.).min(260.);
        let head = 58.;
        let mh = 16. + head + items.len() as f32 * 38.8 - 2.;
        let left = at.x.min(panel.right() - mw - 8.).max(panel.left() + 8.);
        let top = if at.y + mh <= panel.bottom() - 8. { at.y } else { (at.y - mh).max(panel.top() + 8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        // (pressed anywhere else: closed — the press still does what it lands on)
        if items.is_empty() || ctx.input(|i| if i.pointer.primary_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|p| !r.contains(p)) {
            ctx.data_mut(|d| d.remove::<s::RowMenu>(s::row_menu_id()));
            return "-".into();
        }
        let p = c.p.clone();
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            crate::pages::shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.97));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(r, egui::Id::unique("setpanel-menu-box"), egui::Sense::CLICK | egui::Sense::DRAG); // (nothing under it takes its presses)
        let (iw, pm) = (mw - 16., p.with_clip_rect(r.shrink(1.)));
        let y0 = r.top() + 8.;
        txt(label, 18., Fam::SerifI, th.ink).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y0 + 16.), Align2::LEFT_CENTER);
        lbl(if page.is_empty() { "Settings" } else { &page }, th.ink(0.55)).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y0 + 37.4), Align2::LEFT_CENTER);
        pm.hline(r.left() + 8.0..=r.left() + 8. + iw, y0 + head - 4.5, Stroke::new(1., th.hair()));
        let (mut log, mut done) = (Vec::new(), false);
        for (i, (plus, words, row, v)) in items.into_iter().enumerate() {
            let ir = Rect::from_min_size(pos2(r.left() + 8., y0 + head + i as f32 * 38.8), vec2(iw, 36.8));
            log.push(format!("{words}@{:.0}:{:.0}", ir.center().x, ir.center().y));
            let hr = crate::ui::hit(ui, &format!("setpanel-mi{i}"), ir, words);
            let on = crate::screen::css(&ctx, egui::Id::unique(("setpanel-mi-h", i)), hr.hovered(), 0.2, crate::island::EASE); // (.mi: .2 s, CSS's ease)
            crate::themes::look::band(&pm, th, ir, 10., on);
            self.icons.paint(&pm, if plus { &crate::icons::PLUS } else { &crate::icons::MINUS }, pos2(ir.left() + 19., ir.center().y), 16., th.a);
            lbl(words, th.ink).max(ir.width() - 50.).paint(&pm, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
            if hr.clicked() {
                acts.push(Act::Set(row, v));
                done = true;
            }
        }
        if done {
            ctx.data_mut(|d| d.remove::<s::RowMenu>(s::row_menu_id()));
        }
        format!("{label}: {}", log.join(", "))
    }

    /// An Order row's chips in the order they're drawn: the one being dragged last, over the others.
    pub(crate) fn order_drawn<'a>(&self, ctx: &egui::Context, r: &Row, chips: impl Iterator<Item = (&'a &'static str, &'a Rect)>) -> Vec<(&'a &'static str, &'a Rect)> {
        let mut v: Vec<_> = chips.collect();
        if let Some(lift) = ctx.data(|d| d.get_temp::<&'static str>(egui::Id::unique(("order-lift", r.label)))) {
            if let Some(i) = v.iter().position(|c| *c.0 == lift) {
                let c = v.remove(i);
                v.push(c);
            }
        }
        v
    }

    /// An Order row's chip `name` (drawn at `b`; `boxes` the row's chips as drawn, `names` theirs) pressed and dragged: it
    /// follows the pointer, and let go it takes the place of the chip nearest the pointer. Where to draw it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn order_drag(&self, ctx: &egui::Context, r: &Row, names: &[&'static str], boxes: &[Rect], name: &'static str, hr: &egui::Response, b: Rect, acts: &mut Vec<Act>) -> Rect {
        let lift = egui::Id::unique(("order-lift", r.label));
        if r.label == s::ORDER_ROW {
            if let Some(k) = names.iter().take(2).position(|n| *n == name) {
                let nr = ctx.cumulative_pass_nr(); // (never inside data_mut: egui's lock is held there)
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("setpanel-chip", k)), (name, b.center(), nr))); // (the tests': where to drag)
            }
        }
        let at = hr.interact_pointer_pos().or_else(|| ctx.input(|i| i.pointer.latest_pos()));
        if hr.drag_stopped() {
            ctx.data_mut(|d| d.remove::<&'static str>(lift));
            let Some(p) = at else { return b };
            let near = |x: &Rect| x.center().distance_sq(p);
            let Some(to) = boxes.iter().zip(names).min_by(|a, c| near(a.0).total_cmp(&near(c.0))).map(|x| *x.1) else { return b };
            let mut o: Vec<&str> = r.cur.split(" | ").collect();
            if let (Some(i), Some(j)) = (o.iter().position(|n| *n == name), o.iter().position(|n| *n == to)) {
                let n = o.remove(i);
                o.insert(j, n);
                let v = o.join(" | ");
                if v != r.cur {
                    acts.push(Act::Set(r.label, v));
                }
            }
            return b;
        }
        match (hr.dragged(), at, ctx.input(|i| i.pointer.press_origin())) {
            (true, Some(p), Some(o)) => {
                crate::swipe::hold(ctx); // (the pages stay put under it)
                ctx.data_mut(|d| d.insert_temp(lift, name));
                b.translate(p - o)
            }
            _ => b,
        }
    }

    /// The tests' line (swipe.rs's log): the pages as they show, Settings' mode, what's pinned and hidden, the choices in
    /// force, the order's first chips as drawn; `more` the panel's own (its page's height, the list's scroll, the menu).
    pub(crate) fn setpanel_log(&self, ctx: &egui::Context, id: &'static str, names: &[String], more: String) {
        let none = |v: Vec<String>| if v.is_empty() { "-".to_string() } else { v.join(", ") };
        let chips: Vec<String> = (0..2usize).filter_map(|k| ctx.data(|d| d.get_temp::<(&'static str, Pos2, u64)>(egui::Id::unique(("setpanel-chip", k))))).filter(|c| c.2 + 2 >= ctx.cumulative_pass_nr()).map(|c| format!("{}@{:.0}:{:.0}", c.0, c.1.x, c.1.y)).collect();
        let k = |l: &str| self.knob(l);
        let line = format!(
            "   setpanel {id} | pages {} | mode {} | pinned {} | hidden {} | list {} | strip {} | opens {} | notes {} | spacing {} | find {} | chips {}{more}",
            names.join(", "),
            self.set_mode(),
            none(self.sp_pinned()),
            none(self.sp_hidden()),
            k(s::LIST_ROW),
            k(s::STRIP_ROW),
            k(s::OPENS_ROW),
            k(s::NOTES_ROW),
            k(s::SPACING_ROW),
            k(s::FIND_ROW),
            none(chips)
        );
        crate::swipe::note(ctx, "setpanel", line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(label: &'static str) -> Row {
        Row { label, kind: Kind::Seg(&["Off", "On"]), cur: String::new(), note: String::new(), live: true, soon: vec![] }
    }
    fn rows(l: &[&'static str]) -> Vec<Row> {
        l.iter().map(|x| row(x)).collect()
    }
    fn names(p: &[(&'static str, Vec<&Row>)]) -> Vec<(&'static str, Vec<&'static str>)> {
        p.iter().map(|(g, rs)| (*g, rs.iter().map(|r| r.label).collect())).collect()
    }
    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    const SOME: &[&str] = &["Settings", "Interface size", "Lyrics size", "Lyrics animation", "Island", "Island look", "Autoplay", "Smooth mix", "Update", "Privacy"];

    // kept as names with " | " between; nothing kept: none
    #[test]
    fn the_keys_read() {
        assert!(list("").is_empty());
        assert_eq!(list("Lyrics size | page:Island | custom:Lyrics"), ["Lyrics size", "page:Island", "custom:Lyrics"]);
        assert_eq!([chip("Autoplay"), chip("page:Island"), chip("custom:Lyrics")], ["Autoplay", "Island page", "Lyrics page"]);
        assert!(std::ptr::eq(keep("Island page".into()), keep("Island page".into())), "kept once");
        assert!(TABLE.iter().all(|k| k.group == Some(0)), "each rides Theme and look's codes and its \"Before …\"");
    }

    // nothing hidden, pinned or reordered: today's pages and rows, exactly
    #[test]
    fn nothing_kept_is_today() {
        let r = rows(SOME);
        assert_eq!(names(&arrange(&r, s::PAGES, &[], &[], false)), names(&s::sections(&r)));
        let n = shown(rows(SOME), || panic!("no row is asked for"), &[], &[]);
        assert_eq!(n.iter().map(|r| r.label).collect::<Vec<_>>(), SOME);
    }

    // your order: the pages in it, the rest after in the app's order
    #[test]
    fn the_order() {
        let r = rows(SOME);
        let mut o = s::PAGES.to_vec();
        o.retain(|p| *p != "Updates" && *p != "Island");
        o.insert(0, "Updates");
        o.push("Island");
        let got: Vec<&str> = arrange(&r, &o, &[], &[], false).into_iter().map(|p| p.0).collect();
        assert_eq!(got, ["Updates", "Basics", "Lyrics", "Playback", "Island"]);
        let got: Vec<&str> = arrange(&r, &["Playback"], &[], &[], false).into_iter().map(|p| p.0).collect();
        assert_eq!(got, ["Playback", "Basics", "Lyrics", "Island", "Updates"], "a page it doesn't name: after, in the app's order");
    }

    // pinned: on a first page, Yours, in the order pinned, out of their own pages; a page of one row after it never
    // joins it; Yours as the mode: one page, as the rows come
    #[test]
    fn the_pinned() {
        let r = rows(SOME);
        let p = arrange(&r, s::PAGES, &strs(&["Smooth mix", "Lyrics size", "Nope"]), &[], false);
        assert_eq!(names(&p)[0], (s::YOURS, vec!["Smooth mix", "Lyrics size"]));
        assert_eq!(names(&p)[2], ("Lyrics", vec!["Lyrics animation"]));
        assert!(!names(&p).iter().skip(1).any(|(_, rs)| rs.contains(&"Smooth mix")), "one place only");
        let few = rows(&["Lyrics size", "Autoplay", "Update", "Privacy"]);
        let j = s::joined(arrange(&few, s::PAGES, &strs(&["Lyrics size"]), &[], false));
        assert_eq!(names(&j), [(s::YOURS, vec!["Lyrics size"]), ("Playback", vec!["Autoplay"]), ("Updates", vec!["Update", "Privacy"])]);
        assert_eq!(names(&arrange(&r, s::PAGES, &[], &[], true)), [(s::YOURS, SOME.to_vec())]);
    }

    // hidden: a row (a pinned one kept, on Yours); pinned rows the mode hasn't, from all of them; Show hidden last, a chip
    // each and All
    #[test]
    fn the_hidden_rows() {
        let hidden = strs(&["Autoplay", "Island look", "page:Island", "custom:Lyrics"]);
        let pinned = strs(&["Island look", "Timeline"]);
        let got = shown(rows(SOME), || rows(&["Romanize lyrics", "Timeline"]), &hidden, &pinned);
        let l: Vec<&str> = got.iter().map(|r| r.label).collect();
        assert_eq!(l, ["Settings", "Interface size", "Lyrics size", "Lyrics animation", "Island", "Island look", "Smooth mix", "Update", "Privacy", "Timeline", s::SHOW]);
        let Kind::Seg(chips) = got.last().unwrap().kind else { panic!() };
        assert_eq!(chips, ["Autoplay", "Island look", "Island page", "All"], "Customize's own hidden page not among Settings'");
        let Some(Row { kind: Kind::Seg(c), .. }) = show_row(&hidden, true) else { panic!() };
        assert_eq!(c, ["Lyrics page"], "Customize's: its pages alone");
        assert!(show_row(&[], false).is_none(), "nothing hidden: no Show hidden");
    }

    // a page hidden: gone, with the pages of one row after it (they sat on it); Show hidden on the last page left; the
    // page that takes a found row with it
    #[test]
    fn the_hidden_pages() {
        let r = rows(&["Settings", "Interface size", "Lyrics size", "Lyrics animation", "Island", "Autoplay", "Update", "Privacy", s::SHOW]);
        let hidden = strs(&["page:Lyrics"]);
        let p = arrange(&r, s::PAGES, &[], &hidden, false);
        assert_eq!(names(&p), [("Basics", vec!["Settings", "Interface size"]), ("Updates", vec!["Update", "Privacy", s::SHOW])], "Island and Playback sat on Lyrics");
        let all = arrange(&r, s::PAGES, &[], &[], false);
        assert_eq!(page_off(&all, &hidden, "Autoplay"), Some("Lyrics"));
        assert_eq!(page_off(&all, &hidden, "Lyrics size"), Some("Lyrics"));
        assert_eq!(page_off(&all, &hidden, "Update"), None);
        let p = arrange(&r, s::PAGES, &[], &strs(&["page:Updates"]), false);
        assert_eq!(p.last().unwrap().1.last().unwrap().label, s::SHOW, "the last page hidden: Show hidden on the one before");
        let p = arrange(&r, s::PAGES, &[], &strs(&["page:Basics", "page:Lyrics", "page:Updates"]), false);
        assert_eq!(names(&p), [("Hidden", vec![s::SHOW])], "every page hidden: Show hidden still there");
    }

    // Show hidden's chips: that one back (a page by its name and " page"), All every one of that side's
    #[test]
    fn showing_again() {
        let mut h = strs(&["Autoplay", "page:Island", "custom:Island", "custom:Lyrics"]);
        unhide(&mut h, "Island page", false);
        assert_eq!(h, ["Autoplay", "custom:Island", "custom:Lyrics"]);
        unhide(&mut h, "Island page", true);
        assert_eq!(h, ["Autoplay", "custom:Lyrics"]);
        unhide(&mut h, "All", false);
        assert_eq!(h, ["custom:Lyrics"]);
        unhide(&mut h, "All", true);
        assert!(h.is_empty());
    }

    // the table: today's look in an empty profile; the order every page of Settings once; Settings' own presses found as
    // rows (the tests' set:Name=…), none of them a knob
    #[test]
    fn the_table_is_todays() {
        let st = Store::open(None);
        for k in TABLE {
            assert_eq!(value(k, st.get(k.key)), k.today, "{}", k.label);
            assert_eq!(crate::settings::label(k.label), Some(k.label));
        }
        let t = &TABLE[0];
        assert!(takes(&t.kind, s::PAGES_TODAY));
        assert_eq!(press(t, t.today, "Home").as_deref(), Some("Home | Basics | Lyrics | Lyric extras | Fonts | Player | Island | Island style | Beat | Paused | Controls | Car | Playback | Library | Voice | Discord | Updates"));
        for l in [s::HIDE, s::PIN, s::SHOW, s::REORDER] {
            assert_eq!(crate::settings::label(l), Some(l), "{l}");
            assert!(line(l).is_none(), "{l}: a press, not a knob");
        }
    }
}
