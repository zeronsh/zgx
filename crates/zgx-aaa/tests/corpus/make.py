"""Chrome's raster of the corpus (shapes.json), the references corpus.rs
compares zgx-aaa's masks against: each shape in black on white, inline SVG,
at three subpixel offsets, on one sheet per scale, drawn by Chrome's GPU
raster as the parity harness draws it (scripts/chrome-parity/run.py's flags:
on Linux, ANGLE on SwiftShader, Ganesh on the CPU, into swiftshader/; on
macOS, the Mac's GPU through Metal, into metal/). Each sheet is kept as its
coverage, 255 less its red, in an 8-bit grey PNG.

    python3 crates/zgx-aaa/tests/corpus/make.py CHROME RUN_PY

CHROME: chrome-headless-shell; RUN_PY: the parity harness's run.py (its
`GPU_FLAGS`, `screenshot` and `check_gpu_raster`).
"""
import importlib.util
import json
import os
import platform
import sys
import tempfile

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
# Kept in step with corpus.rs.
CELL = 80
COLUMNS = 6
OFFSETS = [(0, 0), (0.25, 0.5), (0.5, 0.25)]
SCALES = ["1", "1.25", "1.5", "2"]


def page(shapes):
    cells = []
    for i, shape in enumerate(shapes):
        for j, (ox, oy) in enumerate(OFFSETS):
            k = i * len(OFFSETS) + j
            x, y = (k % COLUMNS) * CELL, (k // COLUMNS) * CELL
            if "stroke" in shape:
                paint = (
                    f'fill="none" stroke="#000" stroke-width="{shape["stroke"]}" '
                    f'stroke-linecap="{shape.get("cap", "butt")}" '
                    f'stroke-linejoin="{shape.get("join", "miter")}"'
                )
            else:
                paint = f'fill="#000" fill-rule="{shape.get("rule", "nonzero")}"'
            cells.append(
                f'<svg style="position:absolute;left:{x}px;top:{y}px" width="{CELL}" '
                f'height="{CELL}" viewBox="0 0 {CELL} {CELL}"><g transform="translate({8 + ox} {8 + oy})">'
                f'<path d="{shape["d"]}" {paint}/></g></svg>'
            )
    rows = -(-len(shapes) * len(OFFSETS) // COLUMNS)
    body = "".join(cells)
    html = (
        "<!doctype html><html><head><style>html,body{margin:0;background:#fff}</style></head>"
        f"<body>{body}</body></html>"
    )
    return html, COLUMNS * CELL, rows * CELL


def main():
    chrome, run_py = sys.argv[1], sys.argv[2]
    spec = importlib.util.spec_from_file_location("run", run_py)
    run = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(run)
    flags = run.GPU_FLAGS[platform.system()]
    into = os.path.join(HERE, "metal" if platform.system() == "Darwin" else "swiftshader")
    shapes = json.load(open(os.path.join(HERE, "shapes.json")))
    html, width, height = page(shapes)
    with tempfile.TemporaryDirectory() as out:
        profile = os.path.join(out, "profile")
        run.check_gpu_raster(chrome, out, profile)
        sheet = os.path.join(out, "corpus.html")
        open(sheet, "w").write(html)
        for scale in SCALES:
            shot = os.path.join(out, f"{scale}.png")
            run.screenshot(chrome, flags, sheet, shot, width, height, scale, profile)
            red = Image.open(shot).convert("RGB").getchannel("R")
            coverage = red.point(lambda v: 255 - v)
            coverage.save(os.path.join(into, f"chrome@{scale}x.png"), optimize=True)
            print(scale, coverage.size)


if __name__ == "__main__":
    main()
