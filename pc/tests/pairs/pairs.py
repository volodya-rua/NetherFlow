#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Every PAIR of choices, tried together: every combination of Customize's choices is billions, so each set here is a
# short list of runs in which any two choices meet at every pair of their values (sliders at their lowest, today's and
# highest; lists at every value; switches on and off). The choices are read from the source the app was built from
# (knobs/<part>.rs, settings.rs's rows), so a new choice is in the next set by itself.
#
#   python tests/pairs/pairs.py <the app> [--src <a pc folder>] [--sets overlay,lyrics,extreme,cross] [--jobs 4]
#          [--out DIR] [--list] [--only 3,17] [--shrink]
#
# Each run: a throwaway profile holding its choices (store.json, as the app keeps them — rows from before pressed by
# their names), the app off screen and muted against the stand-in for the internet (tests/standin.py), the stand-in's
# Crystal Clear (word-timed lyrics, its third line with a translation and backing vocals) played, and at two moments of
# it — 2 starts — the overlay's picture (island:ovlshot) and the song page's (--shot, with the app's own account of the
# frame: NETHERFLOW_LAYOUT, as tests/monkey/sweep.py reads it). A run fails when the app falls over or writes an error,
# words are cut off or over each other on the song page (only what the same moment with no choice changed doesn't
# have), the overlay's words run out of its window or it draws nothing, its picture drawn over its still parts isn't
# the same as drawn whole, or its paint time is far above what the same size costs alone. --shrink: each kind of
# failure cut down to the fewest choices that still fail, run again alone, and each of those choices alone.
# Nothing real is ever asked for; the real mouse and keyboard are never touched; no window is ever on the screen.
import argparse, ast, concurrent.futures, json, os, random, re, shutil, subprocess, sys, tempfile, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "monkey"))
import sweep  # (the layout sweep's own measure of a frame)

SIZE = "1280x800"
COLOUR = "#ff4a1c"  # (a colour row's Yours: this colour)
SEEK = {1: 0.155, 2: 0.215}  # (the two moments: the third line, its translation and "(ooh)"; "Crystal clear, crystal clear")
LINE = {1: 2, 2: 4}  # (… the lines they're in, from the first: 0)
BOTH = {"overlay", "extreme"}  # (sets whose two moments are one start: the overlay's choices change nothing on the song
# page, Extreme lyrics' words aren't in the app's account of the frame — each moment's laid out is what's looked at)

# ---------- the choices, read from the source ----------
TOK = re.compile(r'\s+|//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?|[A-Za-z_]\w*(?:::[A-Za-z_]\w*)*|\.\.|.', re.S)


def unq(s):
    s = s[1:-1]
    s = re.sub(r"\\u\{([0-9a-fA-F]+)\}", lambda m: chr(int(m.group(1), 16)), s)
    return s.replace('\\"', '"').replace("\\n", "\n").replace("\\\\", "\\")


class Src:
    """The source's consts and helper fns: enough of Rust to read the knob tables."""

    def __init__(self, pc):
        self.pc = Path(pc)
        self.files = {}

    def text(self, mod):
        # (crate::a::b: src/a/b.rs)
        if mod not in self.files:
            p = self.pc / "src" / (mod.replace("::", "/") + ".rs")
            self.files[mod] = p.read_text(encoding="utf-8") if p.exists() else ""
        return self.files[mod]

    def const(self, mod, name):
        t = self.text(mod)
        m = re.search(r"(?:pub(?:\([a-z]+\))?\s+)?const\s+" + re.escape(name) + r"\s*:[^=]*=\s*", t)
        if not m:
            return None
        try:
            return Parser(self, mod, t, m.end()).expr()
        except Exception:
            return None  # (a const made by a loop: not read)

    def helper(self, mod, name):
        m = re.search(r"const fn " + re.escape(name) + r"\(([^)]*)\)\s*->\s*Knob\s*\{", self.text(mod))
        if not m:
            return None
        return [p.split(":")[0].strip() for p in m.group(1).split(",") if p.strip()], m.end()


class Parser:
    def __init__(self, src, mod, text, at=0, env=None):
        self.src, self.mod, self.t, self.env = src, mod, text, env or {}
        self.toks, self.i = [], 0
        for m in TOK.finditer(text, at):
            v = m.group(0)
            if not (v.isspace() or v.startswith("//") or v.startswith("/*")):
                self.toks.append(v)
        self.alias = {a: m for m, a in re.findall(r"use crate::(\w+) as (\w+);", text)}

    def peek(self):
        return self.toks[self.i] if self.i < len(self.toks) else ""

    def take(self, want=None):
        v = self.peek()
        if want is not None and v != want:
            raise SyntaxError("%s: wanted %r, got %r" % (self.mod, want, v))
        self.i += 1
        return v

    def items(self, end):
        out = []
        while self.peek() != end:
            out.append(self.expr())
            if self.peek() == ",":
                self.take()
        self.take(end)
        return out

    def resolve(self, path):
        parts = path.split("::")
        if parts[0] == "crate":
            parts = parts[1:]
        elif parts[0] == "super":
            parts = ["knobs"] + parts[1:]
        elif parts[0] in self.alias:
            parts = [self.alias[parts[0]]] + parts[1:]
        if len(parts) == 1:
            for mod in (self.mod, "knobs"):
                v = self.src.const(mod, parts[0])
                if v is not None:
                    return v
            return None
        return self.src.const("::".join(parts[:-1]), parts[-1])

    def expr(self):
        v = self.take()
        if v == "&":
            return self.expr()
        if v.startswith('"'):
            return unq(v)
        if re.fullmatch(r"-?\d+(\.\d+)?", v):
            return float(v) if "." in v else int(v)
        if v == "[":
            return self.items("]")
        if v == "(":
            it = self.items(")")
            return it[0] if len(it) == 1 else tuple(it)
        if v in ("true", "false"):
            return v == "true"
        if v == "None":
            return None
        if v == "Knob" and self.peek() == "{":
            return self.knob()
        if self.peek() == "(":
            self.take()
            return self.call(v, self.items(")"))
        if v in self.env:
            return self.env[v]
        if v.startswith("Door::"):
            return v[6:]
        if v == "BASE":
            return {}
        return self.resolve(v)

    def knob(self):
        self.take("{")
        k, base = {}, {}
        while self.peek() != "}":
            if self.peek() == "..":
                self.take()
                base = self.expr() or {}
            else:
                name = self.take()
                k[name] = self.expr() if self.peek() == ":" and self.take() else self.env.get(name)
            if self.peek() == ",":
                self.take()
        self.take("}")
        return {**base, **k}

    def call(self, name, args):
        if name == "Some":
            return args[0]
        if name.startswith("Kind::"):
            return (name[6:],) + tuple(args)
        if name == "row":
            return {"label": args[0], "today": args[1], "key": ""}
        h = self.src.helper(self.mod, name)
        if h is None:
            raise SyntaxError("%s: no helper %s" % (self.mod, name))
        return Parser(self.src, self.mod, self.t, h[1], dict(zip(h[0], args))).expr()  # (its body: Knob { … })


class Choice:
    def __init__(self, label, values, today, key="", when=None):
        self.label, self.values, self.today, self.key, self.when = label, values, today, key, when

    def __repr__(self):
        return "%s %s (today %s)%s" % (self.label, self.values, self.today, " when %s=%s" % self.when if self.when else "")


def table(src, part):
    t = src.text("knobs/" + part)
    return Parser(src, "knobs/" + part, t, re.search(r"const TABLE: &\[Knob\] = ", t).end()).expr()


def settings_rows(src):
    t = src.text("settings")
    m = re.search(r"const ROWS: &\[\(&str, &\[&str\], &str\)\] = ", t)
    return {r[0]: r[1] for r in Parser(src, "settings", t, m.end()).expr() if isinstance(r, tuple) and r[1]}


def values_of(kind, today):
    """A kind's values to try: sliders at their lowest, today's and highest; lists at every value; ticks all, none, one."""
    k = kind[0]
    if k == "Seg":
        return [("Yours=" + COLOUR if v == "Yours" else v) for v in kind[1]]
    if k in ("Step", "Slide"):
        return list(dict.fromkeys([str(kind[1]), today, str(kind[2])]))
    names = kind[1] if isinstance(kind[1], list) else today.split(" | ")
    if k == "Ticks":
        return list(dict.fromkeys([today, "-", names[0]]))
    if k == "Order":
        return list(dict.fromkeys([today, " | ".join(reversed(names))]))
    return [today]


def choices(src):
    """{part: [Choice]} for the overlay, the song page's lyrics and Extreme lyrics; and every choice by its label."""
    rows = settings_rows(src)
    fonts = re.findall(r'pair\("([^"]+)"', src.text("fonts"))
    own = {  # (rows from before whose choices aren't settings.rs's, or not all of them values)
        "Overlay font": ["Same as the lyrics"] + [f for f in ("Poster", "Arcade", "Neon") if f in fonts],
        "Overlay place": [v for v in rows.get("Overlay place", []) if v not in ("Move it", "Done")],
        "Extreme lyrics": ["Off", "Music video"],
        "Extreme look": src.const("extreme", "MENU") or [],
        "Emoji": ["On", "Off"],
        "Music video": ["On", "Off"],
        "Video quality": [v[0] for v in (src.const("extreme", "VQ") or [])],
    }
    mixed = {src.const("extreme", n) for n in ("K_MOOD", "K_LOOKS", "K_THEMES", "K_CHANGES")}  # (Mixed's own: shown only with Mixed)
    out, every = {}, {}
    for part in ("overlay", "lyrics", "extreme"):
        out[part] = []
        for k in table(src, part):
            label, today, key = k["label"], k["today"], k.get("key", "")
            vals = values_of(k["kind"], today) if key else own.get(label) or rows.get(label) or [today]
            when = k.get("when")
            if label in mixed:
                when = ("Extreme look", "Mixed")
            if part == "overlay" and not when and label != "Lyrics overlay":
                when = ("Lyrics overlay", "On")  # (its rows from before: shown only while it's on, overlay.rs ovl_rows)
            if when and when[1] == "Yours":
                when = (when[0], "Yours=" + COLOUR)  # (shown while a colour row is Yours: as it's tried)
            c = Choice(label, [v for v in vals if v], today, key, tuple(when) if when else None)
            out[part].append(c)
            every[label] = c
    return out, every


# ---------- the sets ----------
def needs(c, by, fixed):
    """What must hold for a choice to count: its row's parent, and the parent's own — none for what's fixed. None: it
    can't (its parent isn't in the set, or fixed to another value)."""
    req, w = {}, c.when
    while w:
        if w[0] in fixed:
            if fixed[w[0]] != w[1]:
                return None
            break
        if w[0] not in by:
            return None
        req[w[0]] = w[1]
        w = by[w[0]].when
    return req


def pairwise(params, fixed, seed=16):
    """A short list of runs (each {label: value}) in which every two choices meet at every pair of their values — a
    choice shown only while another has a value counts only in a run where it has it (AETG's greedy: 30 tries a run,
    each from a value in the most pairs still to meet or a pair still to meet, the others filled in to meet the most)."""
    by = {c.label: c for c in params}
    req = {c.label: needs(c, by, fixed) for c in params}
    params = [c for c in params if req[c.label] is not None and len(c.values) > 1]
    names = [c.label for c in params]
    idx = {n: i for i, n in enumerate(names)}

    def key(p, a, q, b):
        return (p, a, q, b) if idx[p] < idx[q] else (q, b, p, a)

    def holds(run, n):
        return all(run.get(x) == v for x, v in req[n].items())

    todo = {}
    for i, p in enumerate(params):
        for q in params[i + 1:]:
            for a in p.values:
                for b in q.values:
                    A, B = {**req[p.label], p.label: a}, {**req[q.label], q.label: b}
                    if all(A[x] == B[x] for x in A.keys() & B.keys()):
                        todo[key(p.label, a, q.label, b)] = True
    rnd, runs = random.Random(seed), []
    while todo:
        count = {}
        for p, a, q, b in todo:
            count[(p, a)] = count.get((p, a), 0) + 1
            count[(q, b)] = count.get((q, b), 0) + 1
        top, pool = max(count.values()), list(todo)
        firsts, best, most = [pv for pv, n in count.items() if n == top], None, 0
        for k in range(30):
            if k % 2:
                p, a = rnd.choice(firsts)
                run = {**req[p], p: a}
            else:
                p, a, q, b = rnd.choice(pool)
                run = {**req[p], p: a, **req[q], q: b}
            rest = [n for n in names if n not in run]
            rnd.shuffle(rest)
            rest.sort(key=lambda n: len(req[n]))  # (a parent before the rows it shows)
            for n in rest:
                if not holds(run, n):
                    run[n] = by[n].today
                    continue
                live = [m for m in run if holds(run, m)]
                run[n] = max(by[n].values, key=lambda v: sum(key(n, v, m, run[m]) in todo for m in live))
            got = sum(1 for (p1, a1, q1, b1) in todo if run.get(p1) == a1 and run.get(q1) == b1 and holds(run, p1) and holds(run, q1))
            if got > most:
                best, most = run, got
        if best is None:  # (no try met a pair: one pair's own run, the rest today's)
            p, a, q, b = next(iter(todo))
            best = {**{n: by[n].today for n in names}, **req[p], p: a, **req[q], q: b}
        for t in [t for t in todo if best.get(t[0]) == t[1] and best.get(t[2]) == t[3] and holds(best, t[0]) and holds(best, t[2])]:
            del todo[t]
        runs.append(best)
    return runs


def sets(src):
    """Each set: its fixed choices and the choices it draws from; and every choice by its label."""
    part, every = choices(src)
    S = {
        "overlay": ({"Lyrics overlay": "On"}, [c for c in part["overlay"] if c.label != "Lyrics overlay"]),
        "lyrics": ({}, part["lyrics"]),
        "extreme": ({"Extreme lyrics": "Music video"}, [c for c in part["extreme"] if c.label != "Extreme lyrics"]),
    }
    # (what can be on at once across them: the overlay with Extreme lyrics, its frost with its outline, the translation
    # line with long lines — the biggest sizes, the narrowest overlay —, the song page's sizes and alignment under both)
    cross = ["Lyrics overlay", "Extreme lyrics", "Overlay backing", "Overlay text edge", "Overlay edge width", "Overlay size", "Overlay width",
             "Overlay next line", "Overlay long lines", "Overlay animation", "Translation line", "Backing vocals", "Lyrics size", "Lyrics alignment", "Extreme word size"]
    cross += [c.label for c in part["overlay"] if "frost" in c.label.lower() or any("frost" in v.lower() for v in c.values) or (c.when and "frost" in str(c.when).lower())]
    S["cross"] = ({}, [every[n] for n in dict.fromkeys(cross) if n in every])
    return S, every


def tidy(run, every, fixed):
    """A run less the choices whose row isn't shown in it (their parent dropped): today's for them, so not kept."""
    run = dict(run)
    while True:
        drop = [n for n in run if every[n].when and every[n].when[0] not in fixed and run.get(every[n].when[0], every[every[n].when[0]].today) != every[n].when[1]]
        if not drop:
            return run
        for n in drop:
            del run[n]


# ---------- one start of the app ----------
def standin(src, out):
    port = out / "standin.port"
    if port.exists():
        port.unlink()
    p = subprocess.Popen([sys.executable, str(Path(src) / "tests" / "standin.py"), str(port), str(out / "net.log")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(100):
        if port.exists() and port.read_text().strip():
            return p, "http://127.0.0.1:" + port.read_text().strip()
        time.sleep(0.1)
    raise SystemExit("the stand-in for the internet didn't start")


def start(exe, net, every, fixed, run, moments, base, tries=2):
    """The app started with `run`'s choices and Crystal Clear played: at each of `moments` the overlay's picture (when
    it's on), and the song page's at the last, the song paused there — the same moment however late a busy PC is."""
    prof = Path(tempfile.mkdtemp(prefix="p-", dir=base.parent))
    store, acts = {}, []
    allc = {**fixed, **run}
    for label, v in allc.items():
        c = every[label]
        if c.key:
            if v.startswith("Yours="):
                store[c.key], store[c.key + ".rgb"] = "Yours", v[6:]
            elif v != c.today:
                store[c.key] = v
        elif v != c.today:
            acts.append("set:%s=%s" % (label, v))  # (a row from before: pressed by its name, as Settings does)
    (prof / "store.json").write_text(json.dumps(store), encoding="utf-8")
    ovl = allc.get("Lyrics overlay", "Off") == "On"
    tag = "m" + "".join(map(str, moments))
    png, log = base.with_name(base.name + "-" + tag + ".png"), base.with_name(base.name + "-" + tag + ".log")
    opng = {m: base.with_name("%s-m%d-ovl.png" % (base.name, m)) for m in moments} if ovl else {}
    # (each wait: on once the log has said it — the search's whole answer, the song heard, after a seek heard again)
    seq = acts + (["island:front:0"] if ovl else []) + ["find:crystal", "wait:quick false", "look", "result:0", "wait:sound 1", "look"]
    for m in moments if ovl else moments[:-1]:
        # (the overlay's picture three times: its paint time the least of the three — a busy PC's pauses aren't its own)
        seq += ["seek:%s" % SEEK[m], "wait:sound 1"] + (["wait:overlay line", "look"] + ["island:ovlshot:" + opng[m].as_posix()] * 3 if ovl else ["look", "look"])
    seq += ["seek:%s" % SEEK[moments[-1]], "wait:sound 1", "look", "pause", "look", "look"]
    for f in [png, log, *opng.values()]:
        if f.exists():
            f.unlink()
    at = 1 + 0.4 * len(seq) + 1.5 + 0.8 * seq.count("wait:sound 1") + (tries < 2) * 8
    cmd = [exe, "--offscreen", "--mute", "--demo", "--size", SIZE, "--profile", str(prof), "--log", str(log), "--net", net, "--do", ",".join(seq), "--shot", str(png), "--at", "%.1f" % at, "--quit", "%.1f" % (at + 6)]
    try:
        r = subprocess.run(cmd, env=dict(os.environ, NETHERFLOW_LAYOUT="1"), timeout=at + 300, capture_output=True, text=True, errors="replace")
        code, err = r.returncode, r.stderr
    except subprocess.TimeoutExpired:
        code, err = "timeout", ""
    crash = (prof / "crash.log").read_text(encoding="utf-8", errors="replace") if (prof / "crash.log").exists() else ""
    shutil.rmtree(prof, ignore_errors=True)
    lines = log.read_text(encoding="utf-8", errors="replace").splitlines() if log.exists() else []
    # (the song page's picture taken before the presses were all done, or a wait that didn't come — a busy PC —: once
    # more, the picture later)
    first = next((i for i, l in enumerate(lines) if l.startswith("layout ")), len(lines))
    unheard = any(l.startswith("do wait:") and "not heard" in l for l in lines)
    if code == 0 and tries > 1 and (sum(l.startswith("do ") for l in lines[:first]) < len(seq) or unheard):
        return start(exe, net, every, fixed, run, moments, base, tries - 1)
    return {"code": code, "err": err, "crash": crash, "log": lines, "png": png, "opng": opng, "logf": log, "acts": seq, "tag": tag, "tries": 3 - tries,
            "moments": moments, "extreme": allc.get("Extreme lyrics", "Off") != "Off"}


# ---------- what's wrong in one start ----------
ERR = re.compile(r"panick|\berror\b|\bfailed\b|not heard|^err ", re.I)
NUM = re.compile(r"-?\d+(\.\d+)?")


def ovl_pic(p, run):
    """The overlay's picture: blank, or its words out of its window (a solid pixel on its edge)."""
    from PIL import Image
    a = Image.open(p).convert("RGBA").getchannel("A")
    w, h = a.size
    if a.getextrema()[1] < 30:
        return "the overlay drew nothing"
    strip = run.get("Overlay backing") == "Soft" and run.get("Overlay backing shape") == "Strip across the screen"
    edges = {"top": (0, 0, w, 1), "bottom": (0, h - 1, w, h)}
    if not strip:
        edges.update({"left": (0, 0, 1, h), "right": (w - 1, 0, w, h)})
    for side, b in edges.items():
        if a.crop(b).getextrema()[1] >= 128:
            return "words run out of the overlay's window (its %s edge, picture %dx%d)" % (side, w, h)
    return None


def bar_ink(png):
    """Lyrics drawn over the seek bar (the song page's words aren't in the layout account): how busy the band over and
    under the bar is — sharp colour steps along each row from y 632 to 668, the bar's own row left out (words that only
    come down to the bar's top aren't over it); the backdrop, Fireworks' sparks and the bar's marker make 10–23 a row,
    words over the bar 38–150."""
    from PIL import Image
    im = Image.open(png).convert("RGB")
    px, rows = im.load(), [y for y in range(632, 669, 4) if not 648 <= y <= 656]
    return sum(sum(sum(abs(a - b) for a, b in zip(px[x + 2, y], px[x, y])) > 36 for x in range(40, 1240)) for y in rows) / len(rows)


def problems(s, run):
    """(kind, what) each; and the overlay's paint time at each moment (ms, all of it: the least of its pictures)."""
    out, paint = [], {}
    if s["code"] != 0:
        out.append(("fell over", "the app %s (exit %s) %s" % ("stopped answering" if s["code"] == "timeout" else "fell over", s["code"], s["err"].strip()[-300:])))
    if "panicked" in s["err"]:
        out.append(("panic", s["err"].strip()[-300:]))
    if s["crash"].strip():
        out.append(("crash.log", s["crash"].strip()[-300:]))
    for l in s["log"]:
        if ERR.search(l) and not l.startswith("layout ") and not l.startswith("   "):
            out.append(("error line", l[:200]))
    for l in s["err"].splitlines():
        if ERR.search(l) and "panicked" not in l:
            out.append(("error line", "stderr: " + l[:200]))
    if not s["png"].exists():
        out.append(("no picture", "the song page's picture wasn't taken"))
    elif s["png"].stat().st_size < 30000:
        out.append(("blank", "a blank song page (%d bytes)" % s["png"].stat().st_size))
    elif bar_ink(s["png"]) > 30:
        out.append(("over the seek bar", "the song page's words drawn over the seek bar"))
    if any(l.startswith("layout ") for l in s["log"]):
        out += [("layout", what) for what in layout(s["logf"])]
    for m in s["moments"] if s["extreme"] else ():
        # (Extreme lyrics: each moment's line laid out — after the seek to it, the demo's own song's lines before)
        at = next((k for k, l in enumerate(s["log"]) if l.startswith("do seek:%s " % SEEK[m])), len(s["log"]))
        if not any(l.startswith("extreme laid out %d:" % LINE[m]) for l in s["log"][at:]):
            out.append(("extreme lyrics", "at moment %d: Extreme lyrics laid nothing out for its line" % m))
    for m, p in s["opng"].items():
        shots = [l for l in s["log"] if l.startswith("overlay shot ") and p.as_posix() in l]
        if not shots or not p.exists():
            out.append(("no overlay picture", "at moment %d: %s" % (m, (shots or ["no overlay shot in the log"])[0][:200])))
            continue
        for l in shots:
            d = re.search(r"still (\d+) px differ", l)
            if d:
                out.append(("overlay still parts", "at moment %d: drawn over its still parts, %s px aren't as drawn whole" % (m, d.group(1))))
                break
        ms = [float(x) for l in shots for x in re.findall(r"([\d.]+) ms all of it", l)]
        if ms:
            paint[m] = min(ms)
        why = ovl_pic(p, run)
        if why:
            out.append(("overlay picture", "at moment %d: %s" % (m, why)))
    return out, paint


CUT = re.compile(r"words cut short at x -?\d+: (.*) \(x (-?\d+)-(-?\d+)\)$")


def layout(logf):
    """sweep.py's measure of the song page's frame, less a word drawn in pieces on purpose — the sung part of a line lit
    over the same word, cut where the light has got to: what its pieces show between them is the whole word —, and less
    "too faint" (words to come dim, a line fading in: the look's own, and a choice — Words still to sing — makes them so)."""
    texts, _, _ = sweep.frame(logf)
    spans = {}
    for t in texts:
        b, c = t["b"], t["c"]
        spans.setdefault((t["words"][:40], "%.0f" % b[0], "%.0f" % b[2]), []).append((max(b[0], c[0]), min(b[2], c[2]), b))
    whole = set()
    for k, v in spans.items():
        b, at = v[0][2], v[0][2][0]
        for x0, x1, _ in sorted(v):
            if x0 > at + 1.5:
                break
            at = max(at, x1)
        if at >= b[2] - 1.5:
            whole.add(k)
    bad, _, _ = sweep.measure(logf, SIZE, "")
    out = []
    for _, what in bad:
        m = CUT.match(what)
        if (m and (ast.literal_eval(m.group(1)), m.group(2), m.group(3)) in whole) or what.startswith("words too faint"):
            continue
        out.append(what)
    return out


def norm(what):
    return NUM.sub("#", what)


def too_slow(paint, size, alone):
    """Far over the same size alone (its nearest size measured, by its letters' area): 3 times, and 3 ms more."""
    if paint is None or not alone:
        return None
    ref = min(alone, key=lambda z: abs(z - size))
    cost = alone[ref] * (size / ref) ** 2
    return cost if paint > max(3 * cost, cost + 3) else None


def alone_of(done, every):
    """The overlay's paint time with nothing but its size changed: {moment: {size: ms}}, the least measured."""
    today, a = float(every["Overlay size"].today), {}
    for d in done:
        if set(d[3]) <= {"Overlay size"}:
            for m, p in d[5].items():
                a.setdefault(m, {}).setdefault(float(d[3].get("Overlay size", today)), []).append(p)
    return {m: {k: min(v) for k, v in by.items()} for m, by in a.items()}


def slow_at(paint, run, alone, every):
    """(moment, ms, ms at its size alone) at each moment the overlay's paint time is far over its size's alone."""
    size, out = float(run.get("Overlay size", every["Overlay size"].today)), []
    for m, p in paint.items():
        cost = too_slow(p, size, alone.get(m) or alone.get(3 - m))
        if cost:
            out.append((m, p, cost))
    return out


# ---------- the runner ----------
def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser()
    ap.add_argument("exe")
    ap.add_argument("--src", default=str(HERE.parents[1]), help="the pc folder the app was built from (its choices, its stand-in)")
    ap.add_argument("--sets", default="overlay,lyrics,extreme,cross")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--out", default=str(Path(tempfile.gettempdir()) / "netherflow-pairs"))
    ap.add_argument("--list", action="store_true", help="the sets only, nothing run")
    ap.add_argument("--only", default="", help="these runs of each set (numbers)")
    ap.add_argument("--shrink", action="store_true", help="each kind of failure cut down to the fewest choices")
    ap.add_argument("--quiet", type=float, default=15, help="minutes at most for the overlay's paint times measured again")
    ap.add_argument("--shrink-mins", type=float, default=40, help="minutes at most for cutting failures down")
    o = ap.parse_args()
    out = Path(o.out)
    out.mkdir(parents=True, exist_ok=True)
    S, every = sets(Src(o.src))
    plan = {}
    for name in o.sets.split(","):
        fixed, params = S[name]
        runs = [{k: v for k, v in r.items() if v != every[k].today} for r in min((pairwise(params, fixed, k) for k in range(16, 22)), key=len)]  # (the shortest of six tries)
        plan[name] = (fixed, runs)
        print("set %s: %d choices, %d runs (fixed %s)" % (name, len(params), len(runs), fixed or "-"), flush=True)
        if o.list:
            for c in params:
                print("   ", c)
    (out / "sets.json").write_text(json.dumps({n: {"fixed": f, "runs": r} for n, (f, r) in plan.items()}, indent=1, ensure_ascii=False), encoding="utf-8")
    if o.list:
        return 0
    sp, net = standin(Path(o.src), out)
    try:
        return run_all(o, out, plan, every, net, time.time())
    finally:
        sp.terminate()


def run_all(o, out, plan, every, net, t0):
    exe = str(Path(o.exe).resolve())
    only = {int(x) for x in o.only.split(",") if x}
    jobs = []
    for name, (fixed, runs) in plan.items():
        # (run 0 of each set: nothing changed, what its runs are measured against; the overlay's 900s: each of its
        # sizes alone, what its paint time is measured against. BOTH's sets: both moments in one start; the others: a
        # start a moment)
        extra = [(900 + k, {"Overlay size": v}) for k, v in enumerate(every["Overlay size"].values) if v != every["Overlay size"].today] if name == "overlay" else []
        for i, run in [(0, {})] + list(enumerate(runs, 1)) + extra:
            if not only or i in only or i == 0 or i >= 900:
                jobs += [(name, i, ms, fixed, run) for ms in ([(1, 2)] if name in BOTH else [(1,), (2,)])]

    def one(j, again=""):
        name, i, ms, fixed, run = j
        base = out / name / ("%03d%s" % (i, again))
        base.parent.mkdir(parents=True, exist_ok=True)
        s = start(exe, net, every, fixed, run, ms, base)
        bad, paint = problems(s, {**fixed, **run})
        return [name, i, s["tag"], run, bad, paint, s, j]

    done = []
    with concurrent.futures.ThreadPoolExecutor(o.jobs) as pool:
        for r in pool.map(one, jobs):
            done.append(r)
            name, i, tag, run, bad, paint, s, _ = r
            print("%s %3d %s  %s%s%s  %.0f s" % (name, i, tag, "ok" if not bad else "%d problems: %s" % (len(bad), bad[0][0]), "".join("  paint %.2f ms" % p for p in paint.values()),
                                                 "  (twice)" if s["tries"] > 1 else "", time.time() - t0), flush=True)
    # (the overlay's paint time, a wall clock's: on a busy PC one paint of 1 ms takes 60 at random — measured again, a
    # start at a time: the sizes alone first, then where it looked far over its size's alone, the worst first, each
    # till it's not or it has been so three times; as long as --quiet minutes allow, what's left said so)
    for d in done:
        d.append(0)
    t1 = time.time()
    for d in [d for d in done if set(d[3]) <= {"Overlay size"} and d[5]]:
        for k in range(2):
            p2 = one(d[7], "-quiet%d" % k)[5]
            d[5] = {m: min(v, p2.get(m, v)) for m, v in d[5].items()}
    alone = alone_of(done, every)
    ratio = lambda d: max((p / c for _, p, c in slow_at(d[5], {**plan[d[0]][0], **d[3]}, alone, every)), default=0)
    def settle(d):  # (two side by side: a busy PC's own load is the most of it, ours far less)
        while ratio(d) and d[8] < 2 and time.time() - t1 < o.quiet * 60:
            d[8] += 1
            p2 = one(d[7], "-quiet%d" % d[8])[5]
            d[5] = {m: min(v, p2.get(m, v)) for m, v in d[5].items()}
            print("%s %3d %s  paint measured again: %s  %.0f s" % (d[0], d[1], d[2], " ".join("%.2f ms" % p for p in d[5].values()), time.time() - t0), flush=True)

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        list(pool.map(settle, sorted([d for d in done if ratio(d)], key=ratio, reverse=True)))
    report = judge(done, every, plan)
    lines = ["pairs: %d starts in %.0f s (%s)" % (len(done), time.time() - t0, ", ".join("%s %d runs" % (n, len(r)) for n, (_, r) in plan.items()))]
    lines += report["lines"]
    if o.shrink and report["fails"]:
        lines += shrink(o, out, plan, every, net, report)
    (out / "report.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 1 if report["fails"] else 0


def judge(done, every, plan):
    """The runs' problems, less what the same set's start with nothing changed has too; paint times far over their
    size's alone."""
    base = {(d[0], d[2]): {(k, norm(w)) for k, w in d[4]} for d in done if d[1] == 0}
    alone = alone_of(done, every)
    fails, lines = [], []
    unsure = []
    for name, i, tag, run, bad, paint, s, _, again in done:
        new = [(k, w) for k, w in bad if (k, norm(w)) not in base.get((name, tag), set())]
        for m, p, cost in slow_at(paint, {**plan[name][0], **run}, alone, every):
            if again < 2:
                unsure.append("%s run %d, %s, moment %d: %.1f ms, %.1f ms at its size alone (measured %d times)" % (name, i, tag, m, p, cost, again + 1))
                continue
            new.append(("paint time", "at moment %d: %.1f ms to paint (the least of 3 starts), %.1f ms at its size alone" % (m, p, cost)))
        if new and i < 900:
            fails.append((name, i, tag, run, new, s))
    pre = {}
    for (name, tag), b in base.items():
        for k, w in b:
            pre.setdefault((name, k, w), []).append(tag)
    lines.append("the overlay's paint time alone (ms, by its size): %s" % (" | ".join("moment %d: %s" % (m, ", ".join("%g px %.2f" % kv for kv in sorted(by.items()))) for m, by in sorted(alone.items())) or "-"))
    if pre:
        lines.append("already so with nothing changed (not counted):")
        lines += ["   %s %s: %s: %s" % (n, ",".join(sorted(tags)), k, w) for (n, k, w), tags in sorted(pre.items())]
    if unsure:
        lines.append("the overlay's paint time far over its size's alone, not measured 3 times (no time left — the PC busy): %d" % len(unsure))
        lines += ["   " + u for u in unsure]
    lines.append("failing starts: %d" % len(fails))
    for name, i, tag, run, new, s in fails:
        lines.append("  %s run %d, %s: %s" % (name, i, tag, "; ".join(sorted({"%s: %s" % kw for kw in new}))[:900]))
        lines.append("      choices: %s" % (", ".join("%s=%s" % kv for kv in run.items()) or "none changed"))
        lines.append("      pictures: %s" % " ".join(str(p) for p in [s["png"], *s["opng"].values()]))
    return {"lines": lines, "fails": fails, "alone": alone, "unsure": unsure}


def shrink(o, out, plan, every, net, report):
    """Each kind of failure once: its run again as it was (a failure that doesn't come again said so, not cut down);
    then the fewest of its choices that still fail (halves, then quarters… dropped while it still fails), that again
    alone, and each of those choices alone (with the rows that show it) — a few kinds side by side, each a start at a
    time, as long as --shrink-mins allow."""
    exe = str(Path(o.exe).resolve())
    todo, seen, t0 = [], set(), time.time()
    for name, i, tag, run, new, s in report["fails"]:
        for kind, what in new:
            if (name, kind, norm(what)) not in seen:
                seen.add((name, kind, norm(what)))
                todo.append((len(todo), name, i, tag, run, kind, what))

    def one_kind(t):
        q, name, i, tag, run, kind, what = t
        fixed, ms = plan[name][0], tuple(int(c) for c in tag[1:])
        head = "  %s | %s: %s" % (name, kind, what[:300])
        if time.time() - t0 > o.shrink_mins * 60:
            return [head + " — not cut down (no time left)"]
        n = [0]

        def fails_with(r, step):
            n[0] += 1
            base = out / "shrink" / ("%s-%03d-k%02d-%02d-%s" % (name, i, q, n[0], step))
            base.parent.mkdir(parents=True, exist_ok=True)
            st = start(exe, net, every, fixed, r, ms, base)
            bad, paint = problems(st, {**fixed, **r})
            if kind == "paint time":  # (slow in two starts: the least of them, as a busy PC's are at random)
                if slow_at(paint, {**fixed, **r}, report["alone"], every):
                    p2 = problems(start(exe, net, every, fixed, r, ms, base.with_name(base.name + "-b")), {**fixed, **r})[1]
                    paint = {m: min(v, p2.get(m, v)) for m, v in paint.items()}
                return bool(slow_at(paint, {**fixed, **r}, report["alone"], every)), st
            return any(k == kind and (kind in ("fell over", "panic", "crash.log") or norm(w) == norm(what)) for k, w in bad), st

        again, st = fails_with(run, "again")
        if not again:
            return [head, "      its run again: passes — once only, not cut down (choices: %s)" % (", ".join("%s=%s" % kv for kv in run.items()) or "none changed")]
        items, parts = list(run.items()), 2
        while len(items) >= 2:
            size = -(-len(items) // parts)
            for k in range(0, len(items), size):
                trial = tidy(dict(items[:k] + items[k + size:]), every, fixed)
                if fails_with(trial, "less")[0]:
                    items, parts = list(trial.items()), max(parts - 1, 2)
                    break
            else:
                if parts >= len(items):
                    break
                parts = min(parts * 2, len(items))
        keep = dict(items)
        alone, st = fails_with(keep, "alone")
        each = []
        for k, v in keep.items():
            c, one = every[k], {k: v}
            w = c.when
            while w and w[0] not in fixed and w[0] in every:
                one[w[0]] = w[1]
                w = every[w[0]].when
            each.append("%s=%s: %s" % (k, v, "fails" if fails_with(one, "one")[0] else "ok"))
        return [head, "      fewest choices: %s | that again alone: %s" % (", ".join("%s=%s" % kv for kv in keep.items()) or "none (fails with nothing changed)", "fails" if alone else "passes (not every time)"),
                "      each alone: %s" % (" | ".join(each) or "-"), "      pictures: %s" % " ".join(str(p) for p in [st["png"], *st["opng"].values()])]

    lines = ["shrunk (each kind of failure once): %d kinds" % len(todo)]
    with concurrent.futures.ThreadPoolExecutor(max(1, min(o.jobs, 4))) as pool:
        for got in pool.map(one_kind, todo):
            lines += got
            print("\n".join(got), flush=True)
    return lines


if __name__ == "__main__":
    sys.exit(main())
