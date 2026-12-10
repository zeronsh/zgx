---
section: changed
---
- `anime.animate` blends colours unlike in alpha premultiplied, as CSS transitions and animations do and as `ui.tween` already did: a transparent red easing to blue is blue throughout, its alpha rising, where it showed a red tint. Opacity, translation, scale, rotation, colour and size from `anime.animate` and `ui.tween`, and keyframes, now match Chrome's every 50 ms across `ease`, `ease-in`, `ease-out`, `ease-in-out`, `linear`, `cubic-bezier()`, `steps()` and `linear()`.
