// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What was said, read as the page reads it (index.html: voiceDo, spokenNumber, soundKey, soundApart, voiceName,
// afterWake, whClean): its own patterns phrase for phrase, in the same order — each is a short list of whole sentences,
// so they're matched as such here, without a pattern engine.

/// What was said, as something to do (the page's voiceDo, rule by rule).
#[derive(Debug, PartialEq, Clone)]
pub enum Cmd {
    Nothing,
    StopListening, // (only while "Hey NetherFlow" is on)
    Next,
    Prev,
    Pause,
    Play,
    Louder,
    Quieter,
    Volume(u32),
    TooLoud, // (a volume over 100)
    Mute,
    Unmute,
    ShuffleOn,
    ShuffleOff,
    RepeatOne,
    RepeatOff,
    Like,
    WhatsPlaying,
    Sing,
    Radio,
    Liked,
    Downloads,
    Playlist(usize), // (one of the library's playlists, by its place in the list given)
    Song(String),    // (the rest: a song or an artist, as said — "": nothing left of it)
}

// is t one of the sentences made of one piece from each list in turn ("" for a piece that may be left out)?
fn alt(t: &str, parts: &[&[&str]]) -> bool {
    match parts.split_first() {
        None => t.is_empty(),
        Some((first, rest)) => first.iter().any(|p| t.strip_prefix(p).is_some_and(|r| alt(r, rest))),
    }
}

/// The page's own way of hearing a sentence: lower case, its . ! ? , ; : as spaces, one space between words.
pub fn norm(said: &str) -> String {
    said.to_lowercase().chars().map(|c| if ".!?,;:".contains(c) { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What was said, as something to do. `hey`: "Hey NetherFlow" is on; `lists`: the library's playlists' names.
pub fn parse(said: &str, hey: bool, lists: &[String]) -> Cmd {
    let t = norm(said);
    let t = t.strip_suffix(" please").unwrap_or(&t);
    let t = t.strip_prefix("please ").unwrap_or(t);
    let is = |set: &[&str]| set.contains(&t);
    if t.is_empty() {
        return Cmd::Nothing;
    }
    if hey && is(&["stop listening", "don't listen", "dont listen", "go to sleep", "stop listening to me"]) {
        return Cmd::StopListening;
    }
    // (aglaga+na: "agla gaana" run together, its a drawn out)
    let aglagana = t.strip_prefix("aglag").and_then(|r| r.strip_suffix("na")).is_some_and(|m| !m.is_empty() && m.chars().all(|c| c == 'a'));
    if aglagana || is(&["next", "skip", "next song", "next one", "next track", "skip this", "skip it", "skip this one", "skip this song", "skip the song", "play next", "play next song", "play the next song", "play the next one", "the next song", "go to the next song", "agla", "agla gaana", "agla gana", "aage"]) {
        return Cmd::Next;
    }
    if is(&["previous", "back", "go back", "last song", "previous song", "previous one", "previous track", "play previous song", "play the previous song", "play the last song", "the previous song", "pichla", "pichla gaana", "pichla gana", "peeche"]) {
        return Cmd::Prev;
    }
    if is(&["pause", "paws", "stop", "stop music", "stop the music", "stop playing", "stop it", "stop the song", "stop this song", "pause it", "pause music", "pause the music", "pause the song", "pause this song", "ruko", "ruk jao", "band karo", "rok do", "bas"]) {
        return Cmd::Pause;
    }
    if is(&["play", "resume", "continue", "carry on", "go on", "keep going", "keep playing", "unpause", "resume the music", "start playing", "start the music", "play it", "chalao", "bajao", "play music", "play the music"]) {
        return Cmd::Play;
    }
    if is(&["louder", "lowder", "volume up", "turn up", "turn it up", "increase volume", "increase the volume", "more volume", "turn the volume up", "turn up the volume", "volume higher", "make it louder", "awaaz badhao", "tez karo"]) {
        return Cmd::Louder;
    }
    if is(&["quieter", "quiter", "softer", "volume down", "turn down", "turn it down", "lower volume", "lower the volume", "decrease volume", "decrease the volume", "turn the volume down", "turn down the volume", "volume lower", "make it quieter", "awaaz kam karo", "dheere"]) {
        return Cmd::Quieter;
    }
    if let Some(n) = volume_words(t).and_then(|v| spoken_number(&v)) {
        return if n > 100 { Cmd::TooLoud } else { Cmd::Volume(n) };
    }
    if is(&["mute", "mute it", "mute the music", "mute the sound", "silence"]) {
        return Cmd::Mute;
    }
    if is(&["unmute", "unmute it", "unmute the music", "unmute the sound", "sound on"]) {
        return Cmd::Unmute;
    }
    if is(&["shuffle", "shuffle on", "shuffle it", "shuffle this", "shuffle everything"]) {
        return Cmd::ShuffleOn;
    }
    if is(&["shuffle off", "stop shuffling", "no shuffle"]) {
        return Cmd::ShuffleOff;
    }
    if is(&["repeat", "repeat this", "repeat it", "repeat one", "repeat this song", "repeat the song", "play this again", "play it again", "on repeat"]) {
        return Cmd::RepeatOne;
    }
    if is(&["repeat off", "stop repeating", "no repeat"]) {
        return Cmd::RepeatOff;
    }
    if t == "like" || alt(t, &[&["like ", "i like ", "love "], &["this", "it", "this song"]]) || alt(t, &[&["add "], &["this", "it"], &[" to "], &["my ", ""], &["liked songs", "like songs", "likes", "favourites", "favorites"]]) {
        return Cmd::Like;
    }
    if alt(t, &[&["what's ", "what is "], &["this", "playing", "this song", "the song"]]) || alt(t, &[&["what song is "], &["this", "it", "playing"]]) || alt(t, &[&["who's ", "who is "], &["singing", "this", "the singer"]]) || t == "which song is this" {
        return Cmd::WhatsPlaying;
    }
    if is(&["sing", "karaoke", "sing along", "let me sing", "sing mode"]) {
        return Cmd::Sing;
    }
    if alt(t, &[&["play ", ""], &["something", "songs", "more", "music"], &[" like "], &["this", "it", "this song"]]) || is(&["radio", "start radio", "start a radio", "play radio", "play a radio", "play the radio"]) {
        return Cmd::Radio;
    }
    if alt(t, &[&["play ", ""], &["my ", ""], &["liked songs", "like songs", "likes", "liked", "favourites", "favorites", "favourite songs", "favorite songs", "my songs"]]) {
        return Cmd::Liked;
    }
    if alt(t, &[&["play ", ""], &["my ", ""], &["downloads", "downloaded songs", "offline songs", "saved songs"]]) {
        return Cmd::Downloads;
    }
    if let Some(want) = playlist_words(t).map(str::trim) {
        let low: Vec<String> = lists.iter().map(|n| n.to_lowercase()).collect();
        let found = low.iter().position(|n| n == want).or_else(|| low.iter().position(|n| n.contains(want))).or_else(|| low.iter().position(|n| want.contains(n.as_str())));
        if let Some(i) = found {
            return Cmd::Playlist(i);
        }
    }
    Cmd::Song(song_words(said))
}

// a volume asked for: its number's words (^(?:set |turn )?(?:the )?(?:volume|vol|awaaz)(?: to| at| on)? (.+?)(?: percent)?$,
// or ^(.+?) (?:percent )?volume$ — "%" read as " percent")
fn volume_words(t: &str) -> Option<String> {
    let s = t.replace('%', " percent").split_whitespace().collect::<Vec<_>>().join(" ");
    for a in ["set ", "turn ", ""] {
        let Some(r) = s.strip_prefix(a) else { continue };
        for b in ["the ", ""] {
            let Some(r) = r.strip_prefix(b) else { continue };
            for c in ["volume", "vol", "awaaz"] {
                let Some(r) = r.strip_prefix(c) else { continue };
                for d in [" to", " at", " on", ""] {
                    match r.strip_prefix(d).and_then(|r| r.strip_prefix(' ')) {
                        Some(n) if !n.is_empty() => return Some(n.strip_suffix(" percent").filter(|g| !g.is_empty()).unwrap_or(n).to_string()),
                        _ => {}
                    }
                }
            }
        }
    }
    [" percent volume", " volume"].iter().find_map(|end| s.strip_suffix(end).filter(|g| !g.is_empty()).map(str::to_string))
}

/// A number said, 0–100 or so ("40", "forty", "forty five", "a hundred", "half", "max"), or None.
pub fn spoken_number(x: &str) -> Option<u32> {
    let x = x.trim().to_lowercase();
    let x = if x == "a hundred" || x == "one hundred" { "hundred".to_string() } else { x };
    if (1..=3).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_digit()) {
        return x.parse().ok();
    }
    const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    let tens = |w: &str| match w {
        "twenty" => Some(20),
        "thirty" => Some(30),
        "forty" | "fourty" => Some(40),
        "fifty" => Some(50),
        "sixty" => Some(60),
        "seventy" => Some(70),
        "eighty" => Some(80),
        "ninety" => Some(90),
        _ => None,
    };
    if let Some(i) = ONES.iter().position(|o| *o == x) {
        return Some(i as u32);
    }
    if let Some(n) = tens(&x) {
        return Some(n);
    }
    match x.as_str() {
        "hundred" | "max" | "maximum" | "full" => return Some(100),
        "half" => return Some(50),
        _ => {}
    }
    // ("forty five", "forty-five")
    let (a, b) = x.split_once([' ', '-'])?;
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let k = ONES.iter().position(|o| *o == b).filter(|k| (1..10).contains(k) && word(a) && word(b))?;
    Some(tens(a)? + k as u32)
}

// a playlist asked for: the name said (^(?:play )?(?:my )?(?:the )?(?:playlist (.+)|(.+) playlist)$)
fn playlist_words(t: &str) -> Option<&str> {
    for a in ["play ", ""] {
        let Some(r) = t.strip_prefix(a) else { continue };
        for b in ["my ", ""] {
            let Some(r) = r.strip_prefix(b) else { continue };
            for c in ["the ", ""] {
                let Some(r) = r.strip_prefix(c) else { continue };
                if let Some(x) = r.strip_prefix("playlist ").filter(|x| !x.is_empty()) {
                    return Some(x);
                }
                if let Some(x) = r.strip_suffix(" playlist").filter(|x| !x.is_empty()) {
                    return Some(x);
                }
            }
        }
    }
    None
}

// the first place from the left where what's left of `s` reads as `ends` does (s's own letters, its case left as said)
fn cut_tail<'a>(s: &'a str, ends: impl Fn(&str) -> bool) -> &'a str {
    let low = s.to_ascii_lowercase();
    s.char_indices().map(|(i, _)| i).find(|&i| ends(&low[i..])).map_or(s, |i| &s[..i])
}

// (whitespace, at least one, then the rest)
fn spaced(s: &str) -> Option<&str> {
    let r = s.trim_start();
    (r.len() < s.len()).then_some(r)
}

/// The song or artist asked for: what's said, less "play …" before it and Hindi's "… ke gaane bajao" or "'s songs"
/// after it, in its own letters (the page's q).
pub fn song_words(said: &str) -> String {
    let q: String = said.chars().map(|c| if ",;:".contains(c) { ' ' } else { c }).collect();
    let q = q.trim_end_matches(['.', '!', '?']).split_whitespace().collect::<Vec<_>>().join(" ");
    // (^(play|put on|i want to (hear|listen to)|let me hear|listen to|can you play|please play)\s+, any case)
    let mut q = q.as_str();
    for p in ["play", "put on", "i want to hear", "i want to listen to", "let me hear", "listen to", "can you play", "please play"] {
        if let Some(rest) = q.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).and_then(|_| spaced(&q[p.len()..])) {
            q = rest;
            break;
        }
    }
    // (\s+(ke|ka|ki)?\s*(gaane|gane|gana|gaana|songs?)?\s*(bajao|chalao|sunao|lagao)$)
    let q = cut_tail(q, |s| {
        spaced(s).is_some_and(|r| {
            ["ke", "ka", "ki", ""].iter().filter_map(|a| r.strip_prefix(a)).any(|r| {
                ["gaane", "gane", "gana", "gaana", "songs", "song", ""].iter().filter_map(|b| r.trim_start().strip_prefix(b)).any(|r| ["bajao", "chalao", "sunao", "lagao"].contains(&r.trim_start()))
            })
        })
    });
    // (\s+(ke|ka|ki)\s+(gaane|gane|gana|gaana)$)
    let q = cut_tail(q, |s| spaced(s).is_some_and(|r| ["ke", "ka", "ki"].iter().filter_map(|a| r.strip_prefix(a)).any(|r| spaced(r).is_some_and(|r| ["gaane", "gane", "gana", "gaana"].contains(&r)))));
    // (('s)?\s+(songs|music)$)
    let q = cut_tail(q, |s| [s.strip_prefix("'s"), Some(s)].into_iter().flatten().any(|r| spaced(r).is_some_and(|r| r == "songs" || r == "music")));
    q.trim().to_string()
}

// a letter with a mark on it, as the letter alone (what the page's NFD and [^a-z] leave of it).
// ponytail: Latin-1 and Latin Extended-A; Vietnamese's stacked marks and the like are dropped — a Unicode table if needed
fn plain(c: char) -> Option<char> {
    if c.is_ascii_lowercase() {
        return Some(c);
    }
    const MARKED: [(&str, char); 19] = [
        ("àáâãäåāăą", 'a'), ("çćĉċč", 'c'), ("ď", 'd'), ("èéêëēĕėęě", 'e'), ("ĝğġģ", 'g'), ("ĥ", 'h'), ("ìíîïĩīĭį", 'i'), ("ĵ", 'j'), ("ķ", 'k'), ("ĺļľ", 'l'),
        ("ñńņň", 'n'), ("òóôõöōŏő", 'o'), ("ŕŗř", 'r'), ("śŝşš", 's'), ("ţť", 't'), ("ùúûüũūŭůűų", 'u'), ("ŵ", 'w'), ("ýÿŷ", 'y'), ("źżž", 'z'),
    ];
    MARKED.iter().find(|m| m.0.contains(c)).map(|m| m.1)
}

/// A name as it sounds (the page's soundKey): sh → s, gh → g, j → g, d → t, every run of vowels one, no letter twice.
pub fn sound_key(x: &str) -> String {
    let s: String = x.to_lowercase().chars().filter_map(plain).collect::<String>().replace("ph", "f").replace('h', "");
    let v: Vec<char> = s.chars().collect();
    let mut o = String::new();
    for (i, &c) in v.iter().enumerate() {
        match c {
            'c' if matches!(v.get(i + 1), Some('e' | 'i' | 'y')) => o.push('s'),
            'c' | 'q' => o.push('k'),
            'x' => o.push_str("ks"),
            'z' => o.push('s'),
            'w' => o.push('v'),
            'j' => o.push('g'),
            'd' => o.push('t'),
            _ => o.push(c),
        }
    }
    let mut out = String::new();
    for c in o.chars().map(|c| if "aeiouy".contains(c) { 'a' } else { c }) {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}

/// How many letters apart two sounds are (the page's soundApart).
pub fn sound_apart(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut next = vec![i];
        for j in 1..=b.len() {
            next.push((row[j] + 1).min(next[j - 1] + 1).min(row[j - 1] + usize::from(a[i - 1] != b[j - 1])));
        }
        row = next;
    }
    row[b.len()]
}

/// The library's name nearest what was said, by its sound (the page's voiceName): the last words said — the last one,
/// two, … all of them, or all but a "play" run into the name ("Placid" for "play Sid") — against each name, a fifth of
/// its sounds wrong at most; a short name only as just what was said. Its place in `names`.
pub fn voice_name(said: &str, names: &[String]) -> Option<usize> {
    let words: Vec<&str> = said.split_whitespace().collect();
    let mut ends: Vec<String> = Vec::new();
    let all = sound_key(said);
    let more = (all.starts_with("pla") && all.len() > 3).then(|| all[3..].to_string());
    for e in (0..words.len()).map(|i| sound_key(&words[i..].join(" "))).chain(more) {
        if !e.is_empty() && !ends.contains(&e) {
            ends.push(e);
        }
    }
    let mut best: Option<(usize, f64, usize)> = None;
    for (n, name) in names.iter().enumerate() {
        let k = sound_key(name);
        if k.is_empty() {
            continue;
        }
        for u in &ends {
            if if k.len() < 5 { *u != k } else { (u.len() as f64 - k.len() as f64).abs() > k.len() as f64 * 0.2 } {
                continue;
            }
            let r = sound_apart(&k, u) as f64 / k.len() as f64;
            if r <= 0.2 && best.is_none_or(|b| r < b.1 || r == b.1 && k.len() > b.2) {
                best = Some((n, r, k.len()));
            }
        }
    }
    best.map(|b| b.0)
}

/// What was said after "Hey NetherFlow" ("" when nothing was), or None: it wasn't said (its own spelling, or near it).
pub fn after_wake(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(|c: char| ",.!?;:".contains(c) || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    for i in 0..words.len().min(3) {
        for j in i + 1..=(i + 3).min(words.len()) {
            if sound_apart(&sound_key(&words[i..j].concat()), "natarflav") <= 2 {
                return Some(words[j..].join(" "));
            }
        }
    }
    None
}

/// What Whisper wrote, less what it writes for a sound that isn't words ("Thank you." — nothing) and the names' commas.
pub fn wh_clean(t: &str) -> String {
    let t = t.trim().trim_end_matches([',', ';', ':']);
    let low = t.to_lowercase();
    if ["thank you", "thank you for watching", "thanks for watching", "you", "bye"].contains(&low.trim_end_matches(['.', '!'])) {
        String::new()
    } else {
        t.to_string()
    }
}

/// An artist credit's names (the page's split on , & feat. x).
pub fn artists(s: &str) -> Vec<&str> {
    let b = s.to_ascii_lowercase().into_bytes();
    let (mut out, mut from, mut i) = (Vec::new(), 0, 0);
    while i < b.len() {
        let sep = match b[i] {
            b',' | b'&' => 1,
            _ if b[i..].starts_with(b" feat. ") => 7,
            _ if b[i..].starts_with(b" feat ") => 6,
            _ if b[i..].starts_with(b" x ") => 3,
            _ => 0,
        };
        if sep > 0 {
            out.push(&s[from..i]);
            i += sep;
            from = i;
        } else {
            i += 1;
        }
    }
    out.push(&s[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Cmd {
        parse(s, false, &["Road Trip".to_string(), "Gym".to_string()])
    }

    // the page's own sentences, as voiceDo reads them
    #[test]
    fn commands_as_the_page_reads_them() {
        assert_eq!(p("Next song."), Cmd::Next);
        assert_eq!(p("skip this one"), Cmd::Next);
        assert_eq!(p("aglagaaana"), Cmd::Next);
        assert_eq!(p("Play the next song, please."), Cmd::Next);
        assert_eq!(p("Please pause the music"), Cmd::Pause);
        assert_eq!(p("turn the volume up"), Cmd::Louder);
        assert_eq!(p("Turn down the volume."), Cmd::Quieter);
        assert_eq!(p("play the previous song"), Cmd::Prev);
        assert_eq!(p("add this to my like songs"), Cmd::Like);
        assert_eq!(p("Play Please Please Please"), Cmd::Song("Please Please Please".into()));
        assert_eq!(p("Agla gaana"), Cmd::Next);
        assert_eq!(p("go back"), Cmd::Prev);
        assert_eq!(p("Pause!"), Cmd::Pause);
        assert_eq!(p("stop the music"), Cmd::Pause);
        assert_eq!(p("band karo"), Cmd::Pause);
        assert_eq!(p("carry on"), Cmd::Play);
        assert_eq!(p("Play."), Cmd::Play);
        assert_eq!(p("turn it up"), Cmd::Louder);
        assert_eq!(p("volume up"), Cmd::Louder);
        assert_eq!(p("lower the volume"), Cmd::Quieter);
        assert_eq!(p("Volume 40."), Cmd::Volume(40));
        assert_eq!(p("volume forty five"), Cmd::Volume(45));
        assert_eq!(p("set the volume to 70%"), Cmd::Volume(70));
        assert_eq!(p("turn volume to fifty percent"), Cmd::Volume(50));
        assert_eq!(p("vol 5"), Cmd::Volume(5));
        assert_eq!(p("awaaz half"), Cmd::Volume(50));
        assert_eq!(p("80 percent volume"), Cmd::Volume(80));
        assert_eq!(p("max volume"), Cmd::Volume(100));
        assert_eq!(p("volume 150"), Cmd::TooLoud);
        assert_eq!(p("volume zero"), Cmd::Volume(0));
        assert_eq!(p("mute the music"), Cmd::Mute);
        assert_eq!(p("sound on"), Cmd::Unmute);
        assert_eq!(p("shuffle everything"), Cmd::ShuffleOn);
        assert_eq!(p("no shuffle"), Cmd::ShuffleOff);
        assert_eq!(p("play it again"), Cmd::RepeatOne);
        assert_eq!(p("stop repeating"), Cmd::RepeatOff);
        assert_eq!(p("I like this song"), Cmd::Like);
        assert_eq!(p("add it to my favorites"), Cmd::Like);
        assert_eq!(p("like"), Cmd::Like);
        assert_eq!(p("what's playing?"), Cmd::WhatsPlaying);
        assert_eq!(p("who is the singer"), Cmd::WhatsPlaying);
        assert_eq!(p("let me sing"), Cmd::Sing);
        assert_eq!(p("play something like this"), Cmd::Radio);
        assert_eq!(p("start a radio"), Cmd::Radio);
        assert_eq!(p("play my liked songs"), Cmd::Liked);
        assert_eq!(p("favourite songs"), Cmd::Liked);
        assert_eq!(p("play my downloads"), Cmd::Downloads);
        assert_eq!(p("play the road trip playlist"), Cmd::Playlist(0));
        assert_eq!(p("playlist gym"), Cmd::Playlist(1));
        assert_eq!(p("play my road playlist"), Cmd::Playlist(0)); // (a name that has what was said in it)
        assert_eq!(p(""), Cmd::Nothing);
        assert_eq!(p(" . "), Cmd::Nothing);
        // "stop listening" only means something while Hey NetherFlow is on
        assert_eq!(parse("Stop listening.", true, &[]), Cmd::StopListening);
        assert_eq!(p("stop listening"), Cmd::Song("stop listening".into()));
    }

    // the rest: a song or an artist, less what's around it — in its own letters
    #[test]
    fn a_song_or_an_artist() {
        assert_eq!(p("Play Night Drive."), Cmd::Song("Night Drive".into()));
        assert_eq!(p("can you play Sid Sriram"), Cmd::Song("Sid Sriram".into()));
        assert_eq!(p("I want to listen to Arijit Singh's songs"), Cmd::Song("Arijit Singh".into()));
        assert_eq!(p("arijit singh ke gaane bajao"), Cmd::Song("arijit singh".into()));
        assert_eq!(p("Kesariya bajao"), Cmd::Song("Kesariya".into()));
        assert_eq!(p("arijit ke gaane"), Cmd::Song("arijit".into()));
        assert_eq!(p("Lata music"), Cmd::Song("Lata".into()));
        assert_eq!(p("play the playlist nowhere"), Cmd::Song("the playlist nowhere".into())); // (no such playlist: searched as said)
        assert_eq!(p("play"), Cmd::Play);
        assert_eq!(p("play songs"), Cmd::Song("songs".into()));
        assert_eq!(song_words("Play, Crystal Clear!"), "Crystal Clear");
        assert_eq!(song_words("PLAY neon rain"), "neon rain");
        assert_eq!(song_words("playlist"), "playlist");
        assert_eq!(song_words("नया गीत बजाओ"), "नया गीत बजाओ"); // (only Hindi in Latin letters is read: Devanagari is left as said — and never cut mid-letter)
    }

    #[test]
    fn numbers_said() {
        assert_eq!([spoken_number("40"), spoken_number("forty"), spoken_number("Forty-five"), spoken_number("a hundred"), spoken_number("half"), spoken_number("max")], [Some(40), Some(40), Some(45), Some(100), Some(50), Some(100)]);
        assert_eq!([spoken_number("1000"), spoken_number("forty zero"), spoken_number("twenty ten"), spoken_number("loud")], [None, None, None, None]);
        assert_eq!(spoken_number(" 7 "), Some(7));
    }

    // names by their sound: "Placid Shriram" is Sid Sriram, "Aragit Singh" Arijit Singh; never a name inside a word
    #[test]
    fn names_by_their_sound() {
        assert_eq!(sound_key("NetherFlow"), "natarflav");
        assert_eq!(sound_key("Sid Sriram"), sound_key("Sid Shriram"));
        assert_eq!(sound_key("Aragit Singh"), sound_key("Arijit Singh"));
        assert_eq!(sound_key("Beyoncé"), sound_key("Beyonce"));
        assert_eq!(sound_apart("kitten", "sitting"), 3);
        let names: Vec<String> = ["Road Trip", "Sid Sriram", "Arijit Singh", "Laavan", "Gym", "Sunflower"].map(String::from).to_vec();
        assert_eq!(voice_name("Placid Shriram", &names), Some(1));
        assert_eq!(voice_name("songs by Aragit Singh", &names), Some(2));
        assert_eq!(voice_name("Sunflower", &names), Some(5)); // (not "Laavan", whose sound ends it)
        assert_eq!(voice_name("Gym", &names), Some(4));
        assert_eq!(voice_name("Jim Morrison", &names), None); // (a short name only as just what was said)
        assert_eq!(voice_name("something else entirely", &names), None);
        assert_eq!(artists("Sid Sriram, Chinmayi & A.R. Rahman feat. Shreya x Nobody"), ["Sid Sriram", " Chinmayi ", " A.R. Rahman", "Shreya", "Nobody"]);
    }

    #[test]
    fn hey_netherflow() {
        assert_eq!(after_wake("Hey NetherFlow, next song."), Some("next song".into()));
        assert_eq!(after_wake("Hey, Nether Flow!"), Some(String::new()));
        assert_eq!(after_wake("hey neither flow play Kesariya"), Some("play Kesariya".into()));
        assert_eq!(after_wake("what's the weather like"), None);
        assert_eq!(wh_clean(" Thank you. "), "");
        assert_eq!(wh_clean("Next song,"), "Next song");
        assert_eq!(wh_clean("you"), "");
        assert_eq!(wh_clean("Play Yellow."), "Play Yellow.");
    }
}
