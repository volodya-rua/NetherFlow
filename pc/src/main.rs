// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// NetherFlow, native: the PC app in Rust, no web engine anywhere. One program: the app's own sound engine (../sound) on
// its own threads (engine.rs), the screen drawn by the graphics card — the backdrop and the panels in gfx.rs and wgsl/,
// the words, icons and clicks through egui (screen.rs, ui.rs, icons.rs, fonts.rs) — what plays next in model.rs, what's
// kept on this device in store.rs. Song files are dropped on the window (their names and covers: tags.rs). On Windows the
// window has a frame of its own, drawn on a thread of its own (frame.rs).
//   netherflow [song files or folders] [--profile dir] [--software] [--old-frame]
// (--fxt secs and --shot-scale k: a picture to lay beside the page's own)
// For the tests (never the real profile, sound or mouse): --offscreen --mute --demo --size 1280x800 --shot out.png
// --at 3 --do queue,next,… (what a click would do, one every 0.4 s from 1 s; wait:<words> holds the rest till the log
// has them) --log file --blank --bare --quit secs
mod engine;
mod find;
mod flow;
mod fonts;
mod gallery;
mod sysfonts;
mod programs;
mod gfx;
mod icons;
mod layout;
mod cover;
mod crash;
mod library;
mod model;
mod moods;
mod motion;
mod net;
mod pages;
mod search;
mod settings;
mod swipe; // (pages swiped round for ever: Settings, the mood menu, the Equalizer, the emojis)
mod screen;
mod spread; // (the panels as a magazine's pages)
mod store;
mod stream;
mod tags;
mod timeline;
mod ui;
mod uploads;
mod plays; // (where what plays comes from, and its quality: the tag by its name)
mod vis;
mod perf; // (the tests' frame costs)
// (the parts built side by side, each in its own file)
mod story;
mod lyrics;
mod roman;
mod saved;
mod eq;
mod mood; // (Dream mode, Drift off, Wake up, the audio profiles: the clocks)
mod artist;
mod radio;
mod stations;
mod audius;
mod explore;
mod bridge;
mod about;
mod shows;
mod stats;
mod edges;
mod paused; // (what a pause stops)
mod place; // (the song's page laid out your own way)
mod people;
mod cast;
mod island;
mod overlay; // (the lyrics over every app: faint, the line being sung)
mod picker;
mod voice;
mod ahead;
mod follow;
mod cursor;
mod extreme;
mod collab;
mod sync;
mod sing;
mod sounds; // (the player's sound button: its small menu)
mod race;
#[cfg(windows)]
mod frame;
mod themes;
mod trip;
mod desktop; // (the screen kept on while a song plays; one NetherFlow at a time)
mod newest;
mod takeover;
mod update;
mod volume;
mod kbd; // (the keys: what takes them, what gives them back, Page Up and Down)
mod smooth;
mod dwrite; // (the letters drawn as Chromium draws the page's: DirectWrite on Windows)
mod letters; // (words turned round a ring, each letter at its angle)
mod intro; // (the intro at every start, over everything)
mod tiles; // (how the library's tiles look: Classic, Folders, CD cases)
mod folderpics; // (your own picture on a library folder)
mod ownsongs; // (your own song files: in any folder, renamed, a cover, a link, their lyrics kept)
mod word; // (Soul: your word in the light)
mod wall; // (Song Wall: the songs you played, a wall of cards)
mod hrow; // (rows that run sideways: arrows at their ends, the wheel, a drag)
mod carousel; // (home's rows of songs and lists: cards in 3D, gliding on)
mod links; // (netherflow:// links: opened in this app, not a browser)
mod presets; // (your settings as a code, and presets of them)
mod knobs; // (Customize's choices: a table for each part, today's look when none is kept)
#[cfg(windows)]
mod setup; // (NetherFlow's own installer and uninstaller: this program with a footer, or --uninstall)
mod dbl; // (Settings › Double-click to pause: a double-click on open space plays or pauses)
mod q;
mod phone; // (the phone's screens, Kotlin's own: what they show, what a press on them does)
mod pfind; // (the search line atop the mood menu, Settings and the Equalizer)
mod warm; // (the library's pictures got ready at the start)
#[cfg(target_os = "android")]
mod android; // (the Android app's way in, and its bridge to the Kotlin side)

use eframe::egui;
use model::{Player, Repeat, Track};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Opts {
    shot: Option<PathBuf>,
    at: f64,
    size: [f32; 2],
    offscreen: bool,
    sized: bool, // (--size given: the tests' own size, never maximized)
    mute: bool,
    demo: bool,
    files: Vec<PathBuf>,
    log: Option<PathBuf>,
    blank: bool,
    bare: bool,
    quit: Option<f64>,
    profile: Option<PathBuf>,
    acts: Vec<String>,
    fxt: Option<f32>,
    scale: f32,
    software: bool,
    adapter: Option<String>, // (--adapter <part of a graphics chip's name>: that one, for a test on a weaker chip than the PC's best)
    net: Option<String>,
    threaded: bool,
}

fn opts() -> Opts {
    let mut o = Opts { shot: None, at: 3., size: [1280., 800.], offscreen: false, sized: false, mute: false, demo: false, files: Vec::new(), log: None, blank: false, bare: false, quit: None, profile: None, acts: Vec::new(), fxt: None, scale: 1., software: false, adapter: None, net: None, threaded: cfg!(any(windows, target_os = "android")) };
    #[cfg(not(target_os = "android"))]
    let mut a = std::env::args().skip(1);
    #[cfg(target_os = "android")]
    let mut a = android::args().into_iter(); // (the app's own folder as its profile, and a test's words: android.rs)
    while let Some(x) = a.next() {
        match x.as_str() {
            "--shot" => o.shot = a.next().map(PathBuf::from),
            "--at" => o.at = a.next().and_then(|v| v.parse().ok()).unwrap_or(3.),
            "--size" => {
                let v = a.next().unwrap_or_default();
                if let Some((w, h)) = v.split_once('x') {
                    o.size = [w.parse().unwrap_or(1280.), h.parse().unwrap_or(800.)];
                }
                o.sized = true;
            }
            "--offscreen" => o.offscreen = true,
            "--mute" => o.mute = true,
            "--demo" => o.demo = true,
            "--log" => o.log = a.next().map(PathBuf::from),
            "--blank" => o.blank = true,
            "--bare" => o.bare = true, // (the backdrop alone)
            "--quit" => o.quit = a.next().and_then(|v| v.parse().ok()),
            "--profile" => o.profile = a.next().map(PathBuf::from),
            "--fxt" => o.fxt = a.next().and_then(|v| v.parse().ok()), // (the backdrop's clock held there: one picture beside another)
            "--shot-scale" => o.scale = a.next().and_then(|v| v.parse().ok()).unwrap_or(1.),
            "--do" => o.acts = a.next().unwrap_or_default().split(',').map(str::to_string).collect(),
            "--software" => o.software = true,
            "--adapter" => o.adapter = a.next().map(|s| s.to_lowercase()),
            "--old-frame" => o.threaded = false, // (Windows: eframe's frame, as before frame.rs — till the real screen has said)
            "--net" => o.net = a.next(), // (where the internet is, for a test: a stand-in's address, or "real" — net.rs)
            "--mic" => voice::set_mic(a.next()), // (voice.rs: a recording heard in place of the microphone — the tests')
            "--one-copy" => {} // (a test run that takes its profile's lock all the same, as an app on the screen does: desktop.rs)
            "--agreement" => {} // ("Before you press play" shown in a test run too, as at a first start: about.rs reads it)
            "--cast-at" => cast::flag(a.next()), // (the tests' TVs and speakers: a stand-in's on this computer, at that address, and no search of the network — cast.rs)
            "--race" => race::flag(a.next()), // (Redline's race without the theme, on that circuit — or each song's own: race.rs)
            "--less-motion" => {} // (as if Windows' animation effects were off: cursor.rs reads it)
            "--pick" => bridge::scan::flag(a.next()), // (the tests' "Choose a picture": that picture, as if chosen in Windows' box — bridge/scan.rs)
            "--current-app" => takeover::flag(a.next()), // (the tests' stand-in for the folders the current app keeps its storage in — takeover.rs)
            "--intro" => intro::flag_now(), // (the intro played now, a test run too — intro.rs)
            "--intro-at" => intro::flag_at(a.next()), // (… its clock held there: pictures)
            "--intro-first" => intro::flag_first(), // (a test run as a real start: the intro plays, as at every start)
            "--intro-day" => intro::flag_day(true), // (… by day, or by night, whatever the clock says)
            "--intro-night" => intro::flag_day(false),
            "--intro-palette" => intro::flag_palette(a.next()), // (… in another of its palettes: molten, garnet, eclipse)
            "--search-look" => pages::search_look_flag(a.next()), // (home's Search in another look, for pictures: line, none — pages.rs)
            "--opens" => pages::opens_flag(a.next()), // (the app's opens so far, this one in: home's hint on the first ten — pages.rs)
            "--clock" => pages::clock(a.next()), // (home's line for that day of the week (0 Sunday), hour and pick of three: "5,17,2" — pages.rs)
            "--uninstall" | "--quiet" => {} // (setup.rs: the uninstaller, and without its window)
            "--install-root" => _ = a.next(), // (setup.rs: the tests' folder every install folder goes under)
            // (Windows' start for a netherflow:// link: the link the last thing read, anything after it — a quote in a
            // link breaking out of its "%1" — ignored, never a flag: links.rs)
            "--link" => {
                o.files.extend(a.next().map(PathBuf::from));
                break;
            }
            "--find-video" => _ = a.next(), // (why a song gets its music video, or none: main, then extreme/mv.rs's find_test)
            // (a flag that isn't one: said, and nothing opened — a mistyped test flag must never put a window on the screen)
            f if f.starts_with("--") => {
                eprintln!("netherflow: no such flag: {f}");
                std::process::exit(2);
            }
            // (Linux: the desktop hands song files over as file:// addresses — netherflow.desktop's %U, for its links)
            #[cfg(target_os = "linux")]
            _ if x.starts_with("file://") => o.files.push(PathBuf::from(file_path(&x))),
            _ => o.files.push(PathBuf::from(x)),
        }
    }
    o
}

// (off screen, the app paces its own frames — unless NETHERFLOW_AS_SCREEN asks for the screen's way: tools/resize-test)
fn paced(o: &Opts) -> bool {
    o.offscreen && std::env::var_os("NETHERFLOW_AS_SCREEN").is_none()
}

// (on the screen, DirectX 12 (Windows, as main() chooses it): each frame shown the moment it's drawn, never queued behind
// the last, and drawn when the screen asks for one: screen.rs, live)
fn mailbox(o: &Opts) -> bool {
    cfg!(windows) && !paced(o) && !o.software && std::env::var_os("WGPU_BACKEND").is_none()
}

// The window's least size, in points: either frame's (eframe's minimum; frame.rs's at the window's DPI, never bigger than
// its screen's work area). 960 × 600, the user's choice (20 Dec): two windows side by side on a full HD screen, the
// same layout whole at every size from there — under 1280 wide only small give: the bar's gaps, its volume slider
// (48 wide at the least, 120 from 1280) and the song's name a little smaller (screen.rs), Search's top result over its
// songs under 1200 (find.rs), the intro's status on a line of its own (lyrics/stage.rs). tests/monkey/sweep.py shows
// every screen from this size up
pub const MIN: [f32; 2] = [960., 600.];

// (where the person's own is kept: Windows' AppData\Local; Linux's data folder — XDG_DATA_HOME, else ~/.local/share)
fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
}

// (when the program began: --log's start readings count from it)
static MAIN_AT: std::sync::OnceLock<u128> = std::sync::OnceLock::new();
// (the steps inside the window's and graphics' set-up, marked as eframe calls its hooks: --log's start line)
static STEPS: std::sync::Mutex<Vec<(&'static str, u128)>> = std::sync::Mutex::new(Vec::new());
fn step(name: &'static str) {
    STEPS.lock().unwrap_or_else(|e| e.into_inner()).push((name, epoch_ms()));
}

// (which card a set of them draws on, the best first by these: a name asked for, a real card, DirectX 12, a separate one)
fn rank(name: &str, want: Option<&str>, real: bool, dx12: bool, discrete: bool) -> (bool, bool, bool, bool) {
    // (WGPU_ADAPTER_NAME, as wgpu's own: a card by a part of its name first — built-in graphics, say, for a test standing
    // in for a PC with no graphics card)
    let named = std::env::var("WGPU_ADAPTER_NAME").is_ok_and(|w| !w.is_empty() && name.to_lowercase().contains(&w.to_lowercase()));
    (named || want.is_some_and(|w| name.to_lowercase().contains(w)), real, dx12, discrete)
}

#[cfg(windows)]
fn luid(l: windows::Win32::Foundation::LUID) -> u64 {
    (l.HighPart as u32 as u64) << 32 | l.LowPart as u64
}

// (the card that will draw — the one graphics()' selector takes from all of them — told without opening any: a device
// made on a card loads its driver, tens of MB, for as long as the app runs. Its LUID, for warm_cards and wgpu to open
// that one alone; 0 where it can't be told, or WGPU_ settings steer wgpu: every card, as before. A separate card from a
// built-in one: by DXCore, which asks Windows and not the driver)
#[cfg(windows)]
fn drawing_card(want: Option<&str>, software: bool) -> u64 {
    use windows::Win32::Graphics::{DXCore, Dxgi};
    if std::env::vars_os().any(|(k, _)| k.to_string_lossy().starts_with("WGPU_") && k != "WGPU_ADAPTER_NAME") {
        return 0;
    }
    let pick = || -> Option<u64> {
        let dxgi = unsafe { Dxgi::CreateDXGIFactory1::<Dxgi::IDXGIFactory1>() }.ok()?;
        let all = (0..).map_while(|i| unsafe { dxgi.EnumAdapters1(i) }.ok()).map(|a| unsafe { a.GetDesc1() }).collect::<Result<Vec<_>, _>>().ok()?;
        let is_real = |d: &Dxgi::DXGI_ADAPTER_DESC1| d.Flags & Dxgi::DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0;
        // (asked only where there are two to tell apart: DXCore looks at every card, which can take it 40 ms)
        let two = !software && all.iter().filter(|d| is_real(d) && d.VendorId != 0x1414).count() > 1;
        let core: Option<DXCore::IDXCoreAdapterFactory> = if two { Some(unsafe { DXCore::DXCoreCreateAdapterFactory() }.ok()?) } else { None };
        let mut best = None;
        for d in all {
            let real = is_real(&d);
            // (the ones wgpu leaves out: Windows' basic display driver standing in for a card without its own)
            if real && d.VendorId == 0x1414 {
                continue;
            }
            if software {
                if !real {
                    return Some(luid(d.AdapterLuid));
                }
                continue;
            }
            let mut built_in = false;
            if let (true, Some(core)) = (real, &core) {
                let c: DXCore::IDXCoreAdapter = unsafe { core.GetAdapterByLuid(&d.AdapterLuid) }.ok()?;
                unsafe { c.GetProperty(DXCore::IsIntegrated, size_of::<bool>(), &mut built_in as *mut bool as *mut _) }.ok()?;
            }
            let name = String::from_utf16_lossy(&d.Description);
            let r = rank(name.trim_end_matches('\0'), want, real, true, real && !built_in);
            if best.is_none_or(|(b, _)| r >= b) {
                best = Some((r, luid(d.AdapterLuid)));
            }
        }
        best.map(|b| b.1)
    };
    pick().unwrap_or(0)
}

// (the start's longest wait: wgpu looks at the cards by making a DirectX 12 device on every one, one after another, and
// keeps one — a card that's never used can take more than a second of it. DirectX hands back a card's
// device already made at once, so each is made here as the program begins, on a thread of its own: side by side, and
// beside the window's own set-up. Held till the device that draws is made, then let go: cards_made. Not in a debug build
// or when WGPU_ settings steer wgpu: DirectX's debugging, which wgpu turns on there, must come before any device)
#[cfg(windows)]
static WARM: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);
#[cfg(windows)]
static DRAWING: (std::sync::Mutex<bool>, std::sync::Condvar) = (std::sync::Mutex::new(false), std::sync::Condvar::new());
#[cfg(windows)]
fn warm_cards(only: u64) {
    use windows::Win32::Graphics::{Direct3D, Direct3D12, Dxgi};
    if cfg!(debug_assertions) || std::env::vars_os().any(|(k, _)| k.to_string_lossy().starts_with("WGPU_")) {
        return;
    }
    let card = move |i: u32| unsafe {
        let a = Dxgi::CreateDXGIFactory1::<Dxgi::IDXGIFactory1>().and_then(|f| f.EnumAdapters1(i)).ok()?;
        let d = a.GetDesc1().ok()?;
        // (the one wgpu leaves out: Windows' basic display driver standing in for a card without its own)
        let basic = d.VendorId == 0x1414 && d.Flags & Dxgi::DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && String::from_utf16_lossy(&d.Description).contains("Microsoft Basic Render Driver");
        Some((a, basic, luid(d.AdapterLuid) == only || only == 0))
    };
    let all = std::thread::spawn(move || {
        let mut each = Vec::new();
        for i in 0.. {
            let Some((_, basic, wanted)) = card(i) else { break };
            if !basic && wanted {
                each.push(std::thread::spawn(move || unsafe {
                    let Some((a, ..)) = card(i) else { return };
                    let mut d: Option<Direct3D12::ID3D12Device> = None;
                    let _ = Direct3D12::D3D12CreateDevice(&a, Direct3D::D3D_FEATURE_LEVEL_11_0, &mut d);
                    // (held till wgpu has its own, on the card that draws)
                    let mut drawing = DRAWING.0.lock().unwrap_or_else(|e| e.into_inner());
                    while !*drawing {
                        drawing = DRAWING.1.wait(drawing).unwrap_or_else(|e| e.into_inner());
                    }
                    drop(drawing);
                    drop(d);
                }));
            }
        }
        each.into_iter().for_each(|t| drop(t.join()));
    });
    *WARM.lock().unwrap_or_else(|e| e.into_inner()) = Some(all);
}

// (the card that draws is chosen, every card's driver loaded: what's loaded stays loaded — a card let go takes its
// driver's code with it while the driver's own threads may still be in it; the code is shared anyway, what's freed is its
// memory — and warm_cards' own hold on the devices let go. Before egui-wgpu lets go of the other cards' adapters)
#[cfg(windows)]
fn cards_made() {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::{LibraryLoader, ProcessStatus, Threading};
    let mut all = [HMODULE::default(); 1024];
    let mut bytes = 0;
    if unsafe { ProcessStatus::K32EnumProcessModules(Threading::GetCurrentProcess(), all.as_mut_ptr(), size_of_val(&all) as u32, &mut bytes) }.as_bool() {
        for m in &all[..all.len().min(bytes as usize / size_of::<HMODULE>())] {
            let mut same = HMODULE::default();
            let flags = LibraryLoader::GET_MODULE_HANDLE_EX_FLAG_PIN | LibraryLoader::GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS;
            let _ = unsafe { LibraryLoader::GetModuleHandleExW(flags, PCWSTR(m.0 as *const u16), &mut same) };
        }
    }
    *DRAWING.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
    DRAWING.1.notify_all();
}

// (the room DirectX keeps for the pictures programs can read: one place each, and the app holds a few thousand at most.
// wgpu asks for a million, 32 MB of memory, resident from the start)
const VIEWS: u32 = 1 << 17;

#[cfg(windows)]
include!(concat!(env!("OUT_DIR"), "/fxc.rs"));

/// How the graphics card is asked for: its limits, its memory in small blocks, which card, how frames reach the screen.
fn graphics(o: &Opts) -> eframe::egui_wgpu::WgpuConfiguration {
    // (the graphics card's memory in small blocks, not wgpu's default big ones: a music player, not a game — 8 MB, never
    // more, anything bigger in a block of its own; MemoryUsage's grew to 64, and a new one, mostly empty, was
    // taken while playing once the window-size pictures smooth.rs keeps for its changes came: about 60 MB)
    use eframe::egui_wgpu::{wgpu, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    if let Some(dir) = profile_dir(o) {
        gfx::keep(dir); // (what's compiled is kept there between runs)
    }
    // (wgpu's own programs too — egui's, the start film's —: inside the app, else kept: vendor/wgpu-hal)
    #[cfg(windows)]
    let _ = wgpu_hal::dx12::FXC_KEPT.set((profile_dir(o).map(|d| d.join("programs")), FXC_SHIPPED));
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.device_descriptor = std::sync::Arc::new(|adapter: &wgpu::Adapter| {
        step("the window, the cards"); // (the window made, the graphics cards looked at: the device asked for next)
        #[cfg(windows)]
        cards_made();
        let base = if adapter.get_info().backend == wgpu::Backend::Gl { wgpu::Limits::downlevel_webgl2_defaults() } else { wgpu::Limits::default() };
        wgpu::DeviceDescriptor {
            label: Some("netherflow"),
            // (never more than the card has: an older phone's less than wgpu's default would leave it with no picture at all)
            required_limits: wgpu::Limits { max_texture_dimension_2d: 8192, max_non_sampler_bindings: VIEWS, ..base }.or_worse_values_from(&adapter.limits()),
            // (the card's clock: while the tests measure, and on the graphics built into the processor — perf.rs; DirectX 12:
            // compiled programs taken as they are, kept between runs — gfx::kept; Vulkan: its cache of them, the same — gfx::cached)
            required_features: perf::features(adapter) | adapter.features() & (wgpu::Features::PIPELINE_CACHE | if adapter.get_info().backend == wgpu::Backend::Dx12 { wgpu::Features::PASSTHROUGH_SHADERS | wgpu::Features::TEXTURE_FORMAT_NV12 } else { wgpu::Features::empty() }),
            // (a phone's blocks half as big: it has a few small textures beside the screen's own pictures, and every block's
            // empty rest is the app's memory too)
            memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: if cfg!(target_os = "android") { (4 << 20)..(4 << 20) } else { (8 << 20)..(8 << 20) } },
            ..Default::default()
        }
    });
    if o.software {
        // (--software: Windows' own software graphics, for a PC whose graphics card or driver can't be trusted — a PC with
        // no card at all gets it by itself)
        setup.native_adapter_selector = Some(std::sync::Arc::new(|all: &[wgpu::Adapter], _: Option<&wgpu::Surface<'_>>| {
            all.iter().find(|a| a.get_info().device_type == wgpu::DeviceType::Cpu).cloned().ok_or_else(|| "no software graphics on this PC".to_string())
        }));
    } else if cfg!(windows) {
        // (only DirectX 12 looked for — looking for Vulkan's cards too took a third to two thirds of a second at every
        // start; WGPU_BACKEND still chooses. Windows has it on every card, and on none: its own software one)
        if std::env::var_os("WGPU_BACKEND").is_none() {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
        }
        // (Windows: DirectX 12 where there is one — its frames reach the screen Windows' own way, so a window being
        // resized shows the last frame stretched to fit till the next one, never a white edge, and keeps up; Vulkan's
        // way round Windows lagged and showed white. Then a graphics card before the processor, a separate one first)
        // (WGPU_ADAPTER_NAME, as wgpu reads it, or --adapter: only a card whose name has those words — built-in graphics,
        // say, for a test on a PC that also has a strong card)
        let want = o.adapter.clone();
        setup.native_adapter_selector = Some(std::sync::Arc::new(move |all: &[wgpu::Adapter], surface: Option<&wgpu::Surface<'_>>| {
            let rank = |a: &wgpu::Adapter| {
                let i = a.get_info();
                rank(&i.name, want.as_deref(), i.device_type != wgpu::DeviceType::Cpu, i.backend == wgpu::Backend::Dx12, i.device_type == wgpu::DeviceType::DiscreteGpu)
            };
            all.iter().filter(|a| surface.is_none_or(|s| a.is_surface_supported(s))).max_by_key(|a| rank(a)).cloned().ok_or_else(|| "no graphics that can show the window".to_string())
        }));
    }
    // (off screen — the tests — frames don't wait for the display, which may be asleep (4 a second then): held to 60
    // a second in ui() instead)
    let present_mode = if paced(o) {
        wgpu::PresentMode::AutoNoVsync
    } else if mailbox(o) {
        wgpu::PresentMode::Mailbox
    } else {
        wgpu::PresentMode::AutoVsync
    };
    let surface = eframe::egui_wgpu::SurfaceConfig { present_mode, ..eframe::egui_wgpu::SurfaceConfig::HIGH_THROUGHPUT };
    WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(setup), surface, ..Default::default() }
}

const NO_OUT: &str = "◌ no sound output found";
const OFFLINE: &str = "◌ waiting for the internet: it carries on when it's back";
const OPENING: &str = "Opening your songs…";
const BLOCKED: &str = if cfg!(target_os = "android") { "◌ something on this phone is blocking NetherFlow's own connection" } else { "◌ something on this PC is blocking NetherFlow's own connection" };

// Why a song can't be had just now, and what's done about it in so many seconds: the status line's words
fn waiting(why: &str, then: &str, secs: u32) -> String {
    let what = match why {
        uploads::REFUSED if phone::on() => "YouTube says wait", // (a phone's page is narrow)
        uploads::REFUSED => "YouTube is slowing this connection down",
        uploads::NONE => "not found",
        "wouldn't play" => "it wouldn't play",
        w if uploads::no_answer(w) => "no answer yet",
        _ => "it wouldn't load",
    };
    let (n, unit) = if secs > 90 { (secs.div_ceil(60), "min") } else { (secs, "s") };
    format!("◌ {what}: {then} in {n}{}{unit}", if phone::on() { "\u{a0}" } else { " " }) // (never its "s" on a line alone)
}

#[cfg_attr(target_os = "android", allow(dead_code))]
fn main() -> eframe::Result {
    let _ = MAIN_AT.set(epoch_ms());
    #[cfg(not(target_os = "android"))] // (Android: Sing's AI runs inside the app, never a program of its own)
    if std::env::args().any(|a| a == "--ai") {
        netherflow_sound::ai_program(); // (Sing's AI: the engine starts this program again for it)
        return Ok(());
    }
    if let Some(i) = std::env::args().position(|a| a == "--test-video") {
        std::process::exit(extreme::mv::test_video(&std::env::args().nth(i + 1).unwrap_or_default())); // (the tests' music video: extreme/mv.rs)
    }
    let o = opts();
    #[cfg(windows)]
    let o = match setup::start(o) {
        Ok(r) => return r, // (the installer or the uninstaller, run: setup.rs)
        Err(o) => o,
    };
    crash::init(profile_dir(&o), !o.offscreen && !cfg!(target_os = "android"), o.software); // (a panic's line in crash.log: crash.rs)
    #[cfg(windows)]
    {
        let only = drawing_card(o.adapter.as_deref(), o.software);
        wgpu_hal::dx12::ONLY_CARD.store(only, std::sync::atomic::Ordering::Relaxed);
        if !o.software {
            warm_cards(only);
        }
    }
    // (the internet: a test reaches the real one only when it says so)
    net::init(match o.net.as_deref() {
        Some("real") => None,
        Some(at) => Some(at.trim_end_matches('/').to_string()),
        None => (o.offscreen || o.demo).then(String::new),
    });
    if let Some(i) = std::env::args().position(|a| a == "--find-video") {
        std::process::exit(extreme::mv::find_test(&std::env::args().nth(i + 1).unwrap_or_default())); // (why a song gets its video, or none: extreme/mv.rs)
    }
    // (one NetherFlow per profile: a second start hands the open one its files and ends — the tests' runs, off the
    // screen, side by side, never take the lock unless they're there to try it)
    if let Some(dir) = profile_dir(&o).filter(|_| !o.offscreen || std::env::args().any(|a| a == "--one-copy")) {
        update::wait_old(&dir); // (a restart into an update: the one before let go first — update.rs)
        if !desktop::claim(&dir, &o.files, o.offscreen) {
            return Ok(());
        }
    }
    Kept::ahead(profile_dir(&o));
    // (Windows told netherflow:// links are this exe's — a normal start only: links.rs)
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    if links::may_register(o.offscreen || o.demo || o.shot.is_some(), o.profile.is_some(), std::env::var_os("NETHERFLOW_NO_LINKS").is_some(), &exe) {
        std::thread::spawn(links::register);
    }
    let mut vp = egui::ViewportBuilder::default()
        .with_title("NetherFlow")
        .with_inner_size(o.size)
        .with_min_inner_size(MIN)
        .with_decorations(false)
        .with_drag_and_drop(true);
    // (Linux: the desktop knows the window by this name as its netherflow.desktop's — its icon and name in the dock)
    #[cfg(target_os = "linux")]
    {
        vp = vp.with_app_id("netherflow");
    }
    // (NetherFlow's icon — the current app's own, the word NOLOGO — with either frame; eframe's would show egui's. On
    // Windows an empty one here: the window wears the exe's own in the taskbar's colour, white on a dark one, at the
    // sizes Windows draws them (frame.rs, icon) — eframe would put its one picture back on, black, as the window's first
    // made active. Elsewhere the black one, assets/icon.ico)
    if cfg!(windows) {
        vp = vp.with_icon(egui::IconData::default());
    } else if let Ok(i) = image::load_from_memory(include_bytes!("../assets/icon.ico")) {
        let i = i.into_rgba8();
        vp = vp.with_icon(egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() });
    }
    if o.offscreen {
        // (the tests: off the screen, never taking the focus, not on the taskbar)
        vp = vp.with_position([-4000., -4000.]).with_active(false).with_taskbar(false);
        vp = vp.with_clamp_size_to_monitor_size(false); // (and as big as asked, past this screen's own size — the layout sweep's 2560 × 1440)
    }
    // (a normal start: maximized — not full screen —, restored to its own size in the middle of the screen; Snap and the
    // app's own frame as ever, frame.rs)
    let max = start_max(o.offscreen, o.sized);
    if max {
        vp = vp.with_maximized(true);
    }
    let wgpu_options = graphics(&o);
    let window_builder: Option<eframe::WindowBuilderHook> = Some(Box::new(|b| {
        step("the event loop"); // (the window made next — with either frame: frame.rs calls it as eframe does)
        b
    }));
    let no = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Wgpu, multisampling: 0, depth_buffer: 0, wgpu_options, window_builder, centered: max, ..Default::default() };
    #[cfg(windows)]
    if o.threaded {
        return frame::run(no, Box::new(move |cc| Box::new(App::new(cc, o)) as Box<dyn eframe::App>));
    }
    #[cfg(target_os = "linux")]
    x11_keyboard_or_say();
    // (Android: never here — its own way in, android.rs)
    eframe::run_native("NetherFlow", no, Box::new(move |cc| {
        #[cfg(target_os = "linux")]
        if max {
            filled_on_x11(cc);
        }
        Ok(Box::new(App::new(cc, o)))
    }))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel {
    Queue,
    Settings,
    Moods, // (the mood menu: under the header's Mood button)
    Eq,    // (the equalizer and the sound's tools: eq.rs)
    Together, // (Listen together: people.rs)
    Cast, // (Play on a TV or speaker: cast.rs)
    Sync, // (Settings › Sync: sync.rs)
}

/// A page over the whole window: the library, or one of its lists.
#[derive(Clone, PartialEq, Debug)]
pub enum View {
    Library,
    Liked,
    Playlist(String),
    Search,
    Saved,          // (saved on this device: saved.rs)
    Artist(String), // (an artist's page, an album's — by their ids: artist.rs)
    Album(String),
    Explore, // (explore.rs)
    Import,  // (a playlist brought in: bridge.rs)
    About,   // (about.rs)
    Podcasts, // (shows.rs: these three)
    Audiobooks,
    Concerts,
    Radio, // (live radio: shows.rs's fourth, stations.rs)
    Stats, // (stats.rs)
    Smart(&'static str), // (a smart playlist's page, by its id: follow.rs)
}

impl View {
    /// A list that Back leaves for the page it was opened from (the library's folders if that's unknown).
    fn is_folder(&self) -> bool {
        matches!(self, View::Liked | View::Playlist(_) | View::Saved | View::Import | View::Stats | View::Smart(_))
    }
}

/// A song's options (⋯), open by the button that asked (`by`: its box). `list`: the playlist the song was shown in;
/// `lists`: its second page — which playlist to add it to.
#[derive(Clone, PartialEq, Debug)]
pub struct Menu {
    pub t: Track,
    pub by: [f32; 4],
    pub list: Option<String>,
    pub lists: bool,
}

/// The small box that asks for a name: a new playlist's (`song`: put in it at once), or a playlist's new one (`rename`).
#[derive(Clone, PartialEq, Debug)]
pub struct Ask {
    pub title: &'static str,
    pub action: &'static str,
    pub value: String,
    pub song: Option<Track>,
    pub rename: Option<String>,
    pub fresh: bool, // (just opened: its field takes the keys)
}

/// What a press does: gathered while the screen is drawn, done after it (the tests' --do gives the same ones).
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Toggle,
    Phone(String), // (a press on the phone's screens, by its word: phone.rs)
    Next,
    Prev,
    Skip(f64),
    SeekTo(f64),
    Shuffle,
    Repeat,
    Like,
    Mute,
    Sounds, // (the sound button: sounds.rs)
    Vol(f32),
    Panel(Panel),
    Home(bool),
    Mood,
    Full,
    Sync(f32),
    Say(String),
    PlayRest(usize),
    PlayUp(usize),
    DropRest(usize),
    DropUp(usize),
    ClearUp,
    Move { up: bool, from: usize, to: usize },
    Open(View),
    Back,
    Esc, // (home in one press: screen.rs' keys)
    OpenAt(View), // (a list opened from the player's "from" link: scrolled to the song playing — pages.rs)
    PlayList(View, usize),
    ShuffleList(View),
    SongMenu(Menu),
    MenuOff,
    Enqueue(Track, bool),
    AddTo(String, Track),
    RemoveFrom(String, String),
    AskName(Ask),
    AskDone(bool),
    DeleteList(String),
    LikeOf(Track),
    PlayRecent(usize),
    Folders,
    Sort(String, &'static str),
    EditOrder,
    MoveSong(String, usize, usize),
    Find(String),                // (search for that: the search opened, if it isn't)
    Filter(&'static str),        // (the search's All, Songs, Artists, Albums)
    PlaySong(Track, Vec<Track>), // (a song found: it, and the list it plays in)
    ClearHistory,                // (the searches remembered: pressed twice)
    Set(&'static str, String), // (a Settings row's choice)
    View,                      // (V, the bar's cover: the other view)
    Vis,                       // (a press on the visualiser: its next look)
    // (each part's own presses, done in its own file)
    Story(story::Act),
    Presets(presets::Act),
    Gallery(gallery::Act),
    PcFonts(sysfonts::Act),
    Lyrics(lyrics::Act),
    Saved(saved::Act),
    Eq(eq::Act),
    Artist(artist::Act),
    Radio(radio::Act),
    Explore(explore::Act),
    Bridge(bridge::Act),
    About(about::Act),
    Shows(shows::Act),
    Stats(stats::Act),
    Edges(edges::Act),
    People(people::Act),
    Cast(cast::Act),
    Island(island::Act),
    Voice(voice::Act),
    Ahead(ahead::Act),
    Follow(follow::Act),
    Collab(collab::Act),
    Libsync(sync::Act),
    Sing(sing::Act),
    Race(race::Act),
    Trip(trip::Act),
    Takeover(takeover::Act),
    Update(update::Act),
    FolderPic(folderpics::Act),
    Own(ownsongs::Act),
    Min,
    Fold, // (the tests' own Minimise: a test window folded down shows nothing, not even on the taskbar — smoke-window.sh)
    Taskbar(bool, bool), // (the tests' own switch of the taskbar's colour, dark or not, and its value written late or not: the icon follows — frame.rs, smoke-window.sh)
    Size([f32; 2]), // (the tests' own ask for a window size, as Windows' snapping or another program asks: held to the least — frame.rs, smoke-window.sh)
    Max,
    Close,
}

/// What a thread of the app's has to say to its screen: what a search found (which search, and what).
pub enum Msg {
    Found(u64, search::Results),
    Files(u64, Vec<Track>), // (which opening it was, a folder's songs, their tags read)
    Last((u64, u64), Value), // (the last song and its long list, as they're kept: keep)
    /// A found song's stream: which load asked, from where in the song, and what to play (or why nothing).
    Stream(u64, f64, Result<uploads::Ready, String>),
    // (each part's own threads, heard in its own file)
    Story(story::Msg),
    Lyrics(lyrics::Msg),
    Saved(saved::Msg),
    Eq(eq::Msg),
    Artist(artist::Msg),
    Radio(radio::Msg),
    Explore(explore::Msg),
    Bridge(bridge::Msg),
    About(about::Msg),
    Shows(shows::Msg),
    Stats(stats::Msg),
    Edges(edges::Msg),
    People(people::Msg),
    Cast(cast::Msg),
    Island(island::Msg),
    Gallery(gallery::Msg),
    Voice(voice::Msg),
    Ahead(ahead::Msg),
    Follow(follow::Msg),
    Collab(collab::Msg),
    Libsync(sync::Msg),
    Sing(sing::Msg),
    Trip(trip::Msg),
    Takeover(takeover::Msg),
    Update(update::Msg),
    /// What a song's file is, read (plays.rs): which asking it was.
    Plays(u64, plays::Plays),
    /// Another start of NetherFlow, its song files handed over (desktop.rs).
    Again(Vec<PathBuf>),
    /// A netherflow:// link given at the start (links.rs).
    Link(String),
    /// A colour row's own colour picked (knobs.rs): its key, the colour.
    Pick(&'static str, u32),
    /// … the picker cancelled: its key, its choice and its own colour as kept before Yours was pressed.
    PickBack(&'static str, String, String),
}

// the kinds of stream this computer's sound engine plays (Opus, AAC): asked of it once, on a thread that can wait
fn can_play() -> Vec<&'static str> {
    static CAN: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    CAN.get_or_init(|| {
        let p: Value = serde_json::from_str(&netherflow_sound::probe()).unwrap_or_default();
        [("opus", "opus"), ("aac", "mp4a")].into_iter().filter(|k| p[k.0].as_bool().unwrap_or(false)).map(|k| k.1).collect()
    })
    .clone()
}

pub struct App {
    o: Opts,
    eng: engine::Engine,
    pl: Player,
    store: store::Store,
    icons: icons::Icons,
    covers: screen::Covers,
    lib: library::Library,
    page: Option<View>,
    page_scroll: f32,
    to_song: Option<String>, // (a list opened from the player's "from" link: the song playing, to be scrolled to once its row is laid out)
    folder_from: Option<(Option<View>, f32)>, // (the page a folder was opened from — None: home — and how far it was scrolled: Back and Esc return there)
    search_from: (Option<View>, f32, bool, Option<(Option<View>, f32)>), // (where Search was opened: the page it was over — None: no page — and how far that was scrolled, and home (true) or the song's page under it, and that page's own way back (folder_from): Esc goes back there — Act::Esc)
    lib_scroll: f32, // (where the library was scrolled to when a page opened from it: back, it's there again)
    page_at: f64, // (when it opened)
    from: Option<View>, // (the list the song playing was picked from)
    menu: Option<Menu>,
    ask: Option<Ask>,
    sure: Option<(String, f64)>, // (Delete, pressed once: the playlist, and until when a second press deletes it)
    find: String, // (a list's page: what its find box holds)
    finder: find::Finder, // (Search: its box, the search running, what was found)
    uploads: HashMap<String, Vec<search::Yt>>, // (a found song's uploads, where a search already came across them)
    tx: std::sync::mpsc::Sender<Msg>,
    rx: std::sync::mpsc::Receiver<Msg>,
    ctx: egui::Context,
    load: u64, // (which song's sound is being found: an answer for an earlier one is dropped)
    door: u16, // (the app's own door to a stream: stream.rs)
    fs: Option<uploads::Ready>, // (the stream playing)
    tries: u32,   // (the song playing: its stream asked for afresh this many times)
    tried: f64,   // (the song playing: where it was when its stream was last asked for afresh; none yet: -inf)
    unsaid: String, // (the status line's words from before "no sound output found")
    trouble: u32, // (songs in a row that wouldn't play: back to 0 at a song's end or a press that starts one — not at its first sound, which a host that refuses the rest gives every song)
    // (each part's own memory, in its own file)
    phone: phone::State,
    story: story::State,
    presets: presets::State,
    lyrics: lyrics::State,
    saved: saved::State,
    eq: eq::State,
    plays: plays::State,
    artist: artist::State,
    radio: radio::State,
    explore: explore::State,
    bridge: bridge::State,
    about: about::State,
    shows: shows::State,
    stats: stats::State,
    edges: edges::State,
    people: people::State,
    cast: cast::State,
    island: island::State,
    gallery: gallery::State,
    pcfonts: sysfonts::State,
    ovl: overlay::State,
    voice: voice::State,
    ahead: ahead::State,
    follow: follow::State,
    cursor: cursor::State,
    extreme: extreme::State,
    collab: collab::State,
    libsync: sync::State,
    sing: sing::State,
    race: race::State,
    themes: themes::State,
    trip: trip::State,
    fpics: folderpics::State, // (your pictures on the library's folders: folderpics.rs)
    own: ownsongs::State, // (your own song files: ownsongs.rs)
    takeover: takeover::State,
    update: update::State, // (Settings › Update: update.rs)
    volm: volume::Volm, // (the small volume slider's menu: volume.rs)
    sounds: sounds::Sounds, // (the sound button's menu: sounds.rs)
    spread: spread::State, // (the panels as a magazine's pages: spread.rs)
    kb: kbd::Kb, // (the keys: kbd.rs)
    sorts: serde_json::Map<String, Value>, // (the order chosen for each list: kept, as the page keeps it)
    opening: u64, // (song files opened: how many times — a pick counts too: open)
    last_kept: Option<((u64, u64), u64)>, // (the last song and its list as last kept: their prints and the store's change count after — keep, keep_at)
    lib_kept: Option<(u64, u64)>, // (the library as last kept: its print and the store's change count after — keep_lib)
    lib_kept_in: Option<(u64, std::thread::JoinHandle<Option<u64>>)>, // (… as read at the start: found on a thread of its own)
    edit: bool, // (a playlist's page: Edit order is on)
    song_drag: Option<usize>, // (the song held by its handle there)
    hold: Option<(i32, f64, u32)>, // (Settings: a − or + held down — which, when it counts next, how often it has)
    tl: timeline::Timeline, // (the timeline's looks: what they remember)
    ring: cover::Ring, // (the Cover view's beat ring: what it has heard)
    vis: vis::Vis,     // (the Visualiser: what it has heard, its clock, its look)
    folders: bool, // (home: the library's lists along its top — the app's "Folders on home" choice)
    strips: [f32; 3], // (how far home's rows of cards have been moved along)
    fake: std::collections::VecDeque<Vec<egui::Event>>, // (the tests' pretend pointer and keys: a frame's worth at a time)
    mood: usize,
    auto: Option<moods::Mood>, // (the mood is Auto: the colours of the cover of the song playing, when it has some)
    bg_kick: f32,              // (the Background beat: the kick, quick in and slow out)
    qn: String,
    qpic: Option<egui::TextureHandle>,
    pal: [[f32; 4]; 4], // (the page's colour, the two accents, the ink: eased toward the mood's)
    fx: [f32; 4],
    fx_t: f32,
    t: f64,
    flow: f64, // (the clock of what moves by itself — the app's own, unless a pause stops it: paused.rs)
    flow_at: f64,
    flow_k: f32,
    flow_hold: f64,
    flow_size: egui::Vec2,
    flow_heard: Option<[u8; 512]>,
    paused_at: f64, // (when the song last played: paused.rs)
    place: place::State, // (the song's page laid out your own way: place.rs)
    vol: f32,
    muted: bool,
    sync: f32,
    off_key: String, // (where the bar's Sync is kept for the upload playing — lyrics.rs's sync_for)
    home: bool,
    lyric_was: (bool, bool, String, String), // (where the lyrics were and their look, last frame: parts_tick's caller)
    playing: bool,
    resume: Option<f64>, // (the last song, shown and not loaded yet: where Play carries on from)
    panel: Option<Panel>,
    custom: bool, // (Settings shown as Customize, its third mode: knobs.rs)
    scroll: f32,
    drag: Option<(bool, usize)>,
    toast: Option<(String, f64, f64)>,
    status: String,
    bass_s: f32,
    bass_avg: f32,
    kick: f32,
    scrub: Option<f32>,
    scrub_at: Instant, // (when the timeline being dragged last moved the song: see the timeline in screen.rs)
    spin: [f32; 3], // (the ring's words, the cover in the play button, the mood's dot: turning while a song plays)
    /// The backdrop as one still picture (software graphics: Windows drawing it with the processor), and the colours it was last drawn in.
    still: bool,
    /// Software graphics (the backdrop starts Off there; the user's On makes it move), and a graphics error seen (still for good).
    soft: bool,
    fault: bool,
    drawn: [[f32; 4]; 4],
    /// The backdrop's frames counted (a quality may draw every other one), the last frame's real share of the clock, and
    /// the speed check's tally: frames and seconds of drawing it, and how many times running it came out too slow.
    fx_n: u32,
    gap: f32,
    speed: (u32, f32, u32),
    speed_on: (bool, Option<Panel>, Option<View>, &'static str, &'static str), // (the page, theme and background the check is on: a change, 2 s not counted)
    /// The Cover background's picture: whose cover it is, the window's size it was blurred for, and the picture.
    cover_bg: Option<(String, [u32; 3], std::sync::Arc<gfx::Pic>, Option<eframe::egui_wgpu::wgpu::Texture>, Option<eframe::egui_wgpu::wgpu::Texture>)>,
    /// How much the Cover background's own cover shows (eased): full by itself on the player's screen, faint under words.
    cover_k: f32,
    wheel: f32,
    kept_at: f64,
    maxed: bool,
    full: bool,
    full_from_max: bool, // (full screen from a filled window: filled again on the way out)
    glide: Option<motion::Glide>, // (full screen in and out, the window gliding: glide_press)
    full_k: f32, // (how far into full screen what makes room for the window's buttons is: the glide's own way, 0 or 1 at rest)
    px: egui::Vec2,      // (the window's size, in pixels, as last logged)
    shot_sent: bool,
    n: u64,
    t0: Instant,
    ft: Vec<f64>,
    fps_said: bool,
    did: usize,
    did_in: u64, // (the frame the last press went in: the next waits for two more)
    late: f64, // (how long presses were held for the ones before them to play out: the rest, and quitting, that much later)
    held: bool,
    rest: Option<(String, u64, u64)>, // (a rest:<s> step under way: its seconds, the frames made and drawn when it began)
    since: f64, // (how far what moves has moved since the last press: frames' time, each counted to 0.1 s as egui does)
    heard: std::cell::RefCell<(String, f64)>, // (the log's lines since the last press, and when it went in: a wait:<words> step's)
    dt: Option<f32>, // (what logic() leaves ui(): the frame's share of the clock for what moves; none, nothing to draw)
}

fn epoch_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

// The clock where the person is, in ms as epoch_ms counts them: Linux's (and Android's) local time — the C library's
// localtime_r, its offset from Greenwich (the zone /etc/localtime or TZ gives, summer time in). Windows: the world's
// clock, as it was — every Windows reading asks Windows' own clock first, this is only its fallback
pub(crate) fn local_ms() -> u128 {
    let ms = epoch_ms();
    #[cfg(unix)]
    {
        #[repr(C)]
        struct Tm { _f: [i32; 9], gmtoff: std::ffi::c_long, _zone: *const std::ffi::c_char }
        unsafe extern "C" {
            fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
        }
        let t = (ms / 1000) as i64;
        let mut tm = Tm { _f: [0; 9], gmtoff: 0, _zone: std::ptr::null() };
        if !unsafe { localtime_r(&t, &mut tm) }.is_null() {
            return (ms as i128 + tm.gmtoff as i128 * 1000).max(0) as u128;
        }
    }
    ms
}

// song files: a file as it is, a folder's songs (and its folders'), in their names' order
fn songs(p: &Path, out: &mut Vec<PathBuf>) {
    if p.is_dir() {
        let mut inside: Vec<PathBuf> = std::fs::read_dir(p).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
        inside.sort();
        for f in inside {
            songs(&f, out);
        }
    } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| tags::KINDS.contains(&e.to_lowercase().as_str())) {
        out.push(p.to_path_buf());
    }
}

// a few seconds of a made-up tune, for the tests' pretend songs: a kick, a bass note, a soft chord, a hat
// "#<a button's id>" for a place in a test's press ("click:#set-Autoplay-Off", "click:#mood~Ruby" for an id of two parts,
// "=" for a ":" in it): the middle of what was drawn under it last, wherever a look puts it
fn placed(ctx: &egui::Context, s: &str) -> String {
    let at = |p: &str| {
        let p = p.strip_prefix('#')?.replace('=', ":");
        let id = p.split_once('~').map_or(egui::Id::unique(&p), egui::Id::unique);
        ctx.read_response(id).map(|r| r.interact_rect.center())
    };
    s.split(':').map(|p| at(p).map_or(p.to_string(), |c| format!("{:.1}:{:.1}", c.x, c.y))).collect::<Vec<_>>().join(":")
}

// a test's pretend pointer or keys, as the frames of events they are: "click:x:y" (there, down, up), "hover:x:y", "wheel:dy", "drag:x:y:x:y",
// "type:words", "key:Enter", "key:shift+Tab" (shift+, ctrl+, alt+ held with it) — given to the window's own input (raw_input_hook); the
// real mouse and keyboard aren't touched
fn fake_events(s: &str) -> Option<Vec<Vec<egui::Event>>> {
    use egui::Event as E;
    let (name, arg) = s.split_once(':')?;
    let at = || {
        let (x, y) = arg.split_once(':')?;
        Some(egui::pos2(x.parse().ok()?, y.parse().ok()?))
    };
    let button = |pos, pressed| E::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    Some(match name {
        "hover" => vec![vec![E::PointerMoved(at()?)]],
        "click" => {
            let p = at()?;
            vec![vec![E::PointerMoved(p)], vec![button(p, true)], vec![button(p, false)]]
        }
        "drag" => {
            let mut n = arg.split(':').filter_map(|v| v.parse::<f32>().ok());
            let (a, b) = (egui::pos2(n.next()?, n.next()?), egui::pos2(n.next()?, n.next()?));
            vec![vec![E::PointerMoved(a)], vec![button(a, true)], vec![E::PointerMoved(a + (b - a) * 0.5)], vec![E::PointerMoved(b)], vec![button(b, false)]]
        }
        // ("pull:x:y:x:y": a drag held there, never let go — "up:x:y" lets it go: what it does while held, and after)
        "pull" => {
            let mut n = arg.split(':').filter_map(|v| v.parse::<f32>().ok());
            let (a, b) = (egui::pos2(n.next()?, n.next()?), egui::pos2(n.next()?, n.next()?));
            let mut f = vec![vec![E::PointerMoved(a)], vec![button(a, true)]];
            f.extend((1..=8).map(|i| vec![E::PointerMoved(a + (b - a) * (i as f32 / 8.))]));
            f
        }
        "up" => vec![vec![button(at()?, false)]],
        // ("dclick:x:y": two clicks there, a frame apart — a double-click)
        "dclick" => {
            let p = at()?;
            vec![vec![E::PointerMoved(p)], vec![button(p, true)], vec![button(p, false)], vec![button(p, true)], vec![button(p, false)]]
        }
        "type" => vec![vec![E::Text(arg.to_string())]],
        // ("press:words": each letter as a keyboard gives it — its key down with its character in one frame, the key up in
        // the next — so a shortcut's letter and a typed one meet as they do for real)
        "press" => arg
            .chars()
            .flat_map(|c| {
                let k = |pressed| egui::Key::from_name(&c.to_string()).map(|key| E::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
                [k(true).into_iter().chain([E::Text(c.to_string())]).collect(), k(false).into_iter().collect()]
            })
            .collect(),
        // ("rclick:x:y": the right button pressed and let go there)
        "rclick" => {
            let p = at()?;
            let b = |pressed| E::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
            vec![vec![E::PointerMoved(p)], vec![b(true)], vec![b(false)]]
        }
        // ("clicktype:x:y:words": a press, and the words typed the very next frame — into a box it opens, if it has the keys at once)
        "clicktype" => {
            let mut a = arg.splitn(3, ':');
            let p = egui::pos2(a.next()?.parse().ok()?, a.next()?.parse().ok()?);
            vec![vec![E::PointerMoved(p)], vec![button(p, true)], vec![button(p, false)], vec![E::Text(a.next()?.to_string())]]
        }
        "wheel" => vec![vec![E::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0., arg.parse().ok()?), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() }]],
        "key" => {
            let (held, name) = arg.rsplit_once('+').filter(|(_, k)| !k.is_empty()).unwrap_or(("", arg));
            let key = egui::Key::from_name(name)?;
            let ctrl = held.contains("ctrl");
            let modifiers = egui::Modifiers { shift: held.contains("shift"), ctrl, command: ctrl, alt: held.contains("alt"), ..Default::default() };
            let k = |pressed| E::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            if modifiers.is_none() {
                vec![vec![k(true)], vec![k(false)]]
            } else {
                vec![vec![E::ModifiersChanged(modifiers), k(true)], vec![k(false), E::ModifiersChanged(Default::default())]] // (held while it's pressed)
            }
        }
        _ => return None,
    })
}

/// The key a list's chosen order is kept under (the page's: its kind, a colon, its id).
pub fn sort_key(v: &View) -> String {
    match v {
        View::Playlist(id) => format!("playlist:{id}"),
        View::Liked => "liked:".into(),
        View::Library | View::Search | View::Explore | View::Import | View::About | View::Podcasts | View::Audiobooks | View::Concerts | View::Radio | View::Stats => String::new(),
        View::Saved => "saved:".into(),
        // ·
        View::Artist(_) | View::Album(_) => String::new(),
        View::Smart(_) => String::new(), // (follow.rs)
    }
}

fn demo_wav() -> PathBuf {
    let path = std::env::temp_dir().join("netherflow-native-demo.wav");
    if path.exists() {
        return path;
    }
    let (rate, secs) = (44100u32, 24u32);
    let n = rate * secs;
    let mut b = Vec::with_capacity(44 + n as usize * 4);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 4).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 0x0002_0001, rate, rate * 4, 0x0010_0004] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 4).to_le_bytes());
    let mut seed = 22222u32;
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let beat = t % 0.5;
        let kick = (std::f32::consts::TAU * (45. * beat + 75. * (1. - (-beat * 30.).exp()) / 30.)).sin() * (-beat * 9.).exp();
        let note = [55., 55., 65.41, 49.][(t / 2.) as usize % 4];
        let bass = (std::f32::consts::TAU * note * t).sin() * 0.35;
        let pad: f32 = [220., 277.18, 329.63].iter().map(|f| (std::f32::consts::TAU * f * t).sin()).sum::<f32>() * 0.07;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let hat = (seed >> 16) as f32 / 32768. - 1.;
        let hat = hat * (-((t + 0.25) % 0.5) * 60.).exp() * 0.18;
        let s = ((kick * 0.8 + bass + pad + hat) * 0.6 * 32767.) as i16;
        b.extend_from_slice(&s.to_le_bytes());
        b.extend_from_slice(&s.to_le_bytes());
    }
    let _ = std::fs::write(&path, b);
    path
}

// (what's kept: the tests' only where they say — never the person's own)
// (and --current-app's runs are tests too, whatever else they're given: the person's own store never gets its stand-in)
// (a settings folder named in profile.txt beside the program: the person's own when no --profile is given — so a build
// opens its usual folder however it's started)
fn profile_dir(o: &Opts) -> Option<PathBuf> {
    o.profile.clone().or_else(|| if o.offscreen || o.demo || takeover::given() { None } else { beside().or_else(|| data_dir().map(|d| d.join("NetherFlow-Native"))) })
}

fn beside() -> Option<PathBuf> {
    let s = std::fs::read_to_string(std::env::current_exe().ok()?.with_file_name("profile.txt")).ok()?;
    Some(PathBuf::from(s.trim())).filter(|p| !p.as_os_str().is_empty())
}

// What the app starts from that needs no window and no graphics card: what's kept, the library, the last song's list, the
// app's own faces and its logo. Read from the start on a thread of its own (KEPT), beside the window's making and the
// card's driver being loaded — a quarter of a second at the least —, where it all came after them; with no such thread
// to be had, as the app is made
struct Kept {
    store: store::Store,
    lib_json: std::sync::Arc<Value>,
    lib: library::Library,
    list: Vec<Track>,
}
static KEPT: std::sync::Mutex<Option<std::thread::JoinHandle<Kept>>> = std::sync::Mutex::new(None);

impl Kept {
    fn ahead(dir: Option<PathBuf>) {
        *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = std::thread::Builder::new().name("kept".into()).spawn(move || Self::read(dir)).ok();
    }
    fn read(dir: Option<PathBuf>) -> Self {
        std::thread::scope(|s| {
            s.spawn(|| (fonts::ahead(dir.as_deref()), cfg!(target_os = "android") || icons::logo().is_some())); // (a phone's screens draw no logo)
            let store = store::Store::open(dir.clone());
            let lib_json = store.shared("netherflow.library"); // (made from its words once, here and for the print: App::new)
            let lib = library::Library::read(&lib_json, store.json("netherflow.history"));
            let list = newest::list(store.json("netherflow.last"), &lib).into_iter().filter(|t| t.src.is_empty() || Path::new(&t.src).exists()).collect(); // (past 5,000: as stretches of its list — newest.rs)
            Self { store, lib_json, lib, list }
        })
    }
}

impl App {
    // The graphics card's part of the start, in two — and of a card opened anew, a phone's whose graphics fell over
    // (android.rs). First: its errors written down, never a crash, before anything is made on it (crash.rs), and the
    // backdrop's programs made on threads of their own while the rest starts — on DirectX each takes its time —, the
    // background `first`'s among them
    fn card_begin(rs: &eframe::egui_wgpu::RenderState, ctx: &egui::Context, first: usize) -> std::thread::JoinHandle<gfx::Gfx> {
        crash::watch(&rs.device, &rs.adapter.get_info(), ctx.clone());
        gfx::gone();
        let (device, format, ctx) = (rs.device.clone(), rs.target_format, ctx.clone());
        let soft = rs.adapter.get_info().device_type == eframe::egui_wgpu::wgpu::DeviceType::Cpu;
        let job = std::thread::spawn(move || gfx::Gfx::new(&device, format, ctx, first, soft));
        race::gpu(rs); // (Redline's race: its programs made on the same graphics card, as it loads — race.rs)
        job
    }
    // … then those waited for, and the rest that's made on it (on the thread that draws: read_card_with is its own)
    fn card_ready(rs: &eframe::egui_wgpu::RenderState, job: std::thread::JoinHandle<gfx::Gfx>) {
        rs.renderer.write().callback_resources.insert(job.join().expect("the backdrop's programs"));
        story::gpu(rs); // (a story's backdrop, drawn off the screen: story.rs)
        perf::gpu(rs); // (the card's clock: the tests' frame costs, the built-in graphics' Background quality — perf.rs)
        smooth::gpu(rs); // (what opens and closes, drawn as one layer: smooth.rs)
        // (the letters' atlas is whole only on the card: what reads it reads it back — vendor/epaint texture_atlas.rs)
        eframe::egui::epaint::read_card_with(rs.renderer.read().atlas_reader(&rs.device, &rs.queue));
        tiles::gpu(rs); // (the folders' fronts: the scene, drawn for them — tiles.rs)
        rs.renderer.write().callback_resources.insert(extreme::Gpu::new(rs.target_format)); // (Extreme lyrics' passes: made when they first show)
    }
    // The graphics card gone — a phone's: its device lost, or a fault in it (android.rs) —: all that was made on it let go,
    // to be made on the next as it's shown (a picture missed here isn't drawn, no more). The song knows nothing of it
    #[cfg(target_os = "android")]
    fn forget(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        crash::CARDS.fetch_add(1, Relaxed);
        std::thread::spawn(gfx::gone); // (not waited for: the card's driver may have hung with that in its hands)
        intro::gone();
        race::gone();
        wall::gone();
        smooth::gone();
        story::gone();
        tiles::gone();
        letters::gone();
        screen::gone();
        crash::aside((std::mem::take(&mut self.covers), self.cover_bg.take(), std::mem::take(&mut self.icons), std::mem::take(&mut self.race)));
        self.themes.gone();
        if !self.qn.is_empty() {
            self.q_start();
        }
        self.extreme_let_go();
        self.ctx.data_mut(|d| {
            d.remove_by_type::<((f32, f32, f32), egui::TextureHandle)>(); // (cover.rs: the record's grooves)
            d.remove_by_type::<(f32, egui::TextureHandle)>(); // (ui.rs: the grooves)
        });
        egui::epaint::START_OVER.store(true, Relaxed); // (the letters' own picture, whole)
        egui::epaint::read_card_with(|| None); // (till the next: card_ready)
    }

    fn new(cc: &eframe::CreationContext, o: Opts) -> Self {
        let mut marks = std::mem::take(&mut *STEPS.lock().unwrap_or_else(|e| e.into_inner()));
        marks.push(("the device", epoch_ms())); // (the device, egui's own program, the window's surface)
        #[cfg(target_os = "android")]
        android::ready(&cc.egui_ctx);
        if cfg!(target_os = "android") || std::env::var_os("NETHERFLOW_KOTLIN").is_some() {
            phone::start();
        }
        let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|t| t.join().ok());
        let Kept { mut store, lib_json, lib, list } = kept.unwrap_or_else(|| Kept::read(profile_dir(&o)));
        // (Your PC's fonts' rows, read only as one shows — Windows' own frame adds it there: frame.rs)
        #[cfg(not(windows))]
        cc.egui_ctx.add_font_provider(std::sync::Arc::new(crate::sysfonts::Faces));
        crate::extreme::mv::link_moved(&mut store); // (an old Your video's link: behind Extreme lyrics now)
        pages::opened(&mut store); // (one more open of the app, counted: home's hint shows on the first ten — pages.rs)
        let gfx = cc.wgpu_render_state.as_ref().map(|rs| Self::card_begin(rs, &cc.egui_ctx, gfx::scene(themes::first_scene(&store)).unwrap_or(0)));
        dwrite::install(); // (each glyph drawn as Chromium draws the page's: dwrite.rs)
        fonts::emoji_start(&store.get("netherflow.emoji")); // (Settings › Emoji font: the one kept, put in use by install)
        fonts::install(&cc.egui_ctx, store.dir()); // (and the user's own fonts in the profile's fonts folder, if any)
        marks.push(("fonts", epoch_ms()));
        screen::window_corners(cc, mailbox(&o));
        if o.offscreen {
            // (the tests: nothing in Windows' media box, no media key taken from what the person's really listening to)
            std::env::set_var("NETHERFLOW_NO_MEDIA_BOX", "1");
        }
        if o.mute {
            // (and nothing heard: the engine's own switch for tests — everything done, silence given out at its last step)
            std::env::set_var("NETHERFLOW_SOUND_MUTE", "1");
        }
        let ctx = cc.egui_ctx.clone();
        let eng = engine::Engine::start(move || ctx.request_repaint());
        fonts::pick(&store.get("netherflow.font")); // (Settings › Lyrics font: the pair kept — its faces opened when first drawn)
        let _ = screen::COVER_DIR.set(store.dir().map(|d| d.join("covers"))); // (covers kept between runs: screen.rs)
        uploads::kept_load(store.json("netherflow.vids")); // (the uploads found for songs, kept between runs: uploads.rs)
        net::pace_load(store.json("netherflow.ytpace")); // (what YouTube was asked lately: started again, not twenty lookups more — net.rs)
        let mood = moods::kept(store.get("netherflow.mood"));
        let m = &moods::MOODS[mood];
        let vol = store.get("netherflow.vol").parse::<f32>().map_or(1., |v| v.clamp(0., 3.));
        egui::epaint::KEEP_WHOLE.store(crate::lyrics::anim::pick(&store) == "NFF", std::sync::atomic::Ordering::Relaxed); // (NFF's letters kept whole from the first: update)
        let mut pl = Player::new(epoch_ms() as u64);
        pl.repeat = Repeat::from(store.get("netherflow.repeat"));
        pl.shuffle = store.get("netherflow.shuffle") == "On";
        // (whether the library as read is what's kept — its print then — found on a thread of its own: keep_lib then
        // needn't make it all at the first song played)
        let lib_kept_in = {
            let (v, h) = (lib_json, store.shared("netherflow.history"));
            let rev = store.rev("netherflow.library");
            std::thread::Builder::new().name("lib-print".into()).spawn(move || {
                let l = library::Library::read(&v, &h);
                let print = (l.json() == *v).then(|| l.print());
                drop((l, v, h));
                extreme::trim(); // (the start's copies given back)
                print
            }).ok().map(|j| (rev, j))
        };
        let folders = store.get("netherflow.folders") == "On";
        let sorts = store.json("netherflow.libsort").as_object().cloned().unwrap_or_default();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut app = Self {
            eng,
            pl,
            store,
            icons: icons::Icons::default(),
            covers: HashMap::new(),
            lib,
            page: None,
            page_scroll: 0.,
            to_song: None,
            folder_from: None,
            search_from: (None, 0., true, None),
            lib_scroll: 0.,
            page_at: 0.,
            from: None,
            menu: None,
            ask: None,
            sure: None,
            fake: Default::default(),
            folders,
            strips: [0.; 3],
            find: String::new(),
            finder: Default::default(),
            uploads: HashMap::new(),
            tx,
            rx,
            ctx: cc.egui_ctx.clone(),
            load: 0,
            door: stream::start().unwrap_or(0),
            fs: None,
            tries: 0,
            tried: f64::NEG_INFINITY,
            unsaid: String::new(),
            trouble: 0,
            sorts,
            last_kept: None,
            opening: 0,
            lib_kept: None,
            lib_kept_in,
            edit: false,
            song_drag: None,
            hold: None,
            tl: timeline::Timeline::new(),
            ring: cover::Ring::new(),
            vis: vis::Vis::new(),
            mood,
            auto: None,
            bg_kick: 0.,
            qn: String::new(),
            qpic: None,
            pal: [ui::rgbf(m.bg), ui::rgbf(m.a), ui::rgbf(m.b), ui::rgbf(m.ink)],
            fx: m.fx,
            fx_t: 0.,
            t: 0.,
            flow: 0.,
            flow_at: 0.,
            flow_k: 1.,
            flow_hold: 0.,
            flow_size: egui::Vec2::ZERO,
            flow_heard: None,
            paused_at: 0.,
            place: Default::default(),
            vol,
            muted: false,
            sync: 0.,
            off_key: String::new(),
            home: true,
            lyric_was: Default::default(),
            playing: false,
            resume: None,
            panel: None,
            custom: false,
            scroll: 0.,
            drag: None,
            toast: None,
            status: String::new(),
            bass_s: 0.,
            bass_avg: 0.,
            kick: 0.,
            scrub: None,
            scrub_at: Instant::now(),
            spin: [0.; 3],
            still: false, // (set below, from soft and the saved quality)
            // (NF_TEST_NOT_STILL: the tests' word, on a machine with no card — tests/linux —, to do as on one)
            soft: std::env::var_os("NF_TEST_NOT_STILL").is_none() && cc.wgpu_render_state.as_ref().is_some_and(|rs| rs.adapter.get_info().device_type == eframe::egui_wgpu::wgpu::DeviceType::Cpu),
            fault: false,
            drawn: [[0.; 4]; 4],
            fx_n: 0,
            gap: 0.,
            speed: (0, -2., 0),
            speed_on: (true, None, None, "", ""),
            cover_bg: None,
            cover_k: 0.,
            wheel: 0.,
            kept_at: 0.,
            maxed: false,
            full: false,
            full_from_max: false,
            glide: None,
            full_k: 0.,
            px: egui::Vec2::ZERO,
            shot_sent: false,
            n: 0,
            t0: Instant::now(),
            ft: Vec::new(),
            fps_said: false,
            phone: phone::State::new(),
            story: Default::default(),
            presets: Default::default(),
            lyrics: Default::default(),
            saved: Default::default(),
            eq: Default::default(),
            plays: Default::default(),
            artist: Default::default(),
            radio: Default::default(),
            explore: Default::default(),
            bridge: Default::default(),
            about: Default::default(),
            shows: Default::default(),
            stats: Default::default(),
            edges: Default::default(),
            people: Default::default(),
            cast: Default::default(),
            island: Default::default(),
            gallery: Default::default(),
            pcfonts: Default::default(),
            ovl: Default::default(),
            voice: Default::default(),
            ahead: Default::default(),
            follow: Default::default(),
            cursor: Default::default(),
            extreme: Default::default(),
            collab: Default::default(),
            libsync: Default::default(),
            sing: Default::default(),
            race: Default::default(),
            themes: Default::default(),
            trip: Default::default(),
            fpics: Default::default(),
            own: Default::default(),
            takeover: Default::default(),
            update: Default::default(),
            volm: Default::default(),
            sounds: Default::default(),
            spread: Default::default(),
            kb: Default::default(),
            did: 0,
            did_in: 0,
            late: 0.,
            held: false,
            rest: None,
            since: 0.,
            heard: Default::default(),
            dt: None,
            o,
        };
        app.still = app.soft && app.bgq().still;
        marks.push(("the app", epoch_ms()));
        if let (Some(rs), Some(job)) = (cc.wgpu_render_state.as_ref(), gfx) {
            Self::card_ready(rs, job);
            if !settings::phone_card() {
                cc.egui_ctx.add_plugin(gfx::Frosted); // (the panels' frost: what's under them, the app's own words too — gfx.rs)
            }
        }
        if !app.o.threaded && !app.soft {
            desktop::Rest::start(&cc.egui_ctx); // (eframe's own frame rests when nothing moves, as Windows' does: desktop.rs)
        }
        if let Some(rs) = cc.wgpu_render_state.as_ref() {
            intro::begin(rs, app.o.offscreen || app.o.demo, app.store.get(intro::KEY) == "Off"); // (the intro, at every start — intro.rs)
        }
        marks.push(("shaders waited for", epoch_ms()));
        app.apply_volume();
        flow::set_visitor(app.store.get("netherflow.fsvisitor"));
        app.parts_start();
        app.again_start();
        // the last song and its list: shown as they were left, Play carries on
        let last = app.store.shared("netherflow.last");
        let (by, mut up) = newest::added(&last);
        let mut list = list;
        if list.is_empty() {
            list.extend(by.clone().or_else(|| (!up.is_empty()).then(|| up.remove(0)))); // (its own files are all gone: what was added to it is there)
        }
        if let Some((i, here)) = newest::place(&last, &list) {
            // (the song playing isn't the list's there — added by hand, or past the songs kept —: that one, and the list after it)
            let by = by.filter(|_| !here);
            // (the list as it was kept: in order, what's played of it before the song; shuffled, its go round carried on)
            app.pl.play_list(&list, i);
            app.radio_back(&last["auto"]);
            if !app.pl.shuffling() {
                app.pl.queue.rotate_right(i);
                app.pl.qi = i;
            }
            let round = app.store.json("netherflow.shufround").clone();
            app.pl.round_back(&round);
            app.resume = Some(last["at"].as_f64().filter(|_| here || by.is_some()).unwrap_or(0.));
            app.pl.added_back(by, up);
            app.from = if app.o.demo { None } else { app.newest_from(&last["f"]) }; // (where it was picked from, back with it: newest.rs)
        }
        if app.o.demo {
            let wav = demo_wav().to_string_lossy().into_owned();
            let names = [("Crystal clear", "The Testers"), ("नया गीत", "परीक्षक"), ("புதிய பாடல்", "சோதனையாளர்கள்"), ("కొత్త పాట", "పరీక్షకులు"), ("নতুন গান", "পরীক্ষক"), ("أغنية جديدة", "المختبرون"), ("Night drive 🌙✨ ★ ♪ ♥", "Neon & the 808s 🎧"), ("A very long name for a song that will not fit in the row it is given, not even nearly", "Somebody with a long name too, and friends")];
            let list: Vec<Track> = names.iter().enumerate().map(|(i, (t, a))| Track { id: format!("demo:{i}"), title: t.to_string(), artist: a.to_string(), album: "Demo".into(), src: wav.clone(), dur: 24., ..Default::default() }).collect();
            if let Some(t) = app.pl.play_list(&list, 0) {
                app.start(t, 0.);
            }
        }
        app.q_start();
        cc.egui_ctx.set_zoom_factor(settings::zoom(app.ui_size()));
        if let Some(rs) = &cc.wgpu_render_state {
            let g = rs.adapter.get_info();
            app.note(format!("graphics {} | {:?} | {:?}", g.name, g.device_type, g.backend));
        }
        marks.push(("the rest", epoch_ms()));
        let mut from = MAIN_AT.get().copied().unwrap_or(0);
        let mut line = format!("start ms (main {from})"); // (when main began, by the wall clock: the program's own loading before it)
        for (name, at) in marks {
            line += &format!(" | {name} {}", at.saturating_sub(from));
            from = at;
        }
        app.note(line);
        let mut files = Vec::new();
        for f in app.o.files.clone() {
            // (a netherflow:// link: opened once the app's parts are up — links.rs)
            match f.to_str().filter(|l| links::is_link(l)) {
                Some(l) => _ = app.tx.send(Msg::Link(l.to_string())),
                None => files.push(f),
            }
        }
        app.open(files);
        app
    }

    // the tests' gpu:error (a buffer the card is asked for wrongly), gpu:scenes (every background but Smoke one this card
    // can't make: gfx.rs), gpu:lost (the device gone, as a driver's reset leaves it) and panic; on a phone, gpu:panic and
    // gpu:hang (a fault in the next picture's drawing, or no answer for 40 s: android.rs)
    fn force(&mut self, name: &str) -> Option<&'static str> {
        use eframe::egui_wgpu::wgpu;
        let rs = intro::RS.get();
        match name {
            "gpu:error" => {
                let rs = rs?;
                let d = &rs.device;
                let _ = d.create_buffer(&wgpu::BufferDescriptor { label: Some("forced"), size: 3, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::VERTEX, mapped_at_creation: false });
                Some("forced")
            }
            "gpu:scenes" => {
                gfx::BREAK.store(true, std::sync::atomic::Ordering::Relaxed);
                Some("forced")
            }
            "gpu:lost" => {
                rs?.device.destroy();
                Some("forced")
            }
            #[cfg(target_os = "android")]
            "gpu:panic" | "gpu:hang" => {
                android::TRY.store(1 + (name == "gpu:hang") as u32, std::sync::atomic::Ordering::Relaxed);
                Some("forced")
            }
            "panic" => panic!("forced by the tests"),
            _ => None,
        }
    }

    // a graphics error: the backdrop drawn still from then on, as on software graphics; the device lost: the app starts
    // again — on software graphics if it was already a start after a loss — the tests only told (crash.rs)
    fn gpu_trouble(&mut self, ctx: &egui::Context) {
        use std::sync::atomic::Ordering::Relaxed;
        if crash::FAULT.swap(false, Relaxed) {
            if !self.still {
                self.note("graphics error -> the backdrop still".into());
            }
            self.fault = true;
        }
        self.still = self.fault || (self.soft && self.bgq().still); // (software graphics: still until the user's On)
        if self.t > 1. && !intro::covers() && crash::TELL.swap(false, Relaxed) {
            let n = self.background();
            self.toast = Some((format!("{n} closed the app last time: Smoke for now"), self.t, self.t + 7.));
        }
        // (a phone's opens another by itself: android.rs)
        if !cfg!(target_os = "android") && crash::LOST.swap(false, Relaxed) {
            self.note("graphics device lost -> start again".into());
            if crash::again() {
                self.act(ctx, Act::Close); // (closed as ever: what's kept, kept)
            }
        }
    }

    fn note(&self, line: String) {
        let at = std::time::Instant::now();
        if self.did < self.o.acts.len() {
            let mut h = self.heard.borrow_mut();
            h.0 += &line;
            h.0.push('\n');
        }
        if let Some(p) = &self.o.log {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                let _ = writeln!(f, "{line}");
            }
        }
        smooth::logged(at.elapsed().as_secs_f64()); // (not counted in a frame's time: smooth.rs)
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), self.t, self.t + 2.8));
    }

    // 0…100 %: the player's own volume; past it, the booster (the engine's gain after everything, to 300 %)
    fn apply_volume(&mut self) {
        // (the tests' --mute: the players at their level, so what moves with the music hears it — the booster, after the
        // spectrum is taken, at nothing, and the engine's own test switch besides: no sound leaves it)
        let quiet = self.muted;
        let level = if quiet { 0. } else { self.vol.min(1.) };
        for id in 0..2 {
            self.eng.send(json!({ "op": "vol", "id": id, "v": level * self.eq_level() })); // (eq.rs: Loudness, Levelled)
        }
        self.eng.send(json!({ "op": "boost", "g": if self.o.mute { 0. } else if !quiet && self.vol > 1. { self.vol } else { 1. } }));
        self.eq_route(); // (eq.rs: the spectrum's range follows the level)
    }

    fn set_volume(&mut self, v: f32, muted: bool) {
        self.vol = v.clamp(0., 3.);
        self.muted = muted;
        self.apply_volume();
        if self.vol > 2. && !muted && self.store.get("netherflow.loudsaid").is_empty() {
            self.store.set("netherflow.loudsaid", "1");
            self.toast = Some(("Past 200%: very loud. Go easy, more so on headphones.".into(), self.t, self.t + 7.));
        }
        self.store.set("netherflow.vol", if self.vol == 1. { String::new() } else { self.vol.to_string() });
    }

    // song files and folders of them (dropped on the window, or given as the program's arguments): their tags are read — a
    // few files' here, a folder's beside the window —, and they become the list, the first plays (not over a song picked, or
    // others opened, meanwhile)
    fn open(&mut self, given: Vec<PathBuf>) {
        self.opening_over();
        let few = given.len() <= 8 && !given.iter().any(|f| f.is_dir());
        let read = move || {
            let mut files = Vec::new();
            given.iter().for_each(|f| songs(f, &mut files));
            tags::tracks(&files)
        };
        if few {
            return self.open_list(read());
        }
        self.toast = Some((OPENING.into(), self.t + 1., self.t + 60.)); // (said if it takes over a second)
        let (n, tx, ctx) = (self.opening, self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Files(n, read()));
            ctx.request_repaint();
        });
    }

    // (a folder still being read doesn't take over any more, nor say it's opening)
    fn opening_over(&mut self) {
        self.opening += 1;
        self.toast.take_if(|x| x.0 == OPENING);
    }

    fn open_list(&mut self, mut list: Vec<Track>) {
        list.iter_mut().for_each(|t| self.own_apply(t)); // (their names and artists as you made them — ownsongs.rs)
        if let Some(t) = self.pl.play_list(&list, 0) {
            self.from = None; // (only once they play: none given at the start, the kept "from" stays — newest.rs)
            self.start(t, 0.);
        }
    }

    /// A song picked from a page's list (a playlist, album, show, Search, the Library): the page closes and the player shows
    /// it — or, with Settings › Open the player when a song starts Off, it plays and the page stays, home where it was.
    pub(crate) fn start_page(&mut self, t: Track, at: f64) {
        let (page, home) = (self.page.take(), self.home);
        self.start(t, at);
        if phone::on() {
            (self.page, self.phone.open) = (page, self.open_player()); // (a phone's player slides up over the page)
        } else if !self.open_player() {
            (self.page, self.home) = (page, home);
        }
    }

    /// Settings › Open the player when a song starts (On till it's turned off).
    pub(crate) fn open_player(&self) -> bool {
        self.store.get("netherflow.openplayer") != "Off"
    }

    /// Windows' media box, a phone's notification: the song's name and cover (not in the tests) — its cover once the terms are
    /// agreed to, said again then (about.rs).
    pub(crate) fn say_meta(&mut self, t: &Track) {
        self.eng.send(json!({ "op": "meta", "title": t.title, "artist": t.artist, "album": t.album, "art": if t.art.is_empty() || !self.about_agreed() { String::new() } else { search::art_url(&t.art, 600) } }));
    }

    // a song played: a file at once, a found song once its stream is found
    fn start(&mut self, t: Track, at: f64) {
        if self.tg_pick(&t) {
            return; // (a guest's own pick in Listen together: sent to the session instead — people/together.rs)
        }
        self.radio.let_go(); // (a song waited for till now, this one or another, doesn't start by itself later)
        (self.tries, self.tried) = (0, if t.ep.is_empty() { f64::NEG_INFINITY } else { at }); // (an episode's address stays the same)
        self.sync_for(""); // (the bar's Sync: the song's own once its upload is known — lyrics.rs)
        // (playing before it's loaded: a stream ready at once — its start kept, or found ahead — is given to the engine
        // right in load_song, paused if this was still false: Play on the song left from last time stayed at 0.2 s, its
        // lyrics on their intro — 12 Dec)
        self.playing = true;
        self.load_song(&t, at);
        if !t.ep.is_empty() {
            self.tried = self.eng.p[0].now(); // (one heard before: from where it was left — shows.rs)
        }
        self.parts_song(&t, at);
        self.say_meta(&t);
        self.resume = None;
        self.home = false;
        self.note(format!("play {} | {}", t.title, t.artist));
        #[cfg(target_os = "android")]
        if self.status == "● loading" && self.about_agreed() {
            android::first(&t, at);
        }
        if !t.id.starts_with("demo:") {
            self.lib.remember(&t);
            self.keep_lib();
        }
        self.keep(false);
    }

    // a song's sound: a file's at once; a found song's looked for on a thread of its own (its upload, that upload's
    // stream), the engine given it when it's found — the song before stopped meanwhile
    fn load_song(&mut self, t: &Track, at: f64) {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        static NOW: AtomicU64 = AtomicU64::new(0); // (the load it's at, for the threads of the songs passed over)
        self.load += 1;
        NOW.store(self.load, Relaxed);
        self.fs = None;
        // (readied in the engine's other player — Smooth mix, an album's next track — it's playing already: radio.rs)
        if let Some(r) = self.radio_mixed(t) {
            if !t.src.is_empty() || self.saved_file(t).filter(|_| t.ep.is_empty()).is_some() {
                // (a file's own sound, or a saved song's: as it plays below — by the song, not the itag: a found Audius
                // stream has itag 0 too)
                let up = if t.src.is_empty() { self.saved_off(t) } else { String::new() };
                self.sync_for(&up);
                return self.status.clear();
            }
            self.sync_for(&lyrics::off_upload(&r));
            self.status = "◆ full song | smooth mix".into(); // (the page's playTrack, mixed)
            return self.fs = Some(r);
        }
        // (a file's own sound, or a found song's copy saved on this device: saved.rs — an episode's, from where it was left: shows.rs)
        if let Some(src) = Some(t.src.clone()).filter(|s| !s.is_empty()).or_else(|| self.saved_file(t).filter(|_| t.ep.is_empty())) {
            let up = if t.src.is_empty() { self.saved_off(t) } else { String::new() };
            self.sync_for(&up);
            self.status.clear();
            return self.eng.play_src(0, &src, at);
        }
        // (nothing streams before "Before you press play" is agreed to: about.rs asks for it then — an episode saved here isn't
        // streamed)
        if (t.ep.is_empty() || self.saved_file(t).is_none()) && self.about_wait() {
            self.eng.hold(0, at);
            self.status = "● loading".into();
            return;
        }
        if t.id.starts_with("rd:") {
            return self.station_load(t); // (a live station: its address asked for as it starts — stations.rs)
        }
        if self.shows_load(t, at) {
            return; // (a podcast's episode, an audiobook's chapter, a concert's song: through the app's own door at once — shows.rs; not held first: the engine's stop, come after, would take its play)
        }
        // (its stream found ahead of time: ahead.rs)
        if let Some(r) = self.ahead_ready(t) {
            let id = self.load;
            return self.stream_found(id, at, Ok(r));
        }
        self.eng.hold(0, at);
        self.status = "● loading".into();
        let (tx, ctx, id, door, song) = (self.tx.clone(), self.ctx.clone(), self.load, self.door, t.clone());
        let known = self.uploads.get(&t.id).cloned().unwrap_or_default();
        let q = self.quality();
        std::thread::spawn(move || {
            let r = if net::on() { uploads::resolve(&song, &known, q, &can_play(), door, &|| NOW.load(Relaxed) == id) } else { Err("offline".into()) };
            let _ = tx.send(Msg::Stream(id, at, r));
            ctx.request_repaint();
        });
    }

    /// The song on the stage has no sound to play (the status line says why): not one loading, nor one playing.
    pub fn stuck(&self) -> bool {
        self.status.contains("nothing playable") || self.status.starts_with("◇ offline") || self.status.starts_with('◌')
    }

    // a found song's stream, found (or not): the engine given it
    fn stream_found(&mut self, which: u64, at: f64, r: Result<uploads::Ready, String>) {
        if which != self.load {
            return; // (another song since)
        }
        self.keep_pace(); // (with the visitor id the player's asked with)
        if let Ok(r) = &r {
            self.sync_for(&lyrics::off_upload(r));
        }
        match r {
            Ok(r) if self.casting() => self.cast_found(r, at), // (a TV plays the song: the stream is given to it — cast.rs)
            Ok(r) => {
                self.eng.play_src(0, &r.url, at);
                if !self.playing {
                    self.eng.play(0, false); // (paused while it was looked for)
                }
                self.status = self.catalog_status();
                self.note(format!("stream {} | {} | itag {} | {} | {:.0} s", self.pl.current.as_ref().map_or("-", |c| c.title.as_str()), r.vid, r.itag, r.mime, r.dur));
                self.fs = Some(r);
                self.apply_volume(); // (eq.rs: Levelled knows this song's level now)
            }
            Err(why) => self.song_failed(&why),
        }
    }

    // A song that can't be had: waited for and tried again by itself from where it was, said so, or passed over — the music
    // carries on (radio.rs: then_of). YouTube refusing this connection, or no answer at all (a weak line, a tunnel): kept, not
    // one skipped — every song after it would go the same way, and the whole list ran through in seconds (1.6.6) — till it
    // plays: whole, never a clip of it (28 Dec). Play or Next any time.
    fn song_failed(&mut self, why: &str) {
        let title = self.pl.current.as_ref().map_or(String::new(), |c| c.title.clone());
        self.note(format!("failed {title} | {why}")); // (why as it came, FlowStream's own words: the log only — on screen, the page's)
        let at = if self.pl.current.as_ref().is_some_and(|c| c.id.starts_with("rd:")) { 0. } else { self.clock().0 }; // (a live station starts at 0 each time)
        if self.stay(at) {
            return;
        }
        // (no internet: what's saved here plays on — a file that won't play isn't that)
        if why == "offline" || why != "wouldn't play" && net::offline() {
            return self.offline_wait(why == "offline");
        }
        // (something on this computer blocks the app's own connection to its door: every stream would fail, none skipped)
        let shut = why != "wouldn't play" && !stream::reachable(self.door);
        if why == uploads::REFUSED {
            self.note_limited();
        }
        let status = match self.radio_then(if shut { "network: the app's own door" } else { why }, at, shut) {
            radio::Then::On(0) => return self.go_on(why),
            radio::Then::Again(_) | radio::Then::Stop if shut => BLOCKED.into(),
            radio::Then::Again(n) => waiting(why, "trying again", n),
            radio::Then::On(n) => waiting(why, "on to the next", n),
            // (and the stage: "No source", "nothing playable for this one" — screen.rs; an hour of YouTube limiting this
            // connection, or of no answer: left to a press)
            radio::Then::Stop if why == uploads::REFUSED => "◇ nothing playable for now | YouTube is limiting this connection: Play tries again".into(),
            radio::Then::Stop if uploads::no_answer(why) => "◇ nothing playable for now | no answer yet: Play tries again".into(),
            radio::Then::Stop if self.trouble >= radio::ROW => "◇ nothing playable for now | ten songs in a row wouldn't play: Play tries again".into(),
            radio::Then::Stop => "◇ nothing playable".into(),
        };
        (self.playing, self.fs, self.status) = (false, None, status);
        #[cfg(target_os = "android")]
        android::waits(self.radio_waiting(), at, self.clock().1, self.casting());
    }

    // On to the next song from one that can't be had — the list's last: to what Autoplay finds after it
    fn go_on(&mut self, why: &str) {
        let title = self.pl.current.as_ref().map_or(String::new(), |c| c.title.clone());
        if self.pl.has_next() {
            // (the page's: a stream that stopped "wouldn't load", a file or a saved song that "wouldn't play" — its
            // songFailed; uploads that wouldn't open — its playTrack)
            self.say(if why == "wouldn't load" || why == "wouldn't play" { format!("{title} {why}: on to the next") } else { format!("Couldn't load {title}: on to the next") });
            return self.next(false);
        }
        (self.playing, self.fs, self.status) = (false, None, "◇ nothing playable".into());
        self.radio_ended();
    }

    // Paused while its sound was looked for, and it won't play (or paused while it's waited for: radio.rs's Stay): no other
    // starts in its place, nor this one by itself later. It stays at `at`, as the song left from last time does, and Play
    // tries it once more. False: it isn't paused
    fn stay(&mut self, at: f64) -> bool {
        if !self.playing {
            (self.fs, self.resume) = (None, Some(at));
            self.status.clear();
            #[cfg(target_os = "android")]
            android::waits(false, at, self.clock().1, self.casting());
        }
        !self.playing
    }

    // no sound output found: said in the status line while a song would play here, what it said before back once there is
    // one. And the library and settings not saved (a full or read-only disk): said, once
    fn say_unheard(&mut self) {
        let none = self.eng.ready && !self.eng.out && self.playing && !self.casting();
        if none && self.status != NO_OUT && !self.status.starts_with('●') {
            self.unsaid = std::mem::replace(&mut self.status, NO_OUT.into());
        } else if !none && self.status == NO_OUT {
            self.status = std::mem::take(&mut self.unsaid);
        }
        if store::unsaved() {
            self.note("unsaved".into());
            self.toast = Some(("Couldn't save your library and settings: the disk is full or read-only.".into(), self.t, self.t + 7.));
        }
    }

    // No internet (index.html: waitOnline; `untried`: its playTrack's own look before a song's sound is asked for): a song
    // that stopped goes on to the next one in the list saved on this device (one of Autoplay's: radio_saved); else it waits
    // where it was, said so, and carries on by itself when the connection's back (radio.rs)
    fn offline_wait(&mut self, untried: bool) {
        // (a TV is given none of them: it waits where it is)
        let next = if untried || self.casting() { None } else { self.saved_ahead().or_else(|| self.radio_saved()) };
        if let Some(s) = next.and_then(|i| self.pl.play_at(i)) {
            self.say(format!("Offline: on to {}, saved on this device", s.title));
            return self.start(s, 0.);
        }
        let at = self.clock().0;
        self.playing = false;
        self.fs = None;
        self.status = if untried { "◇ offline | it plays when the internet's back" } else { OFFLINE }.into();
        self.radio_wait(at);
        self.phone_waits(true);
    }

    // No internet, and a song come up by itself (Next, Previous, a song's end) isn't saved here: on to the next one in the
    // list that is, said so (index.html: playTrack's offline look) — an episode plays its own way
    fn offline_skip(&mut self, t: Track) -> Track {
        // (under the terms' sheet the system's word is enough: nobody may be asked to see whether it's wrong)
        let off = net::offline() || !self.about_agreed() && !net::online();
        if !off || !t.src.is_empty() || !t.ep.is_empty() || self.saved.has(&t.id) {
            return t;
        }
        let next = self.saved_ahead().or_else(|| self.radio_saved());
        let Some(s) = next.and_then(|i| self.pl.play_at(i)) else { return t };
        self.say(format!("Offline: {} isn't saved here, so on to {}", t.title, s.title));
        s
    }

    /// The next song in the list that plays with no internet — saved on this device, or a file — never the one playing:
    /// its place in the queue (model.rs: saved_ahead).
    pub fn saved_ahead(&mut self) -> Option<usize> {
        let sv = &self.saved;
        self.pl.saved_ahead(|t| !t.src.is_empty() || sv.has(&t.id))
    }

    // the library and what was played lately: kept, as the page keeps them
    fn keep_lib(&mut self) {
        // (made again only when the library has changed since it was last kept, or what's kept was changed elsewhere: a
        // song played changes only its history, and the whole library made each time was 20 ms of the song's first frame)
        let print = self.lib.print();
        if self.lib_kept.is_none() && self.lib_kept_in.as_ref().is_some_and(|j| j.1.is_finished()) {
            if let Some((rev, j)) = self.lib_kept_in.take() {
                self.lib_kept = j.join().ok().flatten().map(|p| (p, rev));
            }
        }
        if self.lib_kept != Some((print, self.store.rev("netherflow.library"))) {
            self.store.set_words(Some(self.lib.words().into()));
            self.lib_kept = Some((print, self.store.rev("netherflow.library")));
        }
        #[cfg(target_os = "android")]
        android::car_stale(); // (the car's copy of it: android.rs)
        self.collab_changed(); // (a playlist edited together: its own fields kept with it, its copy sent — collab.rs)
        self.folderpics_tidy(false); // (a deleted playlist's own picture let go, its file with it — folderpics.rs)
        let h = self.lib.history_json(self.store.json("netherflow.history"));
        self.store.set("netherflow.history", h);
        self.sync_saved(); // (Sync everywhere: a change synced in a few seconds — sync.rs)
    }

    /// The order chosen for a list: Custom (its own), Title, Artist, Added, Length.
    pub fn sort_of(&self, v: &View) -> &str {
        self.sorts.get(&sort_key(v)).and_then(Value::as_str).unwrap_or("Custom")
    }

    /// A list's songs as its page shows them: those its find box asks for, in the order chosen.
    pub fn shown(&self, v: &View) -> Vec<Track> {
        library::view(self.list_of(v), &self.find, self.sort_of(v), *v == View::Liked)
    }

    /// list_of for the page that's open, asked for every frame: the same copy while the list is the same (each song told
    /// from the one before by its words, which costs a tenth of copying them all again).
    pub fn page_songs(&self, v: &View) -> std::rc::Rc<Vec<Track>> {
        thread_local!(static KEPT: std::cell::RefCell<Option<(View, std::rc::Rc<Vec<Track>>)>> = const { std::cell::RefCell::new(None) });
        let same = |l: &[Track]| match v {
            View::Liked => Some(*l == *self.lib.liked),
            View::Playlist(id) => self.lib.playlist(id).map(|p| *l == *p.tracks),
            View::Saved => Some(self.saved_is(l)),
            _ => None,
        };
        if same(&[]).is_none() {
            return self.list_of(v).into();
        }
        KEPT.with_borrow_mut(|k| match k {
            Some((kv, l)) if kv == v && same(l) == Some(true) => l.clone(),
            _ => k.insert((v.clone(), self.list_of(v).into())).1.clone(),
        })
    }

    /// `shown` for the page that's open, of its songs (page_songs): found and sorted once, not every frame; and its songs'
    /// ids, in order, as a number.
    pub fn page_shown(&self, v: &View, songs: &std::rc::Rc<Vec<Track>>) -> (std::rc::Rc<Vec<Track>>, u64) {
        type Kept = (std::rc::Rc<Vec<Track>>, (String, String, bool), std::rc::Rc<Vec<Track>>, u64);
        thread_local!(static KEPT: std::cell::RefCell<Option<Kept>> = const { std::cell::RefCell::new(None) });
        KEPT.with_borrow_mut(|k| {
            let (find, sort, liked) = (self.find.as_str(), self.sort_of(v), *v == View::Liked);
            if let Some((of, by, l, ids)) = k.as_ref() {
                if std::rc::Rc::ptr_eq(of, songs) && (by.0.as_str(), by.1.as_str(), by.2) == (find, sort, liked) {
                    return (l.clone(), *ids);
                }
            }
            let l = if library::as_is(find, sort, liked) { songs.clone() } else { std::rc::Rc::new(library::view(songs.to_vec(), find, sort, liked)) };
            let ids = pages::sig(l.iter().map(|t| t.id.as_str()).collect::<Vec<_>>());
            *k = Some((songs.clone(), (find.to_string(), sort.to_string(), liked), l.clone(), ids));
            (l, ids)
        })
    }

    /// A page's songs: Liked songs, or a playlist's.
    pub fn list_of(&self, v: &View) -> Vec<Track> {
        match v {
            View::Library | View::Search | View::Explore | View::Import | View::About | View::Podcasts | View::Audiobooks | View::Concerts | View::Radio | View::Stats => Vec::new(),
            View::Saved => self.saved_list(),
            View::Artist(_) | View::Album(_) => self.artist_list(v),
            View::Liked => self.lib.liked.clone(),
            View::Playlist(id) => self.lib.playlist(id).map_or(Vec::new(), |p| p.tracks.clone()),
            View::Smart(id) => self.smart_list(id), // (follow.rs)
        }
    }

    /// Where the song is, and how long it is.
    pub fn clock(&self) -> (f64, f64) {
        let d = self.pl.current.as_ref().map_or(0., |t| t.dur);
        match self.resume {
            Some(at) => (at, d),
            None => {
                let d = if self.eng.p[0].d > 0. { self.eng.p[0].d } else { d };
                (self.mix_shown(self.eng.p[0].now(), d), d) // (Smooth mix: the song going out full as the next takes over)
            }
        }
    }

    fn seek(&mut self, t: f64) {
        let (_, d) = self.clock();
        let t = t.clamp(0., (d - 1.).max(0.));
        if self.cast_seek(t) {
            return; // (a TV plays the song: moved there — cast.rs)
        }
        match self.resume {
            Some(_) => self.resume = Some(t),
            None => self.move_to(t),
        }
    }

    // the song's sound moved — back past where it last broke off: what it gives from there counts (radio.rs: radio_tick)
    fn move_to(&mut self, t: f64) {
        self.radio.from = self.radio.from.min(t);
        self.eng.seek(0, t);
    }

    /// What YouTube was asked lately, and whether it refused, kept between runs (as a lookup goes too, bridge.rs — net.rs:
    /// turn); and the visitor id its player's asked with.
    pub(crate) fn keep_pace(&mut self) {
        if let Some(v) = net::pace_changed() {
            self.store.set("netherflow.ytpace", v);
        }
        let v = flow::visitor_kept();
        if v != self.store.get("netherflow.fsvisitor") {
            self.store.set("netherflow.fsvisitor", v);
        }
    }

    // the last song, its list and its place: kept (every few seconds while it plays, and when it changes). `now`: the app
    // is closing, or may be ended any moment
    fn keep(&mut self, now: bool) {
        self.kept_at = self.t;
        if let Some(v) = uploads::kept_changed() {
            self.store.set("netherflow.vids", v); // (the uploads found for songs, when they've changed: uploads.rs)
        }
        self.keep_pace();
        let Some(c) = &self.pl.current else { return };
        if !c.ep.is_empty() {
            return; // (an episode isn't kept as the last song, as the page has it: where it's at is kept by shows.rs)
        }
        if c.id.starts_with("demo:") {
            return;
        }
        self.store.set("netherflow.shufround", self.pl.round()); // (shuffled: its go round, carried on after a restart — model.rs)
        // (its list — past 5,000 as stretches of it — and where it was picked from: newest.rs. The list as it's kept already
        // is left as it is, a new one of hundreds is made beside the window: thousands of songs, made here at each press and
        // each Next, were a frame or two)
        let (print, rev) = (self.newest_print(), self.store.rev("netherflow.last"));
        let mut last = self.newest_last(c);
        if self.last_kept.is_some_and(|((list, _), r)| (list, r) == (print.0, rev)) {
            self.store.edit("netherflow.last", |v| last.as_object_mut().into_iter().flatten().for_each(|(k, x)| v[k.as_str()] = x.take()));
            return self.last_kept = Some((print, self.store.rev("netherflow.last")));
        }
        if let Some(Value::Object(s)) = self.newest_spans() {
            s.into_iter().for_each(|(k, x)| last[k] = x);
        } else if now || self.pl.queue.len() < 200 {
            last["q"] = newest::songs(&self.pl.queue);
        } else {
            let (q, tx, ctx) = (self.pl.queue.clone(), self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                last["q"] = newest::songs(&q);
                let _ = tx.send(Msg::Last(print, last));
                ctx.request_repaint();
            });
            return;
        }
        self.keep_last(print, last);
    }

    // … made: kept, if it's still that song of that list (another since: that one's on its way)
    fn keep_last(&mut self, print: (u64, u64), last: Value) {
        if print == self.newest_print() {
            let old = self.store.shared("netherflow.last");
            self.store.set("netherflow.last", last);
            self.last_kept = Some((print, self.store.rev("netherflow.last")));
            std::thread::spawn(move || drop(old)); // (thousands of songs let go of: a few ms too)
        }
    }

    // … and every 5 s as it plays: the same song and list as last kept, only where it's at — a list of thousands made
    // again each time, as it was, held up a frame or two
    fn keep_at(&mut self) {
        let last = self.store.json("netherflow.last");
        let same = self.last_kept == Some((self.newest_print(), self.store.rev("netherflow.last"))) && self.pl.current.as_ref().is_some_and(|c| last["id"] == c.id.as_str());
        if !same {
            return self.keep(false);
        }
        self.kept_at = self.t;
        if let Some(v) = uploads::kept_changed() {
            self.store.set("netherflow.vids", v);
        }
        self.keep_pace();
        let at = self.clock().0;
        self.store.edit("netherflow.last", |v| v["at"] = serde_json::json!(at));
        self.last_kept = self.last_kept.map(|(p, _)| (p, self.store.rev("netherflow.last")));
    }

    fn next(&mut self, ended: bool) {
        if self.tg_next(ended) {
            return; // (a guest in Listen together: Next skips for everyone, the song's end waits for the host's next)
        }
        self.radio_skipped(); // (a pick of Autoplay's, early on: the one after it picked again, away from it — radio.rs)
        if ended && self.pl.repeat == Repeat::One {
            self.eng.seek(0, 0.);
            return self.eng.play(0, true);
        }
        match self.pl.next() {
            Some(t) => {
                let t = self.offline_skip(t);
                self.start(t, 0.)
            }
            // (Next pressed before Autoplay has found one: this song plays on till it has — radio.rs)
            None if !ended && !self.pl.has_next() && self.carries() => self.radio_ended(),
            None => {
                self.playing = false;
                if ended {
                    self.keep(false);
                    self.radio_ended(); // (the list's end: Autoplay's next, started as soon as it's found)
                } else {
                    // (Next pressed on the list's last song: paused as the button shows — the song once played on to
                    // its end under a Play button)
                    self.eng.press(0, false);
                    self.keep(false);
                }
            }
        }
    }

    /// Full screen with a glide (Windows' own frame): the window grows from its rect to its screen's whole — over the
    /// taskbar — on a spring (motion.rs's Glide), the page laid out afresh at each step (frame.rs's put), and full screen
    /// is where it ends: the glide's last place, nothing changed after it (winit's own full screen there took the window's
    /// frame off and Windows redrew the window — the whole app blinked out a moment just after the glide, in and out:
    /// frame.rs's Whole); out, the same way back, filled again if it was. Pressed mid-way, it turns round from where
    /// it is; with less motion asked, there at once the same way. False — at once, as before — with eframe's frame, or full
    /// screen come in some other way (nothing to glide back to). In the tests the "screen" is 1920 × 1080 where their window is, off the real one, and
    /// never the real full screen.
    #[cfg(windows)]
    fn glide_press(&mut self, ctx: &egui::Context) -> bool {
        if let Some(g) = &mut self.glide {
            if g.held.is_some() {
                return true; // (back, filled again a frame or two from now: no glide from under it — glide_step)
            }
            if std::mem::take(&mut g.real) {
                frame::put(frame::Put::Whole(false)); // (off the screen's edges from now: its corners round again, as it glides)
            }
            g.turn(1. - g.to);
            ctx.request_repaint();
            return true;
        }
        if !self.o.threaded || self.full {
            return false;
        }
        let Some((mut win, scr, work, max)) = frame::rects() else { return false };
        let scr = if self.o.offscreen { [win[0], win[1], win[0] + 1920, win[1] + 1080] } else { scr };
        // (its client on the whole screen: winit's is a row down, so the window's top row is just above the screen — in
        // it, a row of what's behind showed through, at the screen's top; frame.rs's Put::Whole takes Windows' line off)
        let scr = [scr[0], scr[1] - 1, scr[2], scr[3]];
        let max = max && !self.o.offscreen;
        if max {
            win = [work[0], work[1] - 1, work[2], work[3]]; // (its client on the work area, as filled: winit's is a row down)
            frame::put(frame::Put::Unmax(win));
        }
        if !self.o.offscreen {
            frame::put(frame::Put::Mark(true)); // (the taskbar under it: it glides over it)
        }
        self.glide = Some(motion::Glide::new(win, scr, max));
        ctx.request_repaint();
        true
    }
    #[cfg(not(windows))]
    fn glide_press(&mut self, _: &egui::Context) -> bool {
        false
    }

    /// A full screen glide under way: the window's own moves (dragged, resized, filled, put away) wait — they'd fight it.
    fn gliding(&self) -> bool {
        self.glide.is_some_and(|g| g.moving())
    }

    /// Each frame: the glide a step on, and what reads full screen told where it's going — the window's buttons go as it
    /// starts to grow, come back as it starts to shrink.
    fn glide_step(&mut self, ctx: &egui::Context) {
        self.full_k = self.full as u8 as f32;
        #[cfg(windows)]
        {
            let Some(g) = &mut self.glide else { return };
            if g.real && frame::left() {
                // (full screen left some other way — Windows' snap keys, another program moved it: nothing to glide back from)
                if !self.o.offscreen {
                    frame::put(frame::Put::Mark(false));
                }
                frame::put(frame::Put::Whole(false));
                self.glide = None;
                return;
            }
            if ctx.input(|i| i.viewport().minimized == Some(true)) {
                // (put away mid-glide — Win+D, the taskbar — it waits, and goes on from there once it's back: a step put on
                // a minimised window moved only its minimised place, and it came back at a mid-glide rect, neither full
                // screen nor filled)
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            if !cursor::motion() {
                g.finish(); // (less motion: there at once — the same way in and out, none of its own animations)
            }
            let (r, moving) = g.step(self.gap.min(smooth::most() as f32)); // (a thirtieth a frame at most — software graphics: smooth.rs)
            if r != g.last {
                g.last = r;
                frame::put(frame::Put::At(r));
            }
            if moving {
                ctx.request_repaint();
            } else if g.to == 1. {
                if !g.real {
                    frame::put(frame::Put::Whole(true)); // (there — after its last place: full screen, nothing else changes)
                    g.real = true;
                }
            } else {
                if g.held.is_none() {
                    if g.max {
                        frame::put(frame::Put::Back);
                    }
                    if !self.o.offscreen {
                        frame::put(frame::Put::Mark(false));
                    }
                }
                // (filled again: Windows says so a frame or two after it's asked — till then its button stays Restore and
                // no glide starts from under it; half a second at most)
                let held = g.held.unwrap_or(0.) + self.gap;
                if g.max && !self.maxed && held < 0.5 {
                    g.held = Some(held);
                    self.maxed = true;
                    ctx.request_repaint();
                    return;
                }
                self.glide = None; // (filled again — Windows says so; its own animations back on a moment later: frame.rs's still)
                return;
            }
            (self.maxed, self.full) = (g.max, g.to == 1.); // (a filled window's button stays Restore the whole way)
            self.full_k = g.x.clamp(0., 1.); // (the window's buttons fade and what made room for them moves with the window)
        }
        #[cfg(not(windows))]
        let _ = ctx;
    }

    fn act(&mut self, ctx: &egui::Context, a: Act) {
        let (was, same) = (self.load, matches!(a, Act::Toggle | Act::Set(..) | Act::Eq(_) | Act::Presets(_)));
        self.act_on(ctx, a);
        if self.load != was {
            self.radio.since = None;
            self.trouble = 0; // (your own pick, Next or Previous: the count of songs that wouldn't play starts over)
            if !same {
                self.opening_over(); // (a folder still being read doesn't take over from it — from Play, or another Quality, it does: open)
            }
        }
    }

    fn act_on(&mut self, ctx: &egui::Context, a: Act) {
        let Some(a) = self.cast_first(a) else { return }; // (a TV plays the song: Play, Pause and the timeline are its — cast.rs)
        let (t, d) = self.clock();
        match a {
            Act::Phone(w) => {
                let (kind, d) = w.split_once('>').unwrap_or(("do", &w)); // (phone:rows>…: a word of its screens that's no press)
                self.phone_in(ctx, kind, d)
            }
            Act::Toggle if self.radio_held() => self.radio_ended(), // (paused as its next was waited for: waited for again)
            Act::Toggle => match (&self.pl.current, self.resume) {
                // (nothing to play or carry on: Search, its box taking the keys — the page's toggle; Drive mode closed
                // first, as it's drawn over everything — the page's Search a modal on top of it)
                (None, _) => {
                    self.drive_close(ctx);
                    self.act(ctx, Act::Open(View::Search));
                }
                (Some(c), Some(at)) => self.start(c.clone(), at),
                // (a found song that didn't load, or a file that wouldn't play: tried again)
                (Some(c), None) if !self.playing && self.fs.is_none() && (c.src.is_empty() && self.saved_file(c).is_none() || self.stuck() && self.radio.go.is_none()) => self.start(c.clone(), t),
                (Some(_), None) => {
                    self.playing = !self.playing;
                    if self.playing && self.eng.p[0].ended {
                        self.eng.seek(0, 0.); // (it ended: from the start again — as the engine said, not by the clock: a VBR MP3's decoded end can fall short of its stated length)
                    }
                    self.eng.press(0, self.playing); // (fading in or out: the engine's)
                    // (paused, or let go on, while its sound is looked for)
                    if self.status.starts_with('●') {
                        if !self.playing {
                            self.tg_hold(); // (a guest's own Pause: the session doesn't start it once it's found)
                        }
                        #[cfg(target_os = "android")]
                        android::waits(self.playing, t, self.clock().1, self.casting());
                    }
                    self.keep(false);
                }
            },
            Act::Next => self.next(false),
            Act::Prev => match self.pl.prev(t) {
                Some(b) => {
                    let b = self.offline_skip(b);
                    self.start(b, 0.)
                }
                None => {
                    if self.radio.go == Some(true) {
                        self.radio.go = None; // (Next taken back, its song not found yet: this one from its start, not cut off)
                    }
                    self.seek(0.)
                }
            },
            Act::Skip(by) => self.seek(t + by),
            Act::SeekTo(f) => match self.resume {
                Some(_) => self.resume = Some(f * d),
                None => self.move_to((f * d).min((d - 0.05).max(0.))), // (the timeline: anywhere, its very end too)
            },
            Act::Shuffle => {
                let on = !self.pl.shuffle;
                self.radio_shuffle(on);
                self.store.set("netherflow.shuffle", if on { "On" } else { "" });
                // (a phone's button says it by itself: lit, a dot under it — the user's word, 22 Dec: "instead of these popups")
                if !crate::phone::on() {
                    self.say(if on { "Shuffle on: the list in a random order" } else { "Shuffle off: the list in its order" }); // (the page's setShuffle)
                }
            }
            Act::Repeat => {
                self.pl.repeat = self.pl.repeat.next();
                self.radio_look();
                self.store.set("netherflow.repeat", self.pl.repeat.name());
                if !crate::phone::on() {
                    self.say(format!("Repeat: {}", self.pl.repeat.name()));
                }
            }
            Act::Like => {
                if let Some(c) = self.pl.current.clone() {
                    self.act(ctx, Act::LikeOf(c));
                }
            }
            Act::LikeOf(t) => {
                let on = self.lib.toggle_like(&t);
                self.keep_upload(&t);
                self.radio_liked(&t, on);
                self.keep_lib();
                self.say(if on { "Added to Liked songs" } else { "Removed from Liked songs" });
            }
            // (a song of home's "Recently played": those songs are the list, from it)
            Act::PlayRecent(i) => {
                let list = self.lib.recent.clone();
                if let Some(t) = self.pl.play_list(&list, i) {
                    self.from = None;
                    self.start(t, 0.);
                }
            }
            Act::Sort(key, name) => {
                if name == "Custom" {
                    self.sorts.remove(&key);
                } else {
                    self.sorts.insert(key, name.into());
                }
                self.store.set("netherflow.libsort", Value::Object(self.sorts.clone()));
                self.edit = false; // (Edit order is for a list in its own order)
            }
            Act::EditOrder => self.edit = !self.edit,
            Act::MoveSong(id, from, to) => {
                if let Some(p) = self.lib.playlists.iter_mut().find(|p| p.id == id).filter(|p| from < p.tracks.len() && to < p.tracks.len() && from != to) {
                    let t = p.tracks.remove(from);
                    p.tracks.insert(to, t);
                    self.keep_lib();
                }
            }
            Act::Folders => {
                self.folders = !self.folders;
                self.store.set("netherflow.folders", if self.folders { "On" } else { "" });
            }
            Act::Open(v) => {
                self.to_song = None;
                let adding = self.adding().is_some();
                let v = if self.adding().is_some() && !matches!(v, View::Search | View::Artist(_) | View::Album(_)) { self.adding_done().unwrap_or(v) } else { v }; // (Search left for another page while adding songs — the Library's L —: that playlist again, as by Back: artist.rs)
                if self.page.is_none() {
                    self.page_at = self.t;
                }
                self.finder.focus = v == View::Search; // (its box takes the keys, what it holds picked out)
                if v == View::Search && self.may_ahead() {
                    search::ready();
                }
                if self.page == Some(View::Library) {
                    self.lib_scroll = self.page_scroll;
                }
                // (a folder opened from a page that isn't a folder: Back and Esc go back to that page — a folder from a folder keeps the first one)
                if v.is_folder() && !adding && !self.page.as_ref().is_some_and(View::is_folder) {
                    self.folder_from = Some((self.page.clone(), self.page_scroll));
                }
                // (Search opened: over a page, home or the song's page, as it shows now — Esc goes back there; adding songs,
                // over none: the playlist's page is closed under it, and Back's way back to it is Esc's too)
                if v == View::Search && self.page != Some(View::Search) {
                    self.search_from = (self.page.clone().filter(|_| !adding), self.page_scroll, self.home || self.pl.current.is_none(), self.folder_from.clone());
                }
                (self.page, self.page_scroll, self.panel, self.menu, self.sure) = (Some(v), 0., None, None, None);
                (self.edit, self.song_drag) = (false, None);
                self.find.clear();
            }
            // (Esc: one step back, just as Back goes — the user's word, 16 Dec: an artist's playlist back to the artist, "when
            // i click back it is coming to the artist page" —, a folder back to the library's; a page with none under it
            // closed, and home shown)
            Act::Esc => {
                if self.page.is_some() {
                    let search = self.page == Some(View::Search);
                    self.act(ctx, Act::Back);
                    // (Search closed: back where it was opened from — the song's page, home, a list's or an artist's page,
                    // the playlist songs were being added to —, not home whatever it came from (the user's "when i am in
                    // the music screen and open the search screen and hit esc i am going back to the home screen fix
                    // this"); its page once: one opened from Search, Search opened again from it, is no way round)
                    if search {
                        if self.page.is_none() && self.search_from.0.is_some() {
                            (self.page, self.page_scroll) = (self.search_from.0.take(), self.search_from.1);
                            self.folder_from = self.search_from.3.take(); // (a folder brought back: its own way back too, never one a folder opened from Search left)
                        }
                        self.home = self.search_from.2;
                        return;
                    }
                    if self.page.is_some() {
                        return;
                    }
                }
                self.home = true;
            }
            Act::OpenAt(v) => {
                self.act(ctx, Act::Open(v));
                self.to_song = self.pl.current.as_ref().map(|c| c.id.clone());
            }
            // (a list: back to the library's front page; that one: closed)
            Act::Back => {
                smooth::back(); // (the page goes the way it came: smooth.rs)
                (self.menu, self.sure, self.page_scroll) = (None, None, 0.);
                (self.edit, self.song_drag) = (false, None);
                self.find.clear();
                self.page = match self.page.take() {
                    Some(View::Search) if self.adding().is_some() => self.adding_done(), // (adding songs: back to the playlist — artist.rs)
                    Some(View::Library) | Some(View::Search) | Some(View::About) | None => None,
                    Some(v @ (View::Artist(_) | View::Album(_))) => self.artist_back(v),
                    Some(View::Explore) => self.explore_back(),
                    Some(v @ (View::Podcasts | View::Audiobooks | View::Concerts | View::Radio)) => self.shows_back(v), // (a show's page: its list again — shows.rs)
                    Some(v) if v.is_folder() => match self.folder_from.take() {
                        Some((from, scroll)) => {
                            self.page_scroll = scroll; // (the page it came from, as it was: Search with its query and results)
                            from
                        }
                        None => Some(View::Library),
                    },
                    Some(_) => Some(View::Library),
                };
                if self.page == Some(View::Library) {
                    self.page_scroll = self.lib_scroll; // (back where it was — under the folder it opened from: the page shrinks into it)
                }
            }
            // (a song picked from a list: the whole list from it, and the page closed — the player shows it)
            Act::PlayList(v, i) => {
                let list = self.page_shown(&v, &self.page_songs(&v)).0; // (as it's shown: found, sorted)
                if let Some(t) = self.pl.play_list(&list, i) {
                    // (the list it was picked from: first of the lists played from — on home's "Albums" when it's an album)
                    match &v {
                        View::Liked => self.lib.remember_list(json!({ "k": "liked" })),
                        View::Playlist(id) => self.lib.remember_list(json!({ "k": "playlist", "id": id })),
                        View::Library | View::Search | View::Explore | View::Import | View::About | View::Podcasts | View::Audiobooks | View::Concerts | View::Radio | View::Stats => {}
                        View::Saved => self.lib.remember_list(json!({ "k": "saved" })),
                        // ·
                        View::Artist(_) | View::Album(_) => self.artist_played(&v),
                        View::Smart(_) => {} // (made on the spot: not kept — follow.rs)
                    }
                    self.keep_lib();
                    (self.menu, self.from) = (None, Some(v));
                    self.start_page(t, 0.);
                }
            }
            Act::ShuffleList(v) => {
                let list = self.page_shown(&v, &self.page_songs(&v)).0; // (as it's shown: found, sorted)
                if !list.is_empty() {
                    self.pl.set_shuffle(true);
                    self.store.set("netherflow.shuffle", "On");
                    self.act(ctx, Act::PlayList(v, (epoch_ms() % list.len() as u128) as usize));
                }
            }
            Act::SongMenu(m) => self.menu = if self.menu.as_ref().is_some_and(|x| x.t.id == m.t.id && x.by == m.by && x.lists == m.lists) { None } else { Some(m) },
            Act::MenuOff => self.menu = None,
            Act::Enqueue(t, first) => {
                self.menu = None;
                let words = if first { format!("{} plays next", t.title) } else { format!("{} added to the queue", t.title) };
                match self.pl.enqueue(t, first) {
                    Some(t) => self.start(t, 0.), // (nothing playing: just played)
                    None => {
                        self.radio_added();
                        self.say(words);
                    }
                }
            }
            Act::AddTo(list, t) => {
                self.menu = None;
                self.keep_upload(&t);
                if let Some((fresh, name)) = self.lib.add(&list, &[t]) {
                    self.keep_lib();
                    self.say(if fresh > 0 { format!("Added to {name}") } else { format!("Already in {name}") });
                }
            }
            Act::RemoveFrom(list, song) => {
                self.menu = None;
                if let Some(name) = self.lib.remove(&list, &song) {
                    self.keep_lib();
                    self.say(format!("Removed from {name}"));
                }
            }
            Act::AskName(a) => (self.menu, self.ask) = (None, Some(a)),
            Act::AskDone(ok) => {
                if let Some(a) = self.ask.take() {
                    if a.title == crate::word::ROW {
                        if ok {
                            self.word_typed(&a.value); // (Your word: Soul's — word.rs)
                        }
                        return;
                    }
                    if a.title == crate::extreme::mv::LINK {
                        if ok {
                            self.own_typed(&a.value); // (Your video's link: extreme/mv.rs)
                        }
                        return;
                    }
                    if a.title == crate::paused::YOURS {
                        if ok {
                            self.paused_words_typed(&a.value); // (the paused screen's: paused.rs)
                        }
                        return;
                    }
                    let name: String = a.value.trim().chars().take(80).collect();
                    if ok && !name.is_empty() {
                        match (a.rename, a.song) {
                            (Some(id), _) => {
                                if let Some(p) = self.lib.playlists.iter_mut().find(|p| p.id == id) {
                                    p.name = name;
                                }
                                self.keep_lib();
                            }
                            (None, Some(t)) => {
                                let id = self.lib.new_playlist(&name, epoch_ms());
                                self.act(ctx, Act::AddTo(id, t));
                            }
                            (None, None) => {
                                let id = self.lib.new_playlist(&name, epoch_ms());
                                self.keep_lib();
                                self.act(ctx, Act::Open(View::Playlist(id)));
                            }
                        }
                    }
                }
            }
            // (twice within three seconds, so one stray press can't delete a playlist)
            Act::DeleteList(id) => {
                if self.sure.as_ref().is_some_and(|(x, until)| *x == id && self.t < *until) {
                    let name = self.lib.playlist(&id).map_or(String::new(), |p| p.name.clone());
                    self.lib.playlists.retain(|p| p.id != id);
                    self.keep_lib();
                    (self.sure, self.page, self.page_scroll) = (None, Some(View::Library), 0.);
                    self.say(format!("Deleted {name}"));
                } else {
                    self.sure = Some((id, self.t + 3.));
                }
            }
            Act::Find(term) => {
                if crate::q::maybe(&term) && self.q_box(&term, true) {
                    return;
                }
                if self.page != Some(View::Search) {
                    self.act(ctx, Act::Open(View::Search));
                }
                self.finder.q = term.clone();
                self.find_now(ctx, &term);
            }
            Act::Filter(kind) => (self.finder.filter, self.page_scroll) = (kind, 0.),
            // (a song found: it plays in its list — one from the search alone — and the search is remembered)
            Act::PlaySong(t, list) => {
                let i = list.iter().position(|x| x.id == t.id).unwrap_or(0);
                if let Some(t) = self.pl.play_list(&list, i) {
                    self.finder.picked = self.finder.sent.trim().to_string();
                    if self.page == Some(View::Search) && !self.finder.picked.is_empty() {
                        self.lib.remember_term(&self.finder.picked.clone());
                    }
                    (self.menu, self.from) = (None, Some(View::Search));
                    self.start_page(t, 0.);
                }
            }
            // (twice within three and a half seconds, as the page's: all of it — the searches, what was played and the
            // lists it was played from, the uploads found for songs — and the box takes the keys again)
            Act::ClearHistory => {
                if self.sure.as_ref().is_some_and(|(x, until)| x == "history" && self.t < *until) {
                    self.sure = None;
                    (self.lib.terms, self.lib.recent, self.lib.lists, self.finder.focus) = (Vec::new(), Vec::new(), Vec::new(), true);
                    self.store.set("netherflow.history", Value::Null);
                    self.keep_lib();
                    uploads::kept_clear();
                    self.keep(false);
                } else {
                    self.sure = Some(("history".into(), self.t + 3.5));
                }
            }
            Act::Mute => self.set_volume(self.vol, !self.muted),
            Act::Sounds => self.sounds_press(),
            Act::Vol(v) => self.set_volume(v, false),
            Act::Panel(p) => {
                self.panel = if self.panel == Some(p) { None } else { Some(p) };
                self.scroll = 0.;
                self.sounds.open = false;
            }
            Act::Home(on) => {
                self.home = on;
                self.spread_away();
            }
            Act::Full if self.glide_press(ctx) => {
                if self.o.offscreen {
                    self.note("window Full: not in a test run (it would come on the screen): glides to a 1920x1080 stand-in off it".into());
                }
            }
            Act::Full | Act::Max | Act::Min if self.o.offscreen => self.note(format!("window {a:?}: not in a test run (it would come on the screen)")),
            Act::Max | Act::Min | Act::Fold | Act::Size(_) if self.gliding() => self.note(format!("window {a:?}: not while full screen glides (it would fight it)")),
            Act::Mood => {
                // (M: the next mood; from a cover's own colours, the first)
                let k = if self.auto.is_some() { 0 } else { (self.mood + 1) % moods::MOODS.len() };
                self.set(ctx, "Mood", moods::MOODS[k].name.to_string());
            }
            Act::Full => {
                // (a filled window is put back first, and filled again on the way out: winit keeps a filled frameless
                // window to the screen's work area, clear of the taskbar — full screen from there stopped short of it,
                // the taskbar still in sight)
                if !self.full && self.maxed {
                    self.full_from_max = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!self.full));
                if self.full && std::mem::take(&mut self.full_from_max) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            }
            Act::Sync(by) => self.sync_by(by),
            Act::Say(s) => self.say(s),
            Act::PlayRest(i) => {
                let i = self.radio_up(i);
                if let Some(t) = self.pl.play_at(i) {
                    self.start(t, 0.);
                }
            }
            Act::PlayUp(i) => {
                if i < self.pl.up_next.len() {
                    let t = self.pl.up_next.remove(i);
                    self.pl.up_next.insert(0, t);
                    self.next(false);
                }
            }
            Act::DropRest(i) => {
                if i < self.pl.queue.len() && i != self.pl.qi {
                    self.pl.queue.remove(i);
                    if i < self.pl.qi {
                        self.pl.qi -= 1;
                    }
                    self.radio_look();
                }
            }
            Act::DropUp(i) => {
                if i < self.pl.up_next.len() {
                    self.pl.up_next.remove(i);
                }
            }
            Act::ClearUp => self.pl.up_next.clear(),
            Act::Move { up, from, to } => {
                let (list, lo) = if up { (&mut self.pl.up_next, 0) } else { (&mut self.pl.queue, self.pl.qi + 1) };
                if from < list.len() && to < list.len() && from >= lo && to >= lo {
                    let t = list.remove(from);
                    list.insert(to, t);
                }
            }
            Act::Set(label, v) => self.set(ctx, label, v),
            Act::View => {
                self.spread_away();
                self.lyrics_flip(ctx) // (the page goes round Lyrics, Cover, Visualiser: lyrics.rs)
            }
            Act::Vis => {
                self.vis.now = (self.vis.now + 1) % vis::LOOKS.len();
                if self.vis_pick() != "Auto" {
                    self.store.set("netherflow.vis", vis::LOOKS[self.vis.now]);
                }
                self.say(format!("Visualiser: {}", vis::LOOKS[self.vis.now]));
            }
            Act::Story(a) => self.story_act(ctx, a),
            Act::Presets(a) => self.presets_act(ctx, a),
            Act::Gallery(a) => self.gallery_act(a),
            Act::PcFonts(a) => self.pcfonts_act(a),
            Act::Lyrics(a) => self.lyrics_act(ctx, a),
            Act::Saved(a) => self.saved_act(ctx, a),
            Act::Eq(a) => self.eq_act(ctx, a),
            Act::Artist(a) => self.artist_act(ctx, a),
            Act::Radio(a) => self.radio_act(ctx, a),
            Act::Explore(a) => self.explore_act(ctx, a),
            Act::Bridge(a) => self.bridge_act(ctx, a),
            Act::About(a) => self.about_act(ctx, a),
            Act::Shows(a) => self.shows_act(ctx, a),
            Act::Stats(a) => self.stats_act(ctx, a),
            Act::Edges(a) => self.edges_act(ctx, a),
            Act::People(a) => self.people_act(ctx, a),
            Act::Cast(a) => self.cast_act(ctx, a),
            Act::Island(a) => self.island_act(ctx, a),
            Act::Voice(a) => self.voice_act(ctx, a),
            Act::Ahead(a) => self.ahead_act(ctx, a),
            Act::Follow(a) => self.follow_act(ctx, a),
            Act::Collab(a) => self.collab_act(ctx, a),
            Act::Libsync(a) => self.sync_act(ctx, a),
            Act::Sing(a) => self.sing_act(ctx, a),
            Act::Race(a) => self.race_act(ctx, a),
            Act::Trip(a) => self.trip_act(ctx, a),
            Act::Takeover(a) => self.takeover_act(ctx, a),
            Act::Update(a) => self.update_act(ctx, a),
            Act::FolderPic(a) => self.folderpics_act(ctx, a),
            Act::Own(a) => self.own_act(ctx, a),
            Act::Min | Act::Fold => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            Act::Taskbar(_dark, _late) => {
                // (the window told the taskbar's colour switched, as Windows tells it; its icons read back)
                #[cfg(windows)]
                {
                    frame::taskbar(_dark, _late);
                    self.note(format!("icon {}", frame::icons()));
                }
            }
            Act::Size(s) => ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(s.into())),
            Act::Max => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!self.maxed)),
            Act::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    // a media key (the keyboard's, a headset's, Windows' media box — the engine's "key", named as the page's mediaKeys):
    // the press it is. seekto: the box's timeline moved, to t — as the timeline's own (loading, the song's place kept
    // for it; a TV playing, the TV's: act)
    fn media_key(&self, k: &str, t: f64) -> Option<Act> {
        let d = self.clock().1;
        match k {
            // (nothing plays yet, a song's waited for: paused too, so it doesn't start by itself — Play is one more try)
            "pause" | "stop" if self.radio_waiting() => Some(Act::Radio(radio::Act::Stay)),
            "play" | "pause" => Some(Act::Toggle).filter(|_| self.playing == (k == "pause")),
            "nexttrack" => Some(Act::Next),
            "previoustrack" => Some(Act::Prev),
            "stop" => Some(Act::Toggle).filter(|_| self.playing),
            "seekforward" => Some(Act::Skip(self.jump() as f64)),
            "seekbackward" => Some(Act::Skip(-(self.jump() as f64))),
            "seekto" if d > 0. => Some(Act::SeekTo(t.max(0.) / d)),
            _ => None,
        }
    }

    // the tests' --do: a press by its name
    fn named(&self, s: &str) -> Option<Act> {
        let (name, arg) = s.split_once(':').unwrap_or((s, ""));
        let n = arg.parse::<f64>().unwrap_or(0.);
        Some(match name {
            // (a phone's button says Pause while a song waits to be tried again — phone.rs's hold —: paused, as a headset's
            // Pause does it: it doesn't start by itself, and Play is one more try)
            "toggle" if crate::phone::on() && self.radio_waiting() => Act::Radio(radio::Act::Stay),
            "play" | "pause" | "toggle" => Act::Toggle,
            "phone" => Act::Phone(arg.to_string()),
            "next" => Act::Next,
            "prev" => Act::Prev,
            "skip" => Act::Skip(n),
            "seek" => Act::SeekTo(n),
            // (a media key as the engine says it — mediakey:seekto=42 — the real media box never used by the tests)
            "mediakey" => {
                let (k, t) = arg.split_once('=').unwrap_or((arg, "0"));
                self.media_key(k, t.parse().unwrap_or(0.))?
            }
            "shuffle" => Act::Shuffle,
            "repeat" => Act::Repeat,
            "like" => Act::Like,
            "mute" => Act::Mute,
            "sound" => Act::Sounds,
            "vol" => Act::Vol(n as f32),
            "queue" => Act::Panel(Panel::Queue),
            "settings" => Act::Panel(Panel::Settings),
            "moods" => Act::Panel(Panel::Moods),
            "view" => Act::View,
            "vis" => Act::Vis,
            "set" => arg.split_once('=').and_then(|(l, v)| Some(Act::Set(settings::label(l)?, v.to_string())))?,
            // (a Ticks or Order row's chip pressed: tick:<row>=<name> — the phone's chips, the tests' — knobs.rs)
            "tick" => arg.split_once('=').and_then(|(l, n)| knobs::find(l).and_then(|k| Some(Act::Set(k.label, knobs::press(k, &self.knob(k.label), n)?))))?,
            "home" => Act::Home(true),
            "stage" => Act::Home(false),
            "mood" => Act::Mood,
            "full" => Act::Full,
            "fold" => Act::Fold,
            "taskbar" => Act::Taskbar(arg.starts_with("dark"), arg.ends_with(":late")),
            "size" => arg.split_once('x').and_then(|(w, h)| Some(Act::Size([w.parse().ok()?, h.parse().ok()?])))?,
            "playrest" => Act::PlayRest(n as usize),
            "playup" => Act::PlayUp(n as usize),
            "droprest" => Act::DropRest(n as usize),
            "upnext" => return self.pl.queue.get(n as usize).cloned().map(|t| Act::Say(format!("\u{1}{}", t.id))),
            "library" => Act::Open(View::Library),
            "folders" => Act::Folders,
            "sort" => Act::Sort(sort_key(self.page.as_ref()?), ["Title", "Artist", "Added", "Length"].into_iter().find(|s| *s == arg).unwrap_or("Custom")),
            "editorder" => Act::EditOrder,
            "recent" => Act::PlayRecent(n as usize),
            "liked" => Act::Open(View::Liked),
            "list" => Act::Open(View::Playlist(self.lib.playlists.get(n as usize)?.id.clone())),
            "back" => Act::Back,
            "playall" => Act::PlayList(self.page.clone()?, 0),
            "row" => Act::PlayList(self.page.clone()?, n as usize),
            "shufflelist" => Act::ShuffleList(self.page.clone()?),
            "addto" | "addall" => Act::AddTo(self.lib.playlists.get(n as usize)?.id.clone(), self.pl.current.clone()?),
            "dellist" => Act::DeleteList(self.lib.playlists.get(n as usize)?.id.clone()),
            "search" => Act::Open(View::Search),
            "find" => Act::Find(arg.to_string()),
            "filter" => Act::Filter(find::KINDS.into_iter().find(|k| *k == arg)?),
            "result" => {
                let t = self.finder.res.as_ref()?.list.get(n as usize)?.clone();
                Act::PlaySong(t.clone(), vec![t])
            }
            "clearhistory" => Act::ClearHistory,
            "openfrom" => match self.from.clone()? {
                View::Podcasts | View::Audiobooks | View::Concerts | View::Radio => Act::Shows(shows::Act::Resume), // (as the player's link: a show opened again)
                v => Act::OpenAt(v),
            },
            "newlist" => Act::AskName(Ask { title: "New playlist", action: "Create", value: arg.to_string(), song: None, rename: None, fresh: false }),
            _ => return self.part_named(name, arg),
        })
    }
}

// ---------- the parts built side by side, each in its own file (lyrics.rs, saved.rs, eq.rs, artist.rs, radio.rs, explore.rs, bridge.rs, about.rs, shows.rs, stats.rs, edges.rs, people.rs, cast.rs, island.rs, voice.rs, ahead.rs):
// where the app calls each ----------
impl App {
    fn parts_start(&mut self) {
        self.about_start(); // (first: whether the terms are agreed to, which the others ask)
        self.lyrics_start();
        self.roman_start();
        self.saved_start();
        self.eq_start();
        self.artist_start();
        self.radio_start();
        self.explore_start();
        self.bridge_start();
        self.shows_start();
        self.stats_start();
        self.edges_start();
        self.people_start();
        self.cast_start();
        self.island_start();
        self.ovl_start();
        self.voice_start();
        self.ahead_start();
        self.collab_start();
        self.folderpics_tidy(true);
        self.sync_start();
        self.sing_start();
        self.themes_start();
        self.takeover_start();
        self.update_start();
    }

    fn parts_song(&mut self, t: &Track, at: f64) {
        self.lyrics_song(t, at);
        self.saved_song(t, at);
        self.eq_song(t, at);
        self.artist_song(t, at);
        self.radio_song(t, at);
        self.explore_song(t, at);
        self.bridge_song(t, at);
        self.about_song(t, at);
        self.shows_song(t, at);
        self.stats_song(t, at);
        self.edges_song(t, at);
        self.people_song(t, at);
        self.cast_song(t, at);
        self.island_song(t, at);
        self.voice_song(t, at);
        self.ahead_song(t, at);
        self.sing_song(t, at);
        self.themes_song(t, at);
    }

    /// A Settings row that one of them has built: its choice in force.
    pub fn part_row(&self, label: &str) -> Option<String> {
        None
            .or_else(|| self.knobs_row(label)) // (Customize's choices first: knobs.rs)
            .or_else(|| self.lyrics_row(label))
            .or_else(|| self.paused_row(label))
            .or_else(|| self.dbl_row(label))
            .or_else(|| self.place_row(label))
            .or_else(|| self.roman_row(label))
            .or_else(|| self.saved_row(label))
            .or_else(|| self.eq_row(label))
            .or_else(|| self.artist_row(label))
            .or_else(|| self.radio_row(label))
            .or_else(|| self.explore_row(label))
            .or_else(|| self.bridge_row(label))
            .or_else(|| self.about_row(label))
            .or_else(|| self.shows_row(label))
            .or_else(|| self.stats_row(label))
            .or_else(|| self.edges_row(label))
            .or_else(|| self.people_row(label))
            .or_else(|| self.cast_row(label))
            .or_else(|| self.island_row(label))
            .or_else(|| self.ovl_row(label))
            .or_else(|| self.voice_row(label))
            .or_else(|| self.ahead_row(label))
            .or_else(|| self.fonts_row(label))
            .or_else(|| self.extreme_row(label))
            .or_else(|| self.sync_row(label))
            .or_else(|| self.sing_row(label))
            .or_else(|| self.trip_row(label))
            .or_else(|| self.takeover_row(label))
            .or_else(|| self.update_row(label))
    }

    /// A choice pressed on such a row (false: no part has that row).
    pub fn part_set(&mut self, ctx: &egui::Context, label: &str, v: &str) -> bool {
        false
            || self.knobs_set(label, v) // (Customize's choices first — settings.rs's set asks before its own rows too: knobs.rs)
            || self.lyrics_set(ctx, label, v)
            || self.paused_set(label, v)
            || self.dbl_set(label, v)
            || self.place_set(label, v)
            || self.roman_set(ctx, label, v)
            || self.saved_set(ctx, label, v)
            || self.eq_set(ctx, label, v)
            || self.artist_set(ctx, label, v)
            || self.radio_set(ctx, label, v)
            || self.explore_set(ctx, label, v)
            || self.bridge_set(ctx, label, v)
            || self.about_set(ctx, label, v)
            || self.shows_set(ctx, label, v)
            || self.stats_set(ctx, label, v)
            || self.edges_set(ctx, label, v)
            || self.people_set(ctx, label, v)
            || self.cast_set(ctx, label, v)
            || self.island_set(ctx, label, v)
            || self.ovl_set(ctx, label, v)
            || self.voice_set(ctx, label, v)
            || self.ahead_set(ctx, label, v)
            || self.pcfonts_set(label, v)
            || self.fonts_set(ctx, label, v)
            || self.tiles_set(ctx, label, v)
            || self.extreme_set(ctx, label, v)
            || self.sync_set(ctx, label, v)
            || self.sing_set(ctx, label, v)
            || self.race_set(ctx, label, v)
            || self.trip_set(ctx, label, v)
            || self.takeover_set(ctx, label, v)
            || self.update_set(ctx, label, v)
            || self.presets_set(label, v)
    }

    fn part_named(&self, name: &str, arg: &str) -> Option<Act> {
        None
            .or_else(|| self.lyrics_named(name, arg).map(Act::Lyrics))
            .or_else(|| self.saved_named(name, arg).map(Act::Saved))
            .or_else(|| self.eq_named(name, arg).map(Act::Eq))
            .or_else(|| self.artist_named(name, arg).map(Act::Artist))
            .or_else(|| self.radio_named(name, arg).map(Act::Radio))
            .or_else(|| self.explore_named(name, arg).map(Act::Explore))
            .or_else(|| self.bridge_named(name, arg).map(Act::Bridge))
            .or_else(|| self.about_named(name, arg).map(Act::About))
            .or_else(|| self.shows_named(name, arg).map(Act::Shows))
            .or_else(|| self.search_live_named(name, arg).map(Act::Shows))
            .or_else(|| self.search_catalog_named(name, arg))
            .or_else(|| self.stats_named(name, arg).map(Act::Stats))
            .or_else(|| self.edges_named(name, arg).map(Act::Edges))
            .or_else(|| self.people_named(name, arg).map(Act::People))
            .or_else(|| self.cast_named(name, arg).map(Act::Cast))
            .or_else(|| self.island_named(name, arg).map(Act::Island))
            .or_else(|| self.voice_named(name, arg).map(Act::Voice))
            .or_else(|| self.ahead_named(name, arg).map(Act::Ahead))
            .or_else(|| self.follow_named(name, arg).map(Act::Follow))
            .or_else(|| self.collab_named(name, arg).map(Act::Collab))
            .or_else(|| self.sync_named(name, arg).map(Act::Libsync))
            .or_else(|| self.sing_named(name, arg).map(Act::Sing))
            .or_else(|| self.race_named(name, arg).map(Act::Race))
            .or_else(|| self.story_named(name, arg).map(Act::Story))
            .or_else(|| self.presets_named(name, arg).map(Act::Presets))
            .or_else(|| self.gallery_named(name, arg).map(Act::Gallery))
            .or_else(|| self.pcfonts_named(name, arg).map(Act::PcFonts))
            .or_else(|| self.themes_named(name, arg))
            .or_else(|| self.trip_named(name, arg).map(Act::Trip))
            .or_else(|| self.takeover_named(name, arg).map(Act::Takeover))
            .or_else(|| self.update_named(name, arg).map(Act::Update))
            .or_else(|| self.folderpics_named(name, arg).map(Act::FolderPic))
            .or_else(|| self.own_named(name, arg).map(Act::Own))
    }

    fn parts_log(&self) -> Vec<String> {
        [self.lyrics_log(), self.saved_log(), self.eq_log(), self.artist_log(), self.radio_log(), self.explore_log(), self.bridge_log(), self.about_log(), self.shows_log(), self.stats_log(), self.edges_log(), self.people_log(), self.cast_log(), self.island_log(), self.voice_log(), self.ahead_log(), self.fonts_log(), self.follow_log(), self.collab_log(), self.sync_log(), self.sing_log(), self.race_log(), self.story_log(), self.presets_log(), self.gallery_log(), self.pcfonts_log(), self.extreme_log(), self.themes_log(), self.trip_log(), self.newest_log(), self.takeover_log(), self.update_log(), perf::log(self.bgq().name), self.volume_log(), self.sounds_log(), self.kbd_log(), settings::bars_log(self), intro::log(), self.folderpics_log(), self.own_log(), self.cover_log(), hrow::log(), self.warm_log()].concat()
    }

    /// At rest (no frame drawn till one's asked for: Windows' own — frame.rs —, eframe's — desktop.rs): what changes by a clock asks for its
    /// frame on time — a word's fade and end, a second press's wait, what's written 30 s after a change; the tests'
    /// presses, their picture, quitting and the frames' count. What else changes by a clock shows within a second
    /// (frame.rs's own look then).
    fn wakes(&self, ctx: &egui::Context) {
        let t = self.t;
        let mut at = Vec::new();
        if let Some(&(_, _, until)) = self.toast.as_ref() {
            at.extend([until - 0.25, until]); // (its fade away begins — smooth::toast — and its end)
        }
        at.extend(self.sure.as_ref().map(|s| s.1));
        at.extend(self.store.due().map(|d| t + d));
        if self.did < self.o.acts.len() {
            // (a press's two frames after it at once — not a rest:<s> step's —, then the next press's time)
            let now = !self.fake.is_empty() || self.held || (self.n < self.did_in + 2 && self.rest.is_none());
            at.push(if now { t } else { 1. + self.did as f64 * 0.4 + self.late });
        }
        at.extend(self.o.quit.map(|q| q + self.late));
        if self.o.shot.is_some() && !self.shot_sent {
            at.push(self.o.at.max(t)); // (a strip's: one a frame from then on)
        }
        if !self.fps_said {
            at.push(10.);
        }
        if let Some(next) = at.into_iter().filter(|a| *a >= t - 0.5).reduce(f64::min) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((next - t).max(0.)));
        }
    }

    fn parts_tick(&mut self, ctx: &egui::Context) {
        self.plays_tick();
        self.lyrics_tick(ctx); // (what plays, once its sound is found: told to the thread finding its lyrics)
        self.radio_tick(ctx); // (Autoplay: where the song is, and its next looked for once its upload is known; the retry's wait)
        self.saved_tick(); // (a song pressed isn't kept waiting by the songs coming here)
        self.tg_host(false); // (Listen together: a song or a pause of yours told as it happens — people/together.rs)
        self.cast_tick(ctx);
        self.island_tick(ctx);
        self.ovl_tick(ctx);
        self.voice_tick(ctx);
        self.ahead_tick(ctx);
        self.follow_tick(ctx);
        self.collab_tick(ctx);
        self.sync_tick(ctx);
        self.sing_tick(ctx);
        self.themes_tick(ctx);
        self.update_tick(ctx);
        self.warm_tick(ctx); // (the library's pictures got ready at the start: warm.rs)
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0., 0., 0., 1.]
    }

    // the app's own work, each pass before ui() draws — and while the window is hidden (minimised, or its frames held back
    // by a Wayland compositor) the only thing eframe runs: a song's end still starts the next, a media key is still
    // heard, --quit still comes. (Its input is then the last shown frame's: song files dropped on the window are ui()'s)
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_window(ctx); // (the window going and coming back, as the page's visibilitychange: sync.rs)
        self.keep_awake(ctx); // (the screen kept on while a song plays and the window shows: desktop.rs)
        let ctx = ctx.clone();
        let entered = Instant::now(); // (the frame's own work begins: perf.rs)
        self.dt = None;
        // the time: the app's own clock is the real one; a frame's share of it for what moves is egui's steady reading while
        // frames follow one another, and the real gap when they don't (software graphics: egui's is then a guess of 1/60 s)
        let mut slept = 0.;
        if paced(&self.o) && !self.o.threaded {
            // (off screen, frames that don't wait for the display: 60 a second at most, as a screen gives — the tests' 144
            // with NETHERFLOW_HZ: smooth.rs. Windows' own frame paces its own by the screen's refreshes, 60 a second when
            // it sleeps: frame.rs)
            let wait = self.t + 1. / smooth::hz() - self.t0.elapsed().as_secs_f64();
            if wait > 0. {
                let at = std::time::Instant::now();
                std::thread::sleep(std::time::Duration::from_secs_f64(wait));
                slept = at.elapsed().as_secs_f64();
            }
        }
        perf::frame(entered); // (the tests' frame costs: the last frame's own work ended as this one came — perf.rs)
        let now = self.t0.elapsed().as_secs_f64();
        if let Some(l) = smooth::frame(now, _frame.info().cpu_usage, slept) {
            self.note(l); // (a test press's frames: how long each took to make — smooth.rs)
        }
        for l in smooth::took() {
            self.note(l); // (a change finished: how long it took — smooth.rs)
        }
        self.gap = (now - self.t) as f32;
        // (after a rest — Windows' own frame made none while nothing moved: frame.rs —, all of it: what moves is still)
        self.since += if smooth::rested().is_some() { self.gap as f64 } else { (self.gap as f64).min(0.1) };
        let dt = if self.still { self.gap.clamp(0., 0.25) } else { ctx.input(|i| i.stable_dt).min(0.1) };
        self.t = now;

        // (the readings, with --log: when the first frame came, and how evenly the frames come from 4 s to 10 s)
        self.n += 1;
        if self.n <= 2 {
            self.note(format!("{} {}", if self.n == 1 { "first_ui" } else { "first_frame" }, epoch_ms()));
            #[cfg(windows)]
            if self.n == 2 {
                self.note(format!("icon {}", frame::icons())); // (the window's icons as Windows gives them out: smoke-window.sh)
            }
        }
        // (… and of them, how many were drawn: Windows' own frame draws none the same as the last at rest — frame.rs)
        static DRAWN4: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let drawn = smooth::DRAWN.load(std::sync::atomic::Ordering::Relaxed);
        if (4. ..10.).contains(&now) {
            if self.ft.is_empty() {
                DRAWN4.store(drawn, std::sync::atomic::Ordering::Relaxed);
            }
            self.ft.push(now);
        } else if now >= 10. && !self.fps_said && self.ft.len() > 2 {
            self.fps_said = true;
            let gap = self.ft.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max);
            let fps = (self.ft.len() - 1) as f64 / (self.ft[self.ft.len() - 1] - self.ft[0]);
            let drawn = if self.o.threaded { drawn - DRAWN4.load(std::sync::atomic::Ordering::Relaxed) } else { self.ft.len() as u64 };
            self.note(format!("fps {fps:.1} max_gap_ms {:.1} frames {} drawn {drawn}", gap * 1000., self.ft.len()));
        }
        // (a press held still holds quitting back as much as it's late — a slow start or slow frames on a busy computer
        // closed the window with presses still to come)
        let late = if self.held { self.late.max(now - 1. - self.did as f64 * 0.4) } else { self.late };
        if self.o.quit.is_some_and(|q| now >= q + late) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.o.blank {
            ctx.request_repaint_after(std::time::Duration::from_millis(500)); // (idle, as an unchanging page is)
            return;
        }
        (self.maxed, self.full) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
        self.glide_step(&ctx);
        // (the window's name: the song's, as the page's document.title — setNow; none yet, "NetherFlow")
        let named = egui::Id::unique("window-title");
        let said = ctx.data(|d| d.get_temp::<String>(named));
        let name = self.pl.current.as_ref().map(|c| q::swap(&format!("{} — NetherFlow", c.title), &self.qn)).or_else(|| said.is_some().then(|| self.app_name().to_string()));
        if let Some(name) = name.filter(|n| said.as_ref() != Some(n)) {
            ctx.data_mut(|d| d.insert_temp(named, name.clone()));
            self.note(format!("title {name}")); // (the tests read it)
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(name));
        }
        // (the window's size in pixels as it changes, and on Windows the least it's held to: smoke-window.sh)
        let px = (ctx.viewport_rect().size() * ctx.pixels_per_point()).round();
        crash::size(px.x, px.y);
        self.gpu_trouble(&ctx);
        if px != self.px {
            self.px = px;
            #[cfg(windows)]
            let least = frame::least_said();
            #[cfg(not(windows))]
            let least = "";
            self.note(format!("window {}x{}{least}", px.x, px.y));
        }

        self.say_unheard();
        self.media_box(); // (Windows' media box: the app's own timeline through a Smooth mix — radio.rs)
        // what the engine said: a song ended, a media key, a song that wouldn't open
        for e in self.eng.poll() {
            match e {
                engine::Ev::Ended(0) if self.mix_out() => self.mix_hand(), // (Smooth mix: the song going out ended as the mix hands over)
                // (a live station has no end: its line broke off, and it's waited for — it went silent for good, Play dead)
                engine::Ev::Ended(0) if self.pl.current.as_ref().is_some_and(|c| c.id.starts_with("rd:")) => self.song_failed("network: the station broke off"),
                engine::Ev::Ended(0) => {
                    self.trouble = 0;
                    self.note(format!("ended {}", self.pl.current.as_ref().map_or("-", |c| c.title.as_str()))); // (the tests count them)
                    self.next(true);
                }
                engine::Ev::Playing(0) => {
                    self.radio.since = None;
                    self.note(format!("sound {} {:.3}", epoch_ms(), self.t)); // (tools/measure.py: when a song was first heard, by the wall clock and the app's)
                }
                // a stream that wouldn't open, or stopped: its address asked for afresh, from there — and again each time it
                // got further than the last (by more than a second); no further, a song that won't play
                engine::Ev::Err(msg) if self.fs.is_some() => {
                    self.note(format!("err {msg}"));
                    let (vid, url) = self.fs.take().map_or_else(Default::default, |f| (f.vid, f.url));
                    let at = self.clock().0;
                    flow::forget(&vid);
                    match self.pl.current.clone() {
                        // (a live station's line broke off: as its end is)
                        Some(c) if c.id.starts_with("rd:") && at > 1. => self.song_failed("network: the station broke off"),
                        // (an episode or a station that gave nothing: its host silent, it isn't asked twice at once)
                        Some(c) if at > self.tried + 1. || !c.ep.is_empty() && self.tries == 0 && !stream::failing() => {
                            (self.tries, self.tried) = (self.tries + 1, at);
                            self.radio.alone = true;
                            self.load_song(&c, at);
                            self.radio.alone = false;
                            if !self.playing {
                                self.eng.play(0, false); // (paused: an episode, or a copy saved since, starts at once)
                            }
                        }
                        // (YouTube limiting this connection — its host's "too many requests", to it or to its start fetched
                        // ahead: kept, not skipped)
                        _ if !vid.is_empty() && (net::limited_playing() || stream::limited(&url)) => self.song_failed(uploads::REFUSED),
                        // (its host silent or failing: the line, not the song — kept too)
                        _ if stream::failing() => self.song_failed("network: its stream broke off"),
                        // (an episode's or a station's said when to come back: kept till then, unless the next one's saved here, or
                        // its host can be asked now)
                        Some(c) if !c.ep.is_empty() && stream::limited(&url) && ahead::next_of(&mut self.pl).is_none_or(|n| self.saved_file(&n).is_none() && !net::refused_for(&n.ep).is_zero()) => {
                            self.radio.told = stream::source(&url).map_or(0, |u| net::refused_for(&u).as_secs() as u32 + 1);
                            self.song_failed("network: its stream broke off");
                        }
                        _ => self.song_failed("wouldn't load"), // (the page's word for it: playerError's songFailed)
                    }
                }
                // a file, or a song saved here, that won't play: the next — the music carries on (the page's playerError)
                engine::Ev::Err(msg) => {
                    self.note(format!("err {msg}"));
                    self.song_failed("wouldn't play");
                }
                engine::Ev::Key(k, t) => {
                    if let Some(a) = self.media_key(&k, t) {
                        self.act(&ctx, a);
                    }
                }
                engine::Ev::Ai(v) => self.sing_ev(v), // (Sing's AI, made by the engine: sing.rs)
                engine::Ev::Scan(v) => self.mix_scan(v), // (Smooth mix: radio.rs)
                engine::Ev::Rest(on, stopped) => self.note(format!("sound {} | stopped {stopped}", if on { "at rest" } else { "run again" })), // (the tests')
                _ => {}
            }
        }
        if self.playing && self.t - self.kept_at > 5. {
            self.keep_at();
        }
        self.mood_tick(&ctx); // (the sleep timer and the wake-up: mood.rs)
        self.stats_tick(); // (Your stats: the song playing counted, every 5 s — stats.rs)
        // what the app's own threads have to say: a search's results
        while let Ok(m) = self.rx.try_recv() {
            self.phone.due = true;
            match m {
                Msg::Found(which, r) => self.found(which, r),
                Msg::Stream(which, at, r) => self.stream_found(which, at, r),
                Msg::Story(m) => self.story_msg(m),
                Msg::Lyrics(m) => self.lyrics_msg(m),
                Msg::Saved(m) => self.saved_msg(m),
                Msg::Eq(m) => self.eq_msg(m),
                Msg::Artist(m) => self.artist_msg(m),
                Msg::Radio(m) => self.radio_msg(m),
                Msg::Explore(m) => self.explore_msg(m),
                Msg::Bridge(m) => self.bridge_msg(m),
                Msg::About(m) => self.about_msg(m),
                Msg::Shows(m) => self.shows_msg(m),
                Msg::Stats(m) => self.stats_msg(m),
                Msg::Edges(m) => self.edges_msg(m),
                Msg::People(m) => self.people_msg(m),
                Msg::Cast(m) => self.cast_msg(m),
                Msg::Island(m) => self.island_msg(m),
                Msg::Gallery(m) => self.gallery_msg(m),
                Msg::Voice(m) => self.voice_msg(m),
                Msg::Ahead(m) => self.ahead_msg(m),
                Msg::Follow(m) => self.follow_msg(m),
                Msg::Collab(m) => self.collab_msg(m),
                Msg::Libsync(m) => self.sync_msg(m),
                Msg::Sing(m) => self.sing_msg(m),
                Msg::Trip(m) => self.trip_msg(m),
                Msg::Takeover(m) => self.takeover_msg(m),
                Msg::Update(m) => self.update_msg(m),
                Msg::Plays(n, p) => self.plays_file(n, p),
                Msg::Again(f) => self.again(f),
                Msg::Link(l) => self.link_given(&ctx, &l),
                Msg::Files(n, l) => {
                    if n == self.opening {
                        self.opening_over();
                        self.open_list(l);
                    }
                }
                Msg::Last(print, last) => self.keep_last(print, last),
                Msg::Pick(k, x) => self.knobs_pick(k, x),
                Msg::PickBack(k, v, x) => self.knobs_pick_back(k, &v, &x),
            }
        }
        self.custom &= self.panel == Some(Panel::Settings); // (Customize is Settings': gone with it — knobs.rs)
        // (the parts that work every frame: radio.rs, cast.rs, island.rs, voice.rs, ahead.rs)
        self.parts_tick(&ctx);
        // (the lyrics gone from the screen, or in another look: the letters they made the font atlas tall with let go —
        // vendor/epaint SHRINK)
        let (home, page, view, look) = (self.home, self.page.is_some(), self.store.get("netherflow.view"), self.store.get("netherflow.lanim"));
        let was = &self.lyric_was;
        if (was.0, was.1, was.2.as_str(), was.3.as_str()) != (home, page, view, look) {
            self.lyric_was = (home, page, view.to_string(), look.to_string());
            egui::epaint::SHRINK.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        // (NFF reads its letters' shapes from the font atlas: while it's the look, the atlas's whole picture is kept here as
        // before, never read back from the card — a wait there, each time the look first drew on an atlas — and, picked
        // now, the atlas started over to keep it whole from its first letter; another look, given back at the next start)
        let nff = crate::lyrics::anim::pick(&self.store) == "NFF";
        if egui::epaint::KEEP_WHOLE.swap(nff, std::sync::atomic::Ordering::Relaxed) != nff && nff {
            egui::epaint::START_OVER.store(true, std::sync::atomic::Ordering::Relaxed);
        }

        // the tests' presses, one every 0.4 s from 1 s — each once the one before has played out: its pretend input all
        // in, its result drawn, a scroll done, what moves 0.3 s on (a sleeping screen or a busy computer can make frames
        // slower than the presses, and egui moves things by 0.1 s at most a frame: the presses after one held, and
        // quitting, then come as much later)
        while self.did < self.o.acts.len() && self.t >= 1. + self.did as f64 * 0.4 + self.late {
            // (wait:<words>: on once a line of the log since the press before it has those words — 8 s at most, then on
            // without them, the run's own checks saying what didn't come; the presses after it, and quitting, as much later)
            if let Some(words) = self.o.acts[self.did].strip_prefix("wait:") {
                let (heard, since) = (self.heard.borrow().0.contains(words), self.t - self.heard.borrow().1);
                if !heard && since < 8. {
                    self.late = self.t - 1. - self.did as f64 * 0.4;
                    break;
                }
                self.note(format!("do wait:{words} -> {} {since:.1} s after the press", if heard { "heard" } else { "not heard" }));
                self.did += 1;
                continue;
            }
            if !self.fake.is_empty() || self.n < self.did_in + 2 || self.since < 0.3 || ctx.input(|i| i.is_scrolling()) {
                self.held = true;
                break;
            }
            if std::mem::take(&mut self.held) {
                self.late = self.t - 1. - self.did as f64 * 0.4;
            }
            (self.did_in, self.since) = (self.n, 0.);
            *self.heard.borrow_mut() = (String::new(), self.t);
            let name = self.o.acts[self.did].clone();
            self.did += 1;
            // (rest:<s>: the next press s seconds on, nothing asked of the window meanwhile; then the frames made and drawn
            // in that while, said — Windows' own frame draws none that's the same as the last: frame.rs)
            let drawn = smooth::DRAWN.load(std::sync::atomic::Ordering::Relaxed);
            if let Some((s, n, d)) = self.rest.take() {
                self.note(format!("rested {s} s: frames {} | drawn {}", self.n - n, drawn - d));
            }
            if let Some(s) = name.strip_prefix("cover:") {
                // (cover:on / off: the window taken as wholly under another app's window, or not, in place of Windows'
                // word — frame.rs, island.rs's COVERED)
                island::COVER_TEST.store(match s { "on" => 1, "off" => 2, _ => 0 }, std::sync::atomic::Ordering::Relaxed);
                self.note(format!("do {name}"));
                continue;
            }
            if let Some(s) = name.strip_prefix("rest:") {
                self.late += s.parse::<f64>().unwrap_or(0.);
                self.rest = Some((s.to_string(), self.n, drawn));
                self.note(format!("do {name}"));
                continue;
            }
            if let Some(l) = smooth::press(&name, self.t) {
                self.note(l);
            }
            if let Some(frames) = fake_events(&placed(&self.ctx, &name)) {
                self.fake.extend(frames);
                self.note(format!("do {name}"));
                continue;
            }
            // (gpu:error, gpu:scenes, gpu:lost, panic: what a weak card or a bug can do, forced — crash.rs)
            if let Some(l) = self.force(&name) {
                self.note(format!("do {name} -> {l}"));
                continue;
            }
            if let Some(to) = name.strip_prefix("page:") {
                swipe::want(to); // ("page:Name": the pages open glide to the one of that name, or with a row of it — swipe.rs)
                self.note(format!("do {name}"));
                continue;
            }
            match self.named(&name) {
                // ("upnext:n": the queue's nth song added by hand, as ⋯ › Add to queue will)
                Some(Act::Say(s)) if s.starts_with('\u{1}') => {
                    if let Some(t) = self.pl.queue.iter().find(|t| t.id == s[1..]).cloned() {
                        self.pl.enqueue(t, false);
                    }
                }
                Some(a) => {
                    let (new, all) = (name.starts_with("newlist:"), name.starts_with("addall:"));
                    if all {
                        if let Act::AddTo(id, _) = &a {
                            self.lib.add(id, &self.pl.queue.clone());
                            self.keep_lib();
                        }
                    } else {
                        self.act(&ctx, a);
                    }
                    if new {
                        self.act(&ctx, Act::AskDone(true));
                    }
                }
                None => {}
            }
            let dump = (Instant::now(), smooth::logged_now()); // (the tests' own state lines below: no part of a frame's work — the app without --do never makes them)
            let (t, d) = self.clock();
            self.note(format!("do {name} -> {} | playing {} | t {t:.1} / {d:.1} | qi {} of {} | up {} | panel {:?}", self.pl.current.as_ref().map_or("-", |c| c.title.as_str()), self.playing, self.pl.qi, self.pl.queue.len(), self.pl.up_next.len(), self.panel));
            self.note(self.place_log());
            self.note(format!("   covers {} | its cover {} | app time {:.1} s", self.covers.len(), match self.pl.current.as_ref().map(|c| self.covers.get(&c.id)) { Some(Some(Some(_))) => "in", Some(Some(None)) => "coming", Some(None) => "not asked", None => "-" }, self.t)); // (the song playing's: screen.rs)
            self.note(format!("   paused clock {:.2} | going {:.2} | stops {} | screen {}", self.flow, self.flow_k, self.flow_stops(), self.paused_thing().unwrap_or("-"))); // (Animations when paused: paused.rs)
            self.note(format!("   page {:?} | menu {} | ask {} | liked {} | lists {:?} | recent {} | said {}", self.page, self.menu.is_some(), self.ask.is_some(), self.lib.liked.len(), self.lib.playlists.iter().map(|p| format!("{} ({})", p.name, p.tracks.len())).collect::<Vec<_>>(), self.lib.recent.len(), self.toast.as_ref().map_or("-", |t| t.0.as_str())));
            self.note(format!("   motion {} | changes {} | panels in from {:.2}", cursor::motion(), smooth::changes(), settings::least_shown())); // (less motion: none begun — smooth.rs)
            self.note(format!("   full {} | glide {} | opens {} | to_song {} | home {}", self.full, self.glide.is_some(), self.open_player(), self.to_song.is_some(), self.home || self.pl.current.is_none())); // (Esc in full screen, the player opened by a song, home or the song's page under the pages: the tests read it)
            if let Some(l) = screen::top_log(&ctx) {
                self.note(l); // (the header's tools: their icons or their names, and where — screen.rs)
            }
            if !self.status.is_empty() {
                self.note(format!("   status {} | from {:?}", self.status, self.from));
            }
            for l in self.parts_log() {
                self.note(l);
            }
            if let Some(l) = self.page.as_ref().filter(|v| **v != View::Library).map(|v| self.shown(v)) {
                self.note(format!("   shown {} | first {} | order {} | edit {}", l.len(), l.first().map_or("-", |t| t.title.as_str()), self.page.as_ref().map_or("-", |v| self.sort_of(v)), self.edit));
            }
            if self.page == Some(View::Search) {
                let f = &self.finder;
                self.note(format!("   find {:?} | sent {:?} | stat {} | filter {} | terms {:?}", f.q, f.sent, f.stat, f.filter, self.lib.terms));
                if let Some(l) = self.search_live_log() {
                    self.note(l); // (the artist's live concerts: shows.rs)
                }
                if let Some(l) = self.search_catalog_log() {
                    self.note(l); // (the Audius songs and radio stations: shows.rs)
                }
            }
            if self.panel == Some(Panel::Moods) {
                let m = self.mood_now(); // (its colours: the text's, the highlight's, the secondary — the Custom mood's tests, moods.rs)
                self.note(format!("   moods {} rows | mood {} now {} | bgbeat {} | bg {} | q {} | colours #{:06x} #{:06x} #{:06x} | word {}", self.mood_rows().len(), self.mood_pref(), m.name, self.bg_beat(), self.background(), self.bgq().name, m.ink, m.a, m.b, self.word_now()));
                self.note(format!("   plates {} bg {} |", self.plates(), self.background()));
                self.note(format!("   wall {} |", self.wall_now())); // (Song Wall's songs: how many, the first — wall.rs)
                self.note(format!("   cover lyrics {}", self.cover_lyrics())); // (the Cover background's own row: settings.rs)
            }
            if self.panel == Some(Panel::Settings) && self.custom {
                self.note(self.customize_log(&ctx)); // (Customize's pages: knobs.rs)
            } else if self.panel == Some(Panel::Settings) {
                self.note(format!("   settings {} rows | size {} | zoom {} | jump {} | folders {} | show {} | beat {} | vis {} {} | bar {} | home {} | app time {:.1} s", self.setting_rows().len(), self.ui_size(), ctx.zoom_factor(), self.jump(), self.folders, self.view(), self.beat(), self.vis_pick(), vis::LOOKS[self.vis.now], self.bar(), self.home_rows(), self.t));
                self.note(self.settings_plain()); // (Settings' rows in order: settings.rs)
            }
            if let Some(l) = pfind::log(&ctx, self.panel) {
                self.note(l); // (a panel's search line: pfind.rs)
            }
            for l in swipe::log(&ctx) {
                self.note(l); // (the pages swiped: swipe.rs)
            }
            smooth::logged_since(dump.1, dump.0.elapsed().as_secs_f64());
        }

        // away (minimised, or wholly under another app's window — a game: frame.rs): nothing is drawn — the song carries
        // on, and what the engine has to say still wakes this
        if ctx.input(|i| i.viewport().minimized == Some(true)) || island::COVERED.load(std::sync::atomic::Ordering::Relaxed) {
            if phone::on() {
                self.phone_say(false); // (the lock screen's line of the lyrics goes on: phone.rs)
            }
            self.store.tick(false);
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        self.dt = Some(dt);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if std::env::var_os("NETHERFLOW_SIZE_MARK").is_some() {
            // (tools/resize-test: the size this frame is laid out for, as a colour by the top left corner — a frame Windows
            // shows at another size is found exactly)
            let (k, r) = (ctx.pixels_per_point(), ctx.viewport_rect());
            let (w, h) = ((r.width() * k).round() as u32, (r.height() * k).round() as u32);
            let c = egui::Color32::from_rgb(w as u8, (w >> 8 & 15 | (h >> 8 & 15) << 4) as u8, h as u8);
            ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("size-mark"))).rect_filled(egui::Rect::from_min_size(egui::pos2(12. / k, 12. / k), egui::vec2(32. / k, 32. / k)), 0., c);
        }
        let Some(dt) = self.dt.take() else { return }; // (logic() just ran: nothing to draw, minimised or --blank)
        desktop::drawn(); // (the window's on screen: the screen may be held on)
        // song files dropped on the window
        let mut dropped = Vec::new();
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            if self.folderpics_drop(&ctx, f.path()) {
                continue; // (a picture dropped on one of the library's folders: its own — folderpics.rs)
            }
            if self.more_drop(f.path()) {
                continue; // (a playlist file: imported — bridge/more.rs)
            }
            dropped.push(f.path().to_path_buf());
        }
        // (song files dropped on a playlist — its page, or its folder in the library — are added to it; else they play)
        let files = self.own_drop(&ctx, &dropped);
        if !files.is_empty() {
            self.open(files);
        }
        self.dbl_frame(&ctx); // (Double-click to pause: dbl.rs)
        let acts = self.draw(ui, dt);
        intro::draw(&ctx); // (the intro over everything, while it plays: intro.rs)
        if self.n == 1 {
            self.note(format!("first_drawn {}", epoch_ms())); // (--log: the first frame laid out; then egui's painting, the backdrop's programs, the window shown)
        }
        self.cursor_frame(&ctx); // (the cursor, and the lyrics leaning to the mouse: cursor.rs)
        perf::end(&ctx); // (the card's last stamp, over everything: the tests' frame costs, the built-in graphics' own — perf.rs)
        if phone::on() && !acts.is_empty() {
            self.phone.due = true;
        }
        for a in acts {
            self.act(&ctx, a);
        }
        if phone::on() {
            self.phone_say(true);
        }
        smooth::done(&ctx); // (this frame's layers, checked against the letters' atlas: smooth.rs)
        self.store.tick(false);
        if self.still && !self.playing && !smooth::busy() && !self.saved.coming() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200)); // (software graphics: a few frames a second at rest; a song playing, as quick as they come — at 5 a second the lyrics' words came in steps)
        } else if !self.o.threaded && self.soft || self.playing || smooth::busy() || self.saved.coming() {
            ctx.request_repaint(); // (a frame at each refresh: a song playing, a change of the app's own under way, songs coming — their share grows with no word of it; software graphics in eframe's frame — Linux's, --old-frame — as before)
        } else {
            self.wakes(&ctx); // (else only what changes is drawn — at rest, nothing: frame.rs; eframe's frame: desktop.rs's Rest)
        }

        // a picture for a look (the tests): taken once, then the window closes — or, NETHERFLOW_SHOTS=n, a strip: one a
        // frame for n frames from --at on, each <shot>-<k>-<ms since the first>.png, saved on threads of their own so
        // the frames keep their pace, the window closing once the last is saved
        if let (Some(path), false) = (self.o.shot.clone(), self.shot_sent) {
            if self.t >= self.o.at {
                static STRIP: std::sync::Mutex<(u32, f64, Vec<std::thread::JoinHandle<()>>)> = std::sync::Mutex::new((0, 0., Vec::new()));
                let n = std::env::var("NETHERFLOW_SHOTS").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
                let (k, t0) = {
                    let mut s = STRIP.lock().unwrap_or_else(|e| e.into_inner());
                    if s.0 == 0 {
                        s.1 = self.t;
                    }
                    s.0 += 1;
                    (s.0 - 1, s.1)
                };
                self.shot_sent = k + 1 >= n;
                let path = if n > 1 { path.with_file_name(format!("{}-{k}-{:.0}.png", path.file_stem().unwrap_or_default().to_string_lossy(), (self.t - t0) * 1000.)) } else { path };
                if n > 1 {
                    let (c, last) = (ctx.clone(), self.shot_sent);
                    ctx.request_screenshot(move |img| {
                        let [w, h] = img.size;
                        let save = std::thread::spawn(move || {
                            let mut out = image::RgbaImage::new(w as u32, h as u32);
                            for (i, px) in img.pixels.iter().enumerate() {
                                out.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba(px.to_array()));
                            }
                            if let Err(e) = out.save(&path) {
                                eprintln!("shot: {e}");
                            }
                        });
                        let mut s = STRIP.lock().unwrap_or_else(|e| e.into_inner());
                        s.2.push(save);
                        if last {
                            for h in s.2.drain(..) {
                                let _ = h.join();
                            }
                            c.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    return;
                }
                for l in layout::dump(&ctx) {
                    self.note(l); // (the tests' layout sweep: where everything in the picture is — layout.rs)
                }
                let (c, k) = (ctx.clone(), self.o.scale);
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.size;
                    let mut out = image::RgbaImage::new(w as u32, h as u32);
                    for (i, px) in img.pixels.iter().enumerate() {
                        out.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba(px.to_array()));
                    }
                    if k != 1. {
                        out = image::imageops::resize(&out, (w as f32 * k) as u32, (h as f32 * k) as u32, image::imageops::FilterType::Triangle);
                    }
                    if let Err(e) = out.save(&path) {
                        eprintln!("shot: {e}");
                    }
                    c.send_viewport_cmd(egui::ViewportCommand::Close);
                });
            }
        }
    }

    // the tests' pretend pointer and keys: put in with what the window itself was sent, a frame's worth at a time
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(events) = self.fake.pop_front() {
            self.did_in = self.n + 1;
            raw.focused = true; // (a name can be typed into a window that's off screen)
            raw.events.extend(events);
        }
        // (the letters' atlas is as wide as the largest texture allowed: 4096 — nothing the app draws is wider, and the
        // card's own 8192 made it twice as wide. The phone's: android.rs)
        if cfg!(not(target_os = "android")) {
            raw.max_texture_side = raw.max_texture_side.map(|s| s.min(4096));
        }
        intro::input(raw); // (the intro playing: a press skips it, and nothing reaches the app beneath — intro.rs)
        if !self.kbd_on() {
            raw.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Tab, .. })); // (Settings › Keyboard focus Off: kbd.rs)
        }
        self.hide_first_key(ctx, raw); // (Hide controls: hidden, a key on one of them only brings them back — island.rs)
    }

    // Windows ending the session or going to sleep (frame.rs, save): what waits to be written, written now, as at the
    // close — and the app goes on (a session's end can still be called off)
    fn save(&mut self, _: &mut dyn eframe::Storage) {
        self.keep(true);
        self.store.tick(true);
    }

    fn on_exit(&mut self) {
        self.awake(false);
        self.keep(true);
        self.store.tick(true);
        self.story_quit(); // (a story still open: its unsaved video goes with it — story.rs)
        self.update_quit(); // (an update got and checked, never restarted for: put in place now — update.rs)
        crash::trial_over(); // (closed as it should: no background brought it down — crash.rs)
        desktop::release(); // (last: another start takes the profile only once its last state is saved)
    }
}

/// Whether the window opens maximized: a normal start yes; off the screen or at a size asked for (the tests) no.
fn start_max(offscreen: bool, sized: bool) -> bool {
    !offscreen && !sized
}

/// Linux without Wayland: winit's keyboard on X11 needs libxkbcommon-x11, and with none it panics before any window. Said
/// plainly in its place — in a box where the desktop has one (zenity, kdialog), and in the terminal — and the app ends
/// (the checker's 23 Dec: Ubuntu 26.04 comes without it).
#[cfg(target_os = "linux")]
fn x11_keyboard_or_say() {
    unsafe extern "C" {
        fn dlopen(file: *const std::ffi::c_char, mode: i32) -> *mut std::ffi::c_void;
    }
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) || std::env::var_os("WAYLAND_SOCKET").is_some();
    // (the names winit tries; RTLD_LAZY, left open: winit opens it next)
    if wayland || [c"libxkbcommon-x11.so.0", c"libxkbcommon-x11.so"].iter().any(|n| !unsafe { dlopen(n.as_ptr(), 1) }.is_null()) {
        return;
    }
    let say = "NetherFlow needs libxkbcommon-x11 to start without Wayland. Install it, then start NetherFlow again:\n  Ubuntu, Debian: sudo apt install libxkbcommon-x11-0\n  Arch, CachyOS: sudo pacman -S libxkbcommon-x11\n  Fedora: sudo dnf install libxkbcommon-x11";
    eprintln!("{say}");
    if std::process::Command::new("zenity").args(["--error", "--title=NetherFlow", "--no-markup", &format!("--text={say}")]).status().is_err() {
        let _ = std::process::Command::new("kdialog").args(["--title", "NetherFlow", "--error", say]).status();
    }
    std::process::exit(1);
}

/// Linux on X11: the window filled as it first shows. winit asks for it with a message to the desktop, which heeds one
/// only about a window already on the screen, and ours is still hidden then: said on the window itself instead, read as
/// it's shown.
#[cfg(target_os = "linux")]
fn filled_on_x11(cc: &eframe::CreationContext) -> Option<()> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::{connection::Connection, protocol::xproto::{AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, PropMode}, wrapper::ConnectionExt as _};
    let w = match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(h) => h.window as u32,
        RawWindowHandle::Xcb(h) => h.window.get(),
        _ => return None, // (Wayland: filled from its first picture already)
    };
    let (c, _) = x11rb::connect(None).ok()?;
    let atom = |n: &str| Some(c.intern_atom(false, n.as_bytes()).ok()?.reply().ok()?.atom);
    let filled = [atom("_NET_WM_STATE_MAXIMIZED_VERT")?, atom("_NET_WM_STATE_MAXIMIZED_HORZ")?];
    c.change_property32(PropMode::REPLACE, w, atom("_NET_WM_STATE")?, AtomEnum::ATOM, &filled).ok()?.check().ok()?;
    // (its first picture, drawn while it's hidden, is lost, and X shows what's behind the window till the next: the start
    // film's own dark instead (intro.rs, draw) — taken off again after the start, or each resize would flash it)
    c.change_window_attributes(w, &ChangeWindowAttributesAux::new().background_pixel(0x130d21)).ok()?.check().ok()?;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let _ = c.change_window_attributes(w, &ChangeWindowAttributesAux::new().background_pixmap(x11rb::NONE)).map(|r| r.check());
    });
    Some(())
}

#[test]
fn starts_maximized() {
    assert!(start_max(false, false));
    assert!(!start_max(true, false) && !start_max(false, true) && !start_max(true, true));
}

// a file:// address as its path (%XX read back; a host part, never anything but this computer's, dropped)
#[cfg(any(target_os = "linux", test))]
pub(crate) fn file_path(u: &str) -> String {
    let r = u.trim_start_matches("file://");
    let r = &r[r.find('/').unwrap_or(r.len())..];
    let b = r.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(v)) => (out.push(v), i += 3),
            (c, _) => (out.push(c), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
#[test]
fn desktop_addresses_read_as_paths() {
    assert_eq!(file_path("file:///home/a%20b/%C3%BC.mp3"), "/home/a b/\u{fc}.mp3");
    assert_eq!(file_path("file://localhost/x/y.flac"), "/x/y.flac");
}
