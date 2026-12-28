// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Which upload on YouTube is the song (the page's videoMatch, uploadFits, findVideos and videosFor, as they are there),
// and what to play for it. Only uploads that really are the song — its name and its artist; or, failing any such, one
// of the two at the recording's very length — so a song never plays some other video. Best first: the recording's own
// length (lyrics are timed to the album recording: a music video with an intro loses), then the artist's own upload
// (their "Topic", their channel, VEVO) before anyone's copy. The first ones won't open: looked for further, once. None
// that plays: said so. Never a clip of it in its place (the user's word, 28 Dec: "the music is important").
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
    tag_langs(s).first().copied().unwrap_or("")
}
// (every one it names)
fn tag_langs(s: &str) -> Vec<&'static str> {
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
    tags.iter().filter(|t| t.1).map(|t| t.0).collect()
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
    let want = words(&name_of(title));
    let mine: HashSet<String> = words(title).into_iter().collect();
    let said = words(&v.title);
    let missing = want.iter().filter(|w| !have.contains(w.as_str())).count();
    let hay = both.join("");
    let mut artists = artists_of(artist, true);
    artists.push(film_of(title));
    // (a language it names: the song's, or one the song's own name doesn't have — "Arabic Kuthu", a Tamil song)
    let own = tag_langs(title);
    let said_lang = tag_langs(&v.title).into_iter().find(|l| same_lang(l, lang) || !own.contains(l)).unwrap_or("");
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
/// Brown's). Its artist's own, its name spelt another way: a few seconds off all the same (measured, 28 Dec: Amr Diab's
/// "Tamally Maak", 3 s longer than Apple's "Tamly Maak", was "not found"). Never one whose length says it isn't.
pub fn upload_fits(v: &Yt, artist: &str, title: &str, dur: f64, m: &Match) -> bool {
    if m.other || wrong_length(v.dur, dur) {
        return false;
    }
    if m.named && m.by_artist {
        return true;
    }
    let ch = v.channel.to_lowercase();
    let theirs = whose(artist).iter().any(|a| plain(&v.channel).contains(a.as_str()));
    let label = ch.ends_with(" - topic") || ch.ends_with("vevo");
    let (off, same) = ((v.dur - dur).abs(), same_script(&v.title, title));
    dur > 0. && (theirs || !label) && (off <= 2. && (m.named || m.by_artist && (!same || alike(&v.title, title))) || off <= 5. && theirs && same && alike(&v.title, title))
}

// a length that says it isn't the song: under half of the recording's (a teaser, a Short of it), or an hour's loop, a mix
// or a whole album it's on (measured, 28 Dec: a 66-minute mix played for a two-minute song). One not known says nothing
pub fn wrong_length(got: f64, dur: f64) -> bool {
    dur >= 20. && got > 0. && (got * 2. < dur || got > dur * 3. + 60.)
}

// a name spelt another way ("Kesaria" for "Kesariya", "Pt. 2" for "Part II"): two thirds of their pairs of letters the
// same, and no other number in them ("Part 1" isn't "Part 2")
fn alike(a: &str, b: &str) -> bool {
    const ROMAN: [&str; 12] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii"];
    let number = |w: String| if w.chars().all(|c| c.is_ascii_digit()) { Some(w) } else { ROMAN.iter().position(|r| *r == w).map(|n| (n + 1).to_string()) };
    let numbers = |s: &str| words(&name_of(s)).into_iter().filter_map(number).collect::<Vec<_>>();
    let (n, m) = (numbers(a), numbers(b));
    if !n.is_empty() && !m.is_empty() && n != m {
        return false;
    }
    let pairs = |s: &str| plain(&name_of(s)).chars().collect::<Vec<_>>().windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>();
    let (a, mut b) = (pairs(a), pairs(b));
    let all = a.len() + b.len();
    let same = a.iter().filter(|p| b.iter().position(|q| q == *p).map(|i| b.swap_remove(i)).is_some()).count();
    all > 0 && 3 * same >= all
}

// a song's name without its extras: clean()'s, and without the guests some services write in it bare ("Song feat. Someone")
fn name_of(title: &str) -> String {
    let t = clean(title);
    let low = t.to_ascii_lowercase(); // (the same bytes: its places are the name's own)
    let cut = [" feat. ", " feat ", " ft. ", " ft ", " featuring "].iter().filter_map(|s| low.find(s)).min().unwrap_or(t.len());
    t[..cut].trim().to_string()
}

/// The YouTube uploads of a song, best first — only ones that really are it. YouTube Music's songs first: the label's
/// uploads of the album recordings (YouTube's own search leaves them out). Most songs are there, and then that one
/// search is all (a request a song, not two or three); YouTube's own search only when it hasn't the artist's own upload
/// for sure — searched on till that's found, not just any that's the song (measured: a fan's lyric re-upload played for
/// "Tum Hi Ho" — the plainer search had the artist's Topic) —; nothing that's the song in any of the three: YouTube Music
/// twice more, without its album and by its names as written. `but`: those that wouldn't open: without them, and any more
/// of their channels' last (a children's channel's are all refused alike). With them: whether every search answered. No
/// answer from one, and none found by the others: that's the error — never "not found".
fn find_videos(t: &Track, but: &[Yt]) -> Result<(Vec<Yt>, bool), String> {
    let (artist, title, dur, album, lang) = (t.artist.as_str(), t.title.as_str(), t.dur, t.album.as_str(), song_lang(t));
    let first = first_artist(artist).trim().to_string();
    // (the version asked for, in the searches too: "Blinding Lights (Remix)" searched as "Blinding Lights" found the original)
    let name = format!("{} {}", name_of(title), versions_of(title).join(" ")).trim().to_string();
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
    let refused = |v: &Yt| but.iter().any(|b| b.channel == v.channel);
    let fits = |v: &Yt| !but.iter().any(|b| b.id == v.id) && upload_fits(v, artist, title, dur, &video_match(v, artist, title, lang));
    let own = |v: &Yt| sure(v) && official(v) < 3. && fits(v) && !refused(v);
    let low = album.to_lowercase();
    let album = clean(&album[..album.len() - [" - single", " - ep"].iter().find(|x| low.ends_with(**x)).map_or(0, |x| x.len())]);
    let music = |q: String| search::yt_music(q.trim()).map(|x| x.0);
    let looks: [&dyn Fn() -> Result<Vec<Yt>, String>; 5] = [
        &|| music(format!("{first} {name} {album}")),
        &|| search::yt_search(&format!("{artist} {name} audio")),
        &|| search::yt_search(&format!("{first} {name}")),
        &|| music(format!("{name} {first}")),
        &|| music(format!("{title} {artist}")),
    ];
    let (mut found, mut err) = (Vec::<Yt>::new(), None);
    for (n, look) in looks.iter().enumerate() {
        if found.iter().any(&own) || n > 2 && found.iter().any(|v| fits(v) && !refused(v)) {
            break;
        }
        match look() {
            Ok(more) => {
                for v in more {
                    if !found.iter().any(|x| x.id == v.id) {
                        found.push(v);
                    }
                }
            }
            // (YouTube limiting the connection: the others would be refused the same way)
            Err(e) if flow::kind(&e) == "limited" => {
                err = Some(e);
                break;
            }
            // (no answer: waited for, said before an answer that made no sense — that's no reason to wait: main.rs)
            Err(e) if flow::kind(&e) == "shape" => {
                err.get_or_insert(e);
            }
            Err(e) => err = Some(format!("network: {e}")),
        }
    }
    // Its name matched, or not: the ones that aren't come after all that are — unless their title is in another script than
    // the song's ("アイドル" for "Idol"), where a name can't be told apart: then the artist's own upload at its very length
    // beats a fan's re-upload that spells it in Latin letters (measured: a fan's lyric video played for YOASOBI's "Idol").
    // (A song whose own length isn't known — a typed list's —: as the searches had them, one as long as songs are first,
    // never the shortest there is.)
    let off = |v: &Yt| if dur > 0. { ((v.dur - dur).abs() - 0.5).max(0.) } else if (60. ..=900.).contains(&v.dur) { 0. } else { 600. };
    let score = |v: &Yt| off(v) + official(v) + if sure(v) { 0. } else if !same_script(&v.title, title) { 1.5 } else { 50. } + if refused(v) { 1000. } else { 0. };
    let mut out: Vec<Yt> = found.into_iter().filter(&fits).collect();
    out.sort_by(|a, b| score(a).total_cmp(&score(b)));
    match err {
        Some(e) if out.is_empty() => Err(e),
        e => Ok((out, e.is_none())),
    }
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
    /// The songs looked for before anyone pressed them (ahead.rs: warm): what's found is this run's only, till they are.
    rested: HashSet<String>,
}

impl Kept {
    fn get(&self, id: &str) -> Option<&Vec<Yt>> {
        self.map.get(id).map(|x| &x.1)
    }
    fn insert(&mut self, id: String, v: Vec<Yt>) {
        self.n += 1;
        self.changed |= !self.rested.contains(&id);
        self.map.insert(id, (self.n, v));
        // ponytail: the oldest found by a look through all 3,000, once a song is found; an ordered map if it's ever more
        if self.map.len() > 3000 {
            let old = self.map.iter().min_by_key(|x| x.1 .0).map(|x| x.0.clone()).unwrap_or_default();
            self.map.remove(&old);
        }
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
    let mut all: Vec<_> = k.map.iter().filter(|x| !k.rested.contains(x.0)).collect();
    all.sort_by_key(|x| x.1 .0);
    Some(all.into_iter().map(|(id, (_, v))| serde_json::json!([id, v.iter().take(3).map(|y| serde_json::json!({ "id": y.id, "dur": y.dur, "title": y.title, "channel": y.channel })).collect::<Vec<_>>()])).collect())
}

/// Clear history: the uploads kept go with it (the page's vidKept.clear()).
pub fn kept_clear() {
    let mut k = kept().lock().unwrap();
    k.map.clear();
    k.changed = true;
}

/// A song about to be looked for though nobody pressed it — rested on, a search's first —: what's found isn't kept on
/// this device (Legal's, 27 Dec) … till it's pressed: played, liked, put in a list or saved.
pub fn rested(id: &str) {
    let mut k = kept().lock().unwrap();
    if k.get(id).is_none() {
        k.rested.insert(id.to_string());
    }
}
pub fn pressed(id: &str) {
    let mut k = kept().lock().unwrap();
    k.changed |= k.rested.remove(id);
}

// a song's uploads kept here, those that are it — none once the best of them isn't by today's rule (1.6.7 and before took one
// of any length: an hour's mix, a half-minute piece): it's looked for anew. A song asked for by its id alone: as they are
fn kept_for(t: &Track) -> Option<Vec<Yt>> {
    let v = kept().lock().unwrap().get(&t.id)?.clone();
    let is = |v: &Yt| t.title.is_empty() || if v.title.is_empty() { !wrong_length(v.dur, t.dur) } else { upload_fits(v, &t.artist, &t.title, t.dur, &video_match(v, &t.artist, &t.title, song_lang(t))) };
    v.first().is_some_and(is).then(|| v.into_iter().filter(is).collect())
}

/// A song's upload found another way (bridge.rs: an imported song's YouTube Music entry), kept as those looked for.
pub fn keep(id: &str, v: Yt) {
    kept().lock().unwrap().insert(id.to_string(), vec![v]);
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
    if !crate::net::unwaited() {
        pressed(&t.id);
    }
    if let Some(v) = kept_for(t) {
        return Ok(v);
    }
    kept().lock().unwrap().remove(&t.id); // (one it had isn't the song: forgotten)
    if !known.is_empty() {
        return Ok(known.to_vec());
    }
    // (looked for this moment by another thread — the next song found ahead, and that song pressed: its answer, not a
    // second search)
    static LOOKING: OnceLock<flow::Once<Vec<Yt>>> = OnceLock::new();
    LOOKING.get_or_init(Default::default).ask(&t.id, || {
        if let Some(v) = kept_for(t) {
            return Ok(v);
        }
        // (one of the searches didn't answer: what the others found plays now, and is looked for whole next time)
        let (v, whole) = find_videos(t, &[])?;
        if whole && !v.is_empty() {
            kept().lock().unwrap().insert(t.id.clone(), v.clone());
        }
        Ok(v)
    })
}

/// Another look for a song whose uploads found first wouldn't open (`tried`: gone, closed to this country, kept for
/// children or for members…): the ones found for it by such a look before, else wider.
pub(crate) fn others(t: &Track, tried: &[Yt]) -> Result<Vec<Yt>, String> {
    if t.title.is_empty() {
        return Ok(Vec::new()); // (one very upload, its name not known)
    }
    // (a list's own upload: kept has only what was found in its place)
    if let Some(v) = kept_for(t).filter(|v| !t.yt.is_empty() && !v.iter().any(|v| tried.iter().any(|x| x.id == v.id))) {
        return Ok(v);
    }
    find_videos(t, tried).map(|x| x.0)
}

/// A song's uploads as found already, nothing asked (the lyrics part: the one that plays, and its twin's lyrics).
pub fn found(t: &Track, known: &[Yt]) -> Vec<Yt> {
    if !t.yt.is_empty() {
        return vec![Yt { id: t.yt.clone(), dur: t.dur, ..Default::default() }];
    }
    kept_for(t).unwrap_or_else(|| known.to_vec())
}

/// A song's best upload when it's known without asking anything (found on YouTube, looked for this run, or come across
/// by the search that found it): its id. Asked for each row drawn, so by its length alone: what plays is found()'s.
pub fn known_for(t: &Track, known: &[Yt]) -> Option<String> {
    if !t.yt.is_empty() {
        return Some(t.yt.clone());
    }
    kept().lock().unwrap().get(&t.id).and_then(|v| v.first()).filter(|v| !wrong_length(v.dur, t.dur)).or(known.first()).map(|v| v.id.clone())
}

/// What to play for a song, found: the address the sound engine opens, and what it is.
#[derive(Clone, Debug)]
pub struct Ready {
    pub url: String,
    /// The upload, when it's one of YouTube's (Audius's, an episode, a station have none).
    pub vid: String,
    pub itag: u64,
    pub mime: String,
    pub bitrate: u64,
    pub dur: f64,
    pub loud: f64,
}

/// Why a song has nothing to play while YouTube refuses this connection: it isn't the song, so it's kept and tried again
/// (main.rs: song_failed) — none skipped.
pub const REFUSED: &str = "YouTube is limiting your connection";

/// Why, when it isn't on YouTube: every search answered, and none of what they found is the song.
pub const NONE: &str = "not found on YouTube";

/// Why a song has nothing to play this moment, when that's the connection and not the song (no answer, a line that broke
/// off): kept and tried again too, none skipped.
pub fn no_answer(why: &str) -> bool {
    flow::kind(why) == "network"
}

/// What to play for an upload's stream, found: through the app's door, with its video's id — its address found anew if
/// its host stops trusting it part-way, at any quality; the best one's start kept as it plays and played from next time
/// (Instant start: stream.rs).
pub fn ready(door: u16, vid: &str, quality: &str, s: flow::Stream) -> Ready {
    let url = stream::address_for(door, &s.url, &s.mime, vid, quality == "best");
    Ready { url, vid: vid.to_string(), itag: s.itag, mime: s.mime, bitrate: s.bitrate, dur: s.dur, loud: s.loud }
}

/// A song's stream, the whole of it: its uploads tried in turn (three at most; the best one refused: once more a moment
/// later before another — a refusal that lasted a second skipped it); none that opens: looked for further, and four more.
/// `can`: the kinds of sound this computer plays. `wanted`: it's still the song to play here, so its first bytes are asked
/// for the moment it's found (not one passed over since, nor one for a TV). Err: nothing to play — REFUSED or no_answer()
/// when it's the connection, not the song.
pub fn resolve(t: &Track, known: &[Yt], quality: &str, can: &[&str], door: u16, wanted: &dyn Fn() -> bool) -> Result<Ready, String> {
    // (everything a picked song asks of YouTube goes ahead of searches: net.rs's guard)
    crate::net::front(|| resolve_now(t, known, quality, can, door, wanted))
}

fn resolve_now(t: &Track, known: &[Yt], quality: &str, can: &[&str], door: u16, wanted: &dyn Fn() -> bool) -> Result<Ready, String> {
    // (a song of Audius's own catalogue: its file, no search for it elsewhere — audius.rs)
    if let Some(r) = crate::audius::ready(door, t) {
        return Ok(r);
    }
    // (the artist's own upload on Audius: known already, or asked at this moment — ahead.rs: index.html's playTrack)
    let au = crate::ahead::audius_now(t);
    let refused = |e: String| if flow::kind(&e) == "limited" { REFUSED.to_string() } else { e };
    let found = videos_for(t, known);
    let none = found.as_ref().map_or(true, |v| v.is_empty());
    // (Audius being asked: its answer taken if it's in by the time the best upload's stream is found — its search takes
    // over a second, 27 Dec: a song's first play is from YouTube, at once, and from there next time —; waited for, all of
    // its 2.5 s, when there are no uploads)
    let mut warm = None;
    let au = au.unwrap_or_else(|rx| {
        if none || crate::net::limited_playing() {
            return rx.recv_timeout(std::time::Duration::from_millis(if none { 3000 } else { 250 })).ok().flatten();
        }
        warm = found.as_ref().ok().map(|v| flow::audio(&v[0].id, quality, can));
        rx.try_recv().ok().flatten()
    });
    if let Some(a) = au {
        return Ok(crate::ahead::audius_ready(door, &a));
    }
    let (mut vids, mut tried) = (found.map_err(refused)?, Vec::<Yt>::new());
    for (look, most) in [3, 4].into_iter().enumerate() {
        // (none of them opened — or a list's very own upload is gone, or closed to this country —: other uploads of it)
        if look > 0 && !tried.is_empty() {
            vids = others(t, &tried).map_err(refused)?;
        }
        for v in vids.drain(..).take(most).collect::<Vec<_>>() {
            // (the best one's: what was looked for meanwhile)
            let mut got = warm.take().unwrap_or_else(|| flow::audio(&v.id, quality, can));
            // (an age check stays one: never asked again, never passed; nor one said to be gone before its press and at it)
            if tried.is_empty() && got.as_ref().is_err_and(|e| !matches!(flow::kind(e), "limited" | "network" | "blocked")) && !flow::settled(&v.id) {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                got = flow::audio(&v.id, quality, can);
            }
            match got {
                Ok(s) => {
                    if wanted() {
                        crate::stream::warm(&v.id, &s.url, 0., quality == "best"); // (its first bytes asked for now, not once the engine's asking)
                    }
                    if look > 0 {
                        kept().lock().unwrap().insert(t.id.clone(), vec![v.clone()]); // (it, at once, next time)
                    }
                    return Ok(ready(door, &v.id, quality, s));
                }
                // (YouTube limiting this connection, or no answer: another would go the same way — it isn't the song)
                Err(e) if matches!(flow::kind(&e), "limited" | "network") => return Err(refused(e)),
                Err(_) => tried.push(v),
            }
        }
    }
    if tried.is_empty() {
        return Err(NONE.into());
    }
    kept().lock().unwrap().remove(&t.id); // (none of them played: looked for afresh next time)
    Err("couldn't load it".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(title: &str, channel: &str, dur: f64) -> Yt {
        Yt { id: "x".into(), title: title.into(), channel: channel.into(), dur, ..Default::default() }
    }

    // uploads an older version kept, of any length: the mix, or the half-minute piece, never plays as the song again —
    // wherever they're read —, nor any but those that are it
    #[test]
    fn a_wrong_upload_kept_before_is_never_played() {
        let t = |id: &str| Track { id: id.into(), title: "Tum Hi Ho".into(), artist: "Arijit Singh".into(), dur: 261., ..Default::default() };
        let (own, mix, bit) = (up("Tum Hi Ho", "Arijit Singh - Topic", 262.), up("Arijit Singh Tum Hi Ho", "Mixes", 3948.), up("Tum Hi Ho", "Arijit Singh - Topic", 29.));
        let named = |id: &str, v: &Yt| Yt { id: id.into(), ..v.clone() };
        for (id, wrong) in [("kept-mix", &mix), ("kept-bit", &bit)] {
            kept().lock().unwrap().insert(id.into(), vec![named("wrong", wrong), named("own", &own)]);
            assert_eq!((kept_for(&t(id)).is_none(), known_for(&t(id), &[]), found(&t(id), &[]).len()), (true, None, 0), "{id}");
            let after = format!("{id}-after");
            kept().lock().unwrap().insert(after.clone(), vec![named("own", &own), named("wrong", wrong), named("own2", &own)]);
            assert_eq!(videos_for(&t(&after), &[]).unwrap().iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["own", "own2"], "{id}");
            // (a list's own upload that's gone: what's found in its place, the same)
            let gone = Track { yt: "gone0000001".into(), ..t(&after) };
            assert_eq!(others(&gone, &[named("gone0000001", &own)]).unwrap().len(), 2, "{id}");
        }
        // (asked for by its id alone: as it's kept)
        assert_eq!(known_for(&Track { id: "kept-mix".into(), ..Default::default() }, &[]).as_deref(), Some("wrong"));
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
        // (a language's name in the song's own: a Tamil song called "Arabic Kuthu" — but not its Telugu or English version)
        let (anirudh, arabic) = ("Anirudh Ravichander & Jonita Gandhi", "Arabic Kuthu (From \"Beast\")");
        assert!(fits(&up("Arabic Kuthu - Halamithi Habibo (From \"Beast\")", "Anirudh Ravichander - Topic", 280.), anirudh, arabic, 280., "ta"));
        assert!(!fits(&up("Arabic Kuthu (Telugu) (From \"Beast\")", "Anirudh Ravichander - Topic", 280.), anirudh, arabic, 280., "ta"));
        assert!(!fits(&up("Arabic Kuthu (English Version) (From \"Beast\")", "Anirudh Ravichander - Topic", 280.), anirudh, arabic, 280., "ta"));
        // its name spelt another way, its guests written in it bare: its artist's, at its very length
        assert!(fits(&up("Kesaria", "Arijit Singh - Topic", 268.), "Arijit Singh", "Kesariya", 268., ""));
        assert!(!fits(&up("Kesaria", "Arijit Singh - Topic", 240.), "Arijit Singh", "Kesariya", 268., ""));
        assert!(!fits(&up("Channa Mereya", "Arijit Singh - Topic", 268.), "Arijit Singh", "Kesariya", 268., ""));
        assert!(fits(&up("Stereo Love", "Edward Maya - Topic", 184.), "Edward Maya", "Stereo Love feat. Vika Jigulina", 190., ""));
        // …or, on its artist's own channel, a few seconds off it — another number in it is another song
        assert!(fits(&up("Tamally Maak", "Amr Diab - Topic", 272.), "Amr Diab", "Tamly Maak", 269., ""));
        assert!(!fits(&up("Tamally Maak", "Best Cover - Topic", 269.), "Amr Diab", "Tamly Maak", 269., ""));
        assert!(!fits(&up("Alby Ekhtarak", "Amr Diab - Topic", 270.), "Amr Diab", "Tamly Maak", 269., ""));
        assert!(!fits(&up("Interlude Two, Pt. 1", "Somebody - Topic", 91.), "Somebody", "Interlude Tvo, Pt. 2", 90., ""));
        assert!(fits(&up("Interlude, Pt. II", "Somebody - Topic", 90.), "Somebody", "Interlude, Pt. 2", 90., ""));
        assert!(!fits(&up("Interlude, Pt. II", "Somebody - Topic", 90.), "Somebody", "Interlude, Pt. 3", 90., ""));
        // a length that says it isn't the song: a teaser of it, a mix an hour long — never played as it
        assert!(!fits(&up("Arijit Singh - Tum Hi Ho", "T-Series", 29.), "Arijit Singh", "Tum Hi Ho", 261., ""));
        assert!(!fits(&up("cozy winter music, lofi beats to study / relax to", "Lofi Girl", 3948.), "Lofi Sleep Chill & Study", "Lofi Beats", 120., ""));
        assert!(fits(&up("Michael Jackson - Thriller (Official Video)", "michaeljacksonVEVO", 823.), "Michael Jackson", "Thriller", 358., ""));
        assert!(fits(&up("Arijit Singh - Tum Hi Ho", "T-Series", 29.), "Arijit Singh", "Tum Hi Ho", 0., ""), "a length not known says nothing");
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

    // (by hand, on the real internet: a list's songs — name, artist, album, seconds, genre, by tabs —, each looked for as a
    // press does; one with nothing to play is listed with all its searches had)
    #[test]
    #[ignore = "NETHERFLOW_FIND=<list.tsv>"]
    fn the_songs_of_a_list_play() {
        let tsv = std::fs::read_to_string(std::env::var("NETHERFLOW_FIND").unwrap()).unwrap();
        let list: Vec<Track> = (tsv.lines().map(|l| l.split('\t').collect::<Vec<_>>()).enumerate())
            .map(|(i, c)| Track { id: format!("find:{i}"), title: c[0].into(), artist: c[1].into(), album: c[2].into(), dur: c[3].parse().unwrap_or(0.), genre: c[4].into(), ..Default::default() })
            .collect();
        let (at, none) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
        let line = |v: &Yt| format!("{} | {} | {:.0} s", v.title, v.channel, v.dur);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    while let Some(t) = list.get(at.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let r = resolve(t, &[], "best", &["opus", "mp4a"], 1, &|| false);
                        let had = kept().lock().unwrap().get(&t.id).cloned().unwrap_or_default();
                        let mut said = format!("{} | {} | {:.0} s\n", t.title, t.artist, t.dur);
                        match &r {
                            Ok(r) => said += &format!("    plays {}\n", had.iter().find(|v| v.id == r.vid).map_or(format!("{} {}", r.vid, r.url), line)),
                            Err(why) => {
                                none.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                said += &format!("    NOTHING: {why}\n");
                                let (first, name) = (first_artist(&t.artist).trim().to_string(), format!("{} {}", name_of(&t.title), versions_of(&t.title).join(" ")).trim().to_string());
                                let all = [search::yt_music(format!("{first} {name} {}", clean(&t.album)).trim()).map(|x| x.0), search::yt_search(&format!("{} {name} audio", t.artist)), search::yt_search(&format!("{first} {name}"))];
                                let (mut seen, mut opened) = (HashSet::new(), 0);
                                for v in all.into_iter().flatten().flatten().filter(|v| seen.insert(v.id.clone())) {
                                    let m = video_match(&v, &t.artist, &t.title, song_lang(t));
                                    let fits = upload_fits(&v, &t.artist, &t.title, t.dur, &m);
                                    // (the first six that fit: whether each opens, or why not)
                                    let how = if fits && opened < 6 { opened += 1; flow::audio(&v.id, "best", &["opus", "mp4a"]).map_or_else(|e| e, |s| format!("opens, {:.0} s", s.dur)) } else { String::new() };
                                    said += &format!("      {} named {} by {} other {} | {} | {} | {how}\n", if fits { "fits" } else { "    " }, m.named as u8, m.by_artist as u8, m.other as u8, v.id, line(&v));
                                }
                            }
                        }
                        print!("{said}");
                    }
                });
            }
        });
        println!("{} of {} songs have nothing to play", none.into_inner(), list.len());
    }

    // a song only rested on: what was found for it isn't written to the device, till it's pressed
    #[test]
    fn what_a_rest_found_isnt_kept() {
        let ids = || kept_changed().unwrap_or_default().as_array().into_iter().flatten().map(|x| x[0].as_str().unwrap().to_string()).filter(|x| x.starts_with("rest:")).collect::<Vec<_>>();
        rested("rest:1");
        keep("rest:1", up("Song", "Artist - Topic", 200.));
        keep("rest:2", up("Song", "Artist - Topic", 200.));
        assert_eq!(ids(), ["rest:2"]);
        pressed("rest:1");
        assert_eq!(ids(), ["rest:1", "rest:2"]);
        rested("rest:1"); // (kept already: it stays)
        keep("rest:2", up("Song", "Artist - Topic", 200.));
        assert_eq!(ids(), ["rest:1", "rest:2"]);
    }
}
