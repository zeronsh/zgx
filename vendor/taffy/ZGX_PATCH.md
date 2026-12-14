# zgx patch to taffy 0.9.0

Vendored from crates.io `taffy` 0.9.0 (MIT, `LICENSE.md` from the
repository's v0.9.0 tag, which the published crate leaves out) and
published as `zgx-taffy`, its library still `taffy`, so zgx's crates build
from crates.io without a `[patch]` section. The changes are marked `zgx:` in
the source.

## Why

A flex line with an auto margin (`margin_left = auto` to push items to the
end, a toolbar's spacer) lost its gaps: where free space goes to auto
margins, upstream set each item's main-axis offset to the margin alone,
dropping the `gap` between items that every other path keeps. CSS keeps
the gaps.

A child kept a size from its parent's old layout mode: a grid's child given
an aspect ratio, its parent then made flex, kept the height the grid had
sized it to (122 where flex gives it its own 36). A node's cache is keyed
by known dimensions, available space and run mode, not by which algorithm
its parent sizes it with, and changing a node's display left its children's
caches as they were.

## What

1. In `src/compute/flexbox.rs`, distributing free space to auto margins
   sets each item's offset to the gap before it (none before the first;
   the last in a reversed line), then adds its auto margins as before.
2. In `src/tree/taffy_tree.rs`, `TaffyTree::set_style` clears the caches
   of a node's children when its `display` changes (rare: a few nodes'
   caches, which the change dirties anyway).
3. In `src/compute/leaf.rs`, laying a leaf out (`RunMode::PerformLayout`)
   gives its measure function the sizes it knows, as sizing it does. With
   none, a box whose insets fix its width was laid out as one that has none
   (everything it holds measured again, its percentages of nothing) before
   zgx placed it at that width.
4. In `src/compute/flexbox.rs`, an item's minimum main size is measured
   at min-content only when it is automatic (`unwrap_or_else` where 0.9.0
   had `unwrap_or`). An item naming its minimum (`min_w = 0` beside a
   basis of 0, a chat row's text column) was laid out at zero width on
   every pass and the result dropped: a paragraph a line a word, in Chinese
   or Japanese a line a character, 83 ms for one on an iOS simulator.
   Later taffy releases take a closure there too. An item with its own
   main size within its flex basis is measured only once it is flexed
   below that size (`FlexItem::min_probe`, `resolve_flexible_lengths`):
   its minimum is at most that size, so above it the item is laid out the
   same without it.
5. In `src/tree/taffy_tree.rs`, a node's context is kept in slotmap's
   dense `SecondaryMap` with the `std` feature too, where upstream takes
   the sparse one, a `HashMap` keyed by slot under SipHash. A leaf looks
   its context up each time it is laid out, and in zgx's trees nearly
   every node is a leaf with one: the hashing was 0.6% of a dragged split's
   instructions.
6. In `src/tree/cache.rs`, `Cache::get` only reuses a cached entry with
   `entry.known_dimensions == None` for `known_dimensions == Some(cached)`
   on an axis when the entry was measured under `AvailableSpace::MaxContent`.
   Upstream reused `MinContent` and `Definite` entries too, so a wrapping
   cell probed at `MinContent` (width 0, one word per line) whose min-content
   width or `min_w` then became its column or flex width returned that
   one-word-per-line height as its row height.
7. In `src/compute/flexbox.rs`, an item's hypothetical cross size is the
   line's where it stretches in a single line of definite cross size (the
   container's inner size less its margins, clamped), as its flex basis
   already was there, instead of measured with no cross size. Its line is
   that size (step 15) and it is stretched to it (step 11) whatever it
   holds, so measuring it at its content's size first was a second layout
   of everything in it on every change, which Blink doesn't do: a split's
   fixed pane, a scroll in it.
8. A grid item's percentages count from its grid area, its margins in it
   (CSS's containing block for it), which taffy gives it as its
   `parent_size` when it places it. The grid tells each item its area
   then (`LayoutGridContainer::set_grid_area`, a no-op unless implemented;
   `src/compute/grid/alignment.rs`), the tree keeps it and
   `TaffyTree::layout_in_grid` reads it with its layout (`src/tree/taffy_tree.rs`), so that zgx
   lays the item out with its area and keeps none of its own. A 10% padding in an 80 track was 10% of
   the grid's 200; it is 8, as Chrome's, with a margin as without one.
9. In `src/compute/grid/explicit_grid.rs`, the gutter before `auto-fit`
   tracks that collapse at the end of a grid collapses too, as CSS has a
   collapsed track's gutters collapse into one. Upstream collapsed only the
   gutter after each, so two items in `repeat(auto-fit, minmax(100px, 1fr))`
   across three tracks left a gap at the end: 155 wide each in a 330 grid
   where Chrome gives 160.
10. In `src/tree/taffy_tree.rs`, a leaf with a measure function lays out
    through `MeasuredBox`, its style without padding or border, because
    zgx's measure sizes the whole box. Its style keeps them for the layout
    around it, so a flex line floors a flex base at them and weighs a
    shrinking leaf by its content alone, as CSS does. Before, zgx gave its
    leaves no padding: `basis = 0` with 50 of padding grew from 0, not 50.
    In `src/compute/grid/types/grid_item.rs`, a grid item's known size is
    no smaller than its padding and border, so a 2-high item with 10 of
    padding gives its row 20, as in CSS.

Drop the fork when a taffy release keeps the gaps, keys children's
results by their parent's layout mode, passes known sizes to a leaf's
layout, measures an automatic minimum only, collapses the gutter before an
auto-fit grid's trailing collapsed tracks, lets a measure function size a
leaf's whole box, does not reuse constrained-axis cache entries for pinned
dimensions, takes a stretched item's line size as its hypothetical cross
size, and tells a grid item's area (the zgx tests are
`crates/zgx/tests/layout_gaps.rs`, `layout_history.rs`,
`viewports_within.rs`, `grid_tracks.rs`'s
`a_min_content_grid_track_sizes_its_row_to_the_wrapped_height`,
`auto_fit_tracks_that_end_the_grid_take_their_gutter_with_them` and
`a_grid_items_percentage_padding_counts_from_its_area_whatever_its_margins`,
`layout_automatic_minimum.rs`'s
`taffy_laid_out_rows_size_a_squeezed_wrapping_text_to_its_wrapped_height`,
and `scene.rs`'s
`a_flex_item_naming_its_minimum_is_not_laid_out_at_min_content` and
`a_stretched_item_in_a_taffy_line_of_fixed_height_is_laid_out_once`).
