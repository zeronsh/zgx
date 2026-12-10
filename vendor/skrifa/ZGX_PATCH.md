# zgx patch to skrifa 0.40.0

Vendored from crates.io `skrifa` 0.40.0 (MIT OR Apache-2.0, both license
files as published) and published as `zgx-skrifa`, its library still
`skrifa`. `zgx-swash` and `zgx-cosmic-text` scale and hint outlines with it,
so zgx's crates build from crates.io without a `[patch]` section. Its tests
and their fonts are left out (they need `font-test-data`). The changes are
marked `zgx:` in the source.

## Why

zgx hints TrueType faces on Linux with skrifa's autohinter, as Chrome hints
them there (FreeType's light target). Before hinting anything, the
autohinter sorts every glyph of the face into a style (its script) by
walking the face's whole character map (`GlyphStyles::new`): about half a
million instructions for DejaVu Sans or Geist, the same in every process,
and most of what autohinting costs a short-lived process. skrifa can keep a
face's styles for each instance of it within a process (`Engine::Auto`),
but has no way to build them from anything but the face, so a cache across
processes can't hand them back.

Each instance (a size and location) then measures the face's metrics for
each style it draws (about 50,000 instructions for DejaVu Sans), and every
glyph scaled those metrics again to the instance's size (about 400
instructions a glyph) and cloned them out of a lock.

## What

1. `src/outline/autohint/style.rs`: `GlyphStyleMap::to_bytes`, the map as
   bytes (the glyph count, the metrics count and map, each glyph's style),
   and `GlyphStyleMap::from_bytes`, the map back, or `None` for bytes no map
   of a face with that many glyphs could be: each metrics index used once
   and below the count, every glyph a style there is, no unknown flags.
   Copied whole and checked in one vectorized pass: a face of 6,000 glyphs
   reads back in a few thousand instructions.
2. `src/outline/autohint/instance.rs`: `GlyphStyles::to_bytes` and
   `GlyphStyles::from_bytes(outlines, bytes)`, `#[doc(hidden)]`, which check
   the glyph count against the face's `maxp`.
3. `GlyphStyles::with_metrics(outlines)`, `#[doc(hidden)]`: the styles with
   the face's metrics for each of them at its default location, written
   after the map (`metrics/mod.rs`: `metrics_to_bytes`, `metrics_from_bytes`;
   `metrics/blues.rs`: `BlueZones::to_bits`, `from_bits`) and read back only
   whole and in the map's order. An instance at the default location uses
   them (`UnscaledStyleMetricsSet::Shared`) instead of measuring the face.
4. `UnscaledStyleMetricsSet::get` lends precomputed and shared metrics
   (`Cow`) instead of cloning them for each glyph.
5. `Instance` keeps each style's metrics scaled to its size
   (`scaled_metrics`) and hints with them (`hint/mod.rs`:
   `hint_outline_scaled`); `hint_outline` scales and calls it, as before.

A store of them (`zgx-swash`'s `StyleStore`) names its format: bump its
version when an upgrade of skrifa sorts glyphs differently or changes these
bytes.
