#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The layout sweep: every screen the app has, at seven window sizes from the smallest it allows, a picture of each — and
# what's broken in them measured from the app's own account of the frame the picture is taken in (NETHERFLOW_LAYOUT:
# src/layout.rs): controls off the window or over each other, words cut short or run into other words, words too small
# or too faint to read, a screen far emptier at one size than at the others, words a screen must show missing. Every run
# is off screen and muted, with a throwaway profile and the stand-in for the internet (tests/standin.py): nothing real is
# asked for, and the real mouse and keyboard are never touched.
#
#   python tests/monkey/sweep.py [--out DIR] [--sizes 900x560,1280x800] [--only player,queue] [--jobs 3] [--top 12]
#
# It writes DIR/<screen>-<W>x<H>.png and .log, DIR/report.txt, and ends with the pictures that measure worst: look at
# those. Build first: cargo build --release --offline
import argparse, concurrent.futures, os, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

PC = Path(__file__).resolve().parents[2]
EXE = Path(os.environ.get("EXE") or PC / "target" / "release" / ("netherflow.exe" if os.name == "nt" else "netherflow"))  # (or another copy: EXE=…)
SIZES = ["960x600", "1024x640", "1280x800", "1366x768", "1600x900", "1920x1080", "2560x1440"]
LOOK3 = "look,look,look"
# name: (the presses that open it, the internet it needs, its flags, words it must show). In the presses, {click:Words}
# and {hover:Words} are the place showing those words, {more} the bar's song options, {mid} the window's upper middle and
# {low} its lower middle (over a page's list) —
# each found by a first run up to there (its own account of where things are), at that size.
SCREENS = {
    "player": ("stage,look", False, (), "Crystal clear"),
    "player-long-mood": ("set:Mood=Midnight Drive,stage,look", False, (), ""),
    "home": ("home,look", False, (), ""),
    "library": ("library,look", False, (), "Your library"),
    "playlist": ("newlist:Road songs,addall:0,look", False, (), "Road songs"),
    "liked": ("like,next,like,next,like,liked,look", False, (), "Liked songs"),
    "search": ("search,type:crystal," + LOOK3 + ",look,look", True, (), "Crystal Clear"),
    "search-offline": ("search,type:crystal,look,look", False, (), "offline"),
    "artist": ("search,type:crystal," + LOOK3 + ",look,artist:0," + LOOK3, True, (), ""),
    "album": ("search,type:crystal," + LOOK3 + ",look,album:0," + LOOK3, True, (), ""),
    "explore": ("explore," + LOOK3 + ",look", True, (), "Explore"),
    "explore-list": ("explore," + LOOK3 + ",xchart:0," + LOOK3, True, (), ""),
    "podcasts": ("podcasts," + LOOK3, True, (), "Podcasts"),
    "show": ("podcasts,look,showfind:made-up,look,look,showfound:0," + LOOK3, True, (), ""),
    "audiobooks": ("audiobooks," + LOOK3, True, (), ""),
    "concerts": ("concerts," + LOOK3, True, (), ""),
    "stats": ("statslisten:60,next,statslisten:45,next,statslisten:30,stats,look,look", False, (), "Your stats"),
    "settings": ("settings,look", False, (), "Settings"),
    "settings-advanced": ("settings,set:Settings=Advanced,look", False, (), "Settings"),
    "settings-advanced-end": ("settings,set:Settings=Advanced,look,{hover:Settings},wheel:-12000,look,look", False, (), ""),
    "moods": ("moods,look", False, (), "Ember"),
    "moods-end": ("moods,look,{mid},wheel:-4000,look,look", False, (), ""),
    "queue": ("queue,look", False, (), "Now playing"),
    "lyrics": ("find:crystal," + LOOK3 + ",result:0," + LOOK3 + "," + LOOK3, True, (), ""),
    "sing": ("find:crystal," + LOOK3 + ",result:0," + LOOK3 + ",sing," + LOOK3, True, (), "Done"),
    "visualiser": ("set:Show=Visualiser,stage,look,look", False, (), ""),
    "song-menu": ("stage,look,{more},look", False, (), ""),
    "song-menu-lists": ("newlist:Road songs,back,back,stage,look,{more},look,{click:Add to playlist},look", False, (), "Road songs"),
    "play-on": ("cast,look,look", False, (), ""),
    "together": ("together,look,look", True, (), ""),
    "equalizer": ("eq,look", False, (), ""),
    "sync": ("syncpanel,look", False, (), ""),
    "about": ("about,look,look", False, (), ""),
    "story": ("pause,story,look,look,look", False, (), ""),
    "import": ("importpage,look", False, (), ""),
    "downloads": ("saved,look", False, (), ""),
    "smart": ("like,smart:liked,look", False, (), ""),
    "name-box": ("library,look,{low},wheel:-500,look,{click:New playlist},look", False, (), "New playlist"),
    "share-sheet": ("newlist:Road songs,addall:0,share," + LOOK3 + "," + LOOK3, True, (), ""),
    "agreement": ("look,look", False, ("--agreement",), ""),
    "voice": ("voice,look", False, (), ""),
    "blend": ("blend,look", False, (), ""),
}


def box(s):
    return tuple(float(v) for v in s.split())


def cap(a, b):
    return (max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3]))


def area(b):
    return max(0., b[2] - b[0]) * max(0., b[3] - b[1])


def inside(a, b, slack=1.):
    return a[0] >= b[0] - slack and a[1] >= b[1] - slack and a[2] <= b[2] + slack and a[3] <= b[3] + slack


def frame(log):
    """The frame's account (src/layout.rs): its words, its places to press, its solid panels."""
    texts, presses, solids = [], [], []
    for line in open(log, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        if line.startswith("layout text "):
            n, b, c, a, size, rows, words = line[12:].split(" | ", 6)
            texts.append({"n": int(n), "b": box(b), "c": box(c), "a": float(a), "size": float(size), "rows": int(rows), "words": words})
        elif line.startswith("layout press "):
            r, i, order = line[13:].split(" | ")
            presses.append({"r": box(r), "i": box(i), "order": order})
        elif line.startswith("layout solid "):
            n, b, c = line[13:].split(" | ")
            solids.append({"n": int(n), "b": cap(box(b), box(c))})
    return texts, presses, solids


def where(steps, size, out, net, flags):
    """{click:…}, {hover:…}, {more}, {mid} in the presses: found, at this size."""
    w, h = (float(v) for v in size.split("x"))
    steps = steps.replace("{mid}", "hover:%d:%d" % (w / 2, max(150, h * 0.375))).replace("{low}", "hover:%d:%d" % (w / 2, h * 0.7))
    while "{" in steps:
        head, rest = steps.split("{", 1)
        token, tail = rest.split("}", 1)
        probe = out.with_name(out.stem + "-probe")
        code, _ = run(head.rstrip(",") + ",look", size, probe.with_suffix(".png"), probe.with_suffix(".log"), net, flags)
        texts, presses, _ = frame(probe.with_suffix(".log"))
        at = None
        if token == "more":
            # (the bar's ⋯: the rightmost of its round buttons left of the lyrics' − and +)
            minus = [t for t in texts if t["words"] == "−" and t["b"][1] > h * 0.6]
            # (the play button's press is as tall as it is wide: the artist's name under the song's can be as wide)
            play = max((p for p in presses if 90 <= p["r"][2] - p["r"][0] <= 110 and 90 <= p["r"][3] - p["r"][1] <= 110 and p["r"][1] > h * 0.6), key=lambda p: p["r"][1], default=None)
            if minus and play:
                cy = (play["r"][1] + play["r"][3]) / 2
                round_ = [p for p in presses if abs(p["r"][2] - p["r"][0] - 36) < 1 and abs((p["r"][1] + p["r"][3]) / 2 - cy) < 12 and p["r"][2] < minus[0]["b"][0]]
                if round_:
                    r = max(round_, key=lambda p: p["r"][0])["r"]
                    at = ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
        else:
            kind, words = token.split(":", 1)
            for t in texts:
                if t["words"].lower() == words.lower() and t["a"] > 0.1:
                    c = ((t["b"][0] + t["b"][2]) / 2, (t["b"][1] + t["b"][3]) / 2)
                    # (a press on the smallest place to press that holds them: its part in sight)
                    holds = [p for p in presses if p["r"][0] <= c[0] <= p["r"][2] and p["r"][1] <= c[1] <= p["r"][3] and area(cap(p["i"], (0, 0, w, h))) > 0 and p["r"][3] - p["r"][1] < h * 0.9]
                    if holds and kind == "click":
                        i = cap(min(holds, key=lambda p: area(p["r"]))["i"], (0, 0, w, h))
                        c = ((i[0] + i[2]) / 2, (i[1] + i[3]) / 2)
                    if 0 < c[0] < w and 0 < c[1] < h:
                        at = (c[0], c[1] if kind == "click" else c[1])
                        break
        if at is None:
            return None, "couldn't find {%s} (probe exit %s)" % (token, code)
        steps = head + "%s:%d:%d" % ("hover" if token.startswith("hover") else "click", at[0], at[1]) + tail
    return steps, ""


def run(steps, size, png, log, net, flags):
    n = len(steps.split(","))
    at = 1 + 0.4 * n + 0.8
    for f in (png, log):
        if f.exists():
            f.unlink()
    prof = tempfile.mkdtemp(prefix="nf-sweep-")
    cmd = [str(EXE), "--offscreen", "--mute", "--demo", "--size", size, "--profile", prof, "--log", str(log), "--do", steps, "--shot", str(png), "--at", "%.1f" % at, "--quit", "%.1f" % (at + 4), *flags]
    if net:
        cmd += ["--net", net]
    try:
        r = subprocess.run(cmd, env=dict(os.environ, NETHERFLOW_LAYOUT="1"), timeout=at + 45, capture_output=True, text=True, errors="replace")
        code, err = r.returncode, r.stderr
    except subprocess.TimeoutExpired:
        code, err = "timeout", ""
    shutil.rmtree(prof, ignore_errors=True)
    return code, err


def measure(log, size, must):
    """What's wrong in one picture: (weight, what) each."""
    w, h = (float(v) for v in size.split("x"))
    win = (0., 0., w, h)
    texts, presses, solids = frame(log)
    out = []

    def seen(t):
        return cap(cap(t["b"], t["c"]), win)

    def hidden(t):
        v = seen(t)
        return any(s["n"] > t["n"] and area(cap(v, s["b"])) >= 0.8 * area(v) for s in solids)

    shown = [t for t in texts if area(seen(t)) > 0 and t["a"] >= 0.1 and not hidden(t)]
    for t in shown:
        b, c, words = t["b"], t["c"], t["words"][:40]
        if b[2] > w + 1.5 or b[0] < -1.5:
            out.append((5, "words off the window's side: %r at x %.0f-%.0f" % (words, b[0], b[2])))
        elif b[2] > c[2] + 1.5 or b[0] < c[0] - 1.5:
            out.append((3, "words cut short at x %.0f: %r (x %.0f-%.0f)" % (c[2] if b[2] > c[2] + 1.5 else c[0], words, b[0], b[2])))
        if t["rows"] == 1 and c[3] >= h - 1 and b[1] < h - 2 and b[3] > h + 1.5:  # (a paragraph on a page that scrolls: as it should be)
            out.append((3, "words cut by the window's foot: %r at y %.0f-%.0f" % (words, b[1], b[3])))
        if t["size"] < 7 and words not in ("10",):
            out.append((1, "words too small (%.1f px): %r" % (t["size"], words)))
        if t["a"] < 0.2:
            out.append((1, "words too faint (%.0f %%): %r" % (t["a"] * 100, words)))
    for i, a in enumerate(shown):
        for b in shown[i + 1:]:
            va, vb = seen(a), seen(b)
            x = cap(va, vb)
            if x[2] - x[0] > 3 and x[3] - x[1] > 3 and area(x) > 0.2 * min(area(va), area(vb)):
                if a["words"] == b["words"] and area(x) > 0.6 * max(area(va), area(vb)):
                    continue  # (the same words twice over: a glow, a shadow)
                if any(min(a["n"], b["n"]) < s["n"] < max(a["n"], b["n"]) and area(cap(x, s["b"])) >= 0.8 * area(x) for s in solids):
                    continue  # (a panel between them: the one under it is out of sight there)
                out.append((4, "words over words: %r and %r at %.0f,%.0f" % (a["words"][:30], b["words"][:30], x[0], x[1])))
    # places to press: the window's own (its header to drag, its edges to size it by) and sheets over everything left out
    own = lambda p: p["r"] == (0., 0., w, 58.) or (min(p["r"][2] - p["r"][0], p["r"][3] - p["r"][1]) <= 12 and (p["r"][0] <= 0 or p["r"][1] <= 0 or p["r"][2] >= w or p["r"][3] >= h))
    big = lambda p: area(p["r"]) >= 0.15 * w * h
    # (under a panel's own place to press, made after it — a sheet's, the whole window behind it, among them: out of
    # reach, and out of sight)
    live = [p for i, p in enumerate(presses) if area(cap(p["i"], win)) > 0 and not own(p) and area(p["r"]) < 0.9 * w * h and not any(big(q) and not own(q) and inside(p["i"], q["i"]) for q in presses[i + 1:])]
    panels = [s["b"] for s in solids if 20000 <= area(s["b"]) < 0.9 * w * h] + [p["i"] for p in live if big(p)]  # (not a button's disc, a cover)
    for p in live:
        r = p["r"]
        if r[2] > w + 2 or r[0] < -2:
            out.append((5, "a control off the window's side: x %.0f-%.0f, y %.0f-%.0f" % r))
    for i, a in enumerate(live):
        for b in live[i + 1:]:
            ia, ib = cap(a["i"], win), cap(b["i"], win)
            x = cap(ia, ib)
            # (one in a panel over the other — a menu over the page, a sheet — is by design; a row's own buttons inside it too)
            if sum(any(inside(r, q, 2) for q in panels) for r in (ia, ib)) == 1 or big(a) or big(b):
                continue
            if x[2] - x[0] > 4 and x[3] - x[1] > 4 and not inside(ia, ib) and not inside(ib, ia):
                out.append((3, "controls over each other: %.0f,%.0f-%.0f,%.0f and %.0f,%.0f-%.0f,%.0f" % (ia + ib)))
    if must and not any(must.lower() in t["words"].lower() for t in shown):
        out.append((4, "%r isn't shown" % must))
    return out, len(shown), max((seen(t)[3] for t in shown), default=0.) / h


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # (a song's name in any script, on any console)
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(Path(tempfile.gettempdir()) / "netherflow-sweep"))
    ap.add_argument("--sizes", default=",".join(SIZES))
    ap.add_argument("--only", default="")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--top", type=int, default=12)
    o = ap.parse_args()
    out = Path(o.out)
    out.mkdir(parents=True, exist_ok=True)
    names = [n for n in SCREENS if not o.only or n in o.only.split(",")]
    sizes = o.sizes.split(",")
    # the stand-in for the internet: started here, gone two minutes after its last request
    port = out / "standin.port"
    if port.exists():
        port.unlink()
    standin = subprocess.Popen([sys.executable, str(PC / "tests" / "standin.py"), str(port), str(out / "net.log")])
    for _ in range(100):
        if port.exists() and port.read_text().strip():
            break
        time.sleep(0.1)
    net = "http://127.0.0.1:" + port.read_text().strip()

    def one(job):
        name, size = job
        steps, wants_net, flags, must = SCREENS[name]
        base = out / ("%s-%s" % (name, size))
        steps, why = where(steps, size, base, net if wants_net else None, flags)
        if steps is None:
            return name, size, [(10, why)], 0, "-", 0.
        code, err = run(steps, size, base.with_suffix(".png"), base.with_suffix(".log"), net if wants_net else None, flags)
        bad = []
        if code != 0:
            bad.append((10, "the app %s (exit %s) %s" % ("stopped answering" if code == "timeout" else "fell over", code, err.strip()[-300:])))
        if "panicked" in err:
            bad.append((10, "a panic: " + err.strip()[-300:]))
        if not base.with_suffix(".png").exists():
            bad.append((10, "no picture taken"))
        elif base.with_suffix(".png").stat().st_size < 30000:
            bad.append((10, "a blank picture (%d bytes)" % base.with_suffix(".png").stat().st_size))  # (the smallest real one: 100 kB)
        found, count, low = measure(base.with_suffix(".log"), size, must) if base.with_suffix(".log").exists() else ([], 0, 0.)
        return name, size, bad + found, count, steps, low

    t0 = time.time()
    with concurrent.futures.ThreadPoolExecutor(o.jobs) as pool:
        done = list(pool.map(one, [(n, s) for n in names for s in sizes]))
    standin.terminate()
    # a screen far emptier at one size than at its others: something that should be there isn't
    for name in names:
        counts = [d[3] for d in done if d[0] == name]
        med = statistics.median(counts) if counts else 0
        for d in done:
            if d[0] == name and d[3] < 0.5 * med and d[3] < med - 4 and d[5] < 0.6:  # (fewer, but down to the foot: a smaller window's share)
                d[2].append((4, "far emptier than at other sizes: %d pieces of words, %d at most sizes" % (d[3], med)))
    lines = ["layout sweep: %d screens x %d sizes = %d pictures in %.0f s, in %s" % (len(names), len(sizes), len(done), time.time() - t0, out)]
    for name, size, bad, count, steps, _ in done:
        score = sum(b[0] for b in bad)
        lines.append("%-24s %-10s score %3d  words %3d  %s" % (name, size, score, count, "ok" if not bad else ""))
        seen = set()
        for weight, what in sorted(bad, key=lambda b: -b[0]):
            if what not in seen and len(seen) < 12:
                seen.add(what)
                lines.append("      %s" % what)
    worst = sorted((d for d in done if d[2]), key=lambda d: -sum(b[0] for b in d[2]))[: o.top]
    lines.append("the pictures that measure worst (look at these):")
    for name, size, bad, *_ in worst:
        lines.append("  %3d  %s" % (sum(b[0] for b in bad), out / ("%s-%s.png" % (name, size))))
    (out / "report.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 1 if any(b[0] >= 10 for d in done for b in d[2]) else 0


if __name__ == "__main__":
    sys.exit(main())
