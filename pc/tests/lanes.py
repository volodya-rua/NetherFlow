# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
"""smoke.sh's runs side by side (from Git Bash):  python tests/lanes.py <the app> [part ...]
The general runs first (their profile is where every part starts), then each part in a folder, a shell and with a
stand-in of its own, seven at a time, the longest first; what failed once more, two at a time (a busy PC alone fails some:
no build, no emulator beside this). The logs stay in the folder it names."""
import concurrent.futures as cf
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # (a log to a file on Windows: its cp1252 has no ◌)

PC = pathlib.Path(__file__).resolve().parent.parent
EXE = pathlib.Path(sys.argv[1]).resolve().as_posix()
T = pathlib.Path(tempfile.mkdtemp(prefix="nf-lanes-"))
SRC = (PC / "smoke.sh").read_text(encoding="utf-8")
GO = '    echo "ok $n: $acts"\n}\n'
LAST = 'for f in tests/smoke-${ONLY:-*}.sh; do [ -f "$f" ] && . "$f"; done'
assert SRC.count(GO) == SRC.count(LAST) == 1, "smoke.sh has changed: see here"
STAND = SRC.index('python tests/standin.py "$T/port"')
STAND = SRC[STAND : SRC.index("\n", SRC.index('NET="--net', STAND)) + 1]
SEED = (T / "seed").as_posix()


def run(part, name):
    """One part (or the general runs, "core") on a copy of the tests: did it end well."""
    d, t0 = T / name, time.time()
    shutil.copytree(PC / "tests", d / "tests")
    if part == "core":
        s = SRC[: SRC.index(LAST)] + f'cp -r "$T/p" "{SEED}"\n'
    else:
        s = SRC[: SRC.index(GO) + len(GO)] + STAND + f'cp -r "{SEED}" "$T/p"\n. tests/smoke-{part}.sh\nexit 0\n'  # (a part's checks fail by their own exit 1; its last line's status isn't one: smoke.sh reads it in a loop)
    (d / "smoke.sh").write_text(s, encoding="utf-8", newline="\n")
    log = T / f"{name}.log"
    with open(log, "wb") as f:
        ok = subprocess.run([shutil.which("bash"), "smoke.sh"], cwd=d, stdout=f, stderr=f, env={**os.environ, "EXE": EXE, "MAKE_SETUP": (PC.parent / "tools/make_setup.py").as_posix()}).returncode == 0
    why = next((x for x in log.read_text(encoding="utf-8", errors="replace").splitlines() if x.startswith("FAILED")), "") if not ok else ""
    print(f"{'ok' if ok else 'FAILED'} {name} {time.time() - t0:.0f} s {why[:200]}", flush=True)
    return ok


def long(part):
    """A part's own seconds, from its runs' (go "..." <seconds>)."""
    return -sum(float(x) for x in re.findall(r'^\s*(?:T=\S+ )?go ".*?" ([\d.]+)', (PC / f"tests/smoke-{part}.sh").read_text(encoding="utf-8"), re.M))


parts = sys.argv[2:] or [p.stem[6:] for p in (PC / "tests").glob("smoke-*.sh") if p.stem != "smoke-monkey"]
print(T, flush=True)
if not run("core", "core"):
    sys.exit("the general runs failed")
with cf.ThreadPoolExecutor(7) as x:
    todo = sorted(parts, key=long)
    bad = [p for p, ok in zip(todo, x.map(lambda p: run(p, p), todo)) if not ok]
with cf.ThreadPoolExecutor(2) as x:
    bad = [p for p, ok in zip(bad, x.map(lambda p: run(p, f"{p}-again"), bad)) if not ok]
sys.exit(f"FAILED: {' '.join(bad)}" if bad else print(f"all {len(parts)} parts as expected"))
