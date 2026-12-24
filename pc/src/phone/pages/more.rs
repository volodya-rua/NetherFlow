// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The phone's other pages, as blocks: Search, an artist, an album, Explore, podcasts, audiobooks, concerts, radio, Your
//! stats, a smart playlist, Import, About.
use super::super::*;
use crate::{artist, search};

mod aboutpg;
mod artists;
mod exploring;
mod found;
mod importing;
mod lists;
mod numbers;
mod talks;

impl App {
    pub(super) fn more_page(&mut self, v: &View) -> Value {
        match v {
            View::Search => self.search_page(),
            View::Podcasts | View::Audiobooks | View::Concerts | View::Radio => self.talks_phone(v),
            View::About => self.about_phone(),
            View::Import => self.import_phone(),
            View::Stats => self.stats_phone(),
            View::Smart(id) => self.smart_phone(id),
            View::Explore => self.explore_phone(),
            View::Artist(_) | View::Album(_) => self.artist_phone(v),
            _ => json!({ "t": format!("{v:?}"), "blocks": [] }),
        }
    }
    pub(super) fn more_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        self.find_do(ctx, word) || self.talks_do(ctx, word) || self.import_do(ctx, word) || self.stats_do(ctx, word)
    }
    pub(super) fn more_back(&mut self, _ctx: &egui::Context) -> bool {
        if self.page == Some(View::Search) {
            self.adding_done(); // (Add songs left: the list it came from is the page before)
        }
        if let Some(v) = self.page.clone().filter(|v| matches!(v, View::Podcasts | View::Audiobooks | View::Concerts | View::Radio)) {
            return self.talks_back(&v);
        }
        if self.page == Some(View::About) {
            return self.about_back();
        }
        // (a page over Explore closed: Explore itself, or where it was opened from)
        if self.page == Some(View::Explore) && self.explore_depth() > 0 {
            if let Some(v) = self.explore_back() {
                if v != View::Explore {
                    self.act(_ctx, Act::Open(v));
                }
            }
            return true;
        }
        false
    }

    /// A song as a row that plays on its own (a found song: the search's), or, while adding to a playlist, that adds it.
    pub(super) fn found_row(&mut self, t: &Track, from: Vec<Track>) -> Value {
        let Some(id) = self.adding().cloned() else { return self.row_of(t, Act::PlaySong(t.clone(), from)) };
        let has = self.lib.playlist(&id).is_some_and(|p| p.tracks.iter().any(|x| x.id == t.id));
        let mut r = self.row(t);
        r["x"] = if has { "Added" } else { "Add" }.into();
        r["do"] = self.tap(Act::Artist(artist::Act::Plus(t.clone()))).into();
        r["menu"] = self.options(t, None).into();
        r
    }
    pub(super) fn found_songs(&mut self, l: &[Track]) -> Value {
        let rows: Vec<Value> = l.iter().map(|t| self.found_row(t, vec![t.clone()])).collect();
        json!({ "k": "songs", "rows": rows })
    }
}

/// A title with a press of its own at its end.
pub(super) fn head(t: &str, x: Option<(&str, String)>) -> Value {
    let mut h = title(t);
    if let Some((w, go)) = x {
        (h["x"], h["do"]) = (w.into(), go.into());
    }
    h
}

/// Parts of a line, joined with " | " (the empty ones left out).
pub(super) fn bar(l: &[&str]) -> String {
    l.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" | ")
}
