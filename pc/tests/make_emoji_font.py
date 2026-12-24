# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The tests' own emoji font (tests/emoji-test.ttf): a tiny colour font of pictures (sbix), each emoji a plain square of
# one bright colour — 😀 ❤ 🎵 🔥 ⭐ magenta — so a screenshot shows it was drawn from this font. Made here, never
# downloaded: python tests/make_emoji_font.py <out.ttf> [svg] (svg: an SVG-only one, which the app must refuse).
import io, sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from PIL import Image

out, svg = sys.argv[1], len(sys.argv) > 2 and sys.argv[2] == "svg"
cps = [0x1F600, 0x2764, 0x1F3B5, 0x1F525, 0x2B50]
names = [".notdef"] + [f"u{c:X}" for c in cps]
fb = FontBuilder(2048, isTTF=True)
fb.setupGlyphOrder(names)
fb.setupCharacterMap({c: f"u{c:X}" for c in cps})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({n: empty for n in names})
fb.setupHorizontalMetrics({n: (2048, 0) for n in names})
fb.setupHorizontalHeader(ascent=1638, descent=-410)
fb.setupNameTable({"familyName": "NF Test Emoji", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=1638, sTypoDescender=-410, usWinAscent=1638, usWinDescent=410)
fb.setupPost()
if svg:
    t = newTable("SVG ")
    t.docList = [(f'<svg xmlns="http://www.w3.org/2000/svg"><rect id="glyph{i}" width="2048" height="-2048" fill="#ff00ff"/></svg>', i, i) for i in range(1, len(names))]
    fb.font["SVG "] = t
else:
    from fontTools.ttLib.tables.sbixStrike import Strike
    from fontTools.ttLib.tables.sbixGlyph import Glyph
    def png():
        b = io.BytesIO()
        Image.new("RGBA", (64, 64), (255, 0, 255, 255)).save(b, "PNG")
        return b.getvalue()
    t = newTable("sbix")
    t.version, t.flags = 1, 1
    s = Strike(ppem=64, resolution=72)
    for n in names[1:]:
        s.glyphs[n] = Glyph(glyphName=n, graphicType="png ", originOffsetX=0, originOffsetY=0, imageData=png())
    t.strikes = {64: s}
    fb.font["sbix"] = t
fb.save(out)
