# zgx patch to harfrust 0.5.2

Vendored from crates.io `harfrust` 0.5.2 (MIT, `LICENSE` from the
repository at the commit the crate was published from, efdae31, which the
published crate leaves out) and published as `zgx-harfrust`, its library
still `harfrust`. `zgx-cosmic-text` shapes with it, so zgx's crates build
from crates.io without a `[patch]` section. The change is marked `zgx:` in
the source.

## Why

A variable font's glyph advance is its default advance plus its instance's
delta (HVAR, or the outline's phantom points), and harfrust works the delta
out again for every glyph of every run it shapes. With the system font
(SF, variable, instanced per weight and optical size), a word shaped for
the first time spent about a fifth of its shaping there: values that change
every frame (a dashboard's figures) shape new words every frame. Its
kerning pairs and mark anchors work their deltas out again the same way.

## What

1. `src/hb/face.rs`: a shaper whose instance has variation coordinates
   keeps each glyph's advance once worked out (`AdvanceCache`: a slot a
   glyph, made at the first run shaped, lock-free, empty again in a clone),
   and `glyph_h_advances` reads it before working one out. Shapers without
   coordinates, and builds without `std`, work them out as before.
2. `src/hb/glyph_metrics.rs`: `populated_advance_width`, one glyph's advance
   exactly as `populate_advance_widths` works it out, and `num_glyphs`.
3. `src/hb/ot/mod.rs`: the same shaper keeps each variation delta of its
   GPOS (kerning values and anchors, by delta-set index) once worked out
   (`DeltaCache`: a slot a delta set, each item variation data's slots made
   at its first delta asked, lock-free, empty again in a clone);
   `src/hb/ot/gpos/mod.rs` and `resolve_anchor` read it.
4. `zgx_keep_variations` (hidden) turns both off process-wide, for a test
   comparing shaping with and without (zgx-gpu's `variable_advances.rs`).
5. `heap_bytes` on `UnicodeBuffer` and `ShapePlan` (its OpenType and AAT
   maps): what each holds on the heap, for zgx's memory report
   (zgx-harfrust 0.5.4). Read when a report asks; nothing else changes.
6. `src/hb/aat/layout_trak_table.rs`: a tracking table's (`trak`)
   adjustment at the shaper's point size is worked out once, when the
   shaper is built (`tracking`), not parsed and interpolated again for
   every run shaped (zgx-harfrust 0.5.5). zgx gives every face with one its
   point size (Chrome's SF advances include it), so every run in SF read it.
7. `src/hb/aat/mod.rs`: a face's AAT subtable caches (`morx`, `kern`,
   `kerx`) are made the first time a shape applies the table
   (`SubtableCaches`, a `OnceLock` with `std`), not when the face's
   `ShaperData` is made (zgx-harfrust 0.5.6). Making them walks every glyph
   the table names: a face with GPOS never applies its legacy `kern`, and a
   CJK or emoji fallback face's made hundreds of thousands of set
   insertions at an app's first frame (startup, 40 faces: about a tenth of
   its count). `kerning.rs`, `layout_morx_table.rs` and `layout_kerx_table.rs`
   read them through it. Builds without `std` make them with the face, as
   before.
8. `src/hb/face.rs`, `src/hb/glyph_metrics.rs`: what a variable instance's
   advance rounded off its delta (HVAR's, which read-fonts rounds to a whole
   unit, as HarfBuzz does; the phantom points'), kept on macOS in the low
   12 bits of the glyph's `AdvanceCache` slot, in 1024ths of a unit
   (`Shaper::zgx_advance_fraction`, hidden; zgx-harfrust 0.5.7). Core Text
   keeps it, and Chrome shapes with Core Text's advances on macOS:
   zgx-cosmic-text adds it there. Elsewhere a slot holds the advance alone,
   and the advances harfrust shapes with are the same as before everywhere.
9. `src/hb/aat/layout_trak_table.rs`: what the tracking table's (`trak`)
   adjustment was rounded off by (SF's is 11.5 units at 25 points, added
   as 12), kept with it (`Shaper::zgx_tracking_fraction`), and each glyph
   it was added to marked in its position's spare byte
   (`GlyphPosition::zgx_tracked`, hidden; zgx-harfrust 0.5.7). HarfBuzz
   scales the interpolated value to the font's scale unrounded, which is
   Chrome's 16.16 pixels: zgx-cosmic-text adds the fraction on macOS.
10. `src/hb/ot/mod.rs`, `src/hb/ot/gpos/mod.rs`, `src/hb/buffer.rs`: a GPOS
    variation delta is kept in 16.16 fixed point as read-fonts sums it
    before rounding (`OtTables::delta_fixed`; `delta` rounds it as
    before), and what an advance's delta was rounded off by kept in the
    rest of its position's spare byte, in 128ths of a unit
    (`GlyphPosition::zgx_delta_fraction`, hidden). HarfBuzz scales the
    unrounded delta, and at Chrome's scale SF's kerning pairs, which vary
    with its optical size, keep it (-46.36 units for "24" at 24 px), as
    do Geist's between its masters: zgx-cosmic-text adds it. Every whole
    unit is as before.

A shaper's instance is fixed for its life, so a glyph's advance and a delta
set's delta are too, and so is its point size: no cache changes a glyph, offset or advance.

Drop the fork when cosmic-text shapes with a harfrust that takes font
functions of its own (0.9+, `FontFuncs`), keeping the advances there, and
keeps GPOS deltas.
