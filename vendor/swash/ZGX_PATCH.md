# zgx patch to swash 0.2.10

Vendored from crates.io `swash` 0.2.10 (Apache-2.0 OR MIT) and published as
`zgx-swash` 0.2.13, its library still `swash`. `zgx-cosmic-text` renders glyphs
with it. The changes are marked `zgx:` in the source.

## Colour glyph layers composited exactly

`scale::bitmap::blit` composites each layer of a colour glyph (COLR) over the
ones before it. It divided its 0-255 products by 256 (`>> 8`) where they are
over 255, so a layer fully covered in an opaque colour came out 254, and over
nothing 253: no colour glyph had an opaque pixel, every one showed a little of
what is behind it, and its colours were a little darker. Segoe UI Emoji on
Windows is COLR, so every emoji there was. It now divides by 255, rounded.

## Light autohinting on Linux, its glyph styles kept between processes

`scale::hinting_cache` hints a TrueType face with skrifa's autohinter on
Linux, lightly (`SmoothMode::Light`): heights on whole rows, widths as
drawn, as Chrome hints there under fontconfig's default `hintslight`
(FreeType's light target autohints TrueType faces whatever instructions
they carry). swash let skrifa choose, which runs the TrueType interpreter
for any face with a `prep` or `fpgm` table: for Geist, whose glyphs carry
no instructions, that hinted nothing, and its cap heights fell within a
pixel where Chrome's are whole rows; DejaVu Sans snapped by its own
instructions, not as Chrome draws it. A tricky face, a CFF face, and every
face elsewhere are hinted as swash hints them.

Each face's glyph styles (the autohinter's walk of its character map, about
half a million instructions) are kept for its later sizes (`Faces`, boxed
only once a face needs it, a few faces at a time), and across processes by
the store an app gives (`set_style_store`, `StyleStore`, `#[doc(hidden)]`):
read back by a key of the face's content (`face_key`: its table
directory's tags, checksums, offsets and lengths, and `head`'s checksum
adjustment and dates, hashed), else worked out, with each style's metrics
at the face's default location (`GlyphStyles::with_metrics`), and given to
it. `zgx-skrifa` writes the styles out and reads them back, checked against
the face. zgx-text keeps them in the cache directory.

## A bitmap strike's glyph advance (zgx-swash 0.2.13)

`BitmapStrike::advance` gives a glyph's horizontal advance in a `CBLC` or
`EBLC` strike, in pixels at the strike's `ppem`, from the metrics its bitmap
carries (`sbix` glyphs have none). zgx-cosmic-text advances the glyphs of a
face of strikes alone by them on Linux, as Chrome's FreeType path does: Noto
Color Emoji's 136 at 109 ppem, where its `hmtx` gives 2550 of 2048.
