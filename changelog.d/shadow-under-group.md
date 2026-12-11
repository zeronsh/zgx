---
section: fixed
---
- **Opacity fades a view and its drop shadow as one, as CSS does** (zgx-gpu): where a view covers its own `drop_shadow`, its shadow no longer shows through it as it fades. The shadow is drawn by a pipeline of its own (shadow_under.wgsl) reading the view's alpha from an effect slot filled once, so a fade composites again alone, with no repaint or effect pass, and other quads pay nothing. Opaque again, the copy is released; a layer's slots it no longer wants (a removed blur or mask too) go at once, and an effect atlas left four times roomier than it needs packs afresh smaller. The effect atlas has a line in the memory report. Chrome parity, opacity_drop_shadow: 9.67 → 0.10 mean at 1x, 9.66 → 0.08 at 2x.
