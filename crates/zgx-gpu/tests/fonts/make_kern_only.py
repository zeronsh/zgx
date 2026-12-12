"""A font that kerns by its `kern` table alone, no GPOS, for zgx-text's test
that such kerning still applies (harfrust makes a `kern` table's caches when
a plan first kerns by it): A and V are boxes 600 units wide, and the pair AV
kerns -200. Run with fontTools: python3 make_kern_only.py <dir>."""
import sys
from pathlib import Path
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0


def box():
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0)); pen.lineTo((50, 700)); pen.lineTo((550, 700)); pen.lineTo((550, 0)); pen.closePath()
    return pen.glyph()


family = "ZgxKernOnly"
fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder([".notdef", "space", "A", "V"])
fb.setupCharacterMap({0x20: "space", ord("A"): "A", ord("V"): "V"})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({".notdef": empty, "space": empty, "A": box(), "V": box()})
fb.setupHorizontalMetrics({".notdef": (500, 0), "space": (500, 0), "A": (600, 50), "V": (600, 50)})
fb.setupHorizontalHeader(ascent=900, descent=-100)
fb.setupNameTable({"familyName": family, "styleName": "Regular", "uniqueFontIdentifier": f"{family}-Regular",
                   "fullName": f"{family} Regular", "psName": f"{family}-Regular"})
fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
fb.setupPost()
kern = newTable("kern")
kern.version = 0
subtable = KernTable_format_0()
subtable.version = 0
subtable.coverage = 1
subtable.kernTable = {("A", "V"): -200}
kern.kernTables = [subtable]
fb.font["kern"] = kern
fb.save(Path(sys.argv[1]) / "ZgxKernOnly.ttf")
