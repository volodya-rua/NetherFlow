// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The exe's own icons on Windows, NetherFlow's: 1, black (assets/icon.ico) — what Explorer, Start and a pinned button
// show, Windows taking the first — and 2, white (assets/icon-white.ico); the window wears the one the taskbar's colour
// calls for, at the sizes Windows draws it (frame.rs: icon). Made by the Windows SDK's resource compiler, no crate;
// without one the exe has none, nor the window
#[cfg(windows)]
#[path = "src/programs.rs"]
mod programs;

fn main() {
    let var = |k| std::env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    // (Windows' segment heap for the whole process, the graphics driver's memory in it too: what's let go after a theme or
    // a background goes back to Windows — tens of MB less, most after a theme like Redline is left)
    let manifest = std::path::PathBuf::from(var("CARGO_MANIFEST_DIR")).join("netherflow.manifest");
    println!("cargo:rerun-if-changed=netherflow.manifest");
    for a in ["/MANIFEST:EMBED".to_string(), "/MANIFESTUAC:NO".to_string(), format!("/MANIFESTINPUT:{}", manifest.display())] {
        println!("cargo:rustc-link-arg-bins={a}");
    }
    let out = std::path::PathBuf::from(var("OUT_DIR"));
    #[cfg(windows)]
    bake(&out);
    #[cfg(windows)]
    bake_fxc(&out);
    let mut rc_text = String::new();
    for (id, name) in [(1, "icon.ico"), (2, "icon-white.ico")] {
        println!("cargo:rerun-if-changed=assets/{name}");
        let ico = std::path::PathBuf::from(var("CARGO_MANIFEST_DIR")).join("assets").join(name);
        rc_text += &format!("{id} ICON \"{}\"\n", ico.display().to_string().replace('\\', "/"));
    }
    std::fs::write(out.join("icon.rc"), rc_text).expect("icon.rc");
    // (rc.exe: the newest Windows SDK's, else a developer prompt's on the PATH)
    let kits = std::path::PathBuf::from(std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:/Program Files (x86)".into())).join("Windows Kits/10/bin");
    let rc = std::fs::read_dir(kits).into_iter().flatten().flatten().map(|d| d.path().join("x64/rc.exe")).filter(|p| p.exists()).max().unwrap_or_else(|| "rc.exe".into());
    let res = out.join("icon.res");
    match std::process::Command::new(&rc).arg("/nologo").arg("/fo").arg(&res).arg(out.join("icon.rc")).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        _ => println!("cargo:warning=no Windows resource compiler (rc.exe): the exe gets no icon of its own"),
    }
}

// The programs wgpu compiles for itself as the app starts (egui's own, the start film's, the panels' passes), shipped
// inside the app too: assets/fxc/<key>.fxc, FXC's own output as a test start kept it in its profile (vendor/wgpu-hal:
// FXC_KEPT). One whose program has changed since is simply not found: compiled then, once, and kept in the profile
#[cfg(windows)]
fn bake_fxc(out: &std::path::Path) {
    println!("cargo:rerun-if-changed=assets/fxc");
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("assets/fxc");
    let mut all: Vec<(u64, std::path::PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| Some((u64::from_str_radix(f.path().file_stem()?.to_str()?, 16).ok()?, f.path()))).collect();
    all.sort();
    let rows: String = all.iter().map(|(k, p)| format!("    ({k}, include_bytes!(\"{}\")),\n", p.display().to_string().replace('\\', "/"))).collect();
    std::fs::write(out.join("fxc.rs"), format!("static FXC_SHIPPED: &[(u64, &[u8])] = &[\n{rows}];\n")).expect("fxc.rs");
}

// Every scene's and the Visualiser's program compiled now, by the steps the app itself would take (src/programs.rs), and
// put inside the app: shipped.rs, (key, code) in the keys' order
#[cfg(windows)]
fn bake(out: &std::path::Path) {
    println!("cargo:rerun-if-changed=src/programs.rs");
    println!("cargo:rerun-if-changed=src/wgsl");
    use programs::*;
    type Job = (String, Vec<(String, bool, &'static str)>);
    let job = |src: String, e: Vec<(&str, bool, &'static str)>| -> Job { (src, e.into_iter().map(|e| (e.0.to_string(), e.1, e.2)).collect()) };
    let mut jobs: Vec<Job> = Vec::new();
    for scene in SCENES.iter().map(|s| s.1.to_string()).chain(more().map(|s| vig(s.1.to_string()))) {
        for motion in [true, false] {
            let src = assemble(HEAD, &scene, TAIL, motion);
            let e = entries(src.contains("const POINTS: u32 = "), src.contains("fn fs_cells("));
            jobs.push(job(src, e));
        }
    }
    let vis: Vec<String> = (0..LOOKS).map(|k| format!("fs_v{k}")).collect();
    let mut e: Vec<(String, bool, &'static str)> = vec![("vs_full".into(), true, "fs_vc"), ("fs_vc".into(), false, "")];
    e.extend(vis.into_iter().map(|f| (f, false, "")));
    jobs.push((format!("{HEAD}{VIS}"), e));
    // (on a few threads: the compiler takes half a minute of one core over them all)
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(std::collections::BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(6)) {
            s.spawn(|| {
                while let Some((src, list)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let (module, info) = parse(src).expect("a scene's WGSL");
                    for (entry, vertex, with) in list {
                        let (h, real, target) = hlsl(&module, &info, &options(false), entry, *vertex, with).expect("its HLSL");
                        let code = fxc(&h, &real, target).unwrap_or_else(|| panic!("the compiler: {entry}"));
                        done.lock().unwrap().insert(key(src, entry), code);
                    }
                }
            });
        }
    });
    let mut rs = String::from("static SHIPPED: &[(u64, &[u8])] = &[\n");
    for (key, code) in done.into_inner().unwrap() {
        std::fs::write(out.join(format!("{key:016x}.dxbc")), code).expect("a program");
        rs += &format!("    ({key}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{key:016x}.dxbc\"))),\n");
    }
    rs += "];\n";
    std::fs::write(out.join("shipped.rs"), rs).expect("shipped.rs");
}
