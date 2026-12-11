# zgx patch to resvg 0.51.0

Vendored from crates.io `resvg` 0.51.0 (Apache-2.0 OR MIT) and published as
`zgx-resvg`, its library still `resvg`. It parses with `zgx-usvg`
(`vendor/usvg`). The changes are marked `zgx:` in the source.

## Why

`vector-effect: non-scaling-stroke` (see `vendor/usvg/ZGX_PATCH.md`): Chrome
strokes such a path in its viewport's lengths, so a stroke one unit wide is
one CSS pixel wide (two device pixels at 2x) under any scale, rotation or
skew of its group. resvg stroked it in the path's own space.

A pattern's tile: Chrome samples it bilinearly where it falls, so a tile at a
fractional phase (`x="3"` at 1.5x, 4.5 device pixels) has its edges half
covered. resvg sampled it bicubically, and tiny-skia takes any translate for
nearest-neighbour, snapping the phase to a whole pixel (14.4 mean off Chrome
on that pane).

## What changed

`path.rs`: a stroke `usvg::Stroke::is_non_scaling` says is drawn by
`non_scaling_stroke`. The path is moved into device space by the transform it
is drawn with. The stroke's width, dashes and dash offset are scaled by the
viewport's transform alone (that transform without the path's absolute one:
what `render` was given), by its determinant's square root. Its paint is
moved with the path, so a gradient or pattern stays where it was placed. It
is then stroked with no transform. Chrome parity's `svg_non_scaling` scene: 4.32 to
0.62 mean at 1x, 4.16 to 0.27 at 2x.

`path.rs`: a pattern is sampled bilinearly, a fill or a stroke. When its tile
lands on device pixels by a translate alone, at a fractional phase, its
transform is scaled by one plus a millionth, which keeps tiny-skia filtering
and moves no sample by a hundredth of a pixel. `svg_patterns`: 1.04, 1.85 and
0.35 mean to 0.91, 0.94 and 0.33 at 1x, 1.5x and 2x.

zgx-gpu depends on it as `resvg = { package = "zgx-resvg", ... }`.
