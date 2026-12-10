---
section: added
---
- **A mask shows its view by its luminance** (zgx, zgx-script, Odin): CSS's `mask-mode: luminance`, white showing the view and black hiding it, for image and gradient masks alike: `.mask_mode(MaskMode::Luminance)` in Rust, `mask_mode = "luminance"` in Luau, `mask_mode("luminance")` in Odin. Gradient masks and gradient text mix their stops premultiplied, as CSS's gradients do: from `transparent` to a colour is that colour fading in, not darkening.
