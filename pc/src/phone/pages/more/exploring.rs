// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Explore (explore.rs) and the pages over it: a chart, an album, a mix, a mood.
use super::*;
use crate::explore::{self as ex, Act as XAct, Data, Pic, Sub, XCard};
use std::sync::Arc;

impl App {
    fn xcard(&mut self, c: XCard) -> Value {
        let mut j = json!({ "t": c.name, "s": c.sub, "do": self.tap(c.act) });
        match c.pic {
            Pic::Tile(ic, ring) => {
                let n = icon(ic);
                j["icon"] = if !n.is_empty() { n } else if ring == "Mix with a friend" { "TOGETHER" } else if ring.starts_with("Today") || ring == "New this week" { "RADIO" } else { "NOTE" }.into();
            }
            Pic::Art(u) | Pic::Album(u) => (j["art"], j["icon"]) = (pic(&u).into(), "NOTE".into()),
        }
        j
    }

    fn xstrip(&mut self, b: &mut Vec<Value>, head: &str, cards: Vec<XCard>) {
        b.push(title(head));
        let items: Vec<Value> = cards.into_iter().map(|c| self.xcard(c)).collect();
        b.push(json!({ "k": "cards", "items": items }));
    }

    // what a part says while it isn't here: loading, or why not (with Try again)
    fn xwait(&mut self, b: &mut Vec<Value>, got: &Option<Result<Arc<Data>, String>>) {
        match got {
            None => b.push(json!({ "k": "busy", "t": "Loading" })),
            Some(Err(e)) => {
                let mut x = empty("X", &ex::fail_words(e), "");
                (x["x"], x["do"]) = ("Try again".into(), self.tap(Act::Explore(XAct::Again)).into());
                b.push(x);
            }
            _ => {}
        }
    }

    pub(super) fn explore_phone(&mut self) -> Value {
        let at = self.explore.got.get("explore").map(|g| (g.0, g.1.is_some()));
        if at.is_none_or(|(t, done)| done && self.t - t >= 1200.) {
            self.explore_fill();
        }
        let sub = self.explore.stack.last().map(|x| x.0.clone());
        let mut b = Vec::new();
        let (key, mut page) = match &sub {
            None => {
                let made = self.x_made();
                self.xstrip(&mut b, "Made for you", made);
                let head = if self.x_follows().is_empty() { "New from artists you play" } else { "New from artists you follow and play" };
                let fresh = self.x_got("fresh");
                match &fresh {
                    Some(Ok(d)) => match &**d {
                        Data::Fresh(v) if !v.is_empty() => {
                            let cards = v.iter().map(|(a, day)| XCard { pic: Pic::Album(a.art.clone()), name: a.name.clone(), sub: bar(&[&a.artist, &day[..day.len().min(4)]]), act: Act::Artist(artist::Act::Album(a.clone())) }).collect();
                            self.xstrip(&mut b, head, cards);
                        }
                        _ => {
                            b.push(title(head));
                            b.push(text("Like some songs: their artists' new releases show here.", "note"));
                        }
                    },
                    _ => {
                        b.push(title(head));
                        self.xwait(&mut b, &fresh);
                    }
                }
                let charts = self.x_got("charts");
                match &charts {
                    Some(Ok(d)) => {
                        if let Data::Shelves { at, groups, .. } = &**d {
                            for (g, ls) in groups {
                                let cards = ls.iter().map(|x| XCard { pic: Pic::Art(x.art.clone()), name: x.title.clone(), sub: x.sub.clone(), act: ex::go(ex::pl_spec(x, "Chart")) }).collect();
                                self.xstrip(&mut b, &bar(&[g, at]), cards);
                            }
                        }
                    }
                    _ => {
                        b.push(title("Charts"));
                        self.xwait(&mut b, &charts);
                    }
                }
                let e = self.x_got("explore");
                match &e {
                    Some(Ok(d)) => {
                        if let Data::Explore { albums, moods, trending } = &**d {
                            let cards = albums.iter().map(|a| XCard { pic: Pic::Art(a.art.clone()), name: a.title.clone(), sub: a.sub.clone(), act: ex::go(ex::album_spec(a)) }).collect();
                            self.xstrip(&mut b, "New albums & singles", cards);
                            b.push(title("Trending"));
                            let rows: Vec<Value> = trending.iter().take(10).enumerate().map(|(i, t)| self.row_of(t, Act::Explore(XAct::Row(i)))).collect();
                            b.push(json!({ "k": "songs", "rows": rows }));
                            if trending.len() > 10 {
                                b.push(btns(vec![btn(&format!("All {} trending", trending.len()), "GO", self.tap(ex::go(ex::trending_spec())))]));
                            }
                            b.push(title("Moods & genres"));
                            let items: Vec<Value> = moods.iter().map(|m| json!({ "t": m.title, "icon": "COMPASS", "do": self.tap(Act::Explore(XAct::Go(Sub::Mood { params: m.params.clone(), title: m.title.clone() }))) })).collect();
                            b.push(json!({ "k": "tiles", "items": items }));
                        }
                    }
                    _ => {
                        b.push(title("New albums & singles"));
                        self.xwait(&mut b, &e);
                    }
                }
                b.insert(0, json!({ "k": "hero", "t": "Explore", "s": "Charts, new music, moods | your mixes", "over": "Explore", "icon": "COMPASS", "small": true }));
                ("explore".to_string(), json!({ "t": "Explore" }))
            }
            Some(Sub::Mood { params, title: name }) => {
                let got = self.x_got(&format!("mood:{params}"));
                let mut n = 0;
                match &got {
                    Some(Ok(d)) => {
                        if let Data::Shelves { groups, .. } = &**d {
                            n = groups.iter().map(|g| g.1.len()).sum();
                            for (g, ls) in groups {
                                let cards = ls.iter().map(|x| XCard { pic: Pic::Art(x.art.clone()), name: x.title.clone(), sub: x.sub.strip_prefix("Playlist • ").unwrap_or(&x.sub).to_string(), act: ex::go(ex::pl_spec(x, "Playlist")) }).collect();
                                self.xstrip(&mut b, g, cards);
                            }
                        }
                    }
                    _ => self.xwait(&mut b, &got),
                }
                b.insert(0, json!({ "k": "hero", "t": name, "s": if n > 0 { format!("{} | by YouTube Music", crate::ui::many(n, "playlist")) } else { String::new() }, "over": "Moods & genres" }));
                (format!("mood:{params}"), json!({ "t": name }))
            }
            Some(Sub::List(spec)) => {
                let got = self.x_got(self.x_key(spec));
                let mut hero = json!({ "k": "hero", "t": spec.title, "over": spec.label, "icon": "NOTE" });
                if !spec.art.is_empty() {
                    hero["art"] = pic(&spec.art).into();
                }
                let mut head = vec![hero];
                match &got {
                    Some(Ok(d)) => {
                        if let Data::List(s) = &**d {
                            let n = s.tracks.len();
                            let mins = (s.tracks.iter().map(|t| t.dur).sum::<f64>() / 60.).round();
                            head[0]["s"] = if !s.sub.is_empty() { s.sub.clone() } else if mins > 0. { format!("{} | {mins} min", crate::ui::many(n, "song")) } else { crate::ui::many(n, "song") }.into();
                            if !s.name.is_empty() {
                                head[0]["t"] = s.name.clone().into();
                            }
                            let art = if s.art.is_empty() { &spec.art } else { &s.art };
                            if !art.is_empty() {
                                head[0]["art"] = pic(art).into();
                            }
                            if n > 0 {
                                let album = spec.key.starts_with("album:").then(|| self.lib.albums.iter().any(|x| crate::artist::kept_key(x) == format!("yt:{}", spec.key)));
                                let save = match album {
                                    Some(on) => btn(if on { "Saved" } else { "Save album" }, if on { "CHECK" } else { "PLUS" }, self.tap(Act::Explore(XAct::Save))),
                                    None => btn("Save to Library", "PLUS", self.tap(Act::Explore(XAct::Save))),
                                };
                                head[0]["btns"] = json!([{ "t": "Play all", "do": self.tap(Act::Explore(XAct::Row(0))), "main": true }, btn("Shuffle", "", self.tap(Act::Explore(XAct::Shuffle))), save]);
                            }
                            b.append(&mut head);
                            if n == 0 {
                                b.push(empty("NOTE", if s.empty.is_empty() { "Nothing in it right now." } else { &s.empty }, ""));
                            }
                            let rows: Vec<Value> = s.tracks.iter().enumerate().map(|(i, t)| self.row_of(t, Act::Explore(XAct::Row(i)))).collect();
                            b.push(json!({ "k": "songs", "rows": rows }));
                        }
                    }
                    _ => {
                        b.append(&mut head);
                        self.xwait(&mut b, &got);
                    }
                }
                (spec.key.clone(), json!({ "t": spec.title }))
            }
        };
        page["key"] = key.into();
        page["blocks"] = b.into();
        page
    }
}
