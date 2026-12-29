// NetherFlow's own installer and its uninstaller: the app itself, in a small window of its own.
//
// NetherFlow-Setup.exe is NetherFlow.exe with profile.txt (when carried) and a footer after it (tools/make_setup.py):
// finding that footer at its own end, the program opens the installer, not the player. Installed, NetherFlow.exe
// --uninstall opens the same window to take it off again.
//
// Everything goes per user, no admin: the program in %LOCALAPPDATA%\Programs\NetherFlow, a Start menu shortcut
// (a Desktop one when ticked) and an entry in Apps & features, each called just NetherFlow (the user's word, 25 Dec).
// The older NetherFlow (1.6.5 and before, the Electron app) has those same names, and its uninstaller deletes whatever
// bears them: so an older one installed for this user is taken off first, by its own quiet uninstaller, as an update
// replaces what it updates (the user's choice, 25 Dec; its settings and library stay on the PC, for Settings › Your
// other NetherFlow). A folder holding another program's files is never written into, and a shortcut is only ever
// taken away when it leads to this program. The key keeps its first name (NetherFlow-Native: never shown; earlier
// installs are found by it), and so does the settings folder (%LOCALAPPDATA%\NetherFlow-Native, which the legal page
// names); a test build's install in Programs\NetherFlow-Native moves to the new folder at its next Setup, its
// "NetherFlow Native" shortcuts taken away.
//
// Tests (never the real PC's): --install-root <dir> (or NETHERFLOW_INSTALL_ROOT) puts every folder under it, and
// NETHERFLOW_FAKE_REG=<file> turns each registry write and delete into a line in that file.
use eframe::egui::{self, pos2, vec2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const MARK: &[u8; 16] = b"NetherFlowSetup1";
pub const FOOT: usize = 48; // (the program's length, profile.txt's, the version (16 bytes), the mark)
pub const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\NetherFlow-Native";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const LINK: &str = r"Software\Classes\netherflow";
pub const LNK: &str = "NetherFlow.lnk";
/// The program's folder, under Programs; and a test build's names (before 25 Dec), taken away at its next Setup.
const DIR: &str = "NetherFlow";
const OLD_DIR: &str = "NetherFlow-Native";
const OLD_LNK: &str = "NetherFlow Native.lnk";
/// The files of ours a program folder holds (the updater's and an unfinished install's among them).
const OURS: [&str; 5] = ["NetherFlow.exe", "profile.txt", "NetherFlow.exe.new", "NetherFlow.exe.old", "NetherFlow.exe.part"];

#[derive(Debug, Clone, PartialEq)]
pub struct Footer {
    pub exe: u64,
    pub prof: u64,
    pub version: String,
}

/// The footer's bytes (as make_setup.py writes them).
#[cfg(test)]
pub fn footer_bytes(exe: u64, prof: u64, version: &str) -> Vec<u8> {
    let mut v = [exe.to_le_bytes(), prof.to_le_bytes()].concat();
    let mut ver = [0u8; 16];
    let b = &version.as_bytes()[..version.len().min(16)];
    ver[..b.len()].copy_from_slice(b);
    v.extend_from_slice(&ver);
    v.extend_from_slice(MARK);
    v
}

/// The footer at the end of a file `total` bytes long whose last bytes are `tail`: None without one, or when its lengths
/// don't add up to the file's (a damaged or cut download).
pub fn read_footer(tail: &[u8], total: u64) -> Option<Footer> {
    let t = tail.get(tail.len().checked_sub(FOOT)?..)?;
    if &t[32..] != MARK {
        return None;
    }
    let exe = u64::from_le_bytes(t[..8].try_into().ok()?);
    let prof = u64::from_le_bytes(t[8..16].try_into().ok()?);
    let version = String::from_utf8_lossy(&t[16..32]).trim_end_matches('\0').to_string();
    (exe > 0 && prof <= 4096 && exe.checked_add(prof)?.checked_add(FOOT as u64)? == total).then_some(Footer { exe, prof, version })
}

/// This program's own footer: it's a setup.
pub fn own() -> Option<(PathBuf, Footer)> {
    let me = std::env::current_exe().ok()?;
    let mut f = std::fs::File::open(&me).ok()?;
    let total = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(total.checked_sub(FOOT as u64)?)).ok()?;
    let mut tail = [0u8; FOOT];
    f.read_exact(&mut tail).ok()?;
    read_footer(&tail, total).map(|ft| (me, ft))
}

/// Where things go: the program's folder, the Start menu's, the Desktop, the settings folder's default.
#[derive(Debug, Clone)]
pub struct Places {
    pub folder: PathBuf,
    pub start: PathBuf,
    pub desktop: PathBuf,
    pub data: PathBuf,
}

fn root_asked() -> Option<PathBuf> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--install-root").and_then(|i| a.get(i + 1)).map(PathBuf::from).or_else(|| std::env::var_os("NETHERFLOW_INSTALL_ROOT").map(PathBuf::from))
}

/// The tests' folder. Either switch brings the other: a fake registry alone puts the folders beside its file.
fn test_root() -> Option<PathBuf> {
    root_asked().or_else(|| std::env::var_os("NETHERFLOW_FAKE_REG").map(PathBuf::from).and_then(|f| f.parent().map(Path::to_path_buf)))
}

pub fn places(root: Option<&Path>) -> Places {
    if let Some(r) = root {
        return Places { folder: r.join("Programs").join(DIR), start: r.join("Start Menu"), desktop: r.join("Desktop"), data: r.join("Data") };
    }
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
    let local = env("LOCALAPPDATA");
    Places {
        folder: local.join("Programs").join(DIR),
        start: env("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs"),
        desktop: desktop().unwrap_or_else(|| env("USERPROFILE").join("Desktop")),
        data: local.join("NetherFlow-Native"),
    }
}

fn desktop() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    let p = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) }.ok()?;
    let s = unsafe { p.to_string() }.ok();
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)) };
    s.map(PathBuf::from)
}

// ---------- the registry (HKEY_CURRENT_USER only), or the tests' file of lines ----------
pub enum V {
    S(String),
    D(u32),
}

fn fake() -> Option<PathBuf> {
    std::env::var_os("NETHERFLOW_FAKE_REG").map(PathBuf::from).or_else(|| root_asked().map(|r| r.join("reg.txt")))
}

fn fake_line(l: String) {
    if let Some(f) = fake() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(f, "{l}");
        }
    }
}

pub fn reg_set(key: &str, name: &str, v: &V) {
    if fake().is_some() {
        return fake_line(match v {
            V::S(s) => format!("set HKCU\\{key} | {name} = {s}"),
            V::D(d) => format!("set HKCU\\{key} | {name} = dword:{d}"),
        });
    }
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ};
    let (k, n) = (HSTRING::from(key), HSTRING::from(name));
    unsafe {
        match v {
            V::S(s) => {
                let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &k, &n, REG_SZ.0, Some(w.as_ptr() as *const _), (w.len() * 2) as u32);
            }
            V::D(d) => {
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &k, &n, REG_DWORD.0, Some(d as *const u32 as *const _), 4);
            }
        }
    }
}

pub fn reg_get(key: &str, name: &str) -> Option<String> {
    if let Some(f) = fake() {
        let (mut out, set) = (None, format!("set HKCU\\{key} | {name} = "));
        for l in std::fs::read_to_string(f).unwrap_or_default().lines() {
            if let Some(v) = l.strip_prefix(&set) {
                out = Some(v.to_string());
            } else if l.strip_prefix("delete HKCU\\").is_some_and(|k| key == k || key.starts_with(&format!("{k}\\"))) {
                out = None;
            }
        }
        return out;
    }
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let (k, n) = (HSTRING::from(key), HSTRING::from(name));
    let mut buf = vec![0u16; 2048];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &k, &n, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

pub fn reg_delete(key: &str) {
    if fake().is_some() {
        return fake_line(format!("delete HKCU\\{key}"));
    }
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
    let k = HSTRING::from(key);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &k);
        let _ = windows::Win32::System::Registry::RegDeleteKeyW(HKEY_CURRENT_USER, &k);
    }
}

/// The names of a key's subkeys.
fn reg_subkeys(key: &str) -> Vec<String> {
    let under = format!("{key}\\");
    if let Some(f) = fake() {
        let mut out: Vec<String> = Vec::new();
        for l in std::fs::read_to_string(f).unwrap_or_default().lines() {
            if let Some(k) = l.strip_prefix("set HKCU\\").and_then(|r| r.split(" | ").next()).and_then(|k| k.strip_prefix(&under)) {
                let n = k.split('\\').next().unwrap_or(k).to_string();
                if !out.contains(&n) {
                    out.push(n);
                }
            } else if let Some(k) = l.strip_prefix("delete HKCU\\") {
                out.retain(|n| {
                    let full = format!("{under}{n}");
                    full != k && !full.starts_with(&format!("{k}\\"))
                });
            }
        }
        return out;
    }
    use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
    use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_ENUMERATE_SUB_KEYS};
    let mut out = Vec::new();
    let mut h = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, &windows::core::HSTRING::from(key), None, KEY_ENUMERATE_SUB_KEYS, &mut h).is_err() {
            return out;
        }
        let mut name = vec![0u16; 256];
        for i in 0.. {
            let mut n = name.len() as u32;
            let e = RegEnumKeyExW(h, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None);
            if e == ERROR_NO_MORE_ITEMS {
                break;
            }
            if e.is_ok() {
                out.push(String::from_utf16_lossy(&name[..n as usize]));
            }
        }
        let _ = RegCloseKey(h);
    }
    out
}

// ---------- the older NetherFlow (1.6.5 and before: the Electron app), taken off before this one goes in ----------
#[derive(Debug, Clone, PartialEq)]
pub struct Older {
    pub key: String,
    pub version: String,
    pub cmd: String,
    pub exe: PathBuf, // (its uninstaller)
}

impl Older {
    fn folder(&self) -> &Path {
        self.exe.parent().unwrap_or(&self.exe)
    }

    /// "NetherFlow 1.6.5": its version as Apps & features shows it.
    fn name(&self) -> String {
        format!("NetherFlow {}", self.version).trim_end().to_string()
    }
}

/// An older NetherFlow installed for this user: an Apps & features entry called "NetherFlow" (or "NetherFlow Lite", the
/// same app) whose uninstaller is electron-builder's own, by its name ("Uninstall NetherFlow.exe"): never another
/// program that calls itself NetherFlow, nor this one's own key.
pub fn older() -> Option<Older> {
    reg_subkeys(UNINSTALL).into_iter().find_map(|s| {
        let key = format!(r"{UNINSTALL}\{s}");
        if key.eq_ignore_ascii_case(KEY) {
            return None;
        }
        let name = reg_get(&key, "DisplayName")?;
        if !["NetherFlow", "NetherFlow Lite"].iter().any(|n| name.trim().eq_ignore_ascii_case(n)) {
            return None;
        }
        let cmd = reg_get(&key, "QuietUninstallString").or_else(|| reg_get(&key, "UninstallString").map(|u| format!("{u} /S")))?;
        let exe = PathBuf::from(split_cmd(&cmd)?.0);
        if !exe.file_name()?.to_string_lossy().to_lowercase().starts_with("uninstall netherflow") {
            return None;
        }
        Some(Older { version: reg_get(&key, "DisplayVersion").unwrap_or_default().trim().to_string(), key, cmd, exe })
    })
}

/// A command line's program (quoted, or up to its ".exe") and what follows it.
fn split_cmd(c: &str) -> Option<(String, String)> {
    let c = c.trim();
    if let Some(r) = c.strip_prefix('"') {
        let (e, rest) = r.split_once('"')?;
        return Some((e.to_string(), rest.trim().to_string()));
    }
    let i = c.to_ascii_lowercase().find(".exe")? + 4;
    Some((c[..i].to_string(), c[i..].trim().to_string()))
}

/// The older NetherFlow taken off: its quiet uninstaller started (`run`: a test's stand-in in the tests), then waited
/// for — it starts a copy of itself and ends at once — till its entry and its uninstaller are gone, `wait` at most.
fn take_off(o: &Older, run: &dyn Fn(&str) -> bool, wait: std::time::Duration) -> Result<(), String> {
    let gone = || reg_get(&o.key, "DisplayName").is_none() && !o.exe.exists();
    let still = || format!("{} is still on this PC. Close it, or take it off in Settings › Apps, then Try again.", o.name());
    if gone() {
        return Ok(());
    }
    if !run(&o.cmd) {
        return Err(still());
    }
    let t = std::time::Instant::now();
    while !gone() {
        if t.elapsed() > wait {
            return Err(still());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Ok(())
}

/// A command line started, without a window.
fn run_cmd(c: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let Some((exe, rest)) = split_cmd(c) else { return false };
    let null = std::process::Stdio::null;
    std::process::Command::new(exe).raw_arg(rest).current_dir(std::env::temp_dir()).stdin(null()).stdout(null()).stderr(null()).creation_flags(0x0800_0000).spawn().is_ok()
}

/// Two paths the same, as Windows compares them (letters' case aside).
fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// A folder this program may go into: not there yet, empty, or holding only files of ours.
fn usable(d: &Path) -> bool {
    std::fs::read_dir(d).map_or(true, |r| r.flatten().all(|e| OURS.iter().any(|o| e.file_name().eq_ignore_ascii_case(o))))
}

/// Where a shortcut leads (None: no shortcut there, or none Windows can read).
fn link_target(at: &Path) -> Option<PathBuf> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    if !at.exists() {
        return None;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(at.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        l.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
    }
}

// ---------- what an install does, and an uninstall ----------
pub struct Plan {
    pub exe: PathBuf,
    pub profile: Option<PathBuf>,
    pub links: Vec<PathBuf>,
    pub reg: Vec<(&'static str, V)>,
}

/// An install's plan: into `folder`, with the Desktop shortcut when ticked, profile.txt when carried.
pub fn plan(p: &Places, folder: &Path, desktop: bool, version: &str, bytes: u64, profile: bool) -> Plan {
    let exe = folder.join("NetherFlow.exe");
    let q = format!("\"{}\" --uninstall", exe.display());
    let mut links = vec![p.start.join(LNK)];
    if desktop {
        links.push(p.desktop.join(LNK));
    }
    let reg = vec![
        ("DisplayName", V::S("NetherFlow".into())),
        ("DisplayIcon", V::S(format!("{},0", exe.display()))),
        ("DisplayVersion", V::S(version.into())),
        ("Publisher", V::S("Volodya.rua".into())),
        ("InstallLocation", V::S(folder.display().to_string())),
        ("UninstallString", V::S(q.clone())),
        ("QuietUninstallString", V::S(format!("{q} --quiet"))),
        ("EstimatedSize", V::D((bytes / 1024) as u32)),
        ("NoModify", V::D(1)),
        ("NoRepair", V::D(1)),
    ];
    Plan { profile: profile.then(|| folder.join("profile.txt")), exe, links, reg }
}

pub struct Removal {
    pub files: Vec<PathBuf>, // (deleted now)
    pub keys: Vec<&'static str>,
    pub data: Option<PathBuf>,
}

/// An uninstall's plan for the program at `exe`: only what the installer made — its shortcuts, its key, netherflow://
/// only while it opens this program, and the settings folder when asked.
pub fn removal(p: &Places, exe: &Path, link_cmd: Option<&str>, data: bool) -> Removal {
    let folder = exe.parent().unwrap_or(Path::new("."));
    let mut keys = vec![KEY];
    if link_cmd.is_some_and(|c| c.to_lowercase().contains(&exe.display().to_string().to_lowercase())) {
        keys.push(LINK);
    }
    // (with the updater's and an unfinished install's leftovers: names only this program makes; a shortcut only when
    // it leads here, or can't be read — the older NetherFlow's had the same name — and a test build's by its old name)
    let ours = |l: &PathBuf| link_target(l).is_none_or(|t| same(&t, exe));
    let links = [p.start.join(LNK), p.desktop.join(LNK)].into_iter().filter(ours).chain([p.start.join(OLD_LNK), p.desktop.join(OLD_LNK)]);
    let files = ["profile.txt", "NetherFlow.exe.new", "NetherFlow.exe.old", "NetherFlow.exe.part"].iter().map(|f| folder.join(f)).chain(links).collect();
    Removal { files, keys, data: data.then(|| data_of(folder, p)) }
}

/// The settings folder an installed program uses: profile.txt's beside it, else the default.
pub fn data_of(folder: &Path, p: &Places) -> PathBuf {
    std::fs::read_to_string(folder.join("profile.txt")).ok().map(|s| PathBuf::from(s.trim())).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| p.data.clone())
}

/// A settings folder NetherFlow has open (desktop.rs holds its instance.lock while it runs).
fn in_use(data: &Path) -> bool {
    std::fs::OpenOptions::new().write(true).open(data.join("instance.lock")).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// The folder Setup installed into, when its program is still there (the button then says Update).
pub fn installed() -> Option<PathBuf> {
    reg_get(KEY, "InstallLocation").map(PathBuf::from).filter(|f| f.join("NetherFlow.exe").exists())
}

/// An installed NetherFlow that updated itself (update.rs): Apps & features shown its new version.
fn keep_version() {
    let (Some(f), Ok(me)) = (installed(), std::env::current_exe()) else { return };
    let v = env!("CARGO_PKG_VERSION");
    if me.parent().is_some_and(|d| d.as_os_str().eq_ignore_ascii_case(f.as_os_str())) && reg_get(KEY, "DisplayVersion").as_deref() != Some(v) {
        reg_set(KEY, "DisplayVersion", &V::S(v.into()));
    }
}

/// A program file being used: NetherFlow open from there.
fn locked(exe: &Path) -> bool {
    exe.exists() && std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

fn link(at: &Path, target: &Path) -> windows::core::Result<()> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(target.as_os_str()))?;
        l.SetWorkingDirectory(&HSTRING::from(target.parent().unwrap_or(target).as_os_str()))?;
        l.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
        l.SetDescription(&HSTRING::from("NetherFlow"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    }
}

type Prog = Arc<Mutex<(f32, String, Option<Result<(), String>>)>>;

/// The install itself (a thread of its own): the older NetherFlow taken off first (`older`), `src`'s first bytes as the
/// program, profile.txt, a test build's old folder gone (`moving`), shortcuts, the key.
#[allow(clippy::too_many_arguments)]
fn install(src: PathBuf, ft: Footer, p: Places, folder: PathBuf, desktop: bool, prog: Prog, older: Option<Older>, moving: Option<PathBuf>) {
    let say = |k: f32, s: String| {
        let mut g = prog.lock().unwrap_or_else(|e| e.into_inner());
        (g.0, g.1) = (k, s);
    };
    let run = || -> Result<(), String> {
        let pl = plan(&p, &folder, desktop, &ft.version, ft.exe, ft.prof > 0);
        // (NetherFlow open, from here or from the folder it moves from, or the older one open: asked to close it first)
        let old_exe = moving.as_ref().map(|m| m.join("NetherFlow.exe"));
        if locked(&pl.exe) || old_exe.as_ref().is_some_and(|e| locked(e)) || older.as_ref().is_some_and(|o| locked(&o.folder().join("NetherFlow.exe"))) {
            return Err("busy".into());
        }
        let base = match &older {
            Some(o) => {
                say(0.03, format!("Taking off {}", o.name()));
                take_off(o, &run_cmd, std::time::Duration::from_secs(120))?;
                0.1
            }
            None => 0.,
        };
        // (never into a folder with another program's files in it: what one left behind, say)
        if moving.is_none() && !usable(&folder) && !installed().is_some_and(|f| same(&f, &folder)) {
            return Err(format!("{} holds another program's files. Remove them, or install somewhere else.", folder.display()));
        }
        std::fs::create_dir_all(&folder).map_err(|e| format!("Can't make the folder: {e}"))?;
        let mut from = std::fs::File::open(&src).map_err(|e| e.to_string())?;
        let part = folder.join("NetherFlow.exe.part");
        let mut to = std::fs::File::create(&part).map_err(|e| format!("Can't write there: {e}"))?;
        let mut buf = vec![0u8; 1 << 20];
        let mut left = ft.exe;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            from.read_exact(&mut buf[..n]).map_err(|e| e.to_string())?;
            to.write_all(&buf[..n]).map_err(|e| format!("Can't write there: {e}"))?;
            left -= n as u64;
            let done = ft.exe - left;
            say(base + (0.85 - base) * done as f32 / ft.exe as f32, format!("Copying NetherFlow  {} of {} MB", done >> 20, ft.exe >> 20));
            if std::env::var_os("NETHERFLOW_SETUP_SLOW").is_some() {
                std::thread::sleep(std::time::Duration::from_millis(60)); // (the tests' pictures of the progress)
            }
        }
        drop(to);
        if std::fs::rename(&part, &pl.exe).is_err() {
            let _ = std::fs::remove_file(&part);
            return Err("busy".into());
        }
        if let Some(pf) = &pl.profile {
            let mut b = vec![0u8; ft.prof as usize];
            from.read_exact(&mut b).map_err(|e| e.to_string())?;
            std::fs::write(pf, b).map_err(|e| e.to_string())?;
        }
        // (a test build's old folder: its profile.txt kept, when this Setup carries none, and its own files gone with it)
        if let Some(m) = &moving {
            if pl.profile.is_none() {
                if let Ok(b) = std::fs::read(m.join("profile.txt")) {
                    std::fs::write(folder.join("profile.txt"), b).map_err(|e| e.to_string())?;
                }
            }
            for f in OURS {
                let _ = std::fs::remove_file(m.join(f));
            }
            let _ = std::fs::remove_dir(m); // (only when nothing else is in it)
        }
        say(0.9, "Adding shortcuts".into());
        // (a test build's shortcuts, by their old name; the Desktop one, its tick taken off, when it's ours)
        for l in [p.start.join(OLD_LNK), p.desktop.join(OLD_LNK)] {
            let _ = std::fs::remove_file(l);
        }
        let d = p.desktop.join(LNK);
        if !desktop && link_target(&d).is_some_and(|t| same(&t, &pl.exe) || old_exe.as_ref().is_some_and(|o| same(&t, o))) {
            let _ = std::fs::remove_file(d);
        }
        for l in &pl.links {
            let _ = std::fs::create_dir_all(l.parent().unwrap_or(&folder));
            link(l, &pl.exe).map_err(|e| format!("Can't make the shortcut: {e}"))?;
        }
        say(0.96, "Adding NetherFlow to Apps".into());
        for (n, v) in &pl.reg {
            reg_set(KEY, n, v);
        }
        say(1., "Done".into());
        Ok(())
    };
    let r = run();
    prog.lock().unwrap_or_else(|e| e.into_inner()).2 = Some(r);
}

/// The uninstall (a thread of its own); the program itself and its folder go a moment after it closes.
fn uninstall(exe: PathBuf, p: Places, wipe: bool, prog: Prog) {
    let r = (|| -> Result<(), String> {
        let rm = removal(&p, &exe, reg_get(&format!(r"{LINK}\shell\open\command"), "").as_deref(), wipe);
        let g = |k: f32, s: &str| {
            let mut g = prog.lock().unwrap_or_else(|e| e.into_inner());
            (g.0, g.1) = (k, s.to_string());
        };
        g(0.2, "Removing shortcuts");
        for f in &rm.files {
            let _ = std::fs::remove_file(f);
        }
        g(0.5, "Removing NetherFlow from Apps");
        for k in &rm.keys {
            reg_delete(k);
        }
        // (only a NetherFlow settings folder: never whatever a hand-edited profile.txt names)
        if let Some(d) = rm.data.as_ref().filter(|d| d.is_absolute() && (d.join("store.json").exists() || d.join("instance.lock").exists())) {
            g(0.75, "Removing your settings and saved songs");
            let _ = std::fs::remove_dir_all(d);
        }
        g(1., "Done");
        Ok(())
    })();
    prog.lock().unwrap_or_else(|e| e.into_inner()).2 = Some(r);
}

/// The program and its folder (when nothing else is in it), deleted once this program has closed: a hidden cmd tries
/// each second for a minute (a running program can't be deleted).
fn delete_later(exe: &Path) {
    use std::os::windows::process::CommandExt;
    let (e, folder) = (exe.display(), exe.parent().unwrap_or(exe).display());
    let line = format!("/d /c for /l %i in (1,1,60) do @(ping -n 2 127.0.0.1 >nul & del /f /q \"{e}\" 2>nul & if not exist \"{e}\" (rmdir \"{folder}\" 2>nul & exit))");
    let _ = std::process::Command::new("cmd").raw_arg(line).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
}

// ---------- the window ----------
#[derive(PartialEq, Clone, Copy, Debug)]
enum St {
    Ready,
    Busy,
    Working,
    Done,
    Failed,
}

pub struct Setup {
    bg: usize, // (the backdrop's scene: pick_bg)
    src: Option<(PathBuf, Footer)>, // (None: the uninstaller)
    p: Places,
    folder: PathBuf,
    update: bool,
    older: Option<Older>,     // (an older NetherFlow, taken off first)
    moving: Option<PathBuf>,  // (a test build's old folder, left for the new one)
    desktop: bool,
    open: bool,
    wipe: bool,
    st: St,
    err: String,
    prog: Prog,
    shown: f32, // (the progress line, eased)
    icons: crate::icons::Icons,
    t0: std::time::Instant,
    o: crate::Opts,
    acts: Vec<String>,
    act_t: f64,
    press: Option<String>,
    shot_sent: bool,
    log: Option<std::fs::File>,
    test: bool,
    rounded: bool,
    zoom: f32,
}

/// The installer or the uninstaller, when this start is one: its window, run to its end.
pub fn start(o: crate::Opts) -> Result<eframe::Result, crate::Opts> {
    let uninst = std::env::args().any(|a| a == "--uninstall");
    let src = if uninst { None } else { own() };
    if !uninst && src.is_none() {
        keep_version();
        return Err(o);
    }
    let root = test_root();
    let p = places(root.as_deref());
    let me = std::env::current_exe().unwrap_or_default();
    // (installed before: the key's folder, the button an Update — a test build's, in its old folder, moved to the new
    // one when that's free; an older NetherFlow found: an Update too, into the folder it leaves; the folder another
    // program's: the old name beside it)
    let before = installed();
    let older = if uninst { None } else { older() };
    let frees = |d: &Path| usable(d) || older.as_ref().is_some_and(|o| same(o.folder(), d));
    let mut moving = None;
    let folder = match (uninst, before.clone()) {
        (true, _) => me.parent().map(Path::to_path_buf).unwrap_or_default(),
        (false, Some(b)) if b.file_name().is_some_and(|n| n.eq_ignore_ascii_case(OLD_DIR)) && !same(&b, &p.folder) && frees(&p.folder) => {
            moving = Some(b);
            p.folder.clone()
        }
        (false, Some(b)) => b,
        (false, None) if frees(&p.folder) => p.folder.clone(),
        (false, None) => p.folder.with_file_name(OLD_DIR),
    };
    // (only an installed NetherFlow takes itself off: never a copy that Setup didn't put there)
    let ours = !uninst || reg_get(KEY, "InstallLocation").is_some_and(|f| f.eq_ignore_ascii_case(&folder.display().to_string()));
    if uninst && std::env::args().any(|a| a == "--quiet") {
        if !ours || in_use(&data_of(&folder, &p)) {
            return Ok(Ok(()));
        }
        let prog: Prog = Default::default();
        uninstall(me.clone(), p, false, prog);
        delete_later(&me);
        return Ok(Ok(()));
    }
    let zoom = std::env::var("NETHERFLOW_SETUP_ZOOM").ok().and_then(|v| v.parse().ok()).unwrap_or(1f32);
    let size = [760. * zoom, 460. * zoom];
    let mut vp = egui::ViewportBuilder::default().with_title(if uninst { "Remove NetherFlow" } else { "NetherFlow Setup" }).with_inner_size(size).with_decorations(false).with_resizable(false).with_icon(egui::IconData::default());
    if o.offscreen {
        vp = vp.with_position([-4000., -4000.]).with_active(false).with_taskbar(false).with_clamp_size_to_monitor_size(false);
    }
    // (DirectX 12 only, as the app's own window: main.rs)
    let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    if let (eframe::egui_wgpu::WgpuSetup::CreateNew(c), true) = (&mut wgpu_options.wgpu_setup, cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none()) {
        c.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::DX12;
    }
    let no = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Wgpu, centered: !o.offscreen, wgpu_options, ..Default::default() };
    let log = o.log.as_ref().and_then(|l| std::fs::File::create(l).ok());
    let acts = o.acts.clone();
    #[cfg(windows)]
    let threaded = o.threaded;
    let make = move |cc: &eframe::CreationContext| -> Box<dyn eframe::App> {
        crate::fonts::install(&cc.egui_ctx, None);
        cc.egui_ctx.set_zoom_factor(zoom);
        let bg = pick_bg(); // (first: its program started now, never Smoke's in its place — gfx.rs)
        if let Some(rs) = &cc.wgpu_render_state {
            let soft = rs.adapter.get_info().device_type == eframe::egui_wgpu::wgpu::DeviceType::Cpu;
            rs.renderer.write().callback_resources.insert(crate::gfx::Gfx::new(&rs.device, rs.target_format, cc.egui_ctx.clone(), bg, soft));
        }
        Box::new(Setup { update: (before.is_some() || older.is_some()) && !uninst, older, moving, src, p, folder, desktop: true, open: true, wipe: false, st: if ours { St::Ready } else { St::Failed }, err: if ours { String::new() } else { "This NetherFlow wasn't installed by Setup.".into() }, prog: Default::default(), shown: 0., icons: Default::default(), t0: std::time::Instant::now(), test: root.is_some() || fake().is_some(), o, acts, act_t: 1.5, press: None, shot_sent: false, log, rounded: false, zoom, bg })
    };
    // (Windows: the app's own frame — a drag is Windows' own loop on the window's thread while another draws, so the
    // window glides with the pointer and the backdrop keeps moving: frame.rs; --old-frame: eframe's, as before)
    #[cfg(windows)]
    if threaded {
        return Ok(crate::frame::run(no, Box::new(make)));
    }
    Ok(eframe::run_native("NetherFlow Setup", no, Box::new(move |cc| Ok(make(cc)))))
}

/// The app's own backgrounds that look their best at Setup's size in its crimson and gold: a different one each time
/// it opens, never the one before (kept in a small file in %TEMP%); NETHERFLOW_SETUP_BG=<name> picks one (the tests).
const BGS: &[&str] = &["Smoke", "Liquid", "Nebula", "Satin", "Silk", "Tide"];
fn pick_bg() -> usize {
    use std::hash::{BuildHasher, Hasher};
    let f = std::env::temp_dir().join("netherflow-setup-bg.txt");
    let last = std::fs::read_to_string(&f).unwrap_or_default();
    let name = std::env::var("NETHERFLOW_SETUP_BG").ok().unwrap_or_else(|| {
        let left: Vec<_> = BGS.iter().filter(|b| **b != last).collect();
        left[std::collections::hash_map::RandomState::new().build_hasher().finish() as usize % left.len()].to_string()
    });
    let _ = std::fs::write(&f, &name);
    crate::gfx::scene(&name).unwrap_or(0)
}

const BG: u32 = 0x0b0503; // (Ember: the logo's crimson and gold)
const A: u32 = 0xff4a1c;
const B: u32 = 0xffb21e;

fn rgb(h: u32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied((h >> 16) as u8, (h >> 8) as u8, h as u8, (a * 255.) as u8)
}

impl Setup {
    fn note(&mut self, s: String) {
        if let Some(f) = &mut self.log {
            let _ = writeln!(f, "{s}");
        }
    }

    fn go(&mut self) {
        // (NetherFlow open: never taken off under it; asked to close it first)
        if self.src.is_none() && in_use(&data_of(&self.folder, &self.p)) {
            self.st = St::Busy;
            self.note("state Busy".into());
            return;
        }
        let prog: Prog = Default::default();
        self.prog = prog.clone();
        let p = self.p.clone();
        self.st = St::Working;
        self.shown = 0.;
        self.note(format!("go {}", if self.src.is_some() { "install" } else { "uninstall" }));
        match self.src.clone() {
            Some((src, ft)) => {
                let (f, d, o, m) = (self.folder.clone(), self.desktop, self.older.clone(), self.moving.clone());
                std::thread::spawn(move || install(src, ft, p, f, d, prog, o, m));
            }
            None => {
                let (me, w) = (std::env::current_exe().unwrap_or_default(), self.wipe);
                std::thread::spawn(move || uninstall(me, p, w, prog));
            }
        }
    }

    fn change(&mut self) {
        if self.test {
            return; // (never a folder box in a test)
        }
        if let Some(d) = pick_folder() {
            // (as picked only when it's ours by name and holds nothing else, or empty: never into another app's folder)
            let ours = d.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DIR)) && usable(&d) || std::fs::read_dir(&d).is_ok_and(|mut r| r.next().is_none());
            self.folder = if ours { d } else { d.join(DIR) };
        }
    }

    fn open_app(&mut self) {
        let exe = self.folder.join("NetherFlow.exe");
        if self.test {
            self.note(format!("open {}", exe.display())); // (a test: only a line, never a window)
        } else {
            let _ = std::process::Command::new(&exe).current_dir(&self.folder).spawn();
        }
    }

    /// A button: a crimson-into-gold pill (`big`, no halo round it) or a quiet one; pressed by the pointer, or a test's press:<its name>.
    fn button(&mut self, ui: &egui::Ui, r: Rect, label: &str, big: bool) -> bool {
        let resp = ui.interact(r, ui.scope_id().with(label), Sense::click());
        let p = ui.painter();
        let hov = ui.ctx().animate_bool(ui.scope_id().with((label, "h")), resp.hovered());
        let rad = r.height() / 2.;
        if big {
            let t = self.t0.elapsed().as_secs_f32();
            let mut m = egui::Mesh::default();
            // (the pill's face: crimson into gold along it, the light drifting slowly across)
            let n = 48;
            let (c, ri) = (r.center(), r.shrink(rad));
            let pts: Vec<Pos2> = (0..n).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / n as f32;
                let (s, co) = a.sin_cos();
                pos2(if co > 0. { ri.max.x } else { ri.min.x } + co * rad, c.y + s * rad)
            }).collect();
            let col = |x: f32| {
                let k = (((x - r.min.x) / r.width()) + 0.25 * (t * 0.6).sin()).clamp(0., 1.);
                let (a, b) = (rgb(A, 1.), rgb(B, 1.));
                let mix = |u: u8, v: u8| (u as f32 + (v as f32 - u as f32) * k) as u8;
                let l = 1. + 0.12 * hov;
                Color32::from_rgb((mix(a.r(), b.r()) as f32 * l).min(255.) as u8, (mix(a.g(), b.g()) as f32 * l).min(255.) as u8, (mix(a.b(), b.b()) as f32 * l).min(255.) as u8)
            };
            m.colored_vertex(c, col(c.x));
            for q in &pts {
                m.colored_vertex(*q, col(q.x));
            }
            for i in 0..n as u32 {
                m.add_triangle(0, 1 + i, 1 + (i + 1) % n as u32);
            }
            p.add(m);
            p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1., Color32::from_white_alpha(70)), egui::StrokeKind::Inside);
            let (txt, mut size) = (label.to_uppercase(), r.height() * 0.46);
            let w = p.layout_no_wrap(txt.clone(), FontId::new(size, FontFamily::Name("poster".into())), Color32::WHITE).size().x;
            size *= ((r.width() - 2. * rad) / w).min(1.); // (a long name smaller, inside the pill's ends)
            p.text(r.center(), egui::Align2::CENTER_CENTER, txt, FontId::new(size, FontFamily::Name("poster".into())), rgb(BG, 1.));
        } else {
            p.rect_filled(r, rad, Color32::from_white_alpha((14. + 18. * hov) as u8));
            p.rect_stroke(r.shrink(0.5), rad, Stroke::new(1., Color32::from_white_alpha((40. + 50. * hov) as u8)), egui::StrokeKind::Inside);
            p.text(r.center(), egui::Align2::CENTER_CENTER, label, FontId::proportional(r.height() * 0.4), Color32::from_white_alpha(230));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let by_test = self.press.as_deref() == Some(label);
        if by_test {
            self.press = None;
        }
        resp.clicked() || by_test
    }

    /// A tick and its words.
    fn tick(&mut self, ui: &egui::Ui, at: Pos2, label: &str, on: bool) -> bool {
        let font = FontId::proportional(12.);
        let w = ui.painter().layout_no_wrap(label.into(), font.clone(), Color32::WHITE).size().x;
        let r = Rect::from_min_size(at, vec2(26. + w, 20.));
        let resp = ui.interact(r, ui.scope_id().with(label), Sense::click());
        let p = ui.painter();
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with((label, "t")), on, 0.18);
        let b = Rect::from_min_size(at + vec2(0., 1.), vec2(18., 18.));
        p.rect_filled(b, 5., Color32::from_white_alpha(18).lerp_to_gamma(rgb(A, 1.), k));
        p.rect_stroke(b, 5., Stroke::new(1., Color32::from_white_alpha(90).lerp_to_gamma(rgb(B, 1.), k)), egui::StrokeKind::Inside);
        if k > 0.01 {
            let c = b.center();
            let pts = [c + vec2(-4.5, 0.2), c + vec2(-1.2, 3.6), c + vec2(4.8, -3.4)];
            p.line(pts.to_vec(), Stroke::new(2., rgb(BG, k)));
        }
        p.text(at + vec2(28., 10.), egui::Align2::LEFT_CENTER, label, font, Color32::from_white_alpha(if resp.hovered() { 255 } else { 215 }));
        let by_test = self.press.as_deref() == Some(label);
        if by_test {
            self.press = None;
        }
        resp.clicked() || by_test
    }

    fn tests(&mut self, ctx: &egui::Context) {
        let t = self.t0.elapsed().as_secs_f64();
        if t >= self.act_t && !self.acts.is_empty() {
            let a = self.acts.remove(0);
            self.act_t = t + 0.6;
            self.note(format!("act {a} | state {:?}", self.st));
            match a.split_once(':') {
                Some(("press", what)) => self.press = Some(what.to_string()),
                Some(("wait", s)) => self.act_t = t + s.parse::<f64>().unwrap_or(1.),
                _ => {}
            }
        }
        if let (Some(path), false) = (self.o.shot.clone(), self.shot_sent) {
            if t >= self.o.at {
                self.shot_sent = true;
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.size;
                    let mut out = image::RgbaImage::new(w as u32, h as u32);
                    for (i, px) in img.pixels.iter().enumerate() {
                        out.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba(px.to_array()));
                    }
                    let _ = out.save(&path);
                });
            }
        }
        if self.o.quit.is_some_and(|q| t >= q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// Words too long for their room: their end kept (a path's, where the name is), "…" before it.
fn elide(p: &egui::Painter, mut s: String, font: &FontId, room: f32) -> String {
    while s.chars().count() > 4 && p.layout_no_wrap(s.clone(), font.clone(), Color32::WHITE).size().x > room {
        s = format!("…{}", s.chars().skip(2).collect::<String>());
    }
    s
}

fn pick_folder() -> Option<PathBuf> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?;
        d.Show(None).ok()?;
        let n = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = n.to_string().ok();
        CoTaskMemFree(Some(n.0 as *const _));
        s.map(PathBuf::from)
    }
}

impl eframe::App for Setup {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0., 0., 0., 1.]
    }

    // (uninstalled: the program and its folder go once the window has closed)
    fn on_exit(&mut self) {
        if self.src.is_none() && self.st == St::Done {
            delete_later(&std::env::current_exe().unwrap_or_default());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        self.tests(&ctx);
        // (Windows 11: the borderless window's corners rounded)
        if !self.rounded {
            self.rounded = true;
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(h)) = frame.window_handle().map(|h| h.as_raw()) {
                use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
                let round = DWMWCP_ROUND;
                let _ = unsafe { DwmSetWindowAttribute(windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _), DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4) };
            }
        }
        // (the work's news)
        if self.st == St::Working {
            let (k, said, end) = {
                let mut g = self.prog.lock().unwrap_or_else(|e| e.into_inner());
                (g.0, g.1.clone(), g.2.take())
            };
            self.shown += (k - self.shown) * 0.18;
            self.err = said;
            match end {
                Some(Ok(())) => {
                    self.st = St::Done;
                    self.shown = 1.;
                    self.note("state Done".into());
                    if self.src.is_some() && self.open {
                        self.open_app();
                    }
                }
                Some(Err(e)) if e == "busy" => {
                    self.st = St::Busy;
                    self.note("state Busy".into());
                }
                Some(Err(e)) => {
                    self.err = e;
                    self.st = St::Failed;
                    self.note(format!("state Failed | {}", self.err));
                }
                None => {}
            }
        }

        let s = ui.max_rect();
        let ppp = ctx.pixels_per_point();
        let t = self.t0.elapsed().as_secs_f32();
        let px = |r: Rect| [r.min.x * ppp, r.min.y * ppp, r.width() * ppp, r.height() * ppp];
        // the backdrop: one of the app's own (pick_bg), in Ember's colours; a frosted card on the right
        let card = Rect::from_min_max(pos2(s.min.x + 330., s.min.y + 28.), pos2(s.max.x - 28., s.max.y - 28.));
        let g = crate::gfx::Globals { c0: crate::ui::rgbf(BG), c1: crate::ui::rgbf(A), c2: crate::ui::rgbf(B), f: [1., 1., 1., 1.], ink: crate::ui::rgbf(0xf6ede4), time: t + 40., dither: 0.006, oct: 7., qf: 3., grain: 0.04, gy: -0.36, ppp, ..Default::default() };
        let pane = crate::gfx::Pane { rect: px(card), prm: [22. * ppp, 1., 0., 2.], tint: { let c = crate::ui::rgbf(BG); [c[0], c[1], c[2], 0.55] }, ..Default::default() };
        let p = ui.painter().clone();
        p.add(crate::gfx::Layer::new(Some(crate::gfx::Backdrop { scene: self.bg, globals: g, res: 1., max_px: f32::INFINITY, direct: false, draw: true, vis: None, pic: None, sharp: None, soft: None, pick: false, wait: false }), vec![pane]).callback(s));
        // (the whole window drags by its empty places)
        let bgr = ui.interact(s, ui.scope_id().with("drag"), Sense::drag());
        if bgr.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        p.rect_stroke(card, 22., Stroke::new(1., Color32::from_white_alpha(28)), egui::StrokeKind::Inside);

        // left: the logo, breathing slowly (no light pool behind it), its name and version under it
        let lc = pos2(s.min.x + 165., s.min.y + 190.);
        self.icons.paint_logo(&p, lc + vec2(0., (t * 0.9).sin() * 3.), 190.);
        p.text(pos2(lc.x, s.min.y + 330.), egui::Align2::CENTER_CENTER, "NETHERFLOW", FontId::new(40., FontFamily::Name("poster".into())), rgb(0xf6ede4, 1.));
        let ver = self.src.as_ref().map(|s| s.1.version.clone()).unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        p.text(pos2(lc.x, s.min.y + 362.), egui::Align2::CENTER_CENTER, format!("VERSION {ver}"), FontId::new(11., FontFamily::Name("mono".into())), Color32::from_white_alpha(130));

        // close, top right
        let x = Rect::from_center_size(pos2(s.max.x - 24., s.min.y + 22.), vec2(26., 26.));
        let xr = ui.interact(x, ui.scope_id().with("x"), Sense::click());
        let xa = if xr.hovered() { 255 } else { 150 };
        if xr.hovered() {
            p.circle_filled(x.center(), 13., Color32::from_white_alpha(22));
        }
        let c = x.center();
        p.line_segment([c + vec2(-5., -5.), c + vec2(5., 5.)], Stroke::new(1.5, Color32::from_white_alpha(xa)));
        p.line_segment([c + vec2(5., -5.), c + vec2(-5., 5.)], Stroke::new(1.5, Color32::from_white_alpha(xa)));
        if xr.clicked() && self.st != St::Working {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let l = card.min.x + 36.;
        let r = card.max.x - 36.;
        let title = FontId::new(40., FontFamily::Name("poster".into()));
        let body = FontId::proportional(13.);
        let dim = Color32::from_white_alpha(170);
        let ink = rgb(0xf6ede4, 1.);
        let big = Rect::from_min_max(pos2(l, card.max.y - 36. - 54.), pos2(r, card.max.y - 36.));
        let inst = self.src.is_some();
        match self.st {
            St::Ready if inst => {
                p.text(pos2(l, card.min.y + 40.), egui::Align2::LEFT_TOP, if self.update { "UPDATE NETHERFLOW" } else { "INSTALL NETHERFLOW" }, title, ink);
                if self.update {
                    // (an older NetherFlow named in no more letters than the line it stands for: the card's width)
                    let what = self.older.as_ref().map_or("The new one goes in place of yours.".to_string(), |o| format!("This one replaces {}.", o.name()));
                    p.text(pos2(l, card.min.y + 98.), egui::Align2::LEFT_TOP, what, body.clone(), dim);
                    p.text(pos2(l, card.min.y + 116.), egui::Align2::LEFT_TOP, "Your settings and songs stay.", body.clone(), dim);
                }
                // where it goes (right under the title on a fresh install)
                let top = card.min.y + if self.update { 148. } else { 116. };
                let row = Rect::from_min_max(pos2(l, top), pos2(r, top + 46.));
                p.text(row.min, egui::Align2::LEFT_TOP, "INSTALL TO", FontId::new(10., FontFamily::Name("mono".into())), Color32::from_white_alpha(120));
                let field = Rect::from_min_max(pos2(l, row.min.y + 16.), pos2(r - if self.update { 0. } else { 96. }, row.max.y + 6.));
                p.rect_filled(field, 10., Color32::from_black_alpha(90));
                p.rect_stroke(field, 10., Stroke::new(1., Color32::from_white_alpha(30)), egui::StrokeKind::Inside);
                let font = FontId::new(11.5, FontFamily::Name("mono".into()));
                let shown = elide(&p, self.folder.display().to_string(), &font, field.width() - 24.);
                p.with_clip_rect(field).text(pos2(field.min.x + 12., field.center().y), egui::Align2::LEFT_CENTER, shown, font, Color32::from_white_alpha(225));
                if !self.update && self.button(ui, Rect::from_min_max(pos2(r - 86., field.min.y), pos2(r, field.max.y)), "Change", false) {
                    self.change();
                }
                let ty = row.max.y + 30.;
                if self.tick(ui, pos2(l, ty), "Desktop shortcut", self.desktop) {
                    self.desktop = !self.desktop;
                }
                if self.tick(ui, pos2(l, ty + 30.), "Open NetherFlow when done", self.open) {
                    self.open = !self.open;
                }
                if self.button(ui, big, if self.update { "Update" } else { "Install" }, true) {
                    self.go();
                }
            }
            St::Ready => {
                p.text(pos2(l, card.min.y + 40.), egui::Align2::LEFT_TOP, "REMOVE NETHERFLOW?", title, ink);
                p.text(pos2(l, card.min.y + 98.), egui::Align2::LEFT_TOP, "The app, its shortcuts and Apps entry.", body.clone(), dim);
                p.text(pos2(l, card.min.y + 120.), egui::Align2::LEFT_TOP, "Your settings stay, unless ticked.", body.clone(), dim);
                if self.tick(ui, pos2(l, card.min.y + 176.), "Also remove settings and saved songs", self.wipe) {
                    self.wipe = !self.wipe;
                }
                let half = Rect::from_min_max(big.min, pos2(big.min.x + 130., big.max.y));
                if self.button(ui, half.shrink2(vec2(0., 6.)), "Cancel", false) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if self.button(ui, Rect::from_min_max(pos2(half.max.x + 14., big.min.y), big.max), "Remove", true) {
                    self.go();
                }
            }
            St::Working | St::Done => {
                let done = self.st == St::Done;
                let head = match (inst, done) {
                    (true, false) => if self.update { "UPDATING" } else { "INSTALLING" },
                    (true, true) => if self.update { "UPDATED" } else { "ALL SET" },
                    (false, false) => "REMOVING",
                    (false, true) => "REMOVED",
                };
                p.text(pos2(l, card.min.y + 40.), egui::Align2::LEFT_TOP, head, title, ink);
                // the big number, and the line: a plain bar (no glow, no running light, no spark at its end)
                let pct = format!("{:.0}%", self.shown * 100.);
                p.text(pos2(r, card.min.y + 44.), egui::Align2::RIGHT_TOP, pct, FontId::new(36., FontFamily::Name("poster".into())), rgb(B, 0.95));
                let bar = Rect::from_min_max(pos2(l, card.min.y + 140.), pos2(r, card.min.y + 146.));
                p.rect_filled(bar, 3., Color32::from_white_alpha(22));
                let fill = Rect::from_min_max(bar.min, pos2(bar.min.x + bar.width() * self.shown.clamp(0., 1.), bar.max.y));
                p.rect_filled(fill, 3., rgb(A, 1.));
                let said = if done {
                    match inst {
                        true => elide(&p, format!("In {}", self.folder.display()), &FontId::new(12., FontFamily::Name("mono".into())), r - l),
                        false => "NetherFlow is off this PC. Thanks!".into(),
                    }
                } else {
                    self.err.clone()
                };
                p.text(pos2(l, bar.max.y + 18.), egui::Align2::LEFT_TOP, said, FontId::new(12., FontFamily::Name("mono".into())), dim);
                // the steps, each lit as it's done, the one under way breathing
                let mut steps: Vec<(String, f32)> = if inst {
                    vec![("NetherFlow itself".into(), 0.85), ("Start menu and Desktop".into(), 0.96), ("Apps & features".into(), 1.)]
                } else if self.wipe {
                    vec![("Shortcuts".into(), 0.5), ("Apps & features".into(), 0.75), ("Your settings and saved songs".into(), 1.)]
                } else {
                    vec![("Shortcuts".into(), 0.5), ("Apps & features".into(), 1.)]
                };
                if let (true, Some(o)) = (inst, &self.older) {
                    steps.insert(0, (format!("{} off", o.name()), 0.1)); // (the older NetherFlow, taken off first)
                }
                let gap = if steps.len() > 3 { 26. } else { 30. }; // (four: closer, clear of the buttons)
                let mut from = 0.;
                for (i, (name, upto)) in steps.iter().enumerate() {
                    let y = bar.max.y + 62. + i as f32 * gap;
                    let c = pos2(l + 8., y + 8.);
                    let (fin, now) = (self.shown >= upto - 0.005 || done, self.shown >= from && self.shown < upto - 0.005 && !done);
                    if fin {
                        p.circle_filled(c, 8., rgb(A, 1.));
                        p.line(vec![c + vec2(-3.5, 0.), c + vec2(-1., 2.8), c + vec2(3.8, -2.8)], Stroke::new(1.8, rgb(BG, 1.)));
                    } else if now {
                        let k = 0.5 + 0.5 * (t * 4.).sin();
                        p.circle_filled(c, 8. + 4. * k, rgb(B, 0.12 * (1. - k)));
                        p.circle_stroke(c, 7.5, Stroke::new(1.5, rgb(B, 1.)));
                    } else {
                        p.circle_stroke(c, 7.5, Stroke::new(1., Color32::from_white_alpha(60)));
                    }
                    p.text(pos2(l + 28., c.y), egui::Align2::LEFT_CENTER, name, FontId::proportional(13.), Color32::from_white_alpha(if fin || now { 230 } else { 110 }));
                    from = *upto;
                }
                if done {
                    let half = Rect::from_min_max(big.min, pos2(big.min.x + 130., big.max.y));
                    if inst {
                        if self.button(ui, half.shrink2(vec2(0., 6.)), "Close", false) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if self.button(ui, Rect::from_min_max(pos2(half.max.x + 14., big.min.y), big.max), "Open NetherFlow", true) {
                            self.open_app();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    } else if self.button(ui, big, "Close", true) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            St::Busy | St::Failed => {
                let busy = self.st == St::Busy;
                p.text(pos2(l, card.min.y + 40.), egui::Align2::LEFT_TOP, if busy { "NETHERFLOW IS OPEN" } else { "THAT DIDN'T WORK" }, title, ink);
                let said = match (busy, inst) {
                    (true, true) => "Close NetherFlow to update, then Try again.".to_string(),
                    (true, false) => "Close NetherFlow to remove it, then Try again.".to_string(),
                    _ => self.err.clone(),
                };
                p.galley(pos2(l, card.min.y + 98.), p.layout(said, body, dim, r - l), dim); // (wrapped to the card)
                // (a failed install goes back to its first screen, where Change can pick another folder)
                if !inst && !busy {
                    if self.button(ui, big, "Close", true) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else if self.button(ui, big, "Try again", true) {
                    if busy { self.go() } else { self.st = St::Ready }
                }
            }
        }
        let _ = self.zoom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_written_read_missing_damaged() {
        let f = footer_bytes(1000, 50, "0.2.0");
        assert_eq!(f.len(), FOOT);
        let mut file = vec![7u8; 1050];
        file.extend_from_slice(&f);
        assert_eq!(read_footer(&file, file.len() as u64), Some(Footer { exe: 1000, prof: 50, version: "0.2.0".into() }));
        assert_eq!(read_footer(&file[..1000], 1000), None); // (a plain program: none)
        assert_eq!(read_footer(&file, file.len() as u64 + 1), None); // (cut or grown: the lengths don't add up)
        let mut bad = file.clone();
        let n = bad.len();
        bad[n - 3] ^= 1; // (the mark damaged)
        assert_eq!(read_footer(&bad, n as u64), None);
        assert_eq!(read_footer(&[1, 2, 3], 3), None);
    }

    #[test]
    fn plan_quotes_paths_with_spaces_and_other_letters() {
        let p = places(Some(Path::new(r"C:\Test Root\Ïñ  नया")));
        let pl = plan(&p, &p.folder, true, "0.2.0", 90 << 20, true);
        assert_eq!(pl.exe, PathBuf::from(r"C:\Test Root\Ïñ  नया\Programs\NetherFlow\NetherFlow.exe"));
        let get = |n: &str| pl.reg.iter().find(|r| r.0 == n).map(|r| match &r.1 { V::S(s) => s.clone(), V::D(d) => d.to_string() }).unwrap();
        assert_eq!(get("UninstallString"), r#""C:\Test Root\Ïñ  नया\Programs\NetherFlow\NetherFlow.exe" --uninstall"#);
        assert_eq!(get("QuietUninstallString"), r#""C:\Test Root\Ïñ  नया\Programs\NetherFlow\NetherFlow.exe" --uninstall --quiet"#);
        assert_eq!(get("EstimatedSize"), (90 * 1024).to_string());
        assert_eq!(get("DisplayName"), "NetherFlow");
        assert_eq!(pl.links, vec![p.start.join(LNK), p.desktop.join(LNK)]);
        assert_eq!(pl.profile, Some(p.folder.join("profile.txt")));
        assert!(!plan(&p, &p.folder, false, "0.2.0", 1, false).links.contains(&p.desktop.join(LNK)));
        // (just NetherFlow, the user's word: the shortcut and the folder; the key as it was, for earlier installs)
        assert!(LNK == "NetherFlow.lnk" && p.folder.ends_with(r"Programs\NetherFlow") && KEY.ends_with(r"\NetherFlow-Native"));
    }

    // (the tests on the fake registry's file, one at a time: its setting is the whole process's)
    static REG: Mutex<()> = Mutex::new(());

    #[test]
    fn install_then_update_then_uninstall_only_its_own() {
        let _g = REG.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("nf-setup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let p = places(Some(&root));
        let src = root.join("NetherFlow-Setup.exe");
        std::fs::create_dir_all(&root).unwrap();
        let prof = root.join("Data").display().to_string();
        let mut bytes = vec![b'X'; 3 << 20];
        bytes.extend_from_slice(prof.as_bytes());
        bytes.extend_from_slice(&footer_bytes(3 << 20, prof.len() as u64, "1"));
        std::fs::write(&src, &bytes).unwrap();
        let ft = read_footer(&bytes, bytes.len() as u64).unwrap();
        std::env::set_var("NETHERFLOW_FAKE_REG", root.join("reg.txt")); // (never the real registry)
        for round in 0..2 {
            let prog: Prog = Default::default();
            install(src.clone(), ft.clone(), p.clone(), p.folder.clone(), false, prog.clone(), None, None);
            let r = prog.lock().unwrap().2.clone();
            assert!(r.is_some(), "round {round}");
            assert_eq!(std::fs::metadata(p.folder.join("NetherFlow.exe")).unwrap().len(), 3 << 20);
            assert_eq!(std::fs::read_to_string(p.folder.join("profile.txt")).unwrap(), prof);
            assert!(!p.folder.join("NetherFlow.exe.part").exists());
        }
        // (the key written and the program there: an Update; the program gone: a fresh install)
        std::fs::write(root.join("reg.txt"), format!("set HKCU\\{KEY} | InstallLocation = {}\n", p.folder.display())).unwrap();
        assert_eq!(installed(), Some(p.folder.clone()));
        // the uninstall's plan: its own files and key; netherflow:// only when it opens this program
        let exe = p.folder.join("NetherFlow.exe");
        let rm = removal(&p, &exe, Some(r#""C:\Other\App.exe" "%1""#), false);
        assert_eq!(rm.keys, vec![KEY]);
        assert!(rm.data.is_none());
        let rm = removal(&p, &exe, Some(&format!("\"{}\" \"%1\"", exe.display())), true);
        assert_eq!(rm.keys, vec![KEY, LINK]);
        assert_eq!(rm.data, Some(root.join("Data")));
        assert!(rm.files.iter().all(|f| f.starts_with(&root)));
        assert!(rm.files.contains(&p.folder.join("NetherFlow.exe.new")) && !rm.files.contains(&exe));
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(installed(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_older_netherflow_taken_off_first_and_a_test_build_moved() {
        let _g = REG.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("nf-setup-older-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let p = places(Some(&root));
        let reg = root.join("reg.txt");
        std::env::set_var("NETHERFLOW_FAKE_REG", &reg); // (never the real registry)
        let (u, g) = (UNINSTALL, "{5f3b6d1e-7a4c-5e2f-9b8d-1c6a0e4f2d73}");
        let un = p.folder.join("Uninstall NetherFlow.exe");
        let lines = [
            format!(r"set HKCU\{KEY} | DisplayName = NetherFlow"), // (this program's own: never taken off)
            format!(r"set HKCU\{u}\{g} | DisplayName = NetherFlow"),
            format!(r"set HKCU\{u}\{g} | DisplayVersion = 1.6.5"),
            format!(r#"set HKCU\{u}\{g} | QuietUninstallString = "{}" /currentuser /S"#, un.display()),
            format!(r"set HKCU\{u}\Other | DisplayName = NetherFlow"), // (another program that calls itself so)
            format!(r#"set HKCU\{u}\Other | UninstallString = "C:\Other\uninstall.exe""#),
            format!(r"set HKCU\{u}\Near | DisplayName = NetherFlowX"),
            format!(r#"set HKCU\{u}\Near | UninstallString = "C:\Near\Uninstall NetherFlowX.exe""#),
        ];
        std::fs::write(&reg, lines.join("\n") + "\n").unwrap();
        let key = format!(r"{u}\{g}");
        let o = older().expect("the older NetherFlow found");
        assert_eq!(o, Older { key: key.clone(), version: "1.6.5".into(), cmd: format!("\"{}\" /currentuser /S", un.display()), exe: un.clone() });
        assert_eq!(o.name(), "NetherFlow 1.6.5");
        assert!(same(o.folder(), &p.folder));
        assert_eq!(split_cmd(r"C:\Program Files\X\Uninstall NetherFlow.exe /S"), Some((r"C:\Program Files\X\Uninstall NetherFlow.exe".into(), "/S".into())));
        // its uninstaller not started, or never done: said so, nothing else
        let short = std::time::Duration::from_millis(300);
        assert!(take_off(&o, &|_| false, short).unwrap_err().starts_with("NetherFlow 1.6.5 is still on this PC"));
        assert!(take_off(&o, &|_| true, short).is_err());
        // done: its entry gone (the stand-in does what the real one does), and no older one found after
        let took = |c: &str| {
            assert_eq!(c, o.cmd);
            let was = std::fs::read_to_string(&reg).unwrap();
            std::fs::write(&reg, format!("{was}delete HKCU\\{key}\n")).unwrap();
            true
        };
        assert_eq!(take_off(&o, &took, short), Ok(()));
        assert_eq!(older(), None);
        let subs = reg_subkeys(UNINSTALL);
        assert!(subs.contains(&"Other".to_string()) && subs.contains(&"NetherFlow-Native".to_string()) && !subs.contains(&g.to_string()));
        // a test build in its old folder: moved to the new one, its profile.txt kept, its old shortcuts gone
        let old = p.folder.with_file_name(OLD_DIR);
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("NetherFlow.exe"), b"old").unwrap();
        std::fs::write(old.join("profile.txt"), r"D:\Mine").unwrap();
        for d in [&p.start, &p.desktop] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join(OLD_LNK), b"x").unwrap();
        }
        let src = root.join("NetherFlow-Setup.exe");
        let mut bytes = vec![b'N'; 1 << 20];
        bytes.extend_from_slice(&footer_bytes(1 << 20, 0, "1.6.7"));
        std::fs::write(&src, &bytes).unwrap();
        let ft = read_footer(&bytes, bytes.len() as u64).unwrap();
        let prog: Prog = Default::default();
        install(src, ft, p.clone(), p.folder.clone(), true, prog.clone(), None, Some(old.clone()));
        assert_eq!(prog.lock().unwrap().2.clone(), Some(Ok(())));
        let exe = p.folder.join("NetherFlow.exe");
        assert_eq!(std::fs::metadata(&exe).unwrap().len(), 1 << 20);
        assert_eq!(std::fs::read_to_string(p.folder.join("profile.txt")).unwrap(), r"D:\Mine");
        assert!(!old.exists());
        assert!(!p.start.join(OLD_LNK).exists() && !p.desktop.join(OLD_LNK).exists());
        assert!(link_target(&p.start.join(LNK)).is_some_and(|t| same(&t, &exe)) && link_target(&p.desktop.join(LNK)).is_some_and(|t| same(&t, &exe)));
        // the uninstall: our shortcuts; never one of the same name that leads elsewhere
        assert!(removal(&p, &exe, None, false).files.contains(&p.start.join(LNK)));
        link(&p.desktop.join(LNK), &root.join("Theirs").join("NetherFlow.exe")).unwrap();
        assert!(!removal(&p, &exe, None, false).files.contains(&p.desktop.join(LNK)));
        // never into a folder with another program's files in it
        let theirs = root.join("Theirs");
        std::fs::create_dir_all(&theirs).unwrap();
        std::fs::write(theirs.join("resources.pak"), b"x").unwrap();
        assert!(!usable(&theirs) && usable(&p.folder) && usable(&root.join("Nothing")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
