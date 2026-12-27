// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The lyrics' lines and their timing, read as the app's page reads them (index.html, rule for rule): LRC and its
// per-word kind, the word-timed "yrc"; a word source's timing put on the open database's own words (merge_timed); a
// song's sections from its lines; the pace its words are sung at; the three lines the stage shows at a moment, and
// when each word of the sung one lights. Nothing here asks anyone anything, or draws.
use crate::search;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub w: String,
    pub t: f64,
    pub e: f64, // (NaN: not said — it lasts till the next word)
}

/// A line: when it starts (NaN: not timed), when its last word ends (NaN: not said), its words' own times where the
/// lyrics have them, and which of the song's sections it is in (label_sections). No text: a gap in the singing.
#[derive(Clone, Debug)]
pub struct Line {
    pub t: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
    pub sec: Option<usize>,
    pub tr: String,    // (its translation: AMLL's word-timed lyrics alone carry one — extras())
    pub bg: Vec<Word>, // (its backing vocals, on their own times: the same)
}

impl Line {
    pub fn new(t: f64, text: impl Into<String>) -> Line {
        Line { t, end: f64::NAN, text: text.into(), words: Vec::new(), sec: None, tr: String::new(), bg: Vec::new() }
    }
    pub fn timed(&self) -> bool {
        !self.t.is_nan()
    }
}

// (what the page's \s takes for a gap)
pub fn sp(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Where a run of digits from `i` ends (None: no digit there).
pub fn digits(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
    }
    (j > i).then_some(j)
}

// "12" or "12.34" from i: where it ends
fn decimal(b: &[u8], i: usize) -> Option<usize> {
    let j = digits(b, i)?;
    Some(if b.get(j) == Some(&b'.') { digits(b, j + 1).unwrap_or(j) } else { j })
}

// "[mm:ss.xx]" (or "<mm:ss.xx>") at i: its seconds, and where it ends
fn stamp(b: &[u8], i: usize, open: u8, close: u8) -> Option<(f64, usize)> {
    if b.get(i) != Some(&open) {
        return None;
    }
    let m = digits(b, i + 1)?;
    if b.get(m) != Some(&b':') {
        return None;
    }
    let s = decimal(b, m + 1)?;
    if b.get(s) != Some(&close) {
        return None;
    }
    let f = |a: usize, z: usize| std::str::from_utf8(&b[a..z]).ok().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.);
    Some((f(i + 1, m) * 60. + f(m + 1, s), s + 1))
}

// a text without its "[…]" bits
fn no_brackets(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        match rest[i..].find(']') {
            Some(j) => {
                out += &rest[..i];
                rest = &rest[i + j + 1..];
            }
            None => break,
        }
    }
    out + rest
}

// a text without its "<mm:ss.xx>" word stamps
fn no_word_stamps(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i, mut from) = (String::new(), 0, 0);
    while i < b.len() {
        match stamp(b, i, b'<', b'>') {
            Some((_, end)) => {
                out += &s[from..i];
                i = end;
                from = end;
            }
            None => i += 1,
        }
    }
    out + &s[from..]
}

// a text's runs of letters and of gaps, in turn ("ab  c" → "ab", "  ", "c")
fn pieces(s: &str) -> Vec<&str> {
    let (mut out, mut from, mut was) = (Vec::new(), 0, None);
    for (i, c) in s.char_indices() {
        let gap = sp(c);
        if was.is_some_and(|w| w != gap) {
            out.push(&s[from..i]);
            from = i;
        }
        was = Some(gap);
    }
    if from < s.len() {
        out.push(&s[from..]);
    }
    out
}

// a lyrics text's first MB at most (a song's are a few KB): a crafted one can't fill the computer's memory
fn most(raw: &str) -> &str {
    let mut end = raw.len().min(1 << 20);
    while !raw.is_char_boundary(end) {
        end -= 1;
    }
    &raw[..end]
}

/// LRC ("[mm:ss.xx] text"), enhanced LRC (a "<mm:ss.xx>" before each word) or plain text: its lines, the timed ones in
/// the order they are sung.
pub fn parse_lyrics(raw: &str) -> Vec<Line> {
    let raw = most(raw);
    // ("[offset:±ms]": a positive one shows them sooner)
    let shift = raw.to_ascii_lowercase().find("[offset:").and_then(|i| {
        let rest = raw[i + 8..].trim_start_matches(sp);
        let n: String = rest.chars().enumerate().take_while(|(k, c)| c.is_ascii_digit() || (*k == 0 && (*c == '+' || *c == '-'))).map(|x| x.1).collect();
        rest[n.len()..].starts_with(']').then(|| n.parse::<f64>().ok()).flatten()
    });
    let shift = shift.unwrap_or(0.) / 1000.;
    let mut out = Vec::new();
    for line in raw.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let b = line.as_bytes();
        let stamps: Vec<f64> = (0..b.len()).filter_map(|i| stamp(b, i, b'[', b']')).map(|x| x.0).take(64).collect(); // (each a copy of the line: a crafted 100,000 of them, 100 GB)
        let rest = no_brackets(line);
        let text = no_word_stamps(&rest).split(sp).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        if stamps.is_empty() {
            if !text.is_empty() {
                out.push(Line::new(f64::NAN, text));
            }
            continue;
        }
        let mut words = if stamps.len() == 1 { word_stamps(&rest, shift) } else { Vec::new() };
        if words.iter().map(|w| w.w.as_str()).collect::<Vec<_>>().join(" ") != text {
            words.clear(); // (the stamps don't cover the line: its words are spread by the song's pace instead)
        }
        for t in stamps {
            out.push(Line { words: words.clone(), ..Line::new(t - shift, text.clone()) });
        }
    }
    out.sort_by(|a, b| (if a.timed() { a.t } else { 0. }).total_cmp(&if b.timed() { b.t } else { 0. }));
    out
}

// "<00:12.30>Hel<00:12.55>lo <00:12.90>world" → Hello at 12.3, world at 12.9
fn word_stamps(s: &str, shift: f64) -> Vec<Word> {
    let b = s.as_bytes();
    let mut out: Vec<Word> = Vec::new();
    let (mut open, mut i) = (false, 0); // (open: no gap since the last piece — the next one is more of the same word)
    while i < b.len() {
        let Some((t, end)) = stamp(b, i, b'<', b'>') else {
            i += 1;
            continue;
        };
        let seg_end = s[end..].find('<').map_or(s.len(), |k| end + k);
        for part in pieces(&s[end..seg_end]) {
            if part.starts_with(sp) {
                open = false;
                continue;
            }
            if !open {
                out.push(Word { w: String::new(), t: t - shift, e: f64::NAN });
                open = true;
            }
            out.last_mut().unwrap().w += part;
        }
        i = seg_end.max(end);
    }
    out
}

/// A word's letters and digits alone, small: how two spellings of it are compared.
pub fn letters(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

// a credit some timing files carry as a line: "Vocals: …", "Mastering Engineer: …", "Written by: …" — one of these
// words, with at most thirty letters before it and after, then a colon
const CREDITS: &[&str] = &[
    "vocals", "vocal", "engineer", "producer", "produced", "written", "composer", "composed", "lyricist", "mixed", "mixing", "mix", "mastered", "mastering", "recorded", "recording", "programmer",
    "programmed", "programming", "guitars", "guitar", "drums", "keyboards", "keyboard", "piano", "strings", "arranged", "arranger", "arrangement", "publisher", "label", "studio",
];
fn credit_line(text: &str) -> bool {
    // (a colon past thirty letters, the longest word and thirty more can't end one: not looked for in a crafted MB of them)
    let c: Vec<char> = text.to_lowercase().chars().take(61 + CREDITS.iter().map(|k| k.len()).max().unwrap_or(0)).collect();
    let around = |x: char, comma: bool| x.is_alphabetic() || sp(x) || "&/.'-".contains(x) || (comma && x == ',');
    let wordy = |x: char| x.is_ascii_alphanumeric() || x == '_';
    (0..c.len()).filter(|&p| c[p] == ':' || c[p] == '：').any(|p| {
        CREDITS.iter().any(|kw| {
            let k: Vec<char> = kw.chars().collect();
            (0..=p.saturating_sub(k.len())).any(|a| {
                let z = a + k.len();
                z <= p && a <= 30 && p - z <= 30 && c[a..z] == k[..] && !(a > 0 && wordy(c[a - 1])) && !wordy(c[z]) && c[..a].iter().all(|x| around(*x, true)) && c[z..p].iter().all(|x| around(*x, false))
            })
        })
    })
}

// "[123,456]the rest" → 123, 456, the rest
pub fn row_head(row: &str) -> Option<(u64, u64, &str)> {
    let b = row.as_bytes();
    if b.first() != Some(&b'[') {
        return None;
    }
    let a = digits(b, 1)?;
    if b.get(a) != Some(&b',') {
        return None;
    }
    let z = digits(b, a + 1)?;
    if b.get(z) != Some(&b']') {
        return None;
    }
    Some((row[1..a].parse().ok()?, row[a + 1..z].parse().ok()?, &row[z + 1..]))
}

/// A row's timed pieces — "(start,length,0)text" one after the other (`open`, `close`: the brackets its stamps are in)
/// → each one's start, length and text (up to the next stamp).
pub fn timed_parts(s: &str, open: u8, close: u8) -> Vec<(u64, u64, &str)> {
    let b = s.as_bytes();
    let token = |i: usize| -> Option<(u64, u64, usize)> {
        if b.get(i) != Some(&open) {
            return None;
        }
        let a = digits(b, i + 1).filter(|&a| b.get(a) == Some(&b','))?;
        let d = digits(b, a + 1).filter(|&d| b.get(d) == Some(&b','))?;
        let z = digits(b, d + 1).filter(|&z| b.get(z) == Some(&close))?;
        Some((s[i + 1..a].parse().ok()?, s[a + 1..d].parse().ok()?, z + 1))
    };
    let mut out: Vec<(u64, u64, usize, usize)> = Vec::new(); // (start, length, its text from, to)
    let mut i = 0;
    while i < b.len() {
        match token(i) {
            Some((t, d, end)) => {
                if let Some(l) = out.last_mut() {
                    l.3 = i;
                }
                out.push((t, d, end, b.len()));
                i = end;
            }
            None => i += 1,
        }
    }
    out.into_iter().map(|(t, d, a, z)| (t, d, &s[a..z])).collect()
}

/// Word-timed lyrics, "yrc": "[lineMs,durMs](wordMs,durMs,0)Fever (wordMs,durMs,0)dream …". Pieces with no space between
/// are syllables of one word ("with" "drawals") — except that timing files sometimes drop a space ("I'm" "going").
/// guide: the same song's line-timed lyrics; where they have the two as one word followed by the next (spelling may
/// differ a little: "goin'"), the pieces become two words.
pub fn parse_yrc(raw: &str, guide: &str) -> Vec<Line> {
    // (a word → the words right after it in the guide: each once, a thousand at most — a crafted guide's 100,000 were
    // looked through at each piece)
    let mut follow: HashMap<String, HashSet<String>> = HashMap::new();
    if !guide.is_empty() {
        for l in parse_lyrics(guide) {
            let ws: Vec<String> = l.text.split(sp).map(letters).filter(|w| !w.is_empty()).collect();
            for i in 1..ws.len() {
                let f = follow.entry(ws[i - 1].clone()).or_default();
                if f.len() < 1000 {
                    f.insert(ws[i].clone());
                }
            }
        }
    }
    let mut out: Vec<Line> = Vec::new();
    // (a row of 10 KB at most — a sung line's are under one —: a crafted one of 100,000 pieces was moved about piece by piece)
    for row in most(raw).split('\n').filter(|r| r.len() <= 10_000) {
        let Some((at, len, rest)) = row_head(row.strip_suffix('\r').unwrap_or(row)) else { continue };
        let mut words: Vec<Word> = Vec::new();
        let mut cur: Option<usize> = None;
        for (start, dur, text) in timed_parts(rest, b'(', b')') {
            let (t, e) = (start as f64 / 1000., start.saturating_add(dur) as f64 / 1000.); // (added in whole ms: no drift)
            for piece in pieces(text) {
                if piece.starts_with(sp) {
                    cur = None;
                    continue;
                }
                let lp = letters(piece);
                if let Some(k) = cur {
                    if !lp.is_empty() && follow.get(&letters(&words[k].w)).is_some_and(|f| f.iter().any(|y| y.starts_with(&lp) || lp.starts_with(y.as_str()))) {
                        cur = None;
                    }
                }
                // (a lone "," joins the word before)
                if cur.is_none() && lp.is_empty() && !words.is_empty() && !piece.starts_with(['(', '[', '{', '"', '“', '‘', '¿', '¡']) {
                    cur = Some(words.len() - 1);
                }
                let k = cur.unwrap_or_else(|| {
                    words.push(Word { w: String::new(), t, e });
                    words.len() - 1
                });
                cur = Some(k);
                words[k].w += piece;
                words[k].e = e;
            }
        }
        // an opening bracket at a word's end (or on its own) belongs to the next word: "empty（" "Oh）" → "empty" "(Oh)"
        for k in (0..words.len().saturating_sub(1)).rev() {
            let keep = words[k].w.trim_end_matches(['(', '[', '{', '“', '‘', '¿', '¡', '（']).len();
            if keep == words[k].w.len() {
                continue;
            }
            let open = words[k].w.split_off(keep);
            words[k + 1].w.insert_str(0, &open);
            if words[k].w.is_empty() {
                words[k + 1].t = words[k].t;
                words.remove(k);
            }
        }
        for w in &mut words {
            w.w = w.w.replace('（', "(").replace('）', ")"); // (full-width brackets, from some timing files)
        }
        let text = words.iter().map(|w| w.w.as_str()).collect::<Vec<_>>().join(" ");
        let cjk = text.chars().any(|c| ('\u{3000}'..='\u{9fff}').contains(&c) || ('\u{ff00}'..='\u{ffef}').contains(&c));
        if text.is_empty() || (cjk && text.contains([':', '：'])) || credit_line(&text) {
            continue; // (credit lines like "作词 : …", "Vocals: …")
        }
        out.push(Line { end: at.saturating_add(len) as f64 / 1000., words, ..Line::new(at as f64 / 1000., text) });
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    extras(&mut out, raw);
    // (it has no blank lines for the breaks in the singing: added, so a long gap shows the filling dots — into a new list,
    // not each put in place: a crafted 35,000 gaps moved all after them each time)
    let mut with: Vec<Line> = Vec::with_capacity(out.len());
    for l in out {
        if let Some(p) = with.last().filter(|p| l.t - p.end > 5.) {
            let t = p.end + 0.5;
            with.push(Line::new(t, ""));
        }
        with.push(l);
    }
    with
}

/// AMLL's translations and backing vocals (fetch::ttml_to_yrc's rows after the word timing: "[t<ms>,<length>]words",
/// "[b<ms>,<length>](start,length,0)word…") put on the lines starting at that ms: a translation on a line with none
/// yet, backing vocals after any it has — their pieces with no space between one word, as the sung words' are. A row no
/// line starts at (a credit line's): left out.
fn extras(ls: &mut [Line], raw: &str) {
    let at: HashMap<u64, usize> = ls.iter().enumerate().map(|(i, l)| ((l.t * 1000.).round() as u64, i)).collect();
    for row in most(raw).split('\n').filter(|r| r.len() <= 10_000) {
        let (row, b) = (row.strip_suffix('\r').unwrap_or(row), row.as_bytes());
        if b.first() != Some(&b'[') || !matches!(b.get(1), Some(b't' | b'b')) {
            continue;
        }
        let Some(a) = digits(b, 2).filter(|&a| b.get(a) == Some(&b',')) else { continue };
        let Some(z) = digits(b, a + 1).filter(|&z| b.get(z) == Some(&b']')) else { continue };
        let Some(&i) = row[2..a].parse::<u64>().ok().and_then(|ms| at.get(&ms)) else { continue };
        let (l, rest) = (&mut ls[i], &row[z + 1..]);
        if b[1] == b't' {
            if l.tr.is_empty() {
                l.tr = rest.trim().to_string();
            }
            continue;
        }
        let mut glue = false;
        for (t, d, w) in timed_parts(rest, b'(', b')') {
            let (t, e) = (t as f64 / 1000., t.saturating_add(d) as f64 / 1000.);
            match l.bg.last_mut().filter(|_| glue) {
                Some(x) => (x.w, x.e) = (x.w.clone() + w.trim_end(), e),
                None if !w.trim().is_empty() => l.bg.push(Word { w: w.trim().to_string(), t, e }),
                None => {}
            }
            glue = !w.is_empty() && !w.ends_with(sp);
        }
    }
}

// a word's skeleton: its Latin letters without vowels, h and doubled letters ("teray" → "tr", "dill" → "dl"); other
// scripts' as they are
fn bones(k: &str) -> String {
    let mut out: Vec<char> = k.chars().filter(|c| !"aeiouyh".contains(*c)).collect();
    out.dedup();
    out.into_iter().collect()
}

struct W {
    w: String,
    k: String,
    kl: usize,
    bk: String,
    t: f64,
    e: f64,
    first: bool,
    b: Option<usize>, // (the timed word it is paired with)
}

// the same word: the same letters, or one the other plus a letter or two ("thing"/"things", "goin"/"going"), or the same
// skeleton (a song in another language written in Latin letters is spelt every which way — "tere" and "teray")
fn same_word(a: &W, b: &W) -> bool {
    !a.k.is_empty() && !b.k.is_empty() && (a.k == b.k || (a.kl.min(b.kl) >= 3 && a.kl.abs_diff(b.kl) <= 2 && (a.k.starts_with(&b.k) || b.k.starts_with(&a.k))) || (a.bk.chars().count() >= 2 && a.bk == b.bk))
}

// The longest run of words the two share, in order, each pair `near` enough in time: the lyrics' words (aw) told their
// pairs among the timed ones (bw). How many were paired.
fn pair(aw: &mut [W], bw: &[W], table: &mut [u16], near: &dyn Fn(f64, f64) -> bool) -> usize {
    let (n, m) = (aw.len(), bw.len());
    let at = |i: usize, j: usize| i * (m + 1) + j;
    let same = |a: &W, b: &W| near(a.t, b.t) && same_word(a, b);
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[at(i, j)] = if same(&aw[i], &bw[j]) { table[at(i + 1, j + 1)] + 1 } else { table[at(i + 1, j)].max(table[at(i, j + 1)]) };
        }
    }
    for x in aw.iter_mut() {
        x.b = None;
    }
    let (mut i, mut j, mut matched) = (0, 0, 0);
    while i < n && j < m {
        if same(&aw[i], &bw[j]) && table[at(i, j)] == table[at(i + 1, j + 1)] + 1 {
            aw[i].b = Some(j);
            matched += 1;
            i += 1;
            j += 1;
        } else if table[at(i + 1, j)] >= table[at(i, j + 1)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    matched
}

/// The words from the line-timed lyrics (the open database's, written out with care), the timing from the word-timed
/// ones (exact to the syllable, but their words are often a little off — a misheard word, a credit or a singer's name as
/// a line). The two are lined up word by word: the longest run of words they share, in order, each pair within a few
/// seconds of each other. Each of the lyrics' words takes its time from its match — the whole moved onto the lyrics' own
/// line timing when the two are out of line (see `sh`) —; the words between matches are spread over the time between
/// them. A line with no match keeps its own time. Too few matches (another version, the same words in another script):
/// the timed lyrics as they are, if their lines start where the lyrics' do — else the lyrics' own lines.
pub fn merge_timed(timed: Vec<Line>, guide: &str) -> Vec<Line> {
    let a: Vec<Line> = if guide.is_empty() { Vec::new() } else { parse_lyrics(guide).into_iter().filter(Line::timed).collect() };
    let make = |w: &str, t: f64, e: f64, first: bool| {
        let k = letters(w);
        W { w: w.to_string(), kl: k.chars().count(), bk: bones(&k), k, t, e, first, b: None }
    };
    let mut aw: Vec<W> = Vec::new();
    let mut by_line: Vec<Vec<usize>> = Vec::new();
    for l in &a {
        let from = aw.len();
        aw.extend(l.text.split(' ').filter(|w| !w.is_empty()).enumerate().map(|(k, w)| make(w, l.t, f64::NAN, k == 0)));
        by_line.push((from..aw.len()).collect());
    }
    let bw: Vec<W> = timed.iter().flat_map(|l| l.words.iter()).map(|w| make(&w.w, w.t, w.e, false)).collect();
    // (each timed word's line, and whether a line of the lyrics has taken its translation and backing vocals yet)
    let (bl, mut used): (Vec<usize>, Vec<bool>) = (timed.iter().enumerate().flat_map(|(i, l)| std::iter::repeat_n(i, l.words.len())).collect(), vec![false; timed.len()]);
    let (n, m) = (aw.len(), bw.len());
    // ponytail: a table of every word against every word — two texts of thousands of words each (no song's) are left as they came
    if n == 0 || m == 0 || n * m > 40_000_000 {
        return timed;
    }
    let mut table = vec![0u16; (n + 1) * (m + 1)];
    // how far the timed words run after the lyrics' lines: the middle one of the gaps between each line's first word and its pair
    let median = |aw: &[W]| -> (usize, f64) {
        let mut r: Vec<f64> = aw.iter().filter(|x| x.first).filter_map(|x| x.b.map(|j| bw[j].t - x.t)).collect();
        r.sort_by(f64::total_cmp);
        (r.len(), r.get(r.len() >> 1).copied().unwrap_or(0.))
    };
    let wide = |a: f64, b: f64| (b - a).abs() < 12.;
    if (pair(&mut aw, &bw, &mut table, &wide) as f64) < n as f64 * 0.5 {
        let mut ds: Vec<f64> = timed.iter().filter(|l| !l.text.is_empty() && l.timed()).map(|l| l.t - a.iter().map(|g| g.t).min_by(|x, y| (x - l.t).abs().total_cmp(&(y - l.t).abs())).unwrap_or(0.)).collect();
        ds.sort_by(f64::total_cmp);
        let mid = if ds.is_empty() { 9. } else { ds[ds.len() >> 1] };
        let near = ds.iter().filter(|d| (**d - mid).abs() < 0.6).count();
        return if ds.len() >= 4 && mid > -0.25 && mid < 0.65 && near as f64 >= ds.len() as f64 * 0.6 { timed } else { a.iter().map(|l| Line::new(l.t, l.text.clone())).collect() };
    }
    // (paired within 12 s; then again within 2.5 s of how far the two run apart, so a chorus line isn't paired with its
    // next time round — unless that pairs too few: a version that drifts)
    let first = median(&aw).1;
    if (pair(&mut aw, &bw, &mut table, &|a, b| (b - a - first).abs() < 2.5) as f64) < n as f64 * 0.5 {
        pair(&mut aw, &bw, &mut table, &wide);
    }
    // a line whose words came from more than 1 s off the rest of the song (a stretch of another arrangement): its words'
    // timing dropped, the line at its own time
    let off = median(&aw).1;
    for ws in &by_line {
        if let Some(k) = ws.iter().position(|&x| aw[x].b.is_some()) {
            let x = &aw[ws[k]];
            if (bw[x.b.unwrap()].t - x.t - k as f64 * 0.25 - off).abs() > 1. {
                for &x in ws {
                    aw[x].b = None;
                }
            }
        }
    }
    let (runs, off) = median(&aw);
    // The word timing, when it's out of line with the line-timed lyrics' (its lines' first words usually 0–0.4 s after
    // their times), moved onto them, 0.2 s after: the words' own rhythm within each line is kept.
    let sh = if runs > 0 && (off > 0.45 || off < -0.1) { off - 0.2 } else { 0. };
    let mut out: Vec<Line> = Vec::new();
    for (li, l) in a.iter().enumerate() {
        let ws = &by_line[li];
        if !ws.iter().any(|&x| aw[x].b.is_some()) {
            out.push(Line::new(l.t + off - sh, l.text.clone()));
            continue;
        }
        // the matched words' times; those between, spread evenly (before the first: from where the line would start)
        let mut words: Vec<Word> = ws.iter().map(|&x| (aw[x].w.clone(), aw[x].b.map(|j| &bw[j]))).map(|(w, b)| Word { w, t: b.map_or(f64::NAN, |b| b.t - sh), e: b.map_or(f64::NAN, |b| b.e - sh) }).collect();
        let mut k = 0;
        while k < words.len() {
            if !words[k].t.is_nan() {
                k += 1;
                continue;
            }
            let mut z = k;
            while z < words.len() && words[z].t.is_nan() {
                z += 1;
            }
            let from = if k > 0 { words[k - 1].e } else { (l.t + off - sh).min(words[z].t - 0.2 * z as f64) };
            let to = if z < words.len() { words[z].t } else { from + 0.35 * (z - k) as f64 };
            for q in k..z {
                words[q].t = from + (to - from) * (q - k) as f64 / (z - k) as f64;
                words[q].e = from + (to - from) * (q - k + 1) as f64 / (z - k) as f64;
            }
            k = z;
        }
        out.push(Line { end: words[words.len() - 1].e, ..Line::new(words[0].t, l.text.clone()) });
        out.last_mut().unwrap().words = words;
        // (the translation and backing vocals of the timed line its first matched word is from, moved as its words were)
        if let Some(j) = ws.iter().find_map(|&x| aw[x].b).map(|j| bl[j]).filter(|&j| !std::mem::replace(&mut used[j], true)) {
            let o = out.last_mut().unwrap();
            (o.tr, o.bg) = (timed[j].tr.clone(), timed[j].bg.iter().map(|w| Word { t: w.t - sh, e: w.e - sh, ..w.clone() }).collect());
        }
    }
    for i in 1..out.len() {
        if out[i].t < out[i - 1].t {
            out[i].t = out[i - 1].t + 0.05; // (never out of order)
        }
    }
    for i in 0..out.len().saturating_sub(1) {
        // (a line's words all sung by the time the next one starts)
        let lim = out[i + 1].t;
        if out[i].words.is_empty() {
            continue;
        }
        for w in &mut out[i].words {
            w.t = w.t.min(lim);
            w.e = w.e.min(lim);
        }
        out[i].end = out[i].words[out[i].words.len() - 1].e;
    }
    // (a long break in the singing with no blank line for it: the filling dots)
    for i in (1..out.len()).rev() {
        let end = out[i - 1].end;
        if !end.is_nan() && end != 0. && out[i].t - end > 5. && !out[i - 1].text.is_empty() && !out[i].text.is_empty() {
            out.insert(i, Line::new(end + 0.5, ""));
        }
    }
    out
}

/// A word's syllables, in its own script: Latin, Cyrillic and Greek by their vowels; India's scripts by their aksharas
/// (each vowel, and each consonant not joined to the next by a virama: their Unicode blocks share one layout); Hangul
/// by its blocks, kana by its morae (the small ones part of the one before), Chinese characters one each.
pub fn syl_of(w: &str) -> usize {
    let cs: Vec<char> = w.chars().collect();
    let mut n = 0;
    for (i, ch) in cs.iter().enumerate() {
        let c = *ch as u32;
        if (0x900..=0xDFF).contains(&c) {
            let (o, nx) = (c & 0x7F, cs.get(i + 1).map_or(0, |x| *x as u32));
            if (0x05..=0x14).contains(&o) || (0x60..=0x61).contains(&o) || (((0x15..=0x39).contains(&o) || (0x58..=0x5F).contains(&o)) && !((nx & 0x7F) == 0x4D && nx >> 7 == c >> 7)) {
                n += 1;
            }
        } else if (0xAC00..=0xD7AF).contains(&c) || (0x4E00..=0x9FFF).contains(&c) || (0x3400..=0x4DBF).contains(&c) || ((0x3041..=0x30FF).contains(&c) && !"ぁぃぅぇぉゃゅょゎァィゥェォャュョヮ".contains(*ch)) {
            n += 1;
        }
    }
    if n == 0 {
        // (by its vowels, their accents aside: each run of them one syllable)
        let vowel = |c: char| "aeiouyаеёиоуыэюяіїєαεηιουω".contains(c);
        let flat = search::flat(w);
        n = flat.chars().zip(std::iter::once(' ').chain(flat.chars())).filter(|(c, before)| vowel(*c) && !vowel(*before)).count();
    }
    n.max(1)
}

/// A song's pace, from its own lines: the time a syllable takes, as the quicker of its lines are sung (a line's time to
/// the next one holds its breath and pauses too: the quicker third is closer to the words themselves) — a rapper's
/// ~0.13 s, a ballad's ~0.3; the words of a line with no word timing are spread at it.
pub fn pace_of(ls: &[Line]) -> f64 {
    let mut r: Vec<f64> = ls
        .windows(2)
        .filter_map(|p| {
            let (gap, n) = (p[1].t - p[0].t, p[0].text.split_whitespace().map(syl_of).sum::<usize>());
            (n >= 4 && gap > 0. && gap < 12.).then(|| gap / n as f64)
        })
        .collect();
    r.sort_by(f64::total_cmp);
    if r.len() >= 5 {
        r[r.len() / 3].clamp(0.11, 0.32)
    } else {
        0.24
    }
}

// Word stamps can be jittery: a word that ends before it starts, two at the same instant, one that jumps back. Left as
// they are, the fill flashes or runs backwards. Made clean here: inside the line, each word starting no earlier than
// the one before, and lasting at least a short moment (the eye needs it).
const WORD_MIN: f64 = 0.09;
pub fn clean_word_times(mut wt: Vec<(f64, f64)>, start: f64, end: f64) -> Vec<(f64, f64)> {
    let n = wt.len();
    let span = (end - start).max(n as f64 * WORD_MIN);
    let mut prev = start;
    for i in 0..n {
        let t = if wt[i].0.is_finite() { wt[i].0 } else { prev }; // (a missing stamp: carry on from the last)
        let t = prev.max(t.min(start + span - (n - i) as f64 * WORD_MIN)); // (room for the words still to come)
        let next = wt.get(i + 1).map(|x| x.0).filter(|x| x.is_finite()).unwrap_or(start + span);
        let e = if wt[i].1.is_finite() { wt[i].1 } else { next };
        wt[i] = (t, (t + WORD_MIN).max(e.min(start + span))); // (at least a moment, never past the line)
        prev = t + WORD_MIN;
    }
    wt
}

/// A line appears this long before it is sung, so it can be read in time.
pub const LEAD: f64 = 0.25;

/// The timed line being sung at t (None: before the first; the first counts from when it starts, so at 0:00 it's the intro).
pub fn line_at(ls: &[Line], t: f64) -> Option<usize> {
    let mut idx = None;
    for (i, l) in ls.iter().enumerate() {
        if l.t > t + if i > 0 { LEAD } else { 0. } {
            break;
        }
        idx = Some(i);
    }
    idx
}

/// How long after t line_at names a later line, in the song's seconds; None: no more to come.
pub fn next_line_in(ls: &[Line], t: f64) -> Option<f64> {
    ls.iter().enumerate().map(|(i, l)| l.t - t - if i > 0 { LEAD } else { 0. }).find(|w| *w > 0.)
}

/// Timed lines moved onto YouTube Music's timing of the same recording (`refs`: their lines' starts and words), the
/// page's alignTo: by how far the lines both have run apart — the middle of those gaps, so a chorus line matched to its
/// other time doesn't count —; then a line timed only as a whole (no word timing) starts where theirs does, when that's
/// within 1.5 s. Only lines with the very same letters pair; too few alike, or their gaps all over the place: as they are.
pub fn align_to(ls: &mut [Line], refs: &[(f64, String)]) {
    let mut at: HashMap<String, Vec<f64>> = HashMap::new();
    for (t, text) in refs {
        let k = letters(text);
        if !k.is_empty() {
            at.entry(k).or_default().push(*t);
        }
    }
    // (theirs closest to a line of ours with its letters: the first such, as the page's loop has it)
    let near = |l: &Line| at.get(&letters(&l.text)).and_then(|ts| ts.iter().copied().min_by(|a, b| (a - l.t).abs().total_cmp(&(b - l.t).abs())));
    let sung = ls.iter().filter(|l| !l.text.is_empty()).count() as f64;
    let mut gaps: Vec<f64> = ls.iter().filter(|l| !l.text.is_empty()).filter_map(|l| near(l).map(|b| b - l.t)).filter(|g| g.abs() < 10.).collect();
    if (gaps.len() as f64) < 4f64.max(sung * 0.3) {
        return;
    }
    gaps.sort_by(f64::total_cmp);
    let sh = gaps[gaps.len() / 2];
    if (gaps.iter().filter(|g| (*g - sh).abs() < 0.5).count() as f64) < gaps.len() as f64 * 0.5 {
        return;
    }
    for l in ls.iter_mut() {
        l.t += sh;
        l.end += sh; // (NaN, not said, stays so)
        for w in l.words.iter_mut().chain(&mut l.bg) {
            w.t += sh;
            w.e += sh;
        }
        if l.words.is_empty() && !l.text.is_empty() {
            if let Some(b) = near(&*l).filter(|b| (b - l.t).abs() < 1.5) {
                l.t = b;
            }
        }
    }
    ls.sort_by(|a, b| a.t.total_cmp(&b.t));
}

/// A section of the song: its name ("Verse 1", "Chorus"), its count ("×2"), its lines.
#[derive(Clone, Debug, Default)]
pub struct Sec {
    pub name: String,
    pub tag: String,
    pub lines: Vec<usize>,
}

struct Run {
    lines: Vec<usize>,
    rep: bool,
    tier: usize,
    brk: bool,
    name: String,
    tag: String,
}

/// Song sections from the lyrics themselves. Lines sung once are verse material; lines that come back are the chorus,
/// and a block that comes back less often right before it is the pre-chorus. Every sung line is told its section.
pub fn label_sections(ls: &mut [Line]) -> Vec<Sec> {
    let key = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut count: HashMap<String, usize> = HashMap::new();
    for l in ls.iter().filter(|l| !l.text.is_empty()) {
        *count.entry(key(&l.text)).or_default() += 1;
    }
    // 1) runs of lines one after the other that are all new or all returning (at the same rate); a gap ends a run
    let mut runs: Vec<Run> = Vec::new();
    let (mut open, mut after_break) = (false, false);
    for (i, l) in ls.iter().enumerate() {
        if l.text.is_empty() {
            open = false;
            after_break = true;
            continue;
        }
        let t = count[&key(&l.text)].min(6); // (how many times this line is sung)
        if !open || runs.last().is_none_or(|c| (t > 1) != c.rep || (c.rep && t != c.tier)) {
            runs.push(Run { lines: Vec::new(), rep: t > 1, tier: t, brk: after_break && !runs.is_empty(), name: String::new(), tag: String::new() });
            after_break = false;
            open = true;
        }
        runs.last_mut().unwrap().lines.push(i);
    }
    // 2) a lone returning line (an ad-lib, a doubled hook) joins the returning block next to it, then neighbouring
    //    blocks of the same kind with no gap between them become one
    let mut i = 0;
    while i < runs.len() {
        let brk = runs[i].brk;
        if !runs[i].rep || runs[i].lines.len() > 1 {
            i += 1;
        } else if i > 0 && runs[i - 1].rep && !brk {
            let r = runs.remove(i);
            runs[i - 1].lines.extend(r.lines);
        } else if i + 1 < runs.len() && runs[i + 1].rep && !runs[i + 1].brk {
            let r = runs.remove(i);
            runs[i].lines.splice(0..0, r.lines);
            runs[i].brk = brk;
        } else if i > 0 && !brk {
            let r = runs.remove(i); // (an ad-lib inside a verse stays in the verse)
            runs[i - 1].lines.extend(r.lines);
        } else {
            i += 1;
        }
    }
    let mut i = 1;
    while i < runs.len() {
        let (r, p) = (&runs[i], &runs[i - 1]);
        if !r.brk && r.rep == p.rep && (!r.rep || r.tier == p.tier) {
            let r = runs.remove(i);
            runs[i - 1].lines.extend(r.lines);
        } else {
            i += 1;
        }
    }
    // 3) names
    let top = runs.iter().filter(|r| r.rep && r.lines.len() > 1).map(|r| r.tier).max().unwrap_or(0);
    let is_chorus = |r: &Run| r.rep && r.lines.len() > 1 && r.tier == top;
    let (mut verse, mut chorus) = (0, 0);
    for k in 0..runs.len() {
        let (r, p, n) = (&runs[k], k.checked_sub(1).map(|i| &runs[i]), runs.get(k + 1));
        let mut tag = String::new();
        let name = if is_chorus(r) {
            chorus += 1;
            if chorus > 1 {
                tag = format!("×{chorus}");
            }
            "Chorus".to_string()
        } else if r.rep {
            (if n.is_some_and(|n| is_chorus(n) && !n.brk) { "Pre-chorus" } else if p.is_some_and(is_chorus) && !r.brk { "Post-chorus" } else { "Hook" }).to_string()
        } else if k == 0 && r.lines.len() <= 2 && n.is_some_and(|n| n.brk) {
            "Intro".to_string()
        } else if k == runs.len() - 1 && chorus > 0 {
            "Outro".to_string()
        } else if chorus >= 2 && runs[k + 1..].iter().any(is_chorus) {
            "Bridge".to_string()
        } else if let Some(p) = p.filter(|p| !p.rep && p.name.starts_with("Verse")) {
            p.name.clone() // (the same verse, carrying on after a pause)
        } else {
            verse += 1;
            format!("Verse {verse}")
        };
        runs[k].name = name;
        runs[k].tag = tag;
    }
    for (k, r) in runs.iter().enumerate() {
        for &l in &r.lines {
            ls[l].sec = Some(k);
        }
    }
    runs.into_iter().map(|r| Sec { name: r.name, tag: r.tag, lines: r.lines }).collect()
}

/// A row of the song map: a section (or the intro, or a break in the singing), and when it starts.
#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    pub tag: String,
    pub t: f64,
    pub brk: bool,
    pub sec: Option<usize>,
}

/// The song map's rows: the intro, each section, each break (their ends: the next one's start, the last one's the song's).
pub fn map_rows(ls: &[Line], secs: &[Sec]) -> Vec<Row> {
    let mut rows = vec![Row { name: "Intro".into(), tag: String::new(), t: 0., brk: false, sec: None }];
    for (i, l) in ls.iter().enumerate() {
        if l.text.is_empty() {
            rows.push(Row { name: "Instrumental".into(), tag: String::new(), t: l.t, brk: true, sec: None });
        } else if let Some(s) = l.sec.filter(|&s| secs[s].lines.first() == Some(&i)) {
            rows.push(Row { name: secs[s].name.clone(), tag: secs[s].tag.clone(), t: l.t, brk: false, sec: Some(s) });
        }
    }
    if rows.len() > 1 && rows[1].t < 1.5 {
        rows.remove(0); // (the singing starts right away: no intro row)
    }
    rows
}

/// The stage's three lines while line `idx` is sung: the one before, the sung one's words (three dots for a gap), the
/// one after — and when each of those words starts and ends, in song seconds.
#[derive(Clone, Debug, Default)]
pub struct Deck {
    pub prev: String,
    pub words: Vec<String>,
    pub accent: Option<usize>, // (the longest word, set apart — only on lines with room for the contrast)
    pub rest: bool,            // (a gap: the dots)
    pub next: String,
    pub times: Vec<(f64, f64)>,
}

pub fn deck(ls: &[Line], idx: usize, dur: f64, pace: f64) -> Deck {
    // (Settings › Romanize lyrics: this line and the two beside it in Latin letters, its timed words one for one, before
    // its words are picked apart — as the page's buildStage takes them from lyrDisp: roman.rs)
    let roman = |l: &Line| Line { text: crate::roman::shown(&l.text).into_owned(), words: l.words.iter().map(|w| Word { w: crate::roman::shown_word(&l.text, &w.w).into_owned(), ..w.clone() }).collect(), ..l.clone() };
    let shown: Vec<Line> = if crate::roman::on() { ls[idx.saturating_sub(1)..ls.len().min(idx + 2)].iter().map(roman).collect() } else { Vec::new() };
    let (ls, idx) = if shown.is_empty() { (ls, idx) } else { (&shown[..], idx.min(1)) };
    let line = &ls[idx];
    let rest = line.text.is_empty();
    let words: Vec<String> = if rest {
        vec!["●".into(); 3]
    } else if line.words.is_empty() {
        line.text.split(sp).filter(|w| !w.is_empty()).map(str::to_string).collect()
    } else {
        line.words.iter().map(|w| w.w.clone()).collect()
    };
    let len = |w: &String| w.encode_utf16().count();
    let accent = (!rest && words.len() > 2).then(|| (0..words.len()).fold(0, |best, i| if len(&words[i]) > len(&words[best]) { i } else { best }));
    let end = ls.get(idx + 1).map_or(if dur > 0. { dur } else { line.t + 5. }, |n| n.t);
    let times = if rest {
        // (a break in the singing: the dots fill up as the next line comes)
        let g = (end - line.t) / words.len() as f64;
        (0..words.len()).map(|i| (line.t + i as f64 * g, line.t + (i + 1) as f64 * g)).collect()
    } else if !line.words.is_empty() {
        // (timed in the lyrics themselves: exact)
        let w = &line.words;
        clean_word_times((0..w.len()).map(|i| (w[i].t, if w[i].e.is_nan() { w.get(i + 1).map_or(end.min(w[i].t + 0.6), |n| n.t) } else { w[i].e })).collect(), line.t, end)
    } else {
        // (no word timing: by their syllables, at the song's own pace)
        let syl: Vec<usize> = words.iter().map(|w| syl_of(w)).collect();
        let total = syl.iter().sum::<usize>() as f64;
        let span = ((end - line.t) * 0.85).min(total * pace + 0.2);
        let mut acc = 0;
        syl.iter().map(|n| (line.t + span * acc as f64 / total, { acc += n; line.t + span * acc as f64 / total })).collect()
    };
    // (Customize › Lyrics: the lines around the sung one shown or not, its bigger accent word or not)
    let k = super::stage::lk();
    let accent = accent.filter(|_| k.accent);
    let (prev, next) = (ls[..idx].last().filter(|_| k.prev).map_or(String::new(), |p| p.text.clone()), ls.get(idx + 1).filter(|_| k.next).map_or(String::new(), |n| if n.text.is_empty() { "♪".into() } else { n.text.clone() }));
    Deck { prev, words, accent, rest, next, times }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the phone's wake for the lock screen's line: just before the wait is over the line is the same, just after, the next
    #[test]
    fn the_next_lines_wait_is_line_ats() {
        let ls = [Line::new(5., "a"), Line::new(8., "b"), Line::new(12., "c")];
        for t in [0., 4.9, 5., 7., 7.75, 9.] {
            let w = next_line_in(&ls, t).unwrap();
            assert!(line_at(&ls, t + w - 0.001) == line_at(&ls, t) && line_at(&ls, t + w + 0.001) != line_at(&ls, t), "{t} {w}");
        }
        assert_eq!(next_line_in(&ls, 11.75), None);
    }

    #[test]
    fn lrc_is_read_as_the_page_reads_it() {
        let l = parse_lyrics("[offset:+500]\n[ar: Someone]\n[00:12.50] First  line \n[00:10.00][01:00.00]Twice\nJust words\n[00:20.00]<00:20.00>Hel<00:20.30>lo <00:20.90>world");
        let got: Vec<(f64, &str)> = l.iter().map(|x| (if x.timed() { x.t } else { -1. }, x.text.as_str())).collect();
        assert_eq!(got, vec![(-1., "Just words"), (9.5, "Twice"), (12., "First line"), (19.5, "Hello world"), (59.5, "Twice")]);
        assert_eq!(l[3].words.iter().map(|w| (w.w.as_str(), (w.t * 10.).round())).collect::<Vec<_>>(), vec![("Hello", 195.), ("world", 204.)]);
        assert!(l[3].words.iter().all(|w| w.e.is_nan()) && l[2].words.is_empty());
    }

    #[test]
    fn word_timing_is_read_and_gaps_marked() {
        let guide = "[00:01.00]I'm going home\n[00:20.00]Empty (oh)";
        let l = parse_yrc("[1000,2000](1000,300,0)I'm(1300,300,0)going (1700,500,0)ho(2200,300,0)me (2500,100,0),\n[900,100](900,100,0)Vocals: (950,50,0)Somebody\n[20000,1500](20000,700,0)Empty（(20800,700,0)oh）", guide);
        assert_eq!(l.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), vec!["I'm going home,", "", "Empty (oh)"]);
        assert_eq!(l[0].words.iter().map(|w| (w.w.as_str(), w.t, w.e)).collect::<Vec<_>>(), vec![("I'm", 1., 1.3), ("going", 1.3, 1.6), ("home,", 1.7, 2.6)]);
        assert_eq!((l[1].t, l[2].t, l[2].end), (3.5, 20., 21.5));
        // (without the guide the two pieces with no space between are one word)
        assert_eq!(parse_yrc("[1000,2000](1000,300,0)I'm(1300,300,0)going", "")[0].text, "I'mgoing");
    }

    #[test]
    fn a_word_source_is_moved_onto_the_lyrics_own_lines() {
        let guide = "[00:10.00]Walking down the road\n[00:14.00]Nothing more to say\n[00:18.00]Under silver skies\n[00:22.00]Walking down the road";
        let row = |at: u64, words: &[&str]| format!("[{at},3000]") + &words.iter().enumerate().map(|(i, w)| format!("({},400,0){w} ", at + i as u64 * 500)).collect::<String>();
        // the word source 1.9 s late, one word misheard ("rode"), one line of its own
        let late = [row(11900, &["Walking", "down", "the", "rode"]), row(15900, &["Nothing", "more", "to", "say"]), row(19900, &["Under", "silver", "skies"]), row(23900, &["Walking", "down", "the", "road"])].join("\n");
        let m = merge_timed(parse_yrc(&late, guide), guide);
        assert_eq!(m.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["Walking down the road", "Nothing more to say", "Under silver skies", "Walking down the road"]);
        // (each line's first word 0.2 s after the lyrics' own time for it, the words' rhythm kept)
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(m[0].t, 10.2) && near(m[1].t, 14.2) && near(m[3].t, 22.2), "{:?}", m.iter().map(|l| l.t).collect::<Vec<_>>());
        assert!(near(m[0].words[1].t, 10.7) && near(m[0].words[1].e, 11.1) && m[0].words[3].w == "road");
        // in line already (0.3 s after): left where it is
        let fine = [row(10300, &["Walking", "down", "the", "road"]), row(14300, &["Nothing", "more", "to", "say"]), row(18300, &["Under", "silver", "skies"]), row(22300, &["Walking", "down", "the", "road"])].join("\n");
        assert!(near(merge_timed(parse_yrc(&fine, guide), guide)[0].t, 10.3));
        // another song's words: the lyrics' own lines, no word timing nothing has checked
        let other = [row(3000, &["Something", "else", "entirely"]), row(8000, &["Not", "this", "song"]), row(30000, &["At", "all"]), row(40000, &["No", "really"])].join("\n");
        let m = merge_timed(parse_yrc(&other, guide), guide);
        assert!(m.len() == 4 && m.iter().all(|l| l.words.is_empty()) && m[0].t == 10.);
    }

    #[test]
    fn sections_are_named_from_the_lines() {
        let mut text = String::new();
        let mut t = 5;
        for block in [vec!["v1 a", "v1 b", "v1 c"], vec!["hook one", "hook two"], vec![""], vec!["v2 a", "v2 b"], vec!["hook one", "hook two"], vec!["bridge x"], vec!["hook one", "hook two"], vec!["bye"]] {
            for l in block {
                text += &format!("[00:{t:02}.00]{l}\n");
                t += if l.is_empty() { 8 } else { 3 };
            }
        }
        let mut ls: Vec<Line> = parse_lyrics(&text);
        let secs = label_sections(&mut ls);
        assert_eq!(secs.iter().map(|s| format!("{}{} {}", s.name, s.tag, s.lines.len())).collect::<Vec<_>>(), vec!["Verse 1 3", "Chorus 2", "Verse 2 2", "Chorus×2 2", "Bridge 1", "Chorus×3 2", "Outro 1"]);
        let rows = map_rows(&ls, &secs);
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["Intro", "Verse 1", "Chorus", "Instrumental", "Verse 2", "Chorus", "Bridge", "Chorus", "Outro"]);
        assert_eq!((line_at(&ls, 4.9), line_at(&ls, 5.), line_at(&ls, 7.8), line_at(&ls, 999.)), (None, Some(0), Some(1), Some(ls.len() - 1)));
    }

    #[test]
    fn words_are_lit_in_order_at_the_songs_pace() {
        assert_eq!((syl_of("beautiful"), syl_of("rhythm"), syl_of("प्यार"), syl_of("사랑해"), syl_of("привет"), syl_of("café")), (3, 1, 2, 3, 2, 2));
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let c = clean_word_times(vec![(1., 0.5), (1., f64::NAN), (0.2, 9.)], 1., 2.);
        assert!([(1., 1.09), (1.09, 1.18), (1.18, 2.)].iter().zip(&c).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)), "{c:?}");
        let ls = parse_lyrics("[00:10.00]One two three four\n[00:14.00]\n[00:30.00]Five");
        let d = deck(&ls, 0, 100., 0.24);
        assert_eq!((d.words.len(), d.accent, d.next.as_str(), d.prev.as_str()), (4, Some(2), "♪", ""));
        assert!(d.times[0].0 == 10. && d.times.windows(2).all(|p| p[0].1 <= p[1].0 + 1e-9) && d.times[3].1 <= 14.);
        let gap = deck(&ls, 1, 100., 0.24);
        assert!(gap.rest && gap.words == ["●", "●", "●"] && near(gap.times[2].1, 30.) && gap.prev == "One two three four" && gap.next == "Five");
        assert_eq!(deck(&ls, 2, 100., 0.24).times[0].0, 30.);
    }

    #[test]
    fn lines_are_moved_onto_the_music_pages_timing_as_the_page_moves_them() {
        let texts = ["Drums are rolling", "Every window", "Crystal parade", "Colours falling", "Crystal parade", "Hold the music"];
        let ours = || -> Vec<Line> { texts.iter().enumerate().map(|(i, x)| Line::new(8. + 4. * i as f64, *x)).collect() };
        // theirs 3 s later, and one of their chorus lines 0.9 s off the rest: the middle gap, then that line snapped to theirs
        let mut refs: Vec<(f64, String)> = texts.iter().enumerate().map(|(i, x)| (11. + 4. * i as f64, x.to_string())).collect();
        refs[4].0 = 27.9;
        let mut ls = ours();
        ls[1].words = vec![Word { w: "Every".into(), t: 12., e: 12.4 }, Word { w: "window".into(), t: 12.4, e: f64::NAN }];
        ls[1].end = 14.;
        align_to(&mut ls, &refs);
        let at: Vec<f64> = ls.iter().map(|l| l.t).collect();
        assert_eq!(at, vec![11., 15., 19., 23., 27.9, 31.]);
        assert_eq!((ls[1].words[0].t, ls[1].words[0].e, ls[1].end), (15., 15.4, 17.));
        assert!(ls[1].words[1].e.is_nan());
        // too few lines alike (two: under the page's four — its first three would pair four of ours, the chorus
        // twice), or theirs all over the place: ours as they are
        let mut few = ours();
        align_to(&mut few, &refs[..2]);
        assert_eq!(few[0].t, 8.);
        let scattered: Vec<(f64, String)> = texts.iter().enumerate().map(|(i, x)| (8. + 4. * i as f64 + [0., 2., -3., 4.5, 1., -1.][i], x.to_string())).collect();
        let mut ls = ours();
        align_to(&mut ls, &scattered);
        assert_eq!(ls[0].t, 8.);
    }

    // Crafted lyrics are read at once: a line of 100,000 stamps and a MB of words (each stamp a copy of the line: 100 GB
    // asked of the computer); timed word by word, ":" after ":" (a credit looked for at each: hours), a row of 100,000
    // "(" (moved about one by one), a guide of 100,000 words after "a" (looked through at each piece), 35,000 gaps (all
    // after each moved); and times past the largest number (they wrapped round to the song's start)
    #[test]
    fn crafted_lyrics_are_read_at_once() {
        let t = std::time::Instant::now();
        let ls = parse_lyrics(&("[0:0]".repeat(100_000) + &"a".repeat(1 << 20)));
        assert!(ls.len() == 64 && ls.iter().all(|l| l.t == 0. && l.text.len() == (1 << 20) - 500_000), "{}", ls.len());
        assert!(!credit_line(&":".repeat(1 << 20)) && credit_line(&format!("{} programming {}: x", "a".repeat(29), "b".repeat(29))), "a credit as long as one can be");
        assert_eq!(parse_yrc(&format!("[0,1000](0,1000,0){}", ":".repeat(9000)), "").len(), 1);
        assert!(parse_yrc(&format!("[0,1000]{}", "(0,1,0)( ".repeat(100_000)), "").is_empty(), "a row too long for a sung line");
        let guide: String = (0..120_000).map(|k| format!("a w{k} ")).collect();
        let rows: String = (0..100).map(|k| format!("[{k}000,1000]{}\n", "(0,1,0)a(0,1,0)c(0,1,0) ".repeat(400))).collect();
        assert_eq!(parse_yrc(&rows, &guide).len(), 100);
        let gaps: String = (0..35_000u64).map(|k| format!("[{},1](0,1,0)a\n", k * 6000)).collect();
        assert_eq!(parse_yrc(&gaps, "").len(), 69_999, "a blank line in each gap");
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
        let ls = parse_yrc("[18446744073709551615,5](18446744073709551615,5,0)a", "");
        assert!(ls[0].end >= ls[0].t && ls[0].words[0].e >= ls[0].words[0].t, "{:?}", ls[0]);
    }

    // AMLL's translations and backing vocals (fetch::ttml_to_yrc's rows): on the lines starting where they say — a credit
    // line's dropped with it, a second translation not taken, the backing vocals' pieces with no space between one word
    // —; word timing without them read as ever; carried onto the lyrics' own lines, moved as their words are
    #[test]
    fn translations_and_backing_vocals_go_with_their_lines() {
        let sung = "[1000,2000](1000,500,0)Hola (1500,500,0)amigo\n[3000,1000](3000,500,0)Adios\n[500,100](500,100,0)Vocals: (550,50,0)Somebody";
        let raw = format!("{sung}\n[t1000,2000]Hello friend\n[b1000,2000](2500,200,0)(o(2700,200,0)oh) (2900,300,0)yeah\n[t500,100]Credits\n[t3000,1000]Bye\n[t3000,1000]Not this\n[b9999,1](9999,1,0)nobody");
        let (l, plain) = (parse_yrc(&raw, ""), parse_yrc(sung, ""));
        assert_eq!(l.iter().map(|x| (x.text.as_str(), x.tr.as_str())).collect::<Vec<_>>(), [("Hola amigo", "Hello friend"), ("Adios", "Bye")]);
        assert_eq!(l[0].bg.iter().map(|w| (w.w.as_str(), w.t, w.e)).collect::<Vec<_>>(), [("(ooh)", 2.5, 2.9), ("yeah", 2.9, 3.2)]);
        assert!(l[1].bg.is_empty() && plain.iter().all(|x| x.tr.is_empty() && x.bg.is_empty()));
        let same = |ls: &[Line]| ls.iter().map(|x| (x.t, x.end, x.text.clone(), x.words.clone())).collect::<Vec<_>>();
        assert_eq!(same(&l), same(&plain));
        // (the word timing 1.9 s late: onto the lyrics' lines, 0.2 s after them, the backing vocals with their words)
        let guide = "[00:01.00]Hola amigo\n[00:03.00]Adios";
        let late = "[2900,2000](2900,500,0)Hola (3400,500,0)amigo\n[4900,1000](4900,500,0)Adios\n[t2900,2000]Hello friend\n[b2900,2000](4400,400,0)(ooh)";
        let m = merge_timed(parse_yrc(late, guide), guide);
        assert_eq!(m.iter().map(|x| (x.text.as_str(), x.tr.as_str(), x.bg.len())).collect::<Vec<_>>(), [("Hola amigo", "Hello friend", 1), ("Adios", "", 0)]);
        assert!((m[0].words[0].t - 1.2).abs() < 1e-9 && (m[0].bg[0].t - 2.7).abs() < 1e-9 && (m[0].bg[0].e - 3.1).abs() < 1e-9, "{:?}", m[0]);
        // (lined up to another timing of the same recording: the backing vocals moved too)
        let mut ls = m.clone();
        let refs: Vec<(f64, String)> = [(1.7, "Hola amigo"), (3.7, "Adios"), (5.7, "Hola amigo"), (7.7, "Adios")].map(|(t, s)| (t, s.to_string())).to_vec();
        ls.extend(m.iter().map(|x| Line { t: x.t + 4., words: x.words.iter().map(|w| Word { t: w.t + 4., e: w.e + 4., ..w.clone() }).collect(), bg: Vec::new(), ..x.clone() }));
        align_to(&mut ls, &refs);
        assert!((ls[0].t - 1.7).abs() < 1e-9 && (ls[0].bg[0].t - 3.2).abs() < 1e-9, "{:?}", ls[0]);
    }
}
