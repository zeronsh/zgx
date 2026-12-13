# zgx patch to usvg 0.51.0

Vendored from crates.io `usvg` 0.51.0 (Apache-2.0 OR MIT) and published as
`zgx-usvg`, its library still `usvg`, for `zgx-resvg` beside it. The changes
are marked `zgx:` in the source.

## Why

`vector-effect: non-scaling-stroke` keeps a stroke's width, dashes and offset
in the lengths of the document's viewport, whatever transforms its path: a
chart's axis or a diagram's outline stays one pixel wide however its group is
scaled. usvg parsed the attribute's name and dropped it, so a scaled group's
strokes scaled with it (2.5 times as wide under `scale(2.5)`, 30/255 off
Chrome on average across the pane).

## What changed

- `Stroke::is_non_scaling`: the element's own `vector-effect` (it isn't
  inherited), `non-scaling-stroke` or not (`parser/style.rs`, `tree/mod.rs`).
- A non-scaling stroke's bounds are taken where its width is measured: the
  path in the document's coordinates (its absolute transform, which holds the
  root's `viewBox`), stroked there, and brought back for the path's own
  bounds (`Path::stroke_bounding_box`, `abs_stroke_bounding_box`). Layers
  sized from them (a group's opacity, filter or clip) hold the whole stroke.
- Without the `text` feature its text-path cache goes unused, as upstream's
  is: `dead_code` is allowed there (`lib.rs`).

Drawing such a stroke is `zgx-resvg`'s (`vendor/resvg/ZGX_PATCH.md`).

## A host's viewport

An SVG shown as an image (zgx's `svg` view, a page's `<img>`) is drawn into
its box, which Blink makes the document's viewport: the root's `viewBox` fits
it by its `preserveAspectRatio` (`none` stretches, `slice` fills and crops,
`xMinYMin` and the rest align), and a root with a size but no `viewBox` is
stretched to it. usvg sized the tree by the document's own width and height,
and zgx fitted that whole and centred whatever the root asked for: 49 to 68/255
off Chrome on average across such a pane.

`Options::viewport` (`parser/options.rs`): the tree takes that size and the
root's `viewBox` (or, without one, its own size, `preserveAspectRatio="none"`;
a root with no size of its own is drawn unscaled from the corner) maps into
it (`parser/converter.rs`, `convert_doc`). `None`, the default, is upstream's.

## The shape an element draws

Blink gives Skia a `circle` or an `ellipse` as an oval and a `rect` with
rounded corners as a rounded rect, which Chrome's GPU raster covers
analytically, where a `path` of the same outline is a path, multisampled.
usvg makes each a path alike. `Path::outline` (`tree/mod.rs`, set in
`parser/converter.rs`'s `convert_path`) says which element it was, for
`zgx-resvg`'s host raster (`vendor/resvg/ZGX_PATCH.md`): `Ellipse`,
`RoundedRect`, `Rect` or `Path`.

## A root's CSS background

Chrome paints a root `<svg>`'s CSS background (`style="background:#f4f4f5"`)
over its whole box, behind its content, bands its fitted `viewBox` leaves
included. usvg read only `background-color`, and filled the view box with it.

`parser/svgtree/parse.rs`: the `background` shorthand sets `background-color`
too, to the colour among its words (`shorthand_color`) or to transparent.
`parser/converter.rs`, `convert_doc`: the background fills the viewport (the
tree's size, mapped back into the view box's space), not only the view box.
Chrome parity's `svg_view_box`: 0.65, 0.58 and 0.54 mean to 0.21, 0.14 and
0.10 at 1x, 1.25x and 2x.
