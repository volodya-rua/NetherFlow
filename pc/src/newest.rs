// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The page's newest small changes that need a place of their own (index.html, 4 Dec: dd5f910, 8af86cf). The last song's
// list comes back whole however long it is: past 5,000 songs (a big playlist's, Liked songs') it's kept as stretches of
// that list, not song by song — only the first 5,000 were, so a song playing past them lost its list. And where it was
// picked from (the player's "from") is kept with it: a playlist, Liked songs, Downloads, an artist's or an album's
// page, a search, one of YouTube Music's lists or albums opened from Explore. After a restart an artist's or an album's
// page isn't open yet: its name and its press come from what the lists played from keep of it (artist.rs, home's "Albums"); Explore's,
// from what's kept here (explore.rs).
use crate::artist::kept_key;
use crate::library::{track_from, track_json, Library};
use crate::model::Track;
use crate::{Act, App, View};
use serde_json::{json, Value};

/// A list kept as stretches of the one it came from (the page's queueSpans): [first, last] of each, in the list's order,
/// and the songs that aren't in it. None: it'd take over 500 of either.
pub fn spans(queue: &[Track], src: &[Track]) -> Option<(Vec<[usize; 2]>, Vec<Track>)> {
    let at: std::collections::HashMap<&str, usize> = src.iter().enumerate().map(|(i, t)| (t.id.as_str(), i)).collect();
    let (mut s, mut extra): (Vec<[usize; 2]>, Vec<Track>) = (Vec::new(), Vec::new());
    for t in queue {
        match (at.get(t.id.as_str()), s.last_mut()) {
            (None, _) => extra.push(t.clone()),
            (Some(&i), Some(l)) if l[1] + 1 == i => l[1] = i,
            (Some(&i), _) => s.push([i, i]),
        }
    }
    (s.len() <= 500 && extra.len() <= 500).then_some((s, extra))
}

/// Those stretches as songs again (one past the list's end — songs taken out since — as far as the list goes).
pub fn unspan(spans: &Value, src: &[Track]) -> Vec<Track> {
    let one = |s: &Value| Some((s[0].as_u64()? as usize, s[1].as_u64()? as usize));
    spans.as_array().into_iter().flatten().filter_map(one).flat_map(|(a, b)| src.get(a..=b.min(src.len().saturating_sub(1))).unwrap_or_default().to_vec()).collect()
}

// the list a long queue is kept against ("liked", "playlist:<id>"): the playlist it was picked from, else Liked songs
fn src<'a>(lib: &'a Library, l: &str) -> &'a [Track] {
    match l.strip_prefix("playlist:") {
        Some(id) => lib.playlist(id).map_or(&[][..], |p| &p.tracks),
        None => &lib.liked,
    }
}

/// The last song's list as kept (main.rs, as the app starts): song by song, or its stretches of Liked songs or a
/// playlist, then the songs that weren't in it.
pub fn list(last: &Value, lib: &Library) -> Vec<Track> {
    let mut out = last["l"].as_str().map_or(Vec::new(), |l| unspan(&last["spans"], src(lib, l)));
    out.extend(last["q"].as_array().or(last["extra"].as_array()).into_iter().flatten().filter_map(track_from));
    out
}

/// The last song's list as kept song by song: its first 5,000.
pub fn songs(q: &[Track]) -> Value {
    q.iter().take(5000).map(track_json).collect()
}

/// Where the list stands as the app starts: at the place kept (n), if its song's still there; else at that song. It isn't
/// in it — its file is gone, or it was past the songs kept —: the place, as far as the list goes. And whether that's the
/// song that was playing.
pub fn place(last: &Value, list: &[Track]) -> Option<(usize, bool)> {
    let song = last["on"].as_str().or(last["id"].as_str());
    let is = |i: &usize| list.get(*i).is_some_and(|t| Some(t.id.as_str()) == song);
    let n = last["n"].as_u64().map(|n| n as usize);
    let there = n.filter(is).or_else(|| (0..list.len()).find(is));
    let i = there.or(n.filter(|_| !list.is_empty()).map(|n| n.min(list.len() - 1)))?;
    Some((i, there.is_some() && last["on"].is_null()))
}

/// The song that was playing, whole, and what was added by hand and is still to come, as kept with it.
pub fn added(last: &Value) -> (Option<Track>, Vec<Track>) {
    let here = |t: &Track| t.src.is_empty() || std::path::Path::new(&t.src).exists();
    (track_from(&last["by"]).filter(here), last["up"].as_array().into_iter().flatten().filter_map(track_from).filter(here).collect())
}

impl App {
    // the list the queue's stretches are of: the playlist it was picked from, or Liked songs
    fn newest_src(&self) -> String {
        match &self.from {
            Some(View::Playlist(id)) => format!("playlist:{id}"),
            _ => "liked".into(),
        }
    }

    /// The last song as kept (main.rs's keep), but for its list: its id, where it was, where it was picked from (f), what
    /// Autoplay has after it (radio.rs), its place in the list (n) and itself whole (by), and the songs added by hand (up: the
    /// first 200) — one of them plays: the list's song it stands after (on).
    pub fn newest_last(&self, c: &Track) -> Value {
        let f = match &self.from {
            Some(View::Liked) => json!({ "v": "liked" }),
            Some(View::Saved) => json!({ "v": "saved" }),
            Some(View::Playlist(id)) => json!({ "v": format!("playlist:{id}") }),
            Some(View::Artist(id)) => json!({ "v": format!("artist:{id}") }),
            Some(View::Album(id)) => json!({ "v": format!("album:{id}") }),
            Some(View::Search) if !self.finder.picked.is_empty() => json!({ "v": "search", "q": self.finder.picked }),
            Some(View::Explore) => self.explore_keep().map_or(Value::Null, |k| json!({ "v": "yt", "keep": k })),
            _ => Value::Null, // (a smart playlist's, made on the spot: not kept, as the page's)
        };
        let on = self.pl.queue.get(self.pl.qi).filter(|_| self.pl.from_up_next).map(|t| &t.id);
        let up: Value = self.pl.up_next.iter().take(200).map(track_json).collect();
        json!({ "id": c.id, "at": self.clock().0, "f": f, "auto": self.radio_keep(), "n": self.pl.qi, "by": track_json(c), "on": on, "up": up })
    }

    /// Its list, past 5,000 songs, as stretches of the one it's from — where that's short (else song by song: songs).
    pub fn newest_spans(&self) -> Option<Value> {
        let (q, l) = (&self.pl.queue, self.newest_src());
        let (s, extra) = (q.len() > 5000).then(|| spans(q, src(&self.lib, &l))).flatten()?;
        Some(json!({ "l": l, "spans": s, "extra": extra.iter().map(track_json).collect::<Value>() }))
    }

    /// What the last song as kept and the go round are made from, as two numbers, nothing made of them: its list's, and
    /// the rest's. The same numbers, the same to keep but for the second reached (main.rs's keep, keep_at).
    pub fn newest_print(&self) -> (u64, u64) {
        use eframe::egui::util::hash;
        let (list, round) = self.pl.print();
        // (past 5,000 kept as stretches of the list it's from: that list as it stands)
        let l = (self.pl.queue.len() > 5000).then(|| self.newest_src());
        let ids: Vec<&str> = l.iter().flat_map(|l| src(&self.lib, l)).map(|t| t.id.as_str()).collect();
        let auto: Vec<&str> = self.radio_ahead().map(|t| t.id.as_str()).collect();
        let up: Vec<&str> = self.pl.up_next.iter().take(200).map(|t| t.id.as_str()).collect();
        (hash((list, &l, ids)), hash((round, self.pl.qi, format!("{:?}", self.from), &self.finder.picked, auto, up)))
    }

    /// Where it was picked from, as kept with it (main.rs, as the app starts, once its list is back): a search's words
    /// are the player's again.
    pub fn newest_from(&mut self, f: &Value) -> Option<View> {
        let v = f["v"].as_str()?;
        let (k, id) = v.split_once(':').unwrap_or((v, ""));
        Some(match k {
            "liked" => View::Liked,
            "saved" => View::Saved,
            "playlist" => View::Playlist(id.into()),
            "artist" => View::Artist(id.into()),
            "album" => View::Album(id.into()),
            "search" => {
                self.finder.picked = f["q"].as_str()?.into();
                View::Search
            }
            "yt" => return self.explore_kept(&f["keep"]),
            _ => return None,
        })
    }

    // what the lists played from (home's "Albums") keep of an artist's or an album's page (artist.rs's artist_played)
    fn newest_kept(&self, v: &View) -> Option<&Value> {
        let k = match v {
            View::Artist(id) => format!("artist:{id}"),
            View::Album(id) => format!("album:{id}"),
            _ => return None,
        };
        self.lib.lists.iter().find(|r| kept_key(r) == k)
    }

    /// The player's "from" for an artist's or an album's page not open since the start (screen.rs): its name.
    pub fn newest_from_name(&self, v: &View) -> Option<String> {
        Some(self.newest_kept(v)?["title"].as_str()?.to_string())
    }

    /// … and its press: the page opened as from home's "Albums" (open this run: as it is — none here).
    pub fn newest_from_open(&self, v: &View) -> Option<Act> {
        if self.artist_name(v).is_some() {
            return None;
        }
        Some(self.artist_card(self.newest_kept(v)?)?.4)
    }

    /// For the tests' log: how the last song's list is kept, where it was picked from, how far a list page is scrolled.
    pub fn newest_log(&self) -> Vec<String> {
        let last = self.store.json("netherflow.last");
        let n = |k: &str| last[k].as_array().map_or(0, Vec::len);
        let name = self.from.as_ref().and_then(|v| if *v == View::Search { Some(self.finder.picked.clone()) } else { self.newest_from_name(v) });
        vec![format!("   newest | kept q {} spans {} extra {} | from {:?} {:?} | scroll {:.0}", n("q"), n("spans"), n("extra"), self.from, name, self.page_scroll)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(n: usize, pre: &str) -> Vec<Track> {
        (0..n).map(|i| Track { id: format!("{pre}{i}"), ..Default::default() }).collect()
    }

    #[test]
    fn a_kept_list_stands_where_it_stood() {
        let two = [list(3, "t"), list(1, "t"), list(2, "x")].concat(); // (t0 twice: at 0 and 3)
        assert_eq!(place(&json!({ "id": "t0", "n": 3 }), &two), Some((3, true)), "the second of a song there twice");
        assert_eq!(place(&json!({ "id": "t0" }), &two), Some((0, true)), "as 1.6.11 kept it: no place");
        assert_eq!(place(&json!({ "id": "x1", "n": 9 }), &two), Some((5, true)), "songs before it gone");
        assert_eq!(place(&json!({ "id": "new", "n": 2, "on": "t2" }), &two), Some((2, false)), "one added by hand plays");
        assert_eq!(place(&json!({ "id": "gone", "n": 9 }), &two), Some((5, false)), "not in it: as far as it goes");
        assert_eq!((place(&json!({ "id": "gone" }), &two), place(&json!({ "id": "t0", "n": 0 }), &[]), place(&Value::Null, &two)), (None, None, None));
    }

    #[test]
    fn a_long_list_is_kept_as_stretches_of_its_own() {
        let liked = list(6000, "t");
        // (played from the 5,501st: from it to the end, then the songs above it — two stretches, all of it back)
        let q = [&liked[5500..], &liked[..5500]].concat();
        let (s, extra) = spans(&q, &liked).unwrap();
        assert_eq!((s.clone(), extra.len()), (vec![[5500, 5999], [0, 5499]], 0));
        let back = unspan(&json!(s), &liked);
        assert!(back.len() == 6000 && back.iter().zip(&q).all(|(a, b)| a.id == b.id));
        // (songs from elsewhere after it; a list shortened since: as far as it goes)
        let more = [&q[..], &list(3, "x")[..]].concat();
        assert_eq!(spans(&more, &liked).unwrap().1.len(), 3);
        assert_eq!(unspan(&json!([[5990, 6010]]), &liked).len(), 10);
        // (... and read back as the app starts, from the library as it's read: main.rs's Kept)
        let mut lib = Library::default();
        lib.liked = liked;
        let back = super::list(&json!({ "l": "liked", "spans": s, "extra": [track_json(&more[6000])] }), &lib);
        assert!(back.len() == 6001 && back.iter().zip(&more).all(|(a, b)| a.id == b.id));
        let liked = lib.liked;
        // (in an order of its own — sorted, shuffled by hand: over 500 stretches, not kept this way)
        let mixed: Vec<Track> = (0..6000).map(|i| liked[(i * 7) % 6000].clone()).collect();
        assert!(spans(&mixed, &liked).is_none());
    }
}
