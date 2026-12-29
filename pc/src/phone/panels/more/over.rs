//! What the parts ask over everything: Save for offline's question, a song file's editor, Repeat a part, Road trip's
//! menu, Drive mode and Wheel mode.
use super::super::super::*;
use crate::{ownsongs, radio, saved, trip};

impl App {
    pub(super) fn parts_over(&mut self) -> Option<Value> {
        self.own_take(); // (what its threads said: no frame draws the box here)
        if self.driving() {
            return Some(self.drive_sheet());
        }
        if self.phone.wheel {
            return Some(self.wheel_sheet());
        }
        if let Some((t, title, artist, link, words, dim)) = self.own_view() {
            let _ = dim;
            let lyr = self.tap(Act::Own(ownsongs::Act::Lyrics));
            let (nocover, save, cancel) = (self.tap(Act::Own(ownsongs::Act::NoCover)), self.tap(Act::Own(ownsongs::Act::Done(true))), self.tap(Act::Own(ownsongs::Act::Done(false))));
            let b = vec![
                json!({ "k": "input", "id": "own-title", "v": title, "hint": "Its name", "do": "ownf:title", "live": true }),
                json!({ "k": "input", "id": "own-artist", "v": artist, "hint": "Who made it", "do": "ownf:artist", "live": true }),
                json!({ "k": "input", "id": "own-link", "v": link, "hint": "A link to this song, to find its lyrics", "do": "ownf:link", "live": true }),
                btns(vec![btn("Remove cover", "X", nocover), btn("Save lyrics", "DOWN", lyr)]),
                text(words, "note"),
                btns(vec![json!({ "t": "Save", "icon": "CHECK", "do": save, "main": true }), btn("Cancel", "X", cancel)]),
            ];
            return Some(json!({ "key": "own", "t": "Edit song", "s": t.title, "art": art(&t), "blocks": b }));
        }
        if let Some(back) = self.saved_asking() {
            let mut rows = Vec::new();
            if let Some(m) = back {
                rows.push(json!({ "icon": "BACK", "t": "Back", "do": self.tap(Act::SongMenu(m)) }));
            }
            let [with, without] = saved::NOTES;
            rows.push(json!({ "icon": "BOOK", "t": "With lyrics", "s": with, "do": self.tap(Act::Saved(saved::Act::Lyrics(true))) }));
            rows.push(json!({ "icon": "NOTE", "t": "Without lyrics", "s": without, "do": self.tap(Act::Saved(saved::Act::Lyrics(false))) }));
            return Some(json!({ "key": "saved", "t": "Save for offline", "blocks": [{ "k": "rows", "items": rows }] }));
        }
        if let Some(name) = self.trip_asking() {
            let rows: Vec<Value> = [("Just this list", 0), ("This list + 1 hour like it", 1), ("This list + 3 hours like it", 3)].into_iter().map(|(t, h)| json!({ "icon": "CAR", "t": t, "do": self.tap(Act::Trip(trip::Act::Go(h))) })).collect();
            return Some(json!({ "key": "trip", "t": "Road trip", "s": name, "blocks": [{ "k": "rows", "items": rows }, text(trip::NOTE, "note")] }));
        }
        if let Some((a, b)) = self.radio_part() {
            let s = |x: Option<f64>, w: &str| x.map_or(format!("{w} here"), |x| format!("{w} {}", long(x)));
            let (go, end, stop) = (self.tap(Act::Radio(radio::Act::PartStart)), self.tap(Act::Radio(radio::Act::PartEnd)), self.tap(Act::Radio(radio::Act::Part(false))));
            let items = vec![btn(&s(a, "Start"), "PLAY", go), btn(&s(b, "End"), "REPEAT", end), btn("Stop", "X", stop)];
            return Some(json!({ "key": "part", "t": "Repeat a part", "s": crate::phone::or_tv("Tap Start where it begins, End where it ends", "Press Start where it begins, End where it ends"), "blocks": [btns(items)] }));
        }
        None
    }

    // Drive mode: big buttons for the road
    fn drive_sheet(&mut self) -> Value {
        let mut b = Vec::new();
        let cur = self.pl.current.clone();
        let (t, d) = self.clock();
        if let Some(c) = &cur {
            b.push(json!({ "k": "hero", "t": c.title, "s": c.artist, "art": art(c), "round": false }));
        }
        let line = self.lyrics_line();
        if let Some((said, hint)) = self.voice_phone().0 {
            b.push(text(&said, "big")); // (what voice control hears, in the lyrics' place)
            if !hint.is_empty() {
                b.push(text(&hint, "note"));
            }
        } else if !line.is_empty() {
            b.push(text(&line, "big"));
        }
        if d > 0. {
            b.push(json!({ "k": "meter", "t": format!("{} | {}", long(t), long(d)), "v": (t / d).clamp(0., 1.) }));
        }
        let hold = self.radio_waiting(); // (a song starts by itself: the button pauses that, as the player's)
        let (prev, play, next) = (self.tap(Act::Prev), self.tap(if hold { Act::Radio(crate::radio::Act::Stay) } else { Act::Toggle }), self.tap(Act::Next));
        let pause = self.playing || hold;
        b.push(btns(vec![btn("Previous", "PREV", prev), json!({ "t": if pause { "Pause" } else { "Play" }, "icon": if pause { "PAUSE" } else { "PLAY" }, "do": play, "main": true }), btn("Next", "NEXT", next)]));
        let jump = self.jump();
        let liked = cur.as_ref().is_some_and(|c| c.ep.is_empty() && self.lib.is_liked(&c.id));
        let mut small = vec![btn(&format!("Back {jump} s"), "PREV", self.tap(Act::Skip(-(jump as f64))))];
        if cur.as_ref().is_some_and(|c| c.ep.is_empty()) {
            small.push(btn(if liked { "Liked" } else { "Like" }, if liked { "HEART_ON" } else { "HEART" }, self.tap(Act::Like)));
        }
        if !crate::phone::DEAF.load(std::sync::atomic::Ordering::Relaxed) {
            small.push(btn(if self.voice_busy() { "Stop" } else { "Speak" }, "MIC", self.tap(Act::Voice(crate::voice::Act::Mic))));
        }
        small.push(btn(&format!("Forward {jump} s"), "NEXT", self.tap(Act::Skip(jump as f64))));
        b.push(btns(small));
        if let Some(n) = self.drive_next() {
            b.push(text(&format!("Next: {}", n.title), "note"));
        }
        b.push(btns(vec![json!({ "t": "Exit", "icon": "X", "do": self.tap(Act::Trip(trip::Act::Exit)) })]));
        json!({ "key": "drive", "t": "Drive mode", "full": true, "blocks": b })
    }

    // Wheel mode (Settings › Car › Wheel mode › Start): what its small screen lists, as menus by number — Kotlin's Wheel.kt
    // turns through them and draws Now playing itself. First the top one, then Playlists, Artists, Songs, Liked, then each
    // playlist's and each artist's songs; a song's press is its menu's word and its place there (wheel_do). Nothing in it
    // moves with the song: it's said again only as the library changes.
    // ponytail: every list whole each time (a song is in up to three); a library of many thousands: say a list as it's opened
    fn wheel_sheet(&mut self) -> Value {
        let (all, artists) = self.wheel_songs();
        let rows = |l: &[Track]| l.iter().map(|t| json!({ "t": t.title, "s": t.artist })).collect::<Vec<Value>>();
        let mut m: Vec<Value> = Vec::new();
        let mut menu = |t: &str, go: String, l: &[Track]| {
            m.push(json!({ "k": "menu", "t": t, "do": go, "items": rows(l) }));
            (4 + m.len()).to_string()
        };
        let pl: Vec<Value> = self.lib.playlists.iter().map(|p| {
            let l = self.wheel_list(&View::Playlist(p.id.clone()));
            json!({ "t": p.name, "x": l.len().to_string(), "n": menu(&p.name, format!("wheel:P:{}", p.id), &l) })
        }).collect();
        let ar: Vec<Value> = artists.iter().map(|(name, l)| json!({ "t": name, "x": l.len().to_string(), "n": menu(name, format!("wheel:A:{name}"), l) })).collect();
        let liked = self.wheel_list(&View::Liked);
        let n = |x: usize| x.to_string();
        let top = json!({ "k": "menu", "t": "Wheel mode", "items": [
            { "t": "Now playing", "n": "now" },
            { "t": "Playlists", "x": n(pl.len()), "n": "1" },
            { "t": "Artists", "x": n(ar.len()), "n": "2" },
            { "t": "Songs", "x": n(all.len()), "n": "3" },
            { "t": "Liked", "x": n(liked.len()), "n": "4" },
            { "t": "Shuffle songs", "do": "wheel:shuffle" },
        ] });
        let mut b = vec![top, json!({ "k": "menu", "t": "Playlists", "items": pl }), json!({ "k": "menu", "t": "Artists", "items": ar })];
        b.push(json!({ "k": "menu", "t": "Songs", "do": "wheel:S", "items": rows(&all) }));
        b.push(json!({ "k": "menu", "t": "Liked", "do": "wheel:L", "items": rows(&liked) }));
        b.extend(m);
        json!({ "key": "wheel", "t": "Wheel mode", "full": true, "blocks": b })
    }

    // a list's songs as its page shows them, without its find box's words
    fn wheel_list(&self, v: &View) -> Vec<Track> {
        crate::library::view(self.list_of(v), "", self.sort_of(v), *v == View::Liked)
    }

    // every song of the library once (Liked, the playlists, Downloads), by name; and by who made them
    fn wheel_songs(&self) -> (Vec<Track>, Vec<(String, Vec<Track>)>) {
        let mut seen = std::collections::HashSet::new();
        let mut all: Vec<Track> = self.lib.liked.iter().chain(self.lib.playlists.iter().flat_map(|p| &p.tracks)).cloned().chain(self.saved_list()).filter(|t| t.ep.is_empty() && seen.insert(t.id.clone())).collect();
        all.sort_by_cached_key(|t| t.title.to_lowercase());
        let mut by: std::collections::BTreeMap<String, (String, Vec<Track>)> = Default::default();
        for t in all.iter().filter(|t| !t.artist.is_empty()) {
            by.entry(t.artist.to_lowercase()).or_insert_with(|| (t.artist.clone(), Vec::new())).1.push(t.clone());
        }
        (all, by.into_values().collect())
    }

    // a press of Wheel mode's: shuffle (every song, shuffled), or a song: S:<i> of Songs, L:<i> of Liked, P:<id>:<i> of a
    // playlist, A:<artist>:<i> of an artist's
    fn wheel_do(&mut self, arg: &str) {
        let (all, artists) = self.wheel_songs();
        let (k, rest) = arg.split_once(':').unwrap_or((arg, ""));
        let (key, i) = rest.rsplit_once(':').unwrap_or(("", rest));
        let i = i.parse::<usize>().unwrap_or(0);
        let (list, from, i) = match k {
            "shuffle" if !all.is_empty() => {
                self.pl.set_shuffle(true);
                self.store.set("netherflow.shuffle", "On");
                let i = (crate::epoch_ms() % all.len() as u128) as usize;
                (all, None, i)
            }
            "S" => (all, None, i),
            "L" => (self.wheel_list(&View::Liked), Some(View::Liked), i),
            "P" => (self.wheel_list(&View::Playlist(key.into())), Some(View::Playlist(key.into())), i),
            "A" => (artists.into_iter().find(|a| a.0 == key).map(|a| a.1).unwrap_or_default(), None, i),
            _ => return,
        };
        if let Some(t) = self.pl.play_list(&list, i) {
            (self.menu, self.from) = (None, from);
            self.start_page(t, 0.);
        }
    }

    pub(super) fn parts_word(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        if name == "wheel" {
            self.wheel_do(arg);
            return true;
        }
        if name != "ownf" {
            return false;
        }
        // (a song file's editor, one field typed: "<field>=<words>")
        if let Some((f, v)) = arg.split_once('=') {
            if let Some(f) = ["title", "artist", "link"].into_iter().find(|x| *x == f) {
                self.act(ctx, Act::Own(ownsongs::Act::Say(f, v.to_string())));
            }
        }
        true
    }

    /// Back on a question or box of these: closed (true).
    pub(super) fn parts_shut(&mut self, ctx: &egui::Context) -> bool {
        if self.phone.wheel {
            self.phone.wheel = false;
        } else if self.driving() {
            self.drive_close(ctx);
        } else if self.own_view().is_some() {
            self.act(ctx, Act::Own(ownsongs::Act::Done(false)));
        } else if self.saved_asking().is_some() {
            self.saved_ask_shut();
        } else if self.trip_asking().is_some() {
            self.trip_ask_shut();
        } else if self.radio_part().is_some() {
            self.act(ctx, Act::Radio(radio::Act::Part(false)));
        } else {
            return false;
        }
        true
    }
}
