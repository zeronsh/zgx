"""A font of one colour bitmap glyph (a CBDT strike at 100 ppem, U+E000):
a 50 by 40 pixel square in opaque red, its bearing 7 right and 33 up, for
zgx-gpu's tests of how a strike is scaled. Run with fontTools:
python3 make_strike_square.py <out.ttf>.

With --strike-only, ZgxStrikeOnly: the same square in a face of the strike
alone, no outlines (`glyf`), as Noto Color Emoji is, its advance 66 in the
strike where `hmtx` says 640 of 1000 (Noto's 136 at 109 ppem against
2550 of 2048), for the test that it advances by its strike. It maps the
square to U+1F600 (an emoji, shaped as one), not U+E000."""
import struct
import sys
import zlib
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import BitmapGlyphMetrics, C_B_D_T_, E_B_L_C_

PPEM, W, H, LEFT, TOP, ADVANCE = 100, 50, 40, 7, 33, 64
ONLY = "--strike-only" in sys.argv
NAME = "ZgxStrikeOnly" if ONLY else "ZgxStrikeSquare"
STRIKE_ADVANCE = 66 if ONLY else ADVANCE


def png(width, height, rgba):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
    rows = b"".join(b"\0" + bytes(rgba) * width for _ in range(height))
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


fb = FontBuilder(1000, isTTF=True)
order = [".notdef", "square"]
fb.setupGlyphOrder(order)
fb.setupCharacterMap({0x1F600 if ONLY else 0xE000: "square"})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({".notdef": empty, "square": empty})
fb.setupHorizontalMetrics({".notdef": (500, 0), "square": (ADVANCE * 10, 0)})
fb.setupHorizontalHeader(ascent=900, descent=-100)
fb.setupNameTable({"familyName": NAME, "styleName": "Regular", "uniqueFontIdentifier": f"{NAME}-Regular", "fullName": f"{NAME} Regular", "psName": f"{NAME}-Regular"})
fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
fb.setupPost()
font = fb.font

metrics = BitmapGlyphMetrics.SmallGlyphMetrics()
metrics.height, metrics.width = H, W
metrics.BearingX, metrics.BearingY, metrics.Advance = LEFT, TOP, STRIKE_ADVANCE
glyph = C_B_D_T_.cbdt_bitmap_format_17(b"", font)
glyph.metrics = metrics
glyph.imageData = png(W, H, (255, 0, 0, 255))

cbdt = newTable("CBDT")
cbdt.version = 3.0
cbdt.strikeData = [{"square": glyph}]
font["CBDT"] = cbdt

line = E_B_L_C_.SbitLineMetrics()
for name in ("ascender", "descender", "widthMax", "caretSlopeNumerator", "caretSlopeDenominator", "caretOffset", "minOriginSB", "minAdvanceSB", "maxBeforeBL", "minAfterBL", "pad1", "pad2"):
    setattr(line, name, 0)
line.ascender, line.descender, line.widthMax = 90, -10, W
size = E_B_L_C_.BitmapSizeTable()
size.hori, size.vert = line, line
size.ppemX = size.ppemY = PPEM
size.bitDepth, size.flags = 32, 1
size.colorRef = 0
size.startGlyphIndex = size.endGlyphIndex = 1
index = E_B_L_C_.eblc_index_sub_table_1(b"", font)
index.indexFormat, index.imageFormat = 1, 17
index.firstGlyphIndex = index.lastGlyphIndex = 1
index.names = ["square"]
strike = E_B_L_C_.Strike()
strike.bitmapSizeTable = size
strike.indexSubTables = [index]
cblc = newTable("CBLC")
cblc.version = 3.0
cblc.strikes = [strike]
font["CBLC"] = cblc
if ONLY:
    del font["glyf"], font["loca"]
    font["maxp"].tableVersion = 0x00005000
fb.save(sys.argv[-1])
