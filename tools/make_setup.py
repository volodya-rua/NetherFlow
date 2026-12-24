"""NetherFlow's installer from a build: make_setup.py <build folder> [--public]

Writes <build folder>/NetherFlow-Setup.exe = NetherFlow.exe's bytes + profile.txt's (when there is one, and not --public)
+ a 48-byte footer: the program's length, profile.txt's (little-endian, 8 bytes each), the version (16 bytes) and the
mark. NetherFlow finds the footer at its own end and opens its installer (pc/src/setup.rs)."""
import pathlib
import re
import struct
import sys

MARK = b"NetherFlowSetup1"

args = [a for a in sys.argv[1:] if not a.startswith("--")]
if len(args) != 1:
    sys.exit(__doc__)
build = pathlib.Path(args[0])
exe = (build / "NetherFlow.exe").read_bytes()
prof = build / "profile.txt"
prof = prof.read_bytes() if prof.exists() and "--public" not in sys.argv else b""
cargo = (pathlib.Path(__file__).resolve().parent.parent / "pc" / "Cargo.toml").read_text(encoding="utf-8")
version = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.M).group(1).encode()[:16]
out = build / "NetherFlow-Setup.exe"
out.write_bytes(exe + prof + struct.pack("<QQ16s", len(exe), len(prof), version) + MARK)
print(f"{out} ({len(exe) + len(prof) + 48:,} bytes{', with profile.txt' if prof else ''})")
