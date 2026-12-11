---
section: changed
---
- **A repeating background image has no seams:** a `bg_image` repeated or rounded edge to edge (`bg_repeat`) draws as one pattern, sampled where each pixel falls, as CSS's is, so copies meeting inside a pixel no longer show the ground between them. `canvas::Draw` is `#[non_exhaustive]` now (match it with a `_` arm), and has a hidden `ImagePattern` command (`Canvas::image_pattern`); the DOM backend draws it copy by copy.
