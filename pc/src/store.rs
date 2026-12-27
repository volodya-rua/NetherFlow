// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What's kept on this device: one file of names and values (store.json in the profile's folder), named as the page's own
// are (netherflow.vol, netherflow.repeat, …) so the current app's settings can be taken over as they are. Saved 30 s
// after the last change (twice a minute at most) and at once when the app closes, written whole beside the old one
// and then swapped in — a crash mid-write leaves the old one. With no folder (the tests), nothing is kept.
use serde_json::{value::RawValue, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Arc;

// (each value shared, not copied: the twice-a-minute write takes the whole store beside the window — a copy of every
// value, megabytes, was a frame's while on the window's own thread; now one count each, a value copied only if it's
// changed while that write still has it)
type Kept = std::collections::BTreeMap<String, Arc<Value>>;
use std::time::Instant;

// The library alone is kept as its JSON words, not as a tree of values: thousands of songs as a tree are 5 to 8 times
// the words' size, held all the while beside the typed library (library.rs). Read by shared(), made then.
const PACKED: &str = "netherflow.library";
type Words = Option<Arc<str>>;

pub struct Store {
    file: Option<PathBuf>,
    map: Kept,
    lib: Words, // (PACKED's, never in map)
    changed: Option<Instant>,
    hold: bool, // (the file there couldn't be read, or kept aside: not written over this time)
    revs: std::collections::HashMap<String, u64>, // (each key's changes so far: rev)
    // (the library as made from its words when the file was read — made there to see it can be: one serde_json can't
    // make, a number out of range or a lone surrogate, is a store that can't be read, kept aside as store.json.bad as
    // before, never read as empty and written over — handed to the first shared(), main.rs's at the start, then let go)
    first: std::sync::Mutex<Option<Arc<Value>>>,
}

impl Store {
    /// The store read — one that can't be (half written, or edited by hand) kept aside as store.json.bad (.bad2…) before
    /// anything is written over it, and the app starts afresh; one that can't be moved, or is there but can't be opened,
    /// isn't written over at all this time.
    pub fn open(dir: Option<PathBuf>) -> Self {
        let file = dir.map(|d| {
            let _ = std::fs::create_dir_all(&d);
            d.join("store.json")
        });
        let (mut map, mut lib, mut first, mut hold) = (Kept::new(), Words::None, None, false);
        if let Some(f) = &file {
            match std::fs::read(f) {
                Ok(b) => match parse(&b) {
                    Ok(m) => (map, lib, first) = m,
                    Err(_) => {
                        let aside = (1..100).map(|n| f.with_extension(if n == 1 { "json.bad".into() } else { format!("json.bad{n}") })).find(|b| !b.exists());
                        hold = !aside.is_some_and(|b| std::fs::rename(f, b).is_ok());
                    }
                },
                Err(e) => hold = e.kind() != std::io::ErrorKind::NotFound,
            }
        }
        Self { file, map, lib, changed: None, hold, revs: Default::default(), first: std::sync::Mutex::new(first) }
    }

    /// The profile's folder (none: the tests, where nothing is kept): what's saved beside the store lives there.
    pub fn dir(&self) -> Option<&std::path::Path> {
        self.file.as_deref().and_then(std::path::Path::parent)
    }

    /// A value as words ("" when there's none).
    pub fn get(&self, k: &str) -> &str {
        self.map.get(k).and_then(|v| v.as_str()).unwrap_or("")
    }

    /// How many times k has changed since the start: what's made from it is made again only when this moves (follow.rs).
    pub fn rev(&self, k: &str) -> u64 {
        self.revs.get(k).copied().unwrap_or(0)
    }

    pub fn json(&self, k: &str) -> &Value {
        debug_assert!(k != PACKED, "the library is read by shared()");
        self.map.get(k).map_or(&Value::Null, |v| v)
    }

    /// Kept; an empty one ("" or null) is forgotten.
    pub fn set(&mut self, k: &str, v: impl Into<Value>) {
        let v = v.into();
        let none = v.is_null() || v.as_str() == Some("");
        if k == PACKED {
            return self.set_words((!none).then(|| v.to_string().into()));
        }
        if (none && !self.map.contains_key(k)) || self.map.get(k).is_some_and(|w| **w == v) {
            return;
        }
        if none {
            self.map.remove(k);
        } else {
            self.map.insert(k.into(), Arc::new(v));
        }
        *self.revs.entry(k.into()).or_default() += 1;
        self.changed.get_or_insert_with(Instant::now);
    }

    /// The library kept, in the words it's made of already (library.rs).
    pub fn set_words(&mut self, words: Words) {
        if words != self.lib {
            self.lib = words;
            *self.first.get_mut().unwrap_or_else(|e| e.into_inner()) = None;
            *self.revs.entry(PACKED.into()).or_default() += 1;
            self.changed.get_or_insert_with(Instant::now);
        }
    }

    /// k's value as it is now, shared, not copied (read on another thread: follow.rs).
    pub fn shared(&self, k: &str) -> Arc<Value> {
        if k == PACKED {
            if let Some(made) = self.first.lock().unwrap_or_else(|e| e.into_inner()).take() {
                return made;
            }
            return Arc::new(self.lib.as_deref().and_then(|w| serde_json::from_str(w).ok()).unwrap_or(Value::Null));
        }
        self.map.get(k).cloned().unwrap_or_else(|| Arc::new(Value::Null))
    }

    /// Whether the library's words hold these: a look through them, nothing made of them.
    pub fn library_says(&self, w: &str) -> bool {
        self.lib.as_deref().is_some_and(|l| l.contains(w))
    }

    /// Changed where it's kept, not copied out and back (a song's stats, every 5 s: a copy of all of them each time).
    pub fn edit(&mut self, k: &str, f: impl FnOnce(&mut Value)) {
        debug_assert!(k != PACKED, "the library is kept by set()");
        f(Arc::make_mut(self.map.entry(k.into()).or_insert_with(|| Arc::new(Value::Null))));
        *self.revs.entry(k.into()).or_default() += 1;
        self.changed.get_or_insert_with(Instant::now);
    }

    /// What's changed is written at the next tick, not in 30 s (an import: an app that's ended by force had none of it).
    pub fn soon(&mut self) {
        self.changed = self.changed.map(|c| c.checked_sub(std::time::Duration::from_secs(30)).unwrap_or(c));
    }

    /// In how many seconds what's changed is written (tick) — a window at rest wakes for it (main.rs).
    pub fn due(&self) -> Option<f64> {
        self.changed.map(|c| (30. - c.elapsed().as_secs_f64()).max(0.))
    }

    /// Called every frame: written 30 s after a change (now: at once — the app's closing). The whole file each time, and
    /// a song playing changes it every 5 s (where it's at, the stats): twice a minute at most, not 12 times.
    pub fn tick(&mut self, now: bool) {
        if self.changed.is_none_or(|c| !now && c.elapsed().as_secs_f32() < 30.) {
            return;
        }
        self.changed = None;
        let Some(f) = self.file.clone().filter(|_| !self.hold) else { return };
        // (a big store — a long-kept library and stats, megabytes — takes the window a frame's while and more to write: the
        // twice-a-minute one is written beside the window; the closing one at once. Each numbered, one at a time, and one
        // never written over a newer: the file always the latest)
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if now {
            write(&f, &self.map, &self.lib, n);
        } else {
            let (map, lib) = (self.map.clone(), self.lib.clone());
            std::thread::spawn(move || write(&f, &map, &lib, n));
        }
    }
}

static UNSAVED: AtomicU8 = AtomicU8::new(0); // (0: saved; 1: a write failed; 2: and that's been told)

/// A write of the library and settings has failed (a full or read-only disk): true once, to be said.
pub fn unsaved() -> bool {
    UNSAVED.compare_exchange(1, 2, Relaxed, Relaxed).is_ok()
}

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static DONE: std::sync::Mutex<Vec<(PathBuf, u64)>> = std::sync::Mutex::new(Vec::new()); // (each file's newest written)

// The file read: each value made from its words but the library's, kept as they are
fn parse(b: &[u8]) -> serde_json::Result<(Kept, Words, Option<Arc<Value>>)> {
    let all: std::collections::BTreeMap<String, &RawValue> = serde_json::from_slice(b)?;
    let (mut map, mut lib, mut first) = (Kept::new(), Words::None, None);
    for (k, v) in all {
        if k == PACKED {
            first = Some(Arc::new(serde_json::from_str(v.get())?));
            lib = Some(v.get().into());
        } else {
            map.insert(k, Arc::new(serde_json::from_str(v.get())?));
        }
    }
    Ok((map, lib, first))
}

// (the same bytes serde_json gives for the whole map: its names in order, no spaces)
fn bytes(map: &Kept, lib: &Words) -> Vec<u8> {
    let mut all: Vec<(&str, Option<&Value>)> = map.iter().map(|(k, v)| (k.as_str(), Some(&**v))).collect();
    if lib.is_some() {
        all.insert(all.partition_point(|x| x.0 < PACKED), (PACKED, None));
    }
    let mut out = vec![b'{'];
    for (i, (k, v)) in all.into_iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        let _ = serde_json::to_writer(&mut out, k);
        out.push(b':');
        match v {
            Some(v) => drop(serde_json::to_writer(&mut out, v)),
            None => out.extend_from_slice(lib.as_deref().unwrap_or("null").as_bytes()),
        }
    }
    out.push(b'}');
    out
}

fn write(f: &std::path::Path, map: &Kept, lib: &Words, n: u64) {
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if done.iter().any(|(p, d)| p == f && *d > n) {
        return;
    }
    let tmp = f.with_extension("json.new");
    // (the swap tried once more: a virus scanner may hold the file for a moment)
    let swap = || std::fs::rename(&tmp, f).is_ok();
    let saved = std::fs::write(&tmp, bytes(map, lib)).is_ok()
        && (swap() || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            swap()
        });
    if !saved {
        let _ = UNSAVED.compare_exchange(0, 1, Relaxed, Relaxed);
    }
    done.retain(|(p, _)| p != f);
    done.push((f.to_path_buf(), n));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn a_failed_save_is_told_once() {
        let dir = std::env::temp_dir().join(format!("netherflow-store-full-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("store.json.new")).unwrap(); // (in the new file's way: it can't be written)
        let mut s = Store::open(Some(dir.clone()));
        s.set("netherflow.vol", "0.5");
        s.tick(true);
        assert!(unsaved());
        s.set("netherflow.vol", "0.6");
        s.tick(true);
        assert!(!unsaved(), "said once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ten minutes of a song playing — where it's at kept every 5 s — is 20 writes of the whole file, not 120; the app's
    // closing writes at once
    #[test]
    fn written_twice_a_minute_at_most() {
        let mut s = Store::open(None);
        let mut writes = 0;
        for sec in 0..600 {
            if sec % 5 == 0 {
                s.set("netherflow.last", serde_json::json!({ "at": sec }));
            }
            s.changed = s.changed.map(|c| c.checked_sub(Duration::from_secs(1)).unwrap_or(c)); // (a second on)
            let due = s.changed.is_some();
            s.tick(false);
            writes += usize::from(due && s.changed.is_none());
        }
        assert!((19..=20).contains(&writes), "{writes} writes in 10 minutes");
        s.set("netherflow.vol", "0.5");
        s.tick(true);
        assert!(s.changed.is_none(), "closing writes at once");
        s.set("netherflow.vol", "0.6");
        s.soon();
        s.tick(false);
        assert!(s.changed.is_none(), "an import's written at the next tick");
    }

    // the twice-a-minute write goes on beside the window: one that comes late never goes over the newer closing one
    #[test]
    fn a_late_write_never_goes_over_a_newer() {
        let dir = std::env::temp_dir().join(format!("netherflow-store-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Store::open(Some(dir.clone()));
        s.set("netherflow.vol", "0.1");
        let (f, old) = (dir.join("store.json"), s.map.clone());
        s.set("netherflow.vol", "0.2");
        s.tick(true); // (the newer, number n)
        write(&f, &old, &None, 0); // (an older one, after it)
        assert_eq!(Store::open(Some(dir.clone())).get("netherflow.vol"), "0.2");
        s.set("netherflow.vol", "0.3");
        s.changed = Some(Instant::now() - Duration::from_secs(31));
        s.tick(false);
        for _ in 0..200 {
            if Store::open(Some(dir.clone())).get("netherflow.vol") == "0.3" {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(Store::open(Some(dir.clone())).get("netherflow.vol"), "0.3", "written beside the window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // the file's bytes as serde_json writes the whole map; an edit in place changes it, its count and what's to be written,
    // and never the copy a write beside the window already has
    #[test]
    fn written_as_serde_writes_it_and_edited_in_place() {
        let mut s = Store::open(None);
        s.set("b", serde_json::json!({"x": [1, "é\"q"], "y": null}));
        s.set("a", "1");
        let songs = serde_json::json!({"liked": [{"trackId": "1"}], "playlists": []});
        s.set(PACKED, songs.clone());
        s.set("netherflow.vol", "1"); // (after the library's name)
        let mut plain: serde_json::Map<String, Value> = s.map.iter().map(|(k, v)| (k.clone(), (**v).clone())).collect();
        plain.insert(PACKED.into(), songs.clone());
        let file = bytes(&s.map, &s.lib);
        assert_eq!(file, serde_json::to_vec(&plain).unwrap());
        // the library read back as it was kept, not into the tree of values; the same again changes nothing
        let (map, lib, _) = parse(&file).unwrap();
        assert_eq!((map.contains_key(PACKED), bytes(&map, &lib)), (false, file));
        let n = s.rev(PACKED);
        s.set(PACKED, songs.clone());
        assert_eq!((*s.shared(PACKED) == songs, s.rev(PACKED)), (true, n));
        let (old, rev) = (s.map.clone(), s.rev("b"));
        s.changed = None;
        s.edit("b", |v| v["x"] = serde_json::json!(2));
        s.edit("c", |v| *v = serde_json::json!({"n": 1}));
        assert_eq!((s.json("b")["x"].clone(), s.json("c")["n"].clone(), s.rev("b"), s.changed.is_some()), (serde_json::json!(2), serde_json::json!(1), rev + 1, true));
        assert_eq!(old["b"]["x"][0], 1, "the write's copy kept as it was");
    }

    // A half-written store.json is kept aside as store.json.bad before anything is written over it (it was written over:
    // the library and settings gone), and the app goes on afresh; a second, as .bad2
    #[test]
    fn a_broken_store_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("netherflow-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let half = br#"{"netherflow.vol":"0.5","netherflow.lib":{"liked":[{"id":"a"#;
        for bad in ["store.json.bad", "store.json.bad2"] {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("store.json"), half).unwrap();
            let mut s = Store::open(Some(dir.clone()));
            assert_eq!(s.get("netherflow.vol"), "");
            s.set("netherflow.vol", "0.7");
            s.tick(true);
            assert_eq!(std::fs::read(dir.join(bad)).unwrap(), half, "{bad}");
            assert_eq!(Store::open(Some(dir.clone())).get("netherflow.vol"), "0.7", "written afresh");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A library serde_json can't make (a number out of range, a lone surrogate: a damaged or hand-edited file) is a store
    // that can't be read, kept aside whole as Lighter 4 kept it — never read as an empty library and written over; one it
    // can make comes back whole, from the first shared() (made as the file was read) and every one after
    #[test]
    fn a_library_that_cant_be_made_is_kept_aside_not_emptied() {
        let dir = std::env::temp_dir().join(format!("netherflow-store-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for odd in [&br#"{"netherflow.library":{"liked":[{"id":"a","n":1e999}]},"netherflow.vol":"0.5"}"#[..], br#"{"netherflow.library":{"liked":[{"id":"\ud800"}]},"netherflow.vol":"0.5"}"#] {
            let _ = std::fs::remove_file(dir.join("store.json.bad"));
            std::fs::write(dir.join("store.json"), odd).unwrap();
            let mut s = Store::open(Some(dir.clone()));
            assert_eq!(s.get("netherflow.vol"), "");
            s.set("netherflow.vol", "0.7");
            s.tick(true);
            assert_eq!(std::fs::read(dir.join("store.json.bad")).unwrap(), odd);
        }
        std::fs::write(dir.join("store.json"), br#"{"netherflow.library":{"liked":[{"id":"a"}]}}"#).unwrap();
        let mut s = Store::open(Some(dir.clone()));
        for _ in 0..2 {
            assert_eq!(s.shared(PACKED)["liked"][0]["id"], "a");
        }
        s.set(PACKED, serde_json::json!({"liked": [{"id": "b"}]}));
        assert_eq!(s.shared(PACKED)["liked"][0]["id"], "b", "a changed library, never the one first read");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
