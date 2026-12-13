#!/usr/bin/env python3
"""CSS's `normal` line pitch of the face fontconfig gives a family, as zgx
works it out on Linux (`zgx_text::line_pitch`) and Chrome does: the face's
ascent, descent and line gap (OS/2's typographic ones where its
USE_TYPO_METRICS bit is set, else hhea's, as FreeType and skrifa read them),
each scaled to the size and rounded half up, then summed. For the native
probes, so an expectation follows the system's face rather than a number
measured once on one machine.

    python3 scripts/font_pitch.py sans-serif 20 [scale]
"""
import math
import struct
import subprocess
import sys


def face(family):
    """The file and index fontconfig matches `family` to."""
    out = subprocess.check_output(["fc-match", "-f", "%{file}\n%{index}", family], text=True)
    path, index = out.split("\n")[:2]
    return path, int(index or 0)


def tables(data, index):
    """A face's tables by tag (within a collection, its `index`th face)."""
    base = 0
    if data[:4] == b"ttcf":
        base = struct.unpack(">I", data[12 + 4 * index:16 + 4 * index])[0]
    count = struct.unpack(">H", data[base + 4:base + 6])[0]
    found = {}
    for i in range(count):
        record = base + 12 + 16 * i
        tag, _, offset, length = struct.unpack(">4sIII", data[record:record + 16])
        found[tag.decode("latin-1")] = data[offset:offset + length]
    return found


def metrics(path, index=0):
    """Ascent, descent and line gap over units per em."""
    with open(path, "rb") as f:
        t = tables(f.read(), index)
    upem = struct.unpack(">H", t["head"][18:20])[0]
    ascent, descent, gap = struct.unpack(">hhh", t["hhea"][4:10])
    os2 = t.get("OS/2")
    if os2 is not None and len(os2) >= 74:
        selection = struct.unpack(">H", os2[62:64])[0]
        typo = struct.unpack(">hhh", os2[68:74])
        # USE_TYPO_METRICS, or hhea saying nothing.
        if selection & (1 << 7) or (ascent == 0 and descent == 0):
            ascent, descent, gap = typo
    return ascent / upem, -descent / upem, gap / upem


def zgx_monospace():
    """The family zgx draws `monospace` in on Linux (`font_cache.rs`):
    cosmic-text's own, Noto Sans Mono, where it has an upright face, else
    the first of a common list that does, else what fontconfig matches.
    (Chrome takes fontconfig's match: where the two differ, so do their
    monospace faces.)"""
    out = subprocess.check_output(["fc-list", ":slant=0", "family"], text=True)
    upright = {name.strip() for line in out.splitlines() for name in line.split(",")}
    for name in ["Noto Sans Mono", "DejaVu Sans Mono", "Liberation Mono", "Ubuntu Mono",
                 "Cascadia Mono", "Source Code Pro", "Hack", "Fira Mono", "Noto Mono"]:
        if name in upright:
            return name
    return "monospace"


def pitch(family, size, scale=1):
    """`family`'s normal pitch at `size` pixels, its metrics rounded in
    device pixels at `scale` (as Chrome, and zgx's `normal_at`, round them
    there), in pixels."""
    ascent, descent, gap = metrics(*face(family))
    round_ = lambda ems: math.floor(ems * size * scale + 0.5)
    return (round_(ascent) + round_(descent) + round_(gap)) / scale


if __name__ == "__main__":
    print(pitch(sys.argv[1], float(sys.argv[2]), *map(float, sys.argv[3:4])))
