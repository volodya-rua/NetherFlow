// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The library: liked songs, playlists, and what was played lately — kept on this device only, in the shapes the app's
// page keeps them in ('netherflow.library': { liked, playlists: [{ id, name, tracks }] }, 'netherflow.history':
// { tracks, terms, lists }), a song as the page keeps one (trackId, trackName, artistName…), so a library can go from
// one app to the other.
use crate::model::Track;
use serde_json::{json, Value};

/// A song as it's kept. (src: a song file's place on this device — the page has no such thing.)
pub fn track_json(t: &Track) -> Value {
    let mut v = json!({ "trackId": t.id, "trackName": t.title, "artistName": t.artist, "collectionName": t.album, "trackTimeMillis": (t.dur * 1000.).round() as u64 });
    // (only what it has: a song file's place, a catalogue song's cover, preview and artist, a YouTube song's upload, what
    // an episode is about)
    for (k, s) in [("src", &t.src), ("artworkUrl100", &t.art), ("ytId", &t.yt), ("previewUrl", &t.preview), ("primaryGenreName", &t.genre), ("epAbout", &t.about)] {
        if !s.is_empty() {
            v[k] = json!(s);
        }
    }
    if t.artist_id > 0 {
        v["artistId"] = json!(t.artist_id);
    }
    for (k, n) in [("trackNumber", t.no), ("discNumber", t.disc)] {
        if n > 0 {
            v[k] = json!(n);
        }
    }
    if !t.ep.is_empty() {
        v["kind"] = json!("episode"); // (a podcast's episode, an audiobook's chapter, a concert's song: shows.rs)
        v["epUrl"] = json!(t.ep);
    }
    if t.no_save {
        v["epNoSave"] = json!(true);
    }
    for (k, x) in &t.extra {
        if v.get(k).is_none() {
            v[k] = x.clone(); // (what the page keeps that this app doesn't read: back as it came — EXTRA)
        }
    }
    v
}

/// What the page keeps of a song (its TRACK_KEYS) that this app doesn't read: kept with it (Track's extra) and written
/// back, so a song that's been here goes back to the page whole — its year, an upload's title, an episode's show.
const EXTRA: [&str; 6] = ["releaseDate", "kind", "ytTitle", "epShow", "epBook", "epLive"];

fn extra(v: &Value) -> serde_json::Map<String, Value> {
    EXTRA.iter().filter_map(|k| Some((k.to_string(), v.get(*k).filter(|x| !x.is_null())?.clone()))).collect()
}

pub fn track_from(v: &Value) -> Option<Track> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    // ponytail: the page's ids are numbers for the catalogue's songs; read as words here and written back as words —
    // kept as they came once the page's own library is taken over (group 2's last line)
    let id = match &v["trackId"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    Some(Track { id, title: s("trackName"), artist: s("artistName"), album: s("collectionName"), src: s("src"), dur: v["trackTimeMillis"].as_f64().unwrap_or(0.) / 1000., art: s("artworkUrl100"), yt: s("ytId"), preview: s("previewUrl"), artist_id: v["artistId"].as_u64().unwrap_or(0), genre: s("primaryGenreName"), ep: s("epUrl"), about: s("epAbout"), no: v["trackNumber"].as_u64().unwrap_or(0) as u32, disc: v["discNumber"].as_u64().unwrap_or(0) as u32, no_save: v["epNoSave"] == true, extra: extra(v), lyric: false })
}

pub use crate::search::words; // (a line's words, in small letters, marks dropped: what a find box's words are matched against)

/// A name as the page's own collator orders it (Intl.Collator of the computer's language, sensitivity base, numeric). On
/// Windows: the system's own order for the user's language (lang_key); elsewhere the common one (common_key).
#[cfg(windows)]
pub fn order_key(s: &str) -> Vec<u8> {
    // (a test's own language: NETHERFLOW_LANG, as sv-SE)
    static LANG: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    lang_key(LANG.get_or_init(|| std::env::var("NETHERFLOW_LANG").ok()).as_deref(), s)
}
#[cfg(not(windows))]
pub fn order_key(s: &str) -> Vec<u32> {
    common_key(s)
}

/// A name's sort key in a language's own order (None: the user's — LOCALE_NAME_USER_DEFAULT), made by Windows as
/// CompareStringEx orders them: capitals and marks not counted where the language says they're the same letter
/// (Swedish å after z, German ä beside a), a number by its value ("Track 2" before "Track 10"), ' and - before any
/// letter as the collator puts them (SORT_STRINGSORT; without it "Done" came before "Don't stop"). Made once for each
/// name a sort orders (sort_by_cached_key), compared as bytes: 10,000 songs in about 10 ms.
#[cfg(windows)]
pub fn lang_key(lang: Option<&str>, s: &str) -> Vec<u8> {
    use windows::Win32::Globalization::{LCMapStringEx, LCMAP_SORTKEY, LINGUISTIC_IGNORECASE, LINGUISTIC_IGNOREDIACRITIC, SORT_DIGITSASNUMBERS, SORT_STRINGSORT};
    let flags = LCMAP_SORTKEY | (LINGUISTIC_IGNORECASE | LINGUISTIC_IGNOREDIACRITIC | SORT_DIGITSASNUMBERS | SORT_STRINGSORT).0;
    let (name, w): (Vec<u16>, Vec<u16>) = (lang.unwrap_or("").encode_utf16().chain([0]).collect(), s.encode_utf16().collect());
    let at = if lang.is_some() { windows::core::PCWSTR(name.as_ptr()) } else { windows::core::PCWSTR::null() };
    if w.is_empty() {
        return Vec::new();
    }
    // (a sort key's buffer: its length read as bytes — a u16 for each byte it may hold)
    let mut out = vec![0u16; 4 * w.len() + 64];
    let mut n = unsafe { LCMapStringEx(at, flags, &w, Some(&mut out), None, None, Default::default()) };
    if n <= 0 {
        out = vec![0u16; unsafe { LCMapStringEx(at, flags, &w, None, None, None, Default::default()) }.max(0) as usize];
        n = unsafe { LCMapStringEx(at, flags, &w, Some(&mut out), None, None, Default::default()) };
    }
    bytemuck::cast_slice::<u16, u8>(&out)[..n.max(0) as usize].to_vec()
}

/// A name in the common order, as English has it (where the system's own isn't asked: Linux for now): its words — small
/// letters, marks dropped — a number by its value ("9" before "10"), a gap before any letter or digit ("a b", "ab").
// ponytail: a language's own letters (Swedish å after z) aren't told apart — the user's language's own when Linux's is
#[cfg_attr(windows, allow(dead_code))]
fn common_key(s: &str) -> Vec<u32> {
    let f: Vec<char> = words(s).join(" ").chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < f.len() {
        if f[i].is_ascii_digit() {
            let end = (i..f.len()).find(|&j| !f[j].is_ascii_digit()).unwrap_or(f.len());
            let n: Vec<u32> = f[i..end].iter().skip_while(|c| **c == '0').map(|c| 1 << 24 | *c as u32).collect();
            out.push(1 << 24 | n.len() as u32); // (a longer number is a larger one)
            out.extend(n);
            i = end;
        } else {
            out.push(if f[i] == ' ' { 0 } else { 2 << 24 | f[i] as u32 });
            i += 1;
        }
    }
    out
}

/// A list as its page shows it (the page's listView): the songs every word of `find` starts a word of (the song's
/// name, its artist's, its album's), in the order chosen — Title (its name without its extras), Artist, Length, Added
/// (the newest first), or its own.
pub fn view(mut list: Vec<Track>, find: &str, sort: &str, newest_first: bool) -> Vec<Track> {
    let want = words(find);
    if !want.is_empty() {
        list.retain(|t| {
            let have = words(&format!("{} {} {}", t.title, t.artist, t.album));
            want.iter().all(|w| have.iter().any(|x| x.starts_with(w.as_str())))
        });
    }
    match sort {
        "Title" => list.sort_by_cached_key(|t| order_key(&crate::search::clean(&t.title))),
        "Artist" => list.sort_by_cached_key(|t| (order_key(&t.artist), order_key(&t.title))),
        "Length" => list.sort_by(|a, b| a.dur.total_cmp(&b.dur)),
        "Added" if !newest_first => list.reverse(),
        _ => {}
    }
    list
}

fn tracks(v: &Value) -> Vec<Track> {
    let mut t: Vec<Track> = v.as_array().map(|a| a.iter().filter_map(track_from).collect()).unwrap_or_default();
    t.shrink_to_fit(); // (grown by doubling as read, and done growing: the spare room was about a quarter)
    t
}

pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
    /// The link it was made from (the page's src: opened again, it's this one that's filled — people.rs); "" for none.
    pub src: String,
}

#[derive(Default)]
pub struct Library {
    /// The newest first.
    pub liked: Vec<Track>,
    pub playlists: Vec<Playlist>,
    /// Played lately: the last first, twelve kept.
    pub recent: Vec<Track>,
    /// The lists songs were lately picked from, the last first, ten kept — the page's own records ({ k: 'liked' },
    /// { k: 'playlist', id }, and an artist's, an album's…: those are kept as they came).
    pub lists: Vec<Value>,
    /// What was lately searched for and played from, the last first, eight kept.
    pub terms: Vec<String>,
    /// Albums saved to the library, the newest first — the page's own records ({ k: 'album', a, title }: artist.rs).
    pub albums: Vec<Value>,
}

impl Library {
    pub fn read(lib: &Value, hist: &Value) -> Self {
        let playlists = lib["playlists"].as_array().map(|a| a.iter().filter_map(|p| Some(Playlist { id: p["id"].as_str()?.to_string(), name: p["name"].as_str().unwrap_or("").to_string(), tracks: tracks(&p["tracks"]), src: p["src"].as_str().unwrap_or("").to_string() })).collect());
        Self { liked: tracks(&lib["liked"]), playlists: playlists.unwrap_or_default(), recent: tracks(&hist["tracks"]), lists: hist["lists"].as_array().cloned().unwrap_or_default(), terms: hist["terms"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(), albums: lib["albums"].as_array().cloned().unwrap_or_default() }
    }

    pub fn json(&self) -> Value {
        let lists: Vec<Value> = self.playlists.iter().map(|p| { let mut j = json!({ "id": p.id, "name": p.name, "tracks": p.tracks.iter().map(track_json).collect::<Vec<_>>() }); if !p.src.is_empty() { j["src"] = json!(p.src); } j }).collect(); // (src: its link, as the page keeps it)
        json!({ "liked": self.liked.iter().map(track_json).collect::<Vec<_>>(), "playlists": lists, "albums": self.albums })
    }

    /// What json() is made from — the liked songs, the playlists, the albums —, hashed (never copied out): the same
    /// print, the same library (main.rs's keep_lib).
    pub fn print(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        type H = std::collections::hash_map::DefaultHasher;
        struct W<'a>(&'a mut H); // (JSON written straight into the hash: nothing made)
        impl std::io::Write for W<'_> {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.write(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut h = H::new();
        let song = |t: &Track, h: &mut H| {
            for s in [&t.id, &t.title, &t.artist, &t.album, &t.src, &t.art, &t.yt, &t.preview, &t.genre, &t.ep, &t.about] {
                s.hash(h);
            }
            (t.dur.to_bits(), t.artist_id, t.no, t.disc, t.no_save, t.lyric).hash(h);
            let _ = serde_json::to_writer(W(h), &t.extra);
        };
        self.liked.len().hash(&mut h);
        for t in &self.liked {
            song(t, &mut h);
        }
        self.playlists.len().hash(&mut h);
        for p in &self.playlists {
            (&p.id, &p.name, &p.src, p.tracks.len()).hash(&mut h);
            for t in &p.tracks {
                song(t, &mut h);
            }
        }
        let _ = serde_json::to_writer(W(&mut h), &self.albums);
        h.finish()
    }

    /// The history as it's kept: what's played lately put into what was there (its searches and lists stay as they are).
    pub fn history_json(&self, was: &Value) -> Value {
        let mut h = if was.is_object() { was.clone() } else { json!({}) };
        h["tracks"] = self.recent.iter().map(track_json).collect();
        h["lists"] = Value::Array(self.lists.clone());
        h["terms"] = json!(self.terms);
        h
    }

    // ponytail: a look through the list — only the rows on screen ask; a set of ids when something asks for every song
    pub fn is_liked(&self, id: &str) -> bool {
        self.liked.iter().any(|t| t.id == id)
    }

    /// Liked, or not any more; true: it's liked now.
    pub fn toggle_like(&mut self, t: &Track) -> bool {
        let was = self.is_liked(&t.id);
        self.liked.retain(|x| x.id != t.id);
        if !was {
            self.liked.insert(0, t.clone());
        }
        !was
    }

    pub fn playlist(&self, id: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|p| p.id == id)
    }

    /// A new, empty playlist; its id back. (An id as the page makes them: p, the time and five more, in base 36.)
    pub fn new_playlist(&mut self, name: &str, now_ms: u128) -> String {
        let b36 = |mut n: u128| {
            let mut s = Vec::new();
            while n > 0 {
                s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
                n /= 36;
            }
            s.reverse();
            String::from_utf8(s).unwrap_or_default()
        };
        let more = now_ms.wrapping_mul(6364136223846793005).wrapping_add(self.playlists.len() as u128 * 7919) % 36u128.pow(5);
        let id = format!("p{}{:0>5}", b36(now_ms), b36(more));
        let name: String = name.trim().chars().take(80).collect();
        self.playlists.push(Playlist { id: id.clone(), name: if name.is_empty() { format!("Playlist {}", self.playlists.len() + 1) } else { name }, tracks: Vec::new(), src: String::new() });
        id
    }

    /// Songs added to a playlist — those not in it yet, none twice, 20,000 at most at a time (an import's most: a crafted
    /// shared link's 200,000, each looked for among all the others, took minutes); how many were new, and the playlist's
    /// name.
    pub fn add(&mut self, list: &str, songs: &[Track]) -> Option<(usize, String)> {
        let p = self.playlists.iter_mut().find(|p| p.id == list)?;
        let mut have: std::collections::HashSet<String> = p.tracks.iter().map(|x| x.id.clone()).collect();
        let before = p.tracks.len();
        p.tracks.extend(songs.iter().filter(|t| have.insert(t.id.clone())).take(20_000).cloned());
        Some((p.tracks.len() - before, p.name.clone()))
    }

    /// A song taken out of a playlist; the playlist's name back.
    pub fn remove(&mut self, list: &str, song: &str) -> Option<String> {
        let p = self.playlists.iter_mut().find(|p| p.id == list)?;
        p.tracks.retain(|t| t.id != song);
        Some(p.name.clone())
    }

    /// A list a song was just picked from (its record, as above): first among them, once.
    pub fn remember_list(&mut self, r: Value) {
        let key = |v: &Value| format!("{}:{}", v["k"].as_str().unwrap_or(""), v["id"].as_str().unwrap_or(""));
        let k = key(&r);
        self.lists.retain(|x| key(x) != k);
        self.lists.insert(0, r);
        self.lists.truncate(10);
    }

    /// A search a song was just played from: first among the recent ones, once (whatever its capitals).
    pub fn remember_term(&mut self, term: &str) {
        let term = term.trim();
        if !term.is_empty() {
            self.terms.retain(|x| x.to_lowercase() != term.to_lowercase());
            self.terms.insert(0, term.to_string());
            self.terms.truncate(8);
        }
    }

    /// A song that's just been played: first among the recent ones, once.
    pub fn remember(&mut self, t: &Track) {
        if !t.ep.is_empty() {
            return; // (talk, and a concert's songs: not among the songs played lately, as the page has it — shows.rs)
        }
        self.recent.retain(|x| x.id != t.id);
        self.recent.insert(0, t.clone());
        self.recent.truncate(12);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(n: u32) -> Track {
        Track { id: format!("s{n}"), title: format!("Song {n}"), artist: "Somebody".into(), dur: 200.5, ..Default::default() }
    }

    // the print: the same for the same library (a song played changes only its history), another for any change of what
    // json() keeps — a song's field, a song's place, a playlist's name, a page's own extra
    #[test]
    fn the_print_follows_what_is_kept() {
        let mut l = Library::default();
        l.toggle_like(&t(1));
        l.toggle_like(&t(2));
        let a = l.new_playlist("Road", 1_796_000_000_000);
        l.playlists[0].tracks = vec![t(3), t(4)];
        let p0 = l.print();
        l.remember(&t(5));
        assert_eq!(l.print(), p0, "the history isn't in it");
        l.liked[0].art = "x".into();
        let p1 = l.print();
        assert_ne!(p1, p0);
        l.liked.swap(0, 1);
        assert_ne!(l.print(), p1, "the order");
        l.liked.swap(0, 1);
        l.playlists[0].name = "Road 2".into();
        assert_ne!(l.print(), p1, "a playlist's name");
        l.playlists[0].name = "Road".into();
        assert_eq!(l.print(), p1);
        l.playlists[0].tracks[1].extra.insert("releaseDate".into(), json!("2020"));
        assert_ne!(l.print(), p1, "what the page keeps");
        assert!(l.playlist(&a).is_some());
    }

    #[test]
    fn likes_playlists_and_what_is_kept() {
        let mut l = Library::default();
        assert!(l.toggle_like(&t(1)) && l.toggle_like(&t(2)));
        assert_eq!(l.liked[0].id, "s2", "the newest liked is first");
        assert!(!l.toggle_like(&t(1)) && !l.is_liked("s1") && l.is_liked("s2"));
        let a = l.new_playlist("  Road songs  ", 1_796_000_000_000);
        let b = l.new_playlist("", 1_796_000_000_000);
        assert!(a != b && a.starts_with('p'));
        assert_eq!(l.playlist(&b).unwrap().name, "Playlist 2");
        assert_eq!(l.add(&a, &[t(1), t(2), t(1)]), Some((2, "Road songs".into())), "none twice");
        assert_eq!(l.add(&a, &[t(2)]), Some((0, "Road songs".into())));
        l.remove(&a, "s1");
        for n in 0..14 {
            l.remember(&t(n));
        }
        l.remember(&t(5));
        assert_eq!((l.recent.len(), l.recent[0].id.as_str()), (12, "s5"));
        for r in [json!({ "k": "liked" }), json!({ "k": "playlist", "id": a }), json!({ "k": "liked" })] {
            l.remember_list(r);
        }
        assert_eq!((l.lists.len(), l.lists[0]["k"].as_str()), (2, Some("liked")), "a list once, the last first");
        // kept and read back, in the page's own shape
        for term in ["Levitating", "night drive", " levitating "] {
            l.remember_term(term);
        }
        assert_eq!(l.terms, ["levitating", "night drive"], "a search once, whatever its capitals, the last first");
        let (j, h) = (l.json(), l.history_json(&json!({ "other": 1 })));
        assert_eq!(j["playlists"][0]["tracks"][0]["trackName"], "Song 2");
        assert_eq!(j["liked"][0]["trackTimeMillis"], 200500);
        assert_eq!((h["terms"][0].as_str(), h["other"].as_i64()), (Some("levitating"), Some(1)), "what else is kept there is left as it is");
        let back = Library::read(&j, &h);
        assert_eq!(back.terms, l.terms);
        assert_eq!((back.liked.len(), back.playlists.len(), back.recent.len(), back.lists.len()), (1, 2, 12, 2));
        assert_eq!(back.playlists[0].tracks[0].dur, 200.5);
        // found and sorted, as a list's page shows it
        let list = vec![Track { title: "Night drive".into(), artist: "Neon".into(), dur: 3., ..t(1) }, Track { title: "a long name".into(), artist: "Zed".into(), dur: 1., ..t(2) }, Track { title: "Crystal clear".into(), artist: "The Night Owls".into(), dur: 2., ..t(3) }];
        let ids = |find: &str, sort: &str| view(list.clone(), find, sort, false).iter().map(|t| t.id.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!(ids("", "Custom"), "s1 s2 s3");
        assert_eq!(ids("ni", "Custom"), "s1 s3", "a word starts one of the song's: its name's, its artist's");
        assert_eq!(ids("night dr", "Custom"), "s1", "every word");
        assert_eq!((ids("", "Title"), ids("", "Artist"), ids("", "Length"), ids("", "Added")), ("s2 s3 s1".into(), "s1 s3 s2".into(), "s2 s3 s1".into(), "s3 s2 s1".into()));
        // (the page's own ids are numbers)
        assert_eq!(track_from(&json!({ "trackId": 1440833098, "trackName": "x" })).unwrap().id, "1440833098");
    }

    #[test]
    fn names_are_ordered_as_the_pages_collator_orders_them() {
        let mut v = ["track 10", "Zebra", "Track 9", "acdc", "AC/DC", "ab", "a b", "Track 009b", "Song 2"];
        v.sort_by_cached_key(|s| common_key(s));
        assert_eq!(v, ["a b", "ab", "AC/DC", "acdc", "Song 2", "Track 9", "Track 009b", "track 10", "Zebra"], "capitals alike, numbers by their value, a gap first");
        if cfg!(windows) {
            assert_eq!(common_key("Éclair"), common_key("eclair"), "marks dropped (search::words: Windows' own table)");
        }
        // Title: by the name without its extras, the list's own order kept between two the same
        let list = vec![Track { title: "Crystal Clear (Remix)".into(), ..t(1) }, Track { title: "Bloom".into(), ..t(2) }, Track { title: "Crystal clear".into(), ..t(3) }];
        assert_eq!(view(list, "", "Title", false).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["s2", "s1", "s3"]);
    }

    // (Windows: each language's own order, as the page's collator has it in that language)
    #[cfg(windows)]
    #[test]
    fn names_are_ordered_in_the_languages_own_order() {
        fn sorted<'a>(lang: &str, v: &[&'a str]) -> Vec<&'a str> {
            let mut v = v.to_vec();
            v.sort_by_cached_key(|s| lang_key(Some(lang), s));
            v
        }
        let names = ["Öl", "Zebra", "Ärlig", "apa", "Åsa", "Ofen", "Äpfel", "Apfel", "Über", "Ufer", "Zorro"];
        assert_eq!(sorted("sv-SE", &names), ["apa", "Apfel", "Ofen", "Ufer", "Über", "Zebra", "Zorro", "Åsa", "Äpfel", "Ärlig", "Öl"], "Swedish: å, ä, ö after z (ü as y)");
        assert_eq!(sorted("de-DE", &names), ["apa", "Äpfel", "Apfel", "Ärlig", "Åsa", "Ofen", "Öl", "Über", "Ufer", "Zebra", "Zorro"], "German: ä beside a, ö beside o");
        assert_eq!(lang_key(Some("de-DE"), "Äpfel"), lang_key(Some("de-DE"), "apfel"), "German: capitals and marks alike");
        let tracks = ["track 10", "Track 2", "Track 1", "Song 2", "2 Become 1", "10 Years", "Don't Stop", "Done"];
        assert_eq!(sorted("en-US", &tracks), ["2 Become 1", "10 Years", "Don't Stop", "Done", "Song 2", "Track 1", "Track 2", "track 10"], "numbers by their value; ' before letters");
        for lang in ["sv-SE", "de-DE", "en-US"] {
            assert_eq!(lang_key(Some(lang), "Éclair"), lang_key(Some(lang), "eclair"), "{lang}: é as e");
            assert!(lang_key(Some(lang), "").is_empty() && lang_key(Some(lang), "a") < lang_key(Some(lang), "a b"));
        }
        // (the user's own language: a key, whichever it is)
        assert!(!order_key("Night drive").is_empty());
    }

    // 200,000 songs added at once — a crafted shared link's — come 20,000 at a time, at once (each was looked for among
    // all the others: minutes), none twice
    #[test]
    fn a_huge_add_is_quick_and_capped() {
        let mut l = Library::default();
        let a = l.new_playlist("Big", 1_796_000_000_000);
        let songs: Vec<Track> = (0..200_000).map(t).collect();
        let at = std::time::Instant::now();
        assert_eq!(l.add(&a, &songs), Some((20_000, "Big".into())));
        assert_eq!(l.add(&a, &songs), Some((20_000, "Big".into())), "the next 20,000");
        assert!(at.elapsed().as_secs() < 20, "{:?}", at.elapsed());
        assert_eq!(l.playlist(&a).unwrap().tracks[20_000].id, "s20000");
    }

    #[test]
    fn a_songs_year_and_an_episodes_show_go_back_whole() {
        let song = json!({ "trackId": 1001, "trackName": "Crystal Clear", "releaseDate": "2019-03-01T12:00:00Z", "kind": "song", "ytTitle": "Crystal Clear (Official Audio)" });
        let ep = json!({ "trackId": "ep:7", "trackName": "Part one", "kind": "episode", "epUrl": "https://x/1.mp3", "epShow": "A show", "epBook": true, "epAbout": "What it's about", "epLive": 1796000000000_u64, "epNoSave": true });
        for v in [song, ep] {
            let back = track_json(&track_from(&v).unwrap());
            for k in EXTRA.iter().chain(&["epUrl", "epAbout", "epNoSave"]).filter(|k| v.get(**k).is_some()) {
                assert_eq!(back[*k], v[*k], "{k}");
            }
        }
        assert!(track_from(&json!({ "trackId": 1, "releaseDate": null })).unwrap().extra.is_empty());
    }
}
