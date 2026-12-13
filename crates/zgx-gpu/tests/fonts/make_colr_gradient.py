"""A font of colour glyphs for zgx-gpu's tests. U+E000 in both COLR formats:
in COLR v1, a square filled with a linear gradient from opaque red at its
left edge to opaque blue at its right; in COLR v0, the same square in opaque
green. A renderer that draws v1 draws the gradient (as Chrome does), one
that reads only v0 the green. U+E001 in COLR v1 alone: the square filled
with a sweep gradient about its centre, red at 0 degrees (to the right),
blue at 45 and green from 90 on (counter-clockwise, y up, as the spec has
it), padded. Run with fontTools: python3 make_colr_gradient.py <out.ttf>."""
import sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.colorLib.builder import buildCOLR, buildCPAL, populateCOLRv0
from fontTools.ttLib.tables import otTables as ot


def square(lo, hi):
    pen = TTGlyphPen(None)
    pen.moveTo((lo, lo)); pen.lineTo((lo, hi)); pen.lineTo((hi, hi)); pen.lineTo((hi, lo)); pen.closePath()
    return pen.glyph()


fb = FontBuilder(1000, isTTF=True)
order = [".notdef", "square", "square.layer", "sweep"]
fb.setupGlyphOrder(order)
fb.setupCharacterMap({0xE000: "square", 0xE001: "sweep"})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({".notdef": empty, "square": square(0, 800), "square.layer": square(0, 800), "sweep": square(0, 800)})
fb.setupHorizontalMetrics({".notdef": (500, 0), "square": (1000, 0), "square.layer": (1000, 0), "sweep": (1000, 0)})
fb.setupHorizontalHeader(ascent=900, descent=-100)
fb.setupNameTable({"familyName": "ZgxColrGradient", "styleName": "Regular", "uniqueFontIdentifier": "ZgxColrGradient-Regular", "fullName": "ZgxColrGradient Regular", "psName": "ZgxColrGradient-Regular"})
fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
fb.setupPost()
gradient = {
    "Format": ot.PaintFormat.PaintGlyph,
    "Glyph": "square.layer",
    "Paint": {
        "Format": ot.PaintFormat.PaintLinearGradient,
        "ColorLine": {
            "Extend": "pad",
            "ColorStop": [
                {"StopOffset": 0.0, "PaletteIndex": 0, "Alpha": 1.0},
                {"StopOffset": 1.0, "PaletteIndex": 1, "Alpha": 1.0},
            ],
        },
        "x0": 0, "y0": 0, "x1": 800, "y1": 0, "x2": 0, "y2": 800,
    },
}
sweep = {
    "Format": ot.PaintFormat.PaintGlyph,
    "Glyph": "square.layer",
    "Paint": {
        "Format": ot.PaintFormat.PaintSweepGradient,
        "ColorLine": {
            "Extend": "pad",
            "ColorStop": [
                {"StopOffset": 0.0, "PaletteIndex": 0, "Alpha": 1.0},
                {"StopOffset": 0.5, "PaletteIndex": 1, "Alpha": 1.0},
                {"StopOffset": 1.0, "PaletteIndex": 2, "Alpha": 1.0},
            ],
        },
        "centerX": 400, "centerY": 400, "startAngle": 0, "endAngle": 90,
    },
}
# Both formats for the one glyph: v1's paint, and v0's layers beside it.
colr = buildCOLR({"square": gradient, "sweep": sweep}, version=1)
populateCOLRv0(colr.table, {"square": [("square.layer", 2)]})
fb.font["COLR"] = colr
fb.font["CPAL"] = buildCPAL([[(1.0, 0.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0), (0.0, 1.0, 0.0, 1.0)]])
fb.save(sys.argv[1])
