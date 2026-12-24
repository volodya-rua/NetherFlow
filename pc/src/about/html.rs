// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Legal's pages as the app has them (legal.html, and the About and "Before you press play" dialogs as index.html writes
// them), read into what About draws: blocks of words — a heading, a paragraph, a list's item, a table's row — each a
// line of pieces in their own looks (bold, code, a link). Only what those files use is read: no styles, no scripts, the
// words exactly as they are, their spaces as a browser shows them (each run of spaces and line breaks one space).

/// Some words in one look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub s: String,
    pub bold: bool,
    pub code: bool,
    /// A link's address; a button's own: `#` and its data-legal, or its id.
    pub href: String,
    /// The innermost tag the words are in ("a", "button", "kbd", "span"…; "" for none).
    pub tag: String,
    /// The id of the span they're in, if it has one.
    pub id: String,
}

/// A block of words: p, h1, h2, h3, li, div, nav, label, or a table's row (tr, its cells in `cells`).
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub tag: String,
    pub class: String,
    pub id: String,
    pub runs: Vec<Run>,
    pub cells: Vec<(bool, Vec<Run>)>, // (th: true)
    pub boxed: bool,                  // (inside a div.box)
    pub table: usize,                 // (which table it's a row of, from 1; 0: none)
    pub list: usize,                  // (which list it's an item of, from 1; 0: none)
    pub hidden: bool,
}

impl Block {
    /// Its words, all of them.
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.s.as_str()).collect()
    }
}

const SKIP: [&str; 5] = ["head", "style", "script", "title", "svg"];
const VOID: [&str; 6] = ["meta", "link", "input", "br", "img", "hr"];
const HOLDERS: [&str; 10] = ["html", "body", "main", "dialog", "section", "ul", "ol", "table", "tbody", "thead"];
const BLOCKS: [&str; 9] = ["p", "h1", "h2", "h3", "li", "div", "nav", "label", "tr"];

// (an attribute's value: "" for a bare one — hidden, autofocus; one by one, so a name inside another's value isn't taken)
fn attr(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(|c: char| c == '=' || c.is_whitespace() || c == '/').unwrap_or(rest.len()).max(1);
        let key = &rest[..end];
        rest = &rest[end..];
        let mut value = String::new();
        if let Some(v) = rest.strip_prefix("=\"") {
            let e = v.find('"').unwrap_or(v.len());
            value = unescape(&v[..e]);
            rest = v.get(e + 1..).unwrap_or("");
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e <= 10);
        let name = end.map_or("", |e| &rest[1..e]);
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            _ => name.strip_prefix('#').and_then(|n| n.strip_prefix('x').map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// The blocks of an HTML page, in order.
pub fn read(html: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut cur: Option<Block> = None;
    // (what's open: inline tags with their link and id; divs, whether each is a box)
    let mut inline: Vec<(String, String, String)> = Vec::new();
    let mut divs: Vec<bool> = Vec::new();
    let (mut boxed, mut table, mut tables, mut list, mut lists) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let finish = |cur: &mut Option<Block>, out: &mut Vec<Block>| {
        if let Some(mut b) = cur.take() {
            for runs in std::iter::once(&mut b.runs).chain(b.cells.iter_mut().map(|c| &mut c.1)) {
                if let Some(last) = runs.last_mut() {
                    let t = last.s.trim_end().len();
                    last.s.truncate(t);
                }
                runs.retain(|r| !r.s.is_empty());
            }
            if !b.runs.is_empty() || !b.cells.is_empty() {
                out.push(b);
            }
        }
    };
    let mut rest = html;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        if rest.starts_with('<') {
            let Some(end) = rest.find('>') else { break };
            let inside = &rest[1..end];
            rest = &rest[end + 1..];
            let closing = inside.starts_with('/');
            let inside = inside.trim_start_matches('/');
            let name_end = inside.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(inside.len());
            let name = inside[..name_end].to_ascii_lowercase();
            let attrs = &inside[name_end..];
            if name.starts_with('!') {
                continue; // (<!doctype html>)
            }
            if !closing && SKIP.contains(&name.as_str()) {
                let close = format!("</{name}>");
                rest = rest.find(&close).map_or("", |e| &rest[e + close.len()..]);
                continue;
            }
            if VOID.contains(&name.as_str()) {
                continue;
            }
            let class = attr(attrs, "class").unwrap_or_default();
            let is_box = name == "div" && class.split(' ').any(|c| c == "box");
            if closing {
                match name.as_str() {
                    "div" => {
                        if divs.pop() == Some(true) {
                            boxed -= 1;
                        } else {
                            finish(&mut cur, &mut out);
                        }
                    }
                    "table" => {
                        finish(&mut cur, &mut out);
                        table = 0;
                    }
                    "ul" | "ol" => {
                        finish(&mut cur, &mut out);
                        list = 0;
                    }
                    "th" | "td" => {}
                    n if BLOCKS.contains(&n) => finish(&mut cur, &mut out),
                    n if HOLDERS.contains(&n) => finish(&mut cur, &mut out),
                    n => {
                        if let Some(i) = inline.iter().rposition(|x| x.0 == n) {
                            inline.truncate(i);
                        }
                    }
                }
                continue;
            }
            match name.as_str() {
                "div" if is_box => {
                    finish(&mut cur, &mut out);
                    divs.push(true);
                    boxed += 1;
                }
                "table" => {
                    finish(&mut cur, &mut out);
                    tables += 1;
                    table = tables;
                }
                "ul" | "ol" => {
                    finish(&mut cur, &mut out);
                    lists += 1;
                    list = lists;
                }
                "th" | "td" => {
                    if let Some(b) = cur.as_mut() {
                        b.cells.push((name == "th", Vec::new()));
                    }
                }
                n if BLOCKS.contains(&n) || HOLDERS.contains(&n) => {
                    finish(&mut cur, &mut out);
                    inline.clear();
                    if n == "div" {
                        divs.push(false);
                    }
                    if BLOCKS.contains(&n) {
                        let id = attr(attrs, "id").unwrap_or_default();
                        let hidden = attr(attrs, "hidden").is_some();
                        cur = Some(Block { tag: name.clone(), class, id, boxed: boxed > 0, table: if n == "tr" { table } else { 0 }, list: if n == "li" { list } else { 0 }, hidden, ..Default::default() });
                    }
                }
                _ => {
                    let href = match name.as_str() {
                        "a" => attr(attrs, "href").unwrap_or_default(),
                        "button" => attr(attrs, "data-legal").or_else(|| attr(attrs, "id")).map(|v| format!("#{v}")).unwrap_or_default(),
                        _ => String::new(),
                    };
                    let id = if name == "span" { attr(attrs, "id").unwrap_or_default() } else { String::new() };
                    inline.push((name, href, id));
                }
            }
            continue;
        }
        // words: as a browser shows them — each run of spaces one space, none at a block's start
        let end = rest.find('<').unwrap_or(rest.len());
        let raw = unescape(&rest[..end]);
        rest = &rest[end..];
        let Some(b) = cur.as_mut() else { continue };
        let runs = if b.tag == "tr" {
            match b.cells.last_mut() {
                Some(c) => &mut c.1,
                None => continue,
            }
        } else {
            &mut b.runs
        };
        let mut s = String::with_capacity(raw.len());
        let mut space = runs.last().is_none_or(|r| r.s.ends_with(' '));
        for ch in raw.chars() {
            if ch.is_ascii_whitespace() {
                if !space {
                    s.push(' ');
                }
                space = true;
            } else {
                s.push(ch);
                space = false;
            }
        }
        if s.is_empty() {
            continue;
        }
        let bold = inline.iter().any(|x| x.0 == "strong" || x.0 == "b");
        let code = inline.iter().any(|x| x.0 == "code");
        let href = inline.iter().rev().find(|x| !x.1.is_empty()).map_or(String::new(), |x| x.1.clone());
        let id = inline.iter().rev().find(|x| !x.2.is_empty()).map_or(String::new(), |x| x.2.clone());
        let tag = inline.last().map_or(String::new(), |x| x.0.clone());
        match runs.last_mut() {
            Some(r) if r.bold == bold && r.code == code && r.href == href && r.id == id && r.tag == tag => r.s += &s,
            _ => runs.push(Run { s, bold, code, href, tag, id }),
        }
    }
    finish(&mut cur, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_legals_pages_as_a_browser_shows_them() {
        let b = read(r#"<!doctype html><head><style>p { color: red }</style></head><body><main>
  <div class="kicker">NetherFlow · by Volodya.rua</div>
  <!-- a comment -->
  <div class="box"><p><strong>In short:</strong> a   free
     player &amp; more, <a href="https://example.org/x">a link</a>.</p></div>
  <h2 id="terms">Terms of Use</h2>
  <ul><li>One <code>x.js</code></li><li>Two</li></ul>
  <table><tr><th>Service</th><th>When</th></tr><tr><td>A</td><td>B <a href="licenses/A.txt">text</a></td></tr></table>
  <p id="declined" hidden>You need to accept.</p>
  <p>By continuing you agree to the <button class="inline-link" data-legal="terms">Terms of Use</button>. <span id="countSay">Counted once.</span></p>
  <div class="acts lbl"><button id="decline" class="link">Decline</button><button id="agree" class="pill">Agree &amp; continue</button></div>
<script>document.write('<p>never</p>')</script></main></body>"#);
        let tags: Vec<&str> = b.iter().map(|b| b.tag.as_str()).collect();
        assert_eq!(tags, ["div", "p", "h2", "li", "li", "tr", "tr", "p", "p", "div"], "the blocks, none from the style or the script");
        assert_eq!(b[0].class, "kicker");
        assert!(b[1].boxed && !b[2].boxed, "a box's paragraph, and none after it");
        assert_eq!(b[1].text(), "In short: a free player & more, a link.", "spaces as a browser shows them, &amp; as &");
        assert_eq!((b[1].runs[0].bold, b[1].runs[1].bold, b[1].runs[2].href.as_str()), (true, false, "https://example.org/x"));
        assert_eq!((b[2].id.as_str(), b[2].text().as_str()), ("terms", "Terms of Use"));
        assert_eq!((b[3].list, b[4].list, b[3].runs[1].code, b[3].text().as_str()), (1, 1, true, "One x.js"));
        assert_eq!((b[5].table, b[5].cells.len(), b[5].cells[0].0, b[6].cells[0].0), (1, 2, true, false));
        assert_eq!(b[6].cells[1].1.last().map(|r| r.href.as_str()), Some("licenses/A.txt"));
        assert!(b[7].hidden && !b[8].hidden);
        assert_eq!(b[8].runs.iter().map(|r| (r.href.as_str(), r.id.as_str())).collect::<Vec<_>>(), [("", ""), ("#terms", ""), ("", ""), ("", "countSay")]);
        assert_eq!(b[9].runs.iter().map(|r| (r.s.as_str(), r.href.as_str())).collect::<Vec<_>>(), [("Decline", "#decline"), ("Agree & continue", "#agree")]);
        assert_eq!(unescape("&#8217; &#x2019; &nbsp;&bogus; & x"), "\u{2019} \u{2019} \u{a0}&bogus; & x");
        let a = r#" aria-label="the id, hidden" id="x" data-legal="" hidden"#;
        assert_eq!((attr(a, "id"), attr(a, "hidden"), attr(a, "data-legal"), attr(a, "class")), (Some("x".into()), Some(String::new()), Some(String::new()), None), "a name inside another's value isn't taken");
    }
}
