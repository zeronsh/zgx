---
section: fixed
---
- **zgx-dom draws what a box paints as the desktop does** (zgx, zgx-dom):
  - A linear gradient (`bg_gradient`) runs along its angle. It was turned a quarter turn: the radians were written as CSS degrees.
  - These are now CSS gradients, where they drew nothing:
    - radial and conic brushes (`bg_fill`) and `bg_radial`;
    - a linear brush between two points, and slash stripes, each in a tile placed in points (no script, no measuring, no containment), the stripes' edges antialiased;
    - `text_gradient` and `mask_gradient`.
  - `bg_image`, image `bg_layers` and an image `border_image` show their pixels, over the `bg` colour as on the desktop. The page is given each image once, as a custom property its classes name, and lets it go as it goes idle once nothing shown names it, so a page at rest holds only the images it shows.
  - An `svg` view is drawn by the browser from its source, where it was an "svg: not shown in the DOM" box. A tinted one shows its tint. One in the text colour, or naming `currentColor`, repaints as that colour changes (hover, a theme, a class), at no cost to any other node.

  Measured with `scripts/parity/dom.py`, which mounts each `chrome_parity` scene with zgx-dom in the same headless Chrome and compares it with the same reference pages, the mean difference over the 87 scenes fell from 9.9 to 0.37 (of 255), alike at 1x, 1.25x and 2x. What's left is text: fallback fonts, and zgx breaking long words and not justifying, which the DOM keeps.
