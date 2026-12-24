// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The page's newest small changes that need a place of their own (index.html, 4 Dec: dd5f910, 8af86cf). The last song's
// list comes back whole however long it is: past 5,000 songs (a big playlist's, Liked songs') it's kept as stretches of
// that list, not song by song — only the first 5,000 were, so a song playing past them lost its list. And where it was
// picked from (the player's "from") is kept with it: a playlist, Liked songs, Downloads, an artist's or an album's
// page, a search, one of YouTube Music's lists or albums opened from Explore. After a restart an artist's or an album's
// page isn't open yet: its name and its press come from what the lists played from keep of it (artist.rs, home's "Albums"); Explore's,
// from what's kept here (explore.rs).
use crate::artist::kept_key;
use crate::library::{track_from, track_json};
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

impl App {
    // the list a long queue is kept against ("liked", "playlist:<id>"): the playlist it was picked from, else Liked songs
    fn newest_src(&self, l: &str) -> &[Track] {
        match l.strip_prefix("playlist:") {
            Some(id) => self.lib.playlist(id).map_or(&[][..], |p| &p.tracks),
            None => &self.lib.liked,
        }
    }

    /// The last song as kept (main.rs's keep): its id, where it was, its list — song by song up to 5,000; past that as
    /// stretches of its list, where that's short — and where it was picked from (f).
    pub fn newest_last(&self, c: &Track) -> Value {
        let q = &self.pl.queue;
        let l = match &self.from {
            Some(View::Playlist(id)) => format!("playlist:{id}"),
            _ => "liked".into(),
        };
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
        let mut r = json!({ "id": c.id, "at": self.clock().0, "f": f });
        match (q.len() > 5000).then(|| spans(q, self.newest_src(&l))).flatten() {
            Some((s, extra)) => {
                r["l"] = json!(l);
                r["spans"] = json!(s);
                r["extra"] = extra.iter().map(track_json).collect();
            }
            None => r["q"] = q.iter().take(5000).map(track_json).collect(),
        }
        r
    }

    /// The last song's list as kept (main.rs, as the app starts): song by song, or its stretches of Liked songs or a
    /// playlist, then the songs that weren't in it.
    pub fn newest_q(&self, last: &Value) -> Vec<Track> {
        let mut out = last["l"].as_str().map_or(Vec::new(), |l| unspan(&last["spans"], self.newest_src(l)));
        out.extend(last["q"].as_array().or(last["extra"].as_array()).into_iter().flatten().filter_map(track_from));
        out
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
        // (in an order of its own — sorted, shuffled by hand: over 500 stretches, not kept this way)
        let mixed: Vec<Track> = (0..6000).map(|i| liked[(i * 7) % 6000].clone()).collect();
        assert!(spans(&mixed, &liked).is_none());
    }
}
