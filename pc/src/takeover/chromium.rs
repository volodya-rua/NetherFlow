// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Chromium's storage, read by hand (no crate): what the current app's page kept, in its own Chromium (the shell's) or
// Electron's — the same storage inside. LevelDB, under both localStorage (Local Storage/leveldb) and IndexedDB
// (IndexedDB/<origin>.indexeddb.leveldb): its log files and its tables (.ldb, .sst), Snappy-packed blocks, the newest
// entry of each key winning, a deletion honoured, only the files its MANIFEST still counts. IndexedDB's own keys (its
// databases, object stores and records, by name) and its values: Blink's envelope round V8's serialized ones — objects,
// arrays, strings, numbers, booleans, null, dates, and Blobs, kept as files beside it (<origin>.indexeddb.blob), as is
// a value too big for LevelDB. Only ever a copy is read, taken into a temporary folder of its own (the current app may
// be running): the files in place are opened to be copied, for reading only, and never written.
// (Held against Chromium's own sources: third_party/leveldatabase — db/log_format.h, db/write_batch.cc,
// db/version_edit.cc, table/format.cc, table/block.cc —, content/browser/indexed_db/indexed_db_leveldb_coding.cc,
// components/services/storage/dom_storage/local_storage_impl.cc, blink's serialized_script_value.cc,
// v8_script_value_serializer.cc and idb_value_wrapping.cc, and v8's value-serializer.cc.)
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// What a LevelDB holds: the newest value of each key (one deleted last: not there).
pub type Kv = BTreeMap<Vec<u8>, Vec<u8>>;

/// A key's newest entry so far: its sequence number, and its value (None: deleted).
type Seen = HashMap<Vec<u8>, (u64, Option<Vec<u8>>)>;

// ---------- bytes ----------

struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }
    fn left(&self) -> usize {
        self.b.len() - self.i
    }
    fn rest(&self) -> &'a [u8] {
        &self.b[self.i..]
    }
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn u8(&mut self) -> Option<u8> {
        let x = self.peek()?;
        self.i += 1;
        Some(x)
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn var(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for k in 0..10 {
            let b = self.u8()?;
            v |= u64::from(b & 0x7f) << (7 * k);
            if b < 0x80 {
                return Some(v);
            }
        }
        None
    }
    /// A length (a varint), then that many bytes.
    fn slice(&mut self) -> Option<&'a [u8]> {
        let n = self.var()? as usize;
        self.take(n)
    }
    /// n bytes, little-endian.
    fn le(&mut self, n: usize) -> Option<u64> {
        Some(self.take(n)?.iter().rev().fold(0, |a, &b| a << 8 | u64::from(b)))
    }
}

/// CRC-32C (Castagnoli), as LevelDB checks its records and blocks.
fn crc32c(parts: &[&[u8]]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { c >> 1 ^ 0x82F6_3B78 } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    let mut c = !0u32;
    for p in parts {
        for &b in *p {
            c = t[((c ^ u32::from(b)) & 0xff) as usize] ^ c >> 8;
        }
    }
    !c
}

/// A CRC as LevelDB keeps it, masked (a CRC of data that holds CRCs stays telling): back as it was.
fn unmask(m: u32) -> u32 {
    m.wrapping_sub(0xa282_ead8).rotate_left(15)
}

/// Snappy's raw format (its blocks, and a big IndexedDB value Blink packed): unpacked; None when it isn't sound.
pub fn snappy(src: &[u8]) -> Option<Vec<u8>> {
    let mut r = Rd::new(src);
    let n = r.var()? as usize;
    if n > 1 << 30 {
        return None;
    }
    let mut out = Vec::with_capacity(n.min(64 << 20)); // (a size claimed isn't a size there: room as it comes)
    while r.left() > 0 {
        let tag = r.u8()?;
        if tag & 3 == 0 {
            let mut len = usize::from(tag >> 2);
            if len >= 60 {
                len = r.le(len - 59)? as usize;
            }
            out.extend_from_slice(r.take(len.checked_add(1)?)?);
        } else {
            let (len, off) = match tag & 3 {
                1 => (4 + usize::from(tag >> 2 & 7), usize::from(tag >> 5) << 8 | usize::from(r.u8()?)),
                2 => (1 + usize::from(tag >> 2), r.le(2)? as usize),
                _ => (1 + usize::from(tag >> 2), r.le(4)? as usize),
            };
            if off == 0 || off > out.len() {
                return None;
            }
            let from = out.len() - off;
            for j in 0..len {
                let b = out[from + j]; // (a copy may run on into what it's writing: byte by byte)
                out.push(b);
            }
        }
        if out.len() > n {
            return None;
        }
    }
    (out.len() == n).then_some(out)
}

// ---------- LevelDB ----------

const BLOCK: usize = 32768;

/// A log's records (a MANIFEST is one too): each whole, from its pieces. A record cut short (the app was writing it as
/// it was copied) or that fails its check is left out, the rest of its block with it — as LevelDB itself does.
fn log_records(d: &[u8]) -> Vec<Vec<u8>> {
    let (mut out, mut part, mut i) = (Vec::new(), None::<Vec<u8>>, 0);
    while i + 7 <= d.len() {
        let room = BLOCK - i % BLOCK;
        if room < 7 {
            i += room; // (a block's last few bytes: zeroes)
            continue;
        }
        let crc = u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
        let (len, ty) = (usize::from(u16::from_le_bytes([d[i + 4], d[i + 5]])), d[i + 6]);
        if i + 7 + len > d.len() {
            break;
        }
        let body = &d[i + 7..i + 7 + len];
        if ty == 0 || 7 + len > room || unmask(crc) != crc32c(&[&[ty], body]) {
            part = None;
            i += room;
            continue;
        }
        i += 7 + len;
        match ty {
            1 => {
                part = None;
                out.push(body.to_vec());
            }
            2 => part = Some(body.to_vec()),
            3 => {
                if let Some(p) = &mut part {
                    p.extend_from_slice(body);
                }
            }
            4 => {
                if let Some(mut p) = part.take() {
                    p.extend_from_slice(body);
                    out.push(p);
                }
            }
            _ => part = None,
        }
    }
    out
}

fn put(m: &mut Seen, seq: u64, k: &[u8], v: Option<&[u8]>) {
    if m.get(k).is_none_or(|e| e.0 <= seq) {
        m.insert(k.to_vec(), (seq, v.map(<[u8]>::to_vec)));
    }
}

/// A log record: a batch of puts and deletions, numbered on from its sequence number.
fn batch(rec: &[u8], m: &mut Seen) -> Option<()> {
    let mut r = Rd::new(rec);
    let (seq, n) = (r.le(8)?, r.le(4)?);
    for k in 0..n {
        match r.u8()? {
            1 => {
                let (key, v) = (r.slice()?, r.slice()?);
                put(m, seq.wrapping_add(k), key, Some(v));
            }
            0 => put(m, seq.wrapping_add(k), r.slice()?, None),
            _ => return None,
        }
    }
    Some(())
}

fn handle(r: &mut Rd) -> Option<(usize, usize)> {
    Some((r.var()? as usize, r.var()? as usize))
}

/// A table's block, checked, unpacked if Snappy packed it.
fn block(d: &[u8], (at, n): (usize, usize)) -> Option<Vec<u8>> {
    let raw = d.get(at..at.checked_add(n)?)?;
    let tr = d.get(at + n..at + n + 5)?;
    if unmask(u32::from_le_bytes([tr[1], tr[2], tr[3], tr[4]])) != crc32c(&[raw, &tr[..1]]) {
        return None;
    }
    match tr[0] {
        0 => Some(raw.to_vec()),
        1 => snappy(raw),
        _ => None, // (zstd: not Chromium's)
    }
}

/// A block's entries: each key whole (a key keeps only what differs from the one before it), and its value.
fn entries(b: &[u8]) -> Option<Vec<(Vec<u8>, &[u8])>> {
    let n = u32::from_le_bytes(b.get(b.len().checked_sub(4)?..)?.try_into().ok()?) as usize;
    let end = b.len().checked_sub(n.checked_mul(4)?.checked_add(4)?)?;
    let mut r = Rd::new(&b[..end]);
    let (mut key, mut out) = (Vec::new(), Vec::new());
    while r.left() > 0 {
        let (shared, own, vn) = (r.var()? as usize, r.var()? as usize, r.var()? as usize);
        if shared > key.len() {
            return None;
        }
        key.truncate(shared);
        key.extend_from_slice(r.take(own)?);
        out.push((key.clone(), r.take(vn)?));
    }
    Some(out)
}

/// A table: every entry of every block (a key's sequence number and kind at its end).
fn table(d: &[u8], m: &mut Seen) -> Result<(), String> {
    let bad = || "a table that doesn't read".to_string();
    let f = d.get(d.len().checked_sub(48).ok_or_else(bad)?..).ok_or_else(bad)?;
    if f[40..] != 0xdb47_7524_8b80_fb57u64.to_le_bytes() {
        return Err(bad());
    }
    let mut r = Rd::new(f);
    let index = handle(&mut r).and_then(|_| handle(&mut r)).ok_or_else(bad)?;
    let ib = block(d, index).ok_or_else(bad)?;
    for (_, h) in entries(&ib).ok_or_else(bad)? {
        // (a block that doesn't read: the whole is unread — a deletion in it missed would bring back what was gone)
        let b = handle(&mut Rd::new(h)).and_then(|h| block(d, h)).ok_or_else(bad)?;
        for (k, v) in entries(&b).ok_or_else(bad)? {
            if k.len() < 8 {
                return Err(bad());
            }
            let (user, tag) = k.split_at(k.len() - 8);
            let tag = u64::from_le_bytes(tag.try_into().unwrap_or_default());
            match tag & 0xff {
                1 => put(m, tag >> 8, user, Some(v)),
                0 => put(m, tag >> 8, user, None),
                _ => return Err(bad()),
            }
        }
    }
    Ok(())
}

/// The word for "a table the MANIFEST counts isn't there" (the folder changed as it was copied: copied again).
const MISSING: &str = "missing";

/// The live files, as the MANIFEST that CURRENT names has them: the tables, and the log numbers still in use.
fn live(dir: &Path) -> Result<(BTreeSet<u64>, u64, u64), String> {
    let cur = std::fs::read_to_string(dir.join("CURRENT")).map_err(|_| "no CURRENT".to_string())?;
    let name = cur.trim_end();
    if !name.starts_with("MANIFEST-") || name.contains(['/', '\\']) {
        return Err("a CURRENT it doesn't know".into());
    }
    let d = std::fs::read(dir.join(name)).map_err(|_| MISSING.to_string())?;
    let (mut files, mut log, mut prev) = (BTreeSet::new(), 0, 0);
    let bad = || "a MANIFEST it doesn't know".to_string();
    for rec in log_records(&d) {
        let mut r = Rd::new(&rec);
        while r.left() > 0 {
            match r.var().ok_or_else(bad)? {
                1 => {
                    r.slice().ok_or_else(bad)?;
                }
                2 => log = r.var().ok_or_else(bad)?,
                9 => prev = r.var().ok_or_else(bad)?,
                3 | 4 => {
                    r.var().ok_or_else(bad)?;
                }
                5 => {
                    r.var().zip(r.slice()).ok_or_else(bad)?;
                }
                6 => {
                    files.remove(&(r.var().ok_or_else(bad)?, r.var().ok_or_else(bad)?));
                }
                7 => {
                    let f = (r.var().ok_or_else(bad)?, r.var().ok_or_else(bad)?);
                    r.var().zip(r.slice()).zip(r.slice()).ok_or_else(bad)?;
                    files.insert(f);
                }
                _ => return Err(bad()),
            }
        }
    }
    Ok((files.into_iter().map(|f| f.1).collect(), log, prev))
}

/// What a LevelDB folder holds (a copy's): its live tables, then its live logs, the newest of each key kept.
pub fn leveldb(dir: &Path) -> Result<Kv, String> {
    let (tables, log, prev) = live(dir)?;
    let mut m = Seen::new();
    for n in tables {
        let d = std::fs::read(dir.join(format!("{n:06}.ldb"))).or_else(|_| std::fs::read(dir.join(format!("{n:06}.sst")))).map_err(|_| MISSING.to_string())?;
        table(&d, &mut m)?;
    }
    let mut logs: Vec<u64> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".log")?.parse().ok()).filter(|&n| n >= log || n == prev).collect();
    logs.sort_unstable();
    for n in logs {
        for rec in log_records(&std::fs::read(dir.join(format!("{n:06}.log"))).map_err(|e| e.to_string())?) {
            batch(&rec, &mut m); // (a batch that doesn't read: what it held is left out, as LevelDB leaves it)
        }
    }
    Ok(m.into_iter().filter_map(|(k, (_, v))| Some((k, v?))).collect())
}

// ---------- the copy ----------

/// A temporary folder of a read's own, gone again when it is. Kept under `all`, a folder beside this app's saved songs
/// (takeover.rs): on their drive, so a saved song is moved there, never copied across drives — and not in the
/// computer's temporary folder, where a run stopped half-way would leave the current app's storage behind.
pub struct Copy(PathBuf);

/// Those an app closed half-way through left, an hour and more ago: gone (as the app starts, and before each read).
pub fn sweep(all: &Path) {
    for d in std::fs::read_dir(all).into_iter().flatten().flatten() {
        if d.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age.as_secs() > 3600) {
            let _ = std::fs::remove_dir_all(d.path());
        }
    }
    let _ = std::fs::remove_dir(all); // (the folder itself, when nothing's left in it)
}

impl Copy {
    pub fn new(all: &Path) -> std::io::Result<Self> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        sweep(all);
        let d = all.join(format!("{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d)?;
        Ok(Self(d))
    }
    pub fn dir(&self) -> &Path {
        &self.0
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        if let Some(all) = self.0.parent() {
            let _ = std::fs::remove_dir(all); // (and the folder they're kept in, when it's empty now)
        }
    }
}

/// The room left on the drive a folder is on, for this program (None: not known — then nothing's held back).
/// NETHERFLOW_FREE_BYTES stands in for it in the tests.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    if let Some(v) = std::env::var("NETHERFLOW_FREE_BYTES").ok().and_then(|v| v.trim().parse().ok()) {
        return Some(v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        }
        let w: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut avail = 0u64;
        // SAFETY: a NUL-ended wide path, and one place to write to (the two others may be left out)
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(avail)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// A file of the current app's, copied: opened for reading only, while the app may still be writing it.
pub fn copy_file(from: &Path, to: &Path) -> std::io::Result<u64> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 7); // (FILE_SHARE_READ | WRITE | DELETE: its own work goes on)
    let mut f = o.open(from)?;
    std::io::copy(&mut f, &mut std::fs::File::create(to)?)
}

/// A LevelDB folder of the current app's, read from a copy of it in `copy` (under `name`): copied again if the app
/// changed it meanwhile (a table the MANIFEST names gone before it was copied).
pub fn read_copied(from: &Path, copy: &Copy, name: &str) -> Result<Kv, String> {
    let ours = |n: &str| n == "CURRENT" || n.starts_with("MANIFEST-") || [".log", ".ldb", ".sst"].iter().any(|x| n.ends_with(x));
    for _ in 0..3 {
        let to = copy.dir().join(name);
        let _ = std::fs::remove_dir_all(&to);
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(from).map_err(|_| "not there".to_string())?.flatten() {
            let n = e.file_name();
            if n.to_str().is_some_and(ours) && e.file_type().is_ok_and(|t| t.is_file()) {
                // (one gone as it was listed: the app's own tidying — read again if it was still wanted; one that's
                // there but can't be read: never read without it — a value or a deletion of its could be missed)
                match copy_file(&e.path(), &to.join(&n)) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err("it's in use: close the other NetherFlow and try again".into()),
                    _ => {}
                }
            }
        }
        match leveldb(&to) {
            Err(e) if e == MISSING => continue,
            r => return r,
        }
    }
    Err("it kept changing as it was read".into())
}

// ---------- localStorage ----------

// a name or a value as Chromium keeps them: a first byte for how — 1 Latin-1, 0 UTF-16 (little-endian)
fn dom_str(b: &[u8]) -> Option<String> {
    let (&f, s) = b.split_first()?;
    match f {
        1 => Some(s.iter().map(|&c| char::from(c)).collect()),
        0 if s.len() % 2 == 0 => Some(String::from_utf16_lossy(&s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())),
        _ => None,
    }
}

/// One origin's localStorage, out of the profile's (keys "_" + the origin + a 0 byte + the name): its names and values.
pub fn local_storage(kv: &Kv, origin: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (k, v) in kv {
        let Some(rest) = k.strip_prefix(b"_") else { continue }; // (VERSION, META:…: not values)
        let Some(z) = rest.iter().position(|&b| b == 0) else { continue };
        let o = &rest[..z];
        if o != origin.as_bytes() && o.strip_suffix(b"/") != Some(origin.as_bytes()) {
            continue;
        }
        if let (Some(name), Some(val)) = (dom_str(&rest[z + 1..]), dom_str(v)) {
            out.insert(name, val);
        }
    }
    out
}

// ---------- IndexedDB ----------

/// A record's key prefix: its database, object store and index, each in as few bytes as it takes.
pub fn prefix(db: u64, os: u64, ix: u64) -> Vec<u8> {
    let n = |x: u64, most: usize| (1..most).find(|&k| x >> (8 * k) == 0).unwrap_or(most);
    let (a, b, c) = (n(db, 8), n(os, 8), n(ix, 4));
    let mut out = vec![((a - 1) << 5 | (b - 1) << 2 | (c - 1)) as u8];
    for (x, k) in [(db, a), (os, b), (ix, c)] {
        out.extend_from_slice(&x.to_le_bytes()[..k]);
    }
    out
}

fn utf16be(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
}

// a string with its length first (in UTF-16 units)
fn str_len(r: &mut Rd) -> Option<String> {
    let n = r.var()? as usize;
    Some(utf16be(r.take(n.checked_mul(2)?)?))
}

/// The number a JS number is: a whole one as a whole number (so 12 is "12", never "12.0"); NaN and ∞: null, as JSON.
fn num(f: f64) -> Value {
    if f.fract() == 0. && f.abs() < 9_007_199_254_740_992. {
        Value::from(f as i64)
    } else {
        serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
    }
}

// a record's key, as the page gave it (a string, a number, a date's number, an array of them; bytes as numbers)
fn idb_key(r: &mut Rd, depth: u32) -> Option<Value> {
    Some(match r.u8()? {
        0 => Value::Null,
        1 => Value::String(str_len(r)?),
        2 | 3 => num(f64::from_le_bytes(r.take(8)?.try_into().ok()?)),
        4 if depth < 64 => {
            let n = r.var()?;
            Value::Array((0..n).map(|_| idb_key(r, depth + 1)).collect::<Option<_>>()?)
        }
        6 => Value::Array(r.slice()?.iter().map(|&b| Value::from(b)).collect()),
        _ => return None,
    })
}

/// A file a value keeps beside it (a Blob, or a File): its number (its file's name), its kind and size.
#[derive(Clone, Debug, PartialEq)]
pub struct Blob {
    pub n: u64,
    pub mime: String,
    pub size: u64,
}

// a record's files: each a kind (0 Blob, 1 File, 2 a file-system handle — no file here), and what it says
fn externals(b: &[u8]) -> Option<Vec<Blob>> {
    let (mut r, mut out) = (Rd::new(b), Vec::new());
    while r.left() > 0 {
        match r.u8()? {
            k @ (0 | 1) => {
                let (n, mime) = (r.var()?, str_len(&mut r)?);
                let size = if k == 1 { str_len(&mut r).map(|_| 0)? } else { r.var()? };
                out.push(Blob { n, mime, size });
            }
            2 => {
                r.slice()?;
                out.push(Blob { n: 0, mime: String::new(), size: 0 });
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Where a Blob's file is, in the database's folder beside the LevelDB (the .blob one): <database>/<its number's second
/// byte>/<its number>, in hex.
pub fn blob_path(blobs: &Path, db: u64, n: u64) -> PathBuf {
    blobs.join(format!("{db:x}")).join(format!("{:02x}", (n >> 8) & 0xff)).join(format!("{n:x}"))
}

/// A record: its key, its value's bytes (as Blink wrote them), the files its value keeps beside it.
pub struct Record {
    pub key: Value,
    pub bits: Vec<u8>,
    pub blobs: Vec<Blob>,
}

/// An origin's IndexedDB (all its databases, in the one LevelDB).
pub struct Idb(pub Kv);

impl Idb {
    /// A database's id, by its name.
    pub fn db(&self, name: &str) -> Option<u64> {
        let at = [0, 0, 0, 0, 201u8];
        self.0.range(at.to_vec()..).take_while(|(k, _)| k.starts_with(&at)).find_map(|(k, v)| {
            let mut r = Rd::new(&k[5..]);
            str_len(&mut r)?; // (the origin's own name for itself)
            (str_len(&mut r)? == name && r.left() == 0).then(|| Rd::new(v).le(v.len().min(8)))?
        })
    }

    /// An object store's id in a database, by its name.
    pub fn store(&self, db: u64, name: &str) -> Option<u64> {
        let mut at = prefix(db, 0, 0);
        at.push(50);
        self.0.range(at.clone()..).take_while(|(k, _)| k.starts_with(&at)).find_map(|(k, v)| {
            let mut r = Rd::new(&k[at.len()..]);
            let os = r.var()?;
            (r.u8()? == 0 && r.left() == 0 && v.len() % 2 == 0 && utf16be(v) == name).then_some(os)
        })
    }

    /// Every record of an object store.
    pub fn records(&self, db: u64, os: u64) -> Vec<Record> {
        let at = prefix(db, os, 1);
        let mut out = Vec::new();
        for (k, v) in self.0.range(at.clone()..).take_while(|(k, _)| k.starts_with(&at)) {
            let enc = &k[at.len()..];
            let Some(key) = idb_key(&mut Rd::new(enc), 0) else { continue };
            let mut r = Rd::new(v);
            if r.var().is_none() {
                continue; // (no version first: not a record)
            }
            let blobs = self.0.get(&[prefix(db, os, 3), enc.to_vec()].concat()).and_then(|b| externals(b)).unwrap_or_default();
            out.push(Record { key, bits: r.rest().to_vec(), blobs });
        }
        out
    }
}

// ---------- values ----------

/// A record's value: unwrapped where Blink wrapped it — kept in a file beside it (`file(i)`: the bytes of the record's
/// i-th file), or packed with Snappy —, then read.
pub fn value(bits: &[u8], file: &dyn Fn(usize) -> Option<Vec<u8>>) -> Result<Value, String> {
    let mut b = bits.to_vec();
    for _ in 0..4 {
        match b.get(..3) {
            Some([0xff, 0x11, 0x01]) => {
                let mut r = Rd::new(&b[3..]);
                let i = r.var().and_then(|_| r.var()).ok_or("a wrapped value it doesn't read")?;
                b = file(i as usize).ok_or("a value kept in a file that isn't there")?;
            }
            Some([0xff, 0x11, 0x02]) => b = snappy(&b[3..]).ok_or("a packed value that doesn't unpack")?,
            _ => break,
        }
    }
    ssv(&b)
}

/// A value as Blink serialized it: its envelope (its version; from 21 on, where its trailer is), V8's own version, the
/// value.
pub fn ssv(b: &[u8]) -> Result<Value, String> {
    let mut r = Rd::new(b);
    if r.peek() == Some(0xff) {
        r.u8();
        let v = r.var().ok_or(BAD)?;
        if v >= 16 && r.peek() == Some(0xfe) {
            r.take(13).ok_or(BAD)?;
        }
        if v >= 16 && r.peek() == Some(0xff) {
            r.u8();
            r.var().ok_or(BAD)?;
        }
    }
    let mut d = De { r, ids: Vec::new() };
    Ok(d.val(0)?.unwrap_or(Value::Null))
}

const BAD: &str = "a value it doesn't read";

/// A Blob or a File in a value: which of the record's files it is ({ "\u{1}blob": i }).
pub const BLOB: &str = "\u{1}blob";

// V8's ValueSerializer, read: each object (array, date, …) numbered as it begins, for a reference to it later
struct De<'a> {
    r: Rd<'a>,
    ids: Vec<Value>,
}

impl<'a> De<'a> {
    fn tag(&mut self) -> Result<u8, &'static str> {
        loop {
            match self.r.u8() {
                Some(0) => continue, // (padding, before a two-byte string)
                Some(t) => return Ok(t),
                None => return Err(BAD),
            }
        }
    }
    fn peek(&mut self) -> Result<u8, &'static str> {
        while self.r.peek() == Some(0) {
            self.r.u8();
        }
        self.r.peek().ok_or(BAD)
    }
    fn var(&mut self) -> Result<u64, &'static str> {
        self.r.var().ok_or(BAD)
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], &'static str> {
        self.r.take(n).ok_or(BAD)
    }
    fn f64(&mut self) -> Result<f64, &'static str> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().map_err(|_| BAD)?))
    }
    fn begin(&mut self) -> usize {
        self.ids.push(Value::Null);
        self.ids.len() - 1
    }
    fn done(&mut self, id: usize, v: Value) -> Value {
        self.ids[id] = v.clone();
        v
    }
    fn string(&mut self, t: u8) -> Result<String, &'static str> {
        let n = self.var()? as usize;
        let b = self.take(n)?;
        Ok(match t {
            b'"' => b.iter().map(|&c| char::from(c)).collect(),
            b'S' => String::from_utf8_lossy(b).into_owned(),
            b'c' if n % 2 == 0 => String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
            _ => return Err(BAD),
        })
    }
    // an object's properties, up to `end` (undefined ones left out, as JSON leaves them)
    fn props(&mut self, end: u8, depth: u32) -> Result<Map<String, Value>, &'static str> {
        let mut m = Map::new();
        while self.peek()? != end {
            let k = match self.val(depth + 1)? {
                Some(Value::String(s)) => s,
                Some(Value::Number(n)) => n.to_string(),
                _ => return Err(BAD),
            };
            if let Some(v) = self.val(depth + 1)? {
                m.insert(k, v);
            }
        }
        self.r.u8();
        Ok(m)
    }
    // a value (None: undefined, or an array's hole)
    fn val(&mut self, depth: u32) -> Result<Option<Value>, &'static str> {
        if depth > 256 {
            return Err("a value too deep");
        }
        let t = self.tag()?;
        Ok(Some(match t {
            b'_' | b'-' => return Ok(None),
            b'?' => {
                self.var()?; // (a count to check: the value follows — as one level deeper, so a run of them ends)
                return self.val(depth + 1);
            }
            b'0' => Value::Null,
            b'T' => Value::Bool(true),
            b'F' => Value::Bool(false),
            b'I' => {
                let z = self.var()?;
                Value::from((z >> 1) as i64 ^ -((z & 1) as i64))
            }
            b'U' => Value::from(self.var()?),
            b'N' => num(self.f64()?),
            b'Z' => {
                let n = self.var()? >> 1;
                self.take(n as usize)?;
                Value::Null // (a BigInt: none of the page's)
            }
            b'"' | b'S' | b'c' => Value::String(self.string(t)?),
            b'^' => {
                let i = self.var()? as usize;
                self.ids.get(i).cloned().ok_or(BAD)?
            }
            b'o' => {
                let id = self.begin();
                let m = self.props(b'{', depth)?;
                self.var()?;
                self.done(id, Value::Object(m))
            }
            b'A' => {
                let id = self.begin();
                let n = self.var()? as usize;
                let mut a = Vec::with_capacity(n.min(1 << 16));
                for _ in 0..n {
                    a.push(self.val(depth + 1)?.unwrap_or(Value::Null));
                }
                self.props(b'$', depth)?; // (an array's own named properties: not in JSON)
                self.var()?;
                self.var()?;
                self.done(id, Value::Array(a))
            }
            b'a' => {
                let id = self.begin();
                let n = self.var()? as usize;
                if n > 1 << 16 {
                    return Err(BAD); // (the page never writes a sparse array: one this long is bad data, not memory to fill)
                }
                let m = self.props(b'@', depth)?;
                self.var()?;
                self.var()?;
                let mut a = vec![Value::Null; n];
                for (k, v) in m {
                    if let Some(x) = k.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                        *x = v;
                    }
                }
                self.done(id, Value::Array(a))
            }
            b'D' | b'n' => {
                let id = self.begin();
                let v = num(self.f64()?); // (a date: its time, in ms)
                self.done(id, v)
            }
            b'y' | b'x' => {
                let id = self.begin();
                self.done(id, Value::Bool(t == b'y'))
            }
            b'z' => {
                let id = self.begin();
                let n = self.var()? >> 1;
                self.take(n as usize)?;
                self.done(id, Value::Null)
            }
            b's' => {
                let id = self.begin();
                let t = self.tag()?;
                let s = Value::String(self.string(t)?);
                self.done(id, s)
            }
            b'R' => {
                let id = self.begin();
                let t = self.tag()?;
                self.string(t)?;
                self.var()?;
                self.done(id, Value::Null)
            }
            b';' => {
                let id = self.begin();
                let mut m = Map::new();
                while self.peek()? != b':' {
                    let k = self.val(depth + 1)?.unwrap_or(Value::Null);
                    let v = self.val(depth + 1)?.unwrap_or(Value::Null);
                    m.insert(k.as_str().map_or_else(|| k.to_string(), str::to_string), v);
                }
                self.r.u8();
                self.var()?;
                self.done(id, Value::Object(m))
            }
            b'\'' => {
                let id = self.begin();
                let mut a = Vec::new();
                while self.peek()? != b',' {
                    a.push(self.val(depth + 1)?.unwrap_or(Value::Null));
                }
                self.r.u8();
                self.var()?;
                self.done(id, Value::Array(a))
            }
            b'B' | b'~' => {
                let id = self.begin();
                let n = self.var()?;
                if t == b'~' {
                    self.var()?;
                }
                self.take(n as usize)?;
                self.done(id, Value::Null);
                if self.r.peek() == Some(b'V') {
                    // (a view of it: its kind, where it starts, its length, its flags)
                    self.r.u8();
                    let id = self.begin();
                    self.take(1)?;
                    self.var()?;
                    self.var()?;
                    self.var()?;
                    self.done(id, Value::Null);
                }
                Value::Null
            }
            b'r' => {
                let id = self.begin();
                loop {
                    match self.tag()? {
                        b'.' => break,
                        b'm' | b's' => {
                            let t = self.tag()?;
                            self.string(t)?;
                        }
                        b'c' => {
                            self.val(depth + 1)?;
                        }
                        b'E' | b'R' | b'F' | b'S' | b'T' | b'U' => {}
                        _ => return Err(BAD),
                    }
                }
                self.done(id, Value::Null)
            }
            b'\\' => {
                // a host object, Blink's: a Blob or a File, by which of the record's files it is
                let id = self.begin();
                let v = match self.take(1)?[0] {
                    b'i' | b'e' => serde_json::json!({ BLOB: self.var()? }),
                    b'b' => {
                        for _ in 0..2 {
                            let n = self.var()? as usize;
                            self.take(n)?;
                        }
                        self.var()?;
                        serde_json::json!({ BLOB: Value::Null }) // (one not among the record's files: none here)
                    }
                    _ => return Err(BAD),
                };
                self.done(id, v)
            }
            _ => return Err(BAD),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }
    fn var(mut n: u64, out: &mut Vec<u8>) {
        while n >= 0x80 {
            out.push(n as u8 | 0x80);
            n >>= 7;
        }
        out.push(n as u8);
    }
    fn mask(c: u32) -> u32 {
        c.rotate_right(15).wrapping_add(0xa282_ead8)
    }

    // ---- a small LevelDB writer of the tests' own: a log, a table, a MANIFEST ----
    fn log(records: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        for rec in records {
            let (mut left, mut first) = (&rec[..], true);
            loop {
                let room = BLOCK - out.len() % BLOCK;
                if room < 7 {
                    out.resize(out.len() + room, 0);
                    continue;
                }
                let n = left.len().min(room - 7);
                let last = n == left.len();
                let ty: u8 = match (first, last) {
                    (true, true) => 1,
                    (true, false) => 2,
                    (false, false) => 3,
                    (false, true) => 4,
                };
                out.extend_from_slice(&mask(crc32c(&[&[ty], &left[..n]])).to_le_bytes());
                out.extend_from_slice(&(n as u16).to_le_bytes());
                out.push(ty);
                out.extend_from_slice(&left[..n]);
                left = &left[n..];
                first = false;
                if last {
                    break;
                }
            }
        }
        out
    }
    fn write_batch(seq: u64, ops: &[(&[u8], Option<&[u8]>)]) -> Vec<u8> {
        let mut b = seq.to_le_bytes().to_vec();
        b.extend_from_slice(&(ops.len() as u32).to_le_bytes());
        for (k, v) in ops {
            b.push(u8::from(v.is_some()));
            var(k.len() as u64, &mut b);
            b.extend_from_slice(k);
            if let Some(v) = v {
                var(v.len() as u64, &mut b);
                b.extend_from_slice(v);
            }
        }
        b
    }
    fn ikey(k: &[u8], seq: u64, put: bool) -> Vec<u8> {
        [k, &(seq << 8 | u64::from(put)).to_le_bytes()].concat()
    }
    // a block's entries, each key keeping only what differs from the last (a restart every 2)
    fn block_bytes(e: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let (mut out, mut restarts, mut last) = (Vec::new(), Vec::new(), Vec::<u8>::new());
        for (i, (k, v)) in e.iter().enumerate() {
            let shared = if i % 2 == 0 { 0 } else { k.iter().zip(&last).take_while(|(a, b)| a == b).count() };
            if i % 2 == 0 {
                restarts.push(out.len() as u32);
            }
            var(shared as u64, &mut out);
            var((k.len() - shared) as u64, &mut out);
            var(v.len() as u64, &mut out);
            out.extend_from_slice(&k[shared..]);
            out.extend_from_slice(v);
            last = k.clone();
        }
        for r in &restarts {
            out.extend_from_slice(&r.to_le_bytes());
        }
        out.extend_from_slice(&(restarts.len() as u32).to_le_bytes());
        out
    }
    // Snappy, the plainest way that still packs: a literal, then copies of what's just been written
    fn pack(d: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        var(d.len() as u64, &mut out);
        let lit = d.len().min(8);
        out.push(((lit - 1) as u8) << 2);
        out.extend_from_slice(&d[..lit]);
        let mut i = lit;
        while i < d.len() {
            // the longest run from 1 to 8 bytes back, a copy of 1–64 bytes with a two-byte place (tag 2)
            let (off, n) = (1..=lit.min(i)).map(|o| (o, (0..64.min(d.len() - i)).take_while(|&j| d[i + j] == d[i + j - o]).count())).max_by_key(|x| x.1).unwrap();
            if n == 0 {
                out.push(0);
                out.push(d[i]);
                i += 1;
                continue;
            }
            out.push(((n - 1) as u8) << 2 | 2);
            out.extend_from_slice(&(off as u16).to_le_bytes());
            i += n;
        }
        out
    }
    fn table_bytes(blocks: &[Vec<(Vec<u8>, Vec<u8>)>], packed: &[bool]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut index = Vec::new();
        let mut add = |out: &mut Vec<u8>, raw: Vec<u8>, snap: bool| {
            let (body, ty) = if snap { (pack(&raw), 1u8) } else { (raw, 0) };
            let h = (out.len(), body.len());
            out.extend_from_slice(&body);
            out.push(ty);
            out.extend_from_slice(&mask(crc32c(&[&body, &[ty]])).to_le_bytes());
            h
        };
        for (b, &snap) in blocks.iter().zip(packed) {
            let h = add(&mut out, block_bytes(b), snap);
            let mut hv = Vec::new();
            var(h.0 as u64, &mut hv);
            var(h.1 as u64, &mut hv);
            index.push((b.last().unwrap().0.clone(), hv));
        }
        let meta = add(&mut out, block_bytes(&[]), false);
        let ix = add(&mut out, block_bytes(&index), false);
        let mut f = Vec::new();
        for x in [meta.0, meta.1, ix.0, ix.1] {
            var(x as u64, &mut f);
        }
        f.resize(40, 0);
        f.extend_from_slice(&0xdb47_7524_8b80_fb57u64.to_le_bytes());
        out.extend_from_slice(&f);
        out
    }
    fn manifest(log_no: u64, tables: &[u64], gone: &[u64]) -> Vec<u8> {
        let mut e = Vec::new();
        e.push(1);
        var(26, &mut e);
        e.extend_from_slice(b"leveldb.BytewiseComparator");
        for (tag, x) in [(2u64, log_no), (3, 99), (4, 1000)] {
            var(tag, &mut e);
            var(x, &mut e);
        }
        for &n in tables.iter().chain(gone) {
            e.push(7);
            var(0, &mut e);
            var(n, &mut e);
            var(100, &mut e);
            for k in [b"a".as_slice(), b"z"] {
                var(k.len() as u64 + 8, &mut e);
                e.extend_from_slice(&ikey(k, 1, true));
            }
        }
        let mut gone_edit = Vec::new();
        for &n in gone {
            gone_edit.push(6);
            var(0, &mut gone_edit);
            var(n, &mut gone_edit);
        }
        log(&[e, gone_edit])
    }
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("netherflow-chromium-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn checks_and_packing_as_leveldb_and_snappy_have_them() {
        assert_eq!(crc32c(&[b"123456789"]), 0xE306_9283, "CRC-32C's own check value");
        assert_eq!(crc32c(&[b"1234", b"56789"]), 0xE306_9283, "read in parts, the same");
        assert_eq!(unmask(mask(0xdead_beef)), 0xdead_beef);
        // a literal, a 1-byte-place copy that runs on into itself, a 2-byte-place copy, a long literal's length
        assert_eq!(snappy(&[9, 0x04, b'a', b'b', 0x0d, 0x02]).unwrap(), b"ababababa", "tag 1: 4+3 bytes, 2 back");
        let long: Vec<u8> = (0..100u8).collect();
        let mut s = vec![200, 1, 0xf0, 99];
        s.extend_from_slice(&long);
        s.extend_from_slice(&[0xfe, 100, 0, 0x8e, 100, 0]);
        let out = snappy(&s).unwrap();
        assert_eq!(&out[..100], &long[..]);
        assert_eq!(&out[100..], &long[..], "two copies 100 back, 64 and 36 long");
        assert_eq!(snappy(&pack(b"la la la la la la land")).unwrap(), b"la la la la la la land", "the tests' own packer agrees");
        assert!(snappy(&[5, 0x09, 7]).is_none(), "a copy from before the start isn't sound");
        assert!(snappy(&[9, 0x04, b'a', b'b']).is_none(), "short of its length isn't either");
    }

    #[test]
    fn a_leveldb_folder_newest_wins_deletions_honoured() {
        let d = folder("ldb");
        // table 5 (live): a, b, c, d — the second block Snappy-packed; table 4: gone (the MANIFEST took it out),
        // holding a newer-numbered value that must not come back
        let t5 = table_bytes(
            &[
                vec![(ikey(b"apple", 3, true), b"old apple".to_vec()), (ikey(b"banana", 4, true), b"banana!".to_vec())],
                vec![(ikey(b"cherry", 5, true), b"cherry cherry cherry cherry".to_vec()), (ikey(b"damson", 1, false), Vec::new()), (ikey(b"damson", 0, true), b"never".to_vec())],
            ],
            &[false, true],
        );
        std::fs::write(d.join("000005.ldb"), &t5).unwrap();
        std::fs::write(d.join("000004.ldb"), table_bytes(&[vec![(ikey(b"zombie", 900, true), b"back".to_vec())]], &[false])).unwrap();
        // the live log (7): a newer apple, banana deleted, a value long enough to be cut across blocks; log 3: old
        let big = vec![b'x'; 70_000];
        let recs = vec![write_batch(10, &[(b"apple", Some(b"new apple")), (b"banana", None)]), write_batch(12, &[(b"big", Some(&big))])];
        let mut lg = log(&recs);
        lg.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 9, 0, 1, 1, 2]); // (a torn record at its end: left out)
        std::fs::write(d.join("000007.log"), lg).unwrap();
        std::fs::write(d.join("000003.log"), log(&[write_batch(900, &[(b"ghost", Some(b"boo"))])])).unwrap();
        std::fs::write(d.join("MANIFEST-000002"), manifest(7, &[5], &[4])).unwrap();
        std::fs::write(d.join("CURRENT"), "MANIFEST-000002\n").unwrap();
        let kv = leveldb(&d).unwrap();
        let get = |k: &[u8]| kv.get(k).map(|v| String::from_utf8_lossy(v).into_owned());
        assert_eq!(get(b"apple").as_deref(), Some("new apple"), "the log's newer value wins over the table's");
        assert_eq!(get(b"banana"), None, "deleted in the log: gone");
        assert_eq!(get(b"cherry").as_deref(), Some("cherry cherry cherry cherry"), "out of a Snappy-packed block");
        assert_eq!(get(b"damson"), None, "a deletion in the table itself, newer than its value");
        assert_eq!(kv.get(b"big".as_slice()).map(Vec::len), Some(70_000), "a record cut across blocks, whole again");
        assert_eq!(get(b"zombie"), None, "a table the MANIFEST no longer counts isn't read");
        assert_eq!(get(b"ghost"), None, "nor a log older than its log number");
        // a table it names that isn't there: said so (the folder is copied again)
        std::fs::remove_file(d.join("000005.ldb")).unwrap();
        assert_eq!(leveldb(&d).unwrap_err(), MISSING);
        // copied while being written: read from the copy, and the same
        std::fs::write(d.join("000005.ldb"), &t5).unwrap();
        std::fs::write(d.join("LOCK"), "").unwrap();
        let c = Copy::new(&std::env::temp_dir().join("netherflow-native-takeover-test")).unwrap();
        assert_eq!(read_copied(&d, &c, "x").unwrap(), kv);
        assert!(!c.dir().join("x").join("LOCK").exists(), "the app's lock isn't copied");
        let in_copy = c.dir().to_path_buf();
        drop(c);
        assert!(!in_copy.exists(), "the copy's folder goes with it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn local_storage_one_origins_names_and_values() {
        let mut kv = Kv::new();
        let k = |origin: &str, name: &[u8]| [b"_".as_slice(), origin.as_bytes(), &[0], name].concat();
        kv.insert(b"VERSION".to_vec(), b"1".to_vec());
        kv.insert(b"META:http://localhost:41739".to_vec(), vec![8, 1]);
        kv.insert(k("http://localhost:41739", b"\x01netherflow.vol"), b"\x010.6".to_vec());
        let utf16: Vec<u8> = std::iter::once(0).chain("Sâm ✨".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        kv.insert(k("http://localhost:41739", b"\x01netherflow.tgname"), utf16);
        kv.insert(k("http://localhost:41739/", b"\x01netherflow.view"), b"\x01Cover".to_vec());
        kv.insert(k("http://127.0.0.1:5555", b"\x01netherflow.vol"), b"\x010.1".to_vec());
        let ls = local_storage(&kv, "http://localhost:41739");
        assert_eq!(ls.len(), 3, "{ls:?}");
        assert_eq!(ls["netherflow.vol"], "0.6", "another origin's value doesn't count");
        assert_eq!(ls["netherflow.tgname"], "Sâm ✨", "a value kept as UTF-16");
        assert_eq!(ls["netherflow.view"], "Cover", "an origin written with its slash");
    }

    // V8's own bytes, from node 24 (V8 13.6, its format 15): v8.serialize(value).toString('hex')
    const V8_OBJECT: &str = "ff0f6f490e22066e756d6b65792201732205706c61696e220175631228092f093e0920001709400924092000282722016e495422036e6567490d22036269674e000000000000f0412201664e0000000000000c4022017454220266324622017a30220275325f22016444000080129f227a4222016141034902220374776f410149062400012400032205686f6c65736103490049024904490640020322036f6e656f2207747261636b49644994f98ade0a2209747261636b4e616d65220d4372797374616c20436c6561727b02220374776f5e0522067370617273656106490a2201784001062201e922094c6174696e2d3120e97b12";

    #[test]
    fn values_as_v8_and_blink_write_them() {
        let want = json!({ "7": "numkey", "s": "plain", "u": "नया गीत ✨", "n": 42, "neg": -7, "big": 4294967296u64, "f": 3.5, "t": true, "f2": false, "z": null,
            "d": 1796000000000u64, "a": [1, "two", [3]], "holes": [1, null, 3], "one": { "trackId": 1440833098, "trackName": "Crystal Clear" }, "two": { "trackId": 1440833098, "trackName": "Crystal Clear" },
            "sparse": [null, null, null, null, null, "x"], "é": "Latin-1 é" });
        assert_eq!(ssv(&hex(V8_OBJECT)).unwrap(), want, "undefined left out, a reference read as what it refers to");
        assert_eq!(ssv(&hex("ff0f220c7b226c696b6564223a5b5d7d")).unwrap(), json!("{\"liked\":[]}"));
        assert_eq!(ssv(&hex("ff0f6312dc006e00ef006300f8006400e90020002827")).unwrap(), json!("Ünïcødé ✨"), "a two-byte string");
        // Blink's envelope round it: version 21 with its trailer's place, and an older one without
        let blink21 = [hex("ff15fe000000000000000000000000"), hex("ff0f220c7b226c696b6564223a5b5d7d")].concat();
        assert_eq!(ssv(&blink21).unwrap(), json!("{\"liked\":[]}"));
        assert_eq!(ssv(&[hex("ff14"), hex("ff0f0049")].concat().into_iter().chain([0x54]).collect::<Vec<_>>()).unwrap(), json!(42), "padding skipped");
        // a Blob and a File, by which of the record's files they are
        assert_eq!(ssv(&hex("ff15ff0f6f2205617564696f5c690122056f746865725c65007b02")).unwrap(), json!({ "audio": { BLOB: 1 }, "other": { BLOB: 0 } }));
        assert!(ssv(&hex("ff0f6f2201")).is_err(), "cut short: said, not guessed");
    }

    #[test]
    fn a_value_kept_in_a_file_or_packed() {
        let inner = [hex("ff15fe000000000000000000000000"), hex("ff0f220c7b226c696b6564223a5b5d7d")].concat();
        // the record's value: its version (3), then Blink's "kept in a file": its size and which of the files
        let wrapped = [vec![3, 0xff, 0x11, 0x01], { let mut v = Vec::new(); var(inner.len() as u64, &mut v); v.push(1); v }].concat();
        let files = [b"not this one".to_vec(), [vec![0xff, 0x11, 0x02], pack(&inner)].concat()];
        let got = value(&wrapped[1..], &|i| files.get(i).cloned()).unwrap();
        assert_eq!(got, json!("{\"liked\":[]}"), "out of its file, and unpacked there");
        assert!(value(&wrapped[1..], &|_| None).unwrap_err().contains("isn't there"));
        assert_eq!(value(&[vec![0xff, 0x11, 0x02], pack(&inner)].concat(), &|_| None).unwrap(), json!("{\"liked\":[]}"), "packed, in place");
    }

    #[test]
    fn indexeddb_its_databases_stores_and_records() {
        assert_eq!(prefix(0, 0, 0), [0, 0, 0, 0]);
        assert_eq!(prefix(1, 1, 1), [0, 1, 1, 1]);
        assert_eq!(prefix(300, 2, 3), [0b001_000_00, 0x2c, 1, 2, 3], "a database id of two bytes");
        let s16 = |s: &str| -> Vec<u8> {
            let u: Vec<u16> = s.encode_utf16().collect();
            let mut v = Vec::new();
            var(u.len() as u64, &mut v);
            v.extend(u.iter().flat_map(|c| c.to_be_bytes()));
            v
        };
        let mut kv = Kv::new();
        for (name, id) in [("netherflow-library", 1u8), ("netherflow", 2)] {
            kv.insert([vec![0, 0, 0, 0, 201], s16("http_localhost_41739"), s16(name)].concat(), vec![id]);
        }
        let os_name = |db: u64, os: u8, name: &str| ([prefix(db, 0, 0), vec![50, os, 0]].concat(), name.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>());
        for (k, v) in [os_name(1, 1, "kv"), os_name(2, 1, "offline"), os_name(2, 2, "other")] {
            kv.insert(k, v);
        }
        // records: a string key, a number key (with two files beside it), an array key
        let skey = [vec![1], s16("netherflow.library")].concat();
        let nkey = [vec![3], 1440833098f64.to_le_bytes().to_vec()].concat();
        let akey = [vec![4, 2, 3], 1f64.to_le_bytes().to_vec(), vec![1], s16("x")].concat();
        kv.insert([prefix(1, 1, 1), skey.clone()].concat(), [vec![1], hex("ff0f220c7b226c696b6564223a5b5d7d")].concat());
        kv.insert([prefix(2, 1, 1), nkey.clone()].concat(), [vec![2], hex("ff0f6f2205617564696f5c690022056f746865725c69017b02")].concat());
        kv.insert([prefix(2, 1, 1), akey].concat(), vec![1, 0xff, 0x0f, b'0']);
        let mut ext = vec![0, 7];
        ext.extend(s16("audio/webm"));
        var(123456, &mut ext);
        ext.push(1);
        ext.push(0x81);
        ext.push(0x02);
        ext.extend(s16("image/jpeg"));
        ext.extend(s16("cover.jpg"));
        kv.insert([prefix(2, 1, 3), nkey].concat(), ext);
        let idb = Idb(kv);
        assert_eq!((idb.db("netherflow-library"), idb.db("netherflow"), idb.db("netherflow-pictures")), (Some(1), Some(2), None));
        assert_eq!((idb.store(1, "kv"), idb.store(2, "offline"), idb.store(2, "other"), idb.store(1, "offline")), (Some(1), Some(1), Some(2), None));
        let lib = idb.records(1, 1);
        assert_eq!((lib.len(), &lib[0].key), (1, &json!("netherflow.library")));
        assert_eq!(value(&lib[0].bits, &|_| None).unwrap(), json!("{\"liked\":[]}"));
        let off = idb.records(2, 1);
        assert_eq!(off.iter().map(|r| r.key.clone()).collect::<Vec<_>>(), [json!(1440833098), json!([1, "x"])]);
        assert_eq!(off[0].blobs, [Blob { n: 7, mime: "audio/webm".into(), size: 123456 }, Blob { n: 257, mime: "image/jpeg".into(), size: 0 }]);
        assert_eq!(value(&off[0].bits, &|_| None).unwrap(), json!({ "audio": { BLOB: 0 }, "other": { BLOB: 1 } }));
        assert_eq!(blob_path(Path::new("b"), 2, 257), Path::new("b").join("2").join("01").join("101"), "its file's place, in hex");
    }
}
