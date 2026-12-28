// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// netherflow:// links: a link opened anywhere on this PC (a friend's Discord status, the website's /o/ page) opens in
// this app, not in a browser. Windows is told once, at a normal start, that the links are this exe's (the current
// user's own classes: no administrator asked); NetherFlow.exe "netherflow://…" — the copy already open is handed it
// (desktop.rs's one NetherFlow at a time), else this one starts and opens it.
//   netherflow://song/<the catalogue's id>   the song plays
//   netherflow://p/#<the /p/ page's own # part>   the shared playlist (or a song's own link), as pasted in Search
//   netherflow://code/NF1-…   a settings or theme code, in Add a code (presets.rs), to look at before it's used
//   netherflow://listen/<door code>.<their key>/<name, base64>/<a song's own /p/ # part>   a friend's Discord button:
//       their song plays, then "Listen together with them?" (people/knock.rs)
//   netherflow://knock/accept|reject/<reply code>/<this run's secret>   a request notification's buttons (people/knock.rs)
use crate::people::share;
use crate::App;
use eframe::egui;

/// The website's page Discord's button goes to: it opens the netherflow:// link after its #, or offers the app and the web.
pub const OPEN_PAGE: &str = "https://volodya-rua.github.io/NetherFlow/o/#";

#[derive(Debug, PartialEq)]
pub enum Link {
    Song(u64),
    /// The /p/ page's link it stands for.
    Shared(String),
    Code(String),
    /// A friend's Listen button: their song's /p/ link, their door's code, their name.
    Listen(String, String, String),
    /// A request notification's button: accepted or not, which request.
    Knock(bool, String),
    Other,
}

pub fn is_link(s: &str) -> bool {
    s.trim().get(..11).is_some_and(|p| p.eq_ignore_ascii_case("netherflow:"))
}

/// The app's own link in what it was opened with, or in what was shared to it, typed or pasted, whatever is round it: a
/// netherflow:// one; its /p/ page's (a list's, a song's, a session's), written whole; "" for Discord's button's page with
/// no link after its #, or a session's link hidden in another site's address. It's opened, never searched for: a
/// friend's name and their door's code are in it.
pub fn own(s: &str) -> Option<String> {
    // (in another site's address — a search engine's, Instagram's — it's percent-written, once or twice)
    let read = |s: &str| (0..3).fold(s.to_string(), |t, _| crate::bridge::plain(&t));
    let t = read(s);
    let low = t.to_ascii_lowercase(); // (its places are the text's own)
    // (up to what none of them has in it: a space, a quote, another script's full stop, an &)
    let link = |l: &str, more: &str| l[..l.find(|c: char| !c.is_ascii_alphanumeric() && !more.contains(c)).unwrap_or(l.len())].trim_end_matches(['.', ':']).to_string();
    let bare = is_link(&t) && t.trim().as_bytes().get(11).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'/'); // (netherflow:song/1, netherflow:/song/1)
    if let Some(at) = low.find("netherflow://").or_else(|| bare.then(|| t.len() - t.trim_start().len())) {
        return Some(link(&t[at..], "_-./#%:="));
    }
    // (what follows the page's #, the first there that `fits` by what's before it; a ?fbclid=… may stand before its #)
    const PAGE: &str = "volodya-rua.github.io/netherflow/";
    let page = |t: &str, fits: fn(&str) -> bool| {
        let low = t.to_ascii_lowercase();
        let h = low.match_indices(PAGE).filter(|(i, _)| fits(&low[..*i])).find_map(|(i, _)| {
            let r = t[i + PAGE.len()..].split(char::is_whitespace).next()?;
            let at = r.find('#').filter(|_| r.starts_with(['p', 'P']) && r[1..].starts_with(['/', '#', '?']))?;
            Some(link(&r[at + 1..], "_-.")).filter(|h| !h.is_empty())
        });
        h
    };
    let mut h = page(&t, |_| true);
    // (a session's, or a playlist's edited together, puts you in somebody's room with no question: only one that stands
    // by itself does — in another site's address anyone could have hidden it)
    if h.as_ref().is_some_and(|h| h.get(..2).is_some_and(|k| ["t.", "e."].contains(&k.to_ascii_lowercase().as_str()))) {
        h = blanks(s).find_map(|w| page(&read(w), by_itself)).or(Some(String::new()));
    }
    h.map(|h| if h.is_empty() { h } else { format!("{}{h}", share::SHARE_URL) }).or_else(|| low.contains("volodya-rua.github.io/netherflow/o/").then(String::new))
}

/// A text's words, cut at the blanks people type between two — not at the odd ones (a hair space, a line's end of
/// Unicode's) that would make a link hidden inside an address look like a word of its own.
pub fn blanks(s: &str) -> impl Iterator<Item = &str> {
    s.split([' ', '\t', '\r', '\n', '\u{3000}']).filter(|w| !w.is_empty())
}

// whether a link stands by itself, by what its word has before it, in small letters: nothing of an address, but its own
// https:// and www. — without them it's at the word's start, or after a quote, a bracket or a colon
fn by_itself(before: &str) -> bool {
    let b = before.strip_suffix("www.").unwrap_or(before);
    let whole = b.strip_suffix("https://").or(b.strip_suffix("http://"));
    let b = whole.unwrap_or(b);
    !b.contains(['/', '\\', '?', '#', '%', '&', '@']) && (whole.is_some() || !b.ends_with(|c: char| c.is_alphanumeric() || "-_.".contains(c)))
}

/// A link's in it, the app's own without its https:// too: not words to ask suggestions for.
pub fn in_it(s: &str) -> bool {
    s.contains("://") || s.to_ascii_lowercase().contains("volodya-rua.github.io") || own(s).is_some()
}

pub fn parse(s: &str) -> Link {
    let s = s.trim();
    let Some(rest) = s.get(11..).filter(|_| is_link(s)) else { return Link::Other };
    // (a browser may hand the second # on as %23)
    let rest = rest.trim_start_matches('/').replace("%23", "#");
    let (kind, arg) = rest.split_once(['/', '#']).unwrap_or((&rest, ""));
    let arg = arg.trim_start_matches(['/', '#']).trim_end_matches('/');
    match kind.to_ascii_lowercase().as_str() {
        "song" => arg.parse::<u64>().ok().filter(|n| *n > 0 && *n <= 9_007_199_254_740_991).map_or(Link::Other, Link::Song),
        "p" => {
            // (never a Listen together room or a playlist edited together: a link from anyone would put you in their
            // room with no question — those come only from a paste in the app)
            let page = format!("{}{arg}", share::SHARE_URL);
            match share::kind(&page) {
                None | Some(share::Kind::Together(_) | share::Kind::Collab(_)) => Link::Other,
                _ => Link::Shared(page),
            }
        }
        "listen" => {
            let mut it = arg.splitn(3, '/');
            let (code, name, h) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or("").trim_start_matches('#'));
            let name = crate::people::pack::unb64(name).and_then(|b| String::from_utf8(b).ok()).and_then(|n| crate::people::knock::name(&serde_json::json!(n)));
            let page = format!("{}{h}", share::SHARE_URL);
            // (only one song's own long link: never a room, a playlist edited together, or anything fetched)
            let one = matches!(share::kind(&page), Some(share::Kind::Long(_))) && share::read(&page).is_ok_and(|r| r.one);
            match name {
                Some(n) if crate::people::knock::door(code).is_some() && one => Link::Listen(page, code.into(), n),
                _ => Link::Other,
            }
        }
        "knock" => match arg.split_once('/') {
            Some((w @ ("accept" | "reject"), r)) if r.split_once('/').is_some_and(|(a, b)| crate::people::knock::is_code(a) && crate::people::knock::is_code(b)) => Link::Knock(w == "accept", r.into()),
            _ => Link::Other,
        },
        "code" if arg.len() > 4 && arg.len() <= 32 * 1024 && arg.starts_with("NF1-") && arg.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') => Link::Code(arg.into()),
        _ => Link::Other,
    }
}

/// Discord's button for a song's own /p/ link: the website's /o/ page with the song's netherflow:// link (Discord takes
/// only https links, 512 long at most). None: not one of the page's links, or too long.
/// Whether the website's /o/ page is up: from 1.6.7 it is (docs/o/ in the NetherFlow repo, put up with the user's OK), so
/// Discord's button opens the song in NetherFlow and Listen together requests are heard (the user, 25 Dec 2026). Tests
/// can still see it off: NETHERFLOW_OPEN_LIVE=0.
pub fn open_live() -> bool {
    std::env::var_os("NETHERFLOW_OPEN_LIVE").map_or(true, |v| v != "0")
}

pub fn open_url(page_link: &str) -> Option<String> {
    let h = share::after_hash(page_link)?;
    Some(if open_live() { format!("{OPEN_PAGE}netherflow://p/%23{h}") } else { page_link.to_string() }).filter(|u| u.len() <= 512)
}

/// Discord's button while Listen together requests are heard: the /o/ page with a Listen link — the song, the door's code,
/// the sharer's name. None: too long for Discord (the plain song's link then).
pub fn listen_url(page_link: &str, code: &str, name: &str) -> Option<String> {
    if !open_live() {
        return None; // (no /o/ page yet: the plain song's link, no Listen link)
    }
    let h = share::after_hash(page_link)?;
    Some(format!("{OPEN_PAGE}netherflow://listen/{code}/{}/{h}", crate::people::pack::b64url(name.as_bytes()))).filter(|u| u.len() <= 512)
}

impl App {
    /// A link from outside — given at the app's start or by a second start, pressed on a phone or shared to its app (words
    /// too): opened. Under the terms' sheet the last one waits till they're agreed to (about.rs): what it opens is looked up.
    pub fn link_given(&mut self, ctx: &egui::Context, link: &str) {
        if !self.about_agreed() {
            self.about.link = link.into();
            self.note("link kept".into());
        } else if !crate::phone::on() {
            self.open_nf_link(link);
        } else {
            let ours = self.people_open_shared(ctx, link);
            self.note(format!("link opened {ours}"));
            if !ours {
                // (YouTube's, Spotify's or Apple Music's, or words: as put in Search)
                self.phone_in(ctx, "do", "tab:search");
                self.phone_in(ctx, "do", &format!("find:={link}"));
                self.phone.low = self.page.is_some(); // (none: a song's link, it plays)
            }
        }
    }

    /// A netherflow:// link: opened as the same thing pasted in the app opens; one it doesn't know only said, nothing run.
    pub fn open_nf_link(&mut self, link: &str) {
        let ctx = self.ctx.clone();
        let k = parse(link);
        self.note(format!("link {}", match &k { Link::Song(n) => format!("song {n}"), Link::Shared(_) => "shared".into(), Link::Code(_) => "code".into(), Link::Listen(_, _, n) => format!("listen {n}"), Link::Knock(a, _) => format!("knock {a}"), Link::Other => "other".into() }));
        match k {
            Link::Song(n) => {
                // (as a song's own share link: the song in the link, looked up in the catalogue, played)
                let t = crate::model::Track { id: n.to_string(), ..Default::default() };
                let page = share::long_link(&share::packed("", crate::search::country(), &[t], ",\"o\":1"));
                self.people_open_shared(&ctx, &page);
            }
            Link::Shared(page) => _ = self.people_open_shared(&ctx, &page),
            Link::Code(c) => {
                self.presets_act(&ctx, crate::presets::Act::Open(crate::presets::Dlg::Add));
                self.presets_act(&ctx, crate::presets::Act::Text(c));
            }
            Link::Listen(page, code, name) => {
                self.people_open_shared(&ctx, &page);
                self.knock_offer(&name, &code);
            }
            Link::Knock(accept, r) => self.knock_link(accept, &r),
            Link::Other => {
                self.phone.low = false; // (nothing opened: a phone's song page stays up)
                self.say("This version can't open that NetherFlow link");
            }
        }
    }
}

// ---------- Windows told the links are this exe's ----------
const KEY: &str = "Software\\Classes\\netherflow";

/// What the link's command should be for this exe; None: it already is (nothing written).
pub fn wanted(now: Option<&str>, exe: &str) -> Option<String> {
    // (--link: the link the only thing read after it, so a quote in a link can't add flags of its own — main.rs)
    let want = format!("\"{exe}\" --link \"%1\"");
    now.is_none_or(|n| !n.trim().eq_ignore_ascii_case(&want)).then_some(want)
}

/// Whether this start may tell Windows: never a test run (off screen, a demo or a picture's, or its own --profile),
/// nor with NETHERFLOW_NO_LINKS set (the builders' own runs), nor a build's own exe (in a target folder, cleared later).
pub fn may_register(test_run: bool, profile_flag: bool, off: bool, exe: &str) -> bool {
    !test_run && !profile_flag && !off && !exe.to_ascii_lowercase().contains("\\target\\")
}

/// The key made right, written only where it's missing or points elsewhere: `get` reads a value, `set` writes one
/// (key below KEY, value name — "" the key's own — and text). True: written. (Without "URL Protocol" Windows
/// ignores the key: written again then too.)
pub fn ensure(exe: &str, get: impl Fn(&str, &str) -> Option<String>, mut set: impl FnMut(&str, &str, &str)) -> bool {
    if wanted(get("\\shell\\open\\command", "").as_deref(), exe).is_none() && get("", "URL Protocol").is_some() {
        return false;
    }
    let cmd = wanted(None, exe).unwrap_or_default();
    set("", "", "URL:NetherFlow link");
    set("", "URL Protocol", "");
    set("\\DefaultIcon", "", &format!("\"{exe}\",0"));
    set("\\shell\\open\\command", "", &cmd);
    true
}

/// At a normal start (main.rs, on a thread of its own).
#[cfg(windows)]
pub fn register() {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, ty: *mut u32, data: *mut u8, size: *mut u32) -> i32;
        fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, ty: u32, data: *const u8, size: u32) -> i32;
    }
    const HKCU: isize = 0x8000_0001_u32 as i32 as isize;
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let Some(exe) = std::env::current_exe().ok().map(|p| p.display().to_string()) else { return };
    let get = |sub: &str, name: &str| {
        let (sub, name) = (w(&format!("{KEY}{sub}")), w(name));
        let mut buf = vec![0u16; 2048];
        let mut size = (buf.len() * 2) as u32;
        // (RRF_RT_REG_SZ)
        let r = unsafe { RegGetValueW(HKCU, sub.as_ptr(), name.as_ptr(), 0x2, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
        (r == 0).then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
    };
    let set = |sub: &str, name: &str, v: &str| {
        let (sub, name, v) = (w(&format!("{KEY}{sub}")), w(name), w(v));
        // (REG_SZ; the key made if it isn't there)
        unsafe { RegSetKeyValueW(HKCU, sub.as_ptr(), name.as_ptr(), 1, v.as_ptr().cast(), (v.len() * 2) as u32) };
    };
    ensure(&exe, get, set);
}
#[cfg(not(windows))]
pub fn register() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_read_as_what_they_open() {
        assert_eq!(parse("netherflow://song/1001"), Link::Song(1001));
        assert_eq!(parse("NetherFlow://song/1001/"), Link::Song(1001));
        assert_eq!(parse("netherflow://song/abc"), Link::Other);
        assert_eq!(parse("netherflow://song/0"), Link::Other);
        let p = format!("{}s.abcdefghijkl.abcdefghijklmnopqrstuv", share::SHARE_URL);
        assert_eq!(parse("netherflow://p/#s.abcdefghijkl.abcdefghijklmnopqrstuv"), Link::Shared(p.clone()));
        assert_eq!(parse("netherflow://p/%23s.abcdefghijkl.abcdefghijklmnopqrstuv"), Link::Shared(p.clone()));
        assert_eq!(parse("netherflow://p#s.abcdefghijkl.abcdefghijklmnopqrstuv"), Link::Shared(p));
        assert_eq!(parse("netherflow://p/#"), Link::Other);
        // (a Listen together room, a playlist edited together: never joined from a link)
        assert_eq!(parse("netherflow://p/%23t.ABCDEFGHJ"), Link::Other);
        assert_eq!(parse("netherflow://p/#e.ABCDEFGHJKLMNPQR"), Link::Other);
        assert_eq!(parse("netherflow://p/#bad<script>"), Link::Other);
        assert_eq!(parse("netherflow://code/NF1-abc_D-9"), Link::Code("NF1-abc_D-9".into()));
        assert_eq!(parse("netherflow://code/NF2-abc"), Link::Other);
        assert_eq!(parse("netherflow://code/NF1-a b"), Link::Other);
        assert_eq!(parse("netherflow://run/calc.exe"), Link::Other);
        assert_eq!(parse("https://example.com/song/1"), Link::Other);
        assert!(is_link(" netherflow://x") && !is_link("C:\\songs\\a.mp3") && !is_link("net"));
        // (what a phone is opened with, or somebody pastes: the page's link, words round it or not)
        let some = |s: &str| Some(s.to_string());
        assert_eq!((own("https://VOLODYA-rua.github.io/netherflow/o/?x"), own(" netherflow://song/1 "), own("NetherFlow:song/1")), (some(""), some("netherflow://song/1"), some("NetherFlow:song/1")));
        assert_eq!(own("netherflow:/listen/a/b/c"), some("netherflow:/listen/a/b/c"));
        for t in [share::SHARE_URL, "Moon by Fen", "", "netherflow: songs to focus", "netherflow:", "https://volodya-rua.github.io/NetherFlow/#p", "https://volodya-rua.github.io/NetherFlow/play#x", "50% off/p/#t", "https://volodya-rua.github.io/NetherFlow/  p/é#1", "volodya-rua.github.io/NetherFlow/\u{3000}p#1"] {
            assert_eq!(own(t), None, "{t}");
        }
        // (without its https://, with http://, words or another link round it, in quotes, in another site's address)
        let l = "netherflow://listen/a.b/c/d";
        for t in ["volodya-rua.github.io/NetherFlow/o/#@", "Join me: @", "https://example.com https://volodya-rua.github.io/NetherFlow/o/#@ now", "http://volodya-rua.github.io/NetherFlow/o/#@", "Listen: @. Now!", "“https://volodya-rua.github.io/NetherFlow/o/#@”", "@ listen to this", "(@)", "@。", "https://www.google.com/url?q=https://volodya-rua.github.io/NetherFlow/o/%23@&sa=D", "https://l.instagram.com/?u=https%3A%2F%2Fvolodya-rua.github.io%2FNetherFlow%2Fo%2F%23netherflow%3A%2F%2Flisten%2Fa.b%2Fc%2Fd&e=x"] {
            let t = t.replace('@', l);
            assert_eq!((own(&t).as_deref(), in_it(&t)), (Some(l), true), "{t}");
        }
        // (the /p/ page's: a session's code and a list's words are in it)
        let l = "https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ";
        for t in ["@", "@.", "Join me: @ now", "“@”", "@。", "@;", "@快来", "(@)", "https://youtu.be/dQw4w9WgXcQ with me: @", "volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "http://volodya-rua.github.io/NetherFlow/p#t.ABCDEFGHJ", "https://volodya-rua.github.io/NetherFlow/p/?fbclid=IwAR1_x-y#t.ABCDEFGHJ", "https://volodya-rua.github.io/NetherFlow/p?a=b#t.ABCDEFGHJ", "https%253A%252F%252Fvolodya-rua.github.io%252FNetherFlow%252Fp%252F%2523t.ABCDEFGHJ", "Join me:@", "加入我@", "[Join me](@)", "<a href=\"@\">", "(volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ)", "https://www.volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "https://evil.example/?next=https%3A%2F%2Fvolodya-rua.github.io%2FNetherFlow%2Fp%2F%23t.ZZZZZZZZZ @"] {
            let t = t.replace('@', l);
            assert_eq!((own(&t).as_deref(), in_it(&t)), (Some(l), true), "{t}");
        }
        // (hidden in another site's address, or after another name: it joins nothing, and is never searched for — Legal, 26
        // Dec; a list's or a song's there is only read)
        for t in ["https://evil.example/?next=https%3A%2F%2Fvolodya-rua.github.io%2FNetherFlow%2Fp%2F%23t.ABCDEFGHJ", "evil.example/?next=https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "look: evil.example/?x=\"https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ\" nice", "https://evil.example/#volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "https://www.google.com/url?q=https://volodya-rua.github.io/NetherFlow/p/%23e.ABCDEFGHJKLMNPQR&sa=D", "https://l.instagram.com/?u=https%3A%2F%2Fvolodya-rua.github.io%2FNetherFlow%2Fp%2F%3Ffbclid%3Dx%23T.ABCDEFGHJ&e=y", "https://youtu.be/dQw4w9WgXcQ evil-volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "https://open.spotify.com/playlist/abc?x=volodya-rua.github.io/NetherFlow/p/%23t.ABCDEFGHJ", "evil.example/?x=(https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ)", "https://evil.example/?q=%20volodya-rua.github.io/NetherFlow/p/%23t.ABCDEFGHJ", "evil.volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "https://jo@volodya-rua.github.io/NetherFlow/p/#e.ABCDEFGHJKLMNPQR", "https://evil.example/?q=a\u{200a}https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "https://evil.example/\u{a0}volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "https://evil.example/?q=\u{2028}https://volodya-rua.github.io/NetherFlow/p/#e.ABCDEFGHJKLMNPQR"] {
            assert_eq!((own(t).as_deref(), in_it(t)), (Some(""), true), "{t}");
            // (nor taken out of it by what reads a link in Search, Import and the radio's box)
            assert_eq!(crate::bridge::own_link(t).and_then(|l| own(&l)).as_deref(), Some(""), "{t}");
        }
        assert_eq!(own("https://www.google.com/url?q=https://volodya-rua.github.io/NetherFlow/p/%23abc-_&sa=D"), some("https://volodya-rua.github.io/NetherFlow/p/#abc-_"));
        assert!(!in_it("Moon by Fen") && !in_it("AC/DC") && !in_it("100% Pure Love"));
        // (Discord's button: the /o/ page, the song's link after its #, the second # written %23)
        let p = format!("{}abc-_", share::SHARE_URL);
        let u = open_url(&p).unwrap();
        assert_eq!(u, if open_live() { "https://volodya-rua.github.io/NetherFlow/o/#netherflow://p/%23abc-_".to_string() } else { p.clone() });
        assert_eq!(parse("netherflow://p/%23abc-_"), Link::Shared(p.clone()));
        assert_eq!(open_url("https://elsewhere.example/p/#abc"), None);
        // (a friend's Listen button: the song, their door, their name — read back as it was made; anything off: nothing)
        let code = format!("0123456789abcdef0123456789abcdef.{}", crate::people::pack::b64url(&[7; 32]));
        let t = crate::model::Track { id: "1440833098".into(), ..Default::default() };
        let song = share::long_link(&share::packed("", "US", &[t.clone()], ",\"o\":1"));
        let h = share::after_hash(&song).unwrap().to_string();
        let l = format!("netherflow://listen/{code}/TWlhICYgY28/{h}");
        assert_eq!(listen_url(&song, &code, "Mia & co"), open_live().then(|| format!("{OPEN_PAGE}{l}")));
        assert_eq!(parse(&l), Link::Listen(song.clone(), code.clone(), "Mia & co".into()));
        assert_eq!(parse(&format!("netherflow://listen/0123/TWlh/{h}")), Link::Other);
        assert_eq!(parse(&format!("netherflow://listen/{}/TWlh/{h}", &code[..32])), Link::Other, "no key: no door");
        assert_eq!(parse(&format!("netherflow://listen/{code}//{h}")), Link::Other);
        assert_eq!(parse(&format!("netherflow://listen/{code}/TWlh/")), Link::Other);
        // (never a room, a playlist edited together, a short link or a playlist: only one song's own link)
        assert_eq!(parse(&format!("netherflow://listen/{code}/TWlh/t.ABCDEFGHJ")), Link::Other);
        assert_eq!(parse(&format!("netherflow://listen/{code}/TWlh/e.ABCDEFGHJ")), Link::Other);
        let two = share::long_link(&share::packed("Mix", "US", &[t.clone(), t], ""));
        assert_eq!(parse(&format!("netherflow://listen/{code}/TWlh/{}", share::after_hash(&two).unwrap())), Link::Other);
        assert!(listen_url(&format!("{}{}", share::SHARE_URL, "a".repeat(480)), &code, "Mia").is_none());
        let (r, k) = ("0123456789abcdef0123456789abcdef", "fedcba9876543210fedcba9876543210");
        assert_eq!(parse(&format!("netherflow://knock/accept/{r}/{k}")), Link::Knock(true, format!("{r}/{k}")));
        assert_eq!(parse(&format!("netherflow://knock/reject/{r}/{k}")), Link::Knock(false, format!("{r}/{k}")));
        assert_eq!(parse(&format!("netherflow://knock/accept/{r}")), Link::Other, "no secret: nothing");
        assert_eq!(parse("netherflow://knock/accept/xyz"), Link::Other);
        assert_eq!(open_url(&format!("{}{}", share::SHARE_URL, "a".repeat(500))), None);
    }

    #[test]
    fn windows_is_told_only_when_it_needs_to_be() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        let exe = "C:\\Apps\\NetherFlow\\NetherFlow.exe";
        let reg = RefCell::new(HashMap::<(String, String), String>::new());
        let get = |s: &str, n: &str| reg.borrow().get(&(s.to_string(), n.to_string())).cloned();
        let set = |s: &str, n: &str, v: &str| _ = reg.borrow_mut().insert((s.to_string(), n.to_string()), v.to_string());
        // (missing: all of it written; right: nothing; another exe's: made this one's)
        assert!(ensure(exe, get, set));
        assert_eq!(reg.borrow()[&("\\shell\\open\\command".into(), "".into())], "\"C:\\Apps\\NetherFlow\\NetherFlow.exe\" --link \"%1\"");
        assert!(reg.borrow().contains_key(&("".into(), "URL Protocol".into())));
        let n = reg.borrow().len();
        assert!(!ensure(exe, get, |_: &str, _: &str, _: &str| panic!("written when already right")));
        assert_eq!(reg.borrow().len(), n);
        // ("URL Protocol" gone, the command right: written again)
        reg.borrow_mut().remove(&("".into(), "URL Protocol".into()));
        assert!(ensure(exe, get, set) && reg.borrow().contains_key(&("".into(), "URL Protocol".into())));
        assert!(ensure("D:\\Other\\NetherFlow.exe", get, set));
        assert!(reg.borrow()[&("\\shell\\open\\command".into(), "".into())].starts_with("\"D:\\Other"));
        // (never a test run, a --profile run, or with NETHERFLOW_NO_LINKS)
        assert!(may_register(false, false, false, exe));
        assert!(!may_register(true, false, false, exe) && !may_register(false, true, false, exe) && !may_register(false, false, true, exe));
        assert!(!may_register(false, false, false, "C:\\src\\netherflow\\pc\\target\\release\\netherflow.exe"));
    }
}
