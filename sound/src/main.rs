// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound engine as a program of its own, as the desktop app starts it (soundengine.js): lines of JSON on stdin, what
// happened on stdout — the engine itself in lib.rs. --probe: what it can play here, said and gone. --ai: Sing's AI, as the
// engine starts it (ai.rs: ended, and all it held with it, when Sing's turned off).
// (no console of its own: Windows started a hidden console host process beside it for nothing — it talks through pipes)
#![cfg_attr(windows, windows_subsystem = "windows")]
use std::io::BufRead;

fn main() {
    if std::env::args().any(|a| a == "--probe") {
        println!("{}", netherflow_sound::probe());
        return;
    }
    #[cfg(not(target_os = "android"))]
    if std::env::args().any(|a| a == "--ai") {
        return netherflow_sound::ai_program();
    }
    #[cfg(windows)]
    if let Some(id) = std::env::args().skip_while(|a| a != "--aumid").nth(1) {
        netherflow_sound::set_aumid(&id);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    netherflow_sound::run(rx, &mut std::io::stdout().lock());
}
