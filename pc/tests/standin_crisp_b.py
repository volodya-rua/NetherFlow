# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The crisp-b part's stand-in (read in by standin.py): with CRISP_B=1 in its surroundings, every cover it serves is one
# sharp test picture, 600 across — rings that close in toward its corners (a zone plate: a picture squeezed badly shows
# them as false rings), stripes 4 to 12 pixels apart, checks, thin lines and a crisp disc — so a picture drawn too big
# or too small, or off the screen's pixels, shows. Without it: nothing of its own (the stand-in's own covers).
#
#   python standin_crisp_b.py <out.png> [<size>]     the same picture, written to a file (the comparisons' copy)
import math, os, struct, sys, zlib

N = 600


def cover(n=N):
    """The test picture at n across (its pattern made for 600: at another size it's the same picture, scaled)."""
    k = N / n
    rows = bytearray()
    for y in range(n):
        rows.append(0)
        for x in range(n):
            u, v = (x + 0.5) * k, (y + 0.5) * k  # (in the 600 picture's pixels)
            # the ground: a deep blue to magenta, corner to corner
            t = (u + v) / (2 * N)
            c = (27 + (194 - 27) * t, 31 + (24 - 31) * t, 94 + (91 - 94) * t)
            if u < 300 and v < 300:
                # the zone plate: rings closing in, 0.25 of a cycle a pixel at its rim (the 300 copy's finest)
                r2 = (u - 150) ** 2 + (v - 150) ** 2
                if r2 < 150 ** 2:
                    g = 127.5 + 127.5 * math.cos(math.pi * r2 / 600)
                    c = (g, g, g)
            elif v < 300:
                # stripes, upright then lying: 4, 6, 8 and 12 pixels a pair
                p = (4, 6, 8, 12)[int((u - 300) // 75)]
                on = (u if v < 150 else v) % p < p / 2
                c = (245, 240, 230) if on else (20, 18, 30)
            elif u < 300:
                # checks of 4 and 8, a grid of thin lines over the lower part
                s = 4 if u < 150 else 8
                on = (int(u // s) + int(v // s)) % 2 == 0
                c = (230, 200, 40) if on else (30, 30, 30)
                if v >= 450 and (u % 10 < 2 or v % 10 < 2):
                    c = (250, 250, 250)
            else:
                # a crisp red disc in a white ring, over thin diagonal lines
                d = math.hypot(u - 450, v - 450)
                if d < 100:
                    c = (220, 30, 40)
                elif d < 112:
                    c = (250, 250, 250)
                elif (u + v) % 8 < 2:
                    c = (250, 250, 250)
            rows += bytes(max(0, min(255, int(round(ch)))) for ch in c)
    chunk = lambda tag, data: struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b"")


if os.environ.get("CRISP_B") and __name__ != "__main__":
    SHARP = []

    def sharp(seed, n=160):  # (every cover: the test picture, made the first time it's asked for)
        if not SHARP:
            SHARP.append(cover())
        return SHARP[0]

    sys.modules["__main__"].picture = sharp


def route(h, me, host, path, q, sent, body):
    return None


if __name__ == "__main__":
    with open(sys.argv[1], "wb") as f:
        f.write(cover(int(sys.argv[2]) if len(sys.argv) > 2 else N))
