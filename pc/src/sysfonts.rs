// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Settings › Lyrics font › Your PC's fonts… (the user's word, 20 Dec: "users can also use the ones which they already
//! have downloaded"): the fonts the user added to this PC — those installed for them alone, and those installed for
//! everyone that didn't come with Windows (Windows' own look poor in the app: never offered). Found away from the
//! screen each time the panel opens, grouped into families by their own names; each family's name drawn in its own
//! face, opened only as its row comes into view. A family picked: its regular (or variable) file copied into the
//! profile's fonts/ folder, and used as Settings › Lyrics font's "own:<file name>" (fonts.rs).
//!
//! Windows' own (and Office's, which it puts in the same folder), told apart by the font's name table: its copyright,
//! trademark, manufacturer or licence naming Microsoft ("Microsoft supplied font"), Monotype, or the makers of Office's
//! fonts (Bigelow & Holmes, Font Bureau, URW, Ricoh, Galapagos, Design Science), or its maker's tag in OS/2 being
//! Microsoft's or Monotype's — unless its licence is a free one (SIL's Open Font License, Apache, GNU, GUST, BSD) and its
//! copyright doesn't name Microsoft: Noto (made by Monotype), Go (Bigelow & Holmes), Roboto Flex (Font Bureau) and URW's
//! free fonts are the user's (but Windows' own Noto-made Sans Serif Collection, by its file name). Checked against all of Windows' and Office's own: none left. What it misses: a font from
//! one of those makers under a licence of its own, put in Windows' folder, is taken for Windows' own. Found in the two
//! folders, and wherever else the registry's Fonts lists (HKCU's and HKLM's) put a font by its full path.

use crate::screen::Cx;
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, FontFamily, FontId, Rect, Sense, Stroke};
use eframe::epaint::text::{FontInsert, FontProvider};
use skrifa::MetadataProvider;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

pub const CHIP: &str = "Your PC's fonts\u{2026}"; // (its chip on Settings › Lyrics font, after the pairs)
const MAKERS: [&str; 9] = ["Microsoft", "Monotype", "Bigelow & Holmes", "Font Bureau", "URW", "RICOH", "Galapagos", "Galápagos", "Design Science"];
const FREE: [&str; 6] = ["Open Font License", "OFL", "Apache License", "GNU", "GUST", "BSD"];
// Windows' own under a free licence, told by file name: Windows 11's Noto-made Sans Serif Collection. ponytail: a list;
// the files' owner (TrustedInstaller) if Windows ever ships more
const SHIPPED: [&str; 1] = ["SansSerifCollection.ttf"];
const TAGS: [&[u8; 4]; 3] = [b"MS  ", b"MSFT", b"MONO"];

/// A family found: its name, its files, the one used when picked, and whether its own face has its name's letters.
#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    pub name: String,
    pub files: Vec<PathBuf>,
    pub regular: PathBuf,
    pub drawn: bool,
}

#[derive(Default)]
pub struct State {
    open: bool,
    since: f64,
    q: String,
    found: Option<Vec<Family>>,
    rx: Option<Receiver<Vec<Family>>>,
    did: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open,
    Find(String),
    Pick(String),
    Close,
}

// the folders looked in, each with whether Windows' own must be left out: NETHERFLOW_FONT_DIRS (the tests'), else the
// user's own fonts folder and Windows'
fn dirs() -> Vec<(PathBuf, bool)> {
    if let Some(v) = std::env::var_os("NETHERFLOW_FONT_DIRS") {
        return std::env::split_paths(&v).map(|d| (d, true)).collect();
    }
    let mut out = Vec::new();
    // Linux: every font fontconfig knows (the system's and the user's own, each file once; none of them Windows'), else
    // the usual folders walked
    #[cfg(target_os = "linux")]
    {
        if let Ok(o) = std::process::Command::new("fc-list").args(["--format", "%{file}\n"]).output() {
            let mut fs: Vec<PathBuf> = String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
            fs.sort();
            fs.dedup();
            out.extend(fs.into_iter().map(|p| (p, false)));
        }
        if out.is_empty() {
            let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
            let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
            let mut todo = vec![data.join("fonts"), home.join(".fonts"), "/usr/local/share/fonts".into(), "/usr/share/fonts".into()];
            while let Some(d) = todo.pop() {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() { todo.push(p) } else { out.push((p, false)) }
                }
            }
        }
        return out;
    }
    #[allow(unreachable_code)]
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        out.push((PathBuf::from(l).join(r"Microsoft\Windows\Fonts"), false));
    }
    out.push((PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into())).join("Fonts"), true));
    #[cfg(windows)]
    for (hive, strict) in [(windows::Win32::System::Registry::HKEY_CURRENT_USER, false), (windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, true)] {
        for p in listed(hive) {
            let inside = |d: &PathBuf| p.parent().is_some_and(|q| q.to_string_lossy().eq_ignore_ascii_case(&d.to_string_lossy()));
            if !out.iter().any(|(d, _)| inside(d) || *d == p) {
                out.push((p, strict));
            }
        }
    }
    out
}

// the fonts a hive's Fonts key lists by full path (the rest are file names in the folders above); read only
#[cfg(windows)]
fn listed(hive: windows::Win32::System::Registry::HKEY) -> Vec<PathBuf> {
    use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
    use windows::Win32::System::Registry::*;
    let mut out = Vec::new();
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(hive, windows::core::w!(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts"), None, KEY_QUERY_VALUE, &mut key).is_err() {
            return out;
        }
        let (mut name, mut data) = (vec![0u16; 16384], vec![0u16; 1024]);
        for i in 0.. {
            let (mut nl, mut dl, mut ty) = (name.len() as u32, (data.len() * 2) as u32, 0u32);
            let e = RegEnumValueW(key, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut nl, None, Some(&mut ty), Some(data.as_mut_ptr() as *mut u8), Some(&mut dl));
            if e == ERROR_NO_MORE_ITEMS {
                break;
            }
            if e.is_ok() && ty == REG_SZ.0 {
                let p = PathBuf::from(String::from_utf16_lossy(&data[..dl as usize / 2]).trim_end_matches('\0'));
                if p.is_absolute() {
                    out.push(p);
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    out
}

fn name(f: &skrifa::FontRef, id: skrifa::string::StringId) -> Option<String> {
    f.localized_strings(id).english_or_first().map(|s| s.to_string()).filter(|s| !s.trim().is_empty())
}

/// Whether a font came with Windows (see the top).
pub fn windows_own(f: &skrifa::FontRef) -> bool {
    use skrifa::raw::TableProvider;
    use skrifa::string::StringId;
    let s = |id| name(f, id).unwrap_or_default();
    if [StringId::LICENSE_DESCRIPTION, StringId::LICENSE_URL].into_iter().any(|id| FREE.iter().any(|w| s(id).contains(w))) && !s(StringId::COPYRIGHT_NOTICE).contains("Microsoft") {
        return false;
    }
    let named = [StringId::COPYRIGHT_NOTICE, StringId::TRADEMARK, StringId::MANUFACTURER, StringId::LICENSE_DESCRIPTION].into_iter().filter_map(|id| name(f, id)).any(|s| MAKERS.iter().any(|m| s.contains(m)));
    named || f.os2().is_ok_and(|o| TAGS.iter().any(|t| o.ach_vend_id().to_be_bytes() == **t))
}

/// The families in these folders' (or files') .ttf, .otf, .ttc and .otc files (a collection by its first face) (Windows' own left out where asked), by name.
pub fn scan(dirs: &[(PathBuf, bool)]) -> Vec<Family> {
    use skrifa::string::StringId;
    let mut fams: Vec<(Family, f32)> = Vec::new(); // (and how far its regular is from an upright 400)
    for (dir, strict) in dirs {
        let mut files: Vec<PathBuf> = if dir.is_dir() { std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect() } else { vec![dir.clone()] };
        files.retain(|p| p.extension().is_some_and(|e| ["ttf", "otf", "ttc", "otc"].iter().any(|x| e.eq_ignore_ascii_case(x))));
        files.sort();
        for p in files {
            let Ok(b) = std::fs::read(&p) else { continue };
            let Ok(f) = skrifa::FontRef::from_index(&b, 0) else { continue };
            if *strict && (windows_own(&f) || SHIPPED.iter().any(|s| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(s)))) {
                continue;
            }
            let Some(n) = name(&f, StringId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| name(&f, StringId::FAMILY_NAME)) else { continue };
            let a = f.attributes();
            let off = (a.style != skrifa::attribute::Style::Normal) as u8 as f32 * 1000. + if f.axes().is_empty() { (a.weight.value() - 400.).abs() } else { -1. };
            let cm = f.charmap();
            let drawn = n.chars().filter(|c| !c.is_whitespace()).all(|c| cm.map(c).is_some_and(|g| g != skrifa::GlyphId::NOTDEF));
            match fams.iter_mut().find(|x| x.0.name == n) {
                Some((fam, best)) => {
                    fam.files.push(p.clone());
                    if off < *best {
                        (fam.regular, fam.drawn, *best) = (p, drawn, off);
                    }
                }
                None => fams.push((Family { name: n, files: vec![p.clone()], regular: p, drawn }, off)),
            }
        }
    }
    let mut out: Vec<Family> = fams.into_iter().map(|x| x.0).collect();
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

// The rows' faces: "pc:<file>", its file read as egui first meets that name (only rows in view are laid out); a file
// changed since the scan into one that isn't a font left out (egui panics on it). Added once at start: frame.rs
pub struct Faces;

impl FontProvider for Faces {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let FontFamily::Name(n) = family else { return Vec::new() };
        let Some(p) = n.strip_prefix("pc:") else { return Vec::new() };
        // (mapped, not read in: a list scrolled through kept every row's file in the app's own memory. SAFETY: an
        // installed font's file, only read)
        let map = std::fs::File::open(p).ok().and_then(|f| unsafe { memmap2::Mmap::map(&f) }.ok());
        map.filter(|b| skrifa::FontRef::from_index(b, 0).is_ok()).map(|b| FontInsert { name: n.to_string(), data: egui::FontData::from_blob(std::sync::Arc::new(b), 0), families: Vec::new() }).into_iter().collect()
    }
}

/// `src` copied into `dir` (made if needed): the same bytes already there under its name, or under a name of a free
/// copy, kept; another file of that name, a free one ("<name> 2.ttf"…). Its file name there.
pub fn copy_in(src: &Path, dir: &Path) -> std::io::Result<String> {
    let b = std::fs::read(src)?;
    std::fs::create_dir_all(dir)?;
    let stem = src.file_stem().unwrap_or_default().to_string_lossy();
    let ext = src.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
    for n in 1.. {
        let file = if n == 1 { format!("{stem}{ext}") } else { format!("{stem} {n}{ext}") };
        match std::fs::read(dir.join(&file)) {
            Ok(have) if have == b => return Ok(file),
            Ok(_) => continue,
            Err(_) => return std::fs::write(dir.join(&file), &b).map(|_| file),
        }
    }
    unreachable!()
}

impl App {
    pub fn pcfonts_act(&mut self, a: Act) {
        match a {
            Act::Open => {
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = self.ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(scan(&dirs()));
                    ctx.request_repaint();
                });
                let s = &mut self.pcfonts;
                (s.open, s.since, s.found, s.rx, s.q) = (true, self.t, None, Some(rx), String::new());
            }
            Act::Find(q) => self.pcfonts.q = q,
            Act::Pick(n) => {
                let Some(fam) = self.pcfonts.found.iter().flatten().find(|f| f.name == n).cloned() else { return };
                let Some(dir) = self.store.dir().map(|d| d.join("fonts")) else { return };
                match copy_in(&fam.regular, &dir) {
                    Ok(file) => {
                        let ctx = self.ctx.clone();
                        let took = self.fonts_set(&ctx, "Lyrics font", &format!("own:{file}"));
                        self.pcfonts.did = format!("{} -> fonts/{file} (set {took})", fam.name);
                        eprintln!("Your PC's fonts: {}", self.pcfonts.did);
                        self.pcfonts.open = false;
                    }
                    Err(e) => self.say(format!("That font couldn't be copied ({e})")),
                }
            }
            Act::Close => self.pcfonts.open = false,
        }
    }

    /// Settings › Lyrics font's chip: the panel opened.
    pub fn pcfonts_set(&mut self, label: &str, v: &str) -> bool {
        let on = label == "Lyrics font" && v == CHIP;
        if on {
            self.pcfonts_act(Act::Open);
        }
        on
    }

    /// The tests' presses: pcfonts, pcfontsfind:<words>, pcfontspick:<family>, pcfontsclose.
    pub fn pcfonts_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "pcfonts" => Act::Open,
            "pcfontsfind" => Act::Find(arg.to_string()),
            "pcfontspick" => Act::Pick(arg.to_string()),
            "pcfontsclose" => Act::Close,
            _ => return None,
        })
    }

    fn pcfonts_shown(&self) -> Vec<&Family> {
        let q = self.pcfonts.q.to_lowercase();
        self.pcfonts.found.iter().flatten().filter(|f| f.name.to_lowercase().contains(q.trim())).collect()
    }

    pub fn pcfonts_log(&self) -> Vec<String> {
        let s = &self.pcfonts;
        let names: Vec<&str> = self.pcfonts_shown().iter().map(|f| f.name.as_str()).collect();
        vec![format!("   pcfonts open {} | found {} | shown {} [{}] | did {}", s.open, s.found.as_ref().map_or("-".into(), |f| f.len().to_string()), names.len(), names.join(", "), if s.did.is_empty() { "-" } else { &s.did })]
    }

    /// The panel, over everything: its title, a search line, the families each in its own face.
    pub fn pcfonts_over(&mut self, ui: &mut egui::Ui, c: &Cx) {
        if !self.pcfonts.open {
            return;
        }
        if let Some(f) = self.pcfonts.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (self.pcfonts.found, self.pcfonts.rx) = (Some(f), None);
        }
        let ui = &mut self.kbd_modal(ui, "pcfonts");
        let ctx = c.ctx.clone();
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.pcfonts.open = false;
            return;
        }
        let k = if crate::cursor::motion() { crate::island::bez(crate::island::EASE, ((self.t - self.pcfonts.since) / 0.4).clamp(0., 1.) as f32) } else { 1. };
        if k < 1. || self.pcfonts.rx.is_some() {
            ctx.request_repaint();
        }
        let (r, th) = self.dlg_box(ui, c, (c.w - 80.).min(640.), (c.h - 80.).min(680.));
        let p = ui.painter().with_clip_rect(r);
        let serif = |s: f32| FontId::new(s, FontFamily::Name("serif-i".into()));
        p.text(r.left_top() + vec2(40., 34.), Align2::LEFT_TOP, "Your PC's fonts", serif(32.), th.ink(k));
        // (Linux lists every font fontconfig knows, the system's own too: its words say so)
        let sub = if cfg!(target_os = "linux") { "The fonts on this PC, for the lyrics" } else { "Fonts you've added to this PC, for the lyrics" };
        p.text(r.left_top() + vec2(42., 80.), Align2::LEFT_TOP, sub, FontId::proportional(13.), th.ink(0.45 * k));
        // (the close mark)
        let xr = Rect::from_center_size(pos2(r.right() - 40., r.top() + 50.), vec2(28., 28.));
        let hov = ui.interact(xr, egui::Id::unique("pcfonts-x"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let col = th.ink(if hov.hovered() { 0.9 } else { 0.5 } * k);
        for s in [-1., 1.] {
            p.line_segment([xr.center() + vec2(-7., -7. * s), xr.center() + vec2(7., 7. * s)], Stroke::new(1.4, col));
        }
        if hov.clicked() {
            self.pcfonts.open = false;
        }
        // (the search line: its words over a plain line)
        let field = Rect::from_min_size(pos2(r.left() + 40., r.top() + 116.), vec2(r.width() - 80., 26.));
        let font = FontId::proportional(15.);
        let hint = egui::RichText::new("Search your fonts").font(font.clone()).color(th.ink(0.3));
        ui.put(field, egui::TextEdit::singleline(&mut self.pcfonts.q).font(font).text_color(th.ink(0.92)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()).hint_text(hint));
        p.line_segment([field.left_bottom() + vec2(0., 4.), field.right_bottom() + vec2(0., 4.)], Stroke::new(1., th.hair()));
        let area = Rect::from_min_max(pos2(r.left() + 40., field.bottom() + 22.), pos2(r.right() - 40., r.bottom() - 28.));
        let shown: Vec<Family> = self.pcfonts_shown().into_iter().cloned().collect();
        if shown.is_empty() {
            let (big, small) = match &self.pcfonts.found {
                None => ("Looking\u{2026}", ""),
                Some(f) if f.is_empty() => ("No fonts added yet", "Fonts you add to this PC show up here."),
                Some(_) => ("No font by that name", ""),
            };
            p.text(area.center() - vec2(0., 14.), Align2::CENTER_CENTER, big, serif(26.), th.ink(0.8 * k));
            p.text(area.center() + vec2(0., 20.), Align2::CENTER_CENTER, small, FontId::proportional(13.), th.ink(0.45 * k));
            return;
        }
        const ROW: f32 = 64.;
        let mut pick = None;
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area));
        egui::ScrollArea::vertical().id_salt("pcfonts-scroll").show(&mut inner, |ui| {
            let (all, _) = ui.allocate_exact_size(vec2(area.width(), shown.len() as f32 * ROW), Sense::hover());
            let clip = ui.clip_rect();
            for (n, fam) in shown.iter().enumerate() {
                let row = Rect::from_min_size(all.left_top() + vec2(0., n as f32 * ROW), vec2(area.width(), ROW));
                if !clip.intersects(row) {
                    continue; // (out of view: its face not opened)
                }
                let resp = ui.interact(row, egui::Id::unique(("pcfonts-row", &fam.name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let over = ui.ctx().animate_bool(resp.id, resp.hovered());
                let pp = ui.painter().clone();
                if n > 0 {
                    pp.line_segment([row.left_top(), row.right_top()], Stroke::new(1., th.ink(0.07 * k)));
                }
                let face = if fam.drawn { FontId::new(24., FontFamily::Name(format!("pc:{}", fam.regular.display()).into())) } else { FontId::proportional(20.) };
                let ink = crate::ui::mix(th.ink(0.92 * k), crate::ui::fade(th.a, k), over);
                pp.with_clip_rect(row.with_max_x(row.right() - 48.)).text(row.left_center() + vec2(2. + 4. * over, -9.), Align2::LEFT_CENTER, &fam.name, face, ink);
                let styles = if fam.files.len() == 1 { "1 style".to_string() } else { format!("{} styles", fam.files.len()) };
                pp.text(row.left_center() + vec2(2. + 4. * over, 17.), Align2::LEFT_CENTER, format!("{styles} | {}", fam.regular.file_name().unwrap_or_default().to_string_lossy()), FontId::proportional(11.5), th.ink(0.4 * k));
                pp.text(row.right_center() - vec2(4., 0.), Align2::RIGHT_CENTER, "Use", FontId::proportional(13.), crate::ui::fade(th.a, over * k));
                if resp.clicked() {
                    pick = Some(fam.name.clone());
                }
            }
        });
        if let Some(n) = pick {
            self.pcfonts_act(Act::Pick(n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(f: &str) -> PathBuf {
        PathBuf::from(r"C:\Windows\Fonts").join(f)
    }

    #[cfg(windows)]
    #[test]
    fn families_and_windows_own() {
        let d = std::env::temp_dir().join(format!("nf-sysfonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in ["arial.ttf", "arialbd.ttf", "segoeui.ttf"] {
            std::fs::copy(win(f), d.join(f)).unwrap();
        }
        // (two of one family not from Windows: the app's own Playfair, upright and italic, both variable)
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
        for f in ["PlayfairDisplay-wght.ttf", "PlayfairDisplay-Italic-wght.ttf", "Monoton-Regular.ttf"] {
            std::fs::copy(own.join(f), d.join(f)).unwrap();
        }
        // Windows' own left out where asked, kept where not
        let got = scan(&[(d.clone(), true)]);
        let names: Vec<&str> = got.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Monoton", "Playfair Display"]);
        assert_eq!(got[1].files.len(), 2);
        assert!(got[1].regular.ends_with("PlayfairDisplay-wght.ttf") && got[1].drawn);
        let all = scan(&[(d.clone(), false)]);
        let arial = all.iter().find(|f| f.name == "Arial").unwrap();
        assert!(arial.regular.ends_with("arial.ttf") && arial.files.len() == 2);
        // copied in: the same bytes reused, another file of that name a free name
        let to = d.join("fonts");
        assert_eq!(copy_in(&d.join("Monoton-Regular.ttf"), &to).unwrap(), "Monoton-Regular.ttf");
        assert_eq!(copy_in(&d.join("Monoton-Regular.ttf"), &to).unwrap(), "Monoton-Regular.ttf");
        std::fs::write(to.join("arial.ttf"), b"another").unwrap();
        assert_eq!(copy_in(&d.join("arial.ttf"), &to).unwrap(), "arial 2.ttf");
        let _ = std::fs::remove_dir_all(&d);
    }

    // Windows' own fonts on this PC: every one in C:\Windows\Fonts (Windows' and Office's) told apart; by hand (a PC
    // with a font installed for everyone fails it rightly): test.sh cat windows_own_on_this_pc --ignored
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn windows_own_on_this_pc() {
        let got = scan(&[(PathBuf::from(r"C:\Windows\Fonts"), true)]);
        assert!(got.is_empty(), "taken for added: {:?}", got.iter().map(|f| (&f.name, &f.regular)).collect::<Vec<_>>());
    }
}
