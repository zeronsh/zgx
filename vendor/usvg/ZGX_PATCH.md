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
