"""Fonts for zgx-text's kerning tests, every glyph a box. ZgxKernSpace has
three pairs: a comma kerned into the space after it (200 units closer), as SF
kerns its comma, full stop and ellipsis, and a hyphen and an en dash into an
"a" after them (150 closer), as DejaVu Sans kerns its hyphen into capitals.
ZgxKernBreak has the hyphen's and en dash's alone: no face kerning into a
space. ZgxKernComma has the comma's alone: a face kerning from no break. Run
with fontTools: python3 make_kern_space.py <dir>."""
import sys
from pathlib import Path
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def box(left, right, top):
    pen = TTGlyphPen(None)
    pen.moveTo((left, 0)); pen.lineTo((left, top)); pen.lineTo((right, top)); pen.lineTo((right, 0)); pen.closePath()
    return pen.glyph()


def build(family, kerns):
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder([".notdef", "space", "a", "comma", "hyphen", "endash"])
    fb.setupCharacterMap({0x20: "space", ord("a"): "a", ord(","): "comma", ord("-"): "hyphen", 0x2013: "endash"})
    empty = TTGlyphPen(None).glyph()
    fb.setupGlyf({".notdef": empty, "space": empty, "a": box(100, 900, 500), "comma": box(50, 250, 150),
                  "hyphen": box(50, 350, 300), "endash": box(50, 350, 300)})
    fb.setupHorizontalMetrics({".notdef": (500, 0), "space": (500, 0), "a": (1000, 0), "comma": (300, 0),
                               "hyphen": (400, 0), "endash": (400, 0)})
    fb.setupHorizontalHeader(ascent=900, descent=-100)
    fb.setupNameTable({"familyName": family, "styleName": "Regular", "uniqueFontIdentifier": family + "-Regular",
                       "fullName": family + " Regular", "psName": family + "-Regular"})
    fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
    fb.setupPost()
    addOpenTypeFeaturesFromString(fb.font, "feature kern { " + kerns + " } kern;")
    fb.save(Path(sys.argv[1]) / (family + ".ttf"))


build("ZgxKernSpace", "pos comma space -200; pos hyphen a -150; pos endash a -150;")
build("ZgxKernBreak", "pos hyphen a -150; pos endash a -150;")
build("ZgxKernComma", "pos comma space -200;")
