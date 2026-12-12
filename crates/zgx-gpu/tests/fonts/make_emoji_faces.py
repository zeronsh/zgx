"""Fonts for zgx-gpu's emoji presentation tests: ZgxEmojiOutline, plain
outlines for 😀 (U+1F600), ✅ (U+2705) and `A`, as DejaVu Sans has them;
ZgxEmojiColor, the two emoji in COLR v0 colour, as an emoji font has them;
and ZgxEmojiLetters, `A` alone. Run with fontTools:
python3 make_emoji_faces.py <dir>."""
import os
import sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.colorLib.builder import buildCOLR, buildCPAL


def square(lo, hi):
    pen = TTGlyphPen(None)
    pen.moveTo((lo, lo)); pen.lineTo((lo, hi)); pen.lineTo((hi, hi)); pen.lineTo((hi, lo)); pen.closePath()
    return pen.glyph()


def build(name, color, path, letters_only=False):
    fb = FontBuilder(1000, isTTF=True)
    glyphs = [".notdef", "A", "face", "check"] + (["face.layer", "check.layer"] if color else [])
    fb.setupGlyphOrder(glyphs)
    cmap = {} if letters_only else {0x1F600: "face", 0x2705: "check"}
    if not color:
        cmap[0x41] = "A"
    fb.setupCharacterMap(cmap)
    empty = TTGlyphPen(None).glyph()
    fb.setupGlyf({g: (empty if g == ".notdef" else square(0, 700)) for g in glyphs})
    fb.setupHorizontalMetrics({g: (500 if g == ".notdef" else 800, 0) for g in glyphs})
    fb.setupHorizontalHeader(ascent=900, descent=-100)
    fb.setupNameTable({"familyName": name, "styleName": "Regular", "uniqueFontIdentifier": f"{name}-Regular", "fullName": f"{name} Regular", "psName": f"{name}-Regular"})
    fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
    fb.setupPost()
    if color:
        fb.font["COLR"] = buildCOLR({"face": [("face.layer", 0)], "check": [("check.layer", 0)]})
        fb.font["CPAL"] = buildCPAL([[(1.0, 0.8, 0.0, 1.0)]])
    fb.save(path)


build("ZgxEmojiOutline", False, os.path.join(sys.argv[1], "ZgxEmojiOutline.ttf"))
build("ZgxEmojiColor", True, os.path.join(sys.argv[1], "ZgxEmojiColor.ttf"))
build("ZgxEmojiLetters", False, os.path.join(sys.argv[1], "ZgxEmojiLetters.ttf"), letters_only=True)
