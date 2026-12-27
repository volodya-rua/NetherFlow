// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Search (find.rs): the box, what's typed, and what's found.
use super::*;
use crate::search::Top;

impl App {
    pub(super) fn find_do(&mut self, ctx: &egui::Context, word: &str) -> bool {
        let (name, arg) = word.split_once(':').unwrap_or((word, ""));
        if name != "find" {
            return false;
        }
        let q = arg.strip_prefix('=').unwrap_or(arg).to_string();
        if q != self.finder.q {
            (self.finder.typed_at, self.finder.q) = (self.t, q.clone());
            self.sugg_typed();
        }
        self.act(ctx, Act::Find(q));
        true
    }

    // an artist's page opened, with one of their covers for its picture till their own comes
    fn artist_go(&mut self, a: &search::Artist, songs: &[Track]) -> String {
        let art = songs.iter().find(|s| s.artist_id == a.id && !s.art.is_empty()).map_or(String::new(), |s| s.art.clone());
        self.tap(Act::Artist(artist::Act::Artist(a.clone(), art)))
    }

    pub(super) fn search_page(&mut self) -> Value {
        self.adding_hold();
        self.find_frame();
        let mut input = json!({ "k": "input", "id": "find", "v": self.finder.q, "hint": "Type a song", "do": "find:", "live": true, "icon": "FIND", "focus": self.finder.q.is_empty() });
        if self.voice_mic() {
            input["mic"] = self.tap(Act::Voice(crate::voice::Act::Mic)).into();
        }
        let mut b = vec![input];
        let history = self.finder.sent.trim().is_empty();
        let stat = self.adding_stat(if !history { self.finder.stat.clone() } else if self.lib.terms.is_empty() && self.lib.recent.is_empty() && self.lib.liked.is_empty() { "Song, artist, anything.".into() } else { String::new() }, history);
        if let Some(w) = stat.strip_prefix('●') {
            b.push(json!({ "k": "busy", "t": w.trim() }));
        } else if !stat.is_empty() {
            b.push(text(&stat, "kick"));
        }
        if !self.artist.sugg.is_empty() {
            let items: Vec<Value> = self.artist.sugg.clone().into_iter().map(|s| json!({ "t": s, "do": self.tap(Act::Artist(artist::Act::Sugg(s.clone()))) })).collect();
            b.push(json!({ "k": "chips", "items": items }));
        }
        let res = self.finder.res.take();
        if history {
            self.search_history(&mut b);
        } else if let Some(r) = &res {
            self.search_found(&mut b, r);
        } else if let Some([_, words, pill]) = crate::bridge::link_words(&self.finder.sent).filter(|_| self.finder.stat != crate::bridge::OPENING) {
            // (a link typed: what can be done with it, and the pill that does it)
            let go = self.tap(Act::Bridge(crate::bridge::Act::Link(self.finder.sent.clone())));
            b.push(text(words, "body"));
            b.push(btns(vec![json!({ "t": pill, "icon": "GO", "do": go, "main": true })]));
        }
        self.finder.res = res;
        json!({ "key": "search", "t": "Search | All catalogs", "kind": "search", "blocks": b })
    }

    // nothing typed: liked songs, the searches songs were lately played from, what was played lately
    fn search_history(&mut self, b: &mut Vec<Value>) {
        let armed = self.sure.as_ref().is_some_and(|(x, until)| x == "history" && self.t < *until);
        let clear = (if armed { crate::phone::or_tv("Tap again to clear", "Press again to clear") } else { "Clear history" }, self.tap(Act::ClearHistory));
        let liked: Vec<Track> = self.lib.liked.iter().take(20).cloned().collect();
        if !liked.is_empty() {
            b.push(head("Liked songs", Some(("See all", self.tap(Act::Open(View::Liked))))));
            let all = self.lib.liked.clone();
            let items: Vec<Value> = liked.iter().map(|t| json!({ "t": t.title, "s": t.artist, "art": art(t), "do": self.tap(Act::PlaySong(t.clone(), all.clone())) })).collect();
            b.push(json!({ "k": "cards", "items": items }));
        }
        let terms = self.lib.terms.clone();
        if !terms.is_empty() {
            b.push(head("Recent searches", Some(clear.clone())));
            let items: Vec<Value> = terms.into_iter().map(|t| json!({ "t": t, "do": self.tap(Act::Find(t.clone())) })).collect();
            b.push(json!({ "k": "terms", "items": items }));
        }
        let recent = self.lib.recent.clone();
        if !recent.is_empty() {
            let x = Some(clear).filter(|_| self.lib.terms.is_empty());
            b.push(head("Recently played", x));
            b.push(self.found_songs(&recent));
        }
    }

    fn search_found(&mut self, b: &mut Vec<Value>, r: &search::Results) {
        let first = r.extra.iter().find(|x| x.ahead && !x.list.is_empty());
        let (main_head, main): (&str, &[Track]) = match first {
            Some(x) if r.exact.is_none() => (&x.head, &x.list),
            _ => (&r.label, &r.list),
        };
        let led = first.is_some() && r.exact.is_none();
        let kinds: Vec<&'static str> = crate::find::KINDS.into_iter().zip([1, r.list.len() + r.extra.len(), r.artists.len(), r.albums.len()]).filter(|k| k.1 > 0).map(|k| k.0).collect();
        if !r.quick && kinds.len() > 2 {
            let items: Vec<Value> = kinds.into_iter().map(|k| json!({ "t": k, "on": k == self.finder.filter, "do": self.tap(Act::Filter(k)) })).collect();
            b.push(json!({ "k": "chips", "items": items }));
        }
        let go_artist = |a: &mut App| r.exact.as_ref().map(|e| ("Artist page", a.artist_go(e, &r.songs_all)));
        let songs_head = |a: &mut App, head_: &str, n: usize| match &r.exact {
            Some(_) if head_ == r.label => head(head_, go_artist(a)),
            _ => head(&if n > 0 { format!("{head_} | {n}") } else { head_.to_string() }, None),
        };
        match self.finder.filter {
            "Songs" => {
                for x in r.extra.iter().filter(|x| x.ahead) {
                    b.push(songs_head(self, &x.head, x.list.len()));
                    b.push(self.found_songs(&x.list));
                }
                if !r.list.is_empty() {
                    b.push(songs_head(self, &r.label, r.list.len()));
                    b.push(self.found_songs(&r.list));
                }
                for x in r.extra.iter().filter(|x| !x.ahead && !x.list.is_empty()) {
                    b.push(songs_head(self, &x.head, x.list.len()));
                    b.push(self.found_songs(&x.list));
                }
            }
            // (a kind by itself: down the page, not in one line sideways)
            "Artists" | "Albums" => {
                let mut g = if self.finder.filter == "Artists" { self.found_artists(&r.artists, &r.songs_all) } else { self.found_albums(&r.albums) };
                g["k"] = "grid".into();
                b.push(g);
            }
            _ => {
                if let Some(top) = &r.top {
                    // (its own card, as the computer's: find.rs, top_hit)
                    b.push(title("Top result"));
                    let (name, sub, pic, act, menu) = match top {
                        Top::Song(s, from) => (&s.title, format!("Song | {}", s.artist), art(s), Act::PlaySong(s.clone(), from.clone()), self.options(s, None)),
                        Top::Artist(a, art) => (&a.name, format!("Artist | {}", if a.genre.is_empty() { "top result" } else { &a.genre }), pic(art), Act::Artist(artist::Act::Artist(a.clone(), art.clone())), String::new()),
                        Top::Album(a) => (&a.name, format!("Album | {}", a.artist), pic(&a.art), Act::Artist(artist::Act::Album(a.clone())), String::new()),
                    };
                    b.push(json!({ "k": "top", "t": name, "s": sub, "art": pic, "icon": "NOTE", "round": matches!(top, Top::Artist(..)), "do": self.tap(act), "go": menu }));
                }
                if !main.is_empty() {
                    b.push(head(if r.exact.is_some() { "Popular" } else { "Songs" }, None));
                    b.push(self.found_songs(&main[..main.len().min(4)]));
                }
                if !r.mine.is_empty() {
                    b.push(head("In your library", None));
                    b.push(self.found_songs(&r.mine));
                }
                if !r.artists.is_empty() {
                    b.push(head("Artists", None));
                    b.push(self.found_artists(&r.artists, &r.songs_all));
                }
                if !r.albums.is_empty() {
                    b.push(head("Albums", None));
                    b.push(self.found_albums(&r.albums));
                }
                if main.len() > 4 {
                    b.push(songs_head(self, main_head, 0));
                    b.push(self.found_songs(&main[4..main.len().min(16)]));
                    if main.len() > 16 {
                        b.push(btns(vec![btn(&format!("Show all {}", main.len()), "GO", self.tap(Act::Filter("Songs")))]));
                    }
                }
                if led && !r.list.is_empty() {
                    b.push(head(&r.label, None));
                    b.push(self.found_songs(&r.list[..r.list.len().min(10)]));
                }
                for x in r.extra.iter().filter(|x| !x.list.is_empty() && !(led && first.is_some_and(|f| std::ptr::eq(*x, f)))) {
                    b.push(head(&x.head, None));
                    b.push(self.found_songs(&x.list[..x.list.len().min(10)]));
                }
                if !r.quick {
                    self.found_catalogs(b, r);
                }
            }
        }
    }

    // the Live Music Archive's concerts of the artist typed, Audius's songs, the radio stations by those words
    fn found_catalogs(&mut self, b: &mut Vec<Value>, r: &search::Results) {
        let live = r.exact.as_ref().map(|a| self.concerts_of(&a.name)).unwrap_or_default();
        let (stations, audius) = self.catalog_hits(Some(&r.term));
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        if !live.is_empty() {
            let all = self.tap(Act::Shows(crate::shows::Act::Lives(r.term.clone(), None)));
            b.push(head("Live concerts | Internet Archive", Some(("All", all))));
            let items: Vec<Value> = live.iter().map(|v| json!({ "t": s(v, "band"), "s": bar(&[&s(v, "venue"), &s(v, "place"), &s(v, "date")]), "art": pic(&s(v, "art")), "icon": "NOTE", "do": self.tap(Act::Shows(crate::shows::Act::Lives(r.term.clone(), Some(v.clone())))) })).collect();
            b.push(json!({ "k": "cards", "items": items }));
        }
        if !audius.is_empty() {
            b.push(head("Audius | free songs from artists", None));
            b.push(self.found_songs(&audius[..audius.len().min(5)]));
        }
        if !stations.is_empty() {
            let all = self.tap(Act::Shows(crate::shows::Act::Radio(r.term.clone(), None)));
            b.push(head("Radio | live stations", Some(("All", all))));
            let items: Vec<Value> = stations.iter().map(|v| json!({ "t": s(v, "name"), "s": s(v, "sub"), "art": pic(&s(v, "art")), "icon": "RADIO", "do": self.tap(Act::Shows(crate::shows::Act::Radio(r.term.clone(), Some(v.clone())))) })).collect();
            b.push(json!({ "k": "cards", "items": items }));
        }
    }

    fn found_artists(&mut self, l: &[search::Artist], songs: &[Track]) -> Value {
        let items: Vec<Value> = l.iter().map(|a| {
            let art = songs.iter().find(|s| s.artist_id == a.id && !s.art.is_empty()).map(art).unwrap_or_default();
            json!({ "t": a.name, "s": if a.genre.is_empty() { "Artist" } else { &a.genre }, "art": art, "round": true, "icon": "NOTE", "n": a.name.chars().take(1).collect::<String>(), "do": self.artist_go(a, songs) })
        }).collect();
        json!({ "k": "cards", "items": items })
    }

    fn found_albums(&mut self, l: &[search::Album]) -> Value {
        let items: Vec<Value> = l.iter().map(|a| json!({ "t": a.name, "s": bar(&[&a.artist, &a.year]), "art": pic(&a.art), "icon": "NOTE", "do": self.tap(Act::Artist(artist::Act::Album(a.clone()))) })).collect();
        json!({ "k": "cards", "items": items })
    }
}
