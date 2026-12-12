# zgx patch to unicode-linebreak 0.1.5

Vendored from crates.io `unicode-linebreak` 0.1.5 (Apache-2.0, `LICENSE` as
published) and published as `zgx-unicode-linebreak`, its library still
`unicode_linebreak`, so zgx's crates build from crates.io without a
`[patch]` section. zgx (`text_layout::break_opportunities`) and
`zgx-cosmic-text` (words and lines) break lines with it. The changes are
marked `zgx:` in the source; `src/tables.rs` is upstream's, its pair table
and class data renamed `UAX_PAIR_TABLE` and `UAX_TRIE_DATA`.

## Why

Chrome breaks a line between two printable ASCII characters by Blink's
table of them (`FillAscii`, read by `LazyLineBreakIterator`'s fast path),
not by UAX #14. The two differ only after punctuation, and only where Blink
keeps a line whole: after '/' before a letter (a URL's path), after '!',
'|' or '}' before a letter or digit, and between some pairs of marks
("$$", "%+", "-$"). zgx broke a URL at each of its slashes where Chrome
kept it whole, and moved its pieces to lines of their own.

Checking each break against Blink's table in the loops that read them
(zgx's, cosmic-text's words) cost every text, punctuation or not: a branch
in those loops moved their inlining (+0.07% in mount-text, whose texts have
no punctuation). And breaking a path only where Blink does shaped it as one
word the shape cache had never seen, in harfrust (+0.45% in scroll-glass's
transcript).

## What

- `src/blink.rs`: `ascii_breaks`, Blink's table. The printable ASCII
  characters on either side of a pair Blink keeps whole and UAX #14 breaks
  are classes of their own (`BreakClass::AsciiExclamation` on, 13 of them,
  `BreakClass::uax` giving each its UAX #14 class), and those before such a
  pair states of their own: the class data and pair table `linebreaks`
  reads are UAX #14's, worked out from upstream's at compile time, with
  those classes' rows and columns copied from their UAX classes', and
  where Blink keeps a line whole the pair's break bit swapped for
  `GLUED_BIT` (the mandatory break bit, alone: no break to `linebreaks`).
  Rows are 64 wide. `linebreaks` is upstream's code: no test of its own a
  character, the same lookups.
- `pieces`: `linebreaks`, and the breaks it drops for Blink's, each with
  whether it is glued. A run cosmic-text's shape cache hasn't seen it
  shapes in those pieces, each through the cache ("src/", "lib/", as when
  each was a word of its own), and nowhere else: its word loops read
  `linebreaks` as before.
- `split_at_safe` reads the UAX classes.

`breaks_between_printable_ascii_are_blinks` checks every pair of printable
ASCII characters in contexts that change UAX #14's state around it against
upstream's tables: `linebreaks` breaks where both do, and `pieces` gives
UAX #14's breaks, glued where Blink doesn't break.
