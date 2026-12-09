# zgx patch to swash 0.2.10

Vendored from crates.io `swash` 0.2.10 (Apache-2.0 OR MIT) and published as
`zgx-swash` 0.2.12, its library still `swash`. `zgx-cosmic-text` renders glyphs
with it. The changes are marked `zgx:` in the source.

## Colour glyph layers composited exactly

`scale::bitmap::blit` composites each layer of a colour glyph (COLR) over the
ones before it. It divided its 0-255 products by 256 (`>> 8`) where they are
over 255, so a layer fully covered in an opaque colour came out 254, and over
nothing 253: no colour glyph had an opaque pixel, every one showed a little of
what is behind it, and its colours were a little darker. Segoe UI Emoji on
Windows is COLR, so every emoji there was. It now divides by 255, rounded.

## Light autohinting on Linux for faces without instructions

`scale::hinting_cache` hints a TrueType face whose glyphs carry no
instructions (maxp's `maxSizeOfInstructions` 0) with skrifa's autohinter on
Linux, lightly (`SmoothMode::Light`): heights on whole rows, widths as drawn,
as Chrome hints there under fontconfig's default `hintslight`. swash let
skrifa choose, which runs the TrueType interpreter for any face with a `prep`
or `fpgm` table: for Geist, whose glyphs carry no instructions, that hinted
nothing, and its cap heights fell within a pixel where Chrome's are whole
rows. A face with instructions, a tricky face, a CFF face, and every face
elsewhere is hinted as swash hints it. Each face's glyph styles (the
autohinter's walk of its character map) are worked out once, on the first
instance of a face that is autohinted, and kept for its later sizes
(`Faces`, boxed only once a face needs it, a few faces at a time).
