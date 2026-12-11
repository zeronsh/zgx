---
section: fixed
---
- **Text in a view shown smaller sits on Chrome's row** (zgx-text, zgx-gpu): in a layer scaled below 1, a line's ascent and leading are now worked out at the window's scale and scaled, as Chrome lays out a transformed box's text, instead of at the layer's raster scale, where a normal line's leading could come to less than none and put the text a device pixel high (16 px Geist at 0.9 or 0.55 at 2x). Magnified layers keep the layout of a screen as dense.
