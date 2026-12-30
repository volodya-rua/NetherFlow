// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! What opens over the phone's pages, as blocks: the queue, Settings, the moods. {key, t, s, full, blocks}: `full`, a panel
//! under the app's head; else a card at the bottom.
use super::*;
use crate::{moods, Repeat};

pub(crate) mod more; // (the Equalizer, Listen together, Cast, Sync, the questions and boxes the parts ask)

// (a row of Settings or Customize held: its name and its page, its menu open — Hide | Pin: knobs/setpanel.rs)
static ROW_MENU: std::sync::Mutex<Option<(&'static str, String)>> = std::sync::Mutex::new(None);

impl App {
    pub(super) fn panels_sheet(&mut self, p: Panel) -> Value {
        let mut v = match p {
            Panel::Queue => self.queue_sheet(),
            Panel::Settings if self.custom => self.customize_sheet(), // (Settings' third mode: knobs.rs)
            Panel::Settings => self.settings_sheet(),
            Panel::Moods => self.moods_sheet(),
            p => self.more_sheet(p),
        };
        v["full"] = true.into(); // (under the app's head, as on the computer)
        v
    }
    /// What a part has open over everything (a question, a box, a menu of its own).
    pub(super) fn panels_over(&mut self) -> Option<Value> {
        self.more_over().or_else(|| self.row_menu_sheet())
    }
    /// A press only the phone's panels know; false: none of them.
    pub(super) fn panels_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        let (name, arg) = word.split_once(':').unwrap_or((word, ""));
        match name {
            // (the queue's rows in another order: q<u or r>:<from>:<to>, from the first shown)
            "qu" | "qr" => {
                let mut n = arg.split(':').filter_map(|x| x.parse::<usize>().ok());
                let lo = if name == "qu" { 0 } else { self.pl.qi + 1 };
                if let (Some(a), Some(b)) = (n.next(), n.next()) {
                    self.act(ctx, Act::Move { up: name == "qu", from: lo + a, to: lo + b });
                }
            }
            "group" => self.phone.group = arg.to_string(), // (Settings shown at one of its sections)
            // (Settings' ways, on top of its page: Classic | Advanced | Yours | Customize)
            "way" => {
                self.custom = false;
                self.act(ctx, if arg == crate::knobs::ROW { Act::Set(crate::knobs::ROW, "Open".into()) } else { Act::Set("Settings", arg.to_string()) });
            }
            // (Settings page order on a phone: a page moved up past the one before it there — over the computer's own
            // pages between them, which a phone hasn't —, as a computer's press moves it past the one before it)
            "pageup" => {
                let (here, k) = (self.phone_pages(), crate::knobs::find(settings::ORDER_ROW));
                let seen = |v: &str| v.split('|').filter_map(|n| here.iter().copied().find(|h| *h == n.trim())).collect::<Vec<_>>();
                let (mut v, was) = (self.knob(settings::ORDER_ROW), seen(&self.knob(settings::ORDER_ROW)));
                for _ in 0..settings::PAGES.len() {
                    match k.and_then(|k| crate::knobs::press(k, &v, arg)) {
                        Some(n) => v = n,
                        None => break,
                    }
                    if seen(&v) != was {
                        break;
                    }
                }
                if seen(&v) != was {
                    self.act(ctx, Act::Set(settings::ORDER_ROW, v));
                }
            }
            // (a row of Settings or Customize held: its menu — rowmenu:<its page>=<its name>)
            "rowmenu" => {
                let (page, label) = arg.split_once('=').unwrap_or(("", arg));
                *ROW_MENU.lock().unwrap() = settings::label(label).map(|l| (l, page.to_string()));
            }
            // (one of its items pressed — rowset:<Hide or Pin>=<its value> —: done, the menu closed, as on a computer)
            "rowset" => {
                *ROW_MENU.lock().unwrap() = None;
                if let Some((row, v)) = arg.split_once('=').and_then(|(r, v)| Some((settings::label(r)?, v.to_string()))) {
                    self.act(ctx, Act::Set(row, v));
                }
            }
            _ => return self.more_word(ctx, word),
        }
        true
    }
    /// The phone's Back on a panel with pages of its own; false: none open.
    pub(super) fn panels_back(&mut self, ctx: &egui::Context) -> bool {
        if ROW_MENU.lock().unwrap().take().is_some() {
            return true; // (a row's menu: closed)
        }
        if std::mem::take(&mut self.custom) {
            return true; // (Customize: back to Settings)
        }
        self.phone.group.clear();
        self.more_shut(ctx)
    }

    // what plays next, as the computer's queue has it (screen.rs)
    fn queue_sheet(&mut self) -> Value {
        let mut b = Vec::new();
        let shuffled = self.pl.shuffling();
        let mut left = if shuffled { self.pl.shuffle_order(50) } else { Vec::new() };
        // (Autoplay's own at the end are listed under its head, while that's there: radio.rs)
        let auto = self.pl.current.is_some() && self.pl.repeat == Repeat::Off;
        let theirs = if auto && self.radio_lists() { self.radio_tail().len() } else { 0 };
        let own = (if shuffled { self.pl.round_left() } else { self.pl.rest().len() }).saturating_sub(theirs);
        left.truncate(own);
        let mut list = |a: &mut App, head: &str, x: Option<(&str, Act)>, l: Vec<(Track, Act, Option<Act>)>, mv: &str| {
            let mut t = title(head);
            if let Some((w, act)) = x {
                (t["x"], t["do"]) = (w.into(), a.tap(act).into());
            }
            b.push(t);
            if l.is_empty() {
                return;
            }
            let rows: Vec<Value> = l
                .into_iter()
                .map(|(t, play, drop)| {
                    let mut r = a.row_of(&t, play);
                    (r["a"], r["x"]) = (t.artist.as_str().into(), "".into()); // (as the computer's: its artist alone, no time)
                    if let Some(d) = drop {
                        r["drop"] = a.tap(d).into();
                    }
                    r
                })
                .collect();
            let mut s = json!({ "k": "songs", "rows": rows });
            if !mv.is_empty() {
                s["move"] = mv.into();
            }
            b.push(s);
        };
        if let Some(c) = self.pl.current.clone() {
            list(self, "Now playing", None, vec![(c, Act::Toggle, None)], "");
        }
        if !self.pl.up_next.is_empty() {
            let l = self.pl.up_next.iter().enumerate().map(|(i, t)| (t.clone(), Act::PlayUp(i), Some(Act::DropUp(i)))).collect();
            list(self, "Next in queue", Some(("Clear", Act::ClearUp)), l, "qu");
        }
        if !left.is_empty() {
            let l = left.iter().map(|t| (t.clone(), Act::PlayRest(self.pl.queue.iter().position(|q| q.id == t.id).unwrap_or(0)), None)).collect();
            list(self, "Next, shuffled", Some(("Shuffle off", Act::Shuffle)), l, "");
        }
        let at = self.pl.qi + 1;
        let rest: Vec<_> = if shuffled { vec![] } else { self.pl.rest().iter().take(own.min(50)).enumerate().map(|(k, t)| (t.clone(), Act::PlayRest(at + k), Some(Act::DropRest(at + k)))).collect() };
        let none = rest.is_empty() && left.is_empty() && self.pl.up_next.is_empty();
        if !rest.is_empty() {
            list(self, "Next from the list", None, rest, "qr");
        }
        if own > 50 && self.experimental() {
            list(self, &format!("Then {} more", own - 50), None, vec![], "");
        }
        let song = self.pl.current.is_some();
        if auto {
            let (head, (w, act), rows, note) = self.radio_queue();
            list(self, &head.replace(" | ", ": "), Some((w, act)), rows, "");
            b.extend(note.map(|n| text(n, "note")));
        } else if !song || none {
            b.push(empty("QUEUE", "Nothing up next", "On any song, ⋯ then Add to queue."));
        }
        json!({ "key": "queue", "t": "Queue", "full": true, "blocks": b })
    }

    /// Settings' pages a phone has, by name (settings_sheet's: a section with a row of its there — one of one row joins
    /// the page before it, but Fonts —), in the app's order.
    pub(super) fn phone_pages(&self) -> Vec<&'static str> {
        let rows = self.themes_rows(self.setting_rows(), false);
        settings::sections(&rows)
            .into_iter()
            .filter(|(g, l)| {
                let n = l.iter().filter(|r| phone_row(r)).count() + self.own_rows(g).len();
                n > 1 || (n == 1 && *g == "Fonts")
            })
            .map(|(g, _)| g)
            .collect()
    }

    // What Settings can be, over its pages (Spread.kt; as a card, its first two rows).
    fn ways(&self) -> Value {
        let on = if self.custom { crate::knobs::ROW } else { self.set_mode() };
        ["Classic", "Advanced", settings::YOURS, crate::knobs::ROW].iter().map(|m| json!({ "t": m, "on": *m == on, "do": format!("way:{m}") })).collect()
    }

    // Settings, as the computer's panel: its sections as pages that slide; `find` looks through all of them
    fn settings_sheet(&mut self) -> Value {
        let paged = self.experimental() && self.set_mode() != settings::YOURS;
        let rows = self.themes_rows(self.setting_rows(), false);
        // (the computer's pages by their names, in their order: settings.rs's GROUPS; home's one row there is the phone's
        // own two, first on Home's page)
        let mut pages: Vec<(&'static str, Vec<Value>)> = Vec::new();
        let notes = self.knob(settings::NOTES_ROW) == "Shown"; // (Settings your way: knobs/setpanel.rs — Yours first, your order, what you hid gone)
        for (n, l) in self.set_sections(&rows) {
            let l = l.into_iter().filter(|r| phone_row(r) && !(paged && ["Settings", crate::knobs::ROW].contains(&r.label)));
            let mut own = self.own_rows(n); // (own.rs: the phone's own)
            let mut of: Vec<Value> = if n == "Home" { std::mem::take(&mut own) } else { Vec::new() };
            for r in l {
                of.push(match r.label {
                    "Top buttons" => self.phone_lay(true),
                    crate::place::ROW => self.phone_lay(false),
                    crate::knobs::ROW => json!({ "k": "rows", "items": [{ "t": r.label, "s": r.note, "icon": "LOOK", "do": format!("set:{}=Open", r.label), "go": true }] }), // (Customize: its own sheet)
                    _ => held(self.setting(r), r.label, notes),
                });
                if r.label == "Update" {
                    of.push(self.news_block()); // (under it: what's new)
                }
            }
            let i = of.iter().position(|r| r["t"] == crate::place::ROW).map_or(of.len(), |i| i + 1); // (Player's own: right after its Layout)
            of.splice(i..i, own);
            if !of.is_empty() {
                pages.push((n, of));
            }
        }
        let mut b = Vec::new();
        for (n, of) in settings::joined(pages) {
            b.push(title(n));
            b.extend(of.into_iter().map(|v| on_page(v, n))); // (a row held: its page with its name)
        }
        b.push(title("About"));
        let about = self.tap(Act::Open(View::About));
        b.push(json!({ "k": "rows", "items": [{ "t": "About NetherFlow", "s": "What it is, who made it", "icon": "INFO", "do": about, "go": true }, { "t": "Equalizer and sound", "icon": "EQ", "do": "eq", "go": true }, { "t": "Moods and backgrounds", "icon": "MOON", "do": "moods", "go": true }] }));
        let tabs = self.knob(settings::LIST_ROW) != "One long list"; // (one long list: every page under its name)
        json!({ "key": "settings", "t": "Settings", "full": true, "tabs": tabs, "find": "Find a setting", "at": self.phone.group, "ways": self.ways(), "blocks": b })
    }

    // Customize, as the computer's (knobs.rs): a page for each part, the first page's two cards as rows that go on, a
    // step in from Settings; the computer's own choices left out (custom_pages), its Top buttons and Layout the phone's own
    fn customize_sheet(&mut self) -> Value {
        let mut b: Vec<Value> = Vec::new();
        let mut on = "";
        let notes = self.knob(settings::NOTES_ROW) == "Shown";
        for (pg, r) in self.setpanel_custom(self.custom_pages()) { // (your hidden pages out: knobs/setpanel.rs)
            if pg != on {
                b.push(title(pg));
                on = pg;
            }
            let card = match r.label {
                crate::knobs::MOODS => Some(("MOON", "moods")),
                crate::knobs::SOUND => Some(("EQ", "eq")),
                _ => None,
            };
            if let Some((icon, go)) = card {
                let item = json!({ "t": r.label, "s": r.note, "icon": icon, "do": go, "go": true });
                match b.last_mut().filter(|l| l["k"] == "rows") {
                    Some(l) => l["items"].as_array_mut().into_iter().for_each(|a| a.push(item.clone())),
                    None => b.push(json!({ "k": "rows", "items": [item] })),
                }
                continue;
            }
            b.push(match r.label {
                "Top buttons" => self.phone_lay(true),
                crate::place::ROW | crate::spread::ROW if tv() => continue,
                crate::place::ROW => self.phone_lay(false),
                _ if !r.live => continue,
                _ => on_page(held(self.setting(&r), r.label, notes), pg),
            });
        }
        let tabs = self.knob(settings::LIST_ROW) != "One long list";
        json!({ "key": "customize", "t": "Customize", "full": true, "deep": true, "tabs": tabs, "find": "Find a choice", "ways": self.ways(), "blocks": b })
    }

    // a row's menu, held on a phone (rowmenu:<page>=<name>): its name, its note, Hide this row | Hide this page | Pin to
    // Yours, as the computer's right press gives them (knobs/setpanel.rs); gone once Settings is
    fn row_menu_sheet(&mut self) -> Option<Value> {
        let mut m = ROW_MENU.lock().unwrap();
        let (label, page) = m.clone()?;
        let items = if self.panel == Some(Panel::Settings) { self.row_menu_items(label, &page) } else { vec![] };
        if items.is_empty() {
            *m = None;
            return None;
        }
        let note = phone_say(&self.row_note(label));
        let rows: Vec<Value> = items.into_iter().map(|(plus, words, row, v)| json!({ "t": words, "icon": if plus { "PLUS" } else { "MINUS" }, "do": format!("rowset:{row}={v}") })).collect();
        Some(json!({ "key": "rowmenu", "by": true, "t": label, "s": note, "blocks": [{ "k": "rows", "items": rows }] }))
    }

    // the mood menu, as the computer's (settings.rs): Themes, Moods, Backgrounds, Your own, Settings
    fn moods_sheet(&mut self) -> Value {
        let on = self.mood_pref();
        let go = |n: &str| format!("set:Mood={n}");
        let mut m = Vec::new();
        if self.theme().is_none() {
            let mut swing = moods::swing_dots();
            swing.extend(swing.first().copied());
            let mine = self.custom_mood();
            let mine: Vec<u32> = [mine.ink, mine.a, mine.b].into_iter().flat_map(|c| [c; 8]).collect();
            m.push(json!({ "t": "Auto | from cover", "c": [0xff4a1c, 0xd4ff1a, 0x5ce9ff, 0xa066ff, 0xff4a1c], "on": on == "Auto", "do": go("Auto") }));
            m.push(json!({ "t": "Mood swing | every colour", "c": swing, "on": on == moods::SWING_NAME, "do": go(moods::SWING_NAME) }));
            let mut all: Vec<_> = moods::MOODS.iter().collect();
            if self.experimental() {
                let wall = crate::spread::moods::bars(); // (in the wall's order, one run round the hues)
                all.sort_by_key(|m| wall.iter().position(|n| *n == m.name));
            }
            m.extend(all.iter().map(|m| json!({ "t": m.name, "c": [m.bg, m.a, m.b, m.ink], "on": on == m.name, "do": go(m.name) })));
            m.push(json!({ "t": "Custom", "c": mine, "on": on == "Custom", "do": go("Custom") }));
        }
        let theme = self.theme_name();
        let mut t = vec![json!({ "t": "NetherFlow", "c": [0x0b0b10, 0xffffff], "on": theme == "NetherFlow", "do": "set:Theme=NetherFlow" })];
        t.extend(crate::themes::SKINS.iter().map(|s| json!({ "t": s.name, "c": [s.bg, s.ink], "on": theme == s.name, "do": format!("set:Theme={}", s.name) })));
        t.push(json!({ "t": crate::themes::GLASS, "c": [0x10141c, 0xf3f6ff], "on": theme == crate::themes::GLASS, "do": format!("set:Theme={}", crate::themes::GLASS) }));
        let mut page: Vec<(&str, Vec<Value>)> = vec![("Themes", vec![json!({ "k": "themes", "items": t })]), ("Moods", if m.is_empty() { vec![] } else { vec![json!({ "k": "moods", "items": m })] }), ("Backgrounds", vec![]), ("Your own", vec![]), ("Motion", vec![])];
        let link = crate::extreme::mv::LINK;
        let extreme = self.store.get("netherflow.kinetic") == "On";
        // (your pictures' own rows, a theme's own scene, Extreme lyrics' rows, its long list of looks last: as settings.rs has them)
        let mut rows = self.extreme_rows(self.themes_rows(self.pictures_rows(self.mood_rows()), true), "Background quality");
        if let Some(a) = rows.iter().position(|r| r.label == "Extreme look") {
            let look = rows.remove(a);
            rows.push(look);
        }
        for r in rows.iter() {
            let i = match r.label {
                "Background" => 2,
                "Glass" => 0,
                "Your colours" => 1,
                "Your pictures" | "Picture change" | "Picture dim" | "Picture blur" => 3,
                l if l == crate::word::ROW || l == link && !extreme => 3,
                _ => 4,
            };
            page[i].1.push(self.setting(r));
        }
        // (the way to Settings when its icon is taken off the top: phone_lay)
        page[4].1.push(json!({ "k": "rows", "items": [{ "t": "All settings", "icon": "SETTINGS", "do": "settings", "go": true }] }));
        let mut b = Vec::new();
        for (n, l) in page.into_iter().filter(|p| !p.1.is_empty()) {
            b.push(title(n));
            b.extend(l);
        }
        json!({ "key": "moods", "t": "Moods", "full": true, "tabs": true, "find": "Find a mood or background", "blocks": b })
    }
}

// a row of Settings a phone has: not home's one (the phone's own two: own.rs), one built (or the phone's own Top buttons
// and Layout), not a computer's window, its file boxes and its apps, nor its island or its lyrics over other apps
fn phone_row(r: &settings::Row) -> bool {
    const PC: [&str; 11] = ["Cursor", "Keyboard focus", "Interface size", crate::fonts::EMOJI_ROW, crate::dbl::ROW, "Discord status", "Listen together requests", "Lyrics timing", "Voice pack", "Hey NetherFlow", "Your other NetherFlow"];
    if tv() && (r.label == crate::place::ROW || r.label == crate::spread::ROW || r.label == "Drive mode" || r.label == own::NEWS || r.label == "Mic button" && DEAF.load(Relaxed)) {
        return false; // (nothing to drag its parts with; its panels beside its song; no road; no notifications; nothing to speak into)
    }
    r.label != "Home" && (r.live || r.label == "Top buttons" || r.label == crate::place::ROW) && !PC.contains(&r.label) && !island(r.label)
}

// a row of the computer's island or its lyrics over other apps: neither is on a phone
fn island(l: &str) -> bool {
    l.contains("island") || l.contains("Island") || l.contains("overlay") || l == "Hold to move" || l.contains("Notch") || l.contains("taskbar")
}

// a setting's block on a phone, held: its menu (rowmenu:<page>=<name>, its page put in once known: on_page); its note
// gone while notes are Hidden, or only for the row pointed at (Settings your way: knobs/setpanel.rs)
fn held(mut v: Value, label: &str, notes: bool) -> Value {
    if v.is_object() {
        if label != settings::SHOW && label != settings::REORDER {
            v["go"] = format!("rowmenu:={label}").into(); // (Show hidden and Reset page order: no menu, as on a computer)
        }
        if !notes {
            v["s"] = "".into();
        }
    }
    v
}

fn on_page(mut v: Value, page: &str) -> Value {
    if let Some(l) = v["go"].as_str().and_then(|g| g.strip_prefix("rowmenu:=")).map(str::to_string) {
        v["go"] = format!("rowmenu:{page}={l}").into();
    }
    v
}
