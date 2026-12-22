"""A font for zgx-text's caret tests: Devanagari's ह and the vowel sign ि,
which follows it in the text but is drawn before it (HarfBuzz's Indic
shaper reorders it), so the cluster "हि" is two glyphs, its first character's
drawn second. Boxes of their own widths: ि 300 units, ह 600. Run with
fontTools: python3 make_deva.py <dir>."""
import sys
from pathlib import Path
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def box(width):
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0)); pen.lineTo((50, 700)); pen.lineTo((width - 50, 700)); pen.lineTo((width - 50, 0))
    pen.closePath()
    return pen.glyph()


fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder([".notdef", "space", "ha", "isign"])
fb.setupCharacterMap({0x20: "space", 0x939: "ha", 0x93F: "isign"})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({".notdef": empty, "space": empty, "ha": box(600), "isign": box(300)})
fb.setupHorizontalMetrics({".notdef": (500, 0), "space": (300, 0), "ha": (600, 0), "isign": (300, 0)})
fb.setupHorizontalHeader(ascent=900, descent=-100)
fb.setupNameTable({"familyName": "ZgxDeva", "styleName": "Regular", "uniqueFontIdentifier": "ZgxDeva-Regular",
                   "fullName": "ZgxDeva Regular", "psName": "ZgxDeva-Regular"})
fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
fb.setupPost()
fb.save(Path(sys.argv[1]) / "ZgxDeva.ttf")
