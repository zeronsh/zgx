---
section: changed
---
- **An SVG's `currentColor` paints the text colour where it is named, and its other colours stay** (zgx, zgx-gpu): an icon shown with `current_color()` (Luau `tint = "currentColor"`) whose source names `currentColor` resolves it as a page's inline `<svg>` does, so a two-tone icon (a fixed fill under a `currentColor` stroke) keeps its fill instead of being painted over in one colour; translucent text colours apply per shape, as in Chrome. A source that does not name `currentColor` is still tinted whole. The GPU renderer only; the DOM backend's text-span icons still tint whole.
