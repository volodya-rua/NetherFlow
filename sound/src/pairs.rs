// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Every PAIR of the sound choices, tried together through the engine's own graph, offline: Crossfeed, Clarity, Loudness
// at low volume, Night mode, Singer close, Feel the bass, 360 sound and each of its modes, the equalizer off and in a few
// of its styles, the volume low, full and boosted to its most — a short list of runs in which any two choices meet at
// every pair of their values. Each run on real songs (NF_PAIR_SONGS: 48 kHz stereo WAVs, ';' between them, read where
// they are; else the test sound): no broken sample, nothing past full scale; and on two low notes its choices turned on
// and off while they play — the equalizer kept as the run has it, the volume too —: no click (more energy above 4 kHz
// around a switch, or a bigger step between two samples, than while they're held on or off). Each choice alone first,
// for its own numbers; the equalizer's own switches alone: turned on and off as the app sends it (its gains kept, "on"
// changed), and a style picked while it's on.
//   NF_PAIR_SONGS="a.wav;b.wav" cargo test --release --offline -- --ignored --nocapture every_pair_of_the_sound_tools
use crate::check::{fx, hf_burst, low_notes, peak, read_wav, render, test_sound, SR};
use serde_json::{json, Value};

const P: &[(&str, &[&str])] = &[
    ("360 sound", &["Off", "Orbit", "Wander", "Comet", "Ping-pong", "Around", "Wide", "Hall"]),
    ("Equalizer", &["Off", "Bass boost", "Treble boost", "Loudness", "Vocal", "Rock"]),
    ("Crossfeed", &["Off", "Light", "Strong"]),
    ("Singer close", &["Off", "In front", "At your ear"]),
    ("Feel the bass", &["Off", "Light", "Strong"]),
    ("Volume", &["100%", "10%", "300%"]),
    ("Clarity", &["Off", "On"]),
    ("Loudness at low volume", &["Off", "On"]),
    ("Night mode", &["Off", "On"]),
];

// (the equalizer's styles, as pc/src/eq.rs's PRESETS)
fn style(name: &str) -> [f64; 10] {
    match name {
        "Bass boost" => [7., 6., 4., 2., 0., 0., 0., 0., 0., 0.],
        "Treble boost" => [0., 0., 0., 0., 0., 1., 2., 4., 5., 6.],
        "Loudness" => [6., 4., 2., 0., -1., -1., 0., 2., 4., 6.],
        "Vocal" => [-2., -2., -1., 1., 3., 4., 4., 2., 0., -1.],
        "Rock" => [5., 4., 2., 0., -1., 0., 1., 3., 4., 4.],
        _ => [0.; 10],
    }
}

/// A short list of runs (each a value's place for every choice) in which every two choices meet at every pair of their
/// values: each run from the first pair still to meet (the biggest choices' first), the rest filled in to meet the most.
fn pairwise(p: &[(&str, &[&str])]) -> Vec<Vec<usize>> {
    let n = p.len();
    let mut order = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for a in 0..p[i].1.len() {
                for b in 0..p[j].1.len() {
                    order.push((i, a, j, b));
                }
            }
        }
    }
    order.sort_by_key(|&(i, _, j, _)| std::cmp::Reverse(p[i].1.len() * p[j].1.len()));
    let mut todo: std::collections::HashSet<_> = order.iter().copied().collect();
    let mut runs = Vec::new();
    while let Some(&(i, a, j, b)) = order.iter().find(|t| todo.contains(*t)) {
        let mut r = vec![usize::MAX; n];
        (r[i], r[j]) = (a, b);
        for k in 0..n {
            if r[k] != usize::MAX {
                continue;
            }
            let meets = |v: usize| (0..n).filter(|&m| r[m] != usize::MAX && todo.contains(&if m < k { (m, r[m], k, v) } else { (k, v, m, r[m]) })).count();
            r[k] = (0..p[k].1.len()).max_by_key(|&v| (meets(v), std::cmp::Reverse(v))).unwrap_or(0);
        }
        for x in 0..n {
            for y in x + 1..n {
                todo.remove(&(x, r[x], y, r[y]));
            }
        }
        runs.push(r);
    }
    runs
}

/// A run's volume (the player's) and what the app tells the engine for it, as pc/src/eq.rs and main.rs do: the booster
/// past 100 %, the equalizer, the tools (Loudness at low volume: how far the volume is down, 40 dB the most).
fn said(r: &[usize]) -> (f64, Vec<Value>) {
    let v = |name: &str| P.iter().zip(r).find(|((n, _), _)| *n == name).map(|((_, vals), &k)| vals[k]).unwrap_or("Off");
    let (vol, boost): (f64, f64) = match v("Volume") {
        "10%" => (0.1, 1.),
        "300%" => (1., 3.),
        _ => (1., 1.),
    };
    let down = -20. * vol.log10();
    let mut t = json!({ "space": v("360 sound"), "cross": v("Crossfeed"), "clarity": v("Clarity") == "On", "night": v("Night mode") == "On",
        "lowvol": if v("Loudness at low volume") == "On" { (down / 40.).clamp(0., 1.) } else { -1. } });
    for (k, l) in [("near", "Singer close"), ("bass", "Feel the bass")] {
        if v(l) != "Off" {
            t[k] = json!(v(l));
        }
    }
    let eq = json!({ "op": "eq", "on": v("Equalizer") != "Off", "g": style(v("Equalizer")) });
    (vol, vec![json!({ "op": "boost", "g": boost }), eq, fx(t)])
}

fn name(r: &[usize]) -> String {
    P.iter().zip(r).filter(|((_, vals), &k)| vals[k] != vals[0]).map(|((n, vals), &k)| format!("{n}={}", vals[k])).collect::<Vec<_>>().join(", ")
}

/// The largest step between two samples between two seconds.
fn step(x: &[[f32; 2]], from: f64, to: f64) -> f32 {
    x[(from * SR) as usize..(to * SR) as usize].windows(2).map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs())).fold(0f32, f32::max)
}

/// Over the low notes at a volume: `off` said from the start, `on` at 1 s, `off` again at 2 s — what's wrong around the
/// two switches, and the numbers.
fn switch(notes: &[[f32; 2]], vol: f64, off: &[Value], on: &[Value]) -> (Vec<String>, String) {
    let mut sw = Vec::new();
    for (t, l) in [(0., off), (1., on), (2., off)] {
        sw.extend(l.iter().map(|c| (t, c.clone())));
    }
    let (y, _) = render(notes, vol, &sw, 3.);
    let (on, offb) = (hf_burst(&y, 0.95, 1.15), hf_burst(&y, 1.95, 2.15));
    let held = hf_burst(&y, 1.3, 1.9).max(hf_burst(&y, 0.3, 0.9)).max(hf_burst(&y, 2.4, 2.95));
    let (s_on, s_off) = (step(&y, 0.99, 1.06), step(&y, 1.99, 2.06));
    let s_held = step(&y, 1.3, 1.9).max(step(&y, 0.3, 0.9)).max(step(&y, 2.4, 2.95));
    let mut bad = Vec::new();
    let broken = y.iter().filter(|s| !s[0].is_finite() || !s[1].is_finite()).count();
    if broken > 0 {
        bad.push(format!("{broken} broken samples (NaN or infinity) when its choices are turned on and off"));
    }
    for (what, b, s) in [("on", on, s_on), ("off", offb, s_off)] {
        if b > -75. && b > held + 10. {
            bad.push(format!("a click turning it {what}: {b:.0} dB above 4 kHz, {held:.0} dB held"));
        }
        if s > 1.5 * s_held + 0.003 {
            bad.push(format!("a jump turning it {what}: a step of {s:.4} between two samples, {s_held:.4} held"));
        }
    }
    (bad, format!("on {on:.0} dB, off {offb:.0} dB, held {held:.0} dB | steps on {s_on:.4} off {s_off:.4} held {s_held:.4}"))
}

/// One run: (its worst peak on the songs, what's wrong, its click numbers).
fn try_run(r: &[usize], songs: &[(String, Vec<[f32; 2]>)], notes: &[[f32; 2]]) -> (f32, Vec<String>, String) {
    let (vol, cmds) = said(r);
    let mut bad = Vec::new();
    let mut worst = 0f32;
    for (song, x) in songs {
        let at: Vec<(f64, Value)> = cmds.iter().map(|c| (0., c.clone())).collect();
        let (out, _) = render(x, vol, &at, x.len() as f64 / SR);
        let broken = out.iter().filter(|s| !s[0].is_finite() || !s[1].is_finite()).count();
        let pk = peak(&out);
        if broken > 0 {
            bad.push(format!("{broken} broken samples (NaN or infinity) on {song}"));
        }
        if pk > 1. {
            bad.push(format!("past full scale on {song}: peak {pk:.3}"));
        }
        worst = worst.max(pk);
    }
    let (b, clicks) = clicks_of(r, notes);
    bad.extend(b);
    (worst, bad, clicks)
}

/// A run's choices turned on at 1 s and off at 2 s over the low notes: off before and after — the equalizer and the
/// volume as the run has them all along.
fn clicks_of(r: &[usize], notes: &[[f32; 2]]) -> (Vec<String>, String) {
    let (vol, cmds) = said(r);
    let (_, off) = said(&P.iter().zip(r).map(|((n, _), &k)| if *n == "Volume" || *n == "Equalizer" { k } else { 0 }).collect::<Vec<_>>());
    if off == cmds {
        return (Vec::new(), "nothing to turn on and off but the equalizer".into());
    }
    switch(notes, vol, &off, &cmds)
}

/// A run that clicks cut down: each of its choices put back to Off (the first value) while it still clicks.
fn fewest(r: &[usize], notes: &[[f32; 2]]) -> Vec<usize> {
    let mut r = r.to_vec();
    for i in 0..r.len() {
        if r[i] != 0 {
            let mut t = r.clone();
            t[i] = 0;
            if !clicks_of(&t, notes).0.is_empty() {
                r = t;
            }
        }
    }
    r
}

/// The equalizer's own switches in a style, at full volume: turned on and off (its gains kept, as the app sends them),
/// and the style picked while it's on (from Flat, and back).
fn eq_alone(st: &str, notes: &[[f32; 2]]) -> Vec<(String, Vec<String>, String)> {
    let eq = |on: bool, g: [f64; 10]| vec![json!({ "op": "eq", "on": on, "g": g })];
    let mut out = Vec::new();
    let (b, n) = switch(notes, 1., &eq(false, style(st)), &eq(true, style(st)));
    out.push((format!("Equalizer {st}, turned on and off"), b, n));
    let (b, n) = switch(notes, 1., &eq(true, [0.; 10]), &eq(true, style(st)));
    out.push((format!("Equalizer on, {st} picked and Flat again"), b, n));
    out
}

#[test]
#[ignore] // (minutes, and real songs: run by name, as above)
fn every_pair_of_the_sound_tools() {
    let mut songs: Vec<(String, Vec<[f32; 2]>)> = std::env::var("NF_PAIR_SONGS")
        .unwrap_or_default()
        .split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let x = read_wav(p.trim());
            let (a, b) = ((6. * SR) as usize, (12. * SR) as usize); // (6 s of it, from its 6th: past a quiet start)
            let x = if x.len() >= b { x[a..b].to_vec() } else { x };
            (std::path::Path::new(p.trim()).file_stem().unwrap().to_string_lossy().to_string(), x)
        })
        .collect();
    if songs.is_empty() {
        songs.push(("the test sound".into(), test_sound(6.)));
    }
    let notes = low_notes(3.);
    let mut fails = Vec::new();
    // (each choice alone: its own numbers, what a pair's are read against)
    println!("each alone, on {} songs:", songs.len());
    for (i, (n, vals)) in P.iter().enumerate() {
        for k in 1..vals.len() {
            let mut r = vec![0; P.len()];
            r[i] = k;
            let (pk, bad, clicks) = try_run(&r, &songs, &notes);
            println!("   {n}={}: peak {pk:.3} | {clicks}{}", vals[k], if bad.is_empty() { String::new() } else { format!(" | {}", bad.join("; ")) });
            fails.extend(bad.into_iter().map(|b| format!("{n}={} alone: {b}", vals[k])));
        }
    }
    for st in P.iter().find(|(n, _)| *n == "Equalizer").map_or(&[][..], |p| p.1).iter().skip(1) {
        for (what, bad, clicks) in eq_alone(st, &notes) {
            println!("   {what}: {clicks}{}", if bad.is_empty() { String::new() } else { format!(" | {}", bad.join("; ")) });
            fails.extend(bad.into_iter().map(|b| format!("{what}: {b}")));
        }
    }
    let runs = pairwise(P);
    println!("{} runs, every pair of {} choices:", runs.len(), P.len());
    let mut most = 0f32;
    for (k, r) in runs.iter().enumerate() {
        let (pk, bad, clicks) = try_run(r, &songs, &notes);
        most = most.max(pk);
        println!("   run {}: {} | peak {pk:.3} | {clicks}{}", k + 1, name(r), if bad.is_empty() { String::new() } else { format!(" | {}", bad.join("; ")) });
        fails.extend(bad.into_iter().map(|b| format!("run {} ({}): {b}", k + 1, name(r))));
        if !clicks_of(r, &notes).0.is_empty() {
            let f = fewest(r, &notes);
            let (b, n) = clicks_of(&f, &notes);
            println!("      fewest that still click: {} | {n} | {}", name(&f), b.join("; "));
        }
    }
    println!("the highest peak of any run: {most:.3}");
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}
