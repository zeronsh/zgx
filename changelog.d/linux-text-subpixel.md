---
section: changed
---
- **Text on Linux keeps its subpixel places and plain coverage below 2x, as Chrome's does there** (zgx-gpu): glyphs were snapped to whole device pixels and their coverage firmed at 1x, which drew text up to half a pixel off Chrome's places and heavier (light text on dark most). Chrome on a desktop hinting slightly (fontconfig's default) places glyphs at fractions of a pixel at every scale and draws their plain greyscale coverage. Windows keeps its own low-density text.
