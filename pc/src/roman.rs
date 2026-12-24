// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Romanized lyrics (Settings › Romanize lyrics): a line in another script shown in Latin letters, so it can be sung
// along — on the device, at once, as the page's ROMAN has it (index.html), table for table and rule for rule: Korean,
// Russian's Cyrillic, Greek, Japanese kana and India's nine scripts. Chinese and Japanese kanji stay as they are. Where
// the lyrics' stage draws a line or a word it asks `shown` or `shown_word` (lyrics/stage.rs, lyrics/timing.rs's deck).
use crate::App;
use eframe::egui;
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

// (the setting, for the stage's drawing, which has no App: read back as the app starts, kept as it's changed)
static ON: AtomicBool = AtomicBool::new(false);

/// Whether Settings › Romanize lyrics is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// A line as it's shown (the page's lyrDisp): in Latin letters when the setting's on and its script needs it, else as
/// it is.
pub fn shown(line: &str) -> Cow<'_, str> {
    if on() && has(line) { Cow::Owned(romanize(line)) } else { Cow::Borrowed(line) }
}

/// A word of a line timed by the word, as it's shown: when its line is romanized, so is the word, by itself — the
/// words map one for one, so their timing holds.
pub fn shown_word<'a>(line: &str, w: &'a str) -> Cow<'a, str> {
    if on() && has(line) { Cow::Owned(word(w)) } else { Cow::Borrowed(w) }
}

/// A line in Latin letters whatever the setting (the lyrics overlay's Romanised line): none when its script needs none.
pub fn line(s: &str) -> Option<String> {
    has(s).then(|| romanize(s)).filter(|r| r != s)
}

impl App {
    /// Once, as the app starts: the setting as kept (the page's key: "On", or nothing for Off).
    pub fn roman_start(&mut self) {
        ON.store(self.store.get("netherflow.romanize") == "On", Ordering::Relaxed);
    }

    /// Its Settings row (settings.rs, ROWS: Romanize lyrics, Off or On): the choice in force.
    pub fn roman_row(&self, label: &str) -> Option<String> {
        (label == "Romanize lyrics").then(|| if on() { "On" } else { "Off" }.to_string())
    }

    /// A choice pressed on it: the lyrics shown so at once, and kept (false: not its row).
    pub fn roman_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        if label != "Romanize lyrics" || !matches!(v, "Off" | "On") {
            return false;
        }
        ON.store(v == "On", Ordering::Relaxed);
        self.store.set("netherflow.romanize", if v == "On" { "On" } else { "" });
        true
    }
}

// ---------- the page's ROMAN: its tables, as it has them ----------
// Korean: a Hangul syllable block splits into initial, medial, final; each maps to Latin (Revised Romanization)
const KO_L: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
const KO_V: [&str; 21] = ["a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu", "eu", "ui", "i"];
const KO_T: [&str; 28] = ["", "g", "kk", "gs", "n", "nj", "nh", "d", "l", "lg", "lm", "lb", "ls", "lt", "lp", "lh", "m", "b", "bs", "s", "ss", "ng", "j", "ch", "k", "t", "p", "h"];
const CYR: &[(char, &str)] = &[
    ('а', "a"), ('б', "b"), ('в', "v"), ('г', "g"), ('д', "d"), ('е', "e"), ('ё', "yo"), ('ж', "zh"), ('з', "z"), ('и', "i"), ('й', "y"), ('к', "k"), ('л', "l"), ('м', "m"), ('н', "n"),
    ('о', "o"), ('п', "p"), ('р', "r"), ('с', "s"), ('т', "t"), ('у', "u"), ('ф', "f"), ('х', "kh"), ('ц', "ts"), ('ч', "ch"), ('ш', "sh"), ('щ', "shch"), ('ъ', ""), ('ы', "y"),
    ('ь', ""), ('э', "e"), ('ю', "yu"), ('я', "ya"),
];
const GRK: &[(char, &str)] = &[
    ('α', "a"), ('β', "v"), ('γ', "g"), ('δ', "d"), ('ε', "e"), ('ζ', "z"), ('η', "i"), ('θ', "th"), ('ι', "i"), ('κ', "k"), ('λ', "l"), ('μ', "m"), ('ν', "n"), ('ξ', "x"), ('ο', "o"),
    ('π', "p"), ('ρ', "r"), ('σ', "s"), ('ς', "s"), ('τ', "t"), ('υ', "y"), ('φ', "f"), ('χ', "ch"), ('ψ', "ps"), ('ω', "o"), ('ά', "a"), ('έ', "e"), ('ή', "i"), ('ί', "i"),
    ('ό', "o"), ('ύ', "y"), ('ώ', "o"), ('ϊ', "i"), ('ϋ', "y"), ('ΐ', "i"), ('ΰ', "y"),
];
// Japanese kana (hiragana + katakana share the layout, 0x60 apart): base syllables; small ya/yu/yo fold onto the i-row
const KANA: &[(char, &str)] = &[
    ('あ', "a"), ('い', "i"), ('う', "u"), ('え', "e"), ('お', "o"), ('か', "ka"), ('き', "ki"), ('く', "ku"), ('け', "ke"), ('こ', "ko"), ('さ', "sa"), ('し', "shi"), ('す', "su"),
    ('せ', "se"), ('そ', "so"), ('た', "ta"), ('ち', "chi"), ('つ', "tsu"), ('て', "te"), ('と', "to"), ('な', "na"), ('に', "ni"), ('ぬ', "nu"), ('ね', "ne"), ('の', "no"),
    ('は', "ha"), ('ひ', "hi"), ('ふ', "fu"), ('へ', "he"), ('ほ', "ho"), ('ま', "ma"), ('み', "mi"), ('む', "mu"), ('め', "me"), ('も', "mo"), ('や', "ya"), ('ゆ', "yu"),
    ('よ', "yo"), ('ら', "ra"), ('り', "ri"), ('る', "ru"), ('れ', "re"), ('ろ', "ro"), ('わ', "wa"), ('を', "o"), ('ん', "n"), ('が', "ga"), ('ぎ', "gi"), ('ぐ', "gu"),
    ('げ', "ge"), ('ご', "go"), ('ざ', "za"), ('じ', "ji"), ('ず', "zu"), ('ぜ', "ze"), ('ぞ', "zo"), ('だ', "da"), ('ぢ', "ji"), ('づ', "zu"), ('で', "de"), ('ど', "do"),
    ('ば', "ba"), ('び', "bi"), ('ぶ', "bu"), ('べ', "be"), ('ぼ', "bo"), ('ぱ', "pa"), ('ぴ', "pi"), ('ぷ', "pu"), ('ぺ', "pe"), ('ぽ', "po"), ('ゔ', "vu"),
];
const SMALL: &[(char, &str)] = &[('ゃ', "ya"), ('ゅ', "yu"), ('ょ', "yo")];
// India's scripts — Devanagari (Hindi, Marathi), Bengali, Gurmukhi (Punjabi), Gujarati, Odia, Tamil, Telugu, Kannada,
// Malayalam: Unicode lays the nine out alike (a block of 128 each from 0x0900, the same letter at the same place), so
// one table serves them all, in the everyday spelling songs are written in ("pyaar", "teri", "mein", "dilbar")
const IN: [&str; 9] = ["hi", "bn", "pa", "gu", "or", "ta", "te", "kn", "ml"];
const IN_C: [&str; 37] = ["k", "kh", "g", "gh", "n", "ch", "chh", "j", "jh", "n", "t", "th", "d", "dh", "n", "t", "th", "d", "dh", "n", "n", "p", "ph", "b", "bh", "m", "y", "r", "r", "l", "l", "zh", "v", "sh", "sh", "s", "h"]; // (0x15–0x39)
const IN_V: [&str; 16] = ["a", "aa", "i", "ee", "u", "oo", "ri", "li", "e", "e", "e", "ai", "o", "o", "o", "au"]; // (0x05–0x14: a vowel of its own)
const IN_M: [&str; 15] = ["aa", "i", "ee", "u", "oo", "ri", "ri", "e", "e", "e", "ai", "o", "o", "o", "au"]; // (0x3E–0x4C: a consonant's vowel sign; 0x62, 0x63: "li")
const IN_DOT: &[(&str, &str)] = &[("k", "q"), ("g", "gh"), ("j", "z"), ("ph", "f")]; // (a dot under: क़ ग़ ज़ फ़)
const IN_X: [&str; 8] = ["q", "kh", "gh", "z", "d", "dh", "f", "y"]; // (0x58–0x5F, the same as one letter: ड़ ਫ਼ য়…)

fn look<K: PartialEq + Copy>(t: &[(K, &'static str)], k: K) -> Option<&'static str> {
    t.iter().find(|x| x.0 == k).map(|x| x.1)
}

// the scripts it knows, by their Unicode blocks: a line with none of them is shown as it is
fn has(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{0400}'..='\u{04FF}' | '\u{0370}'..='\u{03FF}' | '\u{3040}'..='\u{30FF}' | '\u{0900}'..='\u{0D7F}'))
}

// (what the page's \s takes for a gap between words)
fn sp(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

// a line: each word by itself, the gaps between them as they are
fn romanize(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    let mut from = None;
    for (i, c) in s.char_indices() {
        if !sp(c) {
            from.get_or_insert(i);
            continue;
        }
        if let Some(a) = from.take() {
            out += &word(&s[a..i]);
        }
        out.push(c);
    }
    if let Some(a) = from {
        out += &word(&s[a..]);
    }
    out
}

// a word: one in India's scripts, or with kana, as a whole (their letters lean on each other); the rest letter by letter
fn word(w: &str) -> String {
    if w.chars().any(|c| ('\u{0900}'..='\u{0D7F}').contains(&c)) {
        return indic(w);
    }
    if w.chars().any(kana) {
        return jp(w);
    }
    let mut out = String::with_capacity(w.len() * 2);
    for c in w.chars() {
        one(c, &mut out);
    }
    out
}

// a Korean syllable, a Cyrillic or Greek letter (a capital's Latin starting with one: "Shch"); anything else as it is
fn one(ch: char, out: &mut String) {
    let c = ch as u32;
    if (0xAC00..=0xD7A3).contains(&c) {
        let x = (c - 0xAC00) as usize;
        *out += KO_L[x / 588];
        *out += KO_V[x % 588 / 28];
        *out += KO_T[x % 28];
        return;
    }
    let mut low = ch.to_lowercase();
    let lo = match (low.next(), low.next()) {
        (Some(l), None) => l,
        _ => return out.push(ch),
    };
    match look(CYR, lo).or_else(|| look(GRK, lo)) {
        Some(r) if lo == ch => *out += r,
        Some(r) => {
            let mut r = r.chars();
            out.extend(r.next().map(|f| f.to_ascii_uppercase()));
            *out += r.as_str();
        }
        None => out.push(ch),
    }
}

// katakana as hiragana (the same layout, 0x60 apart)
fn hira(c: char) -> char {
    match c as u32 {
        k @ 0x30A1..=0x30F6 => char::from_u32(k - 0x60).unwrap_or(c),
        _ => c,
    }
}

fn kana(c: char) -> bool {
    matches!(hira(c) as u32, 0x3041..=0x3096) || c == 'ー'
}

// a run of Japanese kana, left to right: small ゃゅょ fold onto the one before (きゃ, kya), っ doubles the next
// consonant, ー draws out the sound before; anything else (kanji, a small vowel) as it is
fn jp(w: &str) -> String {
    let w: Vec<char> = w.chars().collect();
    let (mut out, mut dbl, mut i) = (String::new(), false, 0);
    while i < w.len() {
        let h = hira(w[i]);
        if h == 'っ' {
            dbl = true;
        } else if h == 'ー' {
            if let Some(c) = out.chars().last() {
                out.push(c);
            }
        } else if let Some(r) = look(KANA, h) {
            let mut r = r.to_string();
            if let Some(y) = w.get(i + 1).and_then(|n| look(SMALL, hira(*n))) {
                r.pop();
                r += y;
                i += 1;
            }
            if dbl {
                out.push(r.as_bytes()[0] as char);
                dbl = false;
            }
            out += &r;
        } else {
            out.push(w[i]);
            dbl = false;
        }
        i += 1;
    }
    out
}

// a word in one of India's scripts, a token at a time: said as it is, a consonant (with its "a" or not), a vowel, a
// nasal sign (by its place in the block), Punjabi's addak (the next consonant doubled)
enum Tok {
    O(String),
    C(&'static str, bool),
    V(&'static str),
    N(u32),
    Dbl,
}

fn letter(x: &Tok) -> bool {
    matches!(x, Tok::C(..) | Tok::V(_))
}

// A consonant carries an "a" unless a sign silences it or a vowel sign takes its place; in Hindi, Punjabi and Gujarati
// that "a" isn't said at a word's end, nor after a vowel when a consonant with its own vowel follows (dil·bar,
// samajh·na) — left out there too (the page's rule of thumb: a few words come out a little off, "kesriya" for kesariya).
fn indic(w: &str) -> String {
    let mut t: Vec<Tok> = Vec::new();
    let mut sc = "";
    for ch in w.chars() {
        let c = ch as u32;
        if c == 0x200C || c == 0x200D {
            continue; // (joiners: how it's drawn, not said)
        }
        if !(0x0900..=0x0D7F).contains(&c) {
            t.push(Tok::O(ch.to_string()));
            continue;
        }
        let o = c & 0x7F;
        sc = IN[(c - 0x0900) as usize / 0x80];
        match o {
            0x15..=0x39 => t.push(Tok::C(if sc == "ta" && o == 0x24 { "th" } else { IN_C[o as usize - 0x15] }, true)),
            0x58..=0x5F => t.push(Tok::C(if o == 0x5C && sc != "hi" { "r" } else { IN_X[o as usize - 0x58] }, true)),
            0x7A..=0x7F if sc == "ml" => t.push(Tok::C(["n", "n", "r", "l", "l", "k"][o as usize - 0x7A], false)), // (Malayalam's consonants with no vowel)
            0x3C => {
                if let Some(Tok::C(x, _)) = t.last_mut() {
                    *x = look(IN_DOT, *x).unwrap_or(x);
                }
            }
            0x4D => {
                if let Some(Tok::C(_, a)) = t.last_mut() {
                    *a = false;
                }
            }
            0x3E..=0x4C | 0x62 | 0x63 => {
                if let Some(Tok::C(_, a)) = t.last_mut() {
                    *a = false;
                }
                t.push(Tok::V(if o >= 0x62 { "li" } else { IN_M[o as usize - 0x3E] }));
            }
            0x05..=0x14 => t.push(Tok::V(IN_V[o as usize - 5])),
            0x01 | 0x02 => t.push(Tok::N(o)),
            0x70 if sc == "pa" => t.push(Tok::N(o)),
            0x71 if sc == "pa" => t.push(Tok::Dbl), // (Punjabi's addak: the next consonant doubled)
            0x03 => t.push(Tok::O("h".into())),
            0x66..=0x6F => t.push(Tok::O((o - 0x66).to_string())),
            0x50 => t.push(Tok::O("om".into())),
            _ => {} // (dandas, the signs that only carry a vowel…: nothing said)
        }
    }
    let drops = matches!(sc, "hi" | "pa" | "gu");
    let n = t.iter().filter(|x| letter(x)).count();
    if (drops || sc == "bn") && n > 1 {
        if let Some(Tok::C(_, a)) = t.iter_mut().rev().find(|x| letter(x)) {
            *a = false; // (the word's last "a", unsaid)
        }
    }
    if drops {
        // (and between, right to left: an "a" after a vowel, before a consonant that has its own)
        for j in (1..t.len().saturating_sub(1)).rev() {
            let cons = |k: usize| match t.get(k) {
                Some(Tok::C(_, a)) => Some(*a),
                _ => None,
            };
            let vowel = |k: usize| matches!(t.get(k), Some(Tok::V(_)));
            if cons(j) == Some(true) && (vowel(j - 1) || cons(j - 1) == Some(true)) && cons(j + 1).is_some() && (cons(j + 1) == Some(true) || vowel(j + 2)) {
                if let Tok::C(_, a) = &mut t[j] {
                    *a = false;
                }
            }
        }
    }
    let short = |v: &'static str| match v {
        "aa" => "a",
        "ee" => "i",
        "oo" => "u",
        _ => v,
    };
    let mut out = String::new();
    let mut dbl = false;
    for (k, x) in t.iter().enumerate() {
        match x {
            Tok::O(s) => out += s,
            Tok::Dbl => dbl = true,
            Tok::N(o) => {
                // (said as the letter after it is: "ambar", "rang", "bangla", "malayalam")
                let nx = t[k + 1..].iter().find(|x| letter(x));
                let lips = matches!(nx, Some(Tok::C(c, _)) if matches!(c.as_bytes()[0], b'p' | b'b' | b'm'));
                out += if sc == "bn" && *o == 2 { "ng" } else if lips || (nx.is_none() && matches!(sc, "ta" | "te" | "kn" | "ml")) { "m" } else { "n" };
            }
            Tok::C(c, a) => {
                if dbl {
                    out.push(c.as_bytes()[0] as char);
                }
                out += c;
                if *a {
                    out += if sc == "bn" { "o" } else { "a" };
                }
                dbl = false;
            }
            Tok::V(v) => {
                let after = t[k + 1..].iter().filter(|x| letter(x)).count();
                let nasal = matches!(t.get(k + 1), Some(Tok::N(_))) && !t[k + 2..].iter().any(letter);
                out += if sc == "bn" {
                    short(v) // (Bengali: one length)
                } else if drops && after == 0 && !nasal && n > 1 {
                    short(v) // ("tera", "teri", "tu"; a vowel that's the whole word, "aa", as it is)
                } else if drops && nasal {
                    match *v {
                        "ee" => "i",
                        "e" => "ei",
                        v => v,
                    } // ("nahin", "mein", "hoon", "yahaan")
                } else {
                    v
                };
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_script_as_the_page_romanizes_it() {
        // (the page's own ROMAN, run under node on these lines — index.html as it is; most of its own checks among them, up
        // to "മലയാളം")
        const LINES: &[(&str, &str)] = &[
            ("사랑해요 너를", "saranghaeyo neoreul"),
            ("아침 햇살 창문 위에", "achim haessal changmun wie"),
            ("밝은 별 닭 값 읽다 앉아 많이 없어", "balgeun byeol dalg gabs ilgda anja manhi eobseo"),
            ("괜찮아 다 괜찮아", "gwaenchanha da gwaenchanha"),
            ("Love you 사랑해", "Love you saranghae"),
            ("쌍 꽃 빵 짜 딸기", "ssang kkoch ppang jja ttalgi"),
            ("의사 외국 왜 워 웨 위 예 얘", "uisa oegug wae wo we wi ye yae"),
            ("보고 싶어 매일 밤", "bogo sipeo maeil bam"),
            ("맑은 물이 흘러가요", "malgeun muli heulreogayo"),
            ("Я тебя люблю", "Ya tebya lyublyu"),
            ("Утренний свет на окне", "Utrenniy svet na okne"),
            ("ЖИЗНЬ — ЭТО ПЕСНЯ", "ZhIZN — ETO PESNYa"),
            ("Щёки горят, ёлки шумят", "Shchyoki goryat, yolki shumyat"),
            ("Объявление съезд Ёж Шёпот Цирк Хлеб Чай Юла Эхо Ыы", "Obyavlenie sezd Yozh Shyopot Tsirk Khleb Chay Yula Ekho Yy"),
            ("Україна і їжак ґанок є", "Ukraїna і їzhak ґanok є"),
            ("Привет, мир!", "Privet, mir!"),
            ("Ъ Ь ъь", "  "),
            ("Καλημέρα ήλιε μου", "Kalimera ilie moy"),
            ("Σ' αγαπώ για πάντα", "S' agapo gia panta"),
            ("ΘΑΛΑΣΣΑ ΚΑΙ ΦΩΣ", "ThALASSA KAI FOS"),
            ("Ψυχή μου, ξύπνα", "Psychi moy, xypna"),
            ("ϊ ϋ ΐ ΰ Ά Έ Ή Ί Ό Ύ Ώ Ϊ Ϋ", "i y i y A E I I O Y O I Y"),
            ("Ωραία Χαρά Βουνό", "Oraia Chara Voyno"),
            ("ΘΕΟΣ ϴ", "ThEOS Th"),
            ("ありがとう 東京タワー", "arigatou 東京tawaa"),
            ("きっと また 会える", "kitto mata 会eru"),
            ("ちょっと 待って", "chyotto 待tte"),
            ("しゃしん コーヒー", "shyashin koohii"),
            ("がっこう へ いこう", "gakkou he ikou"),
            ("きゃりーぱみゅぱみゅ", "kyariipamyupamyu"),
            ("ヴァイオリン ゐ ゑ ぁ ヵ ヶ", "vuァiorin ゐ ゑ ぁ ヵ ヶ"),
            ("ッ ーあい あっ っか っー か", " ai a kka  ka"),
            ("私はキミが好き", "私hakimiga好ki"),
            ("ラーメン ローマ字", "raamen rooma字"),
            ("じゃあね ぎゅっと ぴょん んゃ", "jyaane gyutto pyon ya"),
            ("मेरा इश्क़ है चाय", "mera ishq hai chaay"),
            ("मैं नहीं हूँ", "main nahin hoon"),
            ("ज़िंदगी में", "zindagi mein"),
            ("प्यार दिलबर समझना", "pyaar dilbar samajhna"),
            ("अंबर रंग यहाँ", "ambar rang yahaan"),
            ("हम भी हैं", "ham bhi hain"),
            ("ਤੇਰੇ ਬਿਨਾ ਸੱਚ ਜੱਟ", "tere bina sacch jatt"),
            ("நான் உன்னை", "naan unnai"),
            ("আমার ভালোবাসি বাংলা", "amar bhalobasi bangla"),
            ("నాటు", "naatu"),
            ("ਆ ਜਾ ਗਿਆ", "aa ja gia"),
            ("മലയാളം", "malayaalam"),
            ("माझं नाव", "maajhn naav"),
            ("તારી સાથે પ્રેમ", "taari saathe prem"),
            ("ଓଡ଼ିଆ ଗୀତ", "odiaa geeta"),
            ("ಕನ್ನಡ ಹಾಡು ಸಂಗೀತ", "kannada haadu sangeeta"),
            ("తెలుగు పాట ప్రేమ", "telugu paata prema"),
            ("தமிழ் பாடல் காதல்", "thamizh paatal kaathal"),
            ("ভালোবাসা গান সংগীত", "bhalobasa gan songgit"),
            ("അവന്\u{200d} കണ്ണ് ൻ ൽ ൾ ർ ൺ ൿ", "avan kann n l l r n k"),
            ("ਪੰਜਾਬੀ ਸਿੰਘ ਗੱਲ ਮੁੰਡਾ", "panjaabi singh gall munda"),
            ("दुःख ॐ १२३ है।", "duhkh om 123 hai"),
            ("क्\u{200d}ष र\u{200c}य", "ksh ray"),
            ("क़िस्मत ग़म फ़िल्म ज़रा ढ़ ड़", "qismat gham film zara dha da"),
            ("ਖ਼ੁਸ਼ ਗ਼ਮ ਜ਼ਰਾ ਫ਼ਿਕਰ ੜ", "khus gham zara fikar ra"),
            ("आ ई ऊ ए ओ औ ऐ", "aa ee oo e o au ai"),
            ("हाँ में नहीं हूँ यहाँ", "haan mein nahin hoon yahaan"),
            ("बचपन का कमरा अब भी पीला है", "bachpan ka kamra ab bhi peela hai"),
            ("সংগীত বাংলা", "songgit bangla"),
            ("।", ""),
            ("ঢ়াকা য়", "dhaka yo"),
            ("കണ്ണ് മണി", "kann mani"),
            ("ಸಂಪಿಗೆ", "sampige"),
            ("చంద్రుడు", "chandrudu"),
            ("அம்மா", "ammaa"),
            ("ਸੰਗੀਤ", "sangeet"),
            ("ઢોલ", "dhol"),
            ("Tera 사랑 Я κόσμε あい प्यार", "Tera sarang Ya kosme ai pyaar"),
            ("हम तुम 너 and you", "ham tum neo and you"),
            ("我爱你", "我爱你"),
            ("Hello world", "Hello world"),
            ("  사랑\u{9}해요\u{a0}너를  ", "  sarang\u{9}haeyo\u{a0}neoreul  "),
            ("あい\u{3000}うえ", "ai\u{3000}ue"),
            ("사랑\u{feff}해", "sarang\u{feff}hae"),
            ("Я\u{85}ты", "Ya\u{85}ty"),
            ("(사랑해)", "(saranghae)"),
            ("«Я»", "«Ya»"),
            ("“तेरा”", "“tera”"),
            ("प्यार,", "pyaar,"),
            ("사랑 ❤️ 해", "sarang ❤️ hae"),
            ("Dil दिल 心 こころ", "Dil dil 心 kokoro"),
            ("", ""),
        ];
        // (a line timed by the word: each word by itself, spaces and all)
        const WORDS: &[(&str, &str)] = &[
            ("사랑해요", "saranghaeyo"),
            ("तेरा ", "tera "),
            (" इश्क़", " ishq"),
            ("きっと", "kitto"),
            ("Щука", "Shchuka"),
            ("ΘΕΟΣ", "ThEOS"),
            ("Love", "Love"),
            ("東京タワー", "東京tawaa"),
            ("मैं नहीं", "main nahin"),
            ("❤️", "❤️"),
        ];
        for (a, b) in LINES {
            assert_eq!(if has(a) { romanize(a) } else { a.to_string() }, *b, "{a}");
        }
        for (a, b) in WORDS {
            assert_eq!(word(a), *b, "{a}");
        }
        // (nothing to do: as it is, nothing made)
        assert!(!has("我爱你 Hello") && has("Я") && has("ー") && !has("\u{3000}"));
        // (the overlay's Romanised line: whatever the setting; none for a line that needs none)
        assert_eq!((line("사랑해요 너를").as_deref(), line("Hello world"), line("我爱你")), (Some("saranghaeyo neoreul"), None, None));
        assert_eq!(line("हम भी हैं").as_deref(), Some("ham bhi hain"));
    }
}
