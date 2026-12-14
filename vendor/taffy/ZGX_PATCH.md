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
   Later taffy releases take a closure there too.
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
9. In `src/compute/grid/mod.rs`, the second sizing of a grid's columns
   (and of its rows) refreshes every item's min-content contribution once
   the other axis is sized (`fold` where 0.9.0 had `any`). `any` stopped at
   the first item whose contribution changed, and the tracks were sized
   again from the rest's first contributions, made with no size in the
   other axis: an item of an aspect ratio stretched to a row another item
   set kept a width of 0 there, so its `fr` column did not grow to the
   width its ratio gives it, as it does in Chrome (CSS Grid §12.1).
10. In `src/compute/flexbox.rs`, a stretched item of an aspect ratio in a
    single-line container of a definite cross size takes its flex base size
    from that cross size through the ratio (flexbox 9.2 step 3, rule B: a
    stretched item's cross size is definite there, 9.4 step 11); upstream
    measured it as content, so `aspect-ratio: 2` in a 26-high row was 0
    wide where Chrome makes it 52. And a flex item's min and max sizes hold
    their own axes: none passes through the ratio to the other as a limit.
    `width: 30px; aspect-ratio: 1; max-height: 20px` was 20 wide, where
    Chrome keeps it 30 (20 high), and `flex-grow: 1; aspect-ratio: 3;
    max-height: 50px` grown to 240 was held to 150, where Chrome gives
    240x50. Only an automatic main minimum (none named, no set main size,
    not a scroll container) is the cross minimum through the ratio, held to
    the main maximum, as CSS's content size suggestion for a box of a ratio
    (`automatic_min_through_ratio`).
11. In `src/compute/flexbox.rs`, an item with an aspect ratio and no set
    cross size has its hypothetical cross size from the main size flex gave
    it, through the ratio: exactly that for a replaced element
    (`item_is_replaced`, which zgx sets on an image with a ratio), no less
    than its content for any other box. Upstream measured its content
    alone, so a flexed `aspect_ratio(1.)` image came out its pixels' shape,
    and `flex-grow: 1; aspect-ratio: 3` grown to 240 was 0 high where
    Chrome makes it 80.
12. In `src/compute/flexbox.rs` and `src/compute/grid/alignment.rs`, an
    absolute box of no set width lays out in the width its insets and
    margins leave in its containing block (its area in a grid), as CSS's
    shrink-to-fit width is: upstream gave it the whole block, so text
    pinned near the block's end ran past it instead of wrapping (zgx's own
    path, for a box escaping to a relative ancestor, already did). Its
    height is its content's, so the room down the block stays the
    block's: a picture moving in a scrolling terminal keeps its cached
    layout.
13. In `src/compute/leaf.rs` and `src/compute/flexbox.rs`, a box of an
    aspect ratio and no height of its own is no shorter than its content
    (CSS's automatic minimum height for a ratio): its content is measured
    and the ratio's height is the floor, so text taller than the ratio
    grows it rather than spilling out. Upstream fixed the ratio's height,
    and an absolute box passed it to its own layout as known.
14. In `src/geometry.rs` (`across_ratio`), a size an aspect ratio gives is
    in layout units, truncated, as Blink's: the ratio as two layout units
    (`LayoutRatioFromSizeF`: exact where it is a whole number of 64ths,
    otherwise its continued fraction), the size multiplied and divided in
    them (`LayoutUnit::MulDiv`). A layout unit is a 64th of a device pixel,
    as Blink lays out zoomed for the device's scale: zgx marks each ratio
    with its scene's scale as it maps a style (`mark_ratio`, in the ratio's
    3 lowest bits), so a size through it is arithmetic in line, reading no
    thread-local and calling nothing (a call in `maybe_apply_aspect_ratio`
    cost every entry of the grid and flexbox functions inlining it: +3.4M
    instructions of a layout drag; a wider ratio type, +30M). An unmarked
    ratio is a float, as upstream's. `maybe_apply_aspect_ratio`,
    the leaf's height from a ratio (`src/compute/leaf.rs`) and items 10 and
    11's ratios (`src/compute/flexbox.rs`) all go through it. 110 across at
    3:1 was 36.67 tall where Chrome's is 36.65625 at 1x, so a column of
    such boxes ended at a half pixel and painted a row more than Chrome's.

Drop the fork when a taffy release keeps the gaps, keys children's
results by their parent's layout mode, passes known sizes to a leaf's
layout, measures an automatic minimum only, does not reuse
constrained-axis cache entries for pinned dimensions, takes a stretched
item's line size as its hypothetical cross size, tells a grid item's area,
refreshes every grid item's contribution before sizing its tracks again,
sizes a stretched item of an aspect ratio from its cross size and passes no
limit through a flex item's ratio, sizes an item's cross side from its
flexed main size through its aspect ratio, gives an absolute box the room
its insets leave, keeps a ratio's box as tall as its content, and sizes
from ratios in Blink's layout units (the zgx tests are
`crates/zgx/tests/layout_gaps.rs`, `layout_history.rs`,
`advanced_layout.rs`'s `an_aspect_ratio_gives_its_size_in_sixty_fourths_as_chrome`
and `an_aspect_ratio_gives_64ths_of_the_displays_pixels`,
`viewports_within.rs`, `grid_tracks.rs`'s
`a_min_content_grid_track_sizes_its_row_to_the_wrapped_height`,
`a_grid_items_percentage_padding_counts_from_its_area_whatever_its_margins`,
`layout_automatic_minimum.rs`'s
`taffy_laid_out_rows_size_a_squeezed_wrapping_text_to_its_wrapped_height`,
`scene.rs`'s
`a_flex_item_naming_its_minimum_is_not_laid_out_at_min_content` and
`a_stretched_item_in_a_taffy_line_of_fixed_height_is_laid_out_once`,
`grid_aspect_stretch.rs`, `advanced_layout.rs`'s
`a_stretched_aspect_ratio_sizes_from_the_row_and_a_cap_keeps_a_set_width`,
`image_aspect.rs`, and `layout_box_model.rs`'s
`an_absolute_box_of_text_wraps_in_the_room_its_insets_leave` and
`an_absolute_box_of_a_ratio_is_as_tall_as_its_text`).
