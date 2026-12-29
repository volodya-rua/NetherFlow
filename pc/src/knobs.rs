// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize's choices (the user's word, 22 Dec: "A full customizable UI like everything from the layout to the way the
//! extreme lyrics, music cover positions … even for the setting, moods, equalizers"): a table for each part of the app
//! (knobs/<part>.rs), a line for each choice — its name, where it's kept, what it gives to press, today's value, its
//! note, the presets' group it rides in, where it's changed, whether it's the computer's alone, whether the phone's own
//! screens draw it, when it shows. Kept in store.json as netherflow.k.<part>.<name>; none kept is today's look, and only
//! the tables say what today's is. Each table names its part's rows from before too, with today's value, so Customize
//! and its resets cover them; a knob may take one of them over by its name (a new kind, more choices), the names kept
//! before still meaning what they did.
use crate::settings::{Kind, Row};
use crate::store::Store;
use crate::{App, Panel};
use eframe::egui;
use std::collections::HashMap;
use std::sync::OnceLock;

mod background;
mod controls;
mod cursor;
mod design;
mod extreme;
mod fonts;
mod header;
mod home;
mod island;
mod library;
mod look;
mod lyrics;
mod moods;
mod motion;
mod overlay;
mod panels;
mod phone;
mod plates;
mod queue;
mod search;
mod setpanel;
mod sound;
mod stage;
mod themes;
mod timeline;

/// Where a choice is changed: Customize (Settings › Basics); the mood menu — moods, backgrounds and Extreme lyrics are
/// never Settings' (the user's word, 22 Dec); the Sound panel, the equalizer's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Door {
    Customize,
    Moods,
    Sound,
}

/// One choice.
pub struct Knob {
    pub label: &'static str,
    /// Where it's kept: netherflow.k.<part>.<name>; a row from before taken over keeps its own key; none: a row from
    /// before only named here, kept and set by its own code.
    pub key: &'static str,
    pub kind: Kind,
    pub today: &'static str,
    pub note: &'static str,
    /// The presets' group it rides in (presets.rs GROUPS); none: never in a code.
    pub group: Option<usize>,
    pub door: Door,
    /// The computer's alone: never on the phone's sheets.
    pub pc: bool,
    /// The phone's own screens draw it (Kotlin): its value goes with the phone's look (knob_look).
    pub kt: bool,
    /// Shown only while that row has that value.
    pub when: Option<(&'static str, &'static str)>,
    /// Names kept before it took its row over, each as the value it stood for: ("Small", "30").
    pub old: &'static [(&'static str, &'static str)],
}

/// A line's defaults (`..BASE`).
pub const BASE: Knob = Knob { label: "", key: "", kind: Kind::Seg(&[]), today: "", note: "", group: None, door: Door::Customize, pc: false, kt: false, when: None, old: &[] };

/// `when`: the choices only the Classic panels have (spread.rs: the Experimental ones don't use them).
const CLASSIC: Option<(&str, &str)> = Some((crate::spread::ROW, crate::spread::LOOKS[0]));

/// A row from before, named with today's value.
pub const fn row(label: &'static str, today: &'static str) -> Knob {
    Knob { label, today, ..BASE }
}

/// A row's value as it comes: a phone's own where it has one (the user's word, 23 Dec: home's albums and Song parts off
/// "only for mobile" — settings.rs's home_rows, lyrics.rs's song_parts).
pub fn today(k: &Knob) -> &'static str {
    match k.label {
        "Home" if crate::phone::on() => "Songs",
        "Song parts" if crate::phone::on() && !crate::phone::tv() => "Off",
        "Hide controls" if crate::phone::tv() => "On",
        _ => k.today,
    }
}

/// The parts, a table each.
pub const PARTS: [(&str, &[Knob]); 25] = [
    ("overlay", overlay::TABLE),
    ("lyrics", lyrics::TABLE),
    ("design", design::TABLE),
    ("header", header::TABLE),
    ("controls", controls::TABLE),
    ("stage", stage::TABLE),
    ("timeline", timeline::TABLE),
    ("plates", plates::TABLE),
    ("home", home::TABLE),
    ("library", library::TABLE),
    ("search", search::TABLE),
    ("queue", queue::TABLE),
    ("panels", panels::TABLE),
    ("setpanel", setpanel::TABLE),
    ("moods", moods::TABLE),
    ("background", background::TABLE),
    ("extreme", extreme::TABLE),
    ("sound", sound::TABLE),
    ("island", island::TABLE),
    ("cursor", cursor::TABLE),
    ("fonts", fonts::TABLE),
    ("look", look::TABLE),
    ("motion", motion::TABLE),
    ("themes", themes::TABLE),
    ("phone", phone::TABLE),
];

/// Customize: Settings' third mode, opened by its row in Settings › Basics (settings.rs) — a page for each part with a
/// row, its first page holding the two cards (the mood menu and the Sound panel, where their choices are changed) and
/// Reset all.
pub const ROW: &str = "Customize";
pub const START: &str = "Start";
pub const MOODS: &str = "Mood menu";
pub const SOUND: &str = "Sound panel";
const ALL: &str = "Reset all";
const OPEN: &[&str] = &["Open"];
const RESET: &[&str] = &["Reset"];
// (rows from before kept as nothing till picked, each device's own look then — Frosted background On by itself with the
// ASCII backgrounds (settings.rs), a phone's Tiles Classic, a computer's Folders (tiles.rs): a reset clears what's kept)
const KEPT: &[(&str, &str)] = &[(crate::settings::PLATES, "netherflow.plates"), (crate::settings::FROSTED, "netherflow.frosted"), (crate::tiles::ROW, "netherflow.tiles")];
fn kept(label: &str) -> Option<&'static str> {
    KEPT.iter().find(|k| k.0 == label).map(|k| k.1)
}
// (a part's own On or Off — whether it's there at all, not how it looks: the overlay over your other apps, the island,
// the beat along the screen's edges —: left as it is by any reset, Reset all too — the app never turns off what you
// turned on (the checker's "Reset overlay lyrics turns the overlay off", 23 Dec), nor on what you turned off)
const SWITCHES: [&str; 3] = ["Lyrics overlay", "Island", "Beat on the screen edges"];
// what a reset writes itself for a line, not through a code (customize_reset's own branches): its key — a choice of its
// own, a row it took over —, one of KEPT's, a phone's head icons or its layout (phone.rs); none: set by its row's press
fn written(k: &Knob) -> Option<&'static str> {
    match k.label {
        _ if !k.key.is_empty() => Some(k.key),
        l if kept(l).is_some() => kept(l),
        "Top buttons" if crate::phone::on() => Some(crate::phone::TOP_ICONS),
        crate::place::ROW if crate::phone::on() => Some(crate::phone::LAY),
        _ => None,
    }
}

/// A part's page in Customize, by its name there.
pub fn page(part: &str) -> &'static str {
    match part {
        "overlay" => "Overlay lyrics",
        "lyrics" => "Lyrics",
        "design" => "Layout",
        "header" => "Top bar",
        "controls" => "Controls",
        "stage" => "Player",
        "timeline" => "Timeline",
        "plates" => "Frosted background",
        "home" => "Home",
        "library" => "Library",
        "search" => "Search",
        "queue" => "Queue",
        "panels" => "Panels",
        "setpanel" => "Settings panel",
        "moods" => "Moods",
        "background" => "Backgrounds",
        "extreme" => "Extreme lyrics",
        "sound" => "Sound",
        "island" => "Island",
        "cursor" => "Cursor",
        "fonts" => "Fonts",
        "look" => "Corners and lines",
        "motion" => "Motion",
        "themes" => "Themes",
        _ => "Phone screens",
    }
}

// a word for each part, made once: its reset row ("Reset lyrics"), where Settings' find says it is ("Customize | Lyrics")
fn per_part(f: fn(&str) -> String) -> Vec<&'static str> {
    PARTS.iter().map(|p| &*Box::leak(f(page(p.0)).into_boxed_str())).collect()
}
fn resets() -> &'static [&'static str] {
    static R: OnceLock<Vec<&'static str>> = OnceLock::new();
    R.get_or_init(|| per_part(|p| format!("Reset {}", p.to_lowercase())))
}

/// Customize's own rows by their names (settings.rs's label: the tests' set:Name=Choice too).
pub fn own(name: &str) -> Option<&'static str> {
    [MOODS, SOUND, ALL].into_iter().chain(resets().iter().copied()).find(|l| *l == name)
}

/// A page's reset (Reset all too): settings.rs keeps it on its page's last, never on a page of its own.
pub fn is_reset(name: &str) -> bool {
    name == ALL || resets().contains(&name)
}

/// Where Settings' find says a new choice of Customize's is: "Customize | <its page>".
pub fn tag(label: &str) -> Option<&'static str> {
    static T: OnceLock<Vec<&'static str>> = OnceLock::new();
    let at = PARTS.iter().position(|p| p.1.iter().any(|k| k.label == label && new(k) && k.door == Door::Customize))?;
    Some(T.get_or_init(|| per_part(|p| format!("{ROW} | {p}")))[at])
}

// every line, in the tables' order (the tests' own table too)
pub(crate) fn list() -> &'static [&'static Knob] {
    static L: OnceLock<Vec<&'static Knob>> = OnceLock::new();
    L.get_or_init(|| {
        let tables = PARTS.iter().map(|p| p.1);
        #[cfg(test)]
        let tables = tables.chain([tests::TABLE]);
        tables.flatten().collect()
    })
}

/// A line by its name (a row from before only named here too).
pub fn line(label: &str) -> Option<&'static Knob> {
    static M: OnceLock<HashMap<&'static str, &'static Knob>> = OnceLock::new();
    M.get_or_init(|| list().iter().map(|k| (k.label, *k)).collect()).get(label).copied()
}

/// A choice this file keeps and sets, by its name: a new one, or a row from before it took over.
pub fn find(label: &str) -> Option<&'static Knob> {
    line(label).filter(|k| !k.key.is_empty())
}

/// A new one (not a row from before).
pub fn new(k: &Knob) -> bool {
    k.key.starts_with("netherflow.k.")
}

/// The new ones of a presets' group, in the tables' order (presets.rs: after the group's own rows).
pub fn grouped(g: usize) -> impl Iterator<Item = &'static str> {
    list().iter().filter(move |k| new(k) && k.group == Some(g)).map(|k| k.label)
}

/// A colour row: a Seg ending in Yours, your own colour kept beside it (<key>.rgb).
pub fn colour(k: &Knob) -> bool {
    matches!(k.kind, Kind::Seg(n) if n.last() == Some(&"Yours"))
}

/// Every colour row, in the tables' order (presets.rs: the colours a code carries).
pub fn colours() -> impl Iterator<Item = &'static Knob> {
    list().iter().copied().filter(|k| !k.key.is_empty() && colour(k))
}

// Ticks and Order kept as their names with " | " between (Ticks: none ticked "-")
fn join(names: &[&str]) -> String {
    if names.is_empty() { "-".into() } else { names.join(" | ") }
}

// a Ticks value's names in the table's order; none when one isn't the table's
fn ticked(names: &'static [&'static str], v: &str) -> Option<Vec<&'static str>> {
    let got: Vec<&str> = if v == "-" { vec![] } else { v.split('|').map(str::trim).collect() };
    got.iter().all(|g| names.contains(g)).then(|| names.iter().copied().filter(|n| got.contains(n)).collect())
}

// an Order value's names: each of the table's once, and nothing else
fn ordered(names: &'static [&'static str], v: &str) -> Option<Vec<&'static str>> {
    let parts: Vec<&str> = v.split('|').map(str::trim).collect();
    let got: Vec<&'static str> = parts.iter().filter_map(|g| names.iter().copied().find(|n| n == g)).collect();
    (parts.len() == names.len() && got.len() == names.len() && names.iter().all(|n| got.contains(n))).then_some(got)
}

/// Whether `v` is one of a kind's own values exactly as kept: a Slide's a whole number in its range on its steps; Ticks
/// their names in the table's order; Order every name once.
pub fn takes(kind: &Kind, v: &str) -> bool {
    match *kind {
        Kind::Seg(names) => names.contains(&v),
        Kind::Step(a, b, _) => v.parse::<i32>().is_ok_and(|n| (a..=b).contains(&n)),
        Kind::Slide(a, b, s, _) => v.parse::<i32>().is_ok_and(|n| (a..=b).contains(&n) && (n - a) % s.max(1) == 0),
        Kind::Ticks(names) => ticked(names, v).is_some_and(|t| join(&t) == v),
        Kind::Order(names) => ordered(names, v).is_some_and(|o| join(&o) == v),
        Kind::Pill(_) => false,
    }
}

/// `v` as kept, or none when it isn't one of the knob's values: an old name as the value it stood for; ticks put in
/// the table's order.
pub fn fit(k: &Knob, v: &str) -> Option<String> {
    let v = k.old.iter().find(|o| o.0 == v).map_or(v, |o| o.1);
    match k.kind {
        Kind::Ticks(names) => ticked(names, v).map(|t| join(&t)),
        Kind::Order(names) => ordered(names, v).map(|o| join(&o)),
        ref kind => takes(kind, v).then(|| v.to_string()),
    }
}

/// A knob's value from what's kept: today's when nothing is, or what's kept isn't one of its values.
pub fn value(k: &Knob, kept: &str) -> String {
    fit(k, kept).unwrap_or_else(|| k.today.to_string())
}

/// A chip of a Ticks or an Order row pressed (`cur` its value now): ticked or not; one place earlier, the first going
/// last (dragged into place from 3D on).
pub fn press(k: &Knob, cur: &str, name: &str) -> Option<String> {
    match k.kind {
        Kind::Ticks(names) => {
            let mut t = ticked(names, cur)?;
            match t.iter().position(|n| *n == name) {
                Some(i) => drop(t.remove(i)),
                None => t.push(names.iter().copied().find(|n| *n == name)?),
            }
            Some(join(&names.iter().copied().filter(|n| t.contains(n)).collect::<Vec<_>>()))
        }
        Kind::Order(names) => {
            let mut o = ordered(names, cur)?;
            match o.iter().position(|n| *n == name)? {
                0 => o.rotate_left(1),
                i => o.swap(i - 1, i),
            }
            Some(join(&o))
        }
        _ => None,
    }
}

/// A value kept (one of its values; today's kept as none). False: not one of them.
pub fn put(store: &mut Store, k: &Knob, v: &str) -> bool {
    let Some(v) = fit(k, v) else { return false };
    store.set(k.key, if v == k.today { String::new() } else { v });
    true
}

/// A colour row's own colour picked: kept beside it, and Yours picked.
pub fn pick(store: &mut Store, k: &Knob, x: u32) {
    store.set(&format!("{}.rgb", k.key), format!("#{:06x}", x & 0xff_ffff));
    put(store, k, "Yours");
}

/// A colour row's own colour as kept (Yours picked or not).
pub fn rgb(store: &Store, k: &Knob) -> Option<u32> {
    crate::moods::hex_of(store.get(&format!("{}.rgb", k.key)))
}

impl App {
    /// A knob's value now, by its name: as kept, else today's ("" for no knob).
    pub fn knob(&self, label: &str) -> String {
        if label == crate::spread::ROW && crate::phone::tv() {
            return crate::spread::LOOKS[0].into(); // (a TV's panels stay beside its song, whatever a settings code says)
        }
        find(label).map_or_else(String::new, |k| value(k, self.store.get(k.key)))
    }

    /// … as a number (a Slide's, a Step's).
    pub fn knob_f(&self, label: &str) -> f32 {
        self.knob(label).parse().unwrap_or(0.)
    }

    /// A colour row's own colour (0xrrggbb) while Yours is picked; none: its named choice is in force.
    pub fn knob_rgb(&self, label: &str) -> Option<u32> {
        let k = find(label).filter(|k| colour(k))?;
        (self.knob(label) == "Yours").then(|| self.knob_start(k))
    }

    /// A Ticks knob's names ticked, an Order knob's names in your order.
    pub fn knob_list(&self, label: &str) -> Vec<&'static str> {
        let (Some(k), v) = (find(label), self.knob(label)) else { return vec![] };
        match k.kind {
            Kind::Ticks(n) => ticked(n, &v),
            Kind::Order(n) => ordered(n, &v),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// A knob as a Settings row (an Order's chips in your order).
    pub(crate) fn knob_row(&self, k: &'static Knob) -> Row {
        let cur = value(k, self.store.get(k.key));
        let kind = match k.kind {
            Kind::Order(n) => Kind::Order(crate::pfind::names(ordered(n, &cur).unwrap_or_default())),
            kind => kind,
        };
        Row { label: k.label, kind, cur, note: k.note.to_string(), live: true, soon: vec![] }
    }

    /// The new knobs behind a door that show now (on this device, their `when` holding), as rows.
    pub(crate) fn knob_rows(&self, door: Door) -> Vec<Row> {
        list().iter().copied().filter(|k| new(k) && k.door == door && self.knob_shown(k)).map(|k| self.knob_row(k)).collect()
    }

    /// Every knob as a row, whether it shows now or not (presets.rs: a code may hold any).
    pub(crate) fn knob_rows_all(&self) -> Vec<Row> {
        list().iter().copied().filter(|k| new(k)).map(|k| self.knob_row(k)).collect()
    }

    /// Rows from before that a knob took over: its kind and value in their place (its note, where it has one).
    pub(crate) fn knobs_take(&self, rows: &mut [Row]) {
        for r in rows.iter_mut() {
            if let Some(k) = find(r.label) {
                let n = self.knob_row(k);
                (r.kind, r.cur) = (n.kind, n.cur);
                if !k.note.is_empty() {
                    r.note = n.note;
                }
            }
        }
    }

    // (its parent shown too: a choice under a hidden row is hidden with it — Overlay lines in turn under Overlay next
    // line, with the overlay off or not on this computer, the checker's 23 Dec)
    fn knob_shown(&self, k: &Knob) -> bool {
        !(k.pc && crate::phone::on()) && k.when.is_none_or(|(l, v)| self.row_cur(l) == v && line(l).is_none_or(|p| self.knob_shown(p)))
    }

    // a row's value now, by its name: a knob's, a part's own, the mood menu's, Settings'
    fn row_cur(&self, label: &str) -> String {
        if find(label).is_some() {
            return self.knob(label);
        }
        if label == "Theme" {
            return self.theme_name().into(); // (the mood menu's cards: none of the rows below)
        }
        self.part_row(label).or_else(|| self.mood_base().into_iter().chain(self.setting_rows_in(true)).find(|r| r.label == label).map(|r| r.cur)).unwrap_or_default()
    }

    /// part_row's first: a knob's value.
    pub fn knobs_row(&self, label: &str) -> Option<String> {
        find(label).map(|k| value(k, self.store.get(k.key)))
    }

    /// A knob's choice pressed (settings.rs's set, before anything else, so a knob can take over any row): kept. A colour
    /// row's Yours is picked at once, in your own colour (none yet: the mood's of the moment), and the app's picker opens
    /// on it: a change kept as it's made, Cancel the row as it was before Yours — its choice and its own colour
    /// (Yours=#rrggbb: that colour, no picker — the tests'). False: no knob has that name, or a row taken over is pressed
    /// for something not a value (its own button: Move it, Choose…), which its own code does.
    pub fn knobs_set(&mut self, label: &str, v: &str) -> bool {
        let Some(k) = find(label) else { return false };
        if colour(k) {
            if let Some(x) = v.strip_prefix("Yours=").and_then(crate::moods::hex_of) {
                self.knobs_pick(k.key, x);
                return true;
            }
            if v == "Yours" {
                let (key, now) = (k.key, self.knob_start(k));
                let was = crate::Msg::PickBack(key, self.store.get(key).to_string(), self.store.get(&format!("{key}.rgb")).to_string());
                self.knobs_pick(key, now);
                self.pick_colour(k.label, now, move |x| crate::Msg::Pick(key, x));
                crate::picker::on_cancel(was); // (Cancel, Esc, a press outside it: Mood again, say — never Yours left in the colour before)
                return true;
            }
        }
        let ok = fit(k, v).is_some();
        if ok {
            self.knobs_put(label, v);
            if label == crate::spread::ROW && self.panel == Some(crate::Panel::Settings) {
                crate::swipe::want_now(label); // (Settings itself drawn the other way: still where that was pressed)
            }
        }
        ok || new(k)
    }

    /// A knob's value kept as it is, nothing opened (a code applied: presets.rs).
    pub(crate) fn knobs_put(&mut self, label: &str, v: &str) {
        if let Some(k) = find(label).filter(|k| put(&mut self.store, k, v)) {
            self.drawn[0][0] = -1.; // (a still backdrop drawn afresh with it)
            self.note(format!("knob {} = {}", k.label, self.knob(k.label)));
        }
    }

    /// A colour picked for a colour row (Msg::Pick: the picker's every change, the phone's sheet's): kept beside it, Yours
    /// picked.
    pub fn knobs_pick(&mut self, key: &str, x: u32) {
        if let Some(k) = list().iter().copied().find(|k| k.key == key && colour(k)) {
            pick(&mut self.store, k, x);
            self.drawn[0][0] = -1.;
            self.note(format!("knob {} = Yours #{:06x}", k.label, x & 0xff_ffff));
        }
    }

    /// … its Yours undone (Msg::PickBack: the picker cancelled): its choice and its own colour as they were kept before.
    pub fn knobs_pick_back(&mut self, key: &str, v: &str, rgb: &str) {
        if let Some(k) = list().iter().copied().find(|k| k.key == key && colour(k)) {
            self.store.set(key, v.to_string());
            self.store.set(&format!("{key}.rgb"), rgb.to_string());
            self.drawn[0][0] = -1.;
            self.note(format!("knob {} = {}", k.label, self.knob(k.label)));
        }
    }

    // where a colour row's own colour starts: as kept, else the mood's colour of the moment (as the island's)
    fn knob_start(&self, k: &Knob) -> u32 {
        let m = self.pal[1].map(|c| (c.clamp(0., 1.) * 255.).round() as u32);
        rgb(&self.store, k).unwrap_or(m[0] << 16 | m[1] << 8 | m[2])
    }

    /// A colour row's dot on its Yours chip: its own colour, else the one the picker would open at.
    pub(crate) fn knob_dot(&self, label: &str) -> Option<eframe::egui::Color32> {
        find(label).filter(|k| colour(k)).map(|k| crate::ui::rgb(self.knob_start(k)))
    }

    /// The values of the choices the phone's own screens draw (Kotlin's Look.c), each by its key less "netherflow." and
    /// "k.", a colour row's own colour beside it ("<key>.rgb") while Yours is picked.
    pub(crate) fn knob_look(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        for k in list().iter().filter(|k| k.kt && !k.key.is_empty()) {
            let short = k.key.trim_start_matches("netherflow.").trim_start_matches("k.");
            m.insert(short.into(), self.knob(k.label).into());
            if let Some(x) = self.knob_rgb(k.label) {
                m.insert(format!("{short}.rgb"), format!("#{x:06x}").into());
            }
        }
        m.into()
    }

    /// Customize's rows as they show now, each with its page: the first page's own, then a page for each part with any —
    /// its rows from before as Settings has them (shown now), its new choices shown now, its reset. The computer's own
    /// left out on a phone.
    pub(crate) fn custom_pages(&self) -> Vec<(&'static str, Row)> {
        let row = |label: &'static str, names: &'static [&'static str], note: &str| Row { label, kind: Kind::Seg(names), cur: String::new(), note: note.to_string(), live: true, soon: vec![] };
        let mut out = vec![
            (START, row(MOODS, OPEN, "Moods, backgrounds and Extreme lyrics.")),
            (START, row(SOUND, OPEN, "The equalizer and the sound's tools.")),
            (START, row(ALL, RESET, "Every page here back to how it came. The mood menu and Sound panel keep theirs.")),
        ];
        let mut set = self.themes_rows(self.setting_rows_in(true), false);
        for (i, &(part, table)) in PARTS.iter().enumerate() {
            let here: Vec<&'static Knob> = table.iter().filter(|k| k.door == Door::Customize && !(k.pc && crate::phone::on())).collect();
            let mut rows = Vec::new();
            for k in here.iter().filter(|k| !new(k)) {
                if let Some(j) = set.iter().position(|r| r.label == k.label) {
                    rows.push(set.remove(j));
                }
            }
            rows.extend(here.iter().filter(|k| new(k) && self.knob_shown(k)).map(|&k| self.knob_row(k)));
            if !rows.is_empty() {
                // (no reset on a page of nothing this computer has: Linux's overlay, not there yet)
                if rows.iter().any(|r| r.live) {
                    rows.push(row(resets()[i], RESET, "This page back to how it came. Your presets keep a way back."));
                }
                out.extend(rows.into_iter().map(|r| (page(part), r)));
            }
        }
        out
    }

    /// Customize's own presses (settings.rs's set, after the knobs'): its row in Settings, the first page's cards, the
    /// resets. False: none of them.
    pub(crate) fn customize_set(&mut self, ctx: &egui::Context, label: &str) -> bool {
        let to = match label {
            ROW => Panel::Settings,
            MOODS => Panel::Moods,
            SOUND => Panel::Eq,
            ALL => {
                self.customize_reset(ctx, None);
                return true;
            }
            l => match resets().iter().position(|r| *r == l) {
                Some(i) => {
                    self.customize_reset(ctx, Some(i));
                    return true;
                }
                None => return false,
            },
        };
        if to == Panel::Settings {
            crate::pfind::esc(ctx, Some(Panel::Settings)); // (Settings' search line, Customize's too: what it held cleared)
        }
        (self.panel, self.custom, self.scroll) = (Some(to), to == Panel::Settings, 0.);
        true
    }

    /// A page of Customize back to how it came (`part`: its place in PARTS; none: every page), its On or Off as it is
    /// (SWITCHES), as a code is used — how things were kept first as "Before reset: <page>" (presets.rs), its rows and
    /// what it writes itself (written). Then what a code can't reach: a row hidden by its parent being off, a choice in no
    /// group, what's kept as nothing (KEPT) — each child before its parent. The panel stays on the page with the reset.
    fn customize_reset(&mut self, ctx: &egui::Context, part: Option<usize>) {
        let lines: Vec<&'static Knob> = PARTS.iter().enumerate().filter(|(i, _)| part.is_none_or(|p| p == *i)).flat_map(|(_, p)| p.1.iter()).filter(|k| k.door == Door::Customize && !(k.pc && crate::phone::on()) && !SWITCHES.contains(&k.label)).collect();
        let shown: Vec<(&str, String)> = self.themes_rows(self.setting_rows_in(true), false).into_iter().filter(|r| r.live).map(|r| (r.label, r.cur)).collect();
        let name = format!("reset: {}", part.map_or("all", |p| page(PARTS[p].0)));
        let code = crate::presets::Code { name, s: lines.iter().filter(|k| kept(k.label).is_none()).map(|k| (k.label, today(k).to_string())).collect(), ..Default::default() };
        let keep = self.knobs_kept(lines.iter().filter_map(|k| written(k)));
        self.presets_use(ctx, &code, true, Some((lines.iter().map(|k| k.label).collect(), keep)));
        for k in lines.iter().rev() {
            match k.label {
                _ if !k.key.is_empty() => self.store.set(k.key, String::new()), // (a choice of its own, or a row it took over: none kept)
                l if kept(l).is_some() => self.store.set(kept(l).unwrap_or_default(), String::new()),
                l @ ("Top buttons" | crate::place::ROW) if crate::phone::on() => self.phone_lay_reset(l == "Top buttons"), // (a phone's own two in their places: phone.rs)
                l => {
                    // (a row from before not at today's yet — shown as the reset began, or hidden then by its parent being
                    // off and read all the same, as the overlay's place is while it's off —: its own press)
                    let (was, now) = (shown.iter().find(|s| s.0 == l).map(|s| s.1.as_str()), self.row_cur(l));
                    if was.map_or(!now.is_empty(), |w| w != today(k)) && now != today(k) {
                        self.set(ctx, k.label, today(k).to_string());
                    }
                }
            }
        }
        self.drawn[0][0] = -1.; // (a still backdrop drawn afresh)
        crate::swipe::want_now(part.map_or(ALL, |p| resets()[p])); // (its rows came or went: never another part's page in its place)
    }

    /// What a page's reset writes itself, as it is now, by where it's kept (written): beside "Before reset: <page>" to
    /// come back with it (presets.rs) — never in a code.
    pub(crate) fn knobs_kept<'a>(&self, keys: impl Iterator<Item = &'a str>) -> serde_json::Map<String, serde_json::Value> {
        keys.map(|k| (k.to_string(), if k == crate::phone::TOP_ICONS { self.phone_top() } else { self.store.json(k).clone() })).collect()
    }

    /// … put back as it was (only where a reset writes: what's kept in Your presets never reaches another setting).
    pub(crate) fn knobs_kept_put(&mut self, kept: &serde_json::Map<String, serde_json::Value>) {
        let ours = |k: &str| [crate::phone::LAY, crate::phone::TOP_ICONS].contains(&k) || KEPT.iter().any(|x| x.1 == k) || list().iter().any(|x| !x.key.is_empty() && x.key == k);
        for (k, v) in kept.iter().filter(|(k, _)| ours(k)) {
            if k == crate::phone::TOP_ICONS {
                self.phone_top_put(v);
            } else {
                self.store.set(k, v.clone());
            }
        }
        self.drawn[0][0] = -1.;
    }

    /// The tests' log: Customize's pages, how many rows, its new choices shown (the first by name), every row of its
    /// pages not as it came (shown or not; one of KEPT: as it's kept), where Back is.
    pub(crate) fn customize_log(&self, ctx: &egui::Context) -> String {
        let rows = self.custom_pages();
        let mut names: Vec<&str> = Vec::new();
        for (p, _) in &rows {
            if !names.contains(p) {
                names.push(p);
            }
        }
        let knobs = self.knob_rows(Door::Customize);
        let moved = |k: &Knob, v: &str| !v.is_empty() && kept(k.label).map_or(v != today(k), |key| !self.store.get(key).is_empty());
        let changed: Vec<String> = PARTS.iter().flat_map(|p| p.1.iter()).filter(|k| k.door == Door::Customize).filter_map(|k| Some(self.row_cur(k.label)).filter(|v| moved(k, v)).map(|v| format!("{}={v}", k.label))).collect();
        let back = ctx.data(|d| d.get_temp::<egui::Pos2>(egui::Id::unique("customize-back"))).map_or("-".into(), |b| format!("{:.0}:{:.0}", b.x, b.y));
        let changed = if changed.is_empty() { "-".to_string() } else { changed.join(", ") };
        format!("   customize {} pages: {} | rows {} | knobs {} {} | changed {changed} | back {back}", names.len(), names.join(", "), rows.len(), knobs.len(), knobs.first().map_or("-", |r| r.label))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests' own knobs (in the lookup only while testing).
    pub(super) const TABLE: &[Knob] = &[
        Knob { label: "Test size", key: "netherflow.k.test.size", kind: Kind::Slide(16, 120, 2, " px"), today: "38", group: Some(2), old: &[("Small", "30"), ("Normal", "38"), ("Large", "48")], ..BASE },
        Knob { label: "Test edge", key: "netherflow.k.test.edge", kind: Kind::Seg(&["Soft", "Off", "Outline"]), today: "Soft", group: Some(2), ..BASE },
        Knob { label: "Test colour", key: "netherflow.k.test.colour", kind: Kind::Seg(&["Mood", "White", "Yours"]), today: "Mood", group: Some(1), door: Door::Moods, ..BASE },
        Knob { label: "Test scripts", key: "netherflow.k.test.scripts", kind: Kind::Ticks(&["Korean", "Japanese kana", "Cyrillic", "Greek"]), today: "Korean | Japanese kana | Cyrillic | Greek", group: Some(2), ..BASE },
        Knob { label: "Test order", key: "netherflow.k.test.order", kind: Kind::Order(&["Albums", "Playlists", "Recently played", "Folders"]), today: "Albums | Playlists | Recently played | Folders", group: Some(0), pc: true, ..BASE },
        Knob { label: "Test words", key: "netherflow.k.test.words", kind: Kind::Seg(&["Small", "Big"]), today: "Small", ..BASE },
    ];

    fn k(label: &str) -> &'static Knob {
        find(label).unwrap()
    }

    // nothing kept is today's look; a value that isn't one of a knob's, today's too; today's is kept as nothing
    #[test]
    fn empty_means_today() {
        let mut s = Store::open(None);
        for t in TABLE {
            assert_eq!(value(t, s.get(t.key)), t.today, "{}", t.label);
            assert!(takes(&t.kind, t.today), "{}: today's is one of its values", t.label);
        }
        assert_eq!(value(k("Test edge"), "Purple"), "Soft");
        assert!(put(&mut s, k("Test edge"), "Outline") && s.get("netherflow.k.test.edge") == "Outline");
        assert!(put(&mut s, k("Test edge"), "Soft") && s.get("netherflow.k.test.edge").is_empty(), "today's kept as nothing");
        assert!(!put(&mut s, k("Test edge"), "Purple") && s.get("netherflow.k.test.edge").is_empty());
    }

    // a row's old names keep their meaning (Small | Normal | Large as 30 | 38 | 48 px), kept and in codes alike
    #[test]
    fn old_names_read() {
        let t = k("Test size");
        assert_eq!([value(t, "Small"), value(t, "Normal"), value(t, "Large"), value(t, "")], ["30", "38", "48", "38"]);
        let mut s = Store::open(None);
        assert!(put(&mut s, t, "Large") && s.get(t.key) == "48");
        assert!(put(&mut s, t, "Normal") && s.get(t.key).is_empty(), "Normal is today's 38");
        let c = crate::presets::read(&crate::presets::make(&crate::presets::Code { s: vec![("Test size", "Small".into())], ..Default::default() })).unwrap();
        assert_eq!(c.s, vec![("Test size", "30".to_string())], "an old code's name read as its number");
    }

    // a Slide: whole numbers in its range, on its steps
    #[test]
    fn slide_range_and_step() {
        let t = k("Test size");
        for (v, ok) in [("16", true), ("120", true), ("38", true), ("14", false), ("122", false), ("39", false), ("38.0", false), ("", false), ("1e9", false)] {
            assert_eq!(takes(&t.kind, v), ok, "{v}");
        }
        let mut s = Store::open(None);
        assert!(put(&mut s, t, "120") && value(t, s.get(t.key)) == "120");
        assert!(!put(&mut s, t, "121") && value(t, s.get(t.key)) == "120");
    }

    // Ticks: their names in the table's order, none ticked "-"; a press ticks or unticks one
    #[test]
    fn ticks_names() {
        let t = k("Test scripts");
        assert_eq!(fit(t, "Greek | Korean").as_deref(), Some("Korean | Greek"), "put in the table's order");
        assert_eq!(fit(t, "-").as_deref(), Some("-"));
        assert_eq!(fit(t, "Korean | Hindi"), None, "a name that isn't the table's");
        assert!(takes(&t.kind, "Korean | Greek") && !takes(&t.kind, "Greek | Korean") && !takes(&t.kind, ""));
        let all = t.today;
        let one = press(t, all, "Cyrillic").unwrap();
        assert_eq!(one, "Korean | Japanese kana | Greek");
        assert_eq!(press(t, &one, "Cyrillic").as_deref(), Some(all), "ticked again, in its place");
        let none = ["Korean", "Japanese kana", "Greek"].iter().fold(one, |v, n| press(t, &v, n).unwrap());
        assert_eq!(none, "-", "none ticked is kept, never read as today's");
        let mut s = Store::open(None);
        assert!(put(&mut s, t, &none) && value(t, s.get(t.key)) == "-");
        assert_eq!(press(t, all, "Hindi"), None);
    }

    // Order: every name once, in your order; a press moves one a place earlier, the first going last
    #[test]
    fn order_is_a_permutation() {
        let t = k("Test order");
        assert!(takes(&t.kind, "Folders | Albums | Playlists | Recently played"));
        for bad in ["Albums | Playlists | Recently played", "Albums | Albums | Playlists | Folders", "Albums | Playlists | Recently played | Folders | Radio", ""] {
            assert!(!takes(&t.kind, bad) && fit(t, bad).is_none(), "{bad}");
        }
        assert_eq!(press(t, t.today, "Recently played").as_deref(), Some("Albums | Recently played | Playlists | Folders"));
        assert_eq!(press(t, t.today, "Albums").as_deref(), Some("Playlists | Recently played | Folders | Albums"));
        // (pressed round, any order is reached, and each is a permutation)
        let mut v = t.today.to_string();
        for _ in 0..12 {
            v = press(t, &v, "Folders").unwrap();
            assert!(takes(&t.kind, &v), "{v}");
        }
    }

    // a colour picked: kept beside the row as <key>.rgb, Yours picked; the colour stays when another choice is picked
    #[test]
    fn pick_writes_rgb_and_yours() {
        let (t, mut s) = (k("Test colour"), Store::open(None));
        assert!(colour(t) && !colour(k("Test edge")));
        assert_eq!(rgb(&s, t), None);
        pick(&mut s, t, 0x12ab34);
        assert_eq!((s.get("netherflow.k.test.colour.rgb"), value(t, s.get(t.key)).as_str(), rgb(&s, t)), ("#12ab34", "Yours", Some(0x12ab34)));
        assert!(put(&mut s, t, "White") && rgb(&s, t) == Some(0x12ab34), "kept for the next time Yours is picked");
        assert!(colours().any(|k| k.label == "Test colour") && colours().all(colour));
    }

    // a code with knobs: those not at today's ride by name, picked colours as one strict map, and the groups whose knobs
    // it holds whole (a knob of them it doesn't hold goes back to today's); bad colours dropped and counted
    #[test]
    fn a_code_round_trip_with_colours() {
        use crate::presets::{make, read, Code};
        let c = Code { name: "Mine".into(), s: vec![("Lyrics animation", "NFF".into()), ("Test size", "64".into()), ("Test scripts", "Korean | Greek".into()), ("Test colour", "Yours".into())], rgb: vec![("Test colour", 0xff4a1c)], whole: Some([false, true, true, false, false, false]), ..Default::default() };
        let back = read(&make(&c)).unwrap();
        assert_eq!(back, Code { s: vec![("Test colour", "Yours".into()), ("Lyrics animation", "NFF".into()), ("Test size", "64".into()), ("Test scripts", "Korean | Greek".into())], ..c.clone() }, "in the groups' order");
        assert_eq!(back.count(), 5, "four rows and the colours");
        assert!(back.about().contains("Mood and background") && back.about().contains("Song page and lyrics"));
        // (a colour for no colour row, or not exactly #rrggbb: dropped and counted; the rest kept)
        let j = serde_json::json!({ "v": 1, "s": { "Test edge": "Off" }, "x": { "rgb": { "Test colour": "#00ff88", "Test edge": "#123456", "Nope": "#123456" }, "k": [2, 2] } });
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::Write::write_all(&mut z, j.to_string().as_bytes()).unwrap();
        use base64::Engine;
        let code = format!("NF1-{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap()));
        let b = read(&code).unwrap();
        assert_eq!((b.rgb, b.whole, b.skipped), (vec![("Test colour", 0x00ff88)], None, 3), "two colours that aren't, the groups twice");
        let bad = serde_json::json!({ "v": 1, "s": { "Test edge": "Off" }, "x": { "rgb": { "Test colour": "#0f8" } } });
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::Write::write_all(&mut z, bad.to_string().as_bytes()).unwrap();
        let b = read(&format!("NF1-{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap()))).unwrap();
        assert_eq!((b.rgb.len(), b.skipped), (0, 1));
        // (a knob with no group never rides)
        let c = read(&make(&Code { s: vec![("Smooth mix", "On".into()), ("Test words", "Big".into())], ..Default::default() })).unwrap();
        assert_eq!((c.s, c.skipped), (vec![("Smooth mix", "On".to_string())], 1));
    }

    // Customize's pages: a name each, none twice; a reset row each, named by its page, never a row's name
    #[test]
    fn pages_and_resets() {
        let pages: Vec<&str> = PARTS.iter().map(|p| page(p.0)).collect();
        assert!(pages.iter().all(|p| pages.iter().filter(|x| *x == p).count() == 1 && *p != START), "{pages:?}");
        assert_eq!((resets().len(), resets()[1], resets()[7]), (PARTS.len(), "Reset lyrics", "Reset frosted background"));
        for r in resets() {
            assert!(line(r).is_none() && own(r) == Some(*r) && crate::settings::label(r) == Some(*r), "{r}");
        }
        assert_eq!((own(MOODS), own(SOUND), own(ALL)), (Some(MOODS), Some(SOUND), Some(ALL)));
        assert!(own("Reset everything").is_none() && own(ROW).is_none(), "Customize itself is Settings' row");
        assert!(tag("Test edge").is_none() && tag("Lyrics size").is_none(), "only a part's new choices are said to be in Customize");
        assert!(is_reset(ALL) && is_reset("Reset fonts") && !is_reset(MOODS) && !is_reset("Lyrics size"));
    }

    // a reset's way back: what it writes itself, not through a code, kept beside "Before reset: <page>" — so every line
    // it puts back comes back (the overlay's place, in no code, too)
    #[test]
    fn a_reset_keeps_what_it_writes() {
        let shared: Vec<&str> = crate::presets::GROUPS.iter().flat_map(|g| g.1.iter().copied()).collect();
        for k in PARTS.iter().flat_map(|p| p.1.iter()).filter(|k| k.door == Door::Customize) {
            assert!(written(k).is_some() || shared.contains(&k.label) && k.key.is_empty(), "{}: its reset can't be undone", k.label);
        }
        // (and each page's way back holds a line of its own in a code — or, none of its lines in one (Settings panel's), only
        // what its reset wrote itself — never all of how things were: presets_use)
        for (p, phone) in PARTS.iter().flat_map(|p| [(p, false), (p, true)]) {
            let on: Vec<&Knob> = p.1.iter().filter(|k| k.door == Door::Customize && !(phone && k.pc) && !SWITCHES.contains(&k.label)).collect();
            let coded = on.iter().any(|k| shared.contains(&k.label) || new(k) && k.group.is_some());
            assert!(on.is_empty() || coded || on.iter().all(|k| written(k).is_some()), "{}: its way back holds none of its own", p.0);
        }
        assert_eq!(written(line("Overlay across").unwrap()), Some("netherflow.k.overlay.across"));
        assert_eq!(written(line(crate::settings::FROSTED).unwrap()), Some("netherflow.frosted"));
        assert_eq!(written(line("Overlay see-through").unwrap()), None, "a row from before: in the code"); // (Lyrics size: taken over since, part-n9-ly)
    }

    // what a reset leaves as it is: a part's own On or Off, one of its page's rows (a name gone from the tables would let a
    // reset turn it off again unseen — the checker's "Reset overlay lyrics turns the overlay off", 23 Dec)
    #[test]
    fn a_reset_never_turns_a_part_on_or_off() {
        for s in SWITCHES {
            let k = line(s).unwrap_or_else(|| panic!("{s}: no such row"));
            assert!(k.door == Door::Customize && k.key.is_empty() && ["On", "Off"].contains(&k.today), "{s}");
        }
    }

    // the tables: each name once, a row from before only by its name in the presets (so a reset reaches it), a new one
    // kept under netherflow.k.<its part>., in a group that is one, today's value one of its own
    #[test]
    fn the_tables_hold() {
        let mut seen = std::collections::HashSet::new();
        let shared: Vec<&str> = crate::presets::GROUPS.iter().flat_map(|g| g.1.iter().copied()).collect();
        for (part, table) in PARTS {
            for t in table {
                assert!(seen.insert(t.label), "{} twice", t.label);
                assert!(t.group.is_none_or(|g| g < 6), "{}", t.label);
                if let Kind::Slide(a, b, s, _) = t.kind {
                    // (the phone's slider counts its steps from 0, the computer's line from its start: the same only so)
                    assert!(s > 0 && a % s == 0 && b % s == 0 && a < b, "{}: its ends on its steps", t.label);
                }
                if new(t) {
                    assert!(t.key.starts_with(&format!("netherflow.k.{part}.")), "{} kept under its part", t.label);
                    assert!(takes(&t.kind, t.today), "{}: today's is one of its values", t.label);
                    assert!(!shared.contains(&t.label) && crate::settings::label(t.label) == Some(t.label), "{} a new name, found as a row", t.label);
                } else {
                    assert!(shared.contains(&t.label), "{} ({part}) is a row a code holds", t.label);
                    assert!(t.key.is_empty() || takes(&t.kind, t.today), "{}", t.label);
                }
            }
        }
        let kept: Vec<&str> = PARTS.iter().flat_map(|p| p.1.iter()).filter(|t| new(t)).map(|t| t.key).collect();
        assert!(kept.iter().all(|k| kept.iter().filter(|x| *x == k).count() == 1), "no key twice");
    }
}
