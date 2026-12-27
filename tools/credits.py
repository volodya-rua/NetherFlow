#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The Rust crates the app is built from, a file a platform, with their licences' texts: what About › Licenses opens
# (pc/assets/about/licenses/crates-<platform>.txt) and NOTICE points to. Offline, and the same at every run: the crates
# that platform's build compiles in, as cargo itself resolves them from pc/Cargo.lock (`cargo tree`: never a crate used
# only while building — a build-dependency, a proc-macro and what only it uses — nor a dev-dependency; `cargo metadata`
# unites every platform's features, and lists a few that aren't built), each one's licence as `cargo metadata` has it,
# and its text from cargo's own copy of the crate (~/.cargo/registry/src). A crate offering a choice ("A OR B") is used
# under the first of PREFER that it has the text of; one under "A AND B" under both. A text is never made up: a crate
# whose package has none takes its repository's (another crate of the same repository that has it), or, for a licence
# with no names in its text (STANDARD), the licence's own text from the licenses folder — each said in the file and
# printed here; any other is printed as missing.
#
#   python tools/credits.py            the files for the platforms the app ships on (Windows, Linux, Android)
#   python tools/credits.py test       its own checks
import json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PC = ROOT / "pc"
OUT = PC / "assets" / "about" / "licenses"
VENDOR = PC / "vendor"  # (copies of others' crates, changed by NetherFlow: built in through [patch], listed as theirs)
PLATFORMS = {"windows": ("Windows", "x86_64-pc-windows-msvc"), "linux": ("Linux", "x86_64-unknown-linux-gnu"), "android": ("Android", "aarch64-linux-android")}
SHIPS = ["windows", "linux", "android"]
# (a choice: the first of these whose text the crate has; a GPL never, when there's another)
PREFER = ["MIT", "Apache-2.0", "ISC", "BSD-3-Clause", "BSD-2-Clause", "Zlib", "0BSD", "Unlicense", "Unicode-3.0", "BSL-1.0", "CDLA-Permissive-2.0", "MPL-2.0"]
# the licences with no names in their texts: a crate under one, its package without the text, takes the licence's own
STANDARD = {"Apache-2.0": "Apache-2.0.txt", "MPL-2.0": "MPL-2.0.txt", "BSL-1.0": "BSL-1.0.txt"}
# (texts besides a crate's own licence files: its words on which part is whose, its parts' licences in folders of their own)
EXTRA = {
    "ring": ["LICENSE", "src/polyfill/once_cell/LICENSE-APACHE", "src/polyfill/once_cell/LICENSE-MIT"],
    # the faces egui's default_fonts builds in: Hack, Ubuntu Light, egui-icons (Noto Emoji, its OFL.txt: only with
    # monochrome_emoji_fonts, not turned on)
    "epaint_default_fonts": ["fonts/Hack-Regular.txt", "fonts/UFL.txt", "fonts/emoji-icon-font-mit-license.txt"],
}
# (assembly built in on one platform only, Cargo.toml's "asm", with names its package's LICENSE doesn't carry)
BUILT_IN = {("linux", "rav1d"): ["rav1d-asm.txt"]}
# a crate whose licence names more than the app builds in of it: what it's used under as built (its EXTRA texts beside
# that), and why
AS_BUILT = {
    "epaint_default_fonts": ("MIT OR Apache-2.0", "as built: its code under MIT OR Apache-2.0, and its faces each under its own "
                             "licence, with their texts as its package has them — Hack (MIT and the Bitstream Vera License), Ubuntu "
                             "Light (the Ubuntu Font Licence 1.0), egui-icons (MIT, from emoji-icon-font); its OFL-1.1 face, Noto "
                             "Emoji, is built in only with egui's monochrome_emoji_fonts, which the app doesn't turn on"),
}
# a licence's text, by words only it has (in lower case, its spaces as one, no comment marks)
SIGNS = {
    "Apache-2.0": r"terms and conditions for use, reproduction, and distribution",
    "MIT": r"obtaining a copy of this software and associated documentation files",
    "ISC": r"permission to use, copy, modify, and(/or)? distribute this software for any purpose with or without fee is hereby granted, provided that",
    "0BSD": r"for any purpose with or without fee is hereby granted\. the software is provided",
    "BSD-3-Clause": r"redistribution and use in source and binary forms.*neither the name",
    "BSD-2-Clause": r"redistribution and use in source and binary forms",
    "Zlib": r"altered source versions must be plainly marked",
    "Unicode-3.0": r"unicode license v3",
    "BSL-1.0": r"boost software license",
    "MPL-2.0": r"mozilla public license version 2\.0",
    "CDLA-Permissive-2.0": r"community data license agreement - permissive - version 2\.0",
    "Unlicense": r"this is free and unencumbered software released into the public domain",
    "CC0-1.0": r"creative commons legal code cc0 1\.0 universal",
    "OFL-1.1": r"sil open font license version 1\.1",
    "Ubuntu-font-1.0": r"ubuntu font licence version 1\.0",
    "Bitstream-Vera": r"bitstream vera license",
}
LICENCE_FILE = re.compile(r"(?i)^(licen[cs]e|copying|notice|unlicense)")


def norm(text):
    text = re.sub(r"(?m)^[ \t]*(//+|#+|\*)[ \t]?", "", text)
    return " ".join(text.lower().split())


def kinds(text):
    n = norm(text)
    found = {k for k, sign in SIGNS.items() if re.search(sign, n)}
    if "BSD-3-Clause" in found:
        found.discard("BSD-2-Clause")
    return found


def options(expr):
    """A licence expression → its choices, each the licences all needed: "(MIT OR Apache-2.0) AND Unicode-3.0" →
    [["MIT", "Unicode-3.0"], ["Apache-2.0", "Unicode-3.0"]] ("/" is an older OR)."""
    toks = re.findall(r"[()]|[^\s()]+", expr.replace("/", " OR "))
    at = 0

    def one():
        nonlocal at
        t = toks[at]
        at += 1
        if t == "(":
            alts = any_of()
            at += 1  # (its ")")
            return alts
        if at < len(toks) and toks[at] == "WITH":
            at += 2
            return [[f"{t} WITH {toks[at - 1]}"]]
        return [[t]]

    def all_of():
        nonlocal at
        alts = one()
        while at < len(toks) and toks[at] == "AND":
            at += 1
            more = one()
            alts = [a + b for a in alts for b in more]
        return alts

    def any_of():
        nonlocal at
        alts = all_of()
        while at < len(toks) and toks[at] == "OR":
            at += 1
            alts += all_of()
        return alts

    return any_of()


def rank(lid):
    return PREFER.index(lid) if lid in PREFER else 99 if lid.startswith(("GPL", "LGPL", "AGPL")) else 50


def cargo(*args):
    out = subprocess.run(["cargo", *args, "--offline"], cwd=PC, capture_output=True, text=True, encoding="utf-8")
    if out.returncode:
        sys.exit(out.stderr)
    return out.stdout


def shipped(triple, packages):
    """The crates a build for `triple` compiles in (normal dependencies, none behind a proc-macro), from `packages`
    (cargo metadata's); NetherFlow's own (path) crates left out, but not a copy of another's in pc/vendor."""
    tree = cargo("tree", "--target", triple, "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
    built = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    order = lambda p: (p["name"], [int(x) if x.isdigit() else x for x in re.split(r"[.+-]", p["version"])])
    theirs = lambda p: p.get("source") or VENDOR in Path(p["manifest_path"]).parents
    return sorted((p for p in packages if theirs(p) and (p["name"], "v" + p["version"]) in built), key=order)


class Crate:
    def __init__(self, p):
        self.name, self.version, self.expr = p["name"], p["version"], p.get("license") or ""
        self.repo = (p.get("repository") or "").rstrip("/").removesuffix(".git")
        self.dir = Path(p["manifest_path"]).parent
        self.vendored = not p.get("source")  # (NetherFlow's changed copy: shipped() takes no other path crate)
        files = sorted(f for f in self.dir.iterdir() if f.is_file() and LICENCE_FILE.match(f.name))
        self.texts = [f.read_text(encoding="utf-8", errors="replace") for f in files]
        self.extra = [(self.dir / n).read_text(encoding="utf-8") for n in EXTRA.get(self.name, []) if (self.dir / n).is_file()]

    def __str__(self):
        return f"{self.name} {self.version}"

    def own(self, lid):
        return [t for t in self.texts if lid in kinds(t)]


def resolve(c, lid, crates):
    """A licence's text(s) for a crate, and what to say of them if they aren't from its own package; None: there are none."""
    if own := c.own(lid):
        return own, ""
    for o in crates:
        if o is not c and c.repo and o.repo.lower() == c.repo.lower() and (own := o.own(lid)):
            return own, f"its package has no licence file: {o}'s, from the same repository"
    if lid in STANDARD:
        return [(OUT / STANDARD[lid]).read_text(encoding="utf-8")], "its package has no licence file: the licence's own text"
    return None


def choose(c, crates):
    """The licences a crate is used under, each with its text(s) and note: [(licence, [text], note)]; None: no choice of
    its has every text."""
    expr = AS_BUILT[c.name][0] if c.name in AS_BUILT else c.expr
    for alt in sorted(options(expr), key=lambda a: sorted(rank(x) for x in a)) if expr else []:
        got = [(lid, *r) for lid in alt if (r := resolve(c, lid, crates))]
        if len(got) == len(alt):
            return got
    return None


def write(platform, crates):
    name, triple = PLATFORMS[platform]
    groups, rows, missing, said = {}, [], [], {}  # (groups: a text's words → [licence, text, its crates])
    for c in crates:
        got = choose(c, crates)
        if got is None:
            missing.append(c)
            rows.append(f"{c} · {c.expr or 'no licence named'} · NO LICENCE TEXT FOUND")
            continue
        texts = [(lid, t) for lid, ts, _ in got for t in ts] + [(" AND ".join(sorted(kinds(t))) or "its own words on its licences", t)
                                                     for t in c.extra + [(OUT / n).read_text(encoding="utf-8") for n in BUILT_IN.get((platform, c.name), [])]]
        gs = {}
        for lid, t in texts:
            g = groups.setdefault(norm(t), [lid, t.strip("\n"), []])
            gs[id(g)] = g
        for g in gs.values():
            g[2].append(str(c))
        notes = [AS_BUILT[c.name][1]] if c.name in AS_BUILT else []
        notes += [f"MODIFIED: NetherFlow's own copy, pc/vendor/{c.dir.name}, built in in place of crates.io's; what changed: NOTICE"] if c.vendored else []
        notes += [f"{lid}: {note}" if len(got) > 1 else note for lid, _, note in got if note]
        for n in notes:
            said.setdefault(n, []).append(str(c))
        rows.append((c, " AND ".join(lid for lid, _, _ in got), list(gs), notes))
    order = sorted(groups.values(), key=lambda g: (rank(g[0]), g[2][0]))
    num = {id(g): k + 1 for k, g in enumerate(order)}
    lines = [
        f"NetherFlow for {name}: the Rust crates built into it, and their licences",
        "",
        f"NetherFlow's {name} app is built with {len(crates)} crates (Rust libraries) made by other people. Each is listed",
        "below with its version, the licence it is published under, the one NetherFlow uses it under where it offers a",
        "choice (A OR B), and the numbers of the licence texts that go with it; after the list, each text once, with",
        "the crates it covers. NetherFlow's own code is under the GNU GPL v3 with additional terms: see LICENSE and NOTICE.",
        "",
        "Every crate's source code is published on crates.io, at https://crates.io/crates/<name>/<version>.",
        f"Made by NetherFlow's tools/credits.py from Cargo.lock: every crate cargo compiles into the app for {triple},",
        "and none of those it uses only while building it.",
        "",
        "",
        "THE CRATES",
        "",
    ]
    for r in rows:
        if isinstance(r, str):
            lines.append(r)
            continue
        c, used, refs, notes = r
        line = f"{c} · {c.expr}" + ("" if c.expr == used else f" → {used}") + " " + " ".join(f"[{num[i]}]" for i in refs)
        if used == "MPL-2.0":
            line += f" · its source code: {c.repo or 'crates.io'}, and as published: https://crates.io/crates/{c.name}/{c.version}"
        lines.append(line + "".join(f" ({n})" for n in notes))
    lines += ["", "", "THE LICENCE TEXTS"]
    for g in order:
        lines += ["", "", "=" * 100, f"[{num[id(g)]}] {g[0]}, for: " + ", ".join(g[2]), "=" * 100, "", g[1]]
    out = OUT / f"crates-{platform}.txt"
    out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{name}: {len(crates)} crates, {len(order)} licence texts, in {out.relative_to(ROOT).as_posix()}")
    for note, names in said.items():
        print(f"   {note}: {', '.join(names)}")
    for c in missing:
        print(f"   MISSING: no licence text for {c} ({c.expr or 'no licence named'})")
    return missing


def test():
    assert options("MIT") == [["MIT"]]
    assert options("MIT/Apache-2.0") == [["MIT"], ["Apache-2.0"]]
    assert options("(MIT OR Apache-2.0) AND Unicode-3.0") == [["MIT", "Unicode-3.0"], ["Apache-2.0", "Unicode-3.0"]]
    assert options("(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0") == [["MIT", "OFL-1.1", "Ubuntu-font-1.0"], ["Apache-2.0", "OFL-1.1", "Ubuntu-font-1.0"]]
    assert options("Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT") == [["Apache-2.0 WITH LLVM-exception"], ["Apache-2.0"], ["MIT"]]
    assert options("Apache-2.0 AND ISC") == [["Apache-2.0", "ISC"]]
    # (a GPL is the last choice; MIT before Apache)
    assert sorted(options("Apache-2.0 OR GPL-2.0-only"), key=lambda a: sorted(rank(x) for x in a))[0] == ["Apache-2.0"]
    assert sorted(options("Apache-2.0 OR MIT"), key=lambda a: sorted(rank(x) for x in a))[0] == ["MIT"]
    assert kinds("Permission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files") == {"MIT"}
    assert kinds("// Permission to use, copy, modify, and/or distribute this software for any\n// purpose with or without fee is hereby granted, provided that the above") == {"ISC"}
    assert kinds("Redistribution and use in source and binary forms ... 3. Neither the name of") == {"BSD-3-Clause"}
    assert kinds("Redistribution and use in source and binary forms ... 2. Redistributions in binary form") == {"BSD-2-Clause"}
    assert kinds("UNICODE LICENSE V3 ... Permission is hereby granted, free of charge, to any person obtaining a copy of data files") == {"Unicode-3.0"}
    assert kinds("UBUNTU FONT LICENCE Version 1.0") == {"Ubuntu-font-1.0"} and kinds("BITSTREAM VERA LICENSE") == {"Bitstream-Vera"}
    # (a crate's licence as built: egui's faces, without the one face the app doesn't build in)
    assert all(options(e) for e, _ in AS_BUILT.values())
    print("credits.py: its checks pass")


def main(args):
    if args == ["test"]:
        return test()
    bad = [p for p in args if p not in PLATFORMS]
    if bad:
        sys.exit(f"not a platform: {' '.join(bad)} (one of {', '.join(PLATFORMS)})")
    packages, missing = json.loads(cargo("metadata", "--format-version", "1"))["packages"], []
    for platform in SHIPS + [p for p in args if p not in SHIPS]:
        missing += write(platform, [Crate(p) for p in shipped(PLATFORMS[platform][1], packages)])
    sys.exit(1 if missing else 0)


if __name__ == "__main__":
    main(sys.argv[1:])
