// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! An artist's page and an album's (artist.rs): the head with its buttons, the songs, the albums and singles.
use super::*;
use crate::artist::single_kind;

impl App {
    pub(super) fn artist_phone(&mut self, v: &View) -> Value {
        self.adding_hold();
        let Some((key, pg)) = self.artist_take(v) else { return json!({ "t": "", "blocks": [{ "k": "busy", "t": "loading" }] }) };
        let page = self.artist_blocks(v, &pg);
        self.artist_give(key, pg);
        page
    }

    fn artist_blocks(&mut self, v: &View, pg: &crate::artist::Page) -> Value {
        let n = pg.songs.len();
        let (name, sub, over) = match &pg.album {
            Some(al) => (al.name.clone(), bar(&[&al.artist, &al.year]), "Album"),
            None => {
                let years: Vec<&str> = pg.albums.iter().map(|a| a.year.as_str()).filter(|y| y.len() == 4).collect();
                let span = match (years.iter().min(), years.iter().max()) {
                    (Some(a), Some(b)) if a == b => a.to_string(),
                    (Some(a), Some(b)) => format!("{a} to {b}"),
                    _ => String::new(),
                };
                (pg.artist.name.clone(), bar(&[&pg.artist.genre, &span]), "Artist")
            }
        };
        let mut main = Vec::new();
        if n > 0 {
            main.push(json!({ "t": "Play all", "do": self.tap(Act::PlayList(v.clone(), 0)), "main": true }));
        }
        if n > 1 {
            main.push(btn("Shuffle", "", self.tap(Act::ShuffleList(v.clone()))));
        }
        match &pg.album {
            Some(al) => {
                let on = self.album_saved(al);
                main.push(btn(if on { "Saved" } else { "Save album" }, if on { "CHECK" } else { "PLUS" }, self.tap(Act::Artist(artist::Act::Save))));
            }
            None => {
                if n > 0 {
                    main.push(btn("Radio", "RADIO", self.tap(Act::Artist(artist::Act::Radio))));
                }
                if pg.load == 2 && pg.artist.id > 0 {
                    let (_, _, words, act) = self.follow_btn(&pg.artist);
                    main.push(btn(&words, "HEART", self.tap(act)));
                }
            }
        }
        let mut hero = json!({ "k": "hero", "t": name, "s": sub, "over": over, "round": pg.album.is_none(), "icon": "NOTE", "btns": main });
        if !pg.art.is_empty() {
            hero["art"] = pic(&pg.art).into();
        }
        let mut b = vec![hero];
        match pg.stat.strip_prefix('●') {
            Some(w) => b.push(json!({ "k": "busy", "t": w.trim() })),
            None if pg.load == 3 => b.push(empty("X", &pg.stat, "")),
            None => b.push(text(&pg.stat, "note")),
        }
        let shown = if pg.album.is_some() || pg.all { n } else { n.min(10) };
        if pg.album.is_none() && n > 0 {
            b.push(title("Popular"));
        }
        let songs = pg.songs[..shown].to_vec();
        let rows: Vec<Value> = if self.adding().is_some() { songs.iter().map(|t| self.found_row(t, vec![t.clone()])).collect() } else { songs.iter().map(|t| self.row(t)).collect() };
        b.push(json!({ "k": "songs", "rows": rows }));
        self.phone.songs = songs;
        if n > shown {
            b.push(btns(vec![btn(&format!("Show all {n} songs"), "GO", self.tap(Act::Artist(artist::Act::All)))]));
        }
        let (albs, sing): (Vec<_>, Vec<_>) = pg.albums.iter().partition(|a| single_kind(&a.name).is_none());
        for (head, set) in [("Albums", albs), ("Singles & EPs", sing)].into_iter().filter(|s| !s.1.is_empty()) {
            b.push(title(head));
            let items: Vec<Value> = set.into_iter().map(|a| {
                let kind = match single_kind(&a.name) { Some((k, _)) => k.to_string(), None if a.count > 0 => crate::ui::many(a.count as usize, "song"), None => String::new() };
                json!({ "t": single_kind(&a.name).map_or(a.name.as_str(), |k| k.1), "s": bar(&[&a.year, &kind]), "art": pic(&a.art), "icon": "NOTE", "do": self.tap(Act::Artist(artist::Act::Album(a.clone()))) })
            }).collect();
            b.push(json!({ "k": "grid", "items": items }));
        }
        json!({ "t": pg.album.as_ref().map_or(&pg.artist.name, |a| &a.name), "kind": "list", "blocks": b })
    }
}
