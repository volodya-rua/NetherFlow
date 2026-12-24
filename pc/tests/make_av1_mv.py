# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The tests' AV1 music video (Linux decodes AV1 alone: extreme/mv/lin.rs): pic-moving-1080.avif's frames, looped to
# about `secs` seconds, written as YouTube writes its video streams — a fragmented MP4, its index (sidx) after its moov,
# one part a loop (each from its key frame). No encoder needed.   python3 make_av1_mv.py <out.mp4> [secs]
import os, struct, sys


def boxes(b, o=0, e=None):
    e = len(b) if e is None else e
    while o + 8 <= e:
        n, t = struct.unpack(">I4s", b[o:o + 8])
        h = 8
        if n == 1:
            n, h = struct.unpack(">Q", b[o + 8:o + 16])[0], 16
        n = n or e - o
        yield t, o + h, o + n
        o += n


def kid(b, s, e, name):
    return next(((x, y) for t, x, y in boxes(b, s, e) if t == name), None)


def box(t, *parts):
    d = b"".join(parts)
    return struct.pack(">I4s", 8 + len(d), t) + d


def full(t, v, f, *parts):
    return box(t, struct.pack(">I", v << 24 | f), *parts)


src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "pic-moving-1080.avif"), "rb").read()
moov = kid(src, 0, len(src), b"moov")
trak = kid(src, *moov, b"trak")
mdia = kid(src, *trak, b"mdia")
mdhd = kid(src, *mdia, b"mdhd")
scale = struct.unpack(">I", src[mdhd[0] + 12:mdhd[0] + 16])[0]  # (mdhd v0: its timescale)
stbl = kid(src, *kid(src, *mdia, b"minf"), b"stbl")
stsd = kid(src, *stbl, b"stsd")
entry = src[stsd[0] + 8:stsd[1]]  # (its one sample entry, av01, as it is)
w, h = struct.unpack(">HH", entry[8 + 24:8 + 28])
stts = kid(src, *stbl, b"stts")
n_tts = struct.unpack(">I", src[stts[0] + 4:stts[0] + 8])[0]
durs = []
for k in range(n_tts):
    c, d = struct.unpack(">II", src[stts[0] + 8 + 8 * k:stts[0] + 16 + 8 * k])
    durs += [d] * c
stsz = kid(src, *stbl, b"stsz")
fixed, count = struct.unpack(">II", src[stsz[0] + 4:stsz[0] + 12])
sizes = [fixed] * count if fixed else list(struct.unpack(">%dI" % count, src[stsz[0] + 12:stsz[0] + 12 + 4 * count]))
stco = kid(src, *stbl, b"stco")
off = struct.unpack(">I", src[stco[0] + 8:stco[0] + 12])[0]  # (one chunk: all its frames one after another)
frames, at = [], off
for s in sizes:
    frames.append(src[at:at + s])
    at += s
loop = sum(durs)
secs = float(sys.argv[2]) if len(sys.argv) > 2 else 45
loops = max(1, round(secs * scale / loop))

ftyp = box(b"ftyp", b"iso5", struct.pack(">I", 512), b"iso5iso6mp41av01")
z = lambda n: b"\0" * n
matrix = struct.pack(">9I", 0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000)
mvhd = full(b"mvhd", 0, 0, z(8), struct.pack(">II", scale, 0), struct.pack(">IH", 0x10000, 0x100), z(10), matrix, z(24), struct.pack(">I", 2))
tkhd = full(b"tkhd", 0, 3, z(8), struct.pack(">I", 1), z(4), struct.pack(">I", 0), z(8), struct.pack(">hhHH", 0, 0, 0, 0), matrix, struct.pack(">II", w << 16, h << 16))
hdlr = full(b"hdlr", 0, 0, z(4), b"vide", z(12), b"VideoHandler\0")
stbl_new = box(b"stbl", full(b"stsd", 0, 0, struct.pack(">I", 1), entry), full(b"stts", 0, 0, z(4)), full(b"stsc", 0, 0, z(4)), full(b"stsz", 0, 0, z(8)), full(b"stco", 0, 0, z(4)))
minf = box(b"minf", full(b"vmhd", 0, 1, z(8)), box(b"dinf", full(b"dref", 0, 0, struct.pack(">I", 1), full(b"url ", 0, 1))), stbl_new)
mdia_new = box(b"mdia", full(b"mdhd", 0, 0, z(8), struct.pack(">II", scale, 0), struct.pack(">HH", 0x55c4, 0)), hdlr, minf)
mvex = box(b"mvex", full(b"trex", 0, 0, struct.pack(">IIIII", 1, 1, 0, 0, 0)))
moov_new = box(b"moov", mvhd, box(b"trak", tkhd, mdia_new), mvex)

parts = []
for k in range(loops):
    def moof(off):
        trun = full(b"trun", 0, 0x301, struct.pack(">Ii", len(frames), off), b"".join(struct.pack(">II", d, s) for d, s in zip(durs, sizes)))
        traf = box(b"traf", full(b"tfhd", 0, 0x020000, struct.pack(">I", 1)), full(b"tfdt", 1, 0, struct.pack(">Q", k * loop)), trun)
        return box(b"moof", full(b"mfhd", 0, 0, struct.pack(">I", k + 1)), traf)
    m = moof(0)
    m = moof(len(m) + 8)  # (its data just after it, in its mdat)
    parts.append(m + box(b"mdat", *frames))
refs = b"".join(struct.pack(">III", len(p), loop, 0x90000000) for p in parts)
sidx = full(b"sidx", 0, 0, struct.pack(">IIII", 1, scale, 0, 0), struct.pack(">HH", 0, len(parts)), refs)
with open(sys.argv[1], "wb") as f:
    f.write(ftyp + moov_new + sidx + b"".join(parts))
print("%s: %dx%d, %d frames a loop, %d loops, %.1f s" % (sys.argv[1], w, h, len(frames), loops, loops * loop / scale))
