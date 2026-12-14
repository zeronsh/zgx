"""A font of one colour bitmap glyph (a CBDT strike at 100 ppem, U+E000):
64 by 64 pixels, its first 13 columns opaque red and the rest clear, its
bearing 0 right and 56 up, for zgx-gpu's test of which mipmap level a
strike is scaled from (the edge falls inside both 4- and 8-pixel blocks).
Run with fontTools: python3 make_strike_edge.py <out.ttf>."""
import struct
import sys
import zlib
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import BitmapGlyphMetrics, C_B_D_T_, E_B_L_C_

PPEM, W, H, LEFT, TOP, ADVANCE, RED = 100, 64, 64, 0, 56, 64, 13


def png(width, height, red):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
    row = bytes((255, 0, 0, 255)) * red + bytes(4) * (width - red)
    rows = b"".join(b"\0" + row for _ in range(height))
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


fb = FontBuilder(1000, isTTF=True)
order = [".notdef", "edge"]
fb.setupGlyphOrder(order)
fb.setupCharacterMap({0xE000: "edge"})
empty = TTGlyphPen(None).glyph()
fb.setupGlyf({".notdef": empty, "edge": empty})
fb.setupHorizontalMetrics({".notdef": (500, 0), "edge": (ADVANCE * 10, 0)})
fb.setupHorizontalHeader(ascent=900, descent=-100)
fb.setupNameTable({"familyName": "ZgxStrikeEdge", "styleName": "Regular", "uniqueFontIdentifier": "ZgxStrikeEdge-Regular", "fullName": "ZgxStrikeEdge Regular", "psName": "ZgxStrikeEdge-Regular"})
fb.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
fb.setupPost()
font = fb.font

metrics = BitmapGlyphMetrics.SmallGlyphMetrics()
metrics.height, metrics.width = H, W
metrics.BearingX, metrics.BearingY, metrics.Advance = LEFT, TOP, ADVANCE
glyph = C_B_D_T_.cbdt_bitmap_format_17(b"", font)
glyph.metrics = metrics
glyph.imageData = png(W, H, RED)

cbdt = newTable("CBDT")
cbdt.version = 3.0
cbdt.strikeData = [{"edge": glyph}]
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
index.names = ["edge"]
strike = E_B_L_C_.Strike()
strike.bitmapSizeTable = size
strike.indexSubTables = [index]
cblc = newTable("CBLC")
cblc.version = 3.0
cblc.strikes = [strike]
font["CBLC"] = cblc
fb.save(sys.argv[1])
