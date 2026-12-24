// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Which upload on YouTube is the song (the page's videoMatch, uploadFits, findVideos and videosFor, as they are there),
// and what to play for it. Only uploads that really are the song — its name and its artist; or, failing any such, one
// of the two at the recording's very length — so a song never plays some other video. Best first: the recording's own
// length (lyrics are timed to the album recording: a music video with an intro loses), then the artist's own upload
// (their "Topic", their channel, VEVO) before anyone's copy. None that plays: the catalogue's 30-second preview.
use crate::model::Track;
use crate::search::{self, artists_of, clean, first_artist, same_script, words, Yt};
use crate::{flow, stream};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

// An upload whose title says it's another version of the song (a cover, live, sped up, a reaction…) that the song
// itself isn't.
const OTHER: &[&str] = &[
    "live", "cover", "covers", "karaoke", "slowed", "sped", "reverb", "8d", "nightcore", "instrumental", "remix", "acoustic", "unplugged", "extended", "loop", "hour", "hours", "orchestral", "symphonic", "piano", "guitar", "drum", "drums", "lofi", "mashup",
    "medley", "megamix", "reprise", "teaser", "trailer", "shorts", "reaction", "reacts", "tutorial", "lesson", "chords", "boosted", "parody", "choreography", "female", "male",
];
// (the same said in other words or scripts: a karaoke label's "原曲歌手: X" (original singer), "in the style of X", a
// cover's "歌ってみた" — each names the real artist too, so "by the artist" alone let them through: measured, a karaoke
// cover played for YOASOBI's "Idol")
const OTHER_SAID: &[&str] = &[
    "原曲歌手", "歌ってみた", "弾いてみた", "叩いてみた", "カラオケ", "カバー", "オルゴール", "伴奏", "翻唱", "纯音乐", "純音樂", "伴唱", "커버", "노래방", "in the style of", "made famous by", "originally performed by", "originally sung by", "originally recorded by",
    "as made famous", "tribute to", "backing track", "minus one", "minús one",
];
// The versions a recording can be, said in its name: a song asked for as one ("Blinding Lights (Remix)", "Dynamite
// (Live)") isn't an upload that doesn't say it — measured, the original played for the remix. ("Live" in a song's own
// name — "Live Forever" — isn't a version.)
const VERSIONS: &[&str] = &["live", "remix", "acoustic", "unplugged", "instrumental", "karaoke", "slowed", "sped", "reverb", "nightcore", "8d", "orchestral", "symphonic", "reprise", "lofi", "demo"];

fn other_said(s: &str) -> bool {
    let l = s.to_lowercase();
    OTHER_SAID.iter().any(|p| l.contains(p))
}
// (the same two lists for bridge.rs's matcher: the page's fitsSong reads them too)
pub fn other_word(w: &str) -> bool {
    OTHER.contains(&w)
}
pub fn said_other(s: &str) -> bool {
    other_said(s)
}

pub fn versions_of(title: &str) -> Vec<String> {
    let plain: HashSet<String> = words(&clean(title)).into_iter().collect();
    words(title).into_iter().filter(|w| VERSIONS.contains(&w.as_str()) && !plain.contains(w)).collect()
}

// ---------- the language a name says ----------

// a language named in a title, album or genre: "Srivalli (Telugu)", "Bollywood", "K-Pop", "Música Mexicana"
pub fn tag_lang(s: &str) -> &'static str {
    let l = s.to_lowercase();
    let w = |p: &str| search::has_word(&l, p);
    let has = |p: &str| l.contains(p);
    let tags = [
        ("hi", w("hindi") || has("bollywood")),
        ("pa", w("punjabi")),
        ("ta", w("tamil") || has("kollywood")),
        ("te", w("telugu") || has("tollywood")),
        ("kn", w("kannada")),
        ("ml", w("malayalam")),
        ("bn", w("bengali") || w("bangla")),
        ("mr", w("marathi")),
        ("gu", w("gujarati")),
        ("ko", w("k-pop") || w("kpop") || w("korean")),
        ("ja", w("j-pop") || w("jpop") || w("japanese")),
        ("es", w("spanish") || has("español") || has("espanol") || w("latin") || w("latino") || w("latina") || has("reggaeton") || has("reggaetón") || has("música mexicana") || has("musica mexicana")),
        ("pt", w("portuguese") || has("português") || has("portugues") || has("sertanejo") || w("mpb")),
        ("fr", w("french") || has("français") || has("francais")),
        ("ar", w("arabic")),
        ("en", w("english")),
    ];
    tags.iter().find(|t| t.1).map_or("", |t| t.0)
}

// a script of its own: the language written in it, when enough of the letters are (Japanese: one in twenty — its
// names are mostly Chinese characters)
// ponytail: by the scripts' main blocks, not Unicode's whole script table; the rare letters outside them aren't counted
pub fn script_lang(s: &str) -> &'static str {
    fn r(c: u32, a: u32, b: u32) -> bool {
        (a..=b).contains(&c)
    }
    let table: [(&str, f32, fn(u32) -> bool); 16] = [
        ("ja", 0.05, |c| r(c, 0x3040, 0x30FF) || r(c, 0x31F0, 0x31FF) || r(c, 0xFF66, 0xFF9F)),
        ("ko", 0.3, |c| r(c, 0xAC00, 0xD7AF) || r(c, 0x1100, 0x11FF) || r(c, 0x3130, 0x318F)),
        ("zh", 0.3, |c| r(c, 0x4E00, 0x9FFF) || r(c, 0x3400, 0x4DBF) || r(c, 0x20000, 0x2A6DF)),
        ("hi", 0.3, |c| r(c, 0x0900, 0x097F)),
        ("pa", 0.3, |c| r(c, 0x0A00, 0x0A7F)),
        ("ta", 0.3, |c| r(c, 0x0B80, 0x0BFF)),
        ("te", 0.3, |c| r(c, 0x0C00, 0x0C7F)),
        ("kn", 0.3, |c| r(c, 0x0C80, 0x0CFF)),
        ("ml", 0.3, |c| r(c, 0x0D00, 0x0D7F)),
        ("bn", 0.3, |c| r(c, 0x0980, 0x09FF)),
        ("gu", 0.3, |c| r(c, 0x0A80, 0x0AFF)),
        ("ar", 0.3, |c| r(c, 0x0600, 0x06FF) || r(c, 0x0750, 0x077F) || r(c, 0xFB50, 0xFDFF) || r(c, 0xFE70, 0xFEFF)),
        ("ru", 0.3, |c| r(c, 0x0400, 0x052F)),
        ("th", 0.3, |c| r(c, 0x0E00, 0x0E7F)),
        ("el", 0.3, |c| r(c, 0x0370, 0x03FF) || r(c, 0x1F00, 0x1FFF)),
        ("he", 0.3, |c| r(c, 0x0590, 0x05FF)),
    ];
    let letters = s.chars().filter(|c| c.is_alphabetic()).count();
    if letters == 0 {
        return "";
    }
    table.iter().find(|t| s.chars().filter(|c| (t.2)(*c as u32)).count() as f32 / letters as f32 > t.1).map_or("", |t| t.0)
}

/// The song's own language, as its names say: a script of its own in its name or album's, or a language named in them
/// or its genre. "" when they don't say.
pub fn song_lang(t: &Track) -> &'static str {
    let names = format!("{} {}", t.title, t.album);
    match script_lang(&names) {
        "" => tag_lang(&format!("{names} {}", t.genre)),
        l => l,
    }
}

// (Marathi and Urdu sung are close kin of Hindi, written in its script or the same Latin letters: not told apart)
pub fn same_lang(a: &str, b: &str) -> bool {
    let n = |x: &str| if matches!(x, "mr" | "ur") { "hi".to_string() } else { x.to_string() };
    n(a) == n(b)
}

// ---------- is this upload the song? ----------

/// named: its title (or channel) has every word of the song's name (a long name may miss one); by_artist: its title
/// or channel has one of the artists' names (or, for a film song — "Song (From "Film")" — the film's); other: its title
/// says it's another version of it that the song itself isn't, or names another language.
pub struct Match {
    pub named: bool,
    pub by_artist: bool,
    pub other: bool,
}

// "Song (From "Film")": the film
fn film_of(title: &str) -> String {
    let c: Vec<char> = title.chars().collect();
    for i in 0..c.len() {
        if i + 5 < c.len() && c[i] == '(' && c[i + 1..i + 5].iter().collect::<String>().eq_ignore_ascii_case("from") && c[i + 5].is_whitespace() {
            let mut j = i + 5;
            while j < c.len() && c[j].is_whitespace() {
                j += 1;
            }
            if j < c.len() && "\"“'".contains(c[j]) {
                j += 1;
            }
            let name: String = c[j..].iter().take_while(|x| !"\"”')".contains(**x)).collect();
            if !name.is_empty() {
                return name;
            }
        }
    }
    String::new()
}

pub fn video_match(v: &Yt, artist: &str, title: &str, lang: &str) -> Match {
    let both = words(&format!("{} {}", v.title, v.channel));
    let have: HashSet<&str> = both.iter().map(String::as_str).collect();
    let want = words(&clean(title));
    let mine: HashSet<String> = words(title).into_iter().collect();
    let said = words(&v.title);
    let missing = want.iter().filter(|w| !have.contains(w.as_str())).count();
    let hay = both.join("");
    let mut artists = artists_of(artist, true);
    artists.push(film_of(title));
    let said_lang = tag_lang(&v.title);
    Match {
        named: !want.is_empty() && missing <= usize::from(want.len() >= 5),
        by_artist: artists.iter().map(|a| words(a).join("")).filter(|a| a.chars().count() >= 2).any(|a| hay.contains(&a)),
        other: said.iter().any(|w| OTHER.contains(&w.as_str()) && !mine.contains(w))
            || (other_said(&v.title) && !other_said(title))
            || versions_of(title).iter().any(|w| !said.contains(w)) // (the version asked for, not said by the upload)
            || (!lang.is_empty() && !said_lang.is_empty() && !same_lang(said_lang, lang)), // (or in another language)
    }
}

// (a name with nothing but its letters and digits, small)
fn plain(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
fn whose(artist: &str) -> Vec<String> {
    artists_of(artist, true).iter().map(|a| plain(a)).filter(|a| a.chars().count() >= 2).collect()
}

/// An upload that's the song: its name and its artist — or, failing that, at the recording's very length, its name, or
/// (titled in another script, where names can't be compared) its artist. Never another artist's own upload ("… -
/// Topic", their VEVO): that's their song of the same name (measured: Chad Brock's "Ordinary Life" played for Parson
/// Brown's).
pub fn upload_fits(v: &Yt, artist: &str, title: &str, dur: f64, m: &Match) -> bool {
    if m.other {
        return false;
    }
    if m.named && m.by_artist {
        return true;
    }
    let ch = v.channel.to_lowercase();
    let someone_else = (ch.ends_with(" - topic") || ch.ends_with("vevo")) && !whose(artist).iter().any(|a| plain(&v.channel).contains(a.as_str()));
    !someone_else && (m.named || m.by_artist && !same_script(&v.title, title)) && dur > 0. && (v.dur - dur).abs() <= 2.
}

/// The YouTube uploads of a song, best first — only ones that really are it. YouTube Music's songs first: the label's
/// uploads of the album recordings (YouTube's own search leaves them out). Most songs are there, and then that one
/// search is all (a request a song, not two or three); YouTube's own search only when it hasn't the artist's own upload
/// for sure — searched on till that's found, not just any that's the song (measured: a fan's lyric re-upload played for
/// "Tum Hi Ho" — the plainer search had the artist's Topic).
pub fn find_videos(artist: &str, title: &str, dur: f64, album: &str, lang: &str) -> Result<Vec<Yt>, String> {
    let first = first_artist(artist).trim().to_string();
    // (the version asked for, in the searches too: "Blinding Lights (Remix)" searched as "Blinding Lights" found the original)
    let name = format!("{} {}", clean(title), versions_of(title).join(" ")).trim().to_string();
    let own_names = whose(artist);
    let theirs = |v: &Yt| own_names.iter().any(|a| plain(&v.channel).contains(a.as_str()));
    // (lengths come to the second, and an album upload a moment longer is usually just a beat of silence at its end:
    // within 3 s, the artist's own upload always wins. A "Topic" is the artist's own only under the artist's name — a
    // karaoke label has its Topic too.)
    let official = |v: &Yt| if v.channel.ends_with(" - Topic") && theirs(v) { 0. } else if v.channel.to_lowercase().ends_with("vevo") || theirs(v) { 2.5 } else { 3.5 };
    let sure = |v: &Yt| {
        let m = video_match(v, artist, title, lang);
        m.named && m.by_artist && !m.other
    };
    let own = |v: &Yt| sure(v) && official(v) < 3.;
    let low = album.to_lowercase();
    let album = clean(&album[..album.len() - [" - single", " - ep"].iter().find(|x| low.ends_with(**x)).map_or(0, |x| x.len())]);
    let mut music_err = false;
    let mut found = search::yt_music(format!("{first} {name} {album}").trim()).map(|x| x.0).unwrap_or_else(|_| {
        music_err = true;
        Vec::new()
    });
    let add = |found: &mut Vec<Yt>, more: Vec<Yt>| {
        for v in more {
            if !found.iter().any(|x| x.id == v.id) {
                found.push(v);
            }
        }
    };
    if !found.iter().any(&own) {
        match search::yt_search(&format!("{artist} {name} audio")) {
            Ok(more) => add(&mut found, more),
            // (YouTube Music not answering either, or YouTube limiting the connection: said, not "not found")
            Err(e) if music_err || flow::kind(&e) == "limited" => return Err(e),
            Err(_) => {}
        }
        if !found.iter().any(&own) {
            add(&mut found, search::yt_search(&format!("{first} {name}")).unwrap_or_default());
        }
    }
    // Its name matched, or not: the ones that aren't come after all that are — unless their title is in another script than
    // the song's ("アイドル" for "Idol"), where a name can't be told apart: then the artist's own upload at its very length
    // beats a fan's re-upload that spells it in Latin letters (measured: a fan's lyric video played for YOASOBI's "Idol").
    let score = |v: &Yt| ((v.dur - dur).abs() - 0.5).max(0.) + official(v) + if sure(v) { 0. } else if !same_script(&v.title, title) { 1.5 } else { 50. };
    let mut out: Vec<Yt> = found.into_iter().filter(|v| upload_fits(v, artist, title, dur, &video_match(v, artist, title, lang))).collect();
    out.sort_by(|a, b| score(a).total_cmp(&score(b)));
    Ok(out)
}

// The uploads found for songs, kept on this device too as the page keeps them (its vidKept, `netherflow.vids`: the last
// 3,000 songs, in the order found, three uploads each) — one played again isn't searched for again: a request saved,
// and a quicker start. Uploads that won't play any more: forgotten, found anew; cleared with the history. (main.rs reads
// them in — kept_load — and puts them in the store when they've changed — kept_changed.)
#[derive(Default)]
struct Kept {
    map: HashMap<String, (u64, Vec<Yt>)>,
    n: u64,
    changed: bool,
}

impl Kept {
    fn get(&self, id: &str) -> Option<&Vec<Yt>> {
        self.map.get(id).map(|x| &x.1)
    }
    fn insert(&mut self, id: String, v: Vec<Yt>) {
        self.n += 1;
        self.map.insert(id, (self.n, v));
        // ponytail: the oldest found by a look through all 3,000, once a song is found; an ordered map if it's ever more
        if self.map.len() > 3000 {
            let old = self.map.iter().min_by_key(|x| x.1 .0).map(|x| x.0.clone()).unwrap_or_default();
            self.map.remove(&old);
        }
        self.changed = true;
    }
    fn remove(&mut self, id: &str) {
        self.changed |= self.map.remove(id).is_some();
    }
}

fn kept() -> &'static Mutex<Kept> {
    static K: OnceLock<Mutex<Kept>> = OnceLock::new();
    K.get_or_init(Default::default)
}

/// The uploads kept on this device, read in (the page's shape: [[song id, [{id, dur, title, channel}…]]…], oldest first).
pub fn kept_load(v: &serde_json::Value) {
    let mut k = kept().lock().unwrap();
    for x in v.as_array().into_iter().flatten() {
        let s = |y: &serde_json::Value, f: &str| y[f].as_str().unwrap_or("").to_string();
        let id = x[0].as_str().map_or_else(|| x[0].to_string(), str::to_string);
        let ups: Vec<Yt> = x[1].as_array().into_iter().flatten().map(|y| Yt { id: s(y, "id"), dur: y["dur"].as_f64().unwrap_or(0.), title: s(y, "title"), channel: s(y, "channel"), ..Default::default() }).filter(|y| !y.id.is_empty()).collect();
        if !ups.is_empty() {
            k.insert(id, ups);
        }
    }
    k.changed = false;
}

/// The uploads kept, in the page's shape — when they've changed since last asked (main.rs: into the store).
pub fn kept_changed() -> Option<serde_json::Value> {
    let mut k = kept().lock().unwrap();
    if !std::mem::take(&mut k.changed) {
        return None;
    }
    let mut all: Vec<_> = k.map.iter().collect();
    all.sort_by_key(|x| x.1 .0);
    Some(all.into_iter().map(|(id, (_, v))| serde_json::json!([id, v.iter().take(3).map(|y| serde_json::json!({ "id": y.id, "dur": y.dur, "title": y.title, "channel": y.channel })).collect::<Vec<_>>()])).collect())
}

/// Clear history: the uploads kept go with it (the page's vidKept.clear()).
pub fn kept_clear() {
    let mut k = kept().lock().unwrap();
    k.map.clear();
    k.changed = true;
}

/// A song's uploads, best first. Found on YouTube: that very video. Come across by the search that found the song (its
/// label's upload, at its length): that one. Else looked for — and kept: a replay starts at once.
pub fn videos_for(t: &Track, known: &[Yt]) -> Result<Vec<Yt>, String> {
    if t.id.starts_with("au:") {
        return Err("from Audius".into()); // (an Audius song has its own file: audius.rs)
    }
    if !t.yt.is_empty() {
        return Ok(vec![Yt { id: t.yt.clone(), dur: t.dur, ..Default::default() }]);
    }
    let had = kept().lock().unwrap().get(&t.id).cloned();
    if let Some(v) = had {
        // (kept by an older, looser rule — the best one isn't the song by today's: forgotten, looked for anew)
        if v[0].title.is_empty() || upload_fits(&v[0], &t.artist, &t.title, t.dur, &video_match(&v[0], &t.artist, &t.title, song_lang(t))) {
            return Ok(v);
        }
        kept().lock().unwrap().remove(&t.id);
    }
    if !known.is_empty() {
        return Ok(known.to_vec());
    }
    // (looked for this moment by another thread — the next song found ahead, and that song pressed: its answer, not a
    // second search)
    static LOOKING: OnceLock<flow::Once<Vec<Yt>>> = OnceLock::new();
    LOOKING.get_or_init(Default::default).ask(&t.id, || {
        if let Some(v) = kept().lock().unwrap().get(&t.id) {
            return Ok(v.clone());
        }
        let v = find_videos(&t.artist, &t.title, t.dur, &t.album, song_lang(t))?;
        if !v.is_empty() {
            kept().lock().unwrap().insert(t.id.clone(), v.clone());
        }
        Ok(v)
    })
}

/// A song's uploads as found already, nothing asked (the lyrics part: the one that plays, and its twin's lyrics).
pub fn found(t: &Track, known: &[Yt]) -> Vec<Yt> {
    if !t.yt.is_empty() {
        return vec![Yt { id: t.yt.clone(), dur: t.dur, ..Default::default() }];
    }
    kept().lock().unwrap().get(&t.id).cloned().unwrap_or_else(|| known.to_vec())
}

/// A song's best upload when it's known without asking anything (found on YouTube, looked for this run, or come across
/// by the search that found it): its id.
pub fn known_for(t: &Track, known: &[Yt]) -> Option<String> {
    if !t.yt.is_empty() {
        return Some(t.yt.clone());
    }
    kept().lock().unwrap().get(&t.id).and_then(|v| v.first().map(|v| v.id.clone())).or_else(|| known.first().map(|v| v.id.clone()))
}

/// What to play for a song, found: the address the sound engine opens, and what it is.
#[derive(Clone, Debug)]
pub struct Ready {
    pub url: String,
    /// The upload, when it's the full song (the catalogue's preview has none).
    pub vid: String,
    pub itag: u64,
    pub mime: String,
    pub bitrate: u64,
    pub dur: f64,
    pub loud: f64,
    /// Not the full song: why (said beside "30s preview").
    pub preview: Option<String>,
}

/// Why a song plays as its 30-second preview while YouTube limits this connection: its full song is looked for
/// meanwhile, and played from its start when it comes (ahead.rs: index.html's fullLater).
pub const LATER: &str = "YouTube is limiting your connection: full song to come";

/// What to play for an upload's stream, found: through the app's door, with its video's id — its address found anew if
/// its host stops trusting it part-way, at any quality; the best one's start kept as it plays and played from next time
/// (Instant start: stream.rs).
pub fn ready(door: u16, vid: &str, quality: &str, s: flow::Stream) -> Ready {
    let url = stream::address_for(door, &s.url, &s.mime, vid, quality == "best");
    Ready { url, vid: vid.to_string(), itag: s.itag, mime: s.mime, bitrate: s.bitrate, dur: s.dur, loud: s.loud, preview: None }
}

/// A song's stream: its uploads tried in turn (three at most; the best one refused: once more a moment later before
/// another — a refusal that lasted a second skipped it); none that plays: its 30-second preview, and why. `can`: the
/// kinds of sound this computer plays. Err: nothing playable for this one.
pub fn resolve(t: &Track, known: &[Yt], quality: &str, can: &[&str], door: u16) -> Result<Ready, String> {
    // (everything a picked song asks of YouTube goes ahead of searches: net.rs's guard)
    crate::net::front(|| resolve_now(t, known, quality, can, door))
}

fn resolve_now(t: &Track, known: &[Yt], quality: &str, can: &[&str], door: u16) -> Result<Ready, String> {
    // (a song of Audius's own catalogue: its file, no search for it elsewhere — audius.rs)
    if let Some(r) = crate::audius::ready(door, t) {
        return Ok(r);
    }
    // (the artist's own upload on Audius: known already, or asked at this moment — ahead.rs: index.html's playTrack)
    let au = crate::ahead::audius_now(t);
    let mut why = "not found on YouTube".to_string();
    let vids = videos_for(t, known).unwrap_or_else(|e| {
        why = if flow::kind(&e) == "limited" { "YouTube is limiting your connection".into() } else { e };
        Vec::new()
    });
    // (Audius being asked: waited for only a moment past YouTube's uploads being found, the best one's stream looked
    // for meanwhile; for all of its 2.5 s when there are none)
    let mut warm = None;
    let au = au.unwrap_or_else(|rx| {
        if let Some(v) = vids.first().filter(|_| !crate::net::limited()) {
            let (id, q, can) = (v.id.clone(), quality.to_string(), can.iter().map(|c| c.to_string()).collect::<Vec<_>>());
            warm = Some(std::thread::spawn(move || crate::net::front(|| flow::audio(&id, &q, &can.iter().map(String::as_str).collect::<Vec<_>>()))));
        }
        rx.recv_timeout(std::time::Duration::from_millis(if vids.is_empty() { 3000 } else { 250 })).ok().flatten()
    });
    if let Some(a) = au {
        return Ok(crate::ahead::audius_ready(door, &a));
    }
    for (n, v) in vids.iter().take(3).enumerate() {
        // (the best one's: what was looked for meanwhile)
        let mut got = match warm.take() {
            Some(w) => w.join().unwrap_or_else(|_| Err("unplayable: no answer".into())),
            None => flow::audio(&v.id, quality, can),
        };
        // (an age check stays one: never asked again, never passed)
        if n == 0 && got.as_ref().is_err_and(|e| !matches!(flow::kind(e), "limited" | "network" | "blocked")) {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            got = flow::audio(&v.id, quality, can);
        }
        match got {
            Ok(s) => return Ok(ready(door, &v.id, quality, s)),
            // (YouTube limiting this connection: stop — another would be refused the same way)
            Err(e) if flow::kind(&e) == "limited" => {
                why = "YouTube is limiting your connection".into();
                break;
            }
            Err(_) => why = "couldn't load it".into(),
        }
    }
    // (YouTube limiting this connection: its uploads kept — they're fine, it's the connection — and the preview now, the
    // full song when it comes)
    let limited = why == "YouTube is limiting your connection";
    if !vids.is_empty() && !limited {
        kept().lock().unwrap().remove(&t.id); // (none of them played: looked for afresh next time)
    }
    if t.preview.is_empty() {
        return Err(why);
    }
    let why = if limited { LATER.to_string() } else { why };
    Ok(Ready { url: stream::address(door, &t.preview, "audio/mp4"), vid: String::new(), itag: 0, mime: "audio/mp4".into(), bitrate: 0, dur: 30., loud: 0., preview: Some(why) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(title: &str, channel: &str, dur: f64) -> Yt {
        Yt { id: "x".into(), title: title.into(), channel: channel.into(), dur, ..Default::default() }
    }

    #[test]
    fn only_an_upload_that_is_the_song_fits() {
        let fits = |v: &Yt, artist: &str, title: &str, dur: f64, lang: &str| upload_fits(v, artist, title, dur, &video_match(v, artist, title, lang));
        // its name and its artist: whatever its length
        assert!(fits(&up("Tum Hi Ho", "Arijit Singh - Topic", 262.), "Arijit Singh", "Tum Hi Ho (From \"Aashiqui 2\")", 261., ""));
        assert!(fits(&up("Arijit Singh - Tum Hi Ho (Official Video)", "T-Series", 290.), "Arijit Singh", "Tum Hi Ho", 261., ""));
        // (a film song: the film's name stands for the artist's)
        assert!(fits(&up("Tum Hi Ho | Aashiqui 2 | Full Song", "T-Series", 262.), "Mithoon", "Tum Hi Ho (From \"Aashiqui 2\")", 261., ""));
        // another version of it, said by the upload and not by the song
        for other in ["Tum Hi Ho (Slowed + Reverb) Arijit Singh", "Arijit Singh - Tum Hi Ho Karaoke", "Tum Hi Ho cover by someone, Arijit Singh", "Tum Hi Ho - in the style of Arijit Singh"] {
            assert!(!fits(&up(other, "Somebody", 261.), "Arijit Singh", "Tum Hi Ho", 261., ""), "{other}");
        }
        // the version asked for: only an upload that says it
        assert!(!fits(&up("The Weeknd - Blinding Lights", "TheWeekndVEVO", 200.), "The Weeknd", "Blinding Lights (Remix)", 200., ""));
        assert!(fits(&up("The Weeknd - Blinding Lights (Remix)", "TheWeekndVEVO", 200.), "The Weeknd", "Blinding Lights (Remix)", 200., ""));
        assert_eq!((versions_of("Dynamite (Live)"), versions_of("Live Forever")), (vec!["live".to_string()], vec![]));
        // by its name alone: only at the recording's very length, and never another artist's own upload
        assert!(fits(&up("Ordinary Life", "Lyrics Channel", 201.), "Parson Brown", "Ordinary Life", 200., ""));
        assert!(!fits(&up("Ordinary Life", "Lyrics Channel", 215.), "Parson Brown", "Ordinary Life", 200., ""));
        assert!(!fits(&up("Ordinary Life", "Chad Brock - Topic", 200.), "Parson Brown", "Ordinary Life", 200., ""));
        // another language's version of a film song
        assert!(!fits(&up("Srivalli (Tamil) | Pushpa | Sid Sriram", "Aditya Music", 224.), "Sid Sriram", "Srivalli (Telugu)", 224., "te"));
        assert!(fits(&up("Srivalli (Telugu) | Pushpa | Sid Sriram", "Aditya Music", 224.), "Sid Sriram", "Srivalli (Telugu)", 224., "te"));
        // titled in another script: its artist at its very length
        assert!(fits(&up("アイドル", "YOASOBI - Topic", 213.), "YOASOBI", "Idol", 213., ""));
        assert!(!fits(&up("アイドル 歌ってみた YOASOBI", "A Singer", 213.), "YOASOBI", "Idol", 213., ""));
        // the language a song's names say
        let t = |title: &str, album: &str, genre: &str| Track { title: title.into(), album: album.into(), genre: genre.into(), ..Default::default() };
        assert_eq!((song_lang(&t("नया गीत", "", "")), song_lang(&t("Srivalli (Telugu)", "", "")), song_lang(&t("Kesariya", "Brahmastra", "Bollywood")), song_lang(&t("アイドル", "", "")), song_lang(&t("Yellow", "Parachutes", "Alternative"))), ("hi", "te", "hi", "ja", ""));
        assert_eq!(film_of("Tum Hi Ho (From \"Aashiqui 2\")"), "Aashiqui 2");
    }

    #[test]
    fn the_uploads_kept_are_the_last_3000_songs_found() {
        let mut k = Kept::default();
        for i in 0..3001 {
            k.insert(i.to_string(), vec![up("Song", "Artist - Topic", 200.)]);
        }
        k.insert("1".into(), vec![up("Song", "Artist - Topic", 200.)]); // (found again: the newest now)
        k.insert("3001".into(), vec![up("Song", "Artist - Topic", 200.)]);
        assert_eq!(k.map.len(), 3000);
        assert!(k.get("0").is_none() && k.get("2").is_none() && k.get("1").is_some() && k.get("3").is_some());
    }
}
