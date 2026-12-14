"""A font for zgx-text's kerning test: every glyph a box, and one pair, a
comma kerned into the space after it (200 units closer), as SF kerns its
comma, full stop and ellipsis. Run with fontTools: python3 make_kern_space.py <dir>."""
import sys
from pathlib import Path
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def box(left, right, top):
    pen = TTGlyphPen(None)
    pen.moveTo((left, 0)); pen.lineTo((left, top)); pen.lineTo((right, top)); pen.lineTo((right, 0)); pen.closePath()
    return pen.glyph()


fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder([".notdef", "space", "a", "comma"])
fb.setupCharacterMap({0x20: "space", ord("a"): "a", ord(","): "comma"})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({".notdef": empty, "space": empty, "a": box(100, 900, 500), "comma": box(50, 250, 150)})
fb.setupHorizontalMetrics({".notdef": (500, 0), "space": (500, 0), "a": (1000, 0), "comma": (300, 0)})
fb.setupHorizontalHeader(ascent=900, descent=-100)
fb.setupNameTable({"familyName": "ZgxKernSpace", "styleName": "Regular", "uniqueFontIdentifier": "ZgxKernSpace-Regular",
                   "fullName": "ZgxKernSpace Regular", "psName": "ZgxKernSpace-Regular"})
fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
fb.setupPost()
addOpenTypeFeaturesFromString(fb.font, "feature kern { pos comma space -200; } kern;")
fb.save(Path(sys.argv[1]) / "ZgxKernSpace.ttf")
