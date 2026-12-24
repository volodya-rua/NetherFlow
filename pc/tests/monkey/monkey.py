#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The click monkey: the app given a long random run of what a person's hands do — presses anywhere in the window, the
# wheel, keys (Escape, Tab, the arrows, Enter, Space, letters), words typed into Search, now and then a screen opened by
# its name — the same run again from its seed, at two window sizes. It catches the app falling over (its exit code, a
# panic in what it says), stopping answering (it doesn't close when told, or its presses stop coming through for
# seconds), lines in its log that say something went wrong, and memory that keeps growing (the process's own reading,
# every half second). What fails is cut down to the fewest steps that still fail the same way.
#
# Off screen and muted, a throwaway profile a run, the stand-in for the internet (tests/standin.py): nothing real is
# asked for, and the real mouse and keyboard are never touched. F (full screen) is never pressed, the window's own
# Close never clicked, nothing dragged from its header or edges — and an off-screen app keeps its window where it is by
# itself (main.rs, screen.rs).
#
#   python tests/monkey/monkey.py [--seeds 1,2,3] [--sizes 1280x800,900x560] [--steps 250] [--jobs 2] [--out DIR]
#   python tests/monkey/monkey.py --replay "click:10:10,key:Escape" --size 900x560    (one run, as it is)
#
# Build first: cargo build --release --offline
import argparse, ctypes, json, os, random, re, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

PC = Path(__file__).resolve().parents[2]
EXE = PC / "target" / "release" / ("netherflow.exe" if os.name == "nt" else "netherflow")
# (no F: full screen)
KEYS = ["Escape"] * 4 + ["Tab"] * 3 + ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"] * 2 + ["Enter"] * 3 + ["Space"] * 2 + list("ABCDEGHIJKLMNOPQRSTUVWXYZ") + ["Backspace", "Slash", "OpenBracket", "CloseBracket", "PageDown", "Home", "Delete"]
WORDS = ["crystal", "night drive", "paper moons", "harbour lights", "nointernet", "robotcheck", "cristal cleer", "नया गीत", "🌙✨ ★", "x", "  ", "Crystal Clear (Remix)",
         "https://open.spotify.com/playlist/roadsongs0000000000000", "a very long search that goes on and on " * 4, "أغنية"]
NAMES = ["search", "library", "explore", "podcasts", "audiobooks", "concerts", "stats", "settings", "moods", "queue", "eq", "cast", "together", "syncpanel", "about", "importpage", "saved", "liked", "home", "stage", "next", "like"]
# (not "failed <song> | why", nor the engine's "err" for a stream that wouldn't open: the stand-in fails some songs on
# purpose — gone, behind a robot check, no internet, an Audius stream that breaks — and the app saying so is right)
SAYS_WRONG = re.compile(r"^(.*panicked|.*\berror\b)", re.I)


def script(seed, size, n):
    rnd = random.Random("%s-%s" % (seed, size))
    w, h = (int(v) for v in size.split("x"))
    out = []
    while len(out) < n:
        r = rnd.random()
        if r < 0.45:
            x, y = rnd.randrange(w), rnd.randrange(h)
            if not (x >= w - 46 and y < 36):  # (the window's own Close: it would only end the run)
                out.append("click:%d:%d" % (x, y))
        elif r < 0.53:
            out.append("hover:%d:%d" % (rnd.randrange(w), rnd.randrange(h)))
        elif r < 0.63:
            out.append("wheel:%d" % (rnd.choice([-1, 1]) * rnd.choice([40, 120, 400, 1500])))
        elif r < 0.83:
            out.append("key:" + rnd.choice(KEYS))
        elif r < 0.90:
            out += ["search", "type:" + rnd.choice(WORDS)]
        elif r < 0.94:  # (a drag, clear of the window's header and edges)
            out.append("drag:%d:%d:%d:%d" % (rnd.randrange(20, w - 20), rnd.randrange(70, h - 20), rnd.randrange(20, w - 20), rnd.randrange(70, h - 20)))
        else:
            out.append(rnd.choice(NAMES))
    return out[:n]


class Mem(ctypes.Structure):
    _fields_ = [("cb", ctypes.c_ulong), ("faults", ctypes.c_ulong)] + [(k, ctypes.c_size_t) for k in ("peak_ws", "ws", "a", "b", "c", "d", "pagefile", "peak_pagefile", "private")]


def memory(p):
    """The process's working set and private bytes, in MB (Windows' own reading)."""
    if os.name != "nt":
        return None
    m = Mem()
    m.cb = ctypes.sizeof(m)
    f = ctypes.windll.kernel32.K32GetProcessMemoryInfo
    f.argtypes = [ctypes.c_void_p, ctypes.POINTER(Mem), ctypes.c_ulong]
    return (m.ws / 2**20, m.private / 2**20) if f(int(p._handle), ctypes.byref(m), m.cb) else None


def run(steps, size, net, log):
    """One run: what happened, measured."""
    at = 1 + 0.4 * len(steps)
    quit_ = at + 2.5
    prof = tempfile.mkdtemp(prefix="nf-monkey-")
    if log.exists():
        log.unlink()
    cmd = [str(EXE), "--offscreen", "--mute", "--demo", "--size", size, "--profile", prof, "--log", str(log), "--do", ",".join(steps), "--quit", "%.1f" % quit_]
    if net:
        cmd += ["--net", net]
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    err = []
    threading.Thread(target=lambda: err.append(p.stderr.read().decode("utf-8", "replace")), daemon=True).start()
    t0, mem, came, pos, hung = time.time(), [], [], 0, False
    while p.poll() is None:
        now = time.time() - t0
        if now > quit_ + 30:
            hung = True
            p.kill()
            break
        m = memory(p)
        if m:
            mem.append((now, *m))
        if log.exists():
            with open(log, "rb") as f:
                f.seek(pos)
                chunk = f.read()
            cut = chunk.rfind(b"\n") + 1
            pos += cut
            came += [now] * sum(1 for line in chunk[:cut].split(b"\n") if line.startswith(b"do "))
        time.sleep(0.1)
    p.wait()
    time.sleep(0.2)
    shutil.rmtree(prof, ignore_errors=True)
    text = log.read_text("utf-8", "replace") if log.exists() else ""
    done = [line for line in text.splitlines() if line.startswith("do ")]
    first, k = {}, 0  # (each wrong line's first time: after how many steps)
    for line in text.splitlines():
        k += line.startswith("do ")
        if SAYS_WRONG.match(line):
            first.setdefault(line[:40], k)
    gaps = [(came[i + 1] - came[i], i) for i in range(len(came) - 1)]
    stall = max(gaps, default=(0, -1))
    errs = sorted({line for line in text.splitlines() if SAYS_WRONG.match(line)})
    mem = [m for m in mem if m[0] <= at + 0.5]  # (not while it closes)
    return {"code": "hung" if hung else p.returncode, "err": "".join(err), "done": len(done), "of": len(steps), "stall": stall, "errs": errs, "first": first, "mem": mem, "secs": time.time() - t0}


def verdict(r):
    """What's wrong in a run, as kinds a cut-down run must show again."""
    bad = []
    if r["code"] == "hung":
        bad.append(("hang", "stopped answering: never closed when told (after step %d of %d)" % (r["done"], r["of"])))
    elif r["code"] != 0:
        bad.append(("crash", "fell over: exit %s after step %d of %d" % (r["code"], r["done"], r["of"])))
    if "panicked" in r["err"]:
        bad.append(("panic", "panicked: " + r["err"].strip().splitlines()[0][:300]))
    if r["stall"][0] >= 2.5:
        bad.append(("stall", "presses stopped coming through for %.1f s after step %d" % (r["stall"][0], r["stall"][1] + 1)))
    for e in r["errs"]:
        bad.append(("log:" + e[:40], "its log says: " + e[:200]))
    return bad


def growth(mem):
    """Private bytes: at 10 s, the most, at the end, and how fast it grew over the last half (MB a minute)."""
    pts = [(t, pv) for t, ws, pv in mem if t >= 10]
    if len(pts) < 10:
        return None
    half = [p for p in pts if p[0] >= pts[-1][0] / 2]
    n = len(half)
    mt, mv = sum(p[0] for p in half) / n, sum(p[1] for p in half) / n
    slope = sum((t - mt) * (v - mv) for t, v in half) / max(1e-9, sum((t - mt) ** 2 for t, _ in half)) * 60
    return pts[0][1], max(p[1] for p in pts), pts[-1][1], slope


def cut(steps, size, net, kind, log, budget=600):
    """The fewest steps that still fail the same way: first what came after the failure dropped, then pieces taken out
    while it still fails — for ten minutes at most (what's left by then, if it's not the fewest)."""
    end = time.time() + budget

    def fails(s):
        return time.time() < end and any(k == kind for k, _ in verdict(run(s, size, net, log)))
    r = run(steps, size, net, log)
    upto = r["stall"][1] + 2 if kind == "stall" else r["first"].get(kind[4:], -1) + 1 if kind.startswith("log:") else r["done"] + 1
    if 0 < upto < len(steps) and fails(steps[:upto]):
        steps = steps[:upto]
    k = 2
    while len(steps) >= 2:
        size_ = max(1, len(steps) // k)
        for i in range(0, len(steps), size_):
            trial = steps[:i] + steps[i + size_:]
            if trial and fails(trial):
                steps, k = trial, max(k - 1, 2)
                break
        else:
            if size_ == 1:
                break
            k = min(len(steps), k * 2)
    return steps


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # (a song's name in any script, on any console)
    ap = argparse.ArgumentParser()
    ap.add_argument("--seeds", default="1,2,3")
    ap.add_argument("--sizes", default="1280x800,900x560")
    ap.add_argument("--steps", type=int, default=250)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--out", default=str(Path(tempfile.gettempdir()) / "netherflow-monkey"))
    ap.add_argument("--replay", default="")
    ap.add_argument("--size", default="1280x800")
    ap.add_argument("--no-cut", action="store_true")
    o = ap.parse_args()
    out = Path(o.out)
    out.mkdir(parents=True, exist_ok=True)
    port = out / "standin.port"
    if port.exists():
        port.unlink()
    standin = subprocess.Popen([sys.executable, str(PC / "tests" / "standin.py"), str(port), ""])
    for _ in range(100):
        if port.exists() and port.read_text().strip():
            break
        time.sleep(0.1)
    net = "http://127.0.0.1:" + port.read_text().strip()
    if o.replay:
        r = run(o.replay.split(","), o.size, net, out / "replay.log")
        standin.terminate()
        print(json.dumps({k: v for k, v in r.items() if k != "mem"}, ensure_ascii=False, indent=1))
        print("verdict:", verdict(r) or "nothing wrong", "| memory (MB at 10 s, most, end, MB/min):", growth(r["mem"]))
        return 1 if verdict(r) else 0
    jobs = [(int(s), z) for s in o.seeds.split(",") for z in o.sizes.split(",")]
    results = {}

    def one(job):
        seed, size = job
        steps = script(seed, size, o.steps)
        results[job] = (steps, run(steps, size, net, out / ("seed%d-%s.log" % job)))

    t0 = time.time()
    threads = []
    for job in jobs:
        while sum(t.is_alive() for t in threads) >= o.jobs:
            time.sleep(0.2)
        threads.append(threading.Thread(target=one, args=(job,)))
        threads[-1].start()
    for t in threads:
        t.join()
    lines = ["click monkey: %d runs (seeds %s at %s), %d steps each, %.1f minutes of runs, in %s" % (len(jobs), o.seeds, o.sizes, o.steps, sum(r["secs"] for _, r in results.values()) / 60, out)]
    failed = []
    for job in jobs:
        steps, r = results[job]
        g = growth(r["mem"])
        lines.append("seed %d at %s: exit %s, %d of %d steps done, longest gap %.1f s, %d log lines saying wrong, private MB %s" % (
            job[0], job[1], r["code"], r["done"], r["of"], r["stall"][0], len(r["errs"]), "at 10 s %.0f, most %.0f, end %.0f, last half %+.1f a minute" % g if g else "-"))
        lines.append("   private MB each half minute: " + " ".join("%.0f" % next(pv for t, _, pv in r["mem"] if t >= m) for m in range(30, int(r["mem"][-1][0]) + 1, 30)) if r["mem"] else "   -")
        for kind, what in verdict(r):
            lines.append("   " + what)
            if kind not in [f[2] for f in failed]:
                failed.append((job, steps, kind, what))
    for job, steps, kind, what in failed:
        if o.no_cut:
            continue
        lines.append("cutting down (%s, seed %d at %s): %s" % (kind, job[0], job[1], what))
        print(lines[-1], flush=True)
        small = cut(steps, job[1], net, kind, out / "cut.log")
        lines.append("   still fails with %d steps: %s" % (len(small), ",".join(small)))
    standin.terminate()
    lines.append("done in %.1f minutes" % ((time.time() - t0) / 60))
    (out / "report.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
