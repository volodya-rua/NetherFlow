// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Search, as the app's page does it (index.html's runSearch and lib.js, rule for rule): Apple's catalogue for songs,
// artists and albums (its public search, no key), YouTube Music's songs (the labels' own uploads; its search forgives
// typos and says what it searched instead), and YouTube's own when those have little. Originals before remixes, covers
// and live takes; the same recording listed once; the artist typed by name shown with all their songs.
// Everything here runs on a thread of the asker's: `run` hands its results over as they come (Apple's songs first).
use crate::model::Track;
use crate::net;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{mpsc, Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

// ---------- the words of a name ----------

// a text with its letters' marks apart from them ("é" → "e" + a mark): Windows' own
#[cfg(windows)]
fn nfkd(s: &str) -> String {
    use windows::Win32::Globalization::{NormalizationKD, NormalizeString};
    let w: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let n = NormalizeString(NormalizationKD, &w, None);
        if n <= 0 {
            return s.to_string();
        }
        let mut out = vec![0u16; n as usize];
        let n = NormalizeString(NormalizationKD, &w, Some(&mut out));
        if n <= 0 {
            return s.to_string();
        }
        String::from_utf16_lossy(&out[..n as usize])
    }
}
// (Linux and Android: ICU's own table, already in the build under url)
#[cfg(any(target_os = "linux", target_os = "android"))]
fn nfkd(s: &str) -> String {
    icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd().normalize(s).into_owned()
}
// ponytail: elsewhere the letters stay as they're written ("é" isn't found by "e")
#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
fn nfkd(s: &str) -> String {
    s.to_string()
}

/// A text's words: small letters, marks dropped, everything that isn't a letter or a digit a gap.
pub fn words(s: &str) -> Vec<String> {
    let low = s.to_lowercase();
    let flat = if low.is_ascii() { low } else { nfkd(&low) };
    flat.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}
pub fn flat(s: &str) -> String {
    words(s).join(" ")
}
pub fn same_words(a: &str, b: &str) -> bool {
    flat(a) == flat(b)
}
pub fn contains(big: &str, small: &str) -> bool {
    let w = words(big);
    words(small).iter().all(|x| w.contains(x))
}

/// A song's name without its extras: "(…)" and "[…]" gone, and everything from " - " on.
pub fn clean(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '(' || c[i] == '[' {
            if let Some(j) = c[i + 1..].iter().position(|x| *x == ')' || *x == ']') {
                while out.ends_with(char::is_whitespace) {
                    out.pop();
                }
                i += j + 2;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    let c: Vec<char> = out.chars().collect();
    let cut = (1..c.len().saturating_sub(1)).find(|&k| c[k] == '-' && c[k - 1].is_whitespace() && c[k + 1].is_whitespace()).map(|k| {
        let mut a = k;
        while a > 0 && c[a - 1].is_whitespace() {
            a -= 1;
        }
        a
    });
    c[..cut.unwrap_or(c.len())].iter().collect::<String>().trim().to_string()
}

fn wordy(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
// where `phrase` stands as whole words in `text` (both in small letters)
fn find_word(text: &str, phrase: &str) -> Option<usize> {
    let mut at = 0;
    while let Some(i) = text[at..].find(phrase) {
        let (s, e) = (at + i, at + i + phrase.len());
        if !text[..s].chars().next_back().is_some_and(wordy) && !text[e..].chars().next().is_some_and(wordy) {
            return Some(s);
        }
        at = s + phrase.chars().next().map_or(1, char::len_utf8);
    }
    None
}
pub fn has_word(text: &str, phrase: &str) -> bool {
    find_word(text, phrase).is_some()
}

/// The artists a credit names ("A, B & C feat. D"): `more` also splits at "ft." and "and".
pub fn artists_of(s: &str, more: bool) -> Vec<String> {
    let low = s.to_ascii_lowercase(); // (the same bytes: its places are the name's own)
    let mut seps = vec![",", "&", " feat. ", " feat ", " x "];
    if more {
        seps.extend([" ft. ", " ft ", " and "]);
    }
    let (mut out, mut from, mut i) = (Vec::new(), 0, 0);
    while i < low.len() {
        match seps.iter().find(|x| low[i..].starts_with(**x)) {
            Some(x) => {
                out.push(s[from..i].to_string());
                i += x.len();
                from = i;
            }
            None => i += low[i..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out.push(s[from..].to_string());
    out
}
pub fn first_artist(s: &str) -> String {
    artists_of(s, false).remove(0)
}

// Remixes, covers, live takes, sped-up and slowed edits, karaoke…: listed after the original recordings. Only the name's
// extras count — "(Live)", "[Acoustic]", "- Remix" — so a song called "Live Forever" stays an original.
const MODDED: &[&str] = &[
    "remix", "re-mix", "remixes", "re-mixes", "mix", "edit", "live", "acoustic", "unplugged", "cover", "karaoke", "instrumental", "sped up", "sped-up", "spedup", "speed up", "slowed", "reverb",
    "nightcore", "8d", "lofi", "lo-fi", "piano", "orchestral", "symphonic", "acapella", "a cappella", "tribute", "lullaby", "rendition", "bass boosted", "rework", "bootleg", "mashup", "mash-up",
    "phonk", "demo", "remake", "extended", "club", "dub", "vip", "chopped", "screwed", "reprise", "rehearsal", "session", "inst", "off vocal", "off-vocal", "offvocal",
];
// (and Korean, Japanese, Chinese releases' own: "(MR)", accompaniment, karaoke)
const MODDED_SAID: &[&str] = &["(mr)", "伴奏", "カラオケ", "노래방"];

// a name's extras: its "(…)" and "[…]" parts, and what follows " - "
fn extras(name: &str) -> String {
    extra_parts(name).join(" ")
}
// (each apart)
fn extra_parts(name: &str) -> Vec<String> {
    let c: Vec<char> = name.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < c.len() {
        if c[i] == '(' || c[i] == '[' {
            if let Some(j) = c[i + 1..].iter().position(|x| *x == ')' || *x == ']') {
                out.push(c[i..=i + 1 + j].iter().collect::<String>());
                i += j + 2;
                continue;
            }
        }
        if i + 2 < c.len() && !"-–—".contains(c[i]) && "-–—".contains(c[i + 1]) && c[i + 2].is_whitespace() {
            out.push(c[i + 1..].iter().collect());
            break;
        }
        i += 1;
    }
    out
}

/// A name's extras that make it another take of the song — "(Synthwave)", "(Female Version)", "[Jive 43BPM]", "(Live)" —,
/// as words; none for the original's own: "(From "Brahmastra")", "(feat. X)", "- Remastered 2011", "(Radio Edit)".
pub fn take(name: &str) -> Vec<String> {
    const SAME: &[&str] = &["radio", "album", "single", "edit", "version", "explicit", "clean", "mono", "stereo", "taylor", "s", "original", "mix", "official", "audio", "video", "deluxe", "bonus", "track", "uncensored"];
    let own = |w: &Vec<String>| w.is_empty() || ["from", "feat", "ft", "featuring", "with", "prod", "taken", "theme", "music"].contains(&w[0].as_str()) || w.iter().any(|x| x.starts_with("remaster") || x == "soundtrack" || x == "ost") || w.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit()) || SAME.contains(&x.as_str()));
    extra_parts(name).iter().map(|p| words(p)).filter(|w| !own(w)).flatten().collect()
}

pub fn is_modded_name(name: &str, album: &str, artist: &str) -> bool {
    is_modded_name_for(name, album, artist, "")
}
/// The same, unless the search asked for that kind itself ("blinding lights remix", "idol sped up": the remix is what's meant).
pub fn is_modded_name_for(name: &str, album: &str, artist: &str, term: &str) -> bool {
    let term = term.to_lowercase();
    let typed = words(&term);
    let said = |w: &str| !term.is_empty() && (has_word(&term, w) || typed.iter().any(|t| t.len() > 2 && w.starts_with(t.as_str()) && w.len() <= t.len() + 2)); // ("remix" asked: a "Remixes" album too)
    let mut x = extras(name).to_lowercase();
    // ("(Radio Edit)", "- Album Version", "Remastered": the original still)
    for a in ["original", "album", "radio", "single", "clean", "explicit", "taylor's"] {
        for b in ["mix", "version", "edit"] {
            let p = format!("{a} {b}");
            while let Some(i) = find_word(&x, &p) {
                x.replace_range(i..i + p.len(), "");
            }
        }
    }
    for p in ["remastered", "remaster"] {
        while let Some(i) = find_word(&x, p) {
            x.replace_range(i..i + p.len(), "");
        }
    }
    let (album, artist) = (album.to_lowercase(), artist.to_lowercase());
    MODDED.iter().any(|w| has_word(&x, w) && !said(w))
        || MODDED_SAID.iter().any(|w| x.contains(w) && !term.contains(w))
        || ["karaoke", "tribute", "lullaby", "lullabies", "in the style of", "remixes", "live at", "live from", "live in", "unplugged", "covers"].iter().any(|w| has_word(&album, w) && !said(w))
        || ["kidz bop", "karaoke", "tribute", "lullaby", "string quartet", "piano guys", "rockabye baby", "sped up", "nightcore", "cover"].iter().any(|w| has_word(&artist, w) && !said(w))
}
pub fn is_modded(t: &Track) -> bool {
    is_modded_name(&t.title, &t.album, &t.artist)
}
pub fn is_modded_for(t: &Track, term: &str) -> bool {
    is_modded_name_for(&t.title, &t.album, &t.artist, term)
}

/// The same song in two lists: its name and take ("Kesariya (Synthwave)" isn't "Kesariya"), and its first artist.
pub fn song_key(t: &Track) -> String {
    let tk = take(&t.title);
    format!("{}{}|{}", flat(&clean(&t.title)), if tk.is_empty() { String::new() } else { format!(" ({})", tk.join(" ")) }, flat(&first_artist(&t.artist)))
}

/// A song by its name and take beside each artist it credits: the stores list a film song's composer, singer and
/// lyricist in their own orders, so one of these the same is the same song.
fn song_keys(t: &Track) -> Vec<String> {
    let k = song_key(t);
    let name = k.rsplit_once('|').map_or("", |x| x.0);
    let mut by: Vec<String> = artists_of(&t.artist, true).iter().map(|a| format!("{name}|{}", flat(a))).filter(|a| *a != k && !a.ends_with('|')).collect();
    by.insert(0, k);
    by
}
/// YouTube Music's songs by what they're called: each one's place in its answer.
fn places(ytm: &[Track]) -> HashMap<String, usize> {
    ytm.iter().enumerate().rev().flat_map(|(i, s)| song_keys(s).into_iter().map(move |k| (k, i))).collect()
}
/// … and how often each is played there.
fn played(ytm: &[Track]) -> HashMap<String, u16> {
    let mut m = HashMap::new();
    for (k, n) in ytm.iter().flat_map(|s| song_keys(s).into_iter().map(|k| (k, s.plays))) {
        let had: &mut u16 = m.entry(k).or_default();
        *had = n.max(*had);
    }
    m
}
/// Those of `more` that none of `songs` is.
fn only(more: &[Track], songs: &[Track]) -> Vec<Track> {
    let have: HashSet<String> = songs.iter().flat_map(song_keys).collect();
    more.iter().filter(|s| !song_keys(s).iter().any(|k| have.contains(k))).cloned().collect()
}

/// Search's connections are made as it's opened and while the words are typed (net/lines.rs), nothing asked yet.
pub fn ready() {
    net::ready(&["music.youtube.com", "itunes.apple.com"]);
}

/// Songs by how well they fit what was typed: how many of its words they have (in the name, artist or album), and more
/// for the whole name typed, then the whole artist's; a tie keeps the store's order (most popular first). The number:
/// the share of the typed words the best one has.
pub fn rank_songs(list: Vec<Track>, term: &str) -> (Vec<Track>, f32) {
    let want = words(term);
    let score = |s: &Track| {
        let (name, who) = (words(&clean(&s.title)), words(&s.artist));
        let have: Vec<String> = [words(&s.title), who.clone(), words(&s.album)].concat();
        want.iter().filter(|w| have.contains(w)).count() as f32 + if !name.is_empty() && name.iter().all(|w| want.contains(w)) { 0.6 } else { 0. } + if !who.is_empty() && who.iter().all(|w| want.contains(w)) { 0.3 } else { 0. }
    };
    let mut ranked: Vec<(f32, Track)> = list.into_iter().map(|s| (score(&s), s)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0)); // (a stable sort)
    let best = ranked.first().map_or(0., |x| x.0.floor());
    let m = if want.is_empty() { 0. } else { (best / want.len() as f32).min(1.) };
    (ranked.into_iter().map(|x| x.1).collect(), m)
}

/// A song's original artist: among the results, whoever clearly has it on the most releases (the album, its deluxe
/// edition, the single, best-ofs…; a cover is usually on one): 3 or more, and twice anyone else. Their recordings lead;
/// the same title by anyone else follows, as does anything with a remix's or live take's extras.
pub fn originals_first(list: Vec<Track>) -> Vec<Track> {
    let key = |s: &Track| clean(&s.title).to_lowercase();
    let mut by: Vec<(String, Vec<(String, usize)>)> = Vec::new(); // title → artist → how many releases
    for s in list.iter().filter(|s| !is_modded(s)) {
        let k = key(s);
        let i = by.iter().position(|x| x.0 == k).unwrap_or_else(|| {
            by.push((k, Vec::new()));
            by.len() - 1
        });
        match by[i].1.iter_mut().find(|x| x.0 == s.artist) {
            Some(x) => x.1 += 1,
            None => by[i].1.push((s.artist.clone(), 1)),
        }
    }
    let mut orig: HashMap<String, String> = HashMap::new();
    for (k, mut m) in by {
        m.sort_by(|a, b| b.1.cmp(&a.1));
        if m[0].1 >= 3 && m[0].1 >= 2 * m.get(1).map_or(0, |x| x.1) {
            orig.insert(k, m.remove(0).0);
        }
    }
    let later = |s: &Track| is_modded(s) || orig.get(&key(s)).is_some_and(|a| *a != s.artist);
    let (first, rest): (Vec<Track>, Vec<Track>) = list.into_iter().partition(|s| !later(s));
    [first, rest].concat()
}

/// The list as it is meant: the original recording first. Each song is scored by how much of what was typed it answers
/// (title and artist; the whole title typed, or the artist named, counts more), whether YouTube Music's own search found it
/// (its order is what's most played), whether its artist is the one who has that title on most releases, and where the
/// store listed it. Remixes, covers, live takes, sped-up and karaoke versions fall below, unless the search asked for
/// them; the same title by someone else falls below too, unless that someone was typed. `ytm`: song_key → its place there.
pub fn order_songs(list: Vec<Track>, term: &str, ytm: &HashMap<String, usize>) -> Vec<Track> {
    let whose = owners(&list, term, ytm, &HashMap::new(), &HashSet::new());
    ordered(list, term, ytm, &whose)
}
/// Whose a name is, of everyone found with a song called that: the one the most speaks for (Who::owner) — Apple's order,
/// on how many of its releases they have it, their other takes of it, whom the others name ("tribute to …"), when each
/// came out; YouTube Music's order and how often each is played there (`played`); the person's library (`mine`: the keys of
/// its songs called what's typed). (Till 29 Dec YouTube Music's first had it, whatever the rest said: for "One Dance" a
/// cover few know stood in the box, over Drake's, which Apple has first and on three releases, the oldest of them.)
fn owners(list: &[Track], term: &str, ytm: &HashMap<String, usize>, played: &HashMap<String, u16>, mine: &HashSet<String>) -> HashMap<String, String> {
    let want = words(term);
    let said: Vec<(String, String)> = list.iter().map(|s| (flat(&first_artist(&s.artist)), format!(" {} ", flat(&format!("{} {}", s.title, s.album))))).collect();
    let mut by: HashMap<String, Vec<Who>> = HashMap::new();
    // (the plain ones first: "Creep (Acoustic)" is another take by whoever has the plain one; by one who hasn't, a name's
    // extras are its own: "Single Ladies (Put a Ring on It)")
    for takes in [false, true] {
        for (i, s) in list.iter().enumerate() {
            let (modded, apples) = (is_modded_for(s, term), !s.id.starts_with("yt:"));
            if takes != (modded || !take(&s.title).iter().all(|w| want.contains(w))) {
                continue;
            }
            let all = by.entry(flat(&clean(&s.title))).or_default();
            let at = all.iter().position(|x| x.who == said[i].0);
            let x = match at {
                Some(at) if takes && all[at].plain => { all[at].takes += apples as usize; continue }
                Some(at) => &mut all[at],
                None if modded => continue,
                None => { all.push(Who { who: said[i].0.clone(), pos: usize::MAX, at: usize::MAX, plain: !takes, ..Default::default() }); all.last_mut().unwrap() }
            };
            if apples {
                (x.on, x.pos) = (x.on + 1, x.pos.min(i));
                x.out = if x.out == 0 { s.out } else { x.out.min(s.out.max(1)) };
            }
            for k in song_keys(s) {
                x.at = x.at.min(ytm.get(&k).copied().unwrap_or(usize::MAX));
                x.plays = x.plays.max(played.get(&k).copied().unwrap_or(0));
                x.mine |= mine.contains(&k);
            }
        }
    }
    by.into_iter().filter_map(|(name, mut v)| {
        // (an "artist" called what the song is: every other of that name names them; little known, uploads made to be found
        // by it — left out)
        let names = words(&name);
        let its = |x: &Who| words(&x.who).iter().all(|w| names.contains(w));
        for x in v.iter_mut().filter(|x| x.who.len() > 2 && !its(x)) {
            x.named = said.iter().filter(|(who, l)| *who != x.who && l.contains(&format!(" {} ", x.who))).count();
        }
        if !v.iter().all(its) {
            v.retain(|x| !its(x) || x.known() > 2 || x.plays >= 830);
        }
        Some((name, Who::owner(v)?))
    }).collect()
}
/// One who has a song of a name, and what speaks for them (owners).
#[derive(Default)]
struct Who {
    who: String,
    plain: bool,  // (called just that, no extras)
    pos: usize,   // (Apple's first of theirs, in its order; MAX: not at Apple)
    on: usize,    // (how many of Apple's releases have it)
    takes: usize, // (their other takes of it there)
    named: usize, // (others' songs and albums that name them)
    out: u16,     // (when it first came out: Track::out)
    at: usize,    // (its place at YouTube Music; MAX: not there)
    plays: u16,   // (Track::plays)
    mine: bool,   // (in the person's library)
}
impl Who {
    fn known(&self) -> usize {
        self.on.min(6) + self.takes.min(3) + 2 * self.named.min(2)
    }
    /// Whose it is. (The weights: fitted on Apple's own answers to 293 well-known songs typed by name alone, with YouTube
    /// Music's right, silent, or led by covers played up to 250M times: known_songs_are_in_the_box.)
    fn owner(mut v: Vec<Who>) -> Option<String> {
        v.sort_by_key(|x| x.pos); // (those only YouTube Music has: last)
        let apples = v.iter().filter(|x| x.pos < usize::MAX).count();
        // Apple's own word for it, where it's clear: of its first three the one known best there — or its first of all,
        // out before every other
        let best = (0..apples.min(3)).rev().max_by_key(|&i| v[i].known()).filter(|&i| v[i].known() > 1);
        let sure = best.or((apples > 3 && v[1..apples].iter().all(|x| x.out >= v[0].out)).then_some(0));
        let told = v.iter().any(|x| x.plays > 0);
        let mut music: Vec<usize> = v.iter().map(|x| x.at).filter(|at| *at < usize::MAX).collect();
        music.sort_unstable();
        let score = |i: usize| {
            let (x, mut n) = (&v[i], 0.);
            if i < apples {
                let late = sure.is_some_and(|s| s != i && v[s].out > 0 && x.out > v[s].out + 1);
                if late && i > 2 && x.known() < 3 {
                    return f32::MIN; // (a cover of it: later, little known there and far down)
                }
                n += 1. / (1 + i) as f32 + 0.25 * (x.on.clamp(1, 4) - 1) as f32 + 0.17 * x.takes.min(2) as f32 + 0.5 * x.named.min(2) as f32 - if late { 0.3 } else { 0. };
            } else if sure.is_none() {
                n += 1.; // (Apple has it by no one it's sure of: covers of one it hasn't got)
            }
            n += music.iter().position(|at| *at == x.at).map_or(0., |k| 1. / (1 + k) as f32);
            // (a hit's plays, 1B: 1; a million: 0. Not on YouTube Music's list: as many as one so well known has)
            if told {
                n += 4.5 * match x.plays { 0 => [0.3, 0.55, 0.65][if i < apples.min(3) { x.known().clamp(1, 3) - 1 } else { 0 }], p => ((p as f32 / 100. - 6.) / 3.).clamp(0., 1.) };
            }
            n + if x.mine { 2. } else { 0. }
        };
        let i = (0..v.len()).max_by(|&a, &b| score(a).total_cmp(&score(b)).then(v[b].at.cmp(&v[a].at)).then(b.cmp(&a)))?;
        Some(v.swap_remove(i).who)
    }
}
fn ordered(list: Vec<Track>, term: &str, ytm: &HashMap<String, usize>, canon: &HashMap<String, String>) -> Vec<Track> {
    let want = words(term);
    let key = |s: &Track| flat(&clean(&s.title));
    let who = |s: &Track| flat(&first_artist(&s.artist));
    let at = |s: &Track| song_keys(s).iter().filter_map(|k| ytm.get(k)).min().copied();
    // (another take of a song — "(Synthwave)", "(Female Version)" — after the plain one, unless it was typed)
    let plain: HashSet<String> = list.iter().filter(|s| take(&s.title).is_empty() && !is_modded_for(s, term)).map(key).collect();
    let ytm_artists: HashSet<String> = ytm.keys().filter_map(|k| k.split('|').nth(1).map(str::to_string)).collect();
    let score = |(pos, s): &(usize, Track)| {
        let there = at(s);
        let (name, by, ext) = (words(&clean(&s.title)), words(&first_artist(&s.artist)), words(&extras(&s.title)));
        let n = want.len().max(1) as f32;
        let hit = |l: &[String]| want.iter().filter(|w| l.contains(w)).count() as f32;
        let both = want.iter().filter(|w| name.contains(w) || by.contains(w) || ext.contains(w)).count() as f32;
        let album = want.iter().filter(|w| !name.contains(w) && !by.contains(w) && !ext.contains(w) && words(&s.album).contains(w)).count() as f32;
        let named = !name.is_empty() && name.iter().all(|w| want.contains(w));
        let said = !by.is_empty() && hit(&by) == by.len() as f32;
        let mut x = 3. * both / n + 0.6 * album / n + if named { 1.2 } else { 0. } + if said { 0.6 } else { 0. };
        if let Some(i) = there {
            x += (2. - 0.1 * i as f32).max(0.5);
        } else if ytm_artists.contains(&who(s)) {
            x += 0.3;
        }
        match canon.get(&key(s)) {
            Some(a) if *a == who(s) => x += 1.5,
            Some(_) if !said => x -= 1.5,
            _ => {}
        }
        if is_modded_for(s, term) || (s.lyric && !want.iter().any(|w| ["lyrics", "lyric", "lyrical", "visualizer", "visualiser"].contains(&w.as_str()))) {
            x -= 4.; // (a lyric video or visualizer comes after the original, unless the search asked for it)
        } else if plain.contains(&key(s)) && { let tk = take(&s.title); !tk.is_empty() && !tk.iter().any(|w| want.contains(w)) } {
            x -= 2.;
        }
        // (one that's there by its place there alone, wherever the store has it: so a list of YouTube Music's songs, shown
        // as soon as it's in, keeps its order when the store's come)
        x + 0.8 / (1. + there.unwrap_or(*pos) as f32 / 8.)
    };
    let mut scored: Vec<(f32, Track)> = list.into_iter().enumerate().map(|p| (score(&p), p.1)).collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0)); // (a stable sort)
    scored.into_iter().map(|x| x.1).collect()
}

/// The same recording on several releases (the album, its deluxe edition, the single, best-ofs): listed once, the first.
pub fn one_each(list: Vec<Track>) -> Vec<Track> {
    let mut kept: Vec<Track> = Vec::new();
    for s in list {
        if !kept.iter().any(|k| k.artist == s.artist && same_words(&k.title, &s.title) && (k.dur - s.dur).abs() < 6.) {
            kept.push(s);
        }
    }
    kept
}

/// Typed in another script than Latin (Hindi, Arabic, Chinese…).
pub fn other_script(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic() && !latin(c))
}
fn latin(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '\u{aa}' | '\u{ba}' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}' | '\u{2c60}'..='\u{2c7f}' | '\u{a720}'..='\u{a7ff}' | '\u{ff21}'..='\u{ff3a}' | '\u{ff41}'..='\u{ff5a}')
}
/// Two names in the same kind of letters (mostly Latin, or mostly not): only then can they be told apart by their words.
pub fn same_script(a: &str, b: &str) -> bool {
    let mostly = |x: &str| x.chars().filter(char::is_ascii_alphabetic).count() as f32 / (x.chars().filter(|c| c.is_alphabetic()).count().max(1) as f32) > 0.5;
    mostly(a) == mostly(b)
}

/// A cover's address at about the size it's shown (Apple's and YouTube Music's come at any size; YouTube Music's never
/// past 544, its own; a video's small 16:9 picture for a list).
pub fn art_url(art: &str, size: u32) -> String {
    let mut u = art.replacen("100x100bb", &format!("{size}x{size}bb"), 1);
    if let Some(i) = u.find("=w") {
        let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
        let a = digits(&u[i + 2..]);
        if a > 0 && u[i + 2 + a..].starts_with("-h") {
            let b = digits(&u[i + 4 + a..]);
            if b > 0 {
                let k = size.min(544);
                u.replace_range(i..i + 4 + a + b, &format!("=w{k}-h{k}"));
            }
        }
    }
    if size <= 320 && u.ends_with("/hqdefault.jpg") {
        u = format!("{}/mqdefault.jpg", &u[..u.len() - "/hqdefault.jpg".len()]);
    }
    u
}

// "1:02:03" → 3723
pub fn secs(t: &str) -> f64 {
    t.split(':').fold(0., |a, n| a * 60. + n.trim().parse::<f64>().unwrap_or(0.))
}

// ---------- the catalogues ----------

// the countries whose store Apple's catalogue answers for (it was asked for each, 29 Dec 2026); elsewhere it has nothing
const STORES: &str = "AD AE AG AI AL AM AO AR AT AU AZ BA BB BE BF BG BH BJ BM BN BO BR BS BT BW BY BZ CA CD CF CG CH CI CL CM CN CO CR CV CY CZ DE DK DM DO DZ EC EE EG ES FI FJ FM FR GA GB GD GE GH GM GN GR GT GW GY HK HN HR HU ID IE IL IN IQ IS IT JM JO JP KE KG KH KN KR KW KY KZ LA LB LC LK LR LT LU LV LY MA MC MD ME MG MK ML MM MN MO MR MS MT MU MV MW MX MY MZ NA NE NG NI NL NO NP NR NZ OM PA PE PG PH PK PL PT PW PY QA RO RS RU RW SA SB SC SE SG SI SK SL SN SR ST SV SZ TC TD TH TJ TM TN TO TR TT TW TZ UA UG US UY UZ VC VE VG VN VU WS XK YE ZA ZM ZW";
fn store_of(region: &'static str) -> &'static str {
    if STORES.split(' ').any(|c| c == region) { region } else { "US" }
}
/// The country whose store is searched first, then the US one: the person's own, where Apple has one.
pub fn country() -> &'static str {
    store_of(region())
}
/// The person's own country (Windows' own setting, Linux's locale).
pub fn region() -> &'static str {
    static C: OnceLock<String> = OnceLock::new();
    C.get_or_init(|| {
        #[cfg(windows)]
        {
            let mut b = [0u16; 16];
            let n = unsafe { windows::Win32::Globalization::GetUserDefaultGeoName(&mut b) };
            let s = String::from_utf16_lossy(&b[..(n.max(1) as usize - 1).min(16)]).to_uppercase();
            if s.len() == 2 && s.bytes().all(|c| c.is_ascii_uppercase()) {
                return s;
            }
        }
        // (Linux: the region in the locale — LC_ALL, else money's, as GNOME's and KDE's Formats set it, else LANG:
        // en_GB.UTF-8's GB; the phone: LANG, as Core.kt sets it from its own)
        #[cfg(not(windows))]
        {
            let l = ["LC_ALL", "LC_MONETARY", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|l| !l.is_empty()).unwrap_or_default();
            let s = l.split(['.', '@']).next().unwrap_or("").split('_').nth(1).unwrap_or("");
            if s.len() == 2 && s.bytes().all(|c| c.is_ascii_uppercase()) {
                return s.into();
            }
        }
        "US".into()
    })
}
fn stores() -> Vec<&'static str> {
    if country() == "US" { vec!["US"] } else { vec![country(), "US"] }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Artist {
    pub id: u64,
    pub name: String,
    pub genre: String,
    /// A song of theirs, where the id isn't known (found elsewhere): the catalogue's artist is the one that song has.
    pub hint: String,
}
impl Artist {
    /// A song's artist: by the id it carries; with none, by the song itself (never by the name alone).
    pub fn of(t: &Track) -> Artist {
        if t.artist_id > 0 {
            Artist { id: t.artist_id, name: t.artist.clone(), genre: t.genre.clone(), hint: String::new() }
        } else {
            Artist { id: 0, name: first_artist(&t.artist).trim().to_string(), genre: t.genre.clone(), hint: clean(&t.title) }
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Album {
    pub id: u64,
    pub name: String,
    pub artist: String,
    pub artist_id: u64,
    pub art: String,
    pub year: String,
    pub count: u64,
}

/// An upload on YouTube or YouTube Music.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Yt {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub artist: String,
    pub album: String,
    pub dur: f64,
    pub art: String,
    /// Known from a search's own results, not looked for by its name: proven by its length when it plays.
    pub cache: bool,
    /// How often it's played there, where it's said (plays).
    pub plays: u16,
}

// when the app last asked Apple's catalogue for itself (the page's itunesAt): a big list's covers, got in the
// background (bridge.rs), wait 8 s after it — the person's own questions go first
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);

/// Apple's catalogue asked, for the app itself (not for a big list's covers): now.
pub fn asked() {
    *ASKED.lock().unwrap() = Some(Instant::now());
}

/// Seconds since the app last asked Apple's catalogue for itself (None: not yet).
pub fn asked_ago() -> Option<f64> {
    ASKED.lock().unwrap().map(|t| t.elapsed().as_secs_f64())
}

// Apple's public search (itunes.apple.com): one retry, its answers kept for the session
pub fn itunes(path: &str, params: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    // (being asked this moment — a page the pointer rested on, pressed: ahead.rs —: that answer waited for, then it's kept)
    static ASKING: OnceLock<crate::flow::Once<()>> = OnceLock::new();
    let mut out = None;
    let _ = ASKING.get_or_init(Default::default).ask(&format!("{path}?{}", net::query(params)), || {
        out = Some(itunes_unless(path, params, &|| false));
        Ok(())
    });
    let out = out.unwrap_or_else(|| itunes_unless(path, params, &|| false));
    // (an album's or an artist's id is not the same in every store, and the search takes the US store's too: not in the home
    // one, asked there)
    if path == "lookup" && out.as_ref().is_ok_and(Vec::is_empty) && country() != "US" && !params.iter().any(|p| p.0 == "country") {
        return itunes_unless(path, &[params, &[("country", "US")][..]].concat(), &|| false);
    }
    out
}

fn itunes_url(path: &str, params: &[(&str, &str)]) -> String {
    let mut all = vec![("media", "music")];
    if !params.iter().any(|p| p.0 == "country") {
        all.push(("country", country()));
    }
    all.extend_from_slice(params);
    format!("https://itunes.apple.com/{path}?{}", net::query(&all))
}

// (what each of the two answered, kept for the session)
static APPLES: LazyLock<Mutex<HashMap<String, Arc<str>>>> = LazyLock::new(Default::default);
static MUSIC: LazyLock<Mutex<HashMap<String, (Instant, (Vec<Yt>, String))>>> = LazyLock::new(Default::default);

/// Whether both have answered these words already (typed again, a letter taken back): nothing would be asked, so nothing
/// need be waited for.
pub fn known(term: &str) -> bool {
    let fresh = MUSIC.lock().unwrap().get(&flat(term)).is_some_and(|x| x.0.elapsed() < Duration::from_secs(900));
    fresh && APPLES.lock().unwrap().contains_key(&itunes_url("search", &apple_ask(&apple_words(term).join(" "), ALL, stores()[0])))
}

// (`stale`: the box has moved on — nothing more asked, and what comes back is dropped unread: an empty list)
fn itunes_unless(path: &str, params: &[(&str, &str)], stale: &(dyn Fn() -> bool + Sync)) -> Result<Vec<Value>, String> {
    asked();
    let url = itunes_url(path, params);
    let kept = &*APPLES;
    if stale() {
        return Ok(Vec::new());
    }
    // (the answer kept as its text, a third of the tree read from it, and read again when asked again)
    let read = |t: &str| serde_json::from_str::<Value>(t).map_err(|e| e.to_string()).map(|mut v| match v["results"].take() { Value::Array(a) => a, _ => Vec::new() });
    let had = kept.lock().unwrap().get(&url).cloned();
    if let Some(t) = had {
        return read(&t);
    }
    let get = || -> Result<Option<(String, Vec<Value>)>, String> {
        let t = net::get(&url, &[])?;
        if stale() {
            return Ok(None);
        }
        read(&t).map(|out| Some((t, out)))
    };
    // (asked once more — not when Apple said no, or not so fast: "HTTP 403", "HTTP 429")
    let Some((text, out)) = get().or_else(|e| if stale() || e.starts_with("HTTP ") { Err(e) } else { get() })? else { return Ok(Vec::new()) };
    let mut k = kept.lock().unwrap();
    if k.len() > 300 {
        k.clear();
    }
    k.insert(url, text.into());
    Ok(out)
}

fn song(v: &Value) -> Option<Track> {
    if v["kind"] != "song" {
        return None;
    }
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Some(Track {
        id: v["trackId"].as_u64()?.to_string(),
        title: s("trackName"),
        artist: s("artistName"),
        album: s("collectionName"),
        dur: v["trackTimeMillis"].as_f64().unwrap_or(0.) / 1000.,
        art: s("artworkUrl100"),
        preview: s("previewUrl"),
        artist_id: v["artistId"].as_u64().unwrap_or(0),
        genre: s("primaryGenreName"),
        no: v["trackNumber"].as_u64().unwrap_or(0) as u32,
        disc: v["discNumber"].as_u64().unwrap_or(0) as u32,
        out: v["releaseDate"].as_str().and_then(|d| Some(d.get(..4)?.parse::<u16>().ok()? * 12 + d.get(5..7)?.parse::<u16>().ok()?)).unwrap_or(0),
        ..Default::default()
    })
}
pub fn artist(v: &Value) -> Artist {
    Artist { id: v["artistId"].as_u64().unwrap_or(0), name: v["artistName"].as_str().unwrap_or("").into(), genre: v["primaryGenreName"].as_str().unwrap_or("").into(), hint: String::new() }
}
pub fn album(v: &Value) -> Album {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Album { id: v["collectionId"].as_u64().unwrap_or(0), name: s("collectionName"), artist: s("artistName"), artist_id: v["artistId"].as_u64().unwrap_or(0), art: s("artworkUrl100"), year: s("releaseDate").chars().take(4).collect(), count: v["trackCount"].as_u64().unwrap_or(0) }
}

// (a source that didn't answer: no results then means no connection, not a spelling)
fn quiet<T: Default>(r: Result<T, String>, failed: &AtomicBool) -> T {
    r.unwrap_or_else(|_| {
        failed.store(true, Relaxed);
        T::default()
    })
}

/// Apple's songs for what was typed, in each store at once; nothing for the whole name: the last word dropped, again.
pub fn search_songs(term: &str, failed: &AtomicBool) -> (Vec<Track>, f32) {
    let a = ask_apple(term, "song", failed, &|| false, &|| 0);
    (a.songs, a.m)
}

/// What Apple's catalogue has for what was typed.
#[derive(Default)]
struct Apple {
    songs: Vec<Track>,
    m: f32,
    artists: Vec<Artist>,
    albums: Vec<Album>,
}
// (all three by one question: its search answers it a tenth of a second later than songs alone — 27 Dec, 1.04 s beside
// 0.93 —, where the two others were asked for by themselves, after a wait)
const ALL: &str = "song,album,musicArtist";
fn apple_ask<'a>(words: &'a str, kinds: &'a str, store: &'a str) -> [(&'a str, &'a str); 4] {
    [("term", words), ("entity", kinds), ("limit", "50"), ("country", store)]
}
// (heard: 1 once YouTube Music has songs for these words — nothing at Apple's by them is an answer then, not asked again
// for songs alone and by fewer words: a second a question, nine for a typo —, 2 when it says others were meant)
fn ask_apple(term: &str, kinds: &str, failed: &AtomicBool, stale: &(dyn Fn() -> bool + Sync), heard: &dyn Fn() -> u8) -> Apple {
    let (mut q, mut found, mut ask) = (apple_words(term), Vec::new(), kinds);
    let songs = |l: &[Value]| l.iter().filter(|v| v["wrapperType"] == "track").count();
    while !q.is_empty() && !stale() {
        let t = q.join(" ");
        let unanswered = AtomicBool::new(false); // (this round's own)
        let get = |kinds: &str, store: &str, missed: &AtomicBool| quiet(itunes_unless("search", &apple_ask(&t, kinds, store), stale), missed);
        // (the home store first; the other only when it gave few — one request instead of two for most searches)
        let all = stores();
        found = get(ask, all[0], &unanswered);
        if let Some(&other) = all.get(1).filter(|_| songs(&found) < 20 && !(songs(&found) == 0 && heard() == 2)) {
            if found.is_empty() && ask != "song" && heard() == 0 && !unanswered.load(Relaxed) {
                // (nothing of any kind: both asked for songs alone beside it — should it have nothing either, they'd be asked
                // next, one after the other, a second each. It has something: they aren't waited for)
                let over = Arc::new(AtomicBool::new(false));
                let alone = [all[0], other].map(|c| {
                    let (t, over) = (t.clone(), over.clone());
                    std::thread::spawn(move || itunes_unless("search", &apple_ask(&t, "song", c), &|| over.load(Relaxed)))
                });
                found = get(ask, other, &unanswered);
                if found.is_empty() && !stale() {
                    (found, ask) = (alone.map(|h| quiet(h.join().unwrap_or_else(|_| Err(String::new())), &unanswered)).concat(), "song");
                }
                over.store(true, Relaxed);
            } else {
                found.extend(get(ask, other, &unanswered));
            }
        }
        // (a word dropped only when every request answered: a failed one says nothing about the words)
        let unanswered = unanswered.load(Relaxed);
        if unanswered {
            failed.store(true, Relaxed);
        }
        if songs(&found) > 0 || unanswered || heard() > 0 {
            break;
        }
        if found.is_empty() && ask != "song" {
            ask = "song"; // (nothing of any kind: for songs alone, as its pages have it, before a word is given up)
            continue;
        }
        if q.len() == 1 {
            break;
        }
        q.pop();
        ask = kinds;
    }
    let of = |kind: &'static str| found.iter().filter(move |v| v["wrapperType"] == kind);
    let (mut seen, mut had) = (HashSet::new(), HashSet::new());
    // (an album that has a song found on it is one too, when its name is what was typed: "starboy")
    let albums = of("collection").chain(of("track")).map(album).filter(|a| { let k = flat(&format!("{} {}", a.name, a.artist)); a.id > 0 && !a.name.is_empty() && contains(&k, term) && had.insert(k) }).take(10).collect();
    let (songs, m) = rank_songs(of("track").filter_map(song).filter(|s| seen.insert(s.id.clone())).collect(), term);
    Apple { songs, m, artists: named(of("artist").map(artist), term), albums }
}

// the words Apple is asked by: in another script as typed (taken apart as Latin ones are, Japanese, Korean or Hindi
// came out mangled)
fn apple_words(term: &str) -> Vec<String> {
    if other_script(term) { term.split_whitespace().map(str::to_string).collect() } else { words(term) }
}

/// Artists whose name matches the search (all of the artist's words typed, or the typed words all in the name).
pub fn search_artists(term: &str, failed: &AtomicBool) -> Vec<Artist> {
    artists_unless(term, failed, &|| false)
}
fn artists_unless(term: &str, failed: &AtomicBool, stale: &(dyn Fn() -> bool + Sync)) -> Vec<Artist> {
    named(quiet(itunes_unless("search", &[("term", term), ("entity", "musicArtist"), ("limit", "8")], stale), failed).iter().map(artist), term)
}
fn named(l: impl Iterator<Item = Artist>, term: &str) -> Vec<Artist> {
    let mut seen = HashSet::new();
    l.filter(|a| (contains(term, &a.name) || contains(&a.name, term)) && seen.insert(a.id)).take(6).collect()
}

/// An artist by the catalogue's own id, and their songs most popular first (the artist's own page of it: one request,
/// no namesake's songs among them), one of each title; a remix after its original.
pub fn artist_lookup(id: u64) -> Result<(Artist, Vec<Track>), String> {
    let list = itunes("lookup", &[("id", &id.to_string()), ("entity", "song"), ("limit", "200")])?;
    let who = list.iter().find(|v| v["wrapperType"] == "artist").map(artist).filter(|a| a.id == id).ok_or("no such artist")?;
    Ok((who, distinct(list.iter().filter_map(song).filter(|s| s.artist_id == id).collect())))
}
fn distinct(list: Vec<Track>) -> Vec<Track> {
    let (first, rest): (Vec<Track>, Vec<Track>) = list.into_iter().partition(|s| !is_modded(s));
    let mut seen = HashSet::new();
    [first, rest].concat().into_iter().filter(|s| seen.insert(flat(&clean(&s.title)))).collect()
}

/// Every song by an artist, most popular first, one of each title.
pub fn artist_songs(a: &Artist) -> Result<Vec<Track>, String> {
    if let Ok((_, s)) = artist_lookup(a.id) {
        if !s.is_empty() {
            return Ok(s);
        }
    }
    let list = itunes("search", &[("term", &a.name), ("entity", "song"), ("attribute", "artistTerm"), ("limit", "200")])?;
    Ok(distinct(list.iter().filter_map(song).filter(|s| s.artist_id == a.id).collect()))
}

/// The catalogue's artist for a song found elsewhere (YouTube's): the artist that same song has there, by its title and
/// artist — a namesake or a fan's page can't be it. Only when no such song is there: the artist of that very name.
pub fn artist_of_song(title: &str, name: &str, failed: &AtomicBool) -> Option<Artist> {
    let first = flat(&first_artist(name));
    if !title.trim().is_empty() && !first.is_empty() {
        let list = quiet(itunes("search", &[("term", &format!("{} {}", clean(title), first_artist(name))), ("entity", "song"), ("limit", "15")]), failed);
        let hit = list.iter().filter_map(song).find(|s| s.artist_id > 0 && same_words(&clean(&s.title), &clean(title)) && flat(&first_artist(&s.artist)) == first);
        if let Some(s) = hit {
            return Some(Artist { id: s.artist_id, name: first_artist(&s.artist).trim().to_string(), genre: s.genre, hint: String::new() });
        }
    }
    search_artists(&first_artist(name), failed).into_iter().find(|x| same_words(&x.name, &first_artist(name)))
}

/// An artist's albums and singles, the newest first, one of each name.
pub fn artist_albums(a: &Artist) -> Result<Vec<Album>, String> {
    let list = itunes("lookup", &[("id", &a.id.to_string()), ("entity", "album"), ("limit", "100")])?;
    let mut out: Vec<Album> = list.iter().filter(|v| v["wrapperType"] == "collection").map(album).collect();
    out.sort_by(|x, y| y.year.cmp(&x.year)); // ponytail: by the year, not the day — two of one year keep the store's order
    let mut seen = HashSet::new();
    Ok(out.into_iter().filter(|a| seen.insert(flat(&a.name))).collect())
}

/// An album's songs, in its own order.
pub fn album_songs(a: &Album) -> Result<Vec<Track>, String> {
    let list = itunes("lookup", &[("id", &a.id.to_string()), ("entity", "song")])?;
    let mut out: Vec<(u64, u64, Track)> = list.iter().filter(|v| v["wrapperType"] == "track").filter_map(|v| Some((v["discNumber"].as_u64().unwrap_or(0), v["trackNumber"].as_u64().unwrap_or(0), song(v)?))).collect();
    out.sort_by_key(|x| (x.0, x.1));
    Ok(out.into_iter().map(|x| x.2).collect())
}

pub fn walk(v: &Value, f: &mut dyn FnMut(&serde_json::Map<String, Value>) -> bool) {
    match v {
        Value::Object(o) => {
            if f(o) {
                for x in o.values() {
                    walk(x, f);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| walk(x, f)),
        _ => {}
    }
}
pub fn runs(v: &Value) -> String {
    v["runs"].as_array().map(|a| a.iter().filter_map(|x| x["text"].as_str()).collect()).unwrap_or_default()
}

pub fn ytm_post(path: &str, body: Value) -> Result<Value, String> {
    ytm_post_unless(path, body, &|| false)
}
fn ytm_post_unless(path: &str, body: Value, stale: &dyn Fn() -> bool) -> Result<Value, String> {
    let t = net::text_unless(&format!("https://music.youtube.com/youtubei/v1/{path}?prettyPrint=false"), &[("Content-Type", "application/json"), ("User-Agent", net::UA), ("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")], Some(&body.to_string()), stale)?;
    serde_json::from_str(&t).map_err(|e| format!("shape: {e}"))
}
// (an answer that's an error of its own is an error: read as one with no songs in it, a song it has was "not found",
// and remembered so)
pub(crate) fn answered(j: Value) -> Result<Value, String> {
    match j.get("error") {
        Some(e) => Err(format!("shape: YouTube Music said {}", e["message"].as_str().unwrap_or("no"))),
        None => Ok(j),
    }
}
/// YouTube Music's "Songs" filter for a search.
pub const SONGS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA==";
pub fn web_music() -> Value {
    json!({ "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20250101.01.00", "hl": "en", "gl": "US" } })
}

/// YouTube Music's song search: the label's own uploads of the album recordings (the "Artist - Topic" videos, which
/// YouTube's ordinary search leaves out). With them: the search it ran instead, when it read the words as a misspelling.
// ponytail: YouTube Music's own web API; if it reshapes its answers, the walk below is the one spot to fix.
pub fn yt_music(q: &str) -> Result<(Vec<Yt>, String), String> {
    yt_music_unless(q, &|| false).map(|(mut l, c)| {
        l.truncate(10); // (an upload is looked for among the first ten; the search's own list shows all it says)
        (l, c)
    })
}
fn yt_music_unless(q: &str, stale: &dyn Fn() -> bool) -> Result<(Vec<Yt>, String), String> {
    // (the same words asked again within 15 minutes — a retyped search, a backspace — answered from memory)
    let (kept, k) = (&*MUSIC, flat(q));
    if let Some((at, r)) = kept.lock().unwrap().get(&k) {
        if at.elapsed() < Duration::from_secs(900) {
            return Ok(r.clone());
        }
    }
    let r = yt_music_ask(q, stale)?;
    let mut m = kept.lock().unwrap();
    if m.len() > 100 {
        m.clear();
    }
    m.insert(k, (Instant::now(), r.clone()));
    Ok(r)
}
fn yt_music_ask(q: &str, stale: &dyn Fn() -> bool) -> Result<(Vec<Yt>, String), String> {
    // (its order for the person's own country, as its app's: what's played there first)
    let mut c = web_music();
    c["client"]["gl"] = region().into();
    let j = answered(ytm_post_unless("search", json!({ "context": c, "query": q, "params": SONGS }), stale)?)?;
    let (mut out, mut corrected) = (Vec::new(), String::new());
    walk(&j, &mut |o| {
        if out.len() >= 20 {
            return false;
        }
        if let Some(r) = o.get("showingResultsForRenderer") {
            corrected = runs(&r["correctedQuery"]);
        }
        let Some(r) = o.get("musicResponsiveListItemRenderer") else { return true };
        let Some(id) = r["playlistItemData"]["videoId"].as_str() else { return true };
        let col = |i: usize| runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
        let (title, by) = (col(0), col(1));
        let meta: Vec<&str> = by.split(" • ").collect();
        let len = meta.iter().find(|x| x.contains(':') && x.chars().all(|c| c.is_ascii_digit() || c == ':'));
        let art = r["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()).map(|u| art_url(u, 544)).unwrap_or_default();
        if let Some(len) = len {
            out.push(Yt { id: id.into(), title, channel: format!("{} - Topic", meta[0]), artist: meta[0].into(), album: if meta.len() > 2 { meta[1].into() } else { String::new() }, dur: secs(len), art, cache: false, plays: plays(&col(2)) });
        }
        false
    });
    Ok((out, corrected))
}

/// YouTube's own search (its results page: there is no keyless search API), videos only.
// ponytail: if YouTube reshapes that page, the parsing below is the one spot to fix.
pub fn yt_search(q: &str) -> Result<Vec<Yt>, String> {
    yt_search_unless(q, &|| false)
}
fn yt_search_unless(q: &str, stale: &dyn Fn() -> bool) -> Result<Vec<Yt>, String> {
    // (the same words asked again within 15 minutes — the search's second pass, a song's video looked for again —
    // answered from memory, as yt_music's are)
    static KEPT: OnceLock<Mutex<HashMap<String, (Instant, Vec<Yt>)>>> = OnceLock::new();
    let (kept, k) = (KEPT.get_or_init(Default::default), flat(q));
    if let Some((at, r)) = kept.lock().unwrap().get(&k) {
        if at.elapsed() < Duration::from_secs(900) {
            return Ok(r.clone());
        }
    }
    let r = yt_search_ask(q, stale)?;
    let mut m = kept.lock().unwrap();
    if m.len() > 100 {
        m.clear();
    }
    m.insert(k, (Instant::now(), r.clone()));
    Ok(r)
}
fn yt_search_ask(q: &str, stale: &dyn Fn() -> bool) -> Result<Vec<Yt>, String> {
    let html = net::text_unless(&format!("https://www.youtube.com/results?sp=EgIQAQ%253D%253D&search_query={}", net::enc(q)), &[("User-Agent", net::UA), ("Accept-Language", "en-US,en;q=0.9"), ("Cookie", "SOCS=CAI; CONSENT=YES+1")], None, stale)?; // (the cookie skips the EU consent page)
    // (YouTube serves the results in one of two shapes: a JSON data block, or a script variable)
    let block = html.find("id=\"yt-initial-data\"").and_then(|i| { let from = i + html[i..].find('>')? + 1; Some(&html[from..from + html[from..].find("</script>")?]) });
    let var = || html.find("var ytInitialData = ").and_then(|i| { let from = i + "var ytInitialData = ".len(); Some(&html[from..from + html[from..].find(";</script>")?]) });
    Ok(videos(block.or_else(var).ok_or("shape: YouTube's search page changed")?))
}

// the first 12 videos of the page's data, each "videoRenderer" read by itself: the rest of the data (hundreds of KB)
// is never made into a tree. (Those words inside a text would have their quotes escaped: not found.)
fn videos(data: &str) -> Vec<Yt> {
    const KEY: &str = "\"videoRenderer\":";
    let (mut out, mut at) = (Vec::new(), 0);
    while out.len() < 12 {
        let Some(i) = data[at..].find(KEY) else { break };
        at += i + KEY.len();
        let Some(Ok(v)) = serde_json::Deserializer::from_str(&data[at..]).into_iter::<Value>().next() else { continue };
        if let (Some(id), Some(len)) = (v["videoId"].as_str(), v["lengthText"]["simpleText"].as_str()) {
            out.push(Yt { id: id.into(), title: runs(&v["title"]), channel: v["ownerText"]["runs"][0]["text"].as_str().unwrap_or("").into(), dur: secs(len), ..Default::default() });
        }
    }
    out
}

/// What YouTube Music suggests as a search is typed (misspellings mended): up to 8 phrases.
pub fn suggest(q: &str, stale: &dyn Fn() -> bool) -> Result<Suggested, String> {
    let mut c = web_music();
    c["client"]["gl"] = region().into(); // (what's played in the person's own country first, as the search has it)
    Ok(suggested(&ytm_post_unless("music/get_search_suggestions", json!({ "context": c, "input": q }), stale)?, q))
}

/// What YouTube Music suggests for words being typed: how they may go on, and — when they aren't a whole name yet — the
/// songs it would play for them ("chan": Channa Mereya), those the words begin the name, artist or album of. (Their
/// lengths aren't said: the search's own answer has them.)
#[derive(Clone, Default, Debug)]
pub struct Suggested {
    pub words: Vec<String>,
    pub songs: Vec<Yt>,
}
fn suggested(j: &Value, q: &str) -> Suggested {
    let mut out = Suggested::default();
    walk(j, &mut |o| {
        if let Some(s) = o.get("searchSuggestionRenderer") {
            out.words.push(runs(&s["suggestion"]));
            return false;
        }
        let Some(r) = o.get("musicResponsiveListItemRenderer") else { return true };
        let col = |i: usize| runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
        let (title, by) = (col(0), col(1));
        let id = r["flexColumns"][0]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"][0]["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str().or(r["playlistItemData"]["videoId"].as_str());
        if let (Some(id), Some(("Song", by))) = (id, by.split_once(" • ")) {
            let (artist, many) = by.rsplit_once(" • ").map_or((by, 0), |x| (x.0, plays(x.1))); // ("Song • Arijit Singh • 831M plays")
            let art = r["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()).map(|u| art_url(u, 544)).unwrap_or_default();
            out.songs.push(Yt { id: id.into(), title, channel: format!("{artist} - Topic"), artist: artist.into(), album: col(2), art, plays: many, ..Default::default() });
        }
        false
    });
    let begins = |y: &Yt| { let have = words(&format!("{} {} {}", y.title, y.artist, y.album)); words(q).iter().all(|w| have.iter().any(|h| h.starts_with(w))) };
    if out.words.iter().any(|w| same_words(w, q)) {
        out.songs.clear();
    }
    out.songs.retain(|y| begins(y) && !is_modded(&ytm_track(y)));
    out.words.truncate(8);
    out
}

/// How often a song's been played, as YouTube Music says it ("2.7B plays"): a hundred times its power of ten (943); 0 when
/// it isn't said.
fn plays(s: &str) -> u16 {
    let Some(n) = s.trim().strip_suffix(" plays") else { return 0 };
    let (n, by) = [("K", 1e3), ("M", 1e6), ("B", 1e9)].into_iter().find_map(|(u, by)| Some((n.strip_suffix(u)?, by))).unwrap_or((n, 1.));
    n.replace(',', "").parse::<f64>().map_or(0, |x| (100. * (x * by).max(1.).log10()).round() as u16)
}

/// A YouTube Music song as the catalogue's: its label's upload, with its album and cover.
pub fn ytm_track(v: &Yt) -> Track {
    Track { plays: v.plays, id: format!("yt:{}", v.id), yt: v.id.clone(), title: v.title.clone(), artist: v.artist.clone(), album: if v.album.is_empty() { "YouTube Music".into() } else { v.album.clone() }, art: v.art.clone(), dur: v.dur, ..Default::default() }
}

/// A YouTube video as a song. Titles come as "Artist - Song (Official Video)" or "Song - Full | Movie | Cast": the part
/// that names the channel is the artist, else the song is the first part and the channel the artist.
pub fn yt_track(v: &Yt) -> Track {
    let junk = ["official", "music", "lyrics", "lyric", "lyrical", "full", "video", "audio", "visualizer", "hd", "4k"];
    let mut parts: Vec<String> = Vec::new();
    // (split at " - ", " – ", " — " and at "|")
    let c: Vec<char> = v.title.chars().collect();
    let (mut cur, mut i) = (String::new(), 0);
    while i < c.len() {
        let dash = "-–—".contains(c[i]) && i > 0 && c[i - 1].is_whitespace() && i + 1 < c.len() && c[i + 1].is_whitespace();
        if dash || c[i] == '|' {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c[i]);
        }
        i += 1;
    }
    parts.push(cur);
    let parts: Vec<String> = parts.iter().map(|p| clean(p).split_whitespace().filter(|w| !junk.contains(&w.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()))).collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect();
    let chan = v.channel.strip_suffix(" - Topic").or(v.channel.strip_suffix("VEVO")).unwrap_or(&v.channel).trim().to_string();
    let (mut artist, mut name) = (chan.clone(), parts.first().cloned().unwrap_or_else(|| v.title.clone()));
    if parts.len() > 1 && (contains(&parts[0], &chan) || contains(&chan, &parts[0])) {
        (artist, name) = (parts[0].clone(), parts[1].clone());
    }
    // (the junk words are dropped from the title above; a lyric video or visualizer is told by `lyric`, which order_songs reads: not saved)
    let lyric = v.title.split(|c: char| !c.is_alphanumeric()).any(|x| ["lyrics", "lyric", "lyrical", "visualizer", "visualiser"].contains(&x.to_lowercase().as_str()));
    Track { id: format!("yt:{}", v.id), yt: v.id.clone(), title: name, artist, album: "YouTube".into(), art: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.id), dur: v.dur, lyric, ..Default::default() }
}

/// An upload under its uploader's channel, as the catalogue knows the song: its title is that song's name beside that song's
/// artist ("EsDeeKid - 4 Raws" from some channel is 4 Raws by EsDeeKid, not a song called EsDeeKid by the channel; "NF -
/// Intro III" is not "Intro"). `raw`: the video's own title. Remixes and the like stay as they are.
fn credit(mut s: Track, raw: &str, known: &[Track]) -> Track {
    if !is_modded(&s) && !is_modded_name(raw, "", "") {
        // (the title's parts, split at " - ", " – ", " — " and "|" as yt_track does)
        let parts: Vec<String> = raw.replace(" \u{2013} ", " - ").replace(" \u{2014} ", " - ").replace('|', " - ").split(" - ").map(str::to_string).collect();
        // (the same take: "Kesariya (Synthwave)" or "Hello (Part 2)" isn't the original; a long extra, a film's name, isn't a take)
        // ponytail: a take is one or two words; a longer one not in MODDED would pass as the original
        let take_of = |t: &str| Some(take(t)).filter(|w| w.len() <= 2).unwrap_or_default();
        let named = |c: &Track| {
            let art = clean(&first_artist(&c.artist)).to_lowercase();
            !art.is_empty() && !is_modded(c) && !flat(&clean(&c.title)).is_empty() && parts.iter().enumerate().any(|(i, p)| same_words(&clean(p), &clean(&c.title)) && take_of(p) == take_of(&c.title) && parts.iter().enumerate().any(|(j, q)| j != i && has_word(&q.to_lowercase(), &art)))
        };
        if let Some(c) = known.iter().find(|c| named(c)) {
            (s.title, s.artist) = (c.title.clone(), c.artist.clone());
        }
    }
    s
}

// ---------- a search's results ----------

#[derive(Clone, Debug, PartialEq)]
pub enum Top {
    /// The best song, and the list it plays from.
    Song(Track, Vec<Track>),
    /// The artist typed, and one of their covers.
    Artist(Artist, String),
    Album(Album),
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Extra {
    pub head: String,
    pub list: Vec<Track>,
    pub ahead: bool,
}

/// What a search found, as its page lays it out.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Results {
    pub term: String,
    /// What's in so far — YouTube Music's songs mostly, a third of a second after it's asked, or Apple's —, till the rest is.
    pub quick: bool,
    /// Its first song is surely what's typed (firm), and stays first.
    pub sure: bool,
    pub mine: Vec<Track>,
    pub artists: Vec<Artist>,
    pub songs_all: Vec<Track>,
    pub albums: Vec<Album>,
    pub list: Vec<Track>,
    pub label: String,
    pub exact: Option<Artist>,
    pub extra: Vec<Extra>,
    pub top: Option<Top>,
    /// The line under the box.
    pub stat: String,
    /// Songs whose upload the search already found (its label's, at its very length): played with no search of its own.
    pub uploads: Vec<(String, Yt)>,
}

/// The library as a search reads it: kept from one search to the next while it stays the same (find.rs), each song's
/// words split once, on the search's own thread.
pub struct Lib {
    pub tracks: Vec<Track>,
    keys: OnceLock<Vec<String>>,
}
impl Lib {
    pub fn new(tracks: Vec<Track>) -> Lib {
        Lib { tracks, keys: OnceLock::new() }
    }
    // per song " word word word" (a space before each: a word's start is found as " wor"); "" for a song met before
    fn keys(&self) -> &[String] {
        self.keys.get_or_init(|| {
            let mut seen = HashSet::new();
            self.tracks.iter().map(|t| if seen.insert(t.id.as_str()) { words(&format!("{} {} {}", t.title, t.artist, t.album)).iter().flat_map(|w| [" ", w.as_str()]).collect() } else { String::new() }).collect()
        })
    }
}

/// What's on this device that fits what's typed: every word typed, each the start of one of the song's.
pub fn search_library(term: &str, lib: &Lib) -> Vec<Track> {
    let want: Vec<String> = words(term).iter().map(|w| format!(" {w}")).collect();
    if want.is_empty() {
        return Vec::new();
    }
    let begins = want.concat();
    let mut l: Vec<(u8, &Track)> = lib.tracks.iter().zip(lib.keys()).filter(|(_, k)| want.iter().all(|w| k.contains(w.as_str()))).map(|(t, k)| (if !k.starts_with(&begins) { 2 } else if titled(t, term) { 0 } else { 1 }, t)).collect();
    l.sort_by_key(|x| x.0); // (the song called just that first, then those whose name goes on; each kept in the library's order)
    l.into_iter().take(5).map(|x| x.1.clone()).collect()
}
/// The library's songs called just what's typed.
fn mine_named(asked: &str, lib: &Lib) -> Vec<Track> {
    search_library(asked, lib).into_iter().filter(|t| titled(t, asked)).collect()
}

/// While Apple has nothing (yet, or at all): a song of the library's (`own`: those called just what's typed) by someone YouTube
/// Music doesn't list, before its namesakes there.
fn ours(own: &[Track], songs: &[Track], ytm: &[Track]) -> Option<Track> {
    let mine: HashSet<String> = own.iter().flat_map(song_keys).collect();
    own.first().filter(|_| songs.is_empty() && !ytm.is_empty() && !ytm.iter().any(|t| song_keys(t).iter().any(|k| mine.contains(k)))).cloned()
}

/// The words typed name the song YouTube Music puts first, by someone else, and none of its first five are the artist's:
/// the song is meant, not the artist of that name ("levitatng": Dua Lipa's Levitating, not a band called Levitating).
fn song_meant(ytm: &[Track], asked: &str, e: &Artist) -> bool {
    let theirs = |t: &Track| artists_of(&t.artist, true).iter().any(|a| bare(a) == bare(&e.name));
    ytm.first().is_some_and(|t| !is_modded(t) && bare(&clean(&t.title)) == bare(asked)) && !ytm.iter().take(5).any(theirs)
}

fn bare(x: &str) -> String {
    words(x).into_iter().filter(|w| w != "the").collect::<Vec<_>>().join(" ")
}

/// The words typed name this song exactly (no remix of it).
fn titled(s: &Track, asked: &str) -> bool {
    !is_modded(s) && bare(&clean(&s.title)) == bare(asked)
}

/// Apple's songs and those only YouTube Music has, one list: as the whole search shows them, and the first look at it.
/// (`lead`: so many of YouTube Music's go first, in its order — the ones suggested for words still being typed, or firm.
/// `mine`: the library's songs called what's typed, by their keys; none while the words are still being typed.)
fn together(songs: &[Track], ytm: &[Track], lead: usize, asked: &str, mine: Option<&HashSet<String>>) -> Vec<Track> {
    let (place, mut own, mut had) = (places(ytm), only(ytm, songs), HashSet::new());
    // (two of the first by one name — "Levitating", and with DaBaby — where the stores have one: the other stays)
    for y in ytm.iter().take(lead) {
        let k = song_keys(y);
        match songs.iter().find(|s| !had.contains(&s.id) && song_keys(s).iter().any(|x| k.contains(x))) {
            Some(s) => _ = had.insert(s.id.clone()),
            None if own.iter().all(|o| o.id != y.id) => own.push(y.clone()),
            None => {}
        }
    }
    let all = [songs, &own].concat();
    let whose = owners(&all, asked, &place, &played(ytm), mine.unwrap_or(&HashSet::new()));
    let mut l = one_each(ordered(all, asked, &place, &whose));
    // (the song called just what's typed, by whose the name is, before all; one whose name is another's keeps no place)
    let theirs = |s: &Track| mine.and_then(|_| whose.get(&flat(&clean(&s.title)))).map(|w| *w == flat(&first_artist(&s.artist)));
    l.sort_by_key(|s| match theirs(s) {
        Some(true) if titled(s, asked) => 0,
        Some(false) => 1 + lead,
        _ => 1 + song_keys(s).iter().filter_map(|k| place.get(k)).min().map_or(lead, |i| lead.min(*i)),
    });
    l
}
/// How many of YouTube Music's first songs are surely what's typed — every word of it begins one of their name's, their
/// artist's or their album's —: on the screen before Apple's, they keep their places as those come (nothing under a
/// pointer moves away).
fn firm(ytm: &[Yt], asked: &str) -> usize {
    let want: Vec<String> = words(asked).iter().map(|w| format!(" {w}")).collect();
    let has = |t: &Track| { let k = format!(" {}", words(&format!("{} {} {}", t.title, t.artist, t.album)).join(" ")); want.iter().all(|w| k.contains(w.as_str())) };
    ytm.iter().take(5).map(ytm_track).take_while(|t| !is_modded(t) && has(t)).count()
}

/// YouTube Music's songs, those it suggested first (each as its search has it, where it does: with its length).
fn led(hints: &[Yt], ytm: &[Yt]) -> Vec<Yt> {
    hints.iter().map(|h| ytm.iter().find(|y| y.id == h.id).unwrap_or(h)).chain(ytm.iter().filter(|y| hints.iter().all(|h| h.id != y.id))).cloned().collect()
}

/// The songs YouTube Music found too (the label's own upload, its length to the 2 s): that upload kept for when one's
/// played, so it starts with no search of its own; and a song shown by it stays that same row.
fn uploads_of<'a>(songs: impl Iterator<Item = &'a Track>, ytm: &[Yt]) -> Vec<(String, Yt)> {
    let by: Vec<(Vec<String>, &Yt)> = ytm.iter().map(|y| (song_keys(&ytm_track(y)), y)).collect();
    songs.filter(|s| !is_modded(s) && s.yt.is_empty()).filter_map(|s| { let k = song_keys(s); by.iter().find(|(b, y)| (y.dur - s.dur).abs() <= 2. && b.iter().any(|x| k.contains(x))).map(|(_, y)| (s.id.clone(), Yt { cache: true, ..(*y).clone() })) }).collect()
}

/// What's in so far, to look at till the whole is: the songs in the order they'll have there, and what the words seem to
/// name by the songs alone — an artist whose songs are among the first (none called that leading; most of the first
/// theirs: theirs alone, as the whole has them), else the song (for words still being typed, `guess`: the first of them).
#[allow(clippy::too_many_arguments)]
fn first_look(term: &str, asked: &str, lib: &Lib, songs: &[Track], ytm: &[Yt], lead: usize, guess: bool, stat: String) -> Option<Results> {
    let tracks: Vec<Track> = ytm.iter().map(ytm_track).collect();
    let by = |t: &Track| artists_of(&t.artist, true).into_iter().find(|a| bare(a) == bare(asked));
    let theirs = !guess && tracks.iter().take(5).filter(|t| by(t).is_some()).count() > 2;
    let own = if guess { Vec::new() } else { mine_named(asked, lib) };
    let mine: HashSet<String> = own.iter().flat_map(song_keys).collect();
    let is_mine = |s: &Track| song_keys(s).iter().any(|k| mine.contains(k));
    let mut list = together(songs, &tracks, if theirs { tracks.len() } else { lead }, asked, (!guess).then_some(&mine));
    list.splice(0..0, ours(&own, songs, &tracks).filter(|_| !theirs));
    if theirs {
        let mut one = HashSet::new(); // (one of each title, as an artist's page has them)
        list.retain(|t| by(t).is_some() && one.insert(flat(&clean(&t.title))));
    }
    let first = list.first()?;
    let top = match list.iter().take(5).find_map(|t| by(t).map(|a| Artist { name: a.trim().to_string(), hint: clean(&t.title), ..Default::default() })) {
        Some(a) => Top::Artist(a, first.art.clone()),
        None => Top::Song(list.iter().find(|s| !guess && titled(s, asked)).unwrap_or(first).clone(), list.clone()),
    };
    // (not sure of one the library has by another: Apple's word is waited for before its sound is looked for)
    let sure = !guess && lead > 0 && (own.is_empty() || matches!(&top, Top::Song(s, _) if is_mine(s)));
    Some(Results { term: term.into(), quick: true, sure, mine: search_library(term, lib), songs_all: songs.to_vec(), uploads: uploads_of(songs.iter(), ytm), label: "Songs".into(), top: Some(top), list, stat, ..Default::default() })
}

/// A search, start to end: `send` is given the results as they come (what answers first alone, then the whole);
/// `stale` says the box has moved on (nothing more is asked or sent). YouTube Music's answer come after the results
/// were sent without it (past 3 s): they're sent again with its songs — kept by then, so at once (the user's word, 15
/// Dec: "even if i search for a thing which is there it doesn't show" — a song only it has was never shown).
/// `hints`: songs suggested for words still being typed (suggest): on the screen at once, and first in the list. `hold`:
/// typed a moment ago, what's asked waits this much longer for another letter, or Enter.
pub fn run(term: &str, lib: &Lib, hints: &[Yt], hold: (&AtomicBool, Duration), stale: &(dyn Fn() -> bool + Sync), send: &(dyn Fn(Results) + Sync)) {
    if run_once(term, lib, hints, hold, stale, send, false) && !stale() {
        run_once(term, lib, hints, hold, stale, send, true);
    }
}

fn settle((hold, wait): (&AtomicBool, Duration), stale: &dyn Fn() -> bool) {
    let t = Instant::now();
    while hold.load(Relaxed) && !stale() && t.elapsed() < wait {
        std::thread::sleep(Duration::from_millis(10));
    }
}

// a search's two answers with songs in them, whichever comes first
enum In {
    Apple(Apple),
    Music(Result<(Vec<Yt>, String), String>),
}

// (true: YouTube Music answered, but too late for what was sent. `again`: the second time, no first look is sent — the
// whole is on the screen already)
fn run_once(term: &str, lib: &Lib, hints: &[Yt], hold: (&AtomicBool, Duration), stale: &(dyn Fn() -> bool + Sync), send: &(dyn Fn(Results) + Sync), again: bool) -> bool {
    let (failed, heard) = (AtomicBool::new(false), AtomicU8::new(0));
    let (failed, heard) = (&failed, &heard);
    let other = |meant: &str| hints.is_empty() && !meant.is_empty() && !same_words(meant, term); // (a typo, YouTube Music says)
    let (tx, rx) = mpsc::channel();
    let mut late = false;
    std::thread::scope(|sc| {
        let apples = tx.clone();
        sc.spawn(move || {
            settle(hold, stale);
            // (`again`: its songs of the first time, kept — never fewer than are on the screen since)
            let _ = apples.send(In::Apple(ask_apple(term, ALL, failed, &stale, &|| if again { 0 } else { heard.load(Relaxed) })));
        });
        // (YouTube Music given up on after 3 s — Apple's results don't wait longer for it; typed in another script, its
        // answer is the one that knows the song meant: waited on longer. Come later: run sends them all again)
        sc.spawn(move || {
            if !hints.is_empty() {
                settle(hold, stale); // (the song wanted is on the screen already, most likely; else asked without a wait)
            }
            let r = yt_music_unless(term, stale);
            if let Some((_, meant)) = r.as_ref().ok().filter(|x| !x.0.is_empty()) {
                heard.store(1 + other(meant) as u8, Relaxed);
            }
            let _ = tx.send(In::Music(r));
        });
        let mut lead = hints.len(); // (the songs that keep their places from the first look on: together)
        let look = |asked: &str, songs: &[Track], ytm: &[Yt], lead: usize, stat: String| {
            if let Some(r) = Some(ytm).filter(|_| !again && !stale()).and_then(|ytm| first_look(term, asked, lib, songs, &led(hints, ytm), lead, !hints.is_empty(), stat)) {
                send(r);
            }
        };
        if !hints.is_empty() {
            look(term, &[], &[], lead, "● searching".into());
        }
        // (whichever answers first is on the screen at once — YouTube Music, mostly: a third of a second, where Apple takes
        // one —, and again with the other's songs put in. Words read as a typo: Apple's, for them as typed, aren't —
        // they're asked again below, by what was meant)
        let (mut apple, mut music, mut right) = (None, None, None);
        while apple.is_none() {
            match rx.recv() {
                Ok(In::Apple(x)) => apple = Some(x),
                Ok(In::Music(r)) => music = Some(r),
                Err(_) => break,
            }
            let (ytm, meant) = music.as_ref().and_then(|r| r.as_ref().ok()).map_or((&[][..], ""), |x| (x.0.as_slice(), x.1.as_str()));
            let typo = other(meant) && apple.as_ref().is_none_or(|a: &Apple| a.m < 1.);
            let asked = if typo { meant } else { term };
            if apple.is_none() {
                lead = lead.max(firm(ytm, asked));
                if typo {
                    let m = meant.to_string();
                    right = Some(sc.spawn(move || ask_apple(&m, ALL, failed, &stale, &|| 1))); // (Apple's by what was meant, now)
                }
            }
            if !(typo && apple.is_some()) {
                look(asked, apple.as_ref().map_or(&[], |a| &a.songs), ytm, lead, "● searching".into());
            }
        }
        let Apple { mut songs, mut m, mut artists, mut albums } = apple.unwrap_or_default();
        // (an artist typed by name: all their songs asked for the moment the artist's known, not after the rest)
        let early = artists.iter().filter(|_| !stale()).find(|a| bare(&a.name) == bare(term)).cloned().map(|a| { let b = a.clone(); (a, sc.spawn(move || quiet(artist_songs(&b), failed))) });
        let mut missing = ""; // (why YouTube's songs aren't among them: said with how many there are)
        let music = music.or_else(|| match rx.recv_timeout(Duration::from_secs(if other_script(term) { 6 } else { 3 })) {
            Ok(In::Music(r)) => Some(r),
            _ => None,
        });
        let (ytm, corrected) = match music {
            Some(Ok(x)) => x,
            r => {
                late = r.is_none();
                missing = match &r {
                    Some(Err(e)) if e == net::LIMITED => "YouTube is slowing this connection down: its songs are missing for now",
                    Some(Err(_)) => "YouTube didn't answer: its songs are missing",
                    _ => "YouTube's songs come in a moment",
                };
                failed.store(true, Relaxed);
                Default::default()
            }
        };
        let ytm = led(hints, &ytm);
        let ytm_tracks: Vec<Track> = ytm.iter().map(ytm_track).collect();
        if stale() {
            return;
        }
        // A typo: Apple's search finds only the words as typed, YouTube Music's says what was meant ("levitatng" →
        // "levitating"). Apple's again, by that.
        let fixed = if other(&corrected) && m < 1. { corrected.clone() } else { String::new() };
        if !fixed.is_empty() {
            // (YouTube Music's songs are for what was meant already: shown at once, Apple's on their way)
            look(&fixed, &[], &ytm, lead, format!("● searching | showing results for “{fixed}”"));
            Apple { songs, m, artists, albums } = right.take().map_or_else(|| ask_apple(&fixed, ALL, failed, &stale, &|| 1), |h| h.join().unwrap_or_default());
        }
        let asked = if fixed.is_empty() { term } else { fixed.as_str() };
        // (the artist typed isn't among those Apple gave with the songs, and the first songs are by one of that very name:
        // asked for by itself)
        let is_typed = |a: &str| bare(a) == bare(asked);
        if hints.is_empty() && !artists.iter().any(|a| is_typed(&a.name)) && ytm_tracks.iter().take(5).any(|t| artists_of(&t.artist, true).iter().any(|a| is_typed(a))) {
            artists.extend(artists_unless(asked, failed, &stale));
        }
        // Typed in another script (Hindi, Arabic, Chinese...): Apple has the original under its Latin name ("Tum Hi Ho")
        // and found only covers named as typed. YouTube Music knows the song meant: its first, looked up at Apple by that
        // name, goes first, and is the top result.
        let top = ytm_tracks.iter().find(|t| !is_modded(t)).cloned(); // (its first song that is no remix or the like)
        let own = if hints.is_empty() { mine_named(asked, lib) } else { Vec::new() };
        let mine: HashSet<String> = own.iter().flat_map(song_keys).collect();
        let theirs = ytm_tracks.iter().take(5).filter(|t| artists_of(&t.artist, true).iter().any(|a| is_typed(a))).count() > 2; // (as first_look)
        let ours = ours(&own, &songs, &ytm_tracks).filter(|_| !theirs);
        let is_meant = |s: &Track| top.as_ref().is_some_and(|t| !is_modded(s) && same_words(&clean(&s.title), &clean(&t.title)) && flat(&s.artist).contains(&flat(&first_artist(&t.artist))));
        let mut meant: Option<Track> = None;
        // (or in Latin, when YouTube Music's first song is named just as typed and Apple has it by no one of that name — "4 raws":
        // Apple lists a dozen covers with the title, the real song, EsDeeKid's, only here: that one first — unless the name is
        // clearly someone else's: owners)
        let whose = |t: &Track| owners(&[&songs[..], &ytm_tracks].concat(), asked, &places(&ytm_tracks), &played(&ytm_tracks), &mine).get(&flat(&clean(&t.title))).is_none_or(|w| *w == flat(&first_artist(&t.artist)));
        if let Some(t) = top.as_ref().filter(|t| ours.is_none() && !is_modded(t) && (other_script(term) || bare(&clean(&t.title)) == bare(asked) && !songs.iter().any(|s| is_meant(s)) && whose(t))) {
            let mut orig: Vec<Track> = songs.iter().filter(|s| is_meant(s)).cloned().collect();
            if orig.is_empty() {
                orig = search_songs(&format!("{} {}", clean(&t.title), t.artist), failed).0.into_iter().filter(|s| is_meant(s)).collect();
            }
            if stale() {
                return;
            }
            songs = [orig.clone(), songs.into_iter().filter(|s| !orig.iter().any(|o| o.id == s.id)).collect()].concat();
            meant = Some(orig.first().cloned().unwrap_or_else(|| t.clone()));
        }
        // YouTube Music's songs that Apple doesn't have (or not by that name): among Apple's, by the same measure
        let (extra, extra_m) = rank_songs(only(&ytm_tracks, &songs), asked);
        let place = places(&ytm_tracks);
        // the search is an artist's name (a leading "the" optional, so "weeknd" finds The Weeknd): all of that artist's songs
        let first25 = |id: u64| songs.iter().take(25).any(|s| s.artist_id == id);
        let mut exact = artists.iter().find(|a| bare(&a.name) == bare(asked)).cloned();
        // (an album of that very name, by an artist whose songs came up — "future nostalgia": the album, not a band)
        let strip = |n: &str| { let l = n.to_ascii_lowercase(); n[..n.len() - if l.ends_with(" - single") { 9 } else if l.ends_with(" - ep") { 5 } else { 0 }].to_string() };
        let album_hit = albums.iter().find(|a| bare(&strip(&a.name)) == bare(asked) && first25(a.artist_id)).cloned();
        if exact.as_ref().is_some_and(|e| album_hit.is_some() && !first25(e.id)) {
            exact = None;
        }
        // (nor one called just what's typed so far, where songs were suggested for it: "arijit")
        if !hints.is_empty() || exact.as_ref().is_some_and(|e| song_meant(&ytm_tracks, asked, e)) {
            exact = None;
        }
        // an artist typed: shown at once with their songs the search found (their full list takes ~2 s more), then again
        // with all of them
        let soon: Vec<Track> = exact.as_ref().map_or(Vec::new(), |e| songs.iter().filter(|s| s.artist_id == e.id).cloned().collect());
        let mut full = match (&exact, early) {
            (Some(e), Some((a, h))) if a.id == e.id => Some(h),
            (Some(e), _) => { let e = e.clone(); Some(sc.spawn(move || quiet(artist_songs(&e), failed))) }
            _ => None,
        };
        let stages: &[bool] = if !again && soon.len() >= 4 && full.as_ref().is_some_and(|h| !h.is_finished()) { &[true, false] } else { &[false] };
        for &quick in stages {
            let all: Vec<Track> = if quick { soon.clone() } else { full.take().map_or(Vec::new(), |h| h.join().unwrap_or_default()) };
            if stale() {
                return;
            }
            let uploads = uploads_of(songs.iter().chain(&all), &ytm);
            let ex = if all.is_empty() { None } else { exact.clone() };
            // artists: the one named, or ones whose songs came up — not just any whose name has the word in it
            let arts: Vec<Artist> = artists.iter().filter(|a| Some(*a) == ex.as_ref() || first25(a.id)).cloned().collect();
            // (YouTube Music's own order counts: its search knows what's played; the song meant, typed in another script, first)
            let mut list = together(&songs, &ytm_tracks, lead, asked, hints.is_empty().then_some(&mine));
            list.splice(0..0, ours.clone());
            if let Some(m) = &meant {
                if !list.iter().any(|s| is_meant(s)) {
                    list.insert(0, m.clone()); // (the song meant, found only on YouTube Music: first in Songs, not under Apple's covers)
                }
                list.sort_by_key(|s| !is_meant(s));
            }
            let mut label = "Songs".to_string();
            if let Some(e) = &ex {
                // (most played first: YouTube Music's own order for the artist, those only it has among them — a release only
                // it carries, a film's song Apple has under its composer —, then the store's)
                let theirs = only(&ytm_tracks, &all).into_iter().filter(|y| artists_of(&y.artist, true).iter().any(|a| bare(a) == bare(&e.name)));
                let mut l: Vec<(usize, Track)> = originals_first(all.clone()).into_iter().chain(theirs).enumerate().map(|(i, s)| (if is_modded(&s) { None } else { song_keys(&s).iter().filter_map(|k| place.get(k)).min().copied() }.unwrap_or(1000 + i), s)).collect();
                l.sort_by_key(|x| x.0);
                list = l.into_iter().map(|x| x.1).collect();
                label = format!("All songs by {}", e.name);
            }
            // (albums by the artists of the songs found, in their songs' order; karaoke, tribute and cover albums left out)
            let mut by: HashMap<u64, usize> = HashMap::new();
            for (i, s) in list.iter().enumerate() {
                by.entry(s.artist_id).or_insert(i);
            }
            let mut al: Vec<(usize, Album)> = albums.iter().filter(|a| !is_modded_name(&a.name, &a.name, &a.artist)).cloned().enumerate().map(|(i, a)| (by.get(&a.artist_id).copied().unwrap_or(1000) * 100 + i, a)).collect();
            al.sort_by_key(|x| x.0);
            let mut out = Results { term: term.into(), quick, mine: search_library(term, lib), artists: arts, songs_all: songs.clone(), albums: al.into_iter().map(|x| x.1).collect(), label, exact: ex.clone(), uploads, ..Default::default() };
            // other songs matching the words too (say, songs titled like the artist)
            if let Some(e) = &ex {
                let others: Vec<Track> = one_each(originals_first(songs.iter().filter(|s| s.artist_id != e.id).cloned().collect())).into_iter().take(10).collect();
                if !others.is_empty() {
                    out.extra.push(Extra { head: "Other songs".into(), list: others, ahead: false });
                }
            }
            // the top result: the artist typed; else the best song (one named exactly as typed beats an album of that name)
            let finish = |mut out: Results, more: &[Track]| {
                let n = list.len() + more.len();
                let named = if meant.is_some() || !hints.is_empty() { None } else { list.iter().find(|s| titled(s, asked)).cloned() };
                let best = if ex.is_some() { None } else { meant.as_ref().and_then(|_| list.iter().find(|s| is_meant(s)).cloned()).or(named.clone()).or(list.first().cloned()).or(more.first().cloned()) };
                out.top = match (&ex, album_hit.as_ref().filter(|_| ex.is_none() && named.is_none() && meant.is_none() && hints.is_empty()), best) {
                    (Some(e), ..) => Some(Top::Artist(e.clone(), list.first().map_or(String::new(), |s| s.art.clone()))),
                    (None, Some(a), _) => Some(Top::Album(a.clone())),
                    (None, None, Some(b)) => Some(Top::Song(b, if list.is_empty() { more.to_vec() } else { list.clone() })),
                    _ => None,
                };
                let note = if fixed.is_empty() { String::new() } else { format!(" | showing results for “{fixed}”") };
                out.stat = if n > 0 { format!("{n} song{}{note} | {}", if n == 1 { "" } else { "s" }, if missing.is_empty() { "full songs" } else { missing }) } else if missing.contains("slowing") { format!("{missing}. Try again in a few minutes.") } else if failed.load(Relaxed) { "Couldn't reach search: check your internet.".into() } else { format!("Nothing{note}. Try another spelling.") };
                out.list = list.clone();
                out
            };
            // Still few songs, or none that really match what was typed: YouTube has nearly everything else. (What's found
            // shown meanwhile — its page takes a second or two more —, unless it'd lead to what YouTube finds: waited for)
            let want_more = ex.is_none() && (list.len() < 10 || hints.is_empty() && m.max(extra_m) < 0.6);
            let early = want_more && !(m < 0.4 && extra.is_empty()) && !stale();
            if early {
                send(finish(out.clone(), &[]));
            }
            let mut more = Vec::new();
            if want_more {
                let seen: HashSet<String> = songs.iter().chain(&extra).flat_map(song_keys).collect();
                let known: Vec<Track> = songs.iter().chain(&ytm_tracks).filter(|s| !is_modded(s)).cloned().collect();
                if stale() {
                    return;
                }
                more = order_songs(yt_search_unless(asked, stale).unwrap_or_default().iter().map(|v| credit(yt_track(v), &v.title, &known)).filter(|s| !ytm_tracks.iter().any(|y| y.yt == s.yt) && !seen.contains(&song_key(s))).collect(), asked, &HashMap::new());
                if stale() {
                    return;
                }
                if !more.is_empty() {
                    // (weak matches till now: these first)
                    let x = Extra { head: if list.is_empty() { "Found on YouTube" } else { "More on YouTube" }.into(), list: more.clone(), ahead: m < 0.4 && extra.is_empty() };
                    out.extra.insert(if x.ahead { 0 } else { out.extra.len() }, x);
                }
            }
            if !early || !more.is_empty() {
                send(finish(out, &more));
            }
        }
    });
    late && matches!(rx.try_recv(), Ok(In::Music(Ok(_))))
}

#[cfg(test)]
mod tests {
    use super::*;

    // the library's matches, the same songs in the same order as when every song's words were split at each search
    // five scripts: Apple is asked for what was typed, letter for letter (no net in a test: the term is what's checked)
    #[test]
    fn another_scripts_words_go_as_typed() {
        for typed in ["\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", "\u{bd04}\u{b0a0} \u{adf8}\u{b9ac}\u{c6c0}", "\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd} \u{baa}\u{bbe}\u{b9f}\u{bb2}\u{bcd}", "\u{43a}\u{438}\u{43d}\u{43e} \u{439}\u{43e}\u{434}", "\u{924}\u{941}\u{92e} \u{939}\u{940} \u{939}\u{94b}"] {
            assert!(other_script(typed), "{typed}");
            assert_eq!(apple_words(typed).join(" "), typed);
        }
        assert_eq!(apple_words("Tum Hi Ho!").join(" "), "tum hi ho");
    }

    #[test]
    fn the_videos_are_read_as_by_the_whole_tree() {
        let v = |i: usize, len: bool| {
            let mut r = json!({ "videoId": format!("v{i}"), "title": { "runs": [{ "text": "a \"videoRenderer\": " }, { "text": i.to_string() }] }, "ownerText": { "runs": [{ "text": "c" }] } });
            if len {
                r["lengthText"] = json!({ "simpleText": "3:05" });
            }
            json!({ "videoRenderer": r })
        };
        let items: Vec<Value> = (0..20).map(|i| v(i, i % 5 != 1)).collect();
        let shelf = json!({ "shelfRenderer": { "content": { "verticalListRenderer": { "items": [v(100, true)] } } } });
        let data = json!({ "contents": { "primaryContents": [{ "items": [items[0].clone(), shelf] }, { "items": items[1..].to_vec() }], "secondaryContents": {} } });
        let mut tree = Vec::new();
        walk(&data, &mut |o| {
            if let Some(v) = o.get("videoRenderer").filter(|v| v["lengthText"].is_object() && tree.len() < 12) {
                tree.push((v["videoId"].as_str().unwrap().to_string(), runs(&v["title"])));
            }
            true
        });
        let got = videos(&data.to_string());
        assert_eq!(got.iter().map(|y| (y.id.clone(), y.title.clone())).collect::<Vec<_>>(), tree);
        assert_eq!((got.len(), got[0].dur, got[0].channel.as_str()), (12, 185., "c"));
    }

    #[test]
    fn the_library_is_searched_as_before() {
        fn before(term: &str, lib: &[Track]) -> Vec<Track> {
            let want = words(term);
            if want.is_empty() {
                return Vec::new();
            }
            let mut seen = HashSet::new();
            let mut l: Vec<&Track> = lib.iter().filter(|t| seen.insert(t.id.clone())).filter(|t| { let have = words(&format!("{} {} {}", t.title, t.artist, t.album)); want.iter().all(|w| have.iter().any(|x| x.starts_with(w.as_str()))) }).collect();
            // (the song called just that first, then those that begin with it)
            l.sort_by_key(|t| if titled(t, term) { 0 } else if words(&format!("{} {} {}", t.title, t.artist, t.album)).join(" ").starts_with(&want.join(" ")) { 1 } else { 2 });
            l.into_iter().take(5).cloned().collect()
        }
        const W: [&str; 12] = ["Night", "Drive", "Éclair", "ΟΔΟΣ", "Tum", "Hi", "Ho", "4", "Raws", "(Live)", "ＷＩＤＥ", "don't"];
        for n in [5000usize, 23000] {
            let tracks: Vec<Track> = (0..n).map(|i| Track { id: format!("s{}", i % (n - n / 10)), title: format!("{} {} {i}", W[i % 12], W[i / 12 % 12]), artist: W[i / 7 % 12].into(), album: W[i / 31 % 12].into(), ..Default::default() }).collect();
            let lib = Lib::new(tracks.clone());
            for q in ["", " ", "n", "night", "NIGHT dri", "eclair", "οδοσ", "tum hi ho", "4 raw", "live", "wide", "don t", "ight", "zzz", "49", "drive 4999", "night night", "t h"] {
                assert_eq!(search_library(q, &lib), before(q, &tracks), "{q} of {n}");
            }
        }
    }

    fn t(title: &str, artist: &str, album: &str, dur: f64) -> Track {
        Track { id: format!("{title}|{artist}|{album}"), title: title.into(), artist: artist.into(), album: album.into(), dur, ..Default::default() }
    }

    #[test]
    fn names_are_read_as_the_page_reads_them() {
        assert_eq!(words("Beyoncé — Déjà Vu (feat. JAY-Z)"), ["beyonce", "deja", "vu", "feat", "jay", "z"]);
        assert_eq!(clean("Blinding Lights (Remix) [feat. X]"), "Blinding Lights");
        assert_eq!(clean("Song - Live at Wembley"), "Song");
        assert_eq!(clean("Semi-Charmed Life"), "Semi-Charmed Life");
        assert_eq!(clean("Open (bracket"), "Open (bracket");
        assert_eq!(first_artist("Pritam, Arijit Singh & Someone"), "Pritam");
        assert_eq!(artists_of("A feat. B x C and D", true), ["A", "B", "C", "D"]);
        assert_eq!(artists_of("Florence and the Machine", false), ["Florence and the Machine"]);
        // (only a name's extras make it another version)
        assert!(is_modded_name("Dynamite (Live)", "", "") && is_modded_name("Blinding Lights - Remix", "", "") && is_modded_name("Idol (Inst.)", "", ""));
        assert!(!is_modded_name("Live Forever", "", "") && !is_modded_name("Hello (Radio Edit)", "", "") && !is_modded_name("Yesterday - Remastered 2009", "", ""));
        assert!(is_modded_name("Hello", "Karaoke Hits", "") && is_modded_name("Hello", "", "Kidz Bop Kids") && is_modded_name("アイドル (カラオケ)", "", ""));
        assert!(other_script("तुम ही हो") && !other_script("Beyoncé 2024") && same_script("Idol", "Dynamite") && !same_script("アイドル", "Idol"));
        assert_eq!(art_url("https://is1.mzstatic.com/x/100x100bb.jpg", 300), "https://is1.mzstatic.com/x/300x300bb.jpg");
        assert_eq!(art_url("https://lh3.googleusercontent.com/abc=w60-h60-l90-rj", 600), "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj");
        assert_eq!(art_url("https://i.ytimg.com/vi/x/hqdefault.jpg", 120), "https://i.ytimg.com/vi/x/mqdefault.jpg");
        assert_eq!(secs("1:02:03"), 3723.);
    }

    // what's suggested for words still being typed: the songs they begin, a playlist or a video left out, none for a
    // whole name; and those lead the list, each with its length once the search has it
    #[test]
    fn suggested_songs_lead_the_list() {
        let col = |r: Value| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": r } } });
        let item = |id: &str, title: &str, by: &str, al: &str| json!({ "musicResponsiveListItemRenderer": { "flexColumns": [col(json!([{ "text": title, "navigationEndpoint": { "watchEndpoint": { "videoId": id } } }])), col(json!([{ "text": by }])), col(json!([{ "text": al }]))] } });
        let phrase = |s: &str| json!({ "searchSuggestionRenderer": { "suggestion": { "runs": [{ "text": s }] } } });
        let j = json!({ "contents": [
            { "searchSuggestionsSectionRenderer": { "contents": [phrase("channa mereya"), phrase("chandigarh waliye")] } },
            { "searchSuggestionsSectionRenderer": { "contents": [
                item("a", "Channa Mereya (From \"Ae Dil Hai Mushkil\")", "Song • Arijit Singh • 831M plays", "Ae Dil Hai Mushkil"),
                item("b", "Woh Ladki Jo", "Song • Abhijeet • 290M plays", "Baadshah"),
                item("c", "Chand Sifarish", "Song • Shaan & Kailash Kher • 1.2B plays", "Fanaa"),
                item("d", "Channa Mereya Without Music", "Video • 774K views", ""),
                item("e", "Channa Mereya (Slowed)", "Song • Someone • 6.6M plays", "Channa Mereya (Slowed)")] } }] });
        let s = suggested(&j, "chan");
        assert_eq!(s.words, ["channa mereya", "chandigarh waliye"]);
        assert_eq!(s.songs.iter().map(|y| (y.id.as_str(), y.artist.as_str(), y.plays)).collect::<Vec<_>>(), [("a", "Arijit Singh", 892), ("c", "Shaan & Kailash Kher", 908)]);
        assert_eq!(["2.7B plays", "47K plays", "857 plays", "3:24", ""].map(plays), [943, 467, 293, 0, 0]);
        assert!(suggested(&j, "Channa Mereya").songs.is_empty());
        let found = [Yt { id: "x".into(), title: "Chan".into(), artist: "Who".into(), dur: 200., ..Default::default() }, Yt { dur: 215., ..s.songs[1].clone() }];
        let ytm = led(&s.songs, &found);
        assert_eq!(ytm.iter().map(|y| (y.id.as_str(), y.dur)).collect::<Vec<_>>(), [("a", 0.), ("c", 215.), ("x", 200.)]);
        let tracks: Vec<Track> = ytm.iter().map(ytm_track).collect();
        let apples = [t("Chan", "Another", "Chan", 180.), t("Channa Mereya", "Pritam & Arijit Singh", "Ae Dil Hai Mushkil", 289.)];
        let l = together(&apples, &tracks, 2, "chan", None);
        assert_eq!(l.iter().take(2).map(|t| (t.title.as_str(), t.dur)).collect::<Vec<_>>(), [("Channa Mereya", 289.), ("Chand Sifarish", 215.)]);
        assert_eq!(l.len(), 4);
        // (two of them by one name, one of the two at Apple's: both stay, in their places)
        let two = [t("Levitating", "Dua Lipa", "", 0.), t("Levitating (feat. DaBaby)", "Dua Lipa", "", 0.), t("Levi", "Who", "", 200.)];
        let names = |apples: &[Track]| together(apples, &two, 2, "levi", None).iter().take(2).map(|t| t.title.clone()).collect::<Vec<_>>();
        assert_eq!(names(&[]), ["Levitating", "Levitating (feat. DaBaby)"]);
        assert_eq!(names(&[t("Jump", "Levi", "", 100.), t("Levitating", "Dua Lipa", "Future Nostalgia", 203.)]), ["Levitating", "Levitating (feat. DaBaby)"]);
    }

    #[test]
    fn songs_are_ranked_and_listed_once() {
        let list = vec![t("Hello (Live)", "Adele", "Live", 300.), t("Hello", "Somebody Else", "Covers of note", 290.), t("Hello", "Adele", "25", 295.), t("Hello", "Adele", "25 (Deluxe)", 295.4), t("Hello", "Adele", "Hello - Single", 296.), t("Goodbye", "Adele", "25", 200.)];
        let (ranked, m) = rank_songs(list.clone(), "hello adele");
        assert_eq!(m, 1.);
        assert_eq!(ranked.last().unwrap().title, "Goodbye");
        // (Adele has it on three releases: hers lead, the live take and the other artist's follow; then one of each)
        let first = one_each(originals_first(list));
        assert_eq!(first.iter().map(|s| (s.title.as_str(), s.artist.as_str())).collect::<Vec<_>>(), [("Hello", "Adele"), ("Goodbye", "Adele"), ("Hello (Live)", "Adele"), ("Hello", "Somebody Else")]);
        assert_eq!(song_key(&t("Tum Hi Ho (From \"Aashiqui 2\")", "Arijit Singh & Mithoon", "", 0.)), "tum hi ho|arijit singh");
        let lib = [t("Night Drive", "Neon", "", 1.), t("Drive", "The Cars", "", 1.)];
        assert_eq!(search_library("dri ne", &Lib::new(lib.to_vec())).len(), 1);
        // (a video's title: the part that names the channel is the artist)
        let v = yt_track(&Yt { id: "abcdefghijk".into(), title: "Arijit Singh - Tum Hi Ho (Official Video) | Aashiqui 2".into(), channel: "Arijit Singh".into(), dur: 262., ..Default::default() });
        assert_eq!((v.title.as_str(), v.artist.as_str(), v.id.as_str()), ("Tum Hi Ho", "Arijit Singh", "yt:abcdefghijk"));
    }

    // the order for a few result lists, as the store gives them (covers and re-recordings among the first)
    #[test]
    fn the_original_comes_first() {
        let names = |l: Vec<Track>| one_each(l).iter().map(|s| format!("{} - {}", s.artist, s.title)).collect::<Vec<_>>();
        let none = HashMap::new();
        let list = vec![
            t("Blinding Lights", "Kidz Bop Kids", "Kidz Bop 2021", 200.), t("Blinding Lights (Piano Version)", "Somebody", "Piano Covers", 190.), t("Blinding Lights", "Cover Band", "Hits", 201.),
            t("Blinding Lights (Sped Up)", "The Weeknd", "Sped Up", 150.), t("Blinding Lights", "The Weeknd", "After Hours", 200.), t("Blinding Lights", "The Weeknd", "Blinding Lights - Single", 200.), t("Blinding Lights - Remix", "The Weeknd", "Remixes", 210.),
        ];
        let l = names(order_songs(list.clone(), "blinding lights", &none));
        assert_eq!(l[0], "The Weeknd - Blinding Lights");
        // (his own other versions next; then the strangers')
        assert!(l[1..3].iter().all(|x| x.starts_with("The Weeknd")), "{l:?}");
        // (one release of each, no count to tell: YouTube Music's first is the original)
        let list = vec![t("Hello", "Cover Girl", "Covers", 295.), t("Hello", "Adele", "25", 295.), t("Hello", "Lionel Richie", "Can't Slow Down", 270.)];
        let place = HashMap::from([(song_key(&list[1]), 0), (song_key(&list[2]), 1)]);
        assert_eq!(names(order_songs(list.clone(), "hello", &place))[..2], ["Adele - Hello", "Lionel Richie - Hello"]);
        // (the artist typed: not held back by another's version of the title)
        assert_eq!(names(order_songs(list.clone(), "hello lionel richie", &place))[0], "Lionel Richie - Hello");
        // (asked for: the remix first)
        let l = names(order_songs(vec![t("Blinding Lights", "The Weeknd", "After Hours", 200.), t("Blinding Lights", "The Weeknd", "Single", 200.), t("Blinding Lights - Remix", "The Weeknd", "Remixes", 210.)], "blinding lights remix", &none));
        assert_eq!(l[0], "The Weeknd - Blinding Lights - Remix");
        // (the same title by two artists, a store's order alone: the one on many more releases)
        let l = names(order_songs([vec![t("Stay", "Someone", "S", 1.)], ["Unapologetic", "Unapologetic (Deluxe)", "Stay - Single", "The Hits"].map(|al| t("Stay", "Rihanna", al, 1.)).to_vec()].concat(), "stay", &none));
        assert_eq!(l[0], "Rihanna - Stay");
    }

    // a name typed alone (the user's word, 29 Dec: "One Dance" showed a cover few know): Apple's first, on three releases,
    // over the cover YouTube Music lists first; the library's own while Apple's aren't in; a song only YouTube Music has
    // over Apple's covers of it
    #[test]
    fn a_name_is_the_song_of_whom_the_most_speaks_for() {
        let yt = |id: &str, title: &str, by: &str| Track { id: format!("yt:{id}"), yt: id.into(), ..t(title, by, "YouTube Music", 147.) };
        let drake = |al: &str| t("One Dance (feat. Wizkid & Kyla)", "Drake", al, 173.);
        let apples = [drake("Views"), drake("Views (Deluxe)"), t("One Dance - Slowed + Reverb", "Slo", "S", 174.), drake("One Dance - Single"), t("One Dance", "Emie", "One Dance - Single", 221.), t("One Dance", "SHRK & Shiloh Dynasty", "Sad Hours - EP", 147.)];
        let ytm = [yt("a", "One Dance", "SHRK & Shiloh Dynasty"), yt("b", "ONE DANCE- PHONK", "Driftmane, Phxntom & Tazzy"), yt("c", "Just One Dance", "Caro Emerald"), yt("d", "One Dance", "LRN Slime & Shiloh Dynasty")];
        let none = HashSet::new();
        let by = |l: &[Track]| l.iter().map(|s| s.artist.clone()).collect::<Vec<_>>();
        for lead in [0, 1, 4] {
            let l = together(&apples, &ytm, lead, "one dance", Some(&none));
            assert_eq!(l[0].artist, "Drake", "{:?}", by(&l));
            assert_eq!(l.last().map(|s| is_modded(s)), Some(true));
        }
        // (while only YouTube Music has answered, the library has Drake's: that one)
        let raw: Vec<Yt> = ytm.iter().map(|s| Yt { id: s.yt.clone(), title: s.title.clone(), artist: s.artist.clone(), dur: s.dur, ..Default::default() }).collect();
        let lib = Lib::new(vec![t("One Dance - Nightcore", "Someone", "", 100.), t("One Two Three Four (Get On The Dance Floor)", "Vishal", "", 200.), t("One Dance", "Drake", "", 173.)]);
        let look = |songs: &[Track], lib: &Lib| match first_look("one dance", "one dance", lib, songs, &raw, 4, false, String::new()) { Some(Results { top: Some(Top::Song(s, _)), sure, mine, .. }) => (s.artist, sure, mine.first().map_or(String::new(), |m| m.artist.clone())), _ => panic!() };
        assert_eq!(look(&[], &lib), ("Drake".into(), true, "Drake".into()));
        assert_eq!(look(&apples, &lib).0, "Drake");
        // (nobody has answered: nothing to look at yet, not the library's song alone)
        assert!(first_look("one dance", "one dance", &lib, &[], &[], 0, false, String::new()).is_none());
        assert_eq!(look(&[], &Lib::new(Vec::new())).0, "SHRK & Shiloh Dynasty");
        // (Apple has covers of it alone, each by someone else: YouTube Music's first is the song)
        let covers: Vec<Track> = ["A", "B", "C", "D"].iter().map(|a| t("4 Raws", a, a, 150.)).collect();
        let whose = |mine: &HashSet<String>, n: u16| owners(&[&covers[..], &[yt("e", "4 Raws", "EsDeeKid")]].concat(), "4 raws", &HashMap::from([("4 raws|esdeekid".to_string(), 0)]), &HashMap::from([("4 raws|esdeekid".to_string(), n)]), mine)["4 raws"].clone();
        assert_eq!((whose(&none, 0), whose(&none, 810)), ("esdeekid".into(), "esdeekid".into()));
        let b = HashSet::from(["4 raws|b".to_string()]);
        assert_eq!((whose(&b, 0), whose(&b, 810)), ("b".into(), "esdeekid".into())); // (the library's own before it — not before a hit)
        // (its covers played a hundred million times, Drake's not on YouTube Music's list: still Drake's; and the most played
        // of two known songs of one name)
        let dated = |s: &Track, out: u16| Track { out, ..s.clone() };
        let apples: Vec<Track> = apples.iter().map(|s| dated(s, if s.artist == "Drake" { 2016 * 12 + 4 } else { 2022 * 12 })).collect();
        let covers: Vec<Track> = ytm.iter().map(|s| Track { plays: 800, ..s.clone() }).collect();
        assert_eq!(together(&apples, &covers, 4, "one dance", Some(&none))[0].artist, "Drake");
        let two = [t("Vampire", "Dominic Fike", "A", 186.), t("Vampire", "Dominic Fike", "B", 186.), t("vampire", "Olivia Rodrigo", "GUTS", 220.)];
        let heard = [Track { plays: 760, ..yt("f", "Vampire", "Dominic Fike") }, Track { plays: 890, ..yt("g", "vampire", "Olivia Rodrigo") }];
        assert_eq!(together(&two, &heard, 2, "vampire", Some(&none))[0].artist, "Olivia Rodrigo");
    }

    // well-known songs typed by name alone, on Apple's own answers (NETHERFLOW_HITS: a folder of them, never in the repo), with
    // YouTube Music right, silent, or led by a cover: how many are in the box
    #[test]
    #[ignore]
    fn known_songs_are_in_the_box() {
        let Ok(dir) = std::env::var("NETHERFLOW_HITS") else { return };
        let list = std::fs::read_to_string(format!("{dir}/list.txt")).unwrap();
        let (mut n, mut good) = (0, [[0; 2]; 7]);
        for (i, line) in list.lines().filter(|l| l.contains('|')).enumerate() {
            let (name, by) = line.split_once('|').unwrap();
            let Ok(text) = std::fs::read_to_string(format!("{dir}/in/{i:03}.json")) else { continue };
            let v: Value = serde_json::from_str(&text).unwrap();
            let mut seen = HashSet::new();
            let raw: Vec<Track> = v["results"].as_array().unwrap().iter().filter(|x| x["wrapperType"] == "track").filter_map(song).filter(|s| seen.insert(s.id.clone())).collect();
            let songs = rank_songs(raw, name).0;
            let right = |s: &Track| artists_of(&s.artist, true).iter().any(|a| bare(a) == bare(by));
            let exact: Vec<&Track> = songs.iter().filter(|s| titled(s, name)).collect();
            let Some(&theirs) = exact.iter().find(|s| right(s)) else { continue };
            // (covers of it: later than it, on two releases at most; each played 100M times, itself 500M, a new upload 60M)
            let on = |s: &Track| exact.iter().filter(|x| flat(&first_artist(&x.artist)) == flat(&first_artist(&s.artist))).count();
            let first_out = exact.iter().filter(|s| right(s)).map(|s| s.out).min().unwrap_or(0);
            let covers: Vec<&Track> = exact.iter().copied().filter(|s| !right(s) && s.out > first_out + 1 && on(s) < 3).collect();
            let others: Vec<&Track> = exact.iter().copied().filter(|s| !right(s)).take(3).collect();
            let up = |s: &Track, plays: u16| Track { id: format!("yt:{}", s.id), yt: s.id.clone(), plays, ..s.clone() };
            let new = Track { artist: "A New Upload".into(), ..up(theirs, 778) };
            let none = HashSet::new();
            let first = |ytm: &[Track]| together(&songs, ytm, ytm.len().min(5), name, Some(&none)).first().is_some_and(|s| right(s));
            let led = |l: &[Track], plays: u16| first(&l.iter().map(|s| Track { plays: if plays == 0 { 0 } else { s.plays }, ..s.clone() }).collect::<Vec<_>>());
            let (song, by_all) = (up(theirs, 870), others.iter().map(|s| up(s, if on(s) > 2 { 820 } else { 780 })));
            let (far, near) = (covers.last().map(|s| up(s, 800)), covers.first().map(|s| up(s, 800)));
            let l = [
                std::iter::once(song.clone()).chain(by_all).collect::<Vec<_>>(), Vec::new(), far.into_iter().collect(), near.clone().into_iter().collect(),
                near.iter().cloned().chain([song.clone()]).collect(), near.into_iter().chain([new.clone(), song]).collect(), vec![new],
            ];
            let ok = l.each_ref().map(|l| [led(l, 1), led(l, 0)]);
            n += 1;
            for (g, o) in good.iter_mut().zip(ok) {
                (g[0], g[1]) = (g[0] + o[0] as usize, g[1] + o[1] as usize);
            }
            if !ok.iter().all(|o| o[0]) {
                println!("{:?} {name} | {by} | Apple: {}", ok.map(|o| o[0]), exact.iter().take(6).map(|s| s.artist.as_str()).collect::<Vec<_>>().join(" ; "));
            }
        }
        println!("{n} names, with plays and without | YouTube Music right {:?} | silent {:?} | only a far cover {:?} | only Apple's next cover {:?} | a cover, then the song {:?} | a cover, an upload, then the song {:?} | only a new upload {:?}", good[0], good[1], good[2], good[3], good[4], good[5], good[6]);
    }

    // another take of a song after the plain one, and YouTube Music's place found whatever order the credits are in (a real
    // search for "kesariya", 19 Dec: "Kesariya (Synthwave)" came first); a song of that name beats a band of that name
    #[test]
    fn a_take_is_not_the_song() {
        assert_eq!(take("Kesariya (Synthwave)"), ["synthwave"]);
        assert_eq!(take("Kesariya (Punjabi Female Version)"), ["punjabi", "female", "version"]);
        for n in ["Kesariya (From \"Brahmastra\")", "Hello (feat. X)", "Yesterday - Remastered 2009", "Hello (Radio Edit)", "Love Story (Taylor's Version)", "Kesariya"] {
            assert!(take(n).is_empty(), "{n}");
        }
        let full = "Pritam, Arijit Singh & Amitabh Bhattacharya";
        let list = vec![t("Kesariya (From \"Brahmastra\")", full, "Brahmastra", 268.), t("Kesariya (Punjabi Female Version)", "Pritam, Raashi Sood & Ammy Gill", "K", 200.), t("Kesariya", full, "Kesariya - Single", 268.), t("Kesariya (Synthwave)", "Arijit Singh", "S", 180.), t("Kesariya Balam", "Mame Khan", "B", 300.)];
        let place = HashMap::from([("kesariya|arijit singh".to_string(), 0)]); // (YouTube Music's credit: the singer first)
        let l = order_songs(list, "kesariya", &place);
        assert_eq!(l[0].album, "Brahmastra");
        assert!(l.iter().position(|s| s.title == "Kesariya (Synthwave)") > l.iter().position(|s| s.title == "Kesariya Balam"), "{l:?}");
        let ytm = [t("Levitating", "Dua Lipa", "Future Nostalgia", 203.), t("Levitating (feat. DaBaby)", "Dua Lipa", "F", 223.)];
        let band = Artist { name: "Levitating".into(), ..Default::default() };
        assert!(song_meant(&ytm, "levitating", &band));
        assert!(!song_meant(&ytm, "dua lipa", &Artist { name: "Dua Lipa".into(), ..Default::default() }));
        assert!(!song_meant(&[t("Boston", "Augustana", "A", 1.), t("More Than a Feeling", "Boston", "B", 1.)], "boston", &Artist { name: "Boston".into(), ..Default::default() }));
    }

    // lyric videos and visualizers come after the original (their titles lose those words in yt_track)
    #[test]
    fn lyric_uploads_come_after_the_original() {
        let up = |id: &str, title: &str, chan: &str| yt_track(&Yt { id: id.into(), title: title.into(), channel: chan.into(), dur: 200., ..Default::default() });
        let list = vec![
            up("aaaaaaaaaaa", "The Weeknd - Blinding Lights (Lyrics)", "The Weeknd"), up("bbbbbbbbbbb", "Blinding Lights (Official Visualizer)", "The Weeknd"),
            up("ddddddddddd", "The Weeknd - Blinding Lights (Official Video)", "The Weeknd"),
        ];
        assert_eq!(list[0].title, "Blinding Lights");
        assert_eq!(list[0].album, "YouTube");
        let first = |l: &[Track], term: &str| order_songs(l.to_vec(), term, &HashMap::new())[0].yt.clone();
        assert_eq!(first(&list, "blinding lights"), "ddddddddddd");
        // (asked for: the lyric video is what's meant)
        assert_eq!(first(&list, "blinding lights lyrics"), "aaaaaaaaaaa");
        // (no original found: they keep their order)
        assert_eq!(first(&list[..2], "blinding lights"), "aaaaaaaaaaa");
    }

    // with no search term, an album named "Audio, Video, Disco" and an "(Official Audio)" upload are not modded
    #[test]
    fn audio_is_not_modded() {
        assert!(!is_modded_name("Blinding Lights", "Audio, Video, Disco", "Justice") && !is_modded_name("Blinding Lights (Official Audio)", "YouTube", "The Weeknd"));
        assert!(!is_modded(&yt_track(&Yt { id: "ccccccccccc".into(), title: "Blinding Lights (Official Audio)".into(), channel: "The Weeknd".into(), dur: 200., ..Default::default() })));
    }

    // an upload from some channel is credited to the catalogue's artist when its title names that song and artist;
    // the catalogue's own songs are never taken for another's
    #[test]
    fn an_uploaders_channel_is_not_the_artist() {
        let known = vec![t("4 Raws", "EsDeeKid", "Rebel", 150.)];
        let up = |title: &str, chan: &str| { let v = Yt { id: "aaaaaaaaaaa".into(), title: title.into(), channel: chan.into(), dur: 150., ..Default::default() }; credit(yt_track(&v), title, &known) };
        let s = up("EsDeeKid - 4 Raws (Official Video)", "Some Uploads");
        assert_eq!((s.title.as_str(), s.artist.as_str()), ("4 Raws", "EsDeeKid"));
        assert_eq!(up("4 Raws", "Some Uploads").artist, "Some Uploads");
        assert_eq!(up("EsDeeKid - 4 Raws (Remix)", "Some Uploads").artist, "Some Uploads");
        // (a longer title that holds a known title is another song)
        let known = vec![t("Intro", "NF", "Perception", 150.)];
        let v = Yt { id: "bbbbbbbbbbb".into(), title: "NF - Intro III (Audio)".into(), channel: "NF".into(), dur: 150., ..Default::default() };
        assert_eq!(credit(yt_track(&v), &v.title, &known).title, "Intro III");
        // (the catalogue's title with its extras is cleaned as the upload's is)
        let known = vec![t("Sunflower (Spider-Man: Into the Spider-Verse)", "Post Malone & Swae Lee", "Spider-Man", 158.)];
        let v = Yt { id: "ccccccccccc".into(), title: "Post Malone - Sunflower (Official Video)".into(), channel: "Some Uploads".into(), dur: 158., ..Default::default() };
        assert_eq!(credit(yt_track(&v), &v.title, &known).artist, "Post Malone & Swae Lee");
        // (another take of the song is never the original, either way round)
        let known = vec![t("Kesariya (Synthwave)", "Arijit Singh", "Kesariya", 200.), t("Hello (Part 2)", "Adele", "25", 200.), t("Blinding Lights (Live at the Grammys)", "The Weeknd", "Live", 200.)];
        let up = |title: &str| { let v = Yt { id: "ddddddddddd".into(), title: title.into(), channel: "Some Uploads".into(), dur: 200., ..Default::default() }; credit(yt_track(&v), title, &known).title };
        for (raw, not) in [("Arijit Singh - Kesariya (Official Video)", "Kesariya (Synthwave)"), ("Adele - Hello", "Hello (Part 2)"), ("The Weeknd - Blinding Lights", "Blinding Lights (Live at the Grammys)")] {
            assert_ne!(up(raw), not, "{raw}");
        }
        assert_eq!(up("Arijit Singh - Kesariya (Synthwave)"), "Kesariya (Synthwave)");
        let known = vec![t("Kesariya", "Arijit Singh", "Brahmastra", 200.)];
        let v = Yt { id: "eeeeeeeeeee".into(), title: "Arijit Singh - Kesariya (Synthwave)".into(), channel: "Some Uploads".into(), dur: 200., ..Default::default() };
        assert_ne!(credit(yt_track(&v), &v.title, &known).title, "Kesariya");
    }

    // nothing of any kind in either store: what they have for songs alone is still found, and those not used once one has some
    // (every answer kept beforehand: nothing is asked)
    #[test]
    fn songs_alone_are_found_too() {
        let song = |id: u32| format!(r#"{{"results":[{{"wrapperType":"track","kind":"song","trackId":{id},"trackName":"Zqx {id}","artistName":"Nobody"}}]}}"#);
        let keep = |q: &str, kinds: &str, store: &str, text: String| drop(APPLES.lock().unwrap().insert(itunes_url("search", &apple_ask(q, kinds, store)), text.into()));
        let all = stores();
        for (q, joint) in [("zqxone", false), ("zqxtwo", true)] {
            for (i, c) in all.iter().enumerate() {
                keep(q, ALL, c, if joint && i + 1 == all.len() { song(7) } else { r#"{"results":[]}"#.into() });
                keep(q, "song", c, song(1 + i as u32));
            }
        }
        let failed = AtomicBool::new(false);
        let found = |q: &str| ask_apple(q, ALL, &failed, &|| false, &|| 0).songs.len();
        assert_eq!((found("zqxone"), found("zqxtwo")), (all.len(), 1));
        assert!(!failed.load(Relaxed));
    }

    // (typed again, a letter taken back: searched at once only with both answers here — Apple's to the very question asked)
    #[test]
    fn words_both_have_answered_are_known() {
        let q = "Zz Known, zz";
        assert!(!known(q));
        MUSIC.lock().unwrap().insert(flat(q), (Instant::now(), Default::default()));
        assert!(!known(q));
        assert_eq!((store_of("BD"), store_of("IN"), store_of("US")), ("US", "IN", "US"));
        let ask = apple_ask("zz known zz", ALL, stores()[0]);
        APPLES.lock().unwrap().insert(itunes_url("search", &ask), r#"{"results":[{"trackName":"here"}]}"#.into());
        assert!(known(q) && itunes_unless("search", &ask, &|| false).unwrap().len() == 1);
    }
}
