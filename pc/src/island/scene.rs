// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Island background's Background (the user's word, 15 Dec: "for the island add so that i can also choose the
// backgrounds too"): one of the app's backgrounds, moving, under the island — drawn on a thread of its own with the
// screen's graphics card (the app's window may be put away, and eframe then draws nothing), a frame asked for at each of
// the island's, the newest handed over as it's made: the island's frames never wait for one.
use crate::gfx::{Globals, Small};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

type Frame = (u32, u32, Vec<u8>);
static OUT: Mutex<Option<Frame>> = Mutex::new(None);
static ASKS: Mutex<Option<mpsc::Sender<(usize, Globals)>>> = Mutex::new(None);
type Clock = (Instant, f32, f32, Option<(usize, [[f32; 4]; 5], u32, u32)>); // (last asked when, its time, its pace, what for)
static CLOCK: Mutex<Option<Clock>> = Mutex::new(None);

/// Its clock come to a stop: no frame of the island asked for by it.
pub(super) fn stopped() -> bool {
    CLOCK.lock().unwrap().is_some_and(|c| c.2 == 0.)
}

/// The newest frame drawn: its width, its height, its pixels as the island's bitmaps have them (blue first, opaque).
pub(super) fn take() -> Option<Frame> {
    OUT.lock().unwrap().take()
}

/// Scene `k`'s next frame asked for, w × h, in the mood's colours and its look's numbers `pal` (c0, c1, c2, f, ink), the
/// quality's detail `q` (octaves, effects, calm), on its own clock. Its thread begun when there's none: it ends after
/// 20 s unasked (the island hidden a while, another ground), its program and pictures let go. `stop`: a pause stops it
/// (paused.rs) — its clock eased to a stop, then no frame asked for, the last one left there.
pub(super) fn ask(k: usize, pal: [[f32; 4]; 5], q: [f32; 3], stop: bool, w: u32, h: u32, ppp: f32) {
    let time = {
        let (mut c, now, what) = (CLOCK.lock().unwrap(), Instant::now(), Some((k, pal, w, h)));
        let (at, t, pace, was) = c.unwrap_or((now, 40., 1., None));
        let dt = now.duration_since(at).as_secs_f32().min(0.1);
        let pace = crate::paused::ease(pace, stop, dt);
        *c = Some((now, t + dt * pace, pace, what));
        if pace == 0. && was == what {
            return;
        }
        t + dt * pace
    };
    let res = [w.max(1) as f32, h.max(1) as f32];
    let g = Globals { res, bres: res, c0: pal[0], c1: pal[1], c2: pal[2], f: pal[3], ink: pal[4], time, oct: q[0], qf: q[1], calm: q[2], dither: 0.006, gy: -0.36, ppp, ..Default::default() };
    let mut s = ASKS.lock().unwrap();
    let Err(mpsc::SendError(a)) = s.as_ref().map_or(Err(mpsc::SendError((k, g))), |tx| tx.send((k, g))) else { return };
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(a);
    *s = Some(tx);
    let _ = std::thread::Builder::new().name("island scene".into()).spawn(move || draw(rx));
}

fn draw(rx: mpsc::Receiver<(usize, Globals)>) {
    let Some(rs) = crate::story::GPU.get() else { return };
    let mut small: Option<(usize, Small)> = None;
    while let Ok(mut a) = rx.recv_timeout(Duration::from_secs(20)) {
        while let Ok(b) = rx.try_recv() {
            a = b; // (only the newest)
        }
        if small.as_ref().is_none_or(|s| s.0 != a.0) {
            small = Small::new(&rs.device, &rs.queue, a.0).map(|s| (a.0, s));
        }
        let Some((_, s)) = small.as_mut() else { continue };
        if let Some(mut px) = s.draw(&rs.device, &rs.queue, a.1) {
            for p in px.chunks_exact_mut(4) {
                p.swap(0, 2);
                p[3] = 255;
            }
            *OUT.lock().unwrap() = Some((a.1.res[0] as u32, a.1.res[1] as u32, px));
        }
    }
}
