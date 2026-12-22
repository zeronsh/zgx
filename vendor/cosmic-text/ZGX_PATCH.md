# zgx patch to cosmic-text 0.19.0

Vendored from crates.io `cosmic-text` 0.19.0 (MIT OR Apache-2.0, license files
unchanged; `src/aaa.rs`, ported from Skia, is BSD-3-Clause, its licence in
`LICENSE-SKIA` and the file's head) and published as `zgx-cosmic-text`, its library still
`cosmic_text`, which zgx's crates depend on by path and version
(`cosmic-text = { package = "zgx-cosmic-text", … }`): they build from
crates.io with these changes and no `[patch]` section. Changes are marked "zgx patch" or "zgx:" in the source. The
crate's tests, benchmarks, fonts, samples and scripts are left out, and
`check/` is new.

## Why

Shaping is the largest share of zgx's CPU while text streams: about 40% of
the lab workload's streaming frames, a fifth of the heavy dashboard's. Each
tick reshapes the lines whose text changed. With the shape-run cache most
words are already shaped, so the cost is in what surrounds the lookups:
building a cache key per word, and running the Unicode bidi algorithm on every
line, which allocates its per-byte tables.

## What

1. **One reusable cache key.** `shape_run_cached` built a `ShapeRunKey` (a
   `String` of the word and copies of its attributes) for every word it
   looked up. The shape buffer now keeps the last key and refills it; its
   default attributes are rebuilt only when they differ.
2. **No bidi analysis for plain ASCII lines.** A line of ASCII without
   paragraph separators (`\n`, `\r`, U+001C–U+001E) holds no right-to-left
   or explicit embedding characters, so the bidi algorithm finds one
   left-to-right paragraph at level 0: one span over the whole line.
   `ShapeLine::build` builds that span directly. So does `build_mixed` for
   a line beyond ASCII that `classify` finds nothing right to left, no
   bidi control and no paragraph separator in, by one look at its bytes
   (`LineKind::LeftToRight`: accents, `—`, `…`, emoji); the rest takes the
   upstream path. `classify_finds_every_character_that_needs_the_analysis_or_hints`
   checks every code point the analysis treats otherwise than a
   left-to-right paragraph's is caught. ASCII's path is a copy of
   `build_spans` with no bidi in it at all, so a line beyond ASCII costs it
   nothing (the gate's lab-scroll, such text, runs 4.5% fewer
   instructions).

3. **Span attributes by id.** A rich text's line has attribute spans
   (zgx gives each run of a paragraph its own, with its metrics and
   metadata). For every word, the shape-run cache's key looked up the spans
   overlapping it, compared each with the defaults, and cloned it into the
   key, which the cache then hashed and compared whole. The spans that
   differ from a line's defaults now get ids from the cache's intern table
   once a line (`ShapeBuffer::line_spans`). A word's key holds the
   overlapping spans' ranges and ids, so it is equal to another exactly when
   the attributes are. The intern table only grows (`trim` never prunes it,
   as it never pruned the defaults): one entry for each distinct set of
   attributes. zgx's span metadata is the run's index in its paragraph, so
   that is about the longest paragraph's run count times the styles it uses.
4. **Ids from the cache they were given by.** A renderer at rest replaces
   its shape-run cache, and the new cache numbers attributes from 0 again.
   The key kept for reuse still held the old cache's id for its defaults,
   so a word shaped next under the same defaults went into the new cache
   under an id the new table could then give other attributes, and their
   words were served its glyphs (a bold label drawn regular). Each cache
   now has a generation of its own (a clone too: its table diverges), and
   a key from another's re-interns its defaults (zgx-gpu's
   `tests/word_cache.rs`).

## Checked

`check/` lays out 4,000 random lines (ASCII with every control and
separator, a quarter mixed with accents, CJK, Hebrew, Arabic, emoji and bidi
controls) at four widths and wrap modes with this crate and with upstream,
and requires identical glyphs, positions, levels and lines to upstream
shaping every run afresh (without its word cache, so the patched cache is
checked never to change what is drawn):

    cargo run --release --manifest-path vendor/cosmic-text/check/Cargo.toml
    cargo run --release --manifest-path vendor/cosmic-text/check/Cargo.toml -- bench
    cargo run --release --manifest-path vendor/cosmic-text/check/Cargo.toml -- bench mono
    cargo run --release --manifest-path vendor/cosmic-text/check/Cargo.toml -- kept

The faces this crate chooses for Chinese where upstream doesn't, on purpose
("PingFang on macOS 26": PingFang through the platform, then Heiti SC or TC,
where upstream takes Arial Unicode MS), are left out of both font systems, so
both take the same face and the comparison stays exact; text in those faces
is checked in zgx-gpu (`chinese_text_on_macos_draws`).

A layout is counted apart where upstream shaped a glyph of infinite or no
advance and this crate shaped none (`advances_finite!`): upstream divides
by a face's zero units per em, macOS's GB18030Bitmap, which this crate
passes by ("A font without units per em is no font", below). Upstream's
layout then shows `inf` or `NaN`, or loses the visual line such a glyph is
in. Rich text 120, a line of ASCII and controls with a tab, is that last
case: upstream shapes its `\x08` and `\x00` (in a monospace span) with
GB18030Bitmap, their advance infinite and the tab stop after them `NaN`,
and its word wrap drops the visual line holding bytes 0 to 17; this crate
shapes them with another face and draws the line, one more than upstream.
With GB18030Bitmap removed from upstream's fonts, every layout is identical
and none is counted apart. `kept` lays the texts out only with this crate,
monospaced and with an installed monospace face, with fonts kept against
nothing kept ("A run's first font is kept", below).

15,076 layouts are identical, and so are 8,451 of the same texts in up to
four spans of different weight, family, metadata and size, cut at random
places (`set_rich_text`); 3,582 differ only by GB18030Bitmap, as above
(12,033 identical without it); on 968 (lines mixing paragraph directions)
both versions panic, as upstream documents. 11,307 monospaced layouts are
identical with fonts kept and with none. Reshaping a
streaming transcript's last seven 105-byte lines takes 40.2 µs a tick instead
of 48.7 µs (M5 Max), and zgx's headless lab stream lays out in 0.047 ms a
tick instead of 0.061 ms.

## Axis ranges from the font file

A font file can give a variation axis a minimum above its maximum, and neither
skrifa nor swash checks: upstream's weight clamp in `swash.rs` called
`f32::clamp` on that range and panicked, so one malformed installed or
registered font ended the process the first time its glyphs were drawn. It
goes through `clamp_to_axis` (`src/lib.rs`), which never panics, as
`read-fonts` guards its own. `variation_axis_tests` in zgx-gpu's
`src/text.rs` shapes and draws a font with its `wght` or `opsz` axis
reversed.

## Font matching without reopening font files

Each new family, weight and style asked for (`get_font_matches`) scored every
installed face, and for every face of another weight mapped its file to see
whether a `wght` axis spans the weight asked for: about 800 faces and 4 ms
per new style on macOS, at startup and again the first time an app shows,
say, bold or monospace. The axis range is now read once per face and kept
(`src/font/system.rs`, "zgx patch"). `FontSystem::new_with_db`,
`weight_axis` and `set_weight_axis` let zgx-gpu load the system's faces and
their axes from a cache instead of opening their files (`font_cache.rs`).

## The word cache sweeps every eighth shaping frame

`ShapeRunCache::trim` visited every cached word on every call, and zgx
calls it on each frame that shapes text: a dashboard changing a few values
a frame swept a table of thousands each time, and zgx dropped the whole
table every 512 texts shaped to bound its size, after which every word was
shaped again. The sweep now runs every `TRIM_PERIOD` (8) ages, a word
lives `keep_ages` to `keep_ages + 8` ages unused, and a table left more
than twice as large as what it holds is shrunk, so zgx no longer
drops it (`len` and `is_empty` report its size). zgx-gpu's
`tests/word_cache.rs` checks it stays the size of what is shown.

A run's key now holds its direction (`ShapeRunKey::rtl`): upstream keyed a
word by its text and attributes alone, so a word shaped right to left (in
a bidi line) could be served for the same text left to right. Kept longer,
words made that reachable, and `check/` caught it on a mixed line; with the
direction in the key, how long a word is kept cannot change what is drawn. This is
an upstream bug (0.19.0's `ShapeRunKey` has no direction), worth fixing
there; the one-field change is all it needs.

## Tab stops only in lines with tabs

`ShapeLine::build` sliced every glyph's text to see whether it was a tab
before laying out tab stops. It now looks only in a line that has a tab
(one byte search); `check/` finds every layout identical.

## A cached word is looked up without comparing attributes

Every word shaped looked its run up in the shape run cache, and each
lookup compared the line's default attributes with the reused key's (a
whole `Attrs`, a family name among them), queried the attribute spans
even when there were none, and on a hit compared the key's attributes
again, whole; a miss cloned them, family string included. Now the cache
gives each set of default attributes an id (`ShapeRunCache::intern`) that
keys compare and hash, keeping the attributes behind an `Arc`; a line's
words check its defaults once (`ShapeBuffer::run_key_line`); and an empty
span map is not queried. `check/` finds every layout identical.

## Attributes are borrowed, not copied out

`AttrsList::get_span` built the default `Attrs` (a copy of every field, the
font-feature list cloned) for every lookup, even one a span answered, and
shaping called it for each glyph. It now builds them only when no span
holds the index. Without spans, `shape_fallback` takes a run's attributes
once rather than for each glyph, `ShapeWord::build` has no spans to compare,
and the word cache key and decoration check borrow the defaults
(`AttrsList::defaults_owned`). An ASCII run skips the per-character script
lookup: ASCII is all Common or Latin, which the lookup skipped anyway.
`check/` finds every layout identical.

## A visual line's display order goes into a kept list

`ShapeLine::reorder` returned a new list of ranges for every visual line
laid out, the usual all-left-to-right line included. It now fills a list
kept in the `ShapeBuffer`. `check/` finds every layout identical.

## No font at all shapes to nothing

With no font installed, or none fontconfig finds (a minimal system, a
container), `shape_run` and `shape_skip` panicked (`no default font found`)
for every run of text, every frame: zgx contained the panics, and its window
drew nothing at all. A run with no font now shapes to no glyphs, so
everything but the text draws, and the first such run says once on stderr
why the text does not show. `font_cache`'s
`text_shapes_to_nothing_with_no_font_installed` and the Linux `no-fonts`
probe check it.

## A run's first font is kept for its attributes

Every run shaped without the word cache (a new value: a dashboard's figure)
looked its attributes' font matches up by an owned key (`get_font_matches`)
and walked them to its family's face again (`FontFallbackIter::next`). For a
family other than monospace, which looks at each word's characters, that face
depends only on the attributes, so `FontSystem::first_font` keeps it with the
matches for the last eight attribute sets runs shaped with (a font without an
optical size axis matching at any size, as `get_font_at` instances it once).
`shape_run` starts its fallback search past the face it knows. Both are
forgotten when the font matches are (`db_mut`, or the cache's limit).
`shape_run` is out of line, so the word cache's path through `Shaping::run`
keeps its code. zgx-gpu's `first_font` test shapes texts in turn under
changing families, weights, sizes and scripts, with characters only another
font has, to the same glyphs from the same fonts as each alone.

A family with no face of its own is kept too. Its search goes on to its
fallbacks, by the run's scripts, and looks at no word's characters, so what it
finds is kept for runs of the same scripts, with where it stopped, in a list
of its own (`first_fallback`): a family with a face pays nothing for it. A plain
`SansSerif` on macOS comes here: each new word walked all 819 font matches
comparing family names, a quarter of mounting a 40 KB document.
`check/`'s `kept` mode covers the default family too: 11,307 layouts are
identical on macOS, kept against nothing kept, with mixed scripts and languages
changing as it goes.

Monospace is kept too. With a face of its own, its search gives that face
first whatever the word, but as it does it weighs every fixed-width face
against the word's characters, for the faces it gives next. That cost was
paid for every new word: each line a terminal printed scanned every
installed face (a quarter of an engine-drawn terminal's CPU while output
streamed on macOS, more with Windows' fonts). A kept monospace face is now
used at once, and the search takes its first step only when a character is
missing from it (`shape_run`'s `searched`), leaving it where a search from
scratch would be. A face is kept only when it is the family's own
(`FontFallbackIter::is_default_face`): without one, the search gives the
fixed-width face with most of the word's characters, which depends on the
word. The `first_font` test adds monospaced runs whose characters only a
second fixed-width face or a proportional one has; `check/`'s `kept` mode
(below) lays its texts out monospaced, whole and in spans, with an installed
monospace face, kept against nothing kept: 11,307 layouts are identical on
macOS (Menlo). Shaping a terminal's tick of 24 new lines (`-- bench mono`)
takes 32 µs instead of 135 µs, and 1,100 µs upstream.

`FontSystem::query_face` finds a family's face at a weight and style once,
forgotten with the font matches (`db_mut`): zgx-gpu asks it for each
fallback family of a text whenever the text is laid out anew, and a
`fontdb` query reads every installed face's names.

`ShapeRunCache::clear` empties the word cache at once. `trim` sweeps only
every `TRIM_PERIOD` ages (above), so it cannot drop runs shaped with a font
that was just replaced; zgx-gpu's `FontData::replace_in` clears it, and its
`font_replace` test checks a replaced font measures and draws as a fresh one.

## A font without units per em is no font

macOS has a bitmap-only face, GB18030Bitmap, with no `head` table: its units
per em read as 0, so every advance it gave divided by zero. Monospaced text
fell back to it for CJK (it is marked monospaced), and the line took
infinite width: nothing after the first CJK character showed, and the
text's box broke its layout. `Font::new_at` now gives no font for a face
without units per em, so fallback passes it by (to Arial Unicode MS, or
PingFang). zgx-gpu's `cjk_in_monospaced_text_takes_finite_room` checks it.

## Words break with a hyphen

Text whose features carry `FontFeatures::HYPHENS` (`_hyp`, a tag outside
OpenType's two tag spaces, so no font has it) breaks words at the points
`FontSystem::set_hyphenator`'s function gives, a hyphen (U+2010, or `-`)
ending the line, and after a soft hyphen (U+00AD), as CSS's
`hyphens: auto`. Nothing is kept per line: `BufferLine::layout` works out
a line's points and shapes the hyphen for the layout that needs it,
into the font system's `ShapeBuffer`, which `layout_to_buffer` takes
(`ShapeLine::hyphenate`). Text without the tag, and every process that
never sets it (`note_hyphens`), pays one test.

## Emoji presentation takes a color font

A cluster asking for emoji presentation (U+FE0F after it, or a keycap's
U+20E3) is missing from a font without color glyphs (`Font::is_color`:
`COLR`, `CBDT` or `sbix`, read when asked), so fallback reaches the emoji
font, as browsers do: Windows' Segoe UI has `1` and the keycap mark, and
drew 1️⃣ in black. Found as a run's scripts are (`run_scripts`), in text
beyond ASCII; with no emoji font installed, the text glyphs stay.

## A line's kana or hangul say its Han characters' language

Han characters took the fallback font of the system's language, so on an
English system a Japanese line's kanji came from another font than its kana
(Arial Unicode MS beside Hiragino Sans on macOS). A line beyond ASCII with
kana (or hangul) is built again (`build_hinted`) with `FontFeatures::HAN`
(`_han`, 1 Japanese, 2 Korean, no font's) on its attributes: its Han
characters take Hiragana's (or Hangul's) fallback list, and the shape-run
cache, keyed by attributes, keeps its runs apart from a Chinese line's
without a change to its key. zgx-gpu's
`kanji_in_a_japanese_line_come_from_its_kana_font_whatever_the_system_language`
checks both, a Chinese line before and after.

An app's language comes first (`FontSystem::set_language`, from zgx's
`ui.i18n` locale): set to Chinese, Japanese or Korean, it decides every
line's Han and the kana hint stands down. Setting it rebuilds the fallback
lists and clears the shape-run cache, whose glyphs carry the old lists'
faces. The lists name Han's languages `ja`, `ko`, `zh-HK`, `zh-TW` and
`zh-CN` (`han_unification`), which a system locale such as `ja-JP` never
matched, so upstream gave a Japanese system Chinese Han; `han_locale`
maps any locale onto them.

A text's own language (zgx's `lang`, HTML's; zgx-cosmic-text 0.19.8) comes before both: zgx sets
`_han` on its attributes (1 or 2, 4 simplified Chinese, 5 traditional, 6
Hong Kong's, 3 another language), and the hint and the app's language
fill only the spans that say nothing (`hinted`). Chinese has no script of
its own to look its fonts up by, so `Fallbacks` keeps the three Chinese
lists beside the locale's (`chinese`, built with the others), and
`run_scripts`, as it finds a run's Han, notes their language in the shape
buffer (`ShapeBuffer::han`), which the search reads for Han's fallbacks: a
Chinese quote in a Japanese app gets a Chinese face whatever the locale.
ASCII runs pass as before, and the search looks only when it reaches Han's
fallbacks.

## PingFang on macOS 26

macOS 26 keeps PingFang (its simplified, traditional and Hong Kong Chinese
faces) in `FontServices.framework`'s `Reserved` directory, where Core Text
finds it, and not in the font directories `load_system_fonts` reads. The
fallback lists named only PingFang, so Chinese Han drew in Arial Unicode MS
whatever the Chinese. `load_pingfang` loads that file after the system's
fonts if no PingFang face is loaded (another macOS has it in
`/System/Library/Fonts`), and the lists name Heiti SC or TC after PingFang
in case the file moves. zgx-gpu's
`chinese_text_on_macos_takes_the_systems_chinese_face_in_each_chinese`
checks both.

## Faces with nothing to draw

A face whose glyphs have no outlines, bitmaps or color layers swash can draw
(no `glyf`, `CFF `, `CFF2`, `sbix`, `CBDT`, `EBDT` or `COLR`) gives no
`Font` (`Font::new_at` returns `None`, as it does for a face without units
per em), so fallback takes the next face that covers its text. macOS 26.4's
`PingFangUI.ttc`, the file `load_pingfang` loads, keeps its shapes only in
Apple's `hvgl` table: from 22fb994f7 to zgx 0.1.7 every Chinese character
shaped in it and drew blank. Now Heiti SC or TC, which the lists name after
PingFang, draws Chinese there. The check is once a face, as it loads.
zgx-gpu's `undrawable_fonts` test strips a font's `glyf` and checks its text
falls to the next face; `chinese_text_on_macos_draws` checks Chinese lights
pixels.

On macOS an `hvgl` face is a font, flagged `needs_platform_outlines`: zgx-gpu
draws its glyphs through Core Text (`core_text_glyphs`) where swash gives
none, at the weight they were shaped at (PingFang is one variable face,
Medium by default). There Chinese draws in PingFang itself again; elsewhere
`hvgl` faces are passed by as above.

## A paragraph's words for a layout outside a line (zgx-cosmic-text 0.19.8)

zgx-gpu lays out a paragraph that this crate shapes as one left-to-right span
from its words, kept and shared between texts, without a `BufferLine`, a
`ShapeLine` or `layout_to_buffer` (zgx-gpu's `prepared_words.rs`). What it
needs of this crate, all additions:

- `plain_words(line, word)`: the line's words and blanks as
  `ShapeSpan::build` finds them (the same `unicode_linebreak` breaks and
  blank split), or false for a line `build` treats otherwise: a tab, a soft
  hyphen, a line `classify` finds may need the bidi analysis or a language
  hint, a break between two ASCII punctuation marks (the ligature probe).
  It is `plain_line` (the bytes alone, one pass stopping at the first that
  disqualifies, as most text that doesn't qualify is turned away: a line
  break) then `line_words`.
- `ShapeWord::plain(font_system, word, attrs_list, blank)`: a word shaped
  alone, as the shape-run cache already shapes runs. It resets
  `shape_buffer.run_key_line` first, as `build_spans` does: the run key keeps
  the last attribute list's address, and a list since freed or moved could
  share it, its attributes another's (a run shaped at another size).
- `ShapeGlyph::laid`: `layout` for a left-to-right glyph placed outside.
- `line_han(font_system, line)`: the language a line's kana or hangul say
  its Han characters are in, as `build_hinted` takes it, for text measured
  apart from its line: zgx-gpu's min-content copy of a line (a word to a
  line, a word of kanji alone) takes it as `FontFeatures::HAN`.
- `LayoutRunIter::from_paragraph(text, layout, height_opt, line_height)`: the
  runs of such a paragraph's `LayoutLine`s, as `from_lines` gives a buffer
  line's (`next` shares their walk, `next_in`).

zgx-gpu's `plain_text_from_its_words_lays_out_as_its_line` and
`rich_paragraphs_from_their_words_lay_out_as_their_line` check that its
glyphs, runs and sizes are this crate's, bit for bit, at every width.

## A sweep without the trim's period (zgx-cosmic-text 0.19.8)

`ShapeRunCache::sweep(keep)`: the words not looked up in the last `keep`
sweeps go, at once and without shrinking the table, for a host with no
renderer to trim the cache as it draws (zgx-gpu's `TextServices`, through
its text cache once the cache has grown past what the last sweep left).
`trim` sweeps only every `TRIM_PERIOD` ages and shrinks the table after,
which rehashed every word a sweep kept.

## A family's nearest face for a weight it lacks (zgx-cosmic-text 0.19.10)

`default_font_match_key` took a run's own family only where it has a face
of exactly the weight asked for (or a variable face spanning it). Most
installed families have Regular and Bold alone, so Medium (500) text in one
drew in another family: the first in the platform's fallback list that has
a Medium (Noto Sans on Linux). Failing an exact weight, it now takes the
face fontdb's query picks for the family (CSS font matching: 500 takes 400
first). `get_font_matches` puts that face first among the match keys and
marks it (`FontMatchKey::query`, in the key's padding: keys stay 20
bytes), so it is the first key or none. Where fontdb found none (the family
isn't installed) nothing more is looked at. A face that can't be drawn
(`Font::new_at` gives none: a bitmap-only face, or an `hvgl` one off macOS)
is passed to the script fallbacks, as an exact-weight face is, so Chinese
falls through to its fonts as before. zgx-gpu's
`a_family_without_the_weight_asked_for_draws_in_its_nearest` checks it,
under each platform's first fallback family's name.

## An ASCII run's script read from its bytes (zgx-cosmic-text 0.19.11)

`shape_fallback` asked harfrust to guess each run's segment properties,
which looks up every character's script until it finds one that isn't
Common, Inherited or Unknown. For an ASCII run the answer is known from its
bytes: Latin if it has a letter, none otherwise (every other ASCII character
is Common). The direction is set before, and the guess sets no language.
`guess_script` sets that script, and still guesses any other run. A
dashboard's changing values (digits, a unit) were most of what the heavy
dashboard shapes each frame: its flush is 0.78% shorter. Its test checks all
128 ASCII characters and mixed runs against the guess.

## A run on a grid of cells (zgx-cosmic-text 0.19.12)

`Attrs::cell_grid` (in EM, as tracking is; kept in `padding_opt` as a
NaN's payload, `LetterSpacing::grid`, which no padding is, so `Attrs` is
no bigger and copies, compares and hashes as before, and only a run with
padding reads it: a field of its own made every attribute copy, comparison
and hash dearer, +0.31% in zgx's mount-text gate cell, and decoding it from
`letter_spacing_opt` masked every glyph's tracking, +0.25% in lab-stream):
each cluster
of a run takes exactly its characters' cells, their widths as
unicode-width tells them (as a terminal places them), its glyphs moved
together to sit centred in them (`snap_to_cells`, after shaping and the
fallback fonts, beside the span padding pass). A fallback font's glyph a
little wider or narrower than the grid's then moves nothing after it: in
macOS's monospaced font, braille falls back to a font 1.14 cells wide, so
a spinner (⠋ Loading) pushed every character after it off the grid. Unlike
`Buffer::set_monospace_width`, which rounds each glyph's advance, a cluster
of several characters (a conjunct) takes their cells, and a glyph is
centred, not left at its cell's start. zgx-terminal draws its runs on the
grid; zgx-gpu's `a_run_on_a_grid_takes_its_cells_whichever_font_draws_it`
checks braille, a letterlike symbol, Thai, a combining accent and plain
letters with the platform's fonts. The padding pass skips a grid, and a NaN
compares and hashes by its bits, so grids of other cells are other keys. The crate depends on `unicode-width`.

## Shaping's scratch at rest (zgx-cosmic-text 0.19.13)

`FontSystem::rest` gives back `ShapeBuffer`'s buffers. They hold what the longest
text shaped since left there, kept for reuse: a visual line's lists, one per line
of that text, for as long as the app runs. zgx-gpu calls it as a window goes idle.

## Inline boxes (zgx-cosmic-text 0.19.14)

A span can be an atomic inline box (CSS's inline-block): `Attrs::inline_box`
makes it one, its text one U+FFFC per box: an `InlineBox` of a width, a
height, its baseline below its top, and an `InlineAlign` (CSS's
`vertical-align`: baseline, middle, text-top, text-bottom, top, bottom, or
raised). A box lives in its span: marked in `padding_opt` as a negative NaN
(`LetterSpacing::INLINE_BOX`; the cell grid is a positive one), its size and
alignment in its features as private tags (`_ibw` and the like, as `_hyp`),
which no font is given, a box's span being never shaped. So `Attrs` is no
bigger, and neither is `AttrsList` nor `BufferLine`, which plain text builds
for every line (`boxes_make_no_list_or_line_bigger`: a 16-byte list on
`AttrsList` made every prepared text's frame bigger). A line holding a box
says so (`BufferLine::set_inline_boxes`, or `Buffer::find_inline_boxes` for a
buffer's lines, after its text is set): a bool in the line's padding, which
setting its text or attributes again clears and a split works out again.

A box is never shaped. Its character is a word of its own (U+FFFC's line
break class is CB: a line breaks before and after it), and a word holding one
goes apart (`build_boxed`, behind a test of its line's flag, which
`BufferLine::shape` passes in `ShapeBuffer::boxes`, on the complex path, which
ASCII never takes): its runs split at each box, whose characters
become glyphs of their own (`box_glyphs`), as wide as the box, drawing nothing
(their font's space, or no font at all where it has none: an icon font's
`.notdef` shows), flagged `CacheKeyFlags::INLINE_BOX` (and
`INLINE_LINE_TOP` or `INLINE_LINE_BOTTOM`), never in the shape-run cache. A box
takes its own character alone, so marks after it are text. Its
`ascent` and `descent` are how far the box reaches above and below the
baseline, from the run font's ascent, descent and x-height (half an em where
its OS/2 table has none, as CSS takes it), and its `x_offset` the run font's
strut.

A line holding a box takes CSS's line box (`ShapeLine::inline_line_box`, cold,
for a line said to hold boxes and which holds one): as far above the
baseline as any run reaches (its ascent and half its leading), any box, or a
box's strut, and as far below; then boxes at the line's top or bottom, a
taller one growing the line down (or up). It is written as the line's
`max_ascent`, `max_descent` and `line_height_opt`, so `layout_runs` places the
line as it places any (no glyph centring left over), and each box glyph's
`y_offset` says how far its top is above the baseline, for the host to place
what it holds. Every other line is laid out as before: the check is one bool a
line (`ShapeLine::boxes`). `inline_box_tests` check a box's room, a tall box
growing only its line, breaking around a box, each alignment, a box kept in
its span, a split line keeping its boxes, and a line said to hold boxes but
holding none laid out exactly as one that isn't.

## A kana run's Han in a Chinese face; the last stage once a character

A Han run beside kana is taken for Japanese, and Japanese faces lack
simplified forms (车, 见 in "明天在车站见面吧" after a Japanese sentence).
Hiragana's, Katakana's and Hangul's lists name no Chinese face and nor does
the common list, so the search went to its last stage, every face in turn,
and drew them in the first that had them: Arial Unicode MS on macOS. On an
iOS simulator, where PingFang is loaded last, that stage loaded some 400
faces, 14 ms on a paragraph's first layout. A kana or Hangul run now tries
the Chinese list after its own (its run's Chinese where `han` says one,
simplified otherwise), as Core Text's cascade does.

That last stage loads each face it looks at, so it now runs once a
character: `FontSystem::scanned` keeps the first face it found holding each
character it was asked for, or none, and a word whose characters it has all
looked for takes those faces (in their order) without looking again. It is
forgotten when the database can change (`db_mut`). `FontSystem::full_scans`
counts the stage's runs. zgx-gpu's `simplified_han_after_kana_takes_a_chinese_face`
and `every_face_is_looked_at_once_a_character` check both.

## What shaping keeps, counted (zgx-cosmic-text 0.19.14)

`FontSystem::cache_bytes`: about the bytes shaping holds between runs, for
zgx's memory report (`zgx inspect memory`'s "text shaping buffers and
caches"): `ShapeBuffer::heap_bytes` (cached shape plans and harfrust's buffer,
through zgx-harfrust's `heap_bytes`; the spans, words, lines and hyphenation
it reuses) and the font searches' caches (matches, first fonts and
fallbacks, `scanned`, codepoint support, weight axes, monospace ids, the
parsed-font table). Walked when asked; nothing is counted as text shapes.
zgx-gpu's `shaping_counts_the_buffers_and_caches_it_keeps` checks it.

## A face's own line metrics (zgx-cosmic-text 0.19.15)

`Font::line_metrics`: ascent, descent and line gap over units per em, as
Chrome reads them for CSS's `normal` line height: `hhea` on macOS, and
elsewhere skrifa's metrics (OS/2's typographic ones where `USE_TYPO_METRICS`
is set, else `hhea`), as FreeType gives Chrome. `FontSystem::primary_font`:
the face a family's first character would take (its first face, or the
first fallback for a family with none installed, through the matches shaping
keeps), and `FontSystem::primary_line_metrics` that face's metrics cached by
family, weight and style. `FontSystem::primary_line_pitch` keeps the pitch a
caller works out from them by a `PitchKey`, two words compared as they are
(the caller's packing of size, weight and style, and a named family's name
by its `Arc<str>`'s address, which the kept pitch holds), and
`FontSystem::kept_line_pitch` reads it back: a layout checks the key it last
found, or looks through a dense array of keys, and the family, attrs and
name (`PitchAsk`) are asked for only where a key isn't kept, a copy of a
name not seen before found by its letters. Each cache holds at most 64 and
is forgotten in `db_mut`. zgx-text's `line_pitch_is_the_fonts_own`,
`a_kept_pitch_is_the_familys_by_name` and
`line_pitch_on_macos_is_chromes` check them.


## A line's strut (zgx-cosmic-text 0.20.0)

`LayoutRunIter::last_strut`: the ascent, descent and line height of the text
of the line `next` last gave, its own (`max_ascent`, `max_descent`, its
height). Asked of the iterator, not kept on each run, so walking lines pays
nothing for it. zgx-gpu places each line's baseline from it at its own
scale, as CSS does in device pixels (the ascent and descent each rounded, the
half leading above floored: zgx-text's `Baselines`). A CSS line box
(`inline_line_box`) is marked `LayoutLine::css_box` and has no strut: its
baseline stays where layout put it. The flag sits in the line's padding, as
any more would make every line larger and each copy of one longer.

## The platform's fallback, tracked

`FontSystem::set_platform_fallback` installs a platform's own choice of face
for a character a run's face lacks; `FontFallbackIter` asks it after the
run's family and before the fallback lists (`platform_face`), for the word's
non-ASCII characters, once a character, weight, size and run face
(`FontSystem::platform_faces`, forgotten with the database). It is given the
run's own face (the one its family's query picked; none for a family not
installed), which the platform's search starts from, as Blink's does from
the run's font: Core Text's cascade from an app's font differs from the
system font's. It gives a face
by PostScript name and file: the file is loaded if the database lacks it,
and a variable face's named instance (Core Text's
`.CJKSymbolsFallbackSC-Medium`) is found as the face it instances, in the
same file, named alike up to the style, at the weight it gives. zgx-gpu
installs Core Text's on macOS (`core_text_fallback`). A run whose family has
no face of its own takes its scripts' fallback from `first_fallback` only
when the platform has no face for its characters, which go by characters,
not scripts.

Before the platform's own pick, `platform_face` tries the language's
standard fonts (the `standard` given with it; Chrome's per-script
`webkit.webprefs.fonts.standard.<script>`): Hiragino Kaku Gothic ProN for
Japanese, Apple SD Gothic Neo for Korean, PingFang for Chinese. The language
is the text's own where it says one (`FontFeatures::said_language`, `_han`
from `lang` and not from a line's hint, which marks its guess `_hhn`,
`HAN_HINTED`), else the font system's. `shape_run` notes it for each run
beyond ASCII (`ShapeBuffer::said`), and the platform's picks are kept by it:
a `lang="ja"` line in an English app is wholly Hiragino, as in Chrome,
where its kanji took PingFang and its kana Core Text's own pick. Han
saying no language takes Core Text's pick as before.

On macOS the platform is asked at `Attrs::platform_size` where set (the
text's size on the device; 0: the optical size), as Chrome, laying out in
device pixels, asks Core Text at 2x for twice the CSS size, and Core Text
gives a size its own cut (PingFang's Display cut from 20 px). Optical size
and tracking stay at the optical size. `first_fallback`'s memo keys on it
too. Elsewhere there is no such field and nothing changes.

Core Text sets Apple Color Emoji larger below 25 pixels on the device (a
16 px emoji is 20 px at 1x: its advance with no optical size, which is how
Blink makes its fonts), and Chrome lays it out and draws it so.
`FontSystem::set_emoji_size` (macOS) takes the size Core Text gives a size
on the device. Its glyphs are advanced by it as they are shaped
(`emoji_sized`, cold: Apple Color Emoji's alone, by `Font::is_apple_emoji`),
and zgx-text draws them at it. The shaped-run cache keys on the optical and
device sizes already.

A face with a `trak` table (and `STAT`, no `sbix`) is tracked: the table
applies at the optical size (pixels) as harfrust's point size
(`Font::new_at`), as Chrome's advances include it, HarfBuzz applying it
where Chrome shapes: SF (system-ui) and the faces the platform's fallback
gives alike. Without a point size harfrust takes 12, where SF's tracking
is 0, so SF matched Chrome at 12 px alone. A tracked face is an instance a
size (`Font::sized`). Instances a size, tracked or with an optical size axis,
are kept at most `SIZES` a face and weight, the size farthest from the one
made going (`load_font_at`, out of line: a hit is the lookup it was, and
the font system is one pointer larger than it was, the platform's state
boxed).
zgx-gpu's `cjk_cascade` checks each glyph class at 12 to 28 px and three
weights against Core Text's own advance.


A record separator (U+001E) ends a line as a line feed does (`LineEnding::Rs`,
`LineIter`): an editor's own break inside one of its lines (a note's soft
break, a table cell's line), so the text's lines stay the editor's and a
line can show several rows.

A glyph's hinted outline is kept by glyph and size (`Hinted` in
`swash.rs`), so a glyph rasterized again, at another subpixel place or after
its image was dropped, is drawn from it, not scaled and hinted again:
hinting moves points the same at every place, the place's offset applying
after. Its image is the one `Render` draws, byte for byte (zgx-text's
`each_place_is_drawn_from_one_hinted_outline_as_by_itself`). Colour,
bitmap, thickened, slanted and pixel-font glyphs aren't kept. The map is
made by the first glyph kept, holds at most 2,048 outlines, and is dropped
by `SwashCache::release_hinted` (zgx-gpu's `trim`, a renderer at rest).

Up to 32 shape plans are kept (`NUM_SHAPE_PLANS`), not 6, first made first
dropped as before. A feed in several scripts, faces and feature sets (a chat
in Latin, CJK, Cyrillic and Devanagari, with bold and code) uses about 94
plans; with 6 kept its next words kept wanting the plans just pushed out,
and zgx's startup bench made 600 (7% of its start). At 32 it makes 121 (64
make 103, 128 make 94). The cache grows only as plans are made: about 1 KB a
plan (360 bytes a slot and the plan's own), so 34 KB held at most, where 6
held 9 KB. `FontSystem::shape_plans_made` counts them for a test.

## A common family at its nearest weight (zgx-cosmic-text 0.19.20)

`Fallback::common_at_any_weight`: a fallback whose common families are a
priority order (zgx-text's `SystemFallback`, fontconfig's `sans-serif`
sort on Linux) has each family taken at its nearest weight when it lacks
the weight asked for, before the next family is looked at. fontconfig, and
Chrome's fallback on Linux through it, rank family before weight: a regular
CJK character falls back to WenQuanYi Zen Hei, whose one face is medium,
ahead of Droid Sans Fallback's regular. By default (`false`) a common
family is taken only at the weight asked for, as before.

## An app's font hides a system face of its family (zgx-cosmic-text 0.20.1)

A family asked for by name whose faces include one loaded from bytes
(`fontdb::Source::Binary`, a font an app gave) is drawn in the app's faces
alone, as CSS's `@font-face` family hides a local font of the same name.
fontdb's query takes the face loaded first among equals, and system faces
(files) load first, so an app's own DejaVu Sans lost to the system's; and
at a weight the app's faces lack, the system's face of that weight won
outright. `query_app_first` (`get_font_matches`, `query_face`) matches the
app's faces as fontdb does, in a database of them alone, and
`default_font_match_key` looks at no system face of a family whose query
face is an app's. A generic family (`sans-serif`) stays the system's; a
character the app's faces lack still falls back as before.

So bold text in an app's one regular face draws in that face, thickened,
asking `get_font` for it at 700: a face not variable in weight (no `wght`
axis, `weight_axis`) asked for at another weight is given the instance it
has (`load_font_at`), not parsed again with a second shaper, and
`loaded_fonts` counts it once.

## A word's glyphs in room of their own size

`shape_fallback` reserves room for a run's glyphs exactly (`reserve_exact`)
when the list it shapes into is empty: a word shaped alone
(`ShapeWord::plain`), which zgx's word cache boxes. `reserve` rounded a word
of one to three glyphs up to four, and boxing it moved it again. A list
already holding glyphs (a line's later runs) still grows as `reserve` grows
it.

## Linux glyph masks as Skia fills them (zgx-cosmic-text 0.20.1)

On Linux (`unix`, not Apple, not Android) `Hinted::image` fills a glyph's
outline with `aaa::skia_glyph_mask`, not zeno: Chrome's A8 glyph mask, byte
for byte. So does an outline glyph not kept (slanted, of a pixel font, or
with outlines not kept), where `Render` drew it: slanted after scaling, as
`Render` slants it. Chrome rasterizes a glyph's path with Skia's analytic anti-aliasing
(AAA), whose coverage differs from zeno's by a level or more along most
edges. `src/aaa.rs` ports the path Skia takes from
`SkScalerContext::GenerateImageFromPath`: the bounds rounded out, the path
moved to the mask's origin and its convexity found
(src/core/SkPathPriv.cpp's `ComputeConvexity` and `IsRectContour`), the edge
list (src/core/SkEdgeBuilder.cpp's analytic builder, SkAnalyticEdge.{h,cpp},
SkGeometry.cpp's chopping at y extrema, sorted by SkTSort.h's introsort), the
fill (src/core/SkScan_AAAPath.cpp: a mask blitter for a glyph up to 32 pixels
wide, a rectangle's `blitFatAntiRect` from SkBlitter.cpp, runs otherwise, as
SkAlphaRuns.h) and Skia's A8 blitter (src/core/SkBlitter_A8.cpp: source over
at full alpha), its fixed-point arithmetic kept exactly. Skia's licence is
BSD-3-Clause: its notice is at the file's head and in `LICENSE-SKIA`, and the
crate's licence is `(MIT OR Apache-2.0) AND BSD-3-Clause`.

Checked against skia-python 144.1's raster fill on some 915,000 masks (Geist
at four weights hinted and not, at every subpixel place, NimbusSans and P052's
cubics, DejaVu Sans, Liberation Serif, Instrument Serif, 4 to 424 px): every
one alike, once skia-python's coverage blend is taken as its raster pipeline
blends (`(d * (255 - a) + 255 * a + 255) >> 8`), where Chrome's A8 blitter
divides by 255 exactly; the two differ only where a row writes a pixel
twice. zgx-text's `skia_glyph_masks` pins six shapes to Skia's bytes. Other
platforms keep zeno, and so does a glyph drawn under a transform
(`swash_image_transformed`), as yet unmeasured against Skia's.

The fill gives Skia's bytes but doesn't always follow the shape of Skia's
code. A thread keeps a glyph's buffers (its path, edges and row of runs). A
mask up to 32 pixels wide is filled in the image's own bytes. A glyph's
edges, up to 256, sit in an array indexed by a byte, with a quad's state in
a cubic's fields. The fill is compiled once for each blitter. SkTSort's
insertion sorts are done by any stable sort, which gives the same order
because theirs is stable. A row of runs blends without branches, and the
bounds round out without libm. Against the port as first written, it gives
the same bytes on 2.6 million masks (twelve faces, hinted and not, slanted,
at six subpixel places, 4 to 424 px) for 19% fewer instructions at text
sizes.

## COLRv1 colour glyphs (`colr-v1`)

With the `colr-v1` feature, a glyph of a colour font with a COLRv1 paint
graph is painted from it (`colr_v1.rs`): skrifa walks the graph, tiny-skia
paints it (linear, radial and sweep gradients, transforms, glyph and box
clips, layers composited by their blend modes), unhinted, in the first
palette, as Chrome paints it with Skia. swash draws only COLRv0, so Segoe
UI Emoji (COLRv1 with flat v0 layers beside it for older renderers) came
out flat where Chrome draws its gradients. A glyph without a v1 graph, or
whose graph fails, is swash's as before. Both `swash_image` and
`swash_image_transformed` take it, fake italic slant included. The 0.11
tiny-skia dev-dependency, unused, is dropped for the 0.12 one zgx-gpu
already has.

## A slanted glyph, unhinted (zgx-cosmic-text 0.20.1)

A glyph slanted for italic asked of a face without one (`FAKE_ITALIC`) is
drawn from its unhinted outline (`hinted_glyph`; under a transform too,
`swash_image_transformed`), as Skia hints no glyph
that isn't axis aligned (its FreeType typeface's `onFilterRec`: fake
italic's skew counts). Hinted then slanted, DejaVu Sans's x-height at 15 px
snapped to 9 whole rows; Chrome's is 8.2, its top row part covered.

## Synthetic bold, stroked (zgx-cosmic-text 0.20.1)

Bold asked of a face without one (weight above 500, the face below 600) is
drawn stroked, as Skia synthesizes it (`SkScalerContextRec::
useStrokeForFakeBold`): shaping sets `CacheKeyFlags::FAKE_BOLD`, and
`LayoutGlyph::physical` the stroke's level for the text's size
(`FAKE_BOLD_LEVEL`, `fake_bold_ratio`: 1/24 of the size at 9 px to 1/32 at
36). swash emboldens by half the stroke on each side, centred, before any
slant; advances stay the face's. A face's `bold` says whether it is bold at
the weight it is instanced at.

## Tab stops as Chrome's (zgx-cosmic-text 0.20.1)

A tab goes to the next stop at least half a space past where it starts, as
Chrome 158's Blink does (a nearer stop is skipped; a later Chrome's
`TabStopThresholdCh` takes half a "0"), and a tracked face's
stops are measured in its untracked space, as Chrome's tab size is.

## Advances as Chrome takes them on macOS (zgx-cosmic-text 0.20.1)

`skia_advance`: on macOS a glyph's advance in pixels is truncated to a
whole 65536th of a pixel, as Blink takes Skia's into HarfBuzz's 16.16
positions (`SkiaScalarToHarfBuzzPosition`: a float times 65536 cast to an
int). `layout_to_buffer` and `ShapeGlyph::width` take it, and so does
zgx-text's own placement of prepared words. A glyph whose exact place is a
quarter pixel's edge (15 px Geist's often are: 25 units is 0.375 px) then
lies a hair under it and is drawn in the quarter below, as Chrome draws it.
Elsewhere advances are as before.
