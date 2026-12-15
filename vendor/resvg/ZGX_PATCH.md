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

A gradient: Chrome adds Skia's 8×8 ordered dither to each pixel's colour
before it rounds, in phase with the page's pixels. tiny-skia's gradient
shaders round undithered, a level off Chrome's at every other pixel.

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

`path.rs`: a pattern's tile is drawn at its device size rounded up to whole
pixels, as Skia's picture shader rounds it (resvg rounded to the nearest: a
7.5 tile at 1.5x, 11.25 pixels, was drawn at 11 and its 3.75 square's edge
half a pixel off). Its scale is its matrix's QR decomposition's: its first
column's length, and its area over that, so a skewed tile is drawn no finer
than its area, as Chrome draws it (resvg: both columns' lengths). With
zgx-gpu's coverage, `svg_patterns` 0.28, 0.77 and 0.21 to 0.28, 0.34 and 0.17.

`coverage.rs`: a host's own path coverage. `set_rasterizer` takes a
function that gives a path's coverage as a fill (by its rule) or a stroke
(its dash intervals and offset given beside it, which tiny-skia's
`StrokeDash` keeps to itself) under the transform it is drawn with, told the shape its
element draws (`usvg::Outline`; a non-scaling stroke's is a path, as Blink
strokes it through one); `fill_path`,
`stroke_path` and `non_scaling_stroke` ask it first, and paint through the
coverage it gives (a solid source-over paint blended in by hand, any other
paint onto a layer the path's size, laid on; a clip's clear by hand, each
pixel kept by what the coverage leaves), leaving
the path to tiny-skia when it gives none, the paint isn't anti-aliased or
blends otherwise. A gradient drawn dithered (`render_dithered`) takes
its shape's coverage from it too (`draw_dithered`'s `cover`). zgx-gpu sets
zgx-aaa's 4x multisampled fills and strokes there: Chrome rasters an SVG's
paths on the GPU, and tiny-skia's analytic coverage is 0.24 to 0.59 mean off
those edges where zgx-aaa's is 0.006 to 0.013 (zgx-aaa's corpus).

`dither.rs`, `path.rs`, `render.rs`, `lib.rs`, `Cargo.toml`: `render_dithered`
draws as `render` does, but a linear or radial gradient filling or stroking a
path is drawn by `dither::draw`. tiny-skia draws the shape opaque into a
pixmap of its bounds (a stroke's outline made as its `stroke_path` makes it,
dashed then stroked, a hairline drawn as one), and each pixel that covers is
worked out at its centre, eight at a time (`wide`'s `f32x8`): its stops mixed
unpremultiplied as tiny-skia's, Skia's two-point conical gradient for a
radial one, premultiplied, dithered in phase with the page's pixel the
pixmap starts on, rounded, and blended over what is there as tiny-skia's
integer pipeline blends a shader's colour by coverage (a gradient of one
colour draws tiny-skia's fill of it byte for byte, a hairline within a
level). As fast as tiny-skia's
shaders: an icon of a linear rect, a radial circle and a stroke, at 576
pixels, 523 µs for tiny-skia's undithered and 533 µs dithered. A group's
layer dithers from where it lies on the page; a pattern's tile, a
non-scaling stroke and a layer its filters turn draw tiny-skia's undithered
gradients. zgx-gpu dithers from the raster's own first pixel, so an SVG
keeps one raster wherever it lies. `svg_linear`: 0.18, 0.17 and 0.16 mean
to 0.10, 0.12 and 0.08 at 1x, 1.25x and 2x; `svg_radial`: 0.09, 0.11 and
0.09 to 0.00, 0.07 and 0.01.

zgx-gpu depends on it as `resvg = { package = "zgx-resvg", ... }`.
