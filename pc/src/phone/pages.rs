// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The phone's pages, as blocks (phone.rs says them): home, the library, its lists.
use super::*;
use crate::{icons, pages::{Card, Pic}, sort_key};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(crate) mod more; // (Search, artists and albums, Explore, the shows, Your stats, Import, About)

impl App {
    /// The page open: {key, tab, back, t, s, top, blocks}. `key`: the same page, however its blocks change.
    pub(super) fn phone_page(&mut self) -> Value {
        (self.phone.songs, self.phone.list) = (Vec::new(), None);
        let v = self.page.clone();
        let mut p = match &v {
            None => self.home_page(),
            Some(View::Library) => self.library_page(),
            Some(v @ (View::Liked | View::Playlist(_) | View::Saved)) => self.list_page(v),
            Some(v) => self.more_page(v),
        };
        let k = self.phone.tab;
        p["tab"] = TABS[k].into();
        let root = matches!(v, Some(View::Library)) || v == Some(View::Search) && self.adding().is_none() || v == Some(View::Explore) && self.explore_depth() == 0;
        p["back"] = (v.is_some() && !root).into();
        if p["key"].is_null() {
            p["key"] = format!("{v:?}").into();
        }
        p
    }

    /// A press only the phone's pages know; false: none of them.
    pub(super) fn pages_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        let (name, arg) = word.split_once(':').unwrap_or((word, ""));
        match name {
            // (a playlist's songs in another order: a row held and let go)
            "song" => {
                let mut n = arg.split(':').filter_map(|x| x.parse().ok());
                if let (Some(View::Playlist(id)), Some(a), Some(b)) = (self.page.clone(), n.next(), n.next()) {
                    self.act(ctx, Act::MoveSong(id, a, b));
                }
            }
            "infind" => self.find = arg.trim_start_matches('=').to_string(), // (a list's own search)
            _ => return self.more_do(ctx, word),
        }
        true
    }

    /// The phone's Back inside a page that has pages of its own; false: it has none open.
    pub(super) fn pages_back(&mut self, ctx: &egui::Context) -> bool {
        if self.edit {
            self.edit = false;
            return true;
        }
        self.more_back(ctx)
    }

    /// One of the computer's cards (pages.rs) as a card here.
    pub(crate) fn card(&mut self, c: Card) -> Value {
        let mut j = json!({ "t": c.name, "s": c.sub });
        if matches!(c.pic, Pic::Tile(..) | Pic::List(_) | Pic::Smart(..)) {
            j["look"] = (self.tiles_look() + 1).into(); // (Settings › Tiles, as the computer draws them: tiles.rs)
        }
        match &c.pic {
            Pic::Tile(ic, _, n, ghost) => (j["icon"], j["n"], j["ghost"]) = (icon(ic).into(), n.as_deref().unwrap_or("").into(), (*ghost).into()),
            Pic::List(id) => {
                let l = self.lib.playlist(id).map_or(&[][..], |l| &l.tracks[..]);
                j["arts"] = faces(l);
                j["icon"] = "NOTE".into();
            }
            Pic::Song(t) => j["art"] = art(t).into(),
            Pic::Round(t) => (j["art"], j["round"]) = (art(t).into(), true.into()),
            Pic::Smart(l, n, ic, _) => (j["arts"], j["icon"], j["n"]) = (faces(l), icon(ic).into(), n.to_string().into()),
        }
        j["do"] = self.tap(c.act).into();
        j
    }

    // home, as the phone's app before had it (1.6.5): its two lines, the way to Search — Kotlin's own words —, the folders if
    // they're asked for (Settings › Folders on home), and what was last played along its foot
    fn home_page(&mut self) -> Value {
        let mut b = Vec::new();
        if self.store.get("netherflow.dailylines") != "Off" {
            let themed = self.theme().map(|s| s.msg); // (a theme's own two lines, the second's size against the first's)
            let (big, small) = themed.map_or_else(|| crate::pages::home_line(&self.ctx.clone(), 0.), |m| (m.0, m.1));
            b.push(json!({ "k": "text", "t": big, "s": small, "style": "big", "v": themed.map_or(1., |m| m.3) }));
        }
        if !self.home_searching() {
            b.push(json!({ "k": "text", "style": "nosearch" })); // (Settings › Search on Home Off: Player.kt)
        }
        let mut tiles = Vec::new();
        if self.folders {
            // (Liked songs, Downloads, the playlists last played from, then the newest)
            tiles.extend([View::Liked, View::Saved].into_iter().filter_map(|v| self.list_card(v)));
            let mut ids: Vec<String> = self.lib.lists.iter().filter(|r| r["k"] == "playlist").filter_map(|r| Some(r["id"].as_str()?.to_string())).collect();
            ids.extend(self.lib.playlists.iter().map(|p| p.id.clone()));
            let mut seen = std::collections::HashSet::new();
            ids.retain(|i| seen.insert(i.clone()));
            tiles.extend(ids.into_iter().filter_map(|i| self.list_card(View::Playlist(i))));
        }
        // (the albums last opened — a few beside songs —, then the songs)
        let pick = self.home_rows();
        let mut last = Vec::new();
        if matches!(pick, "Albums and songs" | "Albums") {
            let few = if pick == "Albums" { usize::MAX } else { 4 };
            last.extend(self.artist_home().into_iter().take(few).map(|(t, name, sub, act)| Card { pic: Pic::Song(t), name, sub, act }));
        }
        if matches!(pick, "Albums and songs" | "Songs") {
            last.extend(self.lib.recent.iter().enumerate().map(|(i, t)| Card { pic: Pic::Song(t.clone()), name: t.title.clone(), sub: t.artist.clone(), act: Act::PlayRecent(i) }));
        }
        for (style, l) in [("folders", tiles), ("recent", last)] {
            if !l.is_empty() {
                let items: Vec<Value> = l.into_iter().map(|c| self.card(c)).collect();
                b.push(json!({ "k": "cards", "style": style, "items": items }));
            }
        }
        json!({ "t": self.app_name(), "kind": "home", "blocks": b })
    }

    fn library_page(&mut self) -> Value {
        let mut b = Vec::new();
        let s = format!("{}{} | {} liked | {} saved", crate::ui::many(self.lib.playlists.len(), "playlist"), self.artist_albums_note(), self.lib.liked.len(), self.saved_n());
        // (each number kept with its word: the line breaks between them, never "0" / "liked" — the checks', 23 Dec)
        let s = s.split(" | ").map(|x| x.replacen(' ', "\u{a0}", 1)).collect::<Vec<_>>().join(" | ");
        b.push(json!({ "k": "hero", "t": "Your library", "s": s, "over": "Library", "icon": "SHELF", "note": "Kept on this device only" }));
        let mut mine: Vec<Card> = [View::Liked, View::Saved].into_iter().filter_map(|v| self.list_card(v)).collect();
        mine.extend(self.lib.playlists.iter().filter_map(|l| self.list_card(View::Playlist(l.id.clone()))));
        mine.push(Card { pic: Pic::Tile(&icons::PLUS, "New playlist", None, true), name: "New playlist".into(), sub: "Name it, then add songs".into(), act: Act::AskName(Ask { title: "New playlist", action: "Create", value: String::new(), song: None, rename: None, fresh: true }) });
        mine.push(Card { pic: Pic::Tile(&icons::IMPORT, "Import", None, true), name: "Import".into(), sub: "Links and playlists from other apps".into(), act: Act::Bridge(crate::bridge::Act::Page) });
        let mins = self.stats_month();
        mine.push(Card { pic: Pic::Tile(&icons::CHART, "Your stats", Some(mins.clone()), false), name: "Your stats".into(), sub: format!("{mins} min this month"), act: Act::Open(View::Stats) });
        let albums = self.artist_saved().into_iter().map(|(t, name, sub, act)| Card { pic: Pic::Song(t), name, sub, act }).collect();
        let smart = self.follow_cards().into_iter().map(|(s, n, ic, ring, sub, act)| Card { pic: Pic::Smart(s, n, ic, ring), name: ring.into(), sub, act }).collect();
        for (t, l) in [("Discover", self.discover()), ("Playlists", mine), ("Albums", albums), ("Smart playlists", smart)] {
            if !l.is_empty() {
                let items: Vec<Value> = l.into_iter().map(|c| self.card(c)).collect();
                b.push(title(t));
                b.push(json!({ "k": "grid", "items": items }));
            }
        }
        json!({ "t": "Your library", "blocks": b })
    }

    /// Everything the list's page open shows (list_page below: what it reads goes in here too): its songs, and the rest
    /// as a number. None: another page, built at every look.
    pub(super) fn list_key(&self) -> Option<(Vec<Track>, u64)> {
        let v = self.page.as_ref().filter(|v| matches!(v, View::Liked | View::Playlist(_) | View::Saved))?;
        let id = match v {
            View::Playlist(id) => Some(id.as_str()),
            _ => None,
        };
        let name = match id {
            Some(id) => Some(&self.lib.playlist(id)?.name),
            None => None,
        };
        let all = self.list_of(v);
        let mut h = DefaultHasher::new();
        (format!("{v:?}"), self.phone.tab, name, self.sort_of(v), &self.find, self.edit).hash(&mut h);
        for t in &self.lib.liked {
            t.id.hash(&mut h);
        }
        for t in &all {
            (self.saved.has(&t.id), crate::uploads::known_for(t, &[]), crate::screen::is_bare(&t.id)).hash(&mut h);
        }
        if *v == View::Saved {
            self.saved_mb().hash(&mut h);
        } else {
            let (words, _, stop) = self.saved_all(v, &all);
            (words, stop.is_some()).hash(&mut h);
        }
        self.collab_sub(v, String::new()).hash(&mut h);
        if let Some(id) = id {
            let armed = self.sure.as_ref().is_some_and(|(x, until)| x == id && self.t < *until);
            (armed, self.collab_btn(id).0, self.collab_stop(id).is_some(), self.bridge_finish(id).map(|(w, a)| (w, format!("{a:?}")))).hash(&mut h);
        }
        Some((all, h.finish()))
    }

    // Liked songs, a playlist, Downloads
    fn list_page(&mut self, v: &View) -> Value {
        let all = self.list_of(v);
        let n = all.len();
        let mins = (all.iter().map(|t| t.dur).sum::<f64>() / 60.).round() as u64;
        let len = if mins >= 60 { format!("{} h {} min", mins / 60, mins % 60) } else { format!("{mins} min") };
        let mut sub = if n == 0 { "0 songs".into() } else { format!("{n} song{} | {len}", if n == 1 { "" } else { "s" }) };
        if *v == View::Saved && n > 0 {
            sub += &format!(" | {}", self.saved_mb());
        }
        let sub = self.collab_sub(v, sub);
        let id = if let View::Playlist(id) = v { Some(id.clone()) } else { None };
        let name = match v {
            View::Liked => "Liked songs".to_string(),
            View::Saved => "Downloads".into(),
            _ => match id.as_ref().and_then(|i| self.lib.playlist(i)) {
                Some(l) => l.name.clone(),
                None => {
                    self.page = Some(View::Library); // (deleted while it was open)
                    return self.library_page();
                }
            },
        };
        let mut hero = json!({ "k": "hero", "t": name, "s": sub, "over": if id.is_some() { "Playlist" } else { "Library" }, "arts": faces(&all), "icon": match v { View::Liked => "HEART_ON", View::Saved => "DOWN", _ => "NOTE" } });
        // (its presses, as the computer's: Play all, the others, then the words with a line under them)
        let (mut more, mut words_) = (Vec::new(), Vec::new());
        if n > 0 {
            let (a, s) = (self.tap(Act::PlayList(v.clone(), 0)), self.tap(Act::ShuffleList(v.clone())));
            more.push(json!({ "t": "Play all", "do": a, "main": true }));
            more.push(btn("Shuffle", "", s));
        }
        if let Some(id) = &id {
            let g = self.tap(Act::Artist(crate::artist::Act::AddSongs(id.clone())));
            more.push(btn("Add songs", "PLUS", g));
        }
        if n > 0 && *v != View::Saved {
            let (words, press, stop) = self.saved_all(v, &all);
            let g = self.tap(press);
            more.push(btn(&words, "DOWN", g));
            if let Some(s) = stop {
                let g = self.tap(s);
                words_.push(link("Stop", g));
            }
            let (share, trip) = (self.tap(Act::People(crate::people::Act::Share(v.clone()))), self.tap(Act::Trip(crate::trip::Act::List(v.clone()))));
            more.push(btn("Share", "QR", share));
            more.push(btn("Road trip", "CAR", trip));
        }
        if let Some(id) = &id {
            if let Some((words, press)) = self.bridge_finish(id) {
                let g = self.tap(Act::Bridge(press));
                more.push(btn(&words, "IMPORT", g));
            }
            let (words, press) = self.collab_btn(id);
            let g = self.tap(press);
            more.push(btn(&words, "TOGETHER", g));
            if let Some(s) = self.collab_stop(id) {
                let g = self.tap(s);
                words_.push(link("Stop editing together", g));
            }
            let g = self.tap(Act::Own(crate::ownsongs::Act::Pick(id.clone())));
            let files = link("Add song files", g);
            let g = self.tap(Act::AskName(Ask { title: "Rename playlist", action: "Save", value: name.clone(), song: None, rename: Some(id.clone()), fresh: true }));
            words_.insert(0, link("Rename", g));
            let armed = self.sure.as_ref().is_some_and(|(x, until)| x == id && self.t < *until);
            let g = self.tap(Act::DeleteList(id.clone()));
            words_.insert(1, json!({ "t": if armed { or_tv("Tap again to delete", "Press again to delete") } else { "Delete" }, "do": g, "bad": true, "go": true }));
            words_.push(files);
        }
        more.extend(words_);
        hero["btns"] = more.into();
        let mut b = vec![hero];
        if n > 1 {
            // (its order, and its own search)
            let sort = self.sort_of(v).to_string();
            let key = sort_key(v);
            let mut chips: Vec<Value> = ["Custom", "Title", "Artist", "Added", "Length"].into_iter().map(|s| json!({ "t": s, "on": sort == s, "do": self.tap(Act::Sort(key.clone(), s)) })).collect();
            if id.is_some() && sort == "Custom" && self.find.trim().is_empty() {
                chips.push(json!({ "t": if self.edit { "Done" } else { "Edit order" }, "on": self.edit, "do": "editorder" }));
            }
            b.push(json!({ "k": "input", "id": "infind", "v": self.find, "hint": match v { View::Liked => "Find in your liked songs", View::Saved => "Find in your downloads", _ => "Find in this playlist" }, "do": "infind:", "live": true, "icon": "FIND" }));
            b.push(json!({ "k": "chips", "items": chips }));
        }
        let songs = self.shown(v);
        if n == 0 {
            b.push(match v {
                View::Liked => empty("HEART", "No liked songs yet", or_tv("Tap the heart on any song and it lands here.", "Press the heart on any song and it lands here.")),
                View::Saved => empty("DOWN", "Nothing saved yet", "On any song, ⋯ then Save for offline."),
                _ => empty("NOTE", "An empty playlist", or_tv("Tap Add songs, or on any song ⋯ then Add to playlist.", "Choose Add songs, or on any song ⋯ then Add to playlist.")),
            });
        } else if songs.is_empty() {
            b.push(empty("FIND", "Nothing like that here", "No song in this list has those words."));
        }
        let rows: Vec<Value> = songs.iter().map(|t| self.row(t)).collect();
        let mut l = json!({ "k": "songs", "rows": rows });
        if self.edit {
            l["move"] = "song".into();
        }
        b.push(l);
        (self.phone.songs, self.phone.list) = (songs, id);
        json!({ "t": name, "kind": "list", "blocks": b })
    }
}

/// Up to four different covers of a list's songs, for its picture: of its first twelve, as on the computer (covers4), those
/// known not to be there left out (cover_file).
pub(crate) fn faces(l: &[Track]) -> Value {
    let mut seen = std::collections::HashSet::new();
    let a: Vec<String> = l.iter().filter(|t| (!t.art.is_empty() || !t.src.is_empty()) && seen.insert(if t.art.is_empty() { t.id.as_str() } else { t.art.as_str() })).take(12).filter(|t| !crate::screen::is_bare(&t.id)).take(4).map(|t| art(t) + "\nface").collect();
    a.into()
}
