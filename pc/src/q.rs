// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A small addition to Search.
use crate::{moods::Mood, App};
use eframe::egui;
use ring::{aead, digest};

pub const KEY: &str = "netherflow.lk";
pub const SCENE: &str = "900";
pub fn mood() -> Mood {
    static N: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    let name = N.get_or_init(|| String::from_utf8_lossy(&[77, 101, 97, 100, 111, 119]).into_owned().leak());
    Mood { name, bg: 0x03132e, a: 0x66d13a, b: 0x3d8bff, ink: 0xf2f7ff, fx: [1., 1.15, 1., 1.15] }
}
const MARK: &str = "af25f3bc2fd28971871f6919b68b4451663ae9d9b6207353edba1a7d4ba8eddb";
const SEAL: &[u8] = include_bytes!("../assets/q.bin");

fn sha(s: &str) -> digest::Digest {
    digest::digest(&digest::SHA256, s.as_bytes())
}

pub fn maybe(v: &str) -> bool {
    let w = v.trim();
    (5..=16).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_alphabetic())
}

pub fn is(v: &str, mark: &str) -> bool {
    maybe(v) && sha(&format!("nf.q{}", v.trim().to_lowercase())).as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>() == mark
}

pub fn open(w: &str, seal: &[u8]) -> Option<Vec<u8>> {
    let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, sha(&format!("nf.k{w}")).as_ref()).ok()?);
    let nonce = aead::Nonce::try_assume_unique_for_key(seal.get(..12)?).ok()?;
    let mut b = seal[12..].to_vec();
    Some(key.open_in_place(nonce, aead::Aad::empty(), &mut b).ok()?.to_vec())
}

pub fn name(w: &str) -> String {
    String::from_utf8_lossy(&[114, 105, 99, 104]).into_owned() + w + "flow"
}

static NAME: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());
static AS_IS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn shown(s: String) -> String {
    let to = NAME.read().unwrap();
    if to.is_empty() || AS_IS.load(std::sync::atomic::Ordering::Relaxed) || !s.to_lowercase().contains("netherflow") { s } else { swap(&s, &to) }
}

pub fn set() -> bool {
    !NAME.read().unwrap().is_empty()
}

pub struct AsIs;
impl AsIs {
    pub fn new() -> Self {
        AS_IS.store(true, std::sync::atomic::Ordering::Relaxed);
        AsIs
    }
}
impl Drop for AsIs {
    fn drop(&mut self) {
        AS_IS.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn swap(s: &str, to: &str) -> String {
    if to.is_empty() { s.into() } else { s.replace("NetherFlow", to).replace("NETHERFLOW", &to.to_uppercase()) }
}

impl App {
    pub fn app_name(&self) -> &str {
        if self.qn.is_empty() { "NetherFlow" } else { &self.qn }
    }

    pub fn q_box(&mut self, v: &str, enter: bool) -> bool {
        if !is(v, MARK) {
            return false;
        }
        if enter {
            let w = v.trim().to_lowercase();
            let on = self.qn.is_empty();
            self.store.set(KEY, if on { w.as_str() } else { "" });
            self.q_set(if on { &w } else { "" });
        }
        true
    }

    pub fn q_start(&mut self) {
        let w = self.store.get(KEY).to_string();
        if is(&w, MARK) {
            self.q_set(&w);
        }
    }

    fn q_set(&mut self, w: &str) {
        self.qn = if w.is_empty() { String::new() } else { name(w) };
        *NAME.write().unwrap() = self.qn.clone();
        let pic = open(w, SEAL).and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8());
        self.qpic = pic.as_ref().map(|i| self.ctx.load_texture("q", egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), egui::TextureOptions::LINEAR));
        #[cfg(windows)]
        crate::frame::icon_pic(pic.as_ref());
        self.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("window-title"), String::new()));
        self.note(format!("look {}", if self.qn.is_empty() { "off" } else { "on" }));
        self.ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(w: &str) -> String {
        sha(&format!("nf.q{w}")).as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn matches_and_opens() {
        let m = mark("testword");
        assert!(is("testword", &m) && is("  TestWord ", &m));
        assert!(!is("testwork", &m) && !is("test", &m) && !is("test word", &m) && !is("testwordtestwordx", &m));
        let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, sha("nf.ktestword").as_ref()).unwrap());
        let mut b = b"a picture".to_vec();
        key.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key([7; 12]), aead::Aad::empty(), &mut b).unwrap();
        let seal = [&[7u8; 12][..], &b].concat();
        assert_eq!(open("testword", &seal).as_deref(), Some(&b"a picture"[..]));
        assert_eq!(open("testwork", &seal), None);
        assert!(open("testword", SEAL).is_none());
    }

    #[test]
    fn shown_everywhere_but_about() {
        *NAME.write().unwrap() = name("abcde");
        let n = name("abcde");
        assert_eq!(shown("Hey NetherFlow".into()), format!("Hey {n}"));
        assert_eq!(shown("made for NETHERFLOW".into()), format!("made for {}", n.to_uppercase()));
        {
            let _k = AsIs::new();
            assert_eq!(shown("About NetherFlow".into()), "About NetherFlow");
        }
        assert_eq!(shown("About NetherFlow".into()), format!("About {n}"));
        NAME.write().unwrap().clear();
        assert_eq!(shown("Hey NetherFlow".into()), "Hey NetherFlow");
    }

    #[test]
    fn name_swapped() {
        let n = name("abcde");
        assert_eq!(swap("Song — NetherFlow", &n), format!("Song — {n}"));
        assert_eq!(swap("NETHERFLOW", &n), n.to_uppercase());
        assert_eq!(swap("NetherFlow · by Volodya.rua", ""), "NetherFlow · by Volodya.rua");
    }

    #[test]
    fn kept_on_this_pc_alone() {
        for src in [include_str!("sync.rs"), include_str!("sync/merge.rs"), include_str!("presets.rs"), include_str!("story.rs")] {
            assert!(!src.contains(KEY) && !src.contains("\"netherflow.\" +") && !src.contains("starts_with(\"netherflow."));
        }
        assert!(crate::gfx::scene(SCENE).is_some() && !crate::settings::BACKGROUNDS.contains(&SCENE));
    }
}
