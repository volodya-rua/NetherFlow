#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Every button, one by one: each screen the layout sweep knows (sweep.py's SCREENS), and every panel, page, list and box a
# press opens from there, as deep as they go — each control read from the app's own account of the frame (NETHERFLOW_LAYOUT:
# src/layout.rs) and pressed once, alone, from the same starting point: a fresh app, off screen and muted, a throwaway
# profile, the stand-in for the internet (tests/standin.py). A slider is pressed at its start, middle and end; a list (five
# or more controls the same size in a row or a column) at its first, middle and last. A page or panel that scrolls is
# scrolled a page at a time, and what comes into sight is pressed too.
#
# After each press: the app didn't fall over or stop answering, its log has no new error line, and the press did
# something — the log's state lines or events, the frame's words and controls, or its picture outside what moves by
# itself (two runs of the starting point, compared, say what that is). A press that did nothing is listed as a possible
# dead button, with its picture (a ring where it was pressed). The real mouse and keyboard are never touched.
#
#   python tests/monkey/every.py [--exe EXE] [--sizes 1280x800,960x600] [--only player,settings] [--jobs 8]
#                                [--pre "set:Lyrics overlay=On"] [--depth 3] [--minutes 20] [--out DIR]
#   python tests/monkey/every.py --wsl <distro> --exe /path/in/wsl/netherflow ...   (the Linux build, headless in WSL:
#                                every-wsl.sh starts it on a compositor of its own that nothing shows — nullwl.py)
#   python tests/monkey/every.py --recheck DIR/problems.json [--exe ...]   (each problem again, alone, one at a time)
#
# It writes DIR/report.txt and DIR/problems.json; pictures of the problems in DIR/pics.
import argparse, collections, concurrent.futures as cf, heapq, json, os, re, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import sweep  # (its screens, its reading of a frame's account, its finding of {click:Words})

PC = HERE.parents[1]
SPACER = "key:F24"  # (a key nothing takes: a press's place in a starting point's run)
SAYS_WRONG = re.compile(r"panicked|\berror\b", re.I)  # (as monkey.py's)
PERF = ("do ", "layout ", "frames after", "change ", "sound ", "fps ", "awake ", "rested ", "first_", "start ms", "icon big", "graphics ")
FLOAT = re.compile(r"-?\d+\.\d+")
HEX = re.compile(r"#[0-9a-fA-F]{6,8}\b")
DIGIT = re.compile(r"\d")
ORDER = {"Background": 0, "Middle": 1, "Foreground": 2, "Tooltip": 3, "Debug": 4}
# (state lines that change with time by themselves — covers warmed, the clock, listening stats — and counts that only
# grow: not taken as a press's doing; its frame and picture still are)
DRIFT = ("warm", "covers", "ahead", "paused", "stats", "newest")
COUNTS = re.compile(r"^(opened|changes|turned|runs|asked|failed|handed) \d")


def drifts(k2, v):
    return k2[0] in DRIFT or bool(COUNTS.match(v or ""))


class Runner:
    """One app run: its presses, a picture and the frame's account at the end, its log."""

    def __init__(self, exe, wsl):
        self.exe, self.wsl = exe, wsl
        # (the picture's time past the last press: more while the computer is busy. The Linux build in WSL draws on the
        # processor — frames up to 15 s apart seen, a press a second on a busy computer —: more time for each press, and
        # its quitting time well past the picture's)
        self.least, self.most, self.late, self.after = (4., 12., 10., 30.) if wsl else (1.6, 6., 3., 1.5)
        self.per, self.per_late, self.per_most = (1.0, 0.5, 6.) if wsl else (0.4, 0.1, 1.)
        self.per_least = self.per
        self.slack, self.timely = self.least, 0

    def path(self, p):
        if not self.wsl:
            return str(p)
        s = str(Path(p).resolve()).replace("\\", "/")
        return "/mnt/" + s[0].lower() + s[2:]

    def run(self, steps, size, png, log, net, flags, slack=0.):
        at = 1 + self.per * len(steps) + self.slack + slack
        for f in (png, log):
            if f.exists():
                f.unlink()
        args = ["--offscreen", "--mute", "--demo", "--size", size, "--log", self.path(log), "--do", ",".join(steps), "--shot", self.path(png), "--at", "%.1f" % at, "--quit", "%.1f" % (at + self.after), "--fxt", "5", *flags]
        if net:
            args += ["--net", net]
        prof = None
        if self.wsl:
            cmd = ["wsl.exe", "-d", self.wsl, "--exec", "bash", self.path(HERE / "every-wsl.sh"), "%d" % (at + 400), self.exe, *args]
        else:
            prof = tempfile.mkdtemp(prefix="nf-every-")
            cmd = [self.exe, *args, "--profile", prof]
        # (a busy computer can take minutes to make the window and find the cards — 95 s seen with 12 runs at once —: it
        # stops answering only if its presses and picture aren't through 40 s after its first frame; no first frame in
        # 5 minutes, a start that never came; its clock runs slower than ours when its frames are seconds apart (Linux
        # in WSL: 8.6 s for 0.9 of its own), so past that time it stops answering only once its log has been still 30 s)
        t0 = time.time()
        p = subprocess.Popen(cmd, env=dict(os.environ, NETHERFLOW_LAYOUT="1"), stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        err = []
        threading.Thread(target=lambda: err.append(p.stderr.read().decode("utf-8", "replace")), daemon=True).start()
        first, code, size0, grew = None, None, -1, time.time()
        while p.poll() is None:
            time.sleep(0.25)
            if first is None and log.exists() and b"first_frame" in log.read_bytes()[:4096]:
                first = time.time()
            n = log.stat().st_size if log.exists() else -1
            if n != size0:
                size0, grew = n, time.time()
            late = first is not None and time.time() - first > at + 40 and (time.time() - grew > 30 or time.time() - first > 3 * (at + 40))
            if (first is None and time.time() - t0 > 300) or late:
                code = "timeout" if first else "no start"
                p.kill()
                break
        p.wait()
        time.sleep(0.1)
        code = code or p.returncode
        if self.wsl and code == 124:
            code = "timeout"
        if prof:
            shutil.rmtree(prof, ignore_errors=True)
        return code, "".join(err), time.time() - t0

    def standin(self, out):
        port = out / "standin.port"
        if port.exists():
            port.unlink()
        if self.wsl:
            cmd = ["wsl.exe", "-d", self.wsl, "--exec", "python3", "-B", self.path(PC / "tests" / "standin.py"), self.path(port), self.path(out / "net.log")]
        else:
            cmd = [sys.executable, "-B", str(PC / "tests" / "standin.py"), str(port), str(out / "net.log")]
        p = [subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)]
        if self.wsl:  # (the compositor that shows nothing: nullwl.py)
            p.append(subprocess.Popen(["wsl.exe", "-d", self.wsl, "--exec", "python3", "-B", self.path(HERE / "nullwl.py"), "/tmp/nf-every-wl/wayland-every"], stdout=subprocess.DEVNULL, stderr=open(out / "nullwl.log", "w")))
        for _ in range(300):
            if port.exists() and port.read_text().strip():
                break
            time.sleep(0.1)
        time.sleep(1)
        return p, "http://127.0.0.1:" + port.read_text().strip()

    def stop(self, procs):
        for p in procs:
            p.terminate()
        if self.wsl:
            for what in (HERE / "nullwl.py", PC / "tests" / "standin.py"):  # (mine alone: by their full path)
                subprocess.run(["wsl.exe", "-d", self.wsl, "--exec", "pkill", "-f", self.path(what)], capture_output=True)


# ---------- reading a run ----------

def area(b):
    return max(0., b[2] - b[0]) * max(0., b[3] - b[1])


def inside_pt(x, y, b):
    return b[0] <= x <= b[2] and b[1] <= y <= b[3]


class Seen:
    """What one run left: its frame's account (words, controls), its last look's state lines, its events, its errors."""

    def __init__(self, log, png, code, err, size, steps):
        self.code, self.err, self.png = code, err, png
        self.w, self.h = (float(v) for v in size.split("x"))
        text = log.read_text("utf-8", "replace") if log.exists() else ""
        self.lines = text.splitlines()
        self.texts, self.presses, self.solids = sweep.frame(log) if log.exists() else ([], [], [])
        dos = [i for i, l in enumerate(self.lines) if l.startswith("do ")]
        self.dos, self.done = dos, len(dos)
        self.ok = len(dos) >= len(steps) and bool(self.presses)
        # (the frame's account taken after the last look: else the picture came before the presses were through)
        first_layout = next((i for i, l in enumerate(self.lines) if l.startswith("layout ")), len(self.lines))
        self.in_time = bool(dos) and len(dos) >= len(steps) and dos[len(steps) - 1] < first_layout
        k = len(steps) - 3  # (the press, or the spacer)
        start = dos[k] if len(dos) > k >= 0 else len(self.lines)
        last = dos[len(steps) - 1] if len(dos) >= len(steps) else len(self.lines)
        self.events = self.events_between(start, last)
        self.block = self.block_at(last) if len(dos) >= len(steps) else {}
        self.errors = self.errors_between(0, len(self.lines))
        self.keys = {}
        self.words = collections.Counter(DIGIT.sub("#", t["words"]) for t in self.shown())
        for c in self.controls():
            self.keys[c["key"]] = c

    def block_at(self, i):
        """A look's state lines (the do line at i and the indented ones under it): (line, its count, field) -> the field."""
        out, seen = {}, collections.Counter()
        for j in range(i, len(self.lines)):
            l = self.lines[j]
            if j > i and not l.startswith("   "):
                break
            s = l.strip()
            if s.startswith("do "):
                key, rest = "now", s.split(" -> ", 1)[-1]
            else:
                key, _, rest = s.partition(" ")
            seen[key] += 1
            for n, part in enumerate(rest.split(" | ")):
                out[(key, seen[key], n)] = FLOAT.sub("#", HEX.sub("#c", part))
        return out

    def events_between(self, a, b):
        return collections.Counter(DIGIT.sub("#", l) for l in self.lines[a + 1:b] if l and not l.startswith(" ") and not l.startswith(PERF))

    def errors_between(self, a, b):
        return {DIGIT.sub("#", l)[:160] for l in self.lines[a:b] if SAYS_WRONG.search(l) and not l.startswith("layout ")}

    def shown(self):
        win = (0., 0., self.w, self.h)
        return [t for t in self.texts if t["a"] >= 0.1 and area(sweep.cap(sweep.cap(t["b"], t["c"]), win)) > 0]

    def controls(self):
        """Each place to press in sight, with a point on it nothing drawn later covers; containers (a panel's or a page's
        own place to press, 8 % of the window or more), the header that drags the window and its edges left out."""
        w, h = self.w, self.h
        win = (0., 0., w, h)
        shown = self.shown()
        out, rects = [], set()
        for i, p in enumerate(self.presses):
            r = sweep.cap(p["i"], win)
            if area(r) <= 4 or area(p["r"]) >= 0.08 * w * h:
                continue
            if p["r"] == (0., 0., w, 58.) or (min(p["r"][2] - p["r"][0], p["r"][3] - p["r"][1]) <= 12 and (p["r"][0] <= 0 or p["r"][1] <= 0 or p["r"][2] >= w or p["r"][3] >= h)):
                continue
            ri = tuple(round(v) for v in r)
            if ri in rects:
                continue
            rects.add(ri)
            o = ORDER.get(p["order"], 0)
            above = [q["i"] for j, q in enumerate(self.presses) if q["i"] != p["i"] and (ORDER.get(q["order"], 0) > o or (ORDER.get(q["order"], 0) == o and j > i))]
            cx, cy = (r[0] + r[2]) / 2, (r[1] + r[3]) / 2
            grid = [(cx, cy)] + [(r[0] + (r[2] - r[0]) * fx, r[1] + (r[3] - r[1]) * fy) for fy in (0.3, 0.5, 0.7, 0.15, 0.85) for fx in (0.3, 0.5, 0.7, 0.15, 0.85)]
            pt = next(((x, y) for x, y in grid if not any(inside_pt(x, y, a) for a in above)), None)
            words = " ".join(DIGIT.sub("#", t["words"]) for t in sorted(shown, key=lambda t: (t["b"][1], t["b"][0])) if inside_pt((t["b"][0] + t["b"][2]) / 2, (t["b"][1] + t["b"][3]) / 2, p["r"]))[:80]
            rw, rh = r[2] - r[0], r[3] - r[1]
            kind = "slider" if not re.search(r"[A-Za-z]", words) and ((rw >= 3.5 * rh and rw >= 90 and rh <= 50) or (rh >= 3.5 * rw and rh >= 90 and rw <= 50)) else "button"
            key = "%d,%d,%d,%d|%s" % (round(r[0]), round(r[1]), round(r[2]), round(r[3]), words)
            out.append({"key": key, "r": r, "pt": pt, "words": words, "kind": kind, "close": r[2] >= w - 1 and r[1] <= 0 and rw <= 50})
        return out


def lists(controls):
    """Five or more controls the same size in a column or a row: a list — only its first, middle and last pressed."""
    skip = set()
    for axis in (0, 1):
        groups = collections.defaultdict(list)
        for c in controls:
            r = c["r"]
            if c["kind"] == "button":
                groups[(round(r[2] - r[0]), round(r[3] - r[1]), round(r[axis]))].append(c)
        for g in groups.values():
            if len(g) >= 5:
                g.sort(key=lambda c: c["r"][1 - axis])
                keep = {id(g[0]), id(g[len(g) // 2]), id(g[-1])}
                skip.update(id(c) for c in g if id(c) not in keep)
    return [c for c in controls if id(c) not in skip], len(skip)


def points(c):
    """Where a control is pressed: its point; a slider at its start, middle and end."""
    x, y = c["pt"]
    r = c["r"]
    if c["kind"] != "slider":
        return [(x, y)]
    if r[2] - r[0] >= r[3] - r[1]:
        return [(r[0] + 3, y), ((r[0] + r[2]) / 2, y), (r[2] - 3, y)]
    return [(x, r[1] + 3), (x, (r[1] + r[3]) / 2), (x, r[3] - 3)]


def load(png):
    from PIL import Image
    import numpy as np
    return np.asarray(Image.open(png).convert("RGB"), dtype=np.int16)


def moved_pixels(p, b1, b2, boxes, within=None, seen_moving=None):
    """Pixels of the press's picture unlike the starting point's, outside what moves by itself (where its two runs differ —
    and where any two runs of a starting point of this size have so far: the cover's glow follows the beat —, and the
    words with numbers in them — times, counts), as a count; a press inside a panel or a page, inside it only."""
    import numpy as np
    try:
        A, B, C = load(p), load(b1), load(b2)
    except Exception:
        return -1
    if A.shape != B.shape or B.shape != C.shape:
        return 10 ** 6
    noise = np.abs(B - C).max(axis=2) > 40
    if seen_moving is not None:
        if seen_moving.get("m") is None or seen_moving["m"].shape != noise.shape:
            seen_moving["m"] = noise.copy()
        seen_moving["m"] |= noise
        noise = noise | seen_moving["m"]
    for b in boxes:
        noise[max(0, int(b[1]) - 3):int(b[3]) + 4, max(0, int(b[0]) - 3):int(b[2]) + 4] = True
    for _ in range(3):
        noise[1:] |= noise[:-1].copy()
        noise[:-1] |= noise[1:].copy()
        noise[:, 1:] |= noise[:, :-1].copy()
        noise[:, :-1] |= noise[:, 1:].copy()
    moved = (np.abs(A - B).max(axis=2) > 40) & ~noise
    if within:
        x0, y0, x1, y1 = (max(0, int(v)) for v in within)
        moved = moved[y0:y1, x0:x1]
    return int(moved.sum())


def ring(src, dst, pt, note=""):
    """A copy of a picture with a ring where the press was."""
    try:
        from PIL import Image, ImageDraw
        im = Image.open(src).convert("RGB")
        d = ImageDraw.Draw(im)
        x, y = pt
        for k, col in ((14, (255, 40, 40)), (16, (255, 255, 255))):
            d.ellipse((x - k, y - k, x + k, y + k), outline=col, width=3)
        if note:
            d.rectangle((0, im.height - 22, im.width, im.height), fill=(0, 0, 0))
            try:
                d.text((6, im.height - 18), note[:180], fill=(255, 255, 255))
            except Exception:
                d.text((6, im.height - 18), note.encode("ascii", "replace").decode()[:180], fill=(255, 255, 255))
        im.save(dst)
        return str(dst)
    except Exception:
        return ""


# ---------- the robot ----------

class State:
    n = 0

    def __init__(self, screen, steps, net, flags, depth, scroll, why):
        State.n += 1
        self.id, self.screen, self.steps, self.net, self.flags, self.depth, self.scroll, self.why = State.n, screen, steps, net, flags, depth, scroll, why
        self.base = [None, None]


class Robot:
    def __init__(self, o, runner, out, size, net):
        self.o, self.r, self.out, self.size, self.net = o, runner, out, size, net
        self.w, self.h = (float(v) for v in size.split("x"))
        self.heap, self.seq = [], 0
        self.pressed = set()  # (control keys pressed already: the header's and the bar's once, not on every screen)
        self.sigs = []
        self.problems, self.dead = [], []
        self.stats = collections.Counter()
        self.screens_ok, self.screens = set(), set()
        self.t0 = time.time()
        self.unreached = collections.Counter()
        self.moving = {}  # (what has moved by itself in any starting point's two runs: moved_pixels)
        (out / "runs").mkdir(parents=True, exist_ok=True)
        (out / "pics").mkdir(parents=True, exist_ok=True)

    def push(self, prio, kind, *args):
        self.seq += 1
        heapq.heappush(self.heap, (prio, self.seq, kind, args))

    def files(self, name):
        return self.out / "runs" / (name + ".png"), self.out / "runs" / (name + ".log")

    def go(self, st, steps, name, slack=0.):
        """One run; a picture that came before the presses were through (a busy computer: the picture closes the app)
        once more, later."""
        png, log = self.files(name)
        code, err, secs = self.r.run(steps, self.size, png, log, st.net, st.flags, slack)
        if code == "no start":  # (the computer, not the app: once more)
            code, err, secs2 = self.r.run(steps, self.size, png, log, st.net, st.flags, slack)
            secs += secs2
            self.stats["slow starts"] += 1
        seen = Seen(log, png, code, err, self.size, steps)
        if code == 0 and not seen.in_time and (seen.presses or self.r.wsl):
            # (the next runs given more time too: past the last press, and for each press)
            self.r.slack, self.r.timely = min(self.r.most, self.r.slack + 0.5), 0
            self.r.per = min(self.r.per_most, self.r.per + self.r.per_late)
            code, err, secs2 = self.r.run(steps, self.size, png, log, st.net, st.flags, slack + self.r.late + self.r.per * len(steps))
            secs += secs2
            seen = Seen(log, png, code, err, self.size, steps)
            self.stats["late"] += 1
        elif code == 0:
            self.r.timely += 1
            if self.r.timely >= 30:
                self.r.slack, self.r.timely = max(self.r.least, self.r.slack - 0.2), 0
                self.r.per = max(self.r.per_least, self.r.per - self.r.per_late / 4)
        self.stats["runs"] += 1
        self.stats["secs"] += secs
        return seen

    # (the tasks, each on a worker)
    def t_open(self, st):
        steps, why = sweep.where(",".join(st.steps), self.size, self.out / "runs" / ("s%d" % st.id), st.net, st.flags)
        return steps, why

    def t_base(self, st, k):
        return self.go(st, st.steps + [SPACER, self.away(), "look"], "s%d-b%d" % (st.id, k))

    def t_press(self, st, c, pt, k):
        return self.go(st, st.steps + ["click:%d:%d" % pt, self.away(), "look"], "s%d-p%d" % (st.id, k))

    def away(self):
        return "hover:%d:2" % (self.w / 2)  # (the pointer off the press, on the header's top: in every run alike)

    def run(self):
        for name in self.o.only:
            steps, wants_net, flags, _ = sweep.SCREENS[name]
            st = State(name, (self.o.pre.split(",") if self.o.pre else []) + steps.split(","), self.net if wants_net else None, tuple(flags), 0, 0, "the screen")
            self.screens.add(name)
            self.push((0, 0, st.id), "open", st)
        self.roots_left, self.roots = len(self.o.only), []
        inflight = {}
        with cf.ThreadPoolExecutor(self.o.jobs) as pool:
            while self.heap or inflight:
                while self.heap and len(inflight) < self.o.jobs:
                    if time.time() - self.t0 > self.o.minutes * 60:
                        for prio, _, kind, args in self.heap:
                            self.unreached[kind] += 1
                        self.heap = []
                        break
                    prio, _, kind, args = heapq.heappop(self.heap)
                    inflight[pool.submit(getattr(self, "t_" + kind), *args)] = (kind, args)
                if not inflight:
                    break
                done, _ = cf.wait(inflight, return_when=cf.FIRST_COMPLETED)
                for f in done:
                    kind, args = inflight.pop(f)
                    try:
                        getattr(self, "on_" + kind)(*args, f.result())
                    except Exception as e:
                        self.problem("robot", args[0], None, None, "the robot's own error: %r" % e)
                self.progress(len(inflight))
        return self

    def progress(self, n):
        if self.stats["runs"] % 25 == 0 and self.stats["runs"]:
            print("  %s %s: %d runs, %d presses, %d states, %d waiting, %d problems, %d possible dead, %.0f s" % (self.o.label, self.size, self.stats["runs"], self.stats["presses"], self.stats["states"], len(self.heap) + n, len(self.problems), len(self.dead), time.time() - self.t0), flush=True)

    def on_open(self, st, res):
        steps, why = res
        if steps is None:
            self.problem("screen", st, None, None, "the screen couldn't be opened: %s" % why)
            self.root_done(None)
            return
        st.steps = steps.split(",")
        for k in (0, 1):
            self.push((st.depth, 1, st.id), "base", st, k)

    def on_base(self, st, k, seen):
        st.base[k] = seen
        if None in st.base:
            return
        b1, b2 = st.base
        root = st.depth == 0 and st.why == "the screen"
        if b1.code != 0 or not b1.ok:
            what = "fell over (exit %s)" % b1.code if b1.code not in (0, "timeout") else "stopped answering" if b1.code == "timeout" else "no picture or account of the frame"
            self.problem("screen" if b1.code == 0 else "crash" if b1.code != "timeout" else "hang", st, None, b1, "opening it: " + what + " " + (b1.err or "").strip()[-300:])
            if root:
                self.root_done(None)
            return
        if root:
            self.root_done(st)
        else:
            self.expand(st)

    def root_done(self, st):
        self.roots_left -= 1
        if st:
            self.roots.append(st)
        if self.roots_left == 0:
            for r in sorted(self.roots, key=lambda r: self.o.only.index(r.screen)):
                self.expand(r)

    def expand(self, st):
        b1, b2 = st.base
        if st.depth == 0:
            self.screens_ok.add(st.screen)
        self.stats["states"] += 1
        self.sigs.append(frozenset(b1.keys))
        fresh = set(b1.keys) - getattr(st, "parent_keys", set())
        ctrls = [c for c in b1.controls() if c["pt"]]
        self.stats["covered"] += sum(1 for c in b1.controls() if not c["pt"])
        ctrls = [c for c in ctrls if c["key"] not in self.pressed]
        ctrls, skipped = lists(ctrls)
        self.stats["list values left"] += skipped
        st.todo = 0
        for c in ctrls:
            self.pressed.add(c["key"])
            for pt in points(c):
                st.todo += 1
                self.push((st.depth, 2, st.id), "press", st, c, pt, st.todo)
        # (a page or panel that scrolls: a page further down, its controls pressed too if new)
        if st.scroll < self.o.scrolls and (st.why != "scrolled" or len(fresh) >= 2):
            big = sorted((sweep.cap(p["r"], (0, 0, self.w, self.h)) for p in b1.presses if 0.08 * self.w * self.h <= area(p["r"]) < 0.9 * self.w * self.h and p["r"][3] - p["r"][1] >= 150), key=lambda r: -area(r))[:2]
            if st.why == "scrolled":
                big = [r for r in big if r == st.scroll_rect][:1] or big[:1]
            for r in big:
                child = State(st.screen, st.steps + ["hover:%d:%d" % ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2), "wheel:-%d" % (0.8 * (r[3] - r[1]))], st.net, st.flags, st.depth, st.scroll + 1, "scrolled")
                child.scroll_rect, child.parent_keys = r, set(b1.keys)
                self.push((st.depth, 3, child.id), "base", child, 0)
                self.push((st.depth, 3, child.id), "base", child, 1)
        self.clean(st, keep_base=True)

    def on_press(self, st, c, pt, k, seen):
        self.said = None
        try:
            self.judge(st, c, pt, k, seen)
        finally:
            if self.said is not None:
                with open(self.out / "presses.jsonl", "a", encoding="utf-8") as f:
                    f.write(json.dumps(self.said, ensure_ascii=False) + "\n")
            for f in self.files("s%d-p%d" % (st.id, k)):
                if f.exists():
                    f.unlink()
            self.settled(st)

    def settled(self, st):
        st.todo -= 1
        if st.todo == 0:
            self.clean(st)

    def judge(self, st, c, pt, k, seen):
        self.stats["presses"] += 1
        if pt == points(c)[0]:
            self.stats["controls"] += 1
        self.said = {"screen": st.screen, "state": st.id, "depth": st.depth, "control": c["words"], "kind": c["kind"], "press": "click:%d:%d" % pt, "exit": seen.code}
        b1, b2 = st.base
        press = "click:%d:%d" % pt
        name = c["words"] or "(no words) at %d,%d" % pt
        if seen.code == "no start":
            self.problem("start", st, (c, pt), seen, "the app didn't start in 5 minutes, twice")
        elif seen.code == "timeout":
            self.problem("hang", st, (c, pt), seen, "stopped answering after the press")
        elif seen.code != 0:
            self.problem("crash", st, (c, pt), seen, "fell over after the press (exit %s): %s" % (seen.code, (seen.err or "").strip()[-400:]))
        elif "panicked" in (seen.err or ""):
            self.problem("panic", st, (c, pt), seen, "a panic: " + seen.err.strip()[-400:])
        if seen.code not in (0,):
            return
        new_err = seen.errors - b1.errors - b2.errors
        if new_err:
            self.problem("log", st, (c, pt), seen, "its log says: " + " / ".join(sorted(new_err))[:500])
        if seen.done == len(st.steps) + 1 and not seen.presses:
            # (the app closed at the press: the window's Close, as it should — anything else, said)
            self.stats["did"] += 1
            if not c["close"]:
                self.problem("closed", st, (c, pt), seen, "the app closed at this press")
            return
        if not seen.ok:
            self.problem("picture", st, (c, pt), seen, "no picture or account of the frame after the press (%d of %d presses logged)" % (seen.done, len(st.steps) + 3))
            return
        # did it do anything?
        why = []
        vol = {k2 for k2 in set(b1.block) | set(b2.block) if b1.block.get(k2) != b2.block.get(k2)}
        changed = sorted(k2 for k2 in set(seen.block) | set(b1.block) if k2 not in vol and not drifts(k2, seen.block.get(k2) or b1.block.get(k2)) and seen.block.get(k2) != b1.block.get(k2))
        if changed:
            why.append("state " + ", ".join("%s=%s" % (k2[0], seen.block.get(k2)) for k2 in changed[:3]))
        ev = seen.events - b1.events - b2.events
        if ev:
            why.append("log " + "; ".join(list(ev)[:2])[:120])
        kv = set(b1.keys) ^ set(b2.keys)
        new_keys = set(seen.keys) - set(b1.keys) - kv
        gone_keys = set(b1.keys) - set(seen.keys) - kv
        wv = (b1.words - b2.words) + (b2.words - b1.words)
        dw = ((seen.words - b1.words) - wv) + ((b1.words - seen.words) - wv)
        if new_keys or gone_keys or dw:
            why.append("frame %d new, %d gone controls, %d words" % (len(new_keys), len(gone_keys), sum(dw.values())))
        if not why:
            boxes = [t["b"] for s in (seen, b1, b2) for t in s.shown() if DIGIT.search(t["words"])]
            box = min((q["r"] for q in b1.presses if 0.08 * self.w * self.h <= area(q["r"]) < 0.9 * self.w * self.h and inside_pt(pt[0], pt[1], q["r"])), key=area, default=None)
            n = moved_pixels(seen.png, b1.png, b2.png, boxes, box, self.moving)
            if n >= 40:
                why.append("picture %d pixels" % n)
        self.said["did"] = why
        if c["kind"] == "slider":
            c.setdefault("did", []).append(bool(why))
            if not why and not c.get("pic"):
                c["pic"] = ring(seen.png, self.out / "pics" / ("dead-%s-s%d-p%d.png" % (self.size, st.id, k)), pt, "%s | %s | pressed %s (a slider: none of its three presses did anything)" % (st.screen, self.size, name))
            if len(c["did"]) < len(points(c)) or any(c["did"]):
                why = why or ["a slider's other press did"]
        if why:
            self.stats["did"] += 1
        else:
            self.stats["dead"] += 1
            pic = c.get("pic") or ring(seen.png, self.out / "pics" / ("dead-%s-s%d-p%d.png" % (self.size, st.id, k)), pt, "%s | %s | pressed %s" % (st.screen, self.size, name))
            self.dead.append({"kind": "dead", "screen": st.screen, "size": self.size, "steps": st.steps, "press": press, "net": bool(st.net), "flags": list(st.flags), "control": name, "rect": [round(v) for v in c["r"]], "pic": pic, "why": st.why})
        # (it opened something new — a panel, a page, a list, a box: its controls pressed in turn)
        word_same = sum((seen.words & b1.words).values()) / max(1, sum((seen.words | b1.words).values()))
        if st.depth < self.o.depth and len(new_keys) >= 2 and (word_same < 0.8 or any(k2[0] in ("now", "page") for k2 in changed)):
            sig = frozenset(seen.keys)
            if not any(len(sig & s) / max(1, len(sig | s)) >= 0.9 for s in self.sigs):
                self.sigs.append(sig)
                child = State(st.screen, st.steps + [press], st.net, st.flags, st.depth + 1, 0, "opened by %s" % name)
                child.parent_keys = set(b1.keys)
                self.push((child.depth, 1, child.id), "base", child, 0)
                self.push((child.depth, 1, child.id), "base", child, 1)

    def clean(self, st, keep_base=False):
        if keep_base and getattr(st, "todo", 0):
            return
        for k in (0, 1):
            for f in self.files("s%d-b%d" % (st.id, k)):
                if f.exists():
                    f.unlink()

    def problem(self, kind, st, press, seen, what):
        c, pt = press or (None, None)
        name = (c["words"] or "(no words) at %d,%d" % pt) if c else "-"
        k = len(self.problems) + 1
        keep = self.out / "pics" / ("%s-%s-%d" % (kind, self.size, k))
        log = ""
        if seen is not None:
            src = self.out / "runs" / Path(seen.png).name.replace(".png", ".log")
            if src.exists():
                shutil.copy(src, str(keep) + ".log")
                log = str(keep) + ".log"
        pic = ""
        if seen is not None and Path(seen.png).exists():
            pic = ring(seen.png, str(keep) + ".png", pt or (0, 0), "%s | %s | %s" % (st.screen, self.size, name)) if pt else shutil.copy(seen.png, str(keep) + ".png")
        elif st is not None and st.base[0] is not None and Path(st.base[0].png).exists() and pt:
            pic = ring(st.base[0].png, str(keep) + "-before.png", pt, "before: %s | %s | pressing %s" % (st.screen, self.size, name))
        self.problems.append({"kind": kind, "screen": st.screen if st else "-", "size": self.size, "steps": st.steps if st else [], "press": "click:%d:%d" % pt if pt else "", "net": bool(st and st.net), "flags": list(st.flags) if st else [], "control": name, "what": what, "pic": str(pic or ""), "log": log, "why": st.why if st else ""})
        print("  PROBLEM %s %s %s: %s" % (kind, st.screen if st else "-", name, what[:200]), flush=True)


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=str(sweep.EXE))
    ap.add_argument("--wsl", default="", help="a WSL distro: --exe is the Linux build's path in it")
    ap.add_argument("--out", default=str(Path(tempfile.gettempdir()) / "netherflow-every"))
    ap.add_argument("--sizes", default="1280x800,960x600")
    ap.add_argument("--only", default="")
    ap.add_argument("--skip", default="")
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--pre", default="", help="presses before every screen's own, e.g. set:Lyrics overlay=On")
    ap.add_argument("--label", default="")
    ap.add_argument("--depth", type=int, default=3)
    ap.add_argument("--scrolls", type=int, default=6)
    ap.add_argument("--minutes", type=float, default=20., help="for each size: no new runs started after this")
    ap.add_argument("--recheck", default="")
    o = ap.parse_args()
    out = Path(o.out)
    out.mkdir(parents=True, exist_ok=True)
    runner = Runner(o.exe, o.wsl)
    def probe(steps, size, png, log, net, flags):  # (sweep.where's {click:Words} found by a run like ours; a late one again)
        code, err, _ = runner.run(steps.split(","), size, png, log, net, flags)
        if code == 0 and not Seen(log, png, code, err, size, steps.split(",")).in_time:
            code, err, _ = runner.run(steps.split(","), size, png, log, net, flags, runner.late + runner.per * len(steps.split(",")))
        return code, err
    sweep.run = probe
    standin, net = runner.standin(out)
    try:
        if o.recheck:
            return recheck(o, runner, out, net)
        o.only = [n for n in sweep.SCREENS if (not o.only or n in o.only.split(",")) and n not in o.skip.split(",")]
        o.label = o.label or ("linux" if o.wsl else "windows") + (" +" + o.pre if o.pre else "")
        robots = []
        for size in o.sizes.split(","):
            print("every button: %s at %s, %d screens, %d at a time" % (o.label, size, len(o.only), o.jobs), flush=True)
            robots.append(Robot(o, runner, out / size, size, net).run())
    finally:
        runner.stop(standin)
    problems = [p for r in robots for p in r.problems]
    dead = [d for r in robots for d in r.dead]
    lines = ["every button: %s | %s" % (o.label, o.exe)]
    for r in robots:
        s = r.stats
        lines.append("%s: %d screens of %d opened, %d states (panels, pages, lists, scrolled) | %d controls pressed (%d presses), %d list values left | %d did something, %d possible dead | %d problems | %d runs (%d again for time), %.1f min (%.0f run-min) | not reached: %s | covered controls: %d" % (
            r.size, len(r.screens_ok), len(r.screens), s["states"], s["controls"], s["presses"], s["list values left"], s["did"], s["dead"], len(r.problems), s["runs"], s["late"], (time.time() - r.t0) / 60, s["secs"] / 60, dict(r.unreached) or "-", s["covered"]))
    lines.append("problems (%d):" % len(problems))
    for p in problems:
        lines.append("  [%s] %s %s | %s | %s" % (p["kind"], p["screen"], p["size"], p["control"], p["what"][:300]))
        lines.append("      steps: %s,%s   pic: %s" % (",".join(p["steps"]), p["press"], p["pic"]))
    lines.append("possible dead buttons (%d):" % len(dead))
    for d in dead:
        lines.append("  %s %s | %s at %s | %s" % (d["screen"], d["size"], d["control"], d["press"], d["pic"]))
    (out / "report.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (out / "problems.json").write_text(json.dumps({"exe": o.exe, "wsl": o.wsl, "pre": o.pre, "problems": problems, "dead": dead, "stats": [dict(r.stats, size=r.size, screens=len(r.screens), opened=len(r.screens_ok)) for r in robots]}, ensure_ascii=False, indent=1), encoding="utf-8")
    print("\n".join(lines))
    return 1 if problems else 0


def recheck(o, runner, out, net):
    """Each problem and possible dead button of a run again, alone — on this build (--exe), --jobs at a time."""
    data = json.loads(Path(o.recheck).read_text("utf-8"))
    out = out / "recheck"
    (out / "runs").mkdir(parents=True, exist_ok=True)

    def one(n, p):
        st = State(p["screen"], p["steps"], net if p["net"] else None, tuple(p["flags"]), 0, 0, p.get("why", ""))
        rb = Robot(o, runner, out / ("%d" % n), p["size"], net)
        base = [rb.t_base(st, k) for k in (0, 1)]
        if not p["press"]:
            again = base[0].code != 0 or not base[0].ok
            return dict(p, again=again, now="exit %s" % base[0].code, pics=[])
        pt = tuple(int(v) for v in p["press"].split(":")[1:])
        st.base = base
        seen = rb.t_press(st, None, pt, 1)
        st.todo = 1
        c = {"key": "", "r": tuple(p.get("rect") or (pt[0], pt[1], pt[0], pt[1])), "pt": pt, "words": p["control"], "kind": "button", "close": False}
        rb.on_press(st, c, pt, 1, seen)
        kinds = [q["kind"] for q in rb.problems] + [d["kind"] for d in rb.dead]
        return dict(p, again=p["kind"] in kinds, now=", ".join(kinds) or "fine", pics=[q["pic"] for q in rb.problems + rb.dead if q.get("pic")], logs=[q["log"] for q in rb.problems if q.get("log")])

    todo = data["problems"] + data["dead"]
    with cf.ThreadPoolExecutor(o.jobs) as pool:
        res = list(pool.map(lambda a: one(*a), enumerate(todo)))
    lines = ["recheck of %s on %s" % (o.recheck, o.exe)]
    for r in res:
        lines.append("%s [%s] %s %s | %s at %s: %s | now: %s" % ("AGAIN" if r["again"] else "not again", r["kind"], r["screen"], r["size"], r["control"], r["press"] or "-", r.get("what", "")[:160], r["now"]))
    (out / "recheck.json").write_text(json.dumps(res, ensure_ascii=False, indent=1), encoding="utf-8")
    (out / "recheck.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 0

if __name__ == "__main__":
    sys.exit(main())
