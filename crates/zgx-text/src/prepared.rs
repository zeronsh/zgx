//! Prepared text: shape once, lay out at any width many times.
//!
//! Measuring a paragraph used to build, shape and discard a cosmic-text buffer
//! on every call, and the renderer then shaped it again. Here a text is
//! prepared once, keyed by what determines its shapes (the text and its font
//! runs, not colours or other paint), and kept in two tiers:
//!
//! - Shaped lines, for the renderer and for text the compact tier cannot
//!   describe. Measuring at a new width re-runs cosmic-text's line breaking
//!   over the kept shapes. About 190 bytes per character, so these go first.
//! - Compact measurements, in the spirit of Pretext: each word's advance,
//!   blank flag and line height, and glyph advances for words too long for a
//!   line. Breaking lines at any width is arithmetic over these, replaying
//!   cosmic-text's word-or-glyph wrapping exactly (the same values added in
//!   the same order). About 8 bytes per character, so the heights of a whole
//!   long transcript stay at hand. Only left-to-right, unjustified lines
//!   qualify; the rest measure from shaped lines.
//!
//! Sizes are memoised per width, and layout and the renderer break lines from
//! the same data. A text that grows (streaming) reuses every line it shares
//! with a recently prepared text.
use cosmic_text::{
    Align, BufferLine, Ellipsize, FontSystem, Hinting, LayoutRunIter, Metrics, Wrap,
};
use rustc_hash::FxHasher;
use std::{
    collections::VecDeque,
    hash::{Hash, Hasher},
    ops::Range,
};
use zgx::{rich_text::RichText, text_layout::FontStyle};
#[path = "prepared_words.rs"]
mod words;

/// Shaped lines are kept at most this many bytes (estimated), and compact
/// measurements at most `COMPACT_BUDGET`. Past either, the least recently used
/// go, down to three quarters of it at once so eviction runs rarely.
const SHAPED_BUDGET: usize = 32 * 1024 * 1024;
const COMPACT_BUDGET: usize = 16 * 1024 * 1024;
/// Shaped text a renderer does not draw is kept to this (see `trim`): a few
/// rows scrolled away or a value switched back. A dashboard whose live values
/// all change every frame held about 1.3 MB more heap at 512 KB, for no
/// measurable CPU difference.
const UNDRAWN_BUDGET: usize = 64 * 1024;
/// Past `UNDRAWN_BUDGET`, what is kept of it: half, so a text that changes as
/// it is drawn (a counter, a header rolling its count) trims once in many
/// frames rather than in every one it shapes, each of which would otherwise
/// put it just past the budget again (a 54-character label: every frame, and
/// once in 7 with this).
const UNDRAWN_KEPT: usize = UNDRAWN_BUDGET / 2;
/// Of undrawn paragraphs past `UNDRAWN_KEPT` (`Entry::wrapped`), the
/// measurements kept (compacts, or a mixed-direction paragraph's `Mixed`,
/// with `Entry::compact_bytes`): about 8 bytes a character, so some 30
/// paragraphs of 1000 characters, at rest too.
const UNDRAWN_MEASURED: usize = 256 * 1024;
/// Estimated bytes per character of shaped lines: a shape glyph and a layout
/// glyph (96 + 88 bytes), and words and line text.
const SHAPED_BYTES_PER_CHAR: usize = 190;
/// Recently prepared entries a new text may reuse lines from.
const RECENT: usize = 6;
/// The words the run cache holds at least before it is swept, and how many
/// sweeps a word not looked up survives (`TextCache::sweep_words`).
const WORDS_FLOOR: usize = 16384;
const WORDS_KEPT_SWEEPS: u64 = 2;
/// Widths whose sizes an entry remembers.
const SIZES: usize = 4;
/// As `Buffer` lays out.
const TAB_WIDTH: u16 = 8;
/// Texts at least this long (bytes) that a new text extends are dropped as a
/// stream's previous states.
const SUPERSEDED: usize = 32;
/// Lines of dropped texts kept for new texts to shape into, and the longest
/// kept: values that change every frame replace as many texts as they shape.
/// Only short lines: a reused line keeps the capacity it grew to.
const SPARE_LINES: usize = 128;
const SPARE_TEXT: usize = 32;
/// A few longer lines too, for a stream's window of text: its lines all shift
/// as it grows, so each frame replaces every one.
const SPARE_LONG_LINES: usize = 16;
const SPARE_LONG_TEXT: usize = 256;

/// A run as shaped: its range, font, size, and horizontal padding `(before, after)`.
type Span = (Range<usize>, FontStyle, f32, (f32, f32));
/// The spans that determine shapes: merged runs of one font and size.
#[derive(Clone, PartialEq)]
struct Key {
    text: zgx::TextStr,
    /// Runs as shaped: range, font, size and padding across (inline for
    /// the usual one: a key is made for every new text).
    spans: smallvec::SmallVec<[Span; 1]>,
    /// Plain text keeps a row after a final line break, for an editor's
    /// caret (as `ShapedText::with_font` lays it out); rich text does not.
    caret_row: bool,
}
impl Key {
    fn of(rich: &RichText, caret_row: bool) -> Self {
        let mut spans: smallvec::SmallVec<[Span; 1]> = smallvec::SmallVec::new();
        for run in rich.runs() {
            let across = run.across_padding();
            match spans.last_mut() {
                Some((range, font, size, padding))
                    if *font == run.font
                        && *size == run.font_size
                        && *padding == (0., 0.)
                        && across == (0., 0.)
                        && range.end == run.range.start =>
                {
                    range.end = run.range.end;
                }
                _ => spans.push((run.range.clone(), run.font.clone(), run.font_size, across)),
            }
        }
        Self {
            text: rich.text_arc().into(),
            spans,
            caret_row,
        }
    }
    /// Whether this is `older` grown at its end, its text known to start
    /// with `older`'s (`TextCache::extended_by`): its spans are `older`'s
    /// but that its last one goes on (or more follow it), and it keeps a
    /// caret row as `older` does.
    fn extends(&self, older: &Key) -> bool {
        let Some(((range, font, size, padding), before)) = older.spans.split_last() else {
            return false;
        };
        self.caret_row == older.caret_row
            && self.text.len() > older.text.len()
            && self.spans.len() >= older.spans.len()
            && self.spans[..before.len()] == *before
            && {
                let (now, now_font, now_size, now_padding) = &self.spans[before.len()];
                now.start == range.start
                    && now.end >= range.end
                    && now_font == font
                    && now_size == size
                    && now_padding == padding
            }
    }
    fn hash(&self) -> u64 {
        let mut hasher = FxHasher::default();
        self.text.hash(&mut hasher);
        self.caret_row.hash(&mut hasher);
        for (range, font, size, padding) in &self.spans {
            Self::hash_span(&mut hasher, range, font, *size, *padding);
        }
        hasher.finish()
    }
    /// `Key::of(rich, caret_row).hash()`, its text's bytes' hash given
    /// (`TextHash`, rustc-hash's: a stream's, read on from its last state),
    /// without building the key (its spans' list and fonts): its runs
    /// merged into spans as `of` merges them, each hashed as it ends.
    #[cold]
    #[inline(never)]
    fn rich_hash_with(text_hash: u64, rich: &RichText, caret_row: bool) -> u64 {
        let mut hasher = TextHash::hasher_after(text_hash);
        caret_row.hash(&mut hasher);
        // A span as `Span` is, its font borrowed from the run.
        type Open<'a> = (Range<usize>, &'a FontStyle, f32, (f32, f32));
        let mut span: Option<Open<'_>> = None;
        for run in rich.runs() {
            let across = run.across_padding();
            match &mut span {
                Some((range, font, size, padding))
                    if **font == run.font
                        && *size == run.font_size
                        && *padding == (0., 0.)
                        && across == (0., 0.)
                        && range.end == run.range.start =>
                {
                    range.end = run.range.end;
                }
                _ => {
                    if let Some((range, font, size, padding)) = span.take() {
                        Self::hash_span(&mut hasher, &range, font, size, padding);
                    }
                    span = Some((run.range.clone(), &run.font, run.font_size, across));
                }
            }
        }
        if let Some((range, font, size, padding)) = span {
            Self::hash_span(&mut hasher, &range, font, size, padding);
        }
        hasher.finish()
    }
    /// `hash`, for a debug build's check of a hash worked out another way:
    /// its bytes not counted as read (`HASHED_BYTES`, a test's).
    fn hash_unread(&self) -> u64 {
        #[cfg(test)]
        let read = HASHED_BYTES.with(std::cell::Cell::get);
        let hash = self.hash();
        #[cfg(test)]
        HASHED_BYTES.with(|count| count.set(read));
        hash
    }
    fn hash_span(
        hasher: &mut FxHasher,
        range: &Range<usize>,
        font: &FontStyle,
        size: f32,
        padding: (f32, f32),
    ) {
        range.hash(hasher);
        size.to_bits().hash(hasher);
        padding.0.to_bits().hash(hasher);
        padding.1.to_bits().hash(hasher);
        font.weight.hash(hasher);
        font.italic.hash(hasher);
    }
    /// Plain text's key: one run over all of it, as `Key::of` makes for
    /// that text as rich text.
    fn plain(text: &zgx::TextStr, font_size: f32, font: &FontStyle, caret_row: bool) -> Self {
        Self {
            text: text.clone(),
            spans: smallvec::smallvec![(0..text.len(), font.clone(), font_size, (0., 0.))],
            caret_row,
        }
    }
    /// `hash` of plain text's key (`plain`, with its caret row), without
    /// building it.
    fn plain_hash(text: &str, font_size: f32, font: &FontStyle) -> u64 {
        let mut hasher = FxHasher::default();
        text.hash(&mut hasher);
        true.hash(&mut hasher);
        Self::hash_span(&mut hasher, &(0..text.len()), font, font_size, (0., 0.));
        hasher.finish()
    }
    /// `plain_hash`, from `text`'s bytes' hash (`TextHash`; as `Key::rich_hash_with`).
    #[cold]
    #[inline(never)]
    fn plain_hash_from(text_hash: u64, text: &str, font_size: f32, font: &FontStyle) -> u64 {
        let mut hasher = TextHash::hasher_after(text_hash);
        true.hash(&mut hasher);
        Self::hash_span(&mut hasher, &(0..text.len()), font, font_size, (0., 0.));
        hasher.finish()
    }
    /// Whether this is plain text's key (`plain_hash`). (Its text is
    /// compared as text: a text found is mostly another allocation of it.)
    #[inline]
    fn is_plain(&self, text: &zgx::TextStr, font_size: f32, font: &FontStyle) -> bool {
        self.caret_row
            && self.text.as_str() == text.as_str()
            && self.plain_at(text.len(), font_size, font)
    }
    /// Whether this is a plain key for a text `len` bytes long at this size
    /// and font, whatever its text.
    fn plain_at(&self, len: usize, font_size: f32, font: &FontStyle) -> bool {
        self.caret_row
            && matches!(&self.spans[..], [(range, f, size, padding)]
                if *range == (0..len) && f == font && *size == font_size && *padding == (0., 0.))
    }
}

/// A text's bytes' hash as rustc-hash makes it (`FxHasher::write`'s), read
/// sixteen at a time with the state they leave kept: a text that starts
/// with one hashed goes on from there, reading only what follows, so a
/// stream's next state costs its chunk, not its paragraph (`StreamHash`).
/// Keys hash their text as ever; this only for a stream's, the same hash
/// (`hasher_after`; tested against rustc-hash's).
#[derive(Clone, Copy)]
struct TextHash {
    s0: u64,
    s1: u64,
    /// The bytes read into `s0` and `s1`: whole chunks of sixteen, each
    /// before the text's last byte.
    read: usize,
}
#[cfg(test)]
thread_local! {
    /// Bytes `TextHash::of` has read, for tests that a stream's chunk reads
    /// its own.
    static HASHED_BYTES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
impl TextHash {
    /// A hasher as `str::hash` leaves it, from the text's bytes' hash
    /// (`of`): rustc-hash takes bytes in as their hash, then the string's
    /// end.
    fn hasher_after(text_hash: u64) -> FxHasher {
        let mut hasher = FxHasher::default();
        hasher.write_u64(text_hash);
        hasher.write_u8(0xff);
        hasher
    }
    const START: Self = Self {
        s0: 0x243f_6a88_85a3_08d3,
        s1: 0x1319_8a2e_0370_7344,
        read: 0,
    };
    fn mix(x: u64, y: u64) -> u64 {
        let full = (x as u128).wrapping_mul(y as u128);
        full as u64 ^ (full >> 64) as u64
    }
    fn word(bytes: &[u8]) -> u64 {
        u64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"))
    }
    /// `text`'s hash, and the state to go on from for a text that starts
    /// with it; from `self`: `START`, or a state left by a text `text`
    /// starts with.
    fn of(self, text: &[u8]) -> (Self, u64) {
        let len = text.len();
        let (mut s0, mut s1) = (self.s0, self.s1);
        if len <= 16 {
            (s0, s1) = (Self::START.s0, Self::START.s1);
            if len >= 8 {
                s0 ^= Self::word(text);
                s1 ^= Self::word(&text[len - 8..]);
            } else if len >= 4 {
                s0 ^= u32::from_le_bytes(text[..4].try_into().expect("four bytes")) as u64;
                s1 ^= u32::from_le_bytes(text[len - 4..].try_into().expect("four bytes")) as u64;
            } else if len > 0 {
                s0 ^= text[0] as u64;
                s1 ^= ((text[len - 1] as u64) << 8) | text[len / 2] as u64;
            }
            return (Self::START, Self::mix(s0, s1) ^ len as u64);
        }
        let bulk = (len - 1) / 16 * 16;
        debug_assert!(self.read <= bulk);
        #[cfg(test)]
        HASHED_BYTES.with(|read| read.set(read.get() + (len - self.read)));
        for chunk in text[self.read..bulk].as_chunks::<16>().0 {
            let t = Self::mix(
                s0 ^ Self::word(chunk),
                0xa409_3822_299f_31d0 ^ Self::word(&chunk[8..]),
            );
            s0 = s1;
            s1 = t;
        }
        let kept = Self { s0, s1, read: bulk };
        let suffix = &text[len - 16..];
        let hash = Self::mix(s0 ^ Self::word(suffix), s1 ^ Self::word(&suffix[8..])) ^ len as u64;
        (kept, hash)
    }
}

/// The stream a text last grew in (`TextCache::stream`), plain or rich (a
/// Markdown paragraph's runs): the entry of its latest state, that text's
/// length, its text's hash, and the state its bytes leave (`TextHash`).
/// Armed only once a text is found to extend a recent one (`prepare`);
/// until then its length is `usize::MAX`, which no text is longer than:
/// other lookups pay a comparison. A hint, never trusted: read on from only
/// while its entry holds that text, and only by a text that starts with it.
#[derive(Clone, Copy)]
struct StreamHash {
    len: usize,
    from: u64,
    text_hash: u64,
    state: TextHash,
    /// Other texts as long, looked up since its last state was (`LAPSES`).
    others: u8,
}
impl Default for StreamHash {
    fn default() -> Self {
        Self {
            len: usize::MAX,
            from: 0,
            text_hash: 0,
            state: TextHash::START,
            others: 0,
        }
    }
}
/// Other texts at least as long as a stream's latest state, looked up in a
/// row, after which it is let go (`TextCache::stream_text_hash`): long
/// paragraphs that do not grow (a page of them) then pay no look at it. A
/// stream that grows again is taken up again (`grew_from`).
const LAPSES: u8 = 4;
/// Bytes from which a text that grew is taken up as a stream: a shorter one
/// costs less hashed whole again (and every new text's length is compared
/// with this, not looked up).
const STREAMED: usize = 256;

/// A shaped word, reduced to what line breaking reads (in a chunk of the
/// `Slab`, packed: see `Word::pack`).
#[derive(Clone, Copy)]
struct Word {
    width: f32,
    blank: bool,
    /// The first of its glyph advances among its compact's (`Compact::glyphs`);
    /// the next word's first ends them.
    glyphs: u32,
    /// The line height its glyphs set, if they set one.
    line_height: Option<f32>,
}

/// A word packed in three of a chunk's words: its width, its first glyph
/// advance with `blank` in the top bit, and its line height (`NONE` for
/// none, a NaN no font's metrics give).
type Packed = [u32; 3];
impl Word {
    const NONE: u32 = u32::MAX;
    const BLANK: u32 = 1 << 31;
    fn pack(self) -> Packed {
        [
            self.width.to_bits(),
            self.glyphs | if self.blank { Self::BLANK } else { 0 },
            self.line_height.map_or(Self::NONE, f32::to_bits),
        ]
    }
    #[inline]
    fn of(packed: &Packed) -> Self {
        Self {
            width: f32::from_bits(packed[0]),
            blank: packed[1] & Self::BLANK != 0,
            glyphs: packed[1] & !Self::BLANK,
            line_height: (packed[2] != Self::NONE).then(|| f32::from_bits(packed[2])),
        }
    }
}

/// A text's line breaking inputs, without glyphs.
struct Compact {
    /// Its packed words (`Packed`), then their glyph advances, at
    /// `start..end` of chunk `chunk()` of the cache's `Slab`; and in its top
    /// bits (`Self::HEIGHTS`), whether its words set one line height
    /// (`one_height`), once measuring has looked. There, not in a field of
    /// its own: a larger compact makes a larger entry, which the cache moves
    /// by a call to `memcpy` where it moved it inline.
    chunk: u32,
    start: u32,
    end: u32,
    words: u32,
    /// Every line's spans, as ranges of `words` (inline for the usual one:
    /// a compact is made for every new text). A span whose direction is
    /// not its line's has its range backwards (`end..start`): cosmic-text
    /// fits its words last to first.
    spans: smallvec::SmallVec<[Range<u32>; 1]>,
    /// Per line: its spans, as a range of `spans`, and the height it takes
    /// when empty.
    lines: smallvec::SmallVec<[(Range<u32>, Option<f32>); 1]>,
}
/// A compact's size, in every build: its `SmallVec`s keep their inline
/// items and heap pointer in one union (smallvec's `union`, which this
/// crate asks for itself). Without it, a build not linking wgpu (whose
/// wgpu-hal asks for it) tagged each, and a compact was 72 bytes there.
const _: () = assert!(std::mem::size_of::<Compact>() == 64);
impl Compact {
    /// `chunk`'s top bits: whether its words' heights were looked at
    /// (`HEIGHTS_FOUND`), and found one (`ONE_HEIGHT`) or differing.
    const HEIGHTS: u32 = 3 << 30;
    const HEIGHTS_FOUND: u32 = 1 << 31;
    const ONE_HEIGHT: u32 = 1 << 30;
    /// The fewest words worth looking at for one height: a line of fewer
    /// looks at each of its words for its height for less.
    const ONE_HEIGHT_WORDS: u32 = 4;
    /// Its chunk of the cache's `Slab`.
    #[inline(always)]
    fn chunk(&self) -> usize {
        (self.chunk & !Self::HEIGHTS) as usize
    }
    /// Moved to chunk `index`, what its heights are kept.
    fn set_chunk(&mut self, index: usize) {
        debug_assert!(index < 1 << 30, "chunk {index}");
        self.chunk = (self.chunk & Self::HEIGHTS) | index as u32;
    }
    /// The line height all of its `words` set, where they set the same
    /// (None in it: none sets one, or there are no words), as its first
    /// word sets it: breaking looks at no word for a line's height. Found
    /// when it is first measured (`heights_of`), not as it is made, and only
    /// for a text of a few words (`ONE_HEIGHT_WORDS`): a short text, as
    /// most new ones are, pays nothing for it.
    #[inline(always)]
    fn one_height(&mut self, words: &[Packed]) -> Option<Option<f32>> {
        if self.words < Self::ONE_HEIGHT_WORDS {
            return None;
        }
        if self.chunk & Self::HEIGHTS_FOUND == 0 {
            self.chunk |= Self::heights_of(words);
        }
        match self.chunk & Self::ONE_HEIGHT != 0 {
            true => Some(words.first().and_then(|first| Word::of(first).line_height)),
            false => None,
        }
    }
    /// `HEIGHTS_FOUND`, with `ONE_HEIGHT` where `packed` words set one
    /// height.
    #[inline(never)]
    fn heights_of(packed: &[[u32; 3]]) -> u32 {
        let one = packed
            .first()
            .is_none_or(|first| packed.iter().all(|word| word[2] == first[2]));
        match one {
            true => Self::HEIGHTS_FOUND | Self::ONE_HEIGHT,
            false => Self::HEIGHTS_FOUND,
        }
    }
    /// The measurements of shaped `lines`, or None where arithmetic over them
    /// would not match cosmic-text: right-to-left or mixed-direction lines
    /// (`of_bidi`), justified lines, lines holding inline boxes (CSS's line
    /// box), or a word whose glyphs set different line heights.
    /// Its words and advances go at the end of `slab`'s lists.
    #[inline(always)]
    fn of(lines: &[BufferLine], font_size: f32, slab: &mut Slab) -> Option<Self> {
        Self::of_with::<false>(lines, font_size, slab)
    }
    /// `of` for lines holding right-to-left text, None if they hold none:
    /// made only where a paragraph keeps its measurements past a trim
    /// (`TextCache::trim`), so text made every frame does not try twice.
    #[cold]
    #[inline(never)]
    fn of_bidi(lines: &[BufferLine], font_size: f32, slab: &mut Slab) -> Option<Self> {
        let rtl = |shape: &cosmic_text::ShapeLine| {
            shape.rtl || shape.spans.iter().any(|span| span.level.is_rtl())
        };
        match lines.iter().filter_map(BufferLine::shape_opt).any(rtl) {
            true => Self::of_with::<true>(lines, font_size, slab),
            false => None,
        }
    }
    fn of_with<const BIDI: bool>(
        lines: &[BufferLine],
        font_size: f32,
        slab: &mut Slab,
    ) -> Option<Self> {
        // Counted first, the lists grow once: a text changing every frame
        // (a stream's) is prepared every frame.
        let (mut spans, mut words, mut glyphs) = (0, 0, 0);
        for line in lines {
            let shape = line.shape_opt()?;
            // (The box test here, not in `TextCache::prepare`: there it cost
            // every call into the cache a larger frame.)
            if (!BIDI && shape.rtl) || shape.boxes || line.align() == Some(Align::Justified) {
                return None;
            }
            spans += shape.spans.len();
            for span in &shape.spans {
                words += span.words.len();
                glyphs += span
                    .words
                    .iter()
                    .map(|word| word.glyphs.len())
                    .sum::<usize>();
            }
        }
        let length = 3 * words + glyphs;
        let index = slab.room(length);
        let chunk = slab.chunks[index].as_mut().expect("live chunk");
        let end = chunk.data.len();
        // A text of no words at the start, where its chunk always reaches:
        // at the end, it would be left past it when the text before it went
        // (`Slab::drop`).
        let start = if length == 0 { 0 } else { end };
        // Its words, then their advances, filled in place.
        chunk.data.resize(end + length, 0);
        let (packed, advances) = chunk.data[end..].split_at_mut(3 * words);
        let (packed, _) = packed.as_chunks_mut::<3>();
        let mut compact = Self {
            chunk: index as u32,
            start: start as u32,
            end: (start + length) as u32,
            words: words as u32,
            spans: smallvec::SmallVec::with_capacity(spans),
            lines: smallvec::SmallVec::with_capacity(lines.len()),
        };
        let (mut word_at, mut glyph_at) = (0, 0);
        // Written in turn (not indexed): a pointer steps a word, wherever
        // this is inlined, with no register held for a word's stride.
        let (mut packed, mut advances) = (packed.iter_mut(), advances.iter_mut());
        // What does not qualify leaves the chunk as it was.
        let filled = (|| {
            for line in lines {
                let shape = line.shape_opt()?;
                let first_span = compact.spans.len() as u32;
                for span in &shape.spans {
                    if !BIDI && span.level.is_rtl() {
                        return None;
                    }
                    let first = word_at as u32;
                    for word in &span.words {
                        let glyphs = glyph_at as u32;
                        let line_height = word
                            .glyphs
                            .first()
                            .and_then(|glyph| glyph.metrics_opt)
                            .map(|metrics| metrics.line_height);
                        for glyph in &word.glyphs {
                            if glyph.metrics_opt.map(|metrics| metrics.line_height) != line_height {
                                return None;
                            }
                            *advances.next()? = glyph.width(font_size).to_bits();
                            glyph_at += 1;
                        }
                        *packed.next()? = Word {
                            width: word.width(font_size),
                            blank: word.blank,
                            glyphs,
                            line_height,
                        }
                        .pack();
                        word_at += 1;
                    }
                    // A span against its line's direction, its range
                    // backwards (`Compact::spans`).
                    if BIDI && span.level.is_rtl() != shape.rtl {
                        compact.spans.push(word_at as u32..first);
                    } else {
                        compact.spans.push(first..word_at as u32);
                    }
                }
                compact.lines.push((
                    first_span..compact.spans.len() as u32,
                    shape.metrics_opt.map(|metrics| metrics.line_height),
                ));
            }
            Some(())
        })();
        if filled.is_none() {
            // As if made and dropped at once: no gap, no text counted.
            slab.unmake(index, end);
            return None;
        }
        Some(compact)
    }
    /// `of` for a paragraph laid out from its words (`words::Words`): one
    /// line of one span, its words already found to set one line height.
    /// `grew`: the compact of the paragraph `plain` took its first words
    /// from, and how many it took (`WordCache::words`): their packed words
    /// and advances are copied, not packed again.
    // In `entry`, its one caller, as it was.
    #[inline(always)]
    fn of_words(plain: &words::Words, slab: &mut Slab, grew: Option<(&Compact, usize)>) -> Self {
        let font_size = plain.font_size;
        let words = plain.words.len();
        // The words taken, packed as they were: how many, their glyphs,
        // and where they are (copied within the slab, not out of it).
        let taken = grew.filter(|(_, taken)| *taken > 0).map(|(grew, taken)| {
            let glyphs = Word::of(&slab.of(grew).0[taken]).glyphs as usize;
            (
                taken,
                glyphs,
                grew.chunk(),
                grew.start as usize,
                grew.words as usize,
            )
        });
        let (skip, first) = taken.map_or((0, 0), |(skip, first, ..)| (skip, first));
        let glyphs: usize = first
            + plain.words[skip..]
                .iter()
                .map(|(_, word)| word.glyphs.len())
                .sum::<usize>();
        let length = 3 * words + glyphs;
        #[cfg(test)]
        words::worked(|w| w.compact += words);
        let index = slab.room(length);
        let end = slab.chunks[index].as_ref().expect("live chunk").data.len();
        let start = if length == 0 { 0 } else { end };
        slab.chunks[index]
            .as_mut()
            .expect("live chunk")
            .data
            .resize(end + length, 0);
        if let Some((skip, first, from, at, of)) = taken {
            // Its packed words, then its advances: from where they lie.
            let pieces = [(at, end, 3 * skip), (at + 3 * of, end + 3 * words, first)];
            if from == index {
                let data = &mut slab.chunks[index].as_mut().expect("live chunk").data;
                for (source, target, length) in pieces {
                    data.copy_within(source..source + length, target);
                }
            } else {
                let (low, high) = slab.chunks.split_at_mut(from.max(index));
                let (source, target) = match from < index {
                    true => (&low[from], &mut high[0]),
                    false => (&high[0], &mut low[index]),
                };
                let (source, target) = (
                    &source.as_ref().expect("live chunk").data,
                    &mut target.as_mut().expect("live chunk").data,
                );
                for (at, to, length) in pieces {
                    target[to..to + length].copy_from_slice(&source[at..at + length]);
                }
            }
        }
        let chunk = slab.chunks[index].as_mut().expect("live chunk");
        let (packed, advances) = chunk.data[end..].split_at_mut(3 * words);
        let (packed, _) = packed.as_chunks_mut::<3>();
        let mut glyph_at = first;
        for (packed, (_, word)) in packed[skip..].iter_mut().zip(&plain.words[skip..]) {
            let first = glyph_at as u32;
            for glyph in &word.glyphs {
                advances[glyph_at] = glyph.width(font_size).to_bits();
                glyph_at += 1;
            }
            *packed = Word {
                width: word.width,
                blank: word.blank,
                glyphs: first,
                line_height: word
                    .glyphs
                    .first()
                    .and_then(|glyph| glyph.metrics_opt)
                    .map(|metrics| metrics.line_height),
            }
            .pack();
        }
        Self {
            chunk: index as u32,
            start: start as u32,
            end: (start + length) as u32,
            words: words as u32,
            spans: smallvec::smallvec![0..words as u32],
            // Plain text's line sets no height of its own when empty.
            lines: smallvec::smallvec![(0..1, None)],
        }
    }
    fn bytes(&self) -> usize {
        (self.end - self.start) as usize * size_of::<u32>()
            + self.spans.len() * size_of::<Range<u32>>()
            + self.lines.len() * size_of::<(Range<u32>, Option<f32>)>()
    }
    /// Word `word`'s glyph advances (as bits), of `words` and `glyphs`
    /// (this compact's).
    fn advances<'a>(words: &[Packed], glyphs: &'a [u32], word: usize) -> &'a [u32] {
        let end = words
            .get(word + 1)
            .map_or(glyphs.len(), |next| Word::of(next).glyphs as usize);
        &glyphs[Word::of(&words[word]).glyphs as usize..end]
    }
    /// The size cosmic-text's word-or-glyph wrapping gives these lines at
    /// `width`: the widest line, and the sum of line heights. This follows
    /// its congruent-direction branch step by step.
    fn size(&mut self, slab: &Slab, width: Option<f32>, line_height: f32) -> (f32, f32) {
        let (all_words, glyphs) = slab.of(self);
        // Twice over: where its words aren't one height, as it was.
        match self.one_height(all_words) {
            None => self.size_with(all_words, glyphs, width, line_height, None),
            one => self.size_with(all_words, glyphs, width, line_height, one),
        }
    }
    /// `size`, its words setting one line height if `one` is Some.
    #[inline(always)]
    fn size_with(
        &self,
        all_words: &[Packed],
        glyphs: &[u32],
        width: Option<f32>,
        line_height: f32,
        one: Option<Option<f32>>,
    ) -> (f32, f32) {
        let limit = crate::text::wrap_width(width).unwrap_or(f32::INFINITY);
        let (mut widest, mut height) = (0_f32, 0_f32);
        for (spans, empty) in &self.lines {
            let spans = &self.spans[spans.start as usize..spans.end as usize];
            let mut line = Visual::of(one);
            let mut any = false;
            let mut push = |line: &mut Visual| {
                if line.nonempty {
                    widest = widest.max(line.w);
                    height += line.height.unwrap_or(line_height);
                    any = true;
                }
                line.reset();
            };
            for span in spans {
                let offset = span.start as usize;
                let words = &all_words[offset..span.end as usize];
                #[cfg(test)]
                words::worked(|w| w.measured += words.len());
                // Where the words not yet added start: (word, glyph).
                let mut fitting = (0, 0);
                let mut range_width = 0_f32;
                let mut before_last_blank = 0_f32;
                for (i, packed) in words.iter().enumerate() {
                    let word = Word::of(packed);
                    if line.w + (range_width + word.width) <= limit
                        || (word.blank && line.w + range_width <= limit)
                    {
                        if word.blank {
                            before_last_blank = range_width;
                        }
                        range_width += word.width;
                    } else if word.width > limit {
                        // Too wide for any line: finish the line, then break
                        // the word between glyphs.
                        if range_width > 0. {
                            line.add(words, fitting, (i, 0), range_width);
                            push(&mut line);
                            range_width = 0.;
                            fitting = (i, 0);
                        }
                        let advances = Self::advances(all_words, glyphs, offset + i);
                        for (glyph, advance) in advances.iter().enumerate() {
                            let advance = f32::from_bits(*advance);
                            if line.w + (range_width + advance) <= limit {
                                range_width += advance;
                            } else {
                                line.add(words, fitting, (i, glyph), range_width);
                                push(&mut line);
                                range_width = advance;
                                fitting = (i, glyph);
                            }
                        }
                    } else {
                        if range_width > 0. {
                            // A blank before the break is left out.
                            if i > 0 && Word::of(&words[i - 1]).blank {
                                line.add(words, fitting, (i - 1, 0), before_last_blank);
                            } else {
                                line.add(words, fitting, (i, 0), range_width);
                            }
                        }
                        push(&mut line);
                        if word.blank {
                            range_width = 0.;
                            fitting = (i + 1, 0);
                        } else {
                            range_width = word.width;
                            fitting = (i, 0);
                        }
                    }
                }
                line.add(words, fitting, (words.len(), 0), range_width);
            }
            push(&mut line);
            if !any {
                height += empty.unwrap_or(line_height);
            }
        }
        (widest, height)
    }
    /// `size_with` for a paragraph with spans backwards (`Mixed::size`),
    /// fitted as they run. A loop of its own: `size_with` is compiled as it
    /// was, a generic one costing its loop a register move a word.
    fn size_backwards(
        &self,
        all_words: &[Packed],
        glyphs: &[u32],
        width: Option<f32>,
        line_height: f32,
        one: Option<Option<f32>>,
    ) -> (f32, f32) {
        let limit = crate::text::wrap_width(width).unwrap_or(f32::INFINITY);
        let (mut widest, mut height) = (0_f32, 0_f32);
        for (spans, empty) in &self.lines {
            let spans = &self.spans[spans.start as usize..spans.end as usize];
            let mut line = Visual::of(one);
            let mut any = false;
            let mut push = |line: &mut Visual| {
                if line.nonempty {
                    widest = widest.max(line.w);
                    height += line.height.unwrap_or(line_height);
                    any = true;
                }
                line.reset();
            };
            for span in spans {
                if span.start > span.end {
                    let (offset, end) = (span.end as usize, span.start as usize);
                    let words = &all_words[offset..end];
                    let at = (offset, limit);
                    Self::fit_backwards(all_words, glyphs, words, at, &mut line, &mut push);
                    continue;
                }
                let offset = span.start as usize;
                let words = &all_words[offset..span.end as usize];
                #[cfg(test)]
                words::worked(|w| w.measured += words.len());
                // Where the words not yet added start: (word, glyph).
                let mut fitting = (0, 0);
                let mut range_width = 0_f32;
                let mut before_last_blank = 0_f32;
                for (i, packed) in words.iter().enumerate() {
                    let word = Word::of(packed);
                    if line.w + (range_width + word.width) <= limit
                        || (word.blank && line.w + range_width <= limit)
                    {
                        if word.blank {
                            before_last_blank = range_width;
                        }
                        range_width += word.width;
                    } else if word.width > limit {
                        // Too wide for any line: finish the line, then break
                        // the word between glyphs.
                        if range_width > 0. {
                            line.add(words, fitting, (i, 0), range_width);
                            push(&mut line);
                            range_width = 0.;
                            fitting = (i, 0);
                        }
                        let advances = Self::advances(all_words, glyphs, offset + i);
                        for (glyph, advance) in advances.iter().enumerate() {
                            let advance = f32::from_bits(*advance);
                            if line.w + (range_width + advance) <= limit {
                                range_width += advance;
                            } else {
                                line.add(words, fitting, (i, glyph), range_width);
                                push(&mut line);
                                range_width = advance;
                                fitting = (i, glyph);
                            }
                        }
                    } else {
                        if range_width > 0. {
                            // A blank before the break is left out.
                            if i > 0 && Word::of(&words[i - 1]).blank {
                                line.add(words, fitting, (i - 1, 0), before_last_blank);
                            } else {
                                line.add(words, fitting, (i, 0), range_width);
                            }
                        }
                        push(&mut line);
                        if word.blank {
                            range_width = 0.;
                            fitting = (i + 1, 0);
                        } else {
                            range_width = word.width;
                            fitting = (i, 0);
                        }
                    }
                }
                line.add(words, fitting, (words.len(), 0), range_width);
            }
            push(&mut line);
            if !any {
                height += empty.unwrap_or(line_height);
            }
        }
        (widest, height)
    }
    /// `size`, with the widths it holds for: its size, and the width up to
    /// which (from its widest line's) its lines break as they do here, or 0
    /// if it does not know one (`TextCache::measure_plain_reach`).
    fn size_reach(
        &mut self,
        slab: &Slab,
        width: Option<f32>,
        line_height: f32,
    ) -> ((f32, f32), f32) {
        let (all_words, glyphs) = slab.of(self);
        // Twice over, as `size`.
        match self.one_height(all_words) {
            None => self.size_reach_with(all_words, glyphs, width, line_height, None),
            one => self.size_reach_with(all_words, glyphs, width, line_height, one),
        }
    }
    /// `size_reach`, its words setting one line height if `one` is Some.
    #[inline(always)]
    fn size_reach_with(
        &self,
        all_words: &[Packed],
        glyphs: &[u32],
        width: Option<f32>,
        line_height: f32,
        one: Option<Option<f32>>,
    ) -> ((f32, f32), f32) {
        let limit = crate::text::wrap_width(width).unwrap_or(f32::INFINITY);
        let (mut widest, mut height) = (0_f32, 0_f32);
        // Its line breaks' decisions, each a comparison with `limit`: the
        // most that fit (at least this wide) and the least that did not (any
        // narrower than it), between which every one is the same.
        let (mut fit, mut beyond) = (0_f32, f32::INFINITY);
        for (spans, empty) in &self.lines {
            let spans = &self.spans[spans.start as usize..spans.end as usize];
            let mut line = Visual::of(one);
            let mut any = false;
            let mut push = |line: &mut Visual| {
                if line.nonempty {
                    widest = widest.max(line.w);
                    height += line.height.unwrap_or(line_height);
                    any = true;
                }
                line.reset();
            };
            for span in spans {
                let offset = span.start as usize;
                let words = &all_words[offset..span.end as usize];
                // Where the words not yet added start: (word, glyph).
                let mut fitting = (0, 0);
                let mut range_width = 0_f32;
                let mut before_last_blank = 0_f32;
                for (i, packed) in words.iter().enumerate() {
                    let word = Word::of(packed);
                    // What it asks (a blank, only that the line so far fit).
                    let asks = match word.blank {
                        true => line.w + range_width,
                        false => line.w + (range_width + word.width),
                    };
                    if line.w + (range_width + word.width) <= limit
                        || (word.blank && line.w + range_width <= limit)
                    {
                        fit = fit.max(asks);
                        if word.blank {
                            before_last_blank = range_width;
                        }
                        range_width += word.width;
                    } else if word.width > limit {
                        beyond = beyond.min(asks).min(word.width);
                        // Too wide for any line: finish the line, then break
                        // the word between glyphs.
                        if range_width > 0. {
                            line.add(words, fitting, (i, 0), range_width);
                            push(&mut line);
                            range_width = 0.;
                            fitting = (i, 0);
                        }
                        let advances = Self::advances(all_words, glyphs, offset + i);
                        for (glyph, advance) in advances.iter().enumerate() {
                            let advance = f32::from_bits(*advance);
                            let asks = line.w + (range_width + advance);
                            if asks <= limit {
                                fit = fit.max(asks);
                                range_width += advance;
                            } else {
                                beyond = beyond.min(asks);
                                line.add(words, fitting, (i, glyph), range_width);
                                push(&mut line);
                                range_width = advance;
                                fitting = (i, glyph);
                            }
                        }
                    } else {
                        beyond = beyond.min(asks);
                        fit = fit.max(word.width);
                        if range_width > 0. {
                            // A blank before the break is left out.
                            if i > 0 && Word::of(&words[i - 1]).blank {
                                line.add(words, fitting, (i - 1, 0), before_last_blank);
                            } else {
                                line.add(words, fitting, (i, 0), range_width);
                            }
                        }
                        push(&mut line);
                        if word.blank {
                            range_width = 0.;
                            fitting = (i + 1, 0);
                        } else {
                            range_width = word.width;
                            fitting = (i, 0);
                        }
                    }
                }
                line.add(words, fitting, (words.len(), 0), range_width);
            }
            push(&mut line);
            if !any {
                height += empty.unwrap_or(line_height);
            }
        }
        // As a width (`wrap_width` adds to it), short of the least that did
        // not fit by a margin: a width near it is measured, not served. None
        // where a fit went past the widest line (in rounding).
        let reach = match width {
            Some(_) if fit <= widest && beyond.is_finite() => {
                let reach = beyond - 1e-3;
                reach - reach.abs() * 1e-6 - 1e-6
            }
            Some(_) if fit <= widest => f32::INFINITY,
            _ => 0.,
        };
        ((widest, height), reach)
    }
    /// A span against its line's direction (`spans`), `words` at `offset`
    /// of `all_words`, fitted into `line` last word to first as
    /// cosmic-text's incongruent branch does it: `size_with`'s loop
    /// mirrored, to the positions it adds (where a word too wide breaks, it
    /// marks the line from the word's start, as cosmic-text does).
    #[inline(never)]
    fn fit_backwards(
        all_words: &[Packed],
        glyphs: &[u32],
        words: &[Packed],
        (offset, limit): (usize, f32),
        line: &mut Visual,
        push: &mut impl FnMut(&mut Visual),
    ) {
        // Where the words not yet added end: (word, glyph).
        let mut fitting = (words.len(), 0);
        let mut range_width = 0_f32;
        let mut before_last_blank = 0_f32;
        for (i, packed) in words.iter().enumerate().rev() {
            let word = Word::of(packed);
            if line.w + (range_width + word.width) <= limit
                || (word.blank && line.w + range_width <= limit)
            {
                if word.blank {
                    before_last_blank = range_width;
                }
                range_width += word.width;
            } else if word.width > limit {
                if range_width > 0. {
                    line.add(words, (i + 1, 0), fitting, range_width);
                    push(line);
                    range_width = 0.;
                    fitting = (i, 0);
                }
                let advances = Self::advances(all_words, glyphs, offset + i);
                for (glyph, advance) in advances.iter().enumerate().rev() {
                    let advance = f32::from_bits(*advance);
                    if line.w + (range_width + advance) <= limit {
                        range_width += advance;
                    } else {
                        line.add(words, (i, glyph + 1), fitting, range_width);
                        push(line);
                        range_width = advance;
                        fitting = (i, glyph + 1);
                    }
                }
            } else {
                if range_width > 0. {
                    // A blank after the break (before it, in this order) is
                    // left out.
                    if words.get(i + 1).is_some_and(|next| Word::of(next).blank) {
                        line.add(words, (i + 2, 0), fitting, before_last_blank);
                    } else {
                        line.add(words, (i + 1, 0), fitting, range_width);
                    }
                }
                push(line);
                if word.blank {
                    range_width = 0.;
                    fitting = (i, 0);
                } else {
                    range_width = word.width;
                    fitting = (i + 1, 0);
                }
            }
        }
        line.add(words, (0, 0), fitting, range_width);
    }
}

/// Every compact's words and glyph advances, in chunks of a fixed size
/// rather than two allocations a text: texts dropped among kept ones left
/// allocator pages it could not give back (in a dashboard, 2 MiB of holes
/// in the 3.5 and 7 KB size classes), and one list grown by doubling held
/// its old and new copies at once. A text goes in the newest chunk with
/// room (one too big for a chunk gets its own), its packed words then its
/// advances; a chunk whose texts are all dropped is freed, its pages with
/// it, and one mostly gaps has its texts moved to the newest and is freed.
#[derive(Default)]
struct Slab {
    chunks: Vec<Option<Chunk>>,
    /// Where texts go while it has room.
    newest: Option<usize>,
    /// Paragraphs with a span against their line's direction that `trim`
    /// kept past dropping their lines, by their entry's hash, and their
    /// bytes: apart from compacts, so measuring every other text runs as it
    /// did (`Mixed`).
    mixed: Hashed<Mixed>,
    mixed_bytes: usize,
}
/// A paragraph with a span against its line's direction kept past a trim:
/// its compact (`Compact::of_bidi`) with words and advances of its own,
/// measured out of line from the entry's (`Entry::size`), which holds no
/// compact.
struct Mixed {
    compact: Compact,
    data: Box<[u32]>,
    /// `Compact::one_height`, found as it was made.
    one: Option<Option<f32>>,
}
impl Mixed {
    /// `lines`' measurements, if they hold right-to-left text arithmetic
    /// follows.
    fn of(lines: &[BufferLine], font_size: f32) -> Option<Self> {
        let mut slab = Slab::default();
        let mut compact = Compact::of_bidi(lines, font_size, &mut slab)?;
        let (words, glyphs) = slab.of(&compact);
        let one = compact.one_height(words);
        let data = words.as_flattened().iter().chain(glyphs).copied().collect();
        Some(Self { compact, data, one })
    }
    fn bytes(&self) -> usize {
        size_of::<Self>() + self.compact.bytes()
    }
    /// `Compact::size`, its spans backwards fitted last word to first.
    fn size(&self, width: Option<f32>, line_height: f32) -> (f32, f32) {
        let (words, glyphs) = self.data.split_at(3 * self.compact.words as usize);
        let words = words.as_chunks().0;
        (self.compact).size_backwards(words, glyphs, width, line_height, self.one)
    }
}
struct Chunk {
    data: Vec<u32>,
    /// Texts in it, and the length dropped ones held.
    texts: usize,
    dropped: usize,
}
/// A chunk's length: 64 KiB, an allocation of whole pages of its own,
/// given back whole.
const CHUNK: usize = 16 * 1024;
impl Slab {
    /// Whether it keeps a paragraph for entry `hash` (`Mixed`).
    #[cold]
    #[inline(never)]
    fn holds_mixed(&self, hash: u64) -> bool {
        self.mixed.contains_key(&hash)
    }
    /// The size of the paragraph `Mixed` keeps for entry `hash` at `width`,
    /// if it keeps one.
    #[cold]
    #[inline(never)]
    fn mixed_size(&self, hash: u64, width: Option<f32>, line_height: f32) -> Option<(f32, f32)> {
        Some(self.mixed.get(&hash)?.size(width, line_height))
    }
    /// `compact`'s words and glyph advances.
    fn of(&self, compact: &Compact) -> (&[Packed], &[u32]) {
        let chunk = self.chunks[compact.chunk()].as_ref().expect("live chunk");
        let data = &chunk.data[compact.start as usize..compact.end as usize];
        let (words, glyphs) = data.split_at(3 * compact.words as usize);
        (words.as_chunks().0, glyphs)
    }
    /// The chunk a text of `length` goes in, counted in it.
    fn room(&mut self, length: usize) -> usize {
        let fits = |chunk: &Chunk| chunk.data.capacity() - chunk.data.len() >= length;
        let index = match self.newest {
            Some(index) if self.chunks[index].as_ref().is_some_and(fits) => index,
            _ => {
                let large = length > CHUNK;
                let chunk = Chunk {
                    data: Vec::with_capacity(length.max(CHUNK)),
                    texts: 0,
                    dropped: 0,
                };
                let index = match self.chunks.iter().position(Option::is_none) {
                    Some(free) => {
                        self.chunks[free] = Some(chunk);
                        free
                    }
                    None => {
                        self.chunks.push(Some(chunk));
                        self.chunks.len() - 1
                    }
                };
                // Its index goes below a compact's height bits
                // (`Compact::HEIGHTS`): 2^30 chunks would be 64 TiB.
                debug_assert!(index < 1 << 30, "chunk {index}");
                // A text's own chunk takes no others.
                if !large {
                    self.newest = Some(index);
                }
                index
            }
        };
        self.chunks[index].as_mut().expect("live chunk").texts += 1;
        index
    }
    /// Uncount a text from chunk `index`, which ends at `start` again; a
    /// chunk left with no texts is freed.
    fn unmake(&mut self, index: usize, start: usize) {
        let chunk = self.chunks[index].as_mut().expect("live chunk");
        chunk.data.truncate(start);
        chunk.texts -= 1;
        if chunk.texts == 0 {
            self.chunks[index] = None;
            if self.newest == Some(index) {
                self.newest = None;
            }
        }
    }
    /// Count `compact`'s part of its chunk as a gap (none at the chunk's
    /// end: a stream's previous state, dropped just after it was made); a
    /// chunk left with no texts is freed, and one mostly gaps has its
    /// texts, found among `entries`, moved to the newest chunk.
    fn drop(&mut self, compact: &Compact, entries: &mut Hashed<Entry>) {
        let index = compact.chunk();
        let chunk = self.chunks[index].as_mut().expect("live chunk");
        if compact.end as usize == chunk.data.len() {
            self.unmake(index, compact.start as usize);
            return;
        }
        chunk.dropped += (compact.end - compact.start) as usize;
        chunk.texts -= 1;
        if chunk.texts == 0 {
            self.chunks[index] = None;
            if self.newest == Some(index) {
                self.newest = None;
            }
            return;
        }
        if self.newest == Some(index) || 2 * chunk.dropped <= chunk.data.len() {
            return;
        }
        // Mostly gaps: its texts to the newest chunk, and it goes.
        let old = self.chunks[index].take().expect("live chunk");
        for compact in entries
            .values_mut()
            .filter_map(|entry| entry.compact.as_mut())
            .filter(|compact| compact.chunk() == index)
        {
            let data = &old.data[compact.start as usize..compact.end as usize];
            let to = self.room(data.len());
            let chunk = self.chunks[to].as_mut().expect("live chunk");
            compact.set_chunk(to);
            // One of no words stays at the start (`Compact::of`).
            compact.start = match data.is_empty() {
                true => 0,
                false => chunk.data.len() as u32,
            };
            compact.end = compact.start + data.len() as u32;
            chunk.data.extend_from_slice(data);
        }
    }
}

/// A line being filled while breaking.
#[derive(Default)]
struct Visual {
    w: f32,
    height: Option<f32>,
    nonempty: bool,
    /// The line height every word of its text sets, where they all set
    /// one (`Compact::one_height`): its words not looked at for it.
    one: Option<Option<f32>>,
}
impl Visual {
    /// A line of a text whose words all set line height `one`, if they do.
    fn of(one: Option<Option<f32>>) -> Self {
        Self {
            one,
            ..Self::default()
        }
    }
    /// Empty again, for the next line of its text.
    fn reset(&mut self) {
        *self = Self {
            one: self.one,
            ..Self::default()
        };
    }
    /// Add the words from `start` to `end` ((word, glyph) positions), as
    /// cosmic-text's `add_to_visual_line` does.
    fn add(&mut self, words: &[Packed], start: (usize, usize), end: (usize, usize), width: f32) {
        if start == end {
            return;
        }
        self.nonempty = true;
        self.w += width;
        // At least one word is added: where all set one height, that one.
        let height = match self.one {
            Some(height) => height,
            None => {
                for word in &words[start.0..end.0 + usize::from(end.1 != 0)] {
                    if let Some(height) = Word::of(word).line_height {
                        self.height = Some(self.height.map_or(height, |line| line.max(height)));
                    }
                }
                return;
            }
        };
        if let Some(height) = height {
            self.height = Some(self.height.map_or(height, |line| line.max(height)));
        }
    }
}

/// A size and the width it was measured at.
type SizeAt = (Option<f32>, (f32, f32));
struct Entry {
    key: Key,
    /// Shaped lines; None once evicted.
    lines: Option<Vec<BufferLine>>,
    /// Or plain text's words, laid out from them (`words`); None once
    /// evicted.
    words: Option<Box<words::Words>>,
    /// None if the text does not qualify.
    compact: Option<Compact>,
    metrics: Metrics,
    /// The width `lines` are laid out at, if any.
    laid: Option<Option<f32>>,
    /// Inline: an entry is made for every new text, and keeps `SIZES`.
    sizes: smallvec::SmallVec<[SizeAt; SIZES]>,
    used: u64,
    /// The `trim` that last found it drawn.
    drawn: u64,
}
impl Entry {
    /// `drawn` of an entry `trim` kept only the measurements of.
    const MEASURED: u64 = u64::MAX;
    /// Whether it broke into more lines than its own at the width it was
    /// last measured at: a paragraph whose size follows the width. Text on
    /// one line is not measured again as the width moves past it
    /// (`TextCache::measure_plain_reach`), and a value that changed is not
    /// measured again at all.
    fn wrapped(&self) -> bool {
        let own = match (&self.compact, &self.lines) {
            (Some(compact), _) => compact.lines.len(),
            (None, Some(lines)) => lines.len(),
            (None, None) => return false,
        };
        self.wraps(own)
    }
    /// `wrapped`, of `own` lines.
    fn wraps(&self, own: usize) -> bool {
        let own = own as f32 + 0.5;
        self.sizes.last().is_some_and(|(width, (_, height))| {
            width.is_some() && *height > own * self.metrics.line_height
        })
    }
    fn shaped_bytes(&self) -> usize {
        match (&self.lines, &self.words) {
            (Some(_), _) => self.key.text.len() * SHAPED_BYTES_PER_CHAR + 512,
            (None, Some(words)) => words.bytes(),
            (None, None) => 0,
        }
    }
    /// Whether it holds what it is drawn from: shaped lines, or words.
    fn shaped(&self) -> bool {
        self.lines.is_some() || self.words.is_some()
    }
    fn compact_bytes(&self) -> usize {
        256 + self.key.spans.len() * 32 + self.compact.as_ref().map_or(0, Compact::bytes)
    }
    fn lay_out(&mut self, fonts: &mut FontSystem, width: Option<f32>) {
        self.lay_out_lines(fonts, width, usize::MAX);
    }
    /// `lay_out`, plain text's glyphs placed on its first `count` lines
    /// alone (`Words::lay_out_lines`, which knows what it holds); shaped
    /// lines all laid out.
    fn lay_out_lines(&mut self, fonts: &mut FontSystem, width: Option<f32>, count: usize) {
        if let Some(words) = &mut self.words {
            words.lay_out_lines(crate::text::wrap_width(width), count);
            self.laid = Some(width);
            return;
        }
        if self.laid == Some(width) {
            return;
        }
        let lines = self.lines.as_mut().expect("shaped lines");
        for line in lines.iter_mut() {
            line.reset_layout();
            line.layout(
                fonts,
                self.metrics.font_size,
                crate::text::wrap_width(width),
                Wrap::WordOrGlyph,
                Ellipsize::None,
                None,
                TAB_WIDTH,
                Hinting::default(),
            );
        }
        self.laid = Some(width);
    }
    /// One line of text's min-content size (`TextCache::min_content_plain`):
    /// each run of words between opportunities to break a line, its
    /// trailing blanks left out, as a line of its own, as `Compact::size`
    /// measures `min_content_lines`' copy unwrapped. None where its words
    /// are not the copy's.
    fn min_content(&self, text: &str) -> Option<(f32, f32)> {
        // Words in order, with their byte ranges, widths, line heights and
        // spans; the height of the line empty, and how many spans it has.
        let mut words = Vec::new();
        let (empty, spans) = match &self.words {
            Some(plain) => {
                for (offset, word) in &plain.words {
                    let (Some(first), Some(last)) = (word.glyphs.first(), word.glyphs.last())
                    else {
                        return None;
                    };
                    let height = first.metrics_opt.map(|metrics| metrics.line_height);
                    words.push((
                        offset + first.start..offset + last.end,
                        word.width,
                        height,
                        0,
                    ));
                }
                (None, 1)
            }
            None => self.line_words(&mut words)?,
        };
        self.min_content_of(text, &words, empty, spans)
    }
    /// `min_content`'s words from shaped lines (one line of left-to-right
    /// text, unjustified).
    #[allow(clippy::type_complexity)]
    fn line_words(
        &self,
        words: &mut Vec<(Range<usize>, f32, Option<f32>, usize)>,
    ) -> Option<(Option<f32>, usize)> {
        let [line] = self.lines.as_deref()? else {
            return None;
        };
        let shape = line.shape_opt()?;
        if shape.rtl || line.align() == Some(Align::Justified) {
            return None;
        }
        let font_size = self.metrics.font_size;
        for (index, span) in shape.spans.iter().enumerate() {
            if span.level.is_rtl() {
                return None;
            }
            for word in &span.words {
                let (Some(first), Some(last)) = (word.glyphs.first(), word.glyphs.last()) else {
                    return None;
                };
                let height = first.metrics_opt.map(|metrics| metrics.line_height);
                if word
                    .glyphs
                    .iter()
                    .any(|glyph| glyph.metrics_opt.map(|metrics| metrics.line_height) != height)
                {
                    return None;
                }
                words.push((first.start..last.end, word.width(font_size), height, index));
            }
        }
        Some((
            shape.metrics_opt.map(|metrics| metrics.line_height),
            shape.spans.len(),
        ))
    }
    /// `min_content` from a line's `words`, its height `empty` when empty,
    /// and how many `spans` it has.
    fn min_content_of(
        &self,
        text: &str,
        words: &[(Range<usize>, f32, Option<f32>, usize)],
        empty: Option<f32>,
        spans: usize,
    ) -> Option<(f32, f32)> {
        let line_height = self.metrics.line_height;
        let (mut widest, mut height) = (0_f32, 0_f32);
        let mut next = 0;
        let mut start = 0;
        for end in zgx::text_layout::break_opportunities(text) {
            let kept = start + text[start..end].trim_end().len();
            let mut visual = Visual::default();
            let mut range_width = 0_f32;
            // The copy's line adds each span's words as cosmic-text does.
            let mut span = None;
            while let Some((range, width, word_height, index)) = words.get(next) {
                if range.start >= end {
                    break;
                }
                // A word across a break (cosmic-text keeps a likely
                // ligature whole): not the copy's.
                if range.end > end || (range.start < kept && range.end > kept) {
                    return None;
                }
                if range.start < kept {
                    if span.is_some_and(|span| span != *index) {
                        visual.w += range_width;
                        range_width = 0.;
                    }
                    span = Some(*index);
                    visual.nonempty = true;
                    range_width += width;
                    if let Some(word_height) = word_height {
                        visual.height =
                            Some(visual.height.map_or(*word_height, |h| h.max(*word_height)));
                    }
                }
                next += 1;
            }
            visual.w += range_width;
            if visual.nonempty {
                widest = widest.max(visual.w);
                height += visual.height.unwrap_or(line_height);
            } else if spans > 1 {
                // An empty line of the copy takes a run's height that its
                // spans don't say.
                return None;
            } else {
                height += empty.unwrap_or(line_height);
            }
            start = end;
        }
        (next == words.len()).then_some((widest, height))
    }
    fn size(
        &mut self,
        fonts: &mut FontSystem,
        slab: &Slab,
        width: Option<f32>,
        hash: u64,
    ) -> (f32, f32) {
        if let Some((_, size)) = self.sizes.iter().find(|(w, _)| *w == width) {
            return *size;
        }
        let size = match (&mut self.compact, &mut self.words) {
            (Some(compact), _) => compact.size(slab, width, self.metrics.line_height),
            // A stream's paragraph, grown from its last state: measured
            // from its words, from the lines its new words can change.
            (None, Some(words)) => words.measure(width, self.metrics.line_height).0,
            // Lines dropped: a mixed-direction paragraph kept past a trim
            // (`Mixed`), or shaped again.
            (None, None)
                if self.lines.is_none()
                    && let Some(size) = slab.mixed_size(hash, width, self.metrics.line_height) =>
            {
                size
            }
            (None, None) => {
                self.lay_out(fonts, width);
                let lines = self.lines.as_deref().expect("laid out");
                LayoutRunIter::from_lines(lines, None, self.metrics.line_height, 0., 0)
                    .fold((0_f32, 0_f32), |(w, h), run| {
                        (w.max(run.line_w), h.max(run.line_top + run.line_height))
                    })
            }
        };
        let size = (crate::text::layout_width(size.0, width), size.1);
        if self.sizes.len() == SIZES {
            self.sizes.remove(0);
        }
        self.sizes.push((width, size));
        size
    }
}

/// What a text is prepared from: rich text, or plain text as one run
/// (laid out as rich text is, without building one to look it up or shape).
#[derive(Clone, Copy)]
enum Source<'a> {
    Rich(&'a RichText),
    Plain {
        text: &'a zgx::TextStr,
        font_size: f32,
        font: &'a FontStyle,
    },
}
impl Source<'_> {
    fn text(&self) -> &str {
        match self {
            Source::Rich(rich) => rich.text(),
            Source::Plain { text, .. } => text,
        }
    }
}

/// What a caller needs of an entry.
#[derive(Clone, Copy, PartialEq)]
enum Need {
    Layout,
    Measure,
    Detached,
}

/// Lines of a prepared text laid out at one width.
pub struct Laid<'a> {
    lines: &'a [BufferLine],
    /// A paragraph laid out from its words, in place of `lines`.
    words: Option<(&'a str, &'a [cosmic_text::LayoutLine])>,
    line_height: f32,
    key: u64,
}
impl<'a> Laid<'a> {
    /// Identifies the prepared text, for `TextCache::trim`.
    pub fn key(&self) -> u64 {
        self.key
    }
    /// Runs from the top, stopping below `height` as a sized buffer would.
    pub fn runs(&self, height: Option<f32>) -> LayoutRunIter<'a> {
        match self.words {
            Some((text, lines)) => {
                LayoutRunIter::from_paragraph(text, lines, height, self.line_height)
            }
            None => LayoutRunIter::from_lines(self.lines, height, self.line_height, 0., 0),
        }
    }
    /// Where each line starts in the source text.
    pub fn line_starts(&self) -> Vec<usize> {
        if self.words.is_some() {
            return vec![0];
        }
        let mut offset = 0;
        self.lines
            .iter()
            .map(|line| {
                let start = offset;
                offset += line.text().len() + line.ending().as_str().len();
                start
            })
            .collect()
    }
}

/// A map by a key's hash (`Key::hash`, `Key::plain_hash`): already mixed,
/// it is the map's hash as it is, not hashed again at every lookup.
type Hashed<V> = std::collections::HashMap<u64, V, std::hash::BuildHasherDefault<KeyHash>>;
/// A key's hash passed through (`Hashed`).
#[derive(Default)]
struct KeyHash(u64);
impl std::hash::Hasher for KeyHash {
    fn write(&mut self, bytes: &[u8]) {
        // Only a `u64` is hashed (`write_u64`); anything else, folded in.
        for &byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(byte);
        }
    }
    fn write_u64(&mut self, hash: u64) {
        self.0 = hash;
    }
    fn finish(&self) -> u64 {
        self.0
    }
}
/// Prepared rich texts, shared by layout measurement and the renderer.
#[derive(Default)]
pub struct TextCache {
    /// Words taken from the paragraphs others grew from, all told.
    #[cfg(test)]
    taken: usize,
    /// The stream plain text last grew in: its next state's hash read on
    /// from its last's (`plain_entry`).
    stream: StreamHash,
    entries: Hashed<Entry>,
    recent: VecDeque<u64>,
    clock: u64,
    shaped_bytes: usize,
    compact_bytes: usize,
    /// Shaped bytes drawn at the last `trim`.
    drawn_bytes: usize,
    /// `trim`s so far: drawn entries are marked with the latest.
    trims: u64,
    /// At least the bytes undrawn paragraphs keep measured
    /// (`Entry::MEASURED`): what each needed as `trim` measured it, until
    /// `fit_measured` counts them again.
    measured_upper: usize,
    /// Texts shaped, and requests served without shaping, for tests and stats.
    pub shaped: u64,
    /// Requests served without shaping.
    pub hits: u64,
    /// Lines of dropped texts, their allocations reused by new ones: freeing
    /// and allocating a shaped line's many small parts costs more than
    /// shaping a short value.
    spare: Vec<BufferLine>,
    spare_long: Vec<BufferLine>,
    /// The emptied line lists of dropped texts, filled again by new ones.
    spare_lists: Vec<Vec<BufferLine>>,
    /// Every compact's words and advances.
    slab: Slab,
    /// The run cache's words after its last sweep, and whether the next
    /// text shaped looks at them again (`sweep_words`).
    words_kept: usize,
    sweep_due: bool,
    /// Plain text's words, shaped once (`words`).
    words: words::WordCache,
    /// The word lists of dropped texts, filled again by new ones (boxed as
    /// entries hold them, the box reused too).
    #[allow(clippy::vec_box)]
    spare_words: Vec<Box<words::Words>>,
    /// Sizes of clamped or ellipsized texts (see `handles`), by what shapes
    /// them and their options, at the widths they were measured at: each
    /// measured from its prepared lines broken at that width, its cut alone
    /// shaped (`clamped_measure`); a list of them moving by a row (a mail
    /// archived) measures every row again.
    clamped: Hashed<Clamped>,
}
/// A clamped or ellipsized text's sizes (`TextCache::clamped`).
struct Clamped {
    key: Key,
    options: zgx::text_layout::TextOptions,
    sizes: smallvec::SmallVec<[SizeAt; SIZES]>,
}
/// Clamped texts' sizes kept at most: past it they start again.
const CLAMPED: usize = 4096;
impl TextCache {
    /// Forget every prepared text (a font changed): each shapes again when
    /// next asked. Its counts are kept.
    pub fn clear(&mut self) {
        let (shaped, hits) = (self.shaped, self.hits);
        *self = Self::default();
        (self.shaped, self.hits) = (shaped, hits);
    }
    /// Whether `rich` goes through the cache: clamped or ellipsized text is
    /// laid out by its own path.
    pub fn handles(rich: &RichText) -> bool {
        rich.options() == Default::default()
    }
    /// `rich`'s size wrapped at `width`, as `ShapedText::with_runs` measures.
    pub fn measure(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
    ) -> (f32, f32) {
        if !Self::handles(rich) {
            return self.clamped_size(fonts, rich, width);
        }
        let hash = self.entry(fonts, Source::Rich(rich), false, Need::Measure);
        self.sized(fonts, hash, width)
    }
    /// As `measure`, for text that is not drawn (the estimated heights of
    /// rows a virtualized list has not mounted): a text prepared here keeps
    /// only its compact measurements, not glyphs, unless it needs them to be
    /// measured at all.
    pub fn measure_detached(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
    ) -> (f32, f32) {
        if !Self::handles(rich) {
            return self.clamped_size(fonts, rich, width);
        }
        let hash = self.entry(fonts, Source::Rich(rich), false, Need::Detached);
        self.sized(fonts, hash, width)
    }
    /// A clamped or ellipsized text's size at `width`, as
    /// `ShapedText::with_runs` measures it, shaped only the first time.
    fn clamped_size(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
    ) -> (f32, f32) {
        let key = Key::of(rich, false);
        let options = rich.options();
        let mut hasher = FxHasher::default();
        key.hash().hash(&mut hasher);
        options.hash(&mut hasher);
        let hash = hasher.finish();
        if let Some(known) = self.clamped.get(&hash)
            && known.key == key
            && known.options == options
            && let Some((_, size)) = known.sizes.iter().find(|(w, _)| *w == width)
        {
            self.hits += 1;
            return *size;
        }
        let size = self.clamped_measure(fonts, rich, width);
        let size = (crate::text::clamped_width(size.0, width), size.1);
        if self.clamped.len() >= CLAMPED {
            self.clamped.clear();
        }
        let known = self.clamped.entry(hash).or_insert_with(|| Clamped {
            key: key.clone(),
            options,
            sizes: smallvec::SmallVec::new(),
        });
        // A hash shared with another text: this one's now.
        if known.key != key || known.options != options {
            *known = Clamped {
                key,
                options,
                sizes: smallvec::SmallVec::new(),
            };
        }
        if known.sizes.len() == SIZES {
            known.sizes.remove(0);
        }
        known.sizes.push((width, size));
        size
    }
    /// A clamped or ellipsized text's size at `width`, as
    /// `ShapedText::with_runs` measures it: from its layout uncut, from its
    /// prepared lines (shaped once, broken again at each width), nothing cut
    /// (`text::clamped_size`). Its lines past the clamp are not placed.
    fn clamped_measure(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
    ) -> (f32, f32) {
        let Some(limit) = crate::text::clamp(rich) else {
            return crate::text::ShapedText::with_runs(fonts, rich, width).size();
        };
        let hash = self.entry(fonts, Source::Rich(rich), false, Need::Layout);
        let laid = self.laid_out_lines(fonts, hash, width, limit);
        crate::text::clamped_size(laid.runs(None), limit)
    }
    /// `rich` laid out at `width`. Only for texts `handles` accepts.
    pub fn layout(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
    ) -> Laid<'_> {
        let hash = self.entry(fonts, Source::Rich(rich), false, Need::Layout);
        self.laid_out(fonts, hash, width)
    }
    /// Where `rich`'s inline boxes are laid out at `width`: each one's
    /// character's offset, its left and its top (`TextLayout::inline_boxes`),
    /// from the lines drawn. Clamped or ellipsized text, laid out by its own
    /// path, lists those it keeps.
    pub fn inline_boxes(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
    ) -> Vec<(usize, f32, f32)> {
        if !Self::handles(rich) {
            use zgx::text_layout::TextLayout;
            return crate::text::ShapedText::with_runs(fonts, rich, width).inline_boxes();
        }
        let laid = self.layout(fonts, rich, width);
        crate::text::inline_box_places(laid.runs(None), &laid.line_starts())
    }
    /// Where each of `ranges` of `rich` lies laid out at `width`, from the
    /// lines drawn (`TextLayout::selection`'s rectangles): a link's boxes
    /// found without shaping the paragraph again. Clamped or ellipsized
    /// text, laid out by its own path, is shaped for it.
    pub fn selection(
        &mut self,
        fonts: &mut FontSystem,
        rich: &RichText,
        width: Option<f32>,
        ranges: &[std::ops::Range<usize>],
    ) -> Vec<Vec<zgx::scene::Rect>> {
        if !Self::handles(rich) {
            let shaped = crate::text::ShapedText::with_runs(fonts, rich, width);
            return (ranges.iter())
                .map(|range| shaped.selection(range.clone()))
                .collect();
        }
        let laid = self.layout(fonts, rich, width);
        let starts = laid.line_starts();
        (ranges.iter())
            .map(|range| {
                crate::text::selection_in(
                    laid.runs(None),
                    &starts,
                    rich.text(),
                    range.clone(),
                    |_| 0.,
                )
            })
            .collect()
    }
    /// Whether plain text goes through the cache: nonempty, at a valid size.
    pub fn handles_plain(text: &str, font_size: f32) -> bool {
        !text.is_empty() && font_size.is_finite() && font_size > 0.
    }
    /// Plain text's size wrapped at `width`, as `ShapedText::with_font`
    /// measures it.
    pub fn measure_plain(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
        width: Option<f32>,
    ) -> (f32, f32) {
        if !Self::handles_plain(text, font_size) {
            return crate::text::ShapedText::with_font(fonts, text.clone(), font_size, width, font)
                .size();
        }
        let hash = self.plain_entry(fonts, text, font_size, font, Need::Measure);
        self.sized(fonts, hash, width)
    }
    /// `measure_plain`, with the widths it holds for: from its widest
    /// line's (its width) to the one returned, its lines break as they do at
    /// `width` (0: none known). A width between is the same size, its lines
    /// not broken again (a window dragged wider or narrower a few points).
    pub fn measure_plain_reach(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
        width: Option<f32>,
    ) -> ((f32, f32), f32) {
        if width.is_none() || !Self::handles_plain(text, font_size) {
            return (self.measure_plain(fonts, text, font_size, font, width), 0.);
        }
        let hash = self.plain_entry(fonts, text, font_size, font, Need::Measure);
        let entry = self.entries.get_mut(&hash).expect("prepared");
        // A width it was measured at is its size again, as `sized` keeps it
        // (no reach: a width a host asks for again is not a drag's).
        if let Some((_, size)) = entry.sizes.iter().find(|(w, _)| *w == width) {
            let size = *size;
            self.evict(hash);
            return (size, 0.);
        }
        let reach = match (&mut entry.compact, &mut entry.words) {
            (Some(compact), _) => compact.size_reach(&self.slab, width, entry.metrics.line_height),
            // A stream's paragraph (`Entry::size`).
            (None, Some(words)) => words.measure(width, entry.metrics.line_height),
            (None, None) => return (self.sized(fonts, hash, width), 0.),
        };
        let reach = (
            (crate::text::layout_width(reach.0.0, width), reach.0.1),
            reach.1,
        );
        if entry.sizes.len() == SIZES {
            entry.sizes.remove(0);
        }
        entry.sizes.push((width, reach.0));
        self.evict(hash);
        reach
    }
    /// `rich`'s min-content size, CSS's: as `rich.min_content_lines()`
    /// measures unwrapped, worked out from the words `rich` was shaped
    /// into where they are its lines' words (`min_content_plain`).
    pub fn min_content(&mut self, fonts: &mut FontSystem, rich: &RichText) -> (f32, f32) {
        if Self::handles(rich) && !rich.text().contains(['\n', '\r']) {
            let hash = self.entry(fonts, Source::Rich(rich), false, Need::Measure);
            let size = self.entries[&hash].min_content(rich.text());
            self.evict(hash);
            if let Some(size) = size {
                return (crate::text::layout_width(size.0, None), size.1);
            }
        }
        self.measure(fonts, &rich.min_content_lines(), None)
    }
    /// Plain text's min-content size, CSS's: as `min_content_lines(text)`
    /// measures unwrapped, a line at every opportunity to break one and never
    /// one inside a word. Worked out from the words `text` was shaped into,
    /// not by shaping that copy, where they are its lines' words (one line of
    /// left-to-right text, each word inside one of the copy's lines).
    pub fn min_content_plain(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
    ) -> (f32, f32) {
        if Self::handles_plain(text, font_size) && !text.contains(['\n', '\r']) {
            let hash = self.plain_entry(fonts, text, font_size, font, Need::Measure);
            let size = self.entries[&hash].min_content(text);
            self.evict(hash);
            if let Some(size) = size {
                return (crate::text::layout_width(size.0, None), size.1);
            }
        }
        self.min_content_copy(fonts, text, font_size, font)
    }
    /// `min_content_plain` by measuring `min_content_lines`' copy of
    /// `text`: one line a word. A line's kana or hangul say what language
    /// its Han characters are in, and the copy's lines (a word of kanji
    /// alone) would not, so one line's hint goes on the copy's font.
    fn min_content_copy(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
    ) -> (f32, f32) {
        let lines: zgx::TextStr = zgx::text_layout::min_content_lines(text).into();
        let han = match text.contains(['\n', '\r']) {
            false => cosmic_text::line_han(fonts, text),
            true => 0,
        };
        if han == 0 {
            return self.measure_plain(fonts, &lines, font_size, font, None);
        }
        let hinted = FontStyle {
            features: zgx::text_layout::FontFeatures::new(
                font.features
                    .settings()
                    .iter()
                    .copied()
                    .chain([(*b"_han", han)]),
            ),
            ..font.clone()
        };
        self.measure_plain(fonts, &lines, font_size, &hinted, None)
    }
    /// Plain text laid out at `width`. Only for text `handles_plain` accepts.
    pub fn layout_plain(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
        width: Option<f32>,
    ) -> Laid<'_> {
        let hash = self.plain_entry(fonts, text, font_size, font, Need::Layout);
        self.laid_out(fonts, hash, width)
    }
    /// The entry for plain text. Found, as most lookups are (a layout
    /// measures a text at a few widths, each frame draws it again), it costs
    /// no rich text or key built to look it up.
    fn plain_entry(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
        need: Need,
    ) -> u64 {
        // A text long enough to be a stream's (`STREAMED`), looked up out of
        // line: every other text's lookup is as it was.
        if text.len() >= STREAMED {
            return self.plain_stream_entry(fonts, text, font_size, font, need);
        }
        let hash = Key::plain_hash(text, font_size, font);
        if let Some(entry) = self.entries.get_mut(&hash)
            && entry.key.is_plain(text, font_size, font)
            && (entry.shaped() || (need != Need::Layout && entry.compact.is_some()))
        {
            self.clock += 1;
            entry.used = self.clock;
            self.hits += 1;
            return hash;
        }
        let source = Source::Plain {
            text,
            font_size,
            font,
        };
        self.entry_hashed(fonts, source, true, need, Some(hash))
    }
    /// `plain_entry` for a text at least `STREAMED` long, which may be a
    /// stream's state.
    #[inline(never)]
    fn plain_stream_entry(
        &mut self,
        fonts: &mut FontSystem,
        text: &zgx::TextStr,
        font_size: f32,
        font: &FontStyle,
        need: Need,
    ) -> u64 {
        // A stream's state, or a later one: hashed on from where its last
        // one's bytes left off (no stream: never longer than `usize::MAX`).
        let hash = match text.len() >= self.stream.len {
            true => self.plain_stream_hash(text, font_size, font),
            false => Key::plain_hash(text, font_size, font),
        };
        if let Some(entry) = self.entries.get_mut(&hash)
            && entry.key.is_plain(text, font_size, font)
            && (entry.shaped() || (need != Need::Layout && entry.compact.is_some()))
        {
            self.clock += 1;
            entry.used = self.clock;
            self.hits += 1;
            return hash;
        }
        let source = Source::Plain {
            text,
            font_size,
            font,
        };
        let hash = self.entry_hashed(fonts, source, true, need, Some(hash));
        // A long text just prepared from the words of one it grew from: a
        // stream (`armed_if_grown`). Apart from `entry_hashed`, whose body
        // every new text runs.
        if self.stream.from != hash {
            self.armed_if_grown(text, hash);
        }
        hash
    }
    /// The text hash (`TextHash`) of a text at least as long as the
    /// stream's latest state (`stream`): that state again, its hash as it
    /// was; a text that starts with it, hashed on from where its bytes left
    /// off (only what was appended read), and `true`: the stream moves to it,
    /// its entry's hash for the caller to set (`stream.from`). Any other
    /// text: none, hashed whole by the caller. Only while the latest state's
    /// entry holds that text (alive, so no other has its address); gone, the
    /// stream is let go.
    fn stream_text_hash(&mut self, text: &str) -> Option<(u64, bool)> {
        let stream = self.stream;
        let Some(entry) = self
            .entries
            .get(&stream.from)
            .filter(|entry| entry.key.text.len() == stream.len)
        else {
            self.stream = StreamHash::default();
            return None;
        };
        let last = &*entry.key.text;
        if std::ptr::eq(last.as_ptr(), text.as_ptr()) && last.len() == text.len() {
            self.stream.others = 0;
            return Some((stream.text_hash, false));
        }
        if text.len() > last.len() && text.starts_with(last) {
            let (state, text_hash) = stream.state.of(text.as_bytes());
            self.stream = StreamHash {
                len: text.len(),
                text_hash,
                state,
                others: 0,
                ..stream
            };
            return Some((text_hash, true));
        }
        // Another text: after a few in a row, the stream is let go.
        self.stream.others += 1;
        if self.stream.others >= LAPSES {
            self.stream = StreamHash::default();
        }
        None
    }
    /// `Key::plain_hash` of a text at least as long as the stream's latest
    /// state: read on from the stream's where it starts with it
    /// (`stream_text_hash`).
    #[cold]
    #[inline(never)]
    fn plain_stream_hash(&mut self, text: &str, font_size: f32, font: &FontStyle) -> u64 {
        match self.stream_text_hash(text) {
            Some((text_hash, moved)) => {
                let hash = Key::plain_hash_from(text_hash, text, font_size, font);
                if moved {
                    self.stream.from = hash;
                }
                hash
            }
            None => Key::plain_hash(text, font_size, font),
        }
    }
    /// The hash of `rich`'s key (`Key::of`) where its text is at least as
    /// long as the stream's latest state (a Markdown paragraph's runs): read
    /// on from the stream's where it starts with it (`stream_text_hash`),
    /// without building the key; none otherwise, the caller hashing its key.
    #[cold]
    #[inline(never)]
    fn rich_stream_hash(&mut self, rich: &RichText, caret_row: bool) -> Option<u64> {
        let (text_hash, moved) = self.stream_text_hash(rich.text())?;
        let hash = Key::rich_hash_with(text_hash, rich, caret_row);
        if moved {
            self.stream.from = hash;
        }
        Some(hash)
    }
    /// The stream `text` (keyed `hash`) grows in, where it was just prepared
    /// from the words of a recent text it extends (its entry's words taken,
    /// and no compact of its own: `prepared_words`): its next states hashed
    /// on from it.
    #[cold]
    #[inline(never)]
    fn armed_if_grown(&mut self, text: &str, hash: u64) {
        if self
            .entries
            .get(&hash)
            .is_some_and(|entry| entry.words.is_some() && entry.compact.is_none())
        {
            self.arm_stream(text, hash);
        }
    }
    /// The stream a text grows in, from its state `text` (prepared, found
    /// to extend a recent text), keyed `hash`: hashed once whole, for its
    /// next states to read on from.
    #[cold]
    #[inline(never)]
    fn arm_stream(&mut self, text: &str, hash: u64) {
        let (state, text_hash) = TextHash::START.of(text.as_bytes());
        self.stream = StreamHash {
            len: text.len(),
            from: hash,
            text_hash,
            state,
            others: 0,
        };
    }
    fn sized(&mut self, fonts: &mut FontSystem, hash: u64, width: Option<f32>) -> (f32, f32) {
        // Measuring changes no compact (`update` is not needed).
        let entry = self.entries.get_mut(&hash).expect("prepared");
        let size = entry.size(fonts, &self.slab, width, hash);
        self.evict(hash);
        size
    }
    fn laid_out(&mut self, fonts: &mut FontSystem, hash: u64, width: Option<f32>) -> Laid<'_> {
        self.laid_out_lines(fonts, hash, width, usize::MAX)
    }
    /// `laid_out`, plain text's first `count` lines alone placed
    /// (`Entry::lay_out_lines`).
    fn laid_out_lines(
        &mut self,
        fonts: &mut FontSystem,
        hash: u64,
        width: Option<f32>,
        count: usize,
    ) -> Laid<'_> {
        self.update(hash, |entry| entry.lay_out_lines(fonts, width, count));
        self.evict(hash);
        let entry = &self.entries[&hash];
        Laid {
            lines: entry.lines.as_deref().unwrap_or_default(),
            words: entry
                .words
                .as_deref()
                .map(|words| (&*entry.key.text, &words.lines[..])),
            line_height: entry.metrics.line_height,
            key: hash,
        }
    }
    /// How many times the cache was trimmed (`trim`, `rest`). For tests.
    #[doc(hidden)]
    pub fn trims(&self) -> u64 {
        self.trims
    }
    /// Whether texts are held past what `trim` keeps.
    pub fn needs_trim(&self) -> bool {
        self.shaped_bytes > self.drawn_bytes + UNDRAWN_BUDGET
    }
    /// Keep the texts `drawn` (glyphs a renderer holds), and of the rest the
    /// most recently used within a small budget: text that changed or left
    /// the screen goes, keeping memory to what is shown. Of what goes, the
    /// newest paragraphs keep what breaking their lines again needs (their
    /// compact: words' widths, no glyphs) within `UNDRAWN_MEASURED`, so
    /// text laid out off screen at a new width (a window dragged) is
    /// measured again without shaping it. Measurements of text that is not drawn
    /// (`measure_detached`) are kept apart.
    pub fn trim(&mut self, drawn: impl IntoIterator<Item = u64>) {
        // Each drawn entry marked where it is, once (two nodes may draw
        // one text), rather than a set of them looked up for every entry.
        self.trims += 1;
        let mark = self.trims;
        let mut drawn_bytes = 0;
        for hash in drawn {
            if let Some(entry) = self.entries.get_mut(&hash)
                && entry.drawn != mark
            {
                entry.drawn = mark;
                drawn_bytes += entry.shaped_bytes();
            }
        }
        self.drawn_bytes = drawn_bytes;
        let mut undrawn: Vec<(u64, u64)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.shaped() && entry.drawn != mark)
            .map(|(hash, entry)| (entry.used, *hash))
            .collect();
        // Newest first; keep those within what is kept of the budget.
        undrawn.sort_unstable_by(|a, b| b.cmp(a));
        let mut kept = 0;
        for (_, hash) in undrawn {
            let entry = &self.entries[&hash];
            kept += entry.shaped_bytes();
            if kept > UNDRAWN_KEPT {
                // A paragraph keeps what breaking its lines again needs.
                if entry.wrapped() {
                    self.measure_undrawn(hash);
                } else {
                    let entry = self.remove(hash);
                    self.retire(entry);
                }
            }
        }
        // Of the paragraphs measured alone, the newest within theirs: looked
        // at only once they may be past it, not listed on every trim.
        if self.measured_upper > UNDRAWN_MEASURED {
            self.fit_measured();
        }
        // Mixed paragraphs of entries gone or measured otherwise since.
        if !self.slab.mixed.is_empty() {
            Self::sweep_mixed(&mut self.slab, &self.entries);
        }
        // Words no text holds go, every eighth trim (as cosmic-text's run
        // cache is swept): a stream's words would otherwise stay to the
        // budget after it scrolled away.
        if mark.is_multiple_of(8) {
            self.words.sweep();
        }
        // The table keeps the room its most entries took (an interface's
        // first layout measures every text), 360 bytes an entry: give back
        // what is more than twice what is held.
        if self.entries.capacity() > 2 * self.entries.len() + 64 {
            self.entries.shrink_to_fit();
        }
    }
    /// A window at rest: as `trim`, and what is kept only to make the next
    /// text quicker goes with it, its blocks otherwise holding on to pages of
    /// the heap freed all around them. Texts on screen are kept whole; what
    /// goes costs allocating it again, not shaping it.
    pub fn rest(&mut self, drawn: impl IntoIterator<Item = u64>) {
        self.trim(drawn);
        self.words.sweep();
        self.spare = Vec::new();
        self.spare_long = Vec::new();
        self.spare_lists = Vec::new();
        self.spare_words = Vec::new();
        self.clamped = Hashed::default();
        self.stream = StreamHash::default();
    }
    /// cosmic-text's run cache swept of words unused lately, once it has
    /// grown a quarter past what the last sweep left (and `WORDS_FLOOR` at
    /// least), looked at once prepared text has outgrown its budget
    /// (`evict`, which says so to the next text shaped): a renderer trims it
    /// as it draws, and text measured without one (`TextServices`) would
    /// otherwise keep every word it ever shaped.
    #[cold]
    #[inline(never)]
    fn sweep_words(&mut self, fonts: &mut FontSystem) {
        self.sweep_due = false;
        let words = fonts.shape_run_cache.len();
        if words > self.words_kept + (self.words_kept / 4).max(WORDS_FLOOR) {
            fonts.shape_run_cache.sweep(WORDS_KEPT_SWEEPS);
            self.words_kept = fonts.shape_run_cache.len();
        }
    }
    /// Estimated bytes held: shaped lines, and compact measurements.
    pub fn bytes(&self) -> (usize, usize) {
        (
            self.shaped_bytes,
            self.compact_bytes + self.slab.mixed_bytes,
        )
    }
    /// Plain text's words shaped and kept (`words::WordCache`): how many,
    /// and their estimated bytes.
    #[doc(hidden)]
    pub fn words_held(&self) -> (usize, usize) {
        self.words.held()
    }
    /// Run `change` on an entry, keeping the compact byte count.
    fn update<R>(&mut self, hash: u64, change: impl FnOnce(&mut Entry) -> R) -> R {
        let entry = self.entries.get_mut(&hash).expect("prepared");
        let before = entry.compact_bytes();
        let result = change(entry);
        self.compact_bytes = self.compact_bytes - before + entry.compact_bytes();
        result
    }
    /// The entry for `rich`, shaped unless it is cached with what is needed:
    /// shaped lines for layout, or either tier for measuring.
    #[inline(always)]
    fn entry(
        &mut self,
        fonts: &mut FontSystem,
        source: Source<'_>,
        caret_row: bool,
        need: Need,
    ) -> u64 {
        // A rich stream's state, or a later one (a Markdown paragraph):
        // hashed on from its last (plain text asks in `plain_entry`).
        let hashed = match source {
            Source::Rich(rich) if rich.text().len() >= self.stream.len => {
                self.rich_stream_hash(rich, caret_row)
            }
            _ => None,
        };
        let hash = self.entry_hashed(fonts, source, caret_row, need, hashed);
        // As `plain_entry`: a rich stream (a Markdown paragraph) taken up.
        if source.text().len() >= STREAMED && self.stream.from != hash {
            self.armed_if_grown(source.text(), hash);
        }
        hash
    }
    /// `entry`, with the key's hash if the caller worked it out
    /// (`plain_entry`'s `Key::plain_hash`, which is the plain key's `hash`).
    fn entry_hashed(
        &mut self,
        fonts: &mut FontSystem,
        source: Source<'_>,
        caret_row: bool,
        need: Need,
        hashed: Option<u64>,
    ) -> u64 {
        self.clock += 1;
        let key = match source {
            Source::Rich(rich) => Key::of(rich, caret_row),
            Source::Plain {
                text,
                font_size,
                font,
            } => Key::plain(text, font_size, font, caret_row),
        };
        let hash = hashed.unwrap_or_else(|| key.hash());
        debug_assert_eq!(hash, key.hash_unread());
        let mut cached = self.entries.get_mut(&hash).filter(|entry| entry.key == key);
        if let Some(entry) = &cached
            && (entry.shaped() || (need != Need::Layout && entry.compact.is_some()))
        {
            let entry = cached.expect("cached");
            entry.used = self.clock;
            self.hits += 1;
            return hash;
        }
        // A mixed-direction paragraph kept past a trim, measured (`Mixed`).
        if let Some(entry) = &mut cached
            && need != Need::Layout
            && self.slab.holds_mixed(hash)
        {
            entry.used = self.clock;
            self.hits += 1;
            return hash;
        }
        let known = cached.is_some();
        // Only a text that is not short can grow from or supersede another
        // (`SUPERSEDED`).
        let long = key.text.len() > SUPERSEDED;
        self.prepare(fonts, source, caret_row, need, key, hash, known, long)
    }
    /// `entry` for a text not prepared as it is needed (`known`: its
    /// measurements kept): shaped, from its words or a line. `long`: it is
    /// not short, and may grow from a recent text or supersede it.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn prepare(
        &mut self,
        fonts: &mut FontSystem,
        source: Source<'_>,
        caret_row: bool,
        need: Need,
        key: Key,
        hash: u64,
        known: bool,
        long: bool,
    ) -> u64 {
        self.shaped += 1;
        if self.sweep_due {
            self.sweep_words(fonts);
        }
        // The recent texts it extends, which it supersedes (a stream's
        // earlier states), found once: what it grows from is among them.
        let extended = match long {
            true => self.extended_by(&key.text),
            false => smallvec::SmallVec::new(),
        };
        // A paragraph cosmic-text shapes as one span: from its words,
        // without a line built around them; a stream's, from the words of
        // the paragraph it grew from (`grew_from`).
        let grew = match long && !known {
            true => self.grew_from(&key, &extended),
            false => None,
        };
        if let Some((plain, base, taken)) = self.words_of(fonts, source, caret_row, grew) {
            return self.prepared_words(
                fonts,
                key,
                hash,
                known,
                plain,
                base,
                need,
                (grew, taken),
                &extended,
            );
        }
        let (lines, metrics) = self.shape(fonts, source, caret_row, &extended);
        if known {
            // Evicted lines, shaped again for drawing; measurements stay.
            let entry = self.entries.get_mut(&hash).expect("cached");
            entry.lines = Some(lines);
            entry.laid = None;
            entry.used = self.clock;
            self.shaped_bytes += entry.shaped_bytes();
        } else {
            // Shaping is all measuring needs: no line breaking by cosmic-text
            // unless the text does not qualify for arithmetic.
            let mut lines = lines;
            for line in &mut lines {
                line.shape(fonts, TAB_WIDTH);
            }
            let compact = Compact::of(&lines, metrics.font_size, &mut self.slab);
            // Text that is not drawn keeps no glyphs it can be measured without.
            let detached = need == Need::Detached && compact.is_some();
            let entry = Entry {
                key,
                compact,
                lines: (!detached).then_some(lines),
                words: None,
                metrics,
                laid: None,
                sizes: smallvec::SmallVec::new(),
                used: self.clock,
                drawn: 0,
            };
            self.shaped_bytes += entry.shaped_bytes();
            self.compact_bytes += entry.compact_bytes();
            if let Some(old) = self.entries.insert(hash, entry) {
                // A hash collision: the newer text wins.
                self.shaped_bytes -= old.shaped_bytes();
                self.compact_bytes -= old.compact_bytes();
                self.retire(old);
            }
            if detached {
                return hash;
            }
        }
        self.recent.retain(|recent| *recent != hash);
        self.recent.push_back(hash);
        if self.recent.len() > RECENT {
            self.recent.pop_front();
        }
        hash
    }
    /// `source`'s words, where it is a paragraph laid out from them
    /// (`words::WordCache::words`), in its runs as `shape` would make its
    /// buffer's spans; with the font its buffer takes its metrics and
    /// alignment from.
    // In each `prepare` (as it was in `entry`): called apart, its source and
    // the words it makes would be moved about for every new text.
    #[inline(always)]
    fn words_of<'s>(
        &mut self,
        fonts: &mut FontSystem,
        source: Source<'s>,
        caret_row: bool,
        grew: Option<u64>,
    ) -> Option<(Box<words::Words>, &'s FontStyle, usize)> {
        // Most text that doesn't qualify is turned away by its bytes alone
        // (a line break): before anything is done with its runs. Grown from
        // a paragraph laid out from its words (one that qualified), only what
        // was appended is read: whether a line qualifies is each
        // character's (`plain_line`), and a stream's chunk reads its own.
        let read_from = grew
            .and_then(|grew| self.entries.get(&grew))
            .filter(|entry| entry.words.is_some())
            .map_or(0, |entry| entry.key.text.len());
        if !cosmic_text::plain_line(&source.text()[read_from..]) {
            return None;
        }
        let one = |text: &str, font: &'s FontStyle, size: f32| words::Run {
            end: text.len(),
            font,
            size,
            span: None,
        };
        let (text, runs, base, size) = match source {
            // As `plain_buffer_unshaped`: one run of its attributes.
            Source::Plain {
                text,
                font_size,
                font,
            } if caret_row => (
                &**text,
                smallvec::smallvec![one(text, font, font_size)],
                font,
                font_size,
            ),
            Source::Plain { .. } => return None,
            // A span that is a box of its own changes its lines' boxes
            // (`RichText::has_box_spans`): laid out whole.
            Source::Rich(rich) if rich.has_box_spans() => return None,
            Source::Rich(rich) => match rich.runs() {
                [] => return None,
                [run] if caret_row => (
                    rich.text(),
                    smallvec::smallvec![one(rich.text(), &run.font, run.font_size)],
                    &run.font,
                    run.font_size,
                ),
                _ if caret_row => return None,
                runs => {
                    // As `rich_buffer_unshaped` merges them: adjacent runs
                    // of one font and size, each span's metrics and its
                    // first run's index. Text between runs, or a padded run,
                    // is not one span.
                    let mut merged: smallvec::SmallVec<[words::Run<'s>; 4]> =
                        smallvec::SmallVec::new();
                    let mut index = 0;
                    let mut at = 0;
                    while index < runs.len() {
                        let run = &runs[index];
                        if run.across_padding() != (0., 0.) || run.range.start != at {
                            return None;
                        }
                        let mut end = index + 1;
                        while end < runs.len()
                            && runs[end].font == run.font
                            && runs[end].font_size == run.font_size
                            && runs[end].range.start == runs[end - 1].range.end
                            && runs[end].across_padding() == (0., 0.)
                        {
                            end += 1;
                        }
                        let size = run.font_size.max(1.);
                        at = runs[end - 1].range.end;
                        merged.push(words::Run {
                            end: at,
                            font: &run.font,
                            size: run.font_size,
                            span: Some((crate::text::line_pitch(fonts, &run.font, size), index)),
                        });
                        index = end;
                    }
                    if at != rich.text().len() {
                        return None;
                    }
                    (rich.text(), merged, &runs[0].font, runs[0].font_size)
                }
            },
        };
        // The words of the paragraph it grew from, to where they hold, and
        // its lines: taken, not copied (it is superseded, and goes as this
        // is prepared: `drop_superseded`), so a chunk costs its own words.
        let mut taken = None;
        if let Some(entry) = grew.and_then(|grew| self.entries.get_mut(&grew))
            && let Some(at) = entry
                .words
                .as_deref()
                .and_then(|words| words.resume_at(&entry.key.text))
        {
            let bytes = entry.shaped_bytes();
            taken = entry.words.take().map(|words| (words, at));
            entry.laid = None;
            self.shaped_bytes -= bytes;
        }
        let grew = taken;
        let (words, taken) =
            self.words
                .words(fonts, text, &runs, base, size, &mut self.spare_words, grew)?;
        Some((words, base, taken))
    }
    /// Of the recent texts `key`'s extends (`extended_by`), the paragraph
    /// kept with its words that it grew from (`Key::extends`): a stream's
    /// last state, its words taken as far as they hold.
    fn grew_from(&self, key: &Key, extended: &[u64]) -> Option<u64> {
        extended.iter().rev().copied().find(|recent| {
            self.entries
                .get(recent)
                .is_some_and(|entry| entry.words.is_some() && key.extends(&entry.key))
        })
    }
    /// The recent texts `text` starts with, shorter and not short: a
    /// stream's earlier states, which go as it is prepared
    /// (`drop_superseded`). Short texts (labels, where "1" and "12" can both
    /// show) stay.
    fn extended_by(&self, text: &str) -> smallvec::SmallVec<[u64; RECENT]> {
        self.recent
            .iter()
            .copied()
            .filter(|recent| {
                self.entries.get(recent).is_some_and(|entry| {
                    let old = entry.key.text.as_bytes();
                    // Their first eight bytes as one word first: most texts
                    // differ there, without a comparison called.
                    old.len() >= SUPERSEDED
                        && old.len() < text.len()
                        && old[..8] == text.as_bytes()[..8]
                        && text.starts_with(&*entry.key.text)
                })
            })
            .collect()
    }
    /// `entry` for plain text laid out from its words, `plain`: measured
    /// from them, and keeping them to lay out unless only measured
    /// (`Need::Detached`). `known`: its measurements kept, its words not.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn prepared_words(
        &mut self,
        fonts: &mut FontSystem,
        key: Key,
        hash: u64,
        known: bool,
        plain: Box<words::Words>,
        font: &FontStyle,
        need: Need,
        (grew, taken): (Option<u64>, usize),
        extended: &[u64],
    ) -> u64 {
        let size = plain.font_size;
        let metrics = Metrics::new(size, crate::text::line_pitch(fonts, font, size));
        if known {
            let entry = self.entries.get_mut(&hash).expect("cached");
            entry.words = Some(plain);
            entry.laid = None;
            entry.used = self.clock;
            self.shaped_bytes += entry.shaped_bytes();
        } else {
            let grew = grew
                .filter(|_| taken > 0)
                .and_then(|grew| self.entries.get(&grew))
                .and_then(|grew| Some((grew.compact.as_ref()?, taken)));
            #[cfg(test)]
            {
                self.taken += taken;
            }
            let detached = need == Need::Detached;
            // A stream's paragraph grown from its last state keeps no
            // compact: it is measured from its words (`Entry::size`),
            // from the lines its new words change, where packing them all
            // again would cost its whole length each chunk. Measured
            // without its words (detached), it needs one.
            let compact = match taken > 0 && !detached {
                true => None,
                false => Some(Compact::of_words(&plain, &mut self.slab, grew)),
            };
            let words = if detached {
                self.recycle_words(Some(plain));
                None
            } else {
                Some(plain)
            };
            let entry = Entry {
                key,
                compact,
                lines: None,
                words,
                metrics,
                laid: None,
                sizes: smallvec::SmallVec::new(),
                used: self.clock,
                drawn: 0,
            };
            self.shaped_bytes += entry.shaped_bytes();
            self.compact_bytes += entry.compact_bytes();
            if let Some(old) = self.entries.insert(hash, entry) {
                self.shaped_bytes -= old.shaped_bytes();
                self.compact_bytes -= old.compact_bytes();
                self.retire(old);
            }
            if detached {
                return hash;
            }
        }
        // As `entry` keeps a shaped text: among the recent, and what it
        // supersedes gone.
        self.drop_superseded(extended, metrics, Some(hash));
        self.recent.retain(|recent| *recent != hash);
        self.recent.push_back(hash);
        if self.recent.len() > RECENT {
            self.recent.pop_front();
        }
        hash
    }
    /// Unshaped lines for `rich`, with the shapes of the lines it shares with
    /// a recently prepared text: a streaming text shares all but its last
    /// lines with what it was a moment ago. That text is superseded, so its
    /// lines move rather than copy, and it goes.
    fn shape(
        &mut self,
        fonts: &mut FontSystem,
        source: Source<'_>,
        caret_row: bool,
        extended: &[u64],
    ) -> (Vec<BufferLine>, Metrics) {
        // `ShapedText::with_runs` adds an unshaped row for an editor's caret
        // after a final line break, which its size leaves out: so is it here.
        // `ShapedText::with_font` shapes it, so plain text keeps it.
        let text = source.text();
        let recycled = self.spare_for(text);
        // The font and size of its last run, for plain text its one.
        let (mut buffer, last) = match source {
            // Plain text without per-span attributes, which cosmic-text looks
            // up for every word: shaped as `ShapedText::with_font` shapes it.
            Source::Plain {
                text,
                font_size,
                font,
            } if caret_row => (
                crate::text::plain_buffer_unshaped(fonts, text, font_size, font, recycled),
                Some((font, font_size)),
            ),
            Source::Rich(rich) => match rich.runs() {
                [run] if caret_row => (
                    crate::text::plain_buffer_unshaped(
                        fonts,
                        rich.text(),
                        run.font_size,
                        &run.font,
                        recycled,
                    ),
                    Some((&run.font, run.font_size)),
                ),
                runs => (
                    crate::text::rich_buffer_unshaped(fonts, rich, false, recycled),
                    runs.last().map(|run| (&run.font, run.font_size)),
                ),
            },
            Source::Plain { .. } => unreachable!("plain text keeps its caret row"),
        };
        // An editor's own break (U+001E) keeps the row after it whatever is
        // asked, as `ShapedText::with_runs` draws it: a rich text ending in
        // one measures as tall as it shows.
        if ((caret_row && text.ends_with(['\r', '\n', '\u{1e}'])) || text.ends_with('\u{1e}'))
            && crate::text::ends_open(&buffer)
            && let Some((font, font_size)) = last
        {
            let size = font_size.max(1.);
            let mut line = BufferLine::new(
                "",
                cosmic_text::LineEnding::None,
                cosmic_text::AttrsList::new(&crate::text::attrs(font, size)),
                cosmic_text::Shaping::Advanced,
            );
            line.set_align(crate::text::alignment(font));
            buffer.lines.push(line);
        }
        let metrics = buffer.metrics();
        let mut lines = std::mem::take(&mut buffer.lines);
        // A one-line text could only take a line equal to all of it, which
        // the lookup before shaping would have found.
        let donor = (lines.len() > 1)
            .then(|| {
                self.recent
                    .iter()
                    .filter_map(|recent| Some((*recent, self.entries.get(recent)?)))
                    .filter(|(_, entry)| entry.metrics == metrics)
                    .filter_map(|(hash, entry)| {
                        let shared = entry
                            .lines
                            .as_ref()?
                            .iter()
                            .zip(&lines)
                            .take_while(|(old, new)| {
                                old.text() == new.text()
                                    && old.ending() == new.ending()
                                    && old.attrs_list() == new.attrs_list()
                                    && old.align() == new.align()
                            })
                            .count();
                        (shared > 0).then_some((shared, hash))
                    })
                    .max_by_key(|(shared, _)| *shared)
            })
            .flatten();
        if let Some((shared, hash)) = donor {
            let entry = self.remove(hash);
            self.retire_compact(entry.compact);
            let old = entry.lines.expect("donor lines");
            for (line, old) in lines.iter_mut().zip(old).take(shared) {
                if old.shape_opt().is_some() {
                    *line = old;
                }
            }
        }
        self.drop_superseded(extended, metrics, None);
        (lines, metrics)
    }
    /// The recent texts a text extends (`extended_by`) are a stream's
    /// previous states: those in its metrics go, as it is prepared (`new`,
    /// once it is in the cache, under the hash it went in by). One gone
    /// already (a donor of its lines) is passed over.
    fn drop_superseded(&mut self, extended: &[u64], metrics: Metrics, new: Option<u64>) {
        for &hash in extended {
            if Some(hash) != new
                && self
                    .entries
                    .get(&hash)
                    .is_some_and(|entry| entry.metrics == metrics)
            {
                let entry = self.remove(hash);
                self.retire(entry);
            }
        }
    }
    /// An undrawn paragraph past what is kept shaped: it keeps what
    /// breaking its lines again needs (its compact, or its `Mixed`), or
    /// goes.
    #[inline(never)]
    fn measure_undrawn(&mut self, hash: u64) {
        let entry = self.entries.get_mut(&hash).expect("listed");
        if let Some(needs) = Self::measured_needs(entry, hash, &mut self.slab) {
            self.measured_upper += needs;
            self.shaped_bytes -= entry.shaped_bytes();
            let (lines, words) = (entry.lines.take(), entry.words.take());
            entry.laid = None;
            entry.drawn = Entry::MEASURED;
            self.recycle(lines);
            self.recycle_words(words);
        } else {
            self.drop_undrawn(hash);
        }
    }
    /// What breaking an entry's lines again needs kept, if it is a
    /// paragraph: its compact, or a mixed-direction paragraph's `Mixed`.
    fn measured_needs(entry: &Entry, hash: u64, slab: &mut Slab) -> Option<usize> {
        match entry.compact {
            Some(_) => entry.wrapped().then(|| entry.compact_bytes()),
            None => Self::keep_mixed(entry, hash, slab),
        }
    }
    /// The paragraphs measured alone (`measure_undrawn`), newest first,
    /// within `UNDRAWN_MEASURED`: older ones, and any no longer wrapping,
    /// go whole.
    #[cold]
    #[inline(never)]
    fn fit_measured(&mut self) {
        let mut measured: Vec<(u64, u64)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.drawn == Entry::MEASURED && !entry.shaped())
            .map(|(hash, entry)| (entry.used, *hash))
            .collect();
        measured.sort_unstable_by(|a, b| b.cmp(a));
        let mut kept = 0;
        for (_, hash) in measured {
            let entry = &self.entries[&hash];
            if let Some(needs) = Self::measured_needs(entry, hash, &mut self.slab)
                && kept + needs <= UNDRAWN_MEASURED
            {
                kept += needs;
                continue;
            }
            self.drop_undrawn(hash);
        }
        self.measured_upper = kept;
    }
    fn drop_undrawn(&mut self, hash: u64) {
        let entry = self.remove(hash);
        self.retire(entry);
        if !self.slab.mixed.is_empty()
            && let Some(mixed) = self.slab.mixed.remove(&hash)
        {
            self.slab.mixed_bytes -= mixed.bytes();
        }
    }
    /// What a paragraph refused a compact as it was shaped (`Compact::of`)
    /// needs kept to break its lines again past a trim, if it is one with
    /// right-to-left text: its `Mixed`, made from its lines (again, where it
    /// was shaped again), and its bytes.
    #[cold]
    #[inline(never)]
    fn keep_mixed(entry: &Entry, hash: u64, slab: &mut Slab) -> Option<usize> {
        let own = match (&entry.lines, slab.mixed.get(&hash)) {
            (Some(lines), _) => lines.len(),
            (None, Some(mixed)) => mixed.compact.lines.len(),
            (None, None) => return None,
        };
        if !entry.wraps(own) {
            return None;
        }
        if let Some(lines) = &entry.lines {
            let mixed = Mixed::of(lines, entry.metrics.font_size);
            slab.mixed_bytes += mixed.as_ref().map_or(0, Mixed::bytes);
            let old = match mixed {
                Some(mixed) => slab.mixed.insert(hash, mixed),
                None => slab.mixed.remove(&hash),
            };
            slab.mixed_bytes -= old.as_ref().map_or(0, Mixed::bytes);
        }
        Some(entry.compact_bytes() + slab.mixed.get(&hash)?.bytes())
    }
    /// `Slab::mixed` without paragraphs whose entry went, or has a compact.
    #[cold]
    #[inline(never)]
    fn sweep_mixed(slab: &mut Slab, entries: &Hashed<Entry>) {
        let mut bytes = 0;
        slab.mixed.retain(|hash, mixed| {
            let keep = entries
                .get(hash)
                .is_some_and(|entry| entry.compact.is_none());
            bytes += if keep { mixed.bytes() } else { 0 };
            keep
        });
        slab.mixed_bytes = bytes;
    }
    fn remove(&mut self, hash: u64) -> Entry {
        let entry = self.entries.remove(&hash).expect("cached");
        self.shaped_bytes -= entry.shaped_bytes();
        self.compact_bytes -= entry.compact_bytes();
        self.recent.retain(|recent| *recent != hash);
        entry
    }
    /// Keep a dropped text's lines for new texts, and give back its part
    /// of the compact lists.
    fn retire(&mut self, entry: Entry) {
        self.recycle(entry.lines);
        self.recycle_words(entry.words);
        self.retire_compact(entry.compact);
    }
    /// Keep a dropped text's word lists for new texts.
    fn recycle_words(&mut self, words: Option<Box<words::Words>>) {
        if let Some(words) = words.and_then(words::Words::recycle)
            && self.spare_words.len() < SPARE_LINES
        {
            self.spare_words.push(words);
        }
    }
    fn retire_compact(&mut self, compact: Option<Compact>) {
        if let Some(compact) = compact {
            self.slab.drop(&compact, &mut self.entries);
        }
    }
    /// Keep `lines` for new texts to shape into.
    fn recycle(&mut self, lines: Option<Vec<BufferLine>>) {
        let Some(mut lines) = lines else {
            return;
        };
        for line in lines.drain(..) {
            let len = line.text().len();
            if len <= SPARE_TEXT && self.spare.len() < SPARE_LINES {
                self.spare.push(line);
            } else if len > SPARE_TEXT
                && len <= SPARE_LONG_TEXT
                && self.spare_long.len() < SPARE_LONG_LINES
            {
                self.spare_long.push(line);
            }
        }
        // A one-line text's list: most texts are one line.
        if lines.capacity() == 1 && self.spare_lists.len() < SPARE_LINES {
            self.spare_lists.push(lines);
        }
    }
    /// Spare lines for a text of `text`'s lines: long ones for long lines.
    fn spare_for(&mut self, text: &str) -> Vec<BufferLine> {
        // Lines counted at \n: a short text breaking at \r alone or a bidi
        // paragraph separator gets too little room and grows its list once.
        let lines = text.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let long = text.len() > lines * SPARE_TEXT;
        let mut taken = match lines {
            1 => self.spare_lists.pop().unwrap_or_default(),
            _ => Vec::new(),
        };
        taken.reserve_exact(lines);
        for pool in if long {
            [&mut self.spare_long, &mut self.spare]
        } else {
            [&mut self.spare, &mut self.spare_long]
        } {
            let keep = pool.len().saturating_sub(lines - taken.len());
            taken.extend(pool.drain(keep..));
        }
        taken
    }
    /// Past a budget, drop the least recently used (never `keep`): shaped
    /// lines first, keeping measurements where the text has them.
    fn evict(&mut self, keep: u64) {
        if self.shaped_bytes > SHAPED_BUDGET {
            // Words go with the text they were shaped for, at the next text
            // shaped (`sweep_words`).
            self.sweep_due = true;
            for hash in self.by_age(keep, Entry::shaped) {
                if self.shaped_bytes <= SHAPED_BUDGET / 4 * 3 {
                    break;
                }
                let entry = self.entries.get_mut(&hash).expect("listed");
                self.shaped_bytes -= entry.shaped_bytes();
                let words = entry.words.take();
                let lines = entry.lines.take();
                entry.laid = None;
                if entry.compact.is_none() {
                    // Nothing left to measure from.
                    self.compact_bytes -= entry.compact_bytes();
                    self.entries.remove(&hash);
                }
                self.recycle(lines);
                self.recycle_words(words);
            }
            self.recent.retain(|hash| self.entries.contains_key(hash));
        }
        if self.compact_bytes > COMPACT_BUDGET {
            for hash in self.by_age(keep, |_| true) {
                if self.compact_bytes <= COMPACT_BUDGET / 4 * 3 {
                    break;
                }
                let entry = self.entries.remove(&hash).expect("listed");
                self.shaped_bytes -= entry.shaped_bytes();
                self.compact_bytes -= entry.compact_bytes();
                self.retire(entry);
            }
            self.recent.retain(|hash| self.entries.contains_key(hash));
        }
    }
    /// Entries matching `filter`, least recently used first, except `keep`.
    fn by_age(&self, keep: u64, filter: impl Fn(&Entry) -> bool) -> Vec<u64> {
        let mut by_age: Vec<(u64, u64)> = self
            .entries
            .iter()
            .filter(|(hash, entry)| **hash != keep && filter(entry))
            .map(|(hash, entry)| (entry.used, *hash))
            .collect();
        by_age.sort_unstable();
        by_age.into_iter().map(|(_, hash)| hash).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::ShapedText;
    use zgx::{rich_text::TextRun, text_layout::LineHeight};

    fn rich(text: &str, runs: &[(usize, FontStyle, f32)]) -> RichText {
        let mut start = 0;
        let runs: Vec<TextRun> = runs
            .iter()
            .map(|(end, font, font_size)| {
                let range = start..*end;
                start = *end;
                TextRun {
                    range,
                    font: font.clone(),
                    font_size: *font_size,
                    ..Default::default()
                }
            })
            .collect();
        RichText::new(text, runs).unwrap()
    }

    /// A paragraph's ranges found from its prepared lines (`selection`) are
    /// where the paragraph shaped for them puts them
    /// (`ShapedText::selection`): wrapped, right to left among left to
    /// right, with emoji and marks, across two fonts' runs. So a link's
    /// boxes found from the lines drawn are those shaping found.
    #[test]
    fn a_ranges_boxes_from_prepared_lines_are_its_shaped_boxes() {
        let mut fonts = FontSystem::new();
        let bold = FontStyle {
            weight: 700,
            ..Default::default()
        };
        let texts = [
            "Read the docs for the details of the layout below, then the notes after it.",
            "English then עברית ועוד מילים and English again, mixed in one line that wraps.",
            "مرحبا بالعالم with Latin words in the middle and العربية at the end",
            "émoji 👩‍💻 and 🇫🇷 flags with e\u{301} marks across a wrap point here",
            "supercalifragilisticexpialidocious words longer than the line",
        ];
        for text in texts {
            let at: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
            let n = at.len();
            let rich = rich(
                text,
                &[
                    (at[n / 2], FontStyle::default(), 15.),
                    (text.len(), bold.clone(), 15.),
                ],
            );
            assert!(TextCache::handles(&rich));
            let ranges = [
                0..text.len(),
                at[2]..at[9],
                at[n / 2 - 3]..at[n / 2 + 4],
                at[n - 6]..text.len(),
            ];
            for width in [None, Some(400.), Some(160.), Some(90.)] {
                let found = TextCache::default().selection(&mut fonts, &rich, width, &ranges);
                let shaped = ShapedText::with_runs(&mut fonts, &rich, width);
                for (range, rects) in ranges.iter().zip(&found) {
                    let expected = shaped.selection(range.clone());
                    assert!(!expected.is_empty(), "{text:?} {range:?} at {width:?}");
                    assert_eq!(rects, &expected, "{text:?} {range:?} at {width:?}");
                }
                if width == Some(90.) {
                    let lines = found[0]
                        .iter()
                        .map(|r| r.y.to_bits())
                        .collect::<std::collections::BTreeSet<_>>();
                    assert!(lines.len() > 2, "{text:?} wraps at 90: {:?}", found[0]);
                }
            }
        }
    }
    /// A one-line text's list of lines is made with room for one, so the
    /// pool of them (`spare_lists`, which keeps only such lists) takes it
    /// back and the next one-line text reuses it (research B5a: lists made
    /// with room for four were freed instead).
    #[test]
    fn a_one_line_texts_list_goes_back_to_its_pool() {
        let mut cache = TextCache::default();
        let list = cache.spare_for("one line");
        assert_eq!(list.capacity(), 1);
        let at = list.as_ptr();
        cache.recycle(Some(list));
        assert_eq!(cache.spare_lists.len(), 1);
        let again = cache.spare_for("another line");
        assert_eq!(again.as_ptr(), at);
    }
    /// Text breaking other than at \n (\r alone, \r\n, a bidi paragraph
    /// separator) is given room for fewer lines than it has, from the pool
    /// of one-line lists or not: its list grows, and it lays out as it would
    /// in a fresh cache.
    #[test]
    fn text_breaking_other_than_at_newlines_lays_out_the_same_from_the_pool() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let texts = [
            "a\rb",
            "a\r\nb\rc",
            "a\u{2029}b",
            "a\u{85}b",
            "a\x1eb",
            "a\rb\nc",
        ];
        let lines = |cache: &mut TextCache, fonts: &mut FontSystem, text: &zgx::TextStr| {
            let laid = cache.layout_plain(fonts, text, 14., &font, None);
            laid.lines
                .iter()
                .map(|line| (line.text().to_owned(), line.layout_opt().map(Vec::len)))
                .collect::<Vec<_>>()
        };
        for text in texts {
            let text: zgx::TextStr = text.into();
            let mut pooled = TextCache::default();
            let spare = pooled.spare_for("one line");
            pooled.recycle(Some(spare));
            let fresh = lines(&mut TextCache::default(), &mut fonts, &text);
            assert_eq!(lines(&mut pooled, &mut fonts, &text), fresh, "{text:?}");
        }
        let text: zgx::TextStr = "a\rb".into();
        assert_eq!(lines(&mut TextCache::default(), &mut fonts, &text).len(), 2);
    }
    /// Plain text as one run, laid out as rich text is.
    fn plain(text: &zgx::TextStr, font_size: f32, font: &FontStyle) -> RichText {
        let run = zgx::rich_text::TextRun {
            range: 0..text.len(),
            font: font.clone(),
            font_size,
            ..Default::default()
        };
        RichText::new(text.clone(), vec![run]).expect("one valid run")
    }
    /// Plain text's min-content size worked out from its own words is the
    /// size of its broken copy (`min_content_lines`) measured unwrapped, to
    /// the bit: words and blanks, punctuation, hyphens, non-breaking and
    /// leading spaces, emoji and combining marks, at three sizes; and it is
    /// worked out so for ordinary words, not measured from the copy.
    #[test]
    fn min_content_from_its_words_is_its_broken_copys_size() {
        let texts = [
            "Your invoice is ready",
            "  leading spaces and  double  spaces ",
            "hyphen-ated words, commas; and (brackets) [too]",
            "non\u{a0}breaking\u{a0}space and a !bang ?",
            "a -> b != c |> d :: e",
            "url like https://example.com/path/to/thing?x=1",
            "émoji 👩‍💻 and 🇫🇷 flags with e\u{301} marks",
            "supercalifragilisticexpialidocious",
            "x",
            "tab\tseparated\twords",
            "x->y!=z|>w and foo/bar/baz-qux",
            "1,000.50 (USD) — em-dash–en-dash",
        ];
        for mut fonts in [FontSystem::new()] {
            for font in [
                FontStyle::default(),
                FontStyle {
                    weight: 700,
                    ..Default::default()
                },
            ] {
                for font_size in [11., 16., 22.] {
                    let mut cache = TextCache::default();
                    for text in texts {
                        let text: zgx::TextStr = text.into();
                        let fast = cache.min_content_plain(&mut fonts, &text, font_size, &font);
                        let copy: zgx::TextStr = zgx::text_layout::min_content_lines(&text).into();
                        let measured = TextCache::default()
                            .measure_plain(&mut fonts, &copy, font_size, &font, None);
                        assert_eq!(
                            (fast.0.to_bits(), fast.1.to_bits()),
                            (measured.0.to_bits(), measured.1.to_bits()),
                            "{text:?} at {font_size}: {fast:?} vs {measured:?}"
                        );
                    }
                    let text: zgx::TextStr = "Your invoice is ready".into();
                    let hash =
                        cache.plain_entry(&mut fonts, &text, font_size, &font, Need::Measure);
                    assert!(cache.entries[&hash].min_content(&text).is_some());
                    // Rich text: one run, and runs of other sizes and weights
                    // meeting inside a word and at a break.
                    let bold = FontStyle {
                        weight: 700,
                        ..font.clone()
                    };
                    for text in texts {
                        let third = |i: usize| {
                            (text.len() * i / 3..=text.len())
                                .find(|&at| text.is_char_boundary(at))
                                .unwrap()
                        };
                        // Or at the space after it, as styled words meet.
                        let space = |i: usize| {
                            text[third(i)..]
                                .find(' ')
                                .map_or(text.len(), |at| third(i) + at + 1)
                        };
                        let runs = [
                            vec![(text.len(), font.clone(), font_size)],
                            vec![
                                (third(1), font.clone(), font_size),
                                (third(2), bold.clone(), font_size * 1.5),
                                (text.len(), font.clone(), font_size * 0.75),
                            ],
                            vec![
                                (space(1), font.clone(), font_size),
                                (space(2), bold.clone(), font_size * 1.5),
                                (text.len(), font.clone(), font_size * 0.75),
                            ],
                        ];
                        for runs in runs {
                            let mut end = 0;
                            let runs: Vec<_> = runs
                                .into_iter()
                                .filter(|r| {
                                    let keep = r.0 > end;
                                    end = end.max(r.0);
                                    keep
                                })
                                .collect();
                            let rich = rich(text, &runs);
                            let fast = cache.min_content(&mut fonts, &rich);
                            let measured = TextCache::default().measure(
                                &mut fonts,
                                &rich.min_content_lines(),
                                None,
                            );
                            assert_eq!(
                                (fast.0.to_bits(), fast.1.to_bits()),
                                (measured.0.to_bits(), measured.1.to_bits()),
                                "rich {text:?} at {font_size}: {fast:?} vs {measured:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    /// A clamped or ellipsized text measured from its prepared lines (its
    /// cut alone shaped) is the size `ShapedText::with_runs` gives it, to the
    /// bit: at three clamps, ellipsized or clipped, many widths, plain and in
    /// runs of other sizes, overflowing or not.
    #[test]
    fn a_clamped_text_measured_from_its_prepared_lines_is_shaped_texts_size() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let texts = [
            "Attached are the photos from the trail, the lake at dawn and the long ridge after",
            "Grace Hopper",
            "émoji 👩‍💻 and 🇫🇷 flags with e\u{301} marks in a preview that wraps",
            "supercalifragilisticexpialidocious and more words after it",
            "שלום עולם and some mixed ascii text after the hebrew words",
            "a\nb\nc and a new line or two\nd",
        ];
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let bold = FontStyle {
            weight: 700,
            ..Default::default()
        };
        let mut cache = TextCache::default();
        for text in texts {
            let split = (text.len() / 2..=text.len())
                .find(|&at| text.is_char_boundary(at))
                .unwrap();
            for runs in [
                vec![(text.len(), font.clone(), 14.)],
                vec![(split, font.clone(), 14.), (text.len(), bold.clone(), 18.)],
            ] {
                for (clamp, overflow) in [
                    (Some(1), TextOverflow::Ellipsis),
                    (Some(2), TextOverflow::Ellipsis),
                    (Some(3), TextOverflow::Ellipsis),
                    (Some(2), TextOverflow::Clip),
                    (None, TextOverflow::Ellipsis),
                ] {
                    let options = TextOptions {
                        overflow,
                        line_clamp: clamp.and_then(std::num::NonZeroU32::new),
                    };
                    let clamped = rich(text, &runs).with_options(options);
                    for width in (30..420).step_by(13) {
                        let width = Some(width as f32 + 0.29);
                        let measured = cache.measure(&mut fonts, &clamped, width);
                        let shaped = ShapedText::with_runs(&mut fonts, &clamped, width).size();
                        assert_eq!(
                            (measured.0.to_bits(), measured.1.to_bits()),
                            (shaped.0.to_bits(), shaped.1.to_bits()),
                            "{text:?} {options:?} at {width:?}: {measured:?} vs {shaped:?}"
                        );
                    }
                }
            }
        }
    }
    /// A clamped text measured at a width that breaks it a glyph a line (a
    /// min-content probe) places the clamp's lines and the next alone, and
    /// measures as shaped text does; laid out whole at that width after,
    /// it has every line, as a cache that never measured it lays them out.
    #[test]
    fn a_clamped_text_measured_narrow_places_its_clamp_and_lays_out_whole_after() {
        use zgx::text_layout::{TextOptions, TextOverflow};
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        for text in [
            "Grace Hopper wrote",
            "deep learning theory paper",
            "ab cd ef gh",
        ] {
            let runs = [(text.len(), font.clone(), 14.)];
            for (clamp, overflow) in [
                (1, TextOverflow::Clip),
                (1, TextOverflow::Ellipsis),
                (2, TextOverflow::Ellipsis),
            ] {
                let options = TextOptions {
                    overflow,
                    line_clamp: std::num::NonZeroU32::new(clamp),
                };
                let clamped = rich(text, &runs).with_options(options);
                for width in [Some(0.), Some(2.5), Some(7.85), Some(40.29)] {
                    let mut cache = TextCache::default();
                    let placed = || words::WORK.with(|w| w.get().placed);
                    let before = placed();
                    let measured = cache.measure(&mut fonts, &clamped, width);
                    // At 0 a line a word: the clamp's lines and the next, not all.
                    if width == Some(0.) {
                        let glyphs = text.chars().filter(|c| *c != ' ').count();
                        assert!(
                            placed() - before < glyphs,
                            "{text:?} clamped to {clamp}: {} glyphs placed of {glyphs}",
                            placed() - before
                        );
                    }
                    let shaped = ShapedText::with_runs(&mut fonts, &clamped, width).size();
                    assert_eq!(
                        (measured.0.to_bits(), measured.1.to_bits()),
                        (shaped.0.to_bits(), shaped.1.to_bits()),
                        "{text:?} clamped to {clamp} at {width:?}"
                    );
                    let lines = |cache: &mut TextCache, fonts: &mut FontSystem| {
                        cache
                            .layout(fonts, &clamped, width)
                            .runs(None)
                            .map(|run| (run.glyphs.len(), run.line_w.to_bits()))
                            .collect::<Vec<_>>()
                    };
                    let whole = lines(&mut cache, &mut fonts);
                    let fresh = lines(&mut TextCache::default(), &mut fonts);
                    assert_eq!(whole, fresh, "{text:?} clamped to {clamp} at {width:?}");
                }
            }
        }
    }
    /// A long text is found by its own hash wherever it is used: the same
    /// text at another size, and texts of one length dropped and made again
    /// (likely at the address the last one had), each get the hash their
    /// whole text makes, and their own entry.
    /// The text cache's maps take a key's hash as it is (`Hashed`): it is
    /// spread at both ends, its low bits (a table's bucket) and its top
    /// seven (hashbrown's tag), over texts that differ by little (rows
    /// numbered in turn, a terminal's lines, numbers, a long shared start).
    #[test]
    fn a_keys_hash_spreads_at_both_ends() {
        let font = FontStyle::default();
        let filler = "the same words in every row of the list, ".repeat(13);
        let rows = |i: usize| format!("Row {i}");
        let terminal = |i: usize| format!("user@host:~/src/zgx$ ls -la build/{i:05}.o");
        let numbers = |i: usize| format!("{}", i * 7);
        let long = |i: usize| format!("{filler}{i}");
        let sets: [(&str, &dyn Fn(usize) -> String); 4] = [
            ("rows", &rows),
            ("terminal", &terminal),
            ("numbers", &numbers),
            ("long", &long),
        ];
        // 16,384 keys in 32,768 buckets: a table at half its room.
        let (keys, buckets) = (1usize << 14, 1usize << 15);
        for (name, text) in sets {
            let mut bucket = vec![0u32; buckets];
            let mut tags = [0u32; 128];
            for i in 0..keys {
                let hash = Key::plain_hash(&text(i), 14., &font);
                bucket[hash as usize & (buckets - 1)] += 1;
                tags[(hash >> 57) as usize] += 1;
            }
            // As many empty buckets as keys placed at random leave (e^-0.5).
            let empty = bucket.iter().filter(|&&n| n == 0).count() as f64 / buckets as f64;
            assert!(
                (empty - (-0.5f64).exp()).abs() < 0.02,
                "{name}: {empty} empty"
            );
            let fullest = *bucket.iter().max().unwrap();
            assert!(fullest <= 8, "{name}: a bucket of {fullest}");
            // Every tag near its share (128 each).
            let (least, most) = (tags.iter().min().unwrap(), tags.iter().max().unwrap());
            assert!(*least >= 64 && *most <= 192, "{name}: tags {least}..{most}");
        }
    }
    #[test]
    fn a_long_texts_kept_hash_is_never_another_texts() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let filler = "the same words in every row of the list, ".repeat(13);
        let mut cache = TextCache::default();
        let mut look_up = |text: &zgx::TextStr, size: f32| {
            let hash = cache.plain_entry(&mut fonts, text, size, &font, Need::Measure);
            assert_eq!(
                hash,
                Key::plain_hash(text, size, &font),
                "{:?} at {size}",
                &text[..20]
            );
            assert!(cache.entries[&hash].key.is_plain(text, size, &font));
        };
        let kept: zgx::TextStr = format!("Row of the list 000: {filler}").into();
        for size in [14., 14., 16., 14., 16., 16.] {
            look_up(&kept, size);
        }
        for i in 0..32 {
            // Made, looked up twice, and dropped: the next is likely where
            // it was.
            let row: zgx::TextStr = format!("Row of the list {i:03}: {filler}").into();
            look_up(&row, 14.);
            look_up(&row, 14.);
            drop(row);
        }
    }
    /// A text's hash gone on from any text it starts with (a stream's last
    /// state) is its hash read whole, and so is the state it leaves.
    #[test]
    fn a_text_hash_goes_on_from_any_text_it_starts_with() {
        let text: Vec<u8> = (0..200u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        for len in 0..=text.len() {
            let (whole_state, whole) = TextHash::START.of(&text[..len]);
            // rustc-hash's own, as hashing a string takes its bytes in.
            let mut fx = FxHasher::default();
            fx.write(&text[..len]);
            fx.write_u8(0xff);
            assert_eq!(TextHash::hasher_after(whole).finish(), fx.finish(), "{len}");
            for start in 0..=len {
                let (from, _) = TextHash::START.of(&text[..start]);
                let (state, hash) = from.of(&text[..len]);
                assert_eq!(hash, whole, "{start}..{len}");
                assert_eq!(
                    (state.s0, state.s1, state.read),
                    (whole_state.s0, whole_state.s1, whole_state.read),
                    "{start}..{len}"
                );
            }
        }
        // Texts a byte apart, anywhere, hash apart.
        let (_, of) = TextHash::START.of(&text);
        for at in 0..text.len() {
            let mut other = text.clone();
            other[at] ^= 1;
            assert_ne!(TextHash::START.of(&other).1, of, "{at}");
        }
    }
    /// A stream's chunks, each looked up as a frame does (measured at two
    /// widths, its min-content, laid out): once it is found to grow, each
    /// chunk's text is hashed on from the last (only what was appended
    /// read), its state again not at all, and every hash is the one its
    /// whole text makes, its entry its own.
    #[test]
    fn a_streams_chunk_hashes_only_what_it_appended() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let words = "The reply arrives a few words at a time, each chunk an append. ";
        let mut text = words.repeat(40);
        let mut cache = TextCache::default();
        let read = || HASHED_BYTES.with(|read| read.replace(0));
        for chunk in 0..24 {
            let appended = match chunk {
                0 => text.len(),
                _ => {
                    let more = &words[(chunk * 7) % 40..][..24];
                    text.push_str(more);
                    more.len()
                }
            };
            let shown: zgx::TextStr = text.as_str().into();
            read();
            let mut hashes = Vec::new();
            for width in [Some(320.), None] {
                cache.measure_plain(&mut fonts, &shown, 14., &font, width);
                hashes.push(cache.plain_entry(&mut fonts, &shown, 14., &font, Need::Measure));
            }
            cache.layout_plain(&mut fonts, &shown, 14., &font, Some(320.));
            let hashed = read();
            // Its first two states are hashed whole: the second is the one
            // found to grow (`prepare`), which the next ones read on from.
            if chunk >= 2 {
                assert!(
                    hashed <= appended + 32,
                    "chunk {chunk}: {hashed} bytes hashed for {appended} appended"
                );
            }
            let whole = Key::plain_hash(&shown, 14., &font);
            assert!(hashes.iter().all(|hash| *hash == whole), "chunk {chunk}");
            assert_eq!(*cache.entries[&whole].key.text, *shown, "chunk {chunk}");
        }
        // A longer text that does not start with the stream's (another
        // paragraph): hashed whole, not on from the stream's.
        let other: zgx::TextStr = format!("A{text}").into();
        let hash = cache.plain_entry(&mut fonts, &other, 14., &font, Need::Measure);
        assert_eq!(hash, Key::plain_hash(&other, 14., &font));
        assert_eq!(*cache.entries[&hash].key.text, *other);
        // A few such texts in a row: the stream is let go, and its next
        // states hashed whole until it is found to grow again; then read on
        // from as before.
        for i in 1..LAPSES {
            let other: zgx::TextStr = format!("{i}{text}").into();
            cache.plain_entry(&mut fonts, &other, 14., &font, Need::Measure);
        }
        assert_eq!(cache.stream.len, usize::MAX, "let go");
        for chunk in 0..3 {
            text.push_str("and still more of it arriving, ");
            let shown: zgx::TextStr = text.as_str().into();
            read();
            let hash = cache.plain_entry(&mut fonts, &shown, 14., &font, Need::Measure);
            let hashed = read();
            assert_eq!(hash, Key::plain_hash(&shown, 14., &font), "again {chunk}");
            if chunk >= 2 {
                assert!(hashed <= 31 + 32, "again {chunk}: {hashed} bytes hashed");
            }
        }
    }
    /// A Markdown paragraph streamed: rich text of runs (plain, bold, a
    /// code span's monospace, plain again) whose last run grows a chunk at
    /// a time, each state measured at two widths and laid out as a frame
    /// does. Once it is found to grow, each chunk's text is hashed on from
    /// the last (only what was appended read), and every hash is the one
    /// its whole key makes.
    #[test]
    fn a_streamed_markdown_paragraph_hashes_only_what_it_appended() {
        let mut fonts = FontSystem::new();
        let plain = FontStyle::default();
        let bold = FontStyle {
            weight: 700,
            ..Default::default()
        };
        let code = FontStyle {
            family: zgx::text_layout::FontFamily::Monospace,
            ..Default::default()
        };
        // As Markdown renders it: its marks gone, its runs split at spaces.
        let head = "A reply with bold words and a code span in it, then ";
        let (bold_at, code_at) = (head.find("bold").unwrap(), head.find("code").unwrap());
        let words = "more of the answer arriving a few words at a time as it streams. ";
        let mut text = format!("{head}{}", words.repeat(30));
        let mut cache = TextCache::default();
        let read = || HASHED_BYTES.with(|read| read.replace(0));
        for chunk in 0..16 {
            let appended = match chunk {
                0 => text.len(),
                _ => {
                    let more = &words[(chunk * 5) % 40..][..24];
                    text.push_str(more);
                    more.len()
                }
            };
            let paragraph = rich(
                &text,
                &[
                    (bold_at, plain.clone(), 14.),
                    (bold_at + 10, bold.clone(), 14.),
                    (code_at, plain.clone(), 14.),
                    (code_at + 9, code.clone(), 14.),
                    (text.len(), plain.clone(), 14.),
                ],
            );
            read();
            for width in [Some(320.), None] {
                cache.measure(&mut fonts, &paragraph, width);
            }
            cache.layout(&mut fonts, &paragraph, Some(320.));
            let hashed = read();
            if chunk >= 2 {
                assert!(
                    hashed <= appended + 32,
                    "chunk {chunk}: {hashed} bytes hashed for {appended} appended"
                );
            }
            let key = Key::of(&paragraph, false);
            let hash = key.hash();
            assert!(cache.entries[&hash].key == key, "chunk {chunk}");
            assert!(
                cache.entries[&hash].words.is_some(),
                "chunk {chunk}: laid out from its words, as a stream is"
            );
        }
    }
    /// Rows from one template, the same length and long, looked up in
    /// turn, as another row grown, as copies at another address, grown as a
    /// stream's next state, and after a rest: each is found by its own key,
    /// never another row's, and its hash is the one its whole text makes.
    #[test]
    fn same_length_templated_rows_never_collide() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let filler = "the same words in every row of the list, ".repeat(13);
        let rows: Vec<zgx::TextStr> = (0..64)
            .map(|i| format!("Row of the list {i:03}: {filler}").into())
            .collect();
        assert!(rows.iter().all(|row| row.len() == rows[0].len()));
        let mut cache = TextCache::default();
        let mut seen = std::collections::HashSet::new();
        let look_up = |cache: &mut TextCache, fonts: &mut FontSystem, text: &zgx::TextStr| {
            let hash = cache.plain_entry(fonts, text, 14., &font, Need::Measure);
            assert_eq!(hash, Key::plain_hash(text, 14., &font), "{:?}", &text[..20]);
            assert_eq!(*cache.entries[&hash].key.text, **text, "{:?}", &text[..20]);
            hash
        };
        let grown = |row: &zgx::TextStr| -> zgx::TextStr { format!("{row} and more").into() };
        for round in 0..2 {
            for row in &rows {
                let hash = look_up(&mut cache, &mut fonts, row);
                if round == 0 {
                    assert!(seen.insert(hash), "{:?}", &row[..20]);
                }
            }
            for (i, row) in rows.iter().enumerate() {
                let hash = look_up(&mut cache, &mut fonts, row);
                let copy: zgx::TextStr = (**row).into();
                assert_eq!(look_up(&mut cache, &mut fonts, &copy), hash);
                look_up(&mut cache, &mut fonts, &grown(&rows[(i + 1) % rows.len()]));
                look_up(&mut cache, &mut fonts, row);
                look_up(&mut cache, &mut fonts, &grown(row));
            }
            cache.rest(std::iter::empty());
        }
        assert_eq!(seen.len(), rows.len());
    }
    #[test]
    fn plain_text_is_found_by_the_key_its_rich_text_makes() {
        let font = FontStyle {
            weight: 600,
            italic: true,
            ..Default::default()
        };
        for text in ["hello", "two words", "a\nb", "héllo wörld"] {
            let text: zgx::TextStr = text.into();
            let key = Key::of(&plain(&text, 13., &font), true);
            assert!(Key::plain(&text, 13., &font, true) == key, "{text:?}");
            assert_eq!(Key::plain_hash(&text, 13., &font), key.hash(), "{text:?}");
            assert!(key.is_plain(&text, 13., &font));
            assert!(!key.is_plain(&text, 14., &font));
            assert!(!key.is_plain(&text, 13., &FontStyle::default()));
            assert!(!Key::of(&plain(&text, 13., &font), false).is_plain(&text, 13., &font));
        }
    }
    /// Plain text prepared from its text (`Source::Plain`) lays out as the
    /// one-run rich text it was prepared from before, line breaks, a final
    /// one's caret row and tabs included, at every width.
    #[test]
    fn plain_text_lays_out_as_its_one_run_rich_text() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let texts = [
            "a\nb",
            "line one\nline two\n",
            "\n\nthree\r\nlines",
            "tab\there\n  indented",
            "one line only",
        ];
        let laid = |cache: &mut TextCache, fonts: &mut FontSystem, hash, width| {
            let laid = cache.laid_out(fonts, hash, width);
            laid.runs(None)
                .map(|run| {
                    let glyphs: Vec<_> = run
                        .glyphs
                        .iter()
                        .map(|g| (g.glyph_id, g.start, g.end, g.x.to_bits(), g.w.to_bits()))
                        .collect();
                    (
                        run.line_i,
                        run.line_y.to_bits(),
                        run.line_w.to_bits(),
                        glyphs,
                    )
                })
                .collect::<Vec<_>>()
        };
        for text in texts {
            let text: zgx::TextStr = text.into();
            for width in [None, Some(40.), Some(500.)] {
                let mut plain_cache = TextCache::default();
                let source = Source::Plain {
                    text: &text,
                    font_size: 15.,
                    font: &font,
                };
                let hash = plain_cache.entry(&mut fonts, source, true, Need::Layout);
                let from_plain = laid(&mut plain_cache, &mut fonts, hash, width);
                let mut rich_cache = TextCache::default();
                let rich = plain(&text, 15., &font);
                let hash = rich_cache.entry(&mut fonts, Source::Rich(&rich), true, Need::Layout);
                let from_rich = laid(&mut rich_cache, &mut fonts, hash, width);
                assert!(from_plain == from_rich, "{text:?} at {width:?}");
                let lines: std::collections::BTreeSet<_> =
                    from_plain.iter().map(|run| run.0).collect();
                assert_eq!(
                    lines.len(),
                    text.split('\n').count(),
                    "{text:?}: a line per line break and the caret row"
                );
            }
        }
    }
    #[test]
    fn sizes_match_shaped_text_at_every_width() {
        let mut fonts = FontSystem::new();
        let body = FontStyle::default();
        let bold = FontStyle {
            weight: 700,
            ..FontStyle::default()
        };
        let tall = FontStyle {
            line_height: LineHeight::px(31.),
            ..FontStyle::default()
        };
        let long = "The renderer keeps every glyph retained while streaming tokens arrive; \
                    supercalifragilisticexpialidocious words wrap between glyphs.\n\n  indented  \
                    blanks   and\ttabs\r\nend\n";
        let texts = [
            rich("", &[]),
            rich(long, &[(long.len(), body.clone(), 14.)]),
            rich(
                long,
                &[
                    (4, bold.clone(), 22.),
                    (40, tall, 13.),
                    (long.len(), body.clone(), 14.),
                ],
            ),
            rich("abc אבג xyz דהו", &[(21, body.clone(), 16.)]),
            // An editor's own break ending the text (U+001E): its row after
            // it is measured, as it is drawn.
            rich("ab\u{1e}", &[(3, body.clone(), 14.)]),
            rich(
                "one\u{1e}two\u{1e}",
                &[(4, bold.clone(), 18.), (8, body.clone(), 14.)],
            ),
            rich("אבג abc", &[(10, body.clone(), 16.)]),
        ];
        // Bidi text, each span fitted in its own direction against its
        // paragraph's: Hebrew and Arabic in a left-to-right paragraph and
        // the other way, blanks at a span's ends and runs of them, a word
        // too wide for any line in each direction, and two sizes.
        let bidi = [
            "The meeting moved: הפגישה נדחתה ליום חמישי אחר הצהריים, then back to English words.",
            "תודה! אני אבדוק את זה מחר בבוקר ואחזור אליך, with English inside it, ואז שוב עברית.",
            "تم نقل الاجتماع إلى يوم الخميس بعد الظهر في الساعة الثالثة.",
            "Quick note: the Arabic label reads «إعدادات» and the Hebrew one «הגדרות».",
            "abc   אבגדהוזחטיכלמנסעפצקרשתאבגדהוזחטיכלמנסעפצקרשת   xyz supercalifragilistic",
            "אבג supercalifragilisticexpialidocious דהו  זחט  ",
            "  leading אבג דהו  trailing  ",
            "one\nשתיים שלוש\nfour אבג five\n\nשש",
        ];
        let mut texts = texts.to_vec();
        for text in bidi {
            texts.push(rich(text, &[(text.len(), body.clone(), 15.)]));
        }
        let mixed = bidi[0];
        texts.push(rich(
            mixed,
            &[
                (19, bold.clone(), 15.),
                (40, body.clone(), 22.),
                (mixed.len(), body.clone(), 13.),
            ],
        ));
        let mut cache = TextCache::default();
        // Shaped, then right-to-left text kept as a trim keeps a paragraph
        // it drops the lines of (`Mixed`).
        for text in &texts {
            cache.measure(&mut fonts, text, None);
        }
        for (hash, entry) in &mut cache.entries {
            if entry.compact.is_none()
                && let Some(lines) = entry.lines.take()
            {
                match Mixed::of(&lines, entry.metrics.font_size) {
                    Some(mixed) => drop(cache.slab.mixed.insert(*hash, mixed)),
                    None => entry.lines = Some(lines),
                }
                entry.laid = None;
            }
            entry.sizes.clear();
        }
        for text in &texts {
            let widths = [
                None,
                Some(900.),
                Some(333.3),
                Some(120.),
                Some(41.7),
                Some(9.),
                Some(0.),
            ];
            // And every width from 0 to 700 in steps of 7.3, for bidi text.
            let steps = (0..96).map(|step| Some(step as f32 * 7.3));
            let bidi = text.text().chars().any(|c| c >= '\u{590}');
            for width in widths.into_iter().chain(steps.filter(|_| bidi)) {
                assert_eq!(
                    cache.measure(&mut fonts, text, width),
                    ShapedText::with_runs(&mut fonts, text, width).size(),
                    "{:?} at {width:?}",
                    text.text()
                );
            }
        }
        // Bidi text measures by arithmetic too, and right-to-left text has no
        // compact as it is shaped (one size each: the text in three splits a
        // word between two, its glyphs then setting two line heights).
        let mut plain = TextCache::default();
        for text in bidi {
            plain.measure(
                &mut fonts,
                &rich(text, &[(text.len(), body.clone(), 15.)]),
                None,
            );
            assert!(
                plain.entries.values().all(|e| e.compact.is_none()),
                "{text:?}"
            );
            let mut entries = cache.entries.iter().filter(|(_, e)| &*e.key.text == text);
            assert!(
                entries.any(|(hash, e)| e.lines.is_none() && cache.slab.mixed.contains_key(hash)),
                "{text:?}"
            );
        }
        // Spans against their line's direction run backwards: in each
        // direction of paragraph.
        for text in [bidi[0], bidi[1]] {
            let mut entries = cache.entries.iter().filter(|(_, e)| &*e.key.text == text);
            let backwards = |(hash, _): (&u64, &Entry)| {
                cache.slab.mixed.get(hash).is_some_and(|mixed| {
                    mixed.compact.spans.iter().any(|span| span.start > span.end)
                })
            };
            assert!(entries.any(backwards), "{text:?}");
        }
        assert_eq!(cache.shaped, texts.len() as u64);
    }

    /// A compact's size (asserted beside `Compact` too, which every build
    /// checks as it compiles): an entry holds one, and the cache moves
    /// entries, inline up to a size and by a call to `memcpy` past it. A
    /// field added changes this only where it must: say so, measured.
    #[test]
    fn a_compact_is_no_larger() {
        assert_eq!(size_of::<Compact>(), 64);
    }
    /// Where every word of a text sets one line height, its broken lines
    /// take that one without looking at their words: the size looking at
    /// each word gives, to the bit, at every width. A text in two sizes
    /// sets two, and its words are looked at.
    #[test]
    fn broken_lines_take_the_one_height_their_words_set() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = TextCache::default();
        let plain_texts = [
            "one",
            "two words  ",
            "a\nb c\n\nseveral words on a line of their own here",
            "supercalifragilisticexpialidocious\tand tabs",
        ];
        let mut hashes: Vec<(u64, bool)> = plain_texts
            .iter()
            .map(|text| {
                let text: zgx::TextStr = (*text).into();
                let hash = cache.plain_entry(&mut fonts, &text, 14., &font, Need::Measure);
                (hash, true)
            })
            .collect();
        let text = "small words then large words then small again";
        for (runs, one) in [
            (vec![(text.len(), font.clone(), 14.)], true),
            (
                vec![
                    (17, font.clone(), 14.),
                    (34, font.clone(), 30.),
                    (text.len(), font.clone(), 14.),
                ],
                false,
            ),
        ] {
            let hash = cache.entry(
                &mut fonts,
                Source::Rich(&rich(text, &runs)),
                false,
                Need::Measure,
            );
            hashes.push((hash, one));
        }
        for (hash, one) in hashes {
            let entry = cache.entries.get_mut(&hash).expect("prepared");
            let line_height = entry.metrics.line_height;
            let compact = entry.compact.as_mut().expect("measured by arithmetic");
            // The same words, each looked at for its line's height.
            let mut looking = Compact {
                chunk: compact.chunk() as u32 | Compact::HEIGHTS_FOUND,
                start: compact.start,
                end: compact.end,
                words: compact.words,
                spans: compact.spans.clone(),
                lines: compact.lines.clone(),
            };
            let slab = &cache.slab;
            let widest = compact.size(slab, None, line_height).0;
            // A text of fewer words is measured word by word.
            assert_eq!(
                compact.chunk & Compact::ONE_HEIGHT != 0,
                one && compact.words >= Compact::ONE_HEIGHT_WORDS,
                "{hash}: as first measured"
            );
            for step in 0..=40 {
                let width = Some(widest * step as f32 / 40.);
                let bits = |(w, h): (f32, f32)| (w.to_bits(), h.to_bits());
                assert_eq!(
                    bits(compact.size(slab, width, line_height)),
                    bits(looking.size(slab, width, line_height)),
                    "{hash} at {width:?}"
                );
                let ((size, reach), (looked, looked_reach)) = (
                    compact.size_reach(slab, width, line_height),
                    looking.size_reach(slab, width, line_height),
                );
                assert_eq!(
                    (bits(size), reach.to_bits()),
                    (bits(looked), looked_reach.to_bits()),
                    "{hash} at {width:?}, with its reach"
                );
            }
        }
    }

    #[test]
    fn measurements_outlive_evicted_glyphs() {
        let mut fonts = FontSystem::new();
        let texts: Vec<RichText> = (0..40)
            .map(|i| {
                let text = format!("{i} ").repeat(4000);
                rich(&text, &[(text.len(), FontStyle::default(), 14.)])
            })
            .collect();
        let mut cache = TextCache::default();
        let sizes: Vec<_> = texts
            .iter()
            .map(|text| cache.measure(&mut fonts, text, Some(500.)))
            .collect();
        assert!(cache.bytes().0 <= SHAPED_BUDGET);
        assert!(cache.entries.values().any(|entry| entry.lines.is_none()));
        let shaped = cache.shaped;
        for (text, size) in texts.iter().zip(&sizes) {
            assert_eq!(cache.measure(&mut fonts, text, Some(500.)), *size);
            let narrower = cache.measure(&mut fonts, text, Some(300.));
            assert_eq!(
                narrower,
                ShapedText::with_runs(&mut fonts, text, Some(300.)).size()
            );
        }
        assert_eq!(cache.shaped, shaped, "measuring again never reshapes");
        // Drawing an evicted text shapes it again.
        cache.layout(&mut fonts, &texts[0], Some(500.));
        assert_eq!(cache.shaped, shaped + 1);
    }

    #[test]
    fn detached_measurement_keeps_no_glyphs_until_drawn() {
        let mut fonts = FontSystem::new();
        let text = "Rows a list has not mounted are measured without glyphs. ".repeat(20);
        let rich = rich(&text, &[(text.len(), FontStyle::default(), 14.)]);
        let mut cache = TextCache::default();
        let size = cache.measure_detached(&mut fonts, &rich, Some(300.));
        assert_eq!(
            size,
            ShapedText::with_runs(&mut fonts, &rich, Some(300.)).size()
        );
        assert_eq!(cache.bytes().0, 0, "no shaped lines kept");
        assert!(cache.bytes().1 > 0);
        // Other widths measure from the compact tier, without shaping.
        cache.measure_detached(&mut fonts, &rich, Some(200.));
        cache.measure(&mut fonts, &rich, Some(250.));
        assert_eq!(cache.shaped, 1);
        // Drawing shapes it once, and keeps it.
        cache.layout(&mut fonts, &rich, Some(300.));
        cache.layout(&mut fonts, &rich, Some(300.));
        assert_eq!(cache.shaped, 2);
        assert!(cache.bytes().0 > 0);
    }

    /// Clamped text the cache does not prepare is shaped once per width:
    /// measured again (a list's rows re-measured as it moves), its size is
    /// the one `ShapedText::with_runs` gave.
    #[test]
    fn clamped_text_is_measured_once() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let text = "A subject long enough to be cut short with an ellipsis at the end";
        let clamped = rich(text, &[(text.len(), FontStyle::default(), 13.)]).with_options(
            zgx::text_layout::TextOptions {
                overflow: zgx::text_layout::TextOverflow::Ellipsis,
                line_clamp: std::num::NonZeroU32::new(1),
            },
        );
        assert!(!TextCache::handles(&clamped));
        let expected = ShapedText::with_runs(&mut fonts, &clamped, Some(120.)).size();
        assert_eq!(cache.measure(&mut fonts, &clamped, Some(120.)), expected);
        let hits = cache.hits;
        assert_eq!(cache.measure(&mut fonts, &clamped, Some(120.)), expected);
        assert_eq!(cache.hits, hits + 1, "measured again without shaping");
        // Another width, or other options, is measured as itself.
        let wide = ShapedText::with_runs(&mut fonts, &clamped, Some(400.)).size();
        assert_eq!(cache.measure(&mut fonts, &clamped, Some(400.)), wide);
        let two = clamped.clone().with_options(zgx::text_layout::TextOptions {
            overflow: zgx::text_layout::TextOverflow::Ellipsis,
            line_clamp: std::num::NonZeroU32::new(2),
        });
        let expected = ShapedText::with_runs(&mut fonts, &two, Some(120.)).size();
        assert_eq!(cache.measure(&mut fonts, &two, Some(120.)), expected);
    }

    /// A paragraph streamed in, a word or a character at a time, is laid
    /// out and measured from the words of the one it grew from as it would
    /// be prepared afresh: whatever is appended (a word, the rest of one,
    /// punctuation, spaces), plain or in runs that grow or follow. Only the
    /// words after the last that holds (a space after a letter or digit)
    /// are read again.
    #[test]
    fn a_paragraph_grown_from_its_words_is_the_paragraph_made_afresh() {
        let mut fonts = FontSystem::new();
        let glyphs = |runs: LayoutRunIter<'_>| -> Vec<_> {
            runs.map(|run| {
                let glyphs: Vec<_> = run
                    .glyphs
                    .iter()
                    .map(|g| (g.glyph_id, g.start..g.end, g.x.to_bits(), g.w.to_bits()))
                    .collect();
                let geometry = [run.line_y, run.line_top, run.line_height, run.line_w];
                (run.line_i, glyphs, geometry.map(f32::to_bits))
            })
            .collect()
        };
        let bold = FontStyle {
            weight: 700,
            ..FontStyle::default()
        };
        let pieces = [
            "Tokens",
            " stream",
            " into",
            " one",
            " para",
            "graph",
            ",",
            " which",
            " grows",
            " (every",
            " frame)",
            "  and",
            " \"quoted\"",
            " 3.14",
            "x",
            " ok",
            " ",
            " end",
            ".",
        ];
        for runs in [false, true] {
            let mut cache = TextCache::default();
            let mut text = String::new();

            for piece in pieces.iter().cycle().take(4 * pieces.len()) {
                text.push_str(piece);
                // In runs: plain to the last word, which is bold.
                let rich = if runs {
                    let cut = text.rfind(' ').map_or(0, |at| at + 1);
                    let mut spans = vec![(text.len(), bold.clone(), 14.)];
                    if cut == text.len() {
                        spans = vec![(text.len(), FontStyle::default(), 14.)];
                    } else if cut > 0 {
                        spans.insert(0, (cut, FontStyle::default(), 14.));
                    }
                    rich(&text, &spans)
                } else {
                    rich(&text, &[(text.len(), FontStyle::default(), 14.)])
                };
                for width in [None, Some(240.), Some(60.)] {
                    let mut fresh = TextCache::default();
                    let expected = glyphs(fresh.layout(&mut fonts, &rich, width).runs(None));
                    let laid = cache.layout(&mut fonts, &rich, width);
                    assert_eq!(glyphs(laid.runs(None)), expected, "{text:?} at {width:?}");

                    assert_eq!(
                        cache.measure(&mut fonts, &rich, width),
                        fresh.measure(&mut fonts, &rich, width),
                        "{text:?} measured at {width:?}"
                    );
                }
            }
            assert!(cache.taken > 0, "grown from its words (in runs: {runs})");
        }
    }

    /// A wrapping text's size holds from its widest line's width to its
    /// reach (`measure_plain_reach`), as broken again there: at the widest
    /// line's width exactly, its lines break as they did, and a ULP under it
    /// they break again; up to the reach they hold, and within its margin
    /// past it the next word joins a line. Words, doubled and trailing
    /// spaces, and a word broken between its glyphs.
    #[test]
    fn a_width_within_its_reach_breaks_its_lines_as_it_did() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let texts = [
            "The window narrows a few points at a time while the text wraps.",
            "doubled  spaces   and trailing ones   ",
            "short words then averyveryverylongwordthatmustbreakbetweenitsglyphs and more",
        ];
        let mut cache = TextCache::default();
        let mut fresh = |text: &zgx::TextStr, width: f32| {
            TextCache::default().measure_plain(&mut fonts, text, 14., &font, Some(width))
        };
        let mut pinned = 0;
        for text in texts {
            let text: zgx::TextStr = text.into();
            let mut width = 40_f32;
            while width < 600. {
                let mut fonts = FontSystem::new();
                let (size, reach) =
                    cache.measure_plain_reach(&mut fonts, &text, 14., &font, Some(width));
                assert_eq!(size, fresh(&text, width), "{text:?} at {width}");
                assert!(reach == 0. || width < reach, "{width} under {reach}");
                if reach > 0. {
                    // The widest line's width: as it was. Under it, by the
                    // room a wrap width is given (`wrap_width`, 1e-3) and a
                    // rounding's worth, its lines break again.
                    // (A line's trailing blanks may run past its width, and a
                    // line ending in them holds under its width too: pinned
                    // where lines end in words.)
                    assert_eq!(
                        fresh(&text, size.0),
                        size,
                        "{text:?} at its widest {}",
                        size.0
                    );
                    if size.0 <= width && !text.contains("  ") {
                        let broken = (0..=40)
                            .map(|step| size.0 - step as f32 * 5e-5)
                            .find(|at| fresh(&text, *at) != size);
                        assert!(
                            broken.is_some_and(|at| at >= size.0 - 1.2e-3),
                            "{text:?} under {}: {broken:?}",
                            size.0
                        );
                    }
                    // Between: as it was.
                    let mut at = size.0;
                    while at < reach.min(size.0 + 400.) {
                        assert_eq!(fresh(&text, at), size, "{text:?} at {at}, reach {reach}");
                        at += 1.7;
                    }
                    // Past the reach, within its margin, a word joins.
                    if reach.is_finite() {
                        assert_eq!(
                            fresh(&text, reach.next_down()),
                            size,
                            "{text:?} under its reach"
                        );
                        let joined = (0..=40)
                            .map(|step| reach + step as f32 * 5e-5)
                            .find(|at| fresh(&text, *at) != size);
                        assert!(joined.is_some(), "{text:?}: nothing joins past {reach}");
                        pinned += 1;
                    }
                }
                width += 23.;
            }
        }
        assert!(pinned > 10, "{pinned} reaches pinned");
    }

    #[test]
    fn streaming_keeps_only_the_latest_state() {
        let mut fonts = FontSystem::new();
        let full = "Tokens stream into one paragraph, which grows every frame.\n".repeat(8);
        let mut cache = TextCache::default();
        let mut end = 5;
        while end <= full.len() {
            let text = &full[..end];
            let rich = rich(text, &[(text.len(), FontStyle::default(), 14.)]);
            let size = cache.measure(&mut fonts, &rich, Some(320.));
            assert_eq!(
                size,
                ShapedText::with_runs(&mut fonts, &rich, Some(320.)).size()
            );
            cache.layout(&mut fonts, &rich, Some(320.));
            end += 7;
        }
        // Only states shorter than `SUPERSEDED` remain besides the latest.
        let long: Vec<_> = cache
            .entries
            .values()
            .filter(|entry| entry.key.text.len() >= SUPERSEDED)
            .collect();
        assert_eq!(long.len(), 1, "earlier states were superseded");
        assert_eq!(long[0].key.text.len(), end - 7);
    }

    /// Text with inline boxes: `parts`' text, a `Some` part a box that big
    /// (width, height, baseline), its text one U+FFFC, a run of its own.
    /// A part: its text, or a box's (width, height, baseline).
    type Part<'a> = (&'a str, Option<(f32, f32, f32)>);
    fn boxed(parts: &[Part<'_>]) -> RichText {
        use zgx::rich_text::{INLINE_BOX_TEXT, InlineBox};
        let (mut text, mut runs, mut boxes) = (String::new(), Vec::new(), Vec::new());
        for (part, inline) in parts {
            let at = text.len();
            match inline {
                Some((width, height, baseline)) => {
                    text.push_str(INLINE_BOX_TEXT);
                    boxes.push(InlineBox {
                        width: *width,
                        height: *height,
                        baseline: *baseline,
                        ..InlineBox::new(at)
                    });
                }
                None => text.push_str(part),
            }
            runs.push(TextRun {
                range: at..text.len(),
                font_size: 14.,
                ..Default::default()
            });
        }
        RichText::new(text, runs)
            .unwrap()
            .with_inline_boxes(boxes)
            .unwrap()
    }

    /// A paragraph's inline boxes take their room in its lines, measured
    /// and laid out from prepared lines as a shaped text lays them out: the
    /// text after a box moves over by its width, and the box sits on the
    /// baseline, its line grown to hold it.
    #[test]
    fn inline_boxes_measure_and_lay_out_as_shaped_text() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let plain = boxed(&[("Ask  to review", None)]);
        let rich = boxed(&[
            ("Ask ", None),
            ("", Some((40., 30., 26.))),
            (" to review", None),
        ]);
        let (without, with) = (
            cache.measure(&mut fonts, &plain, None),
            cache.measure(&mut fonts, &rich, None),
        );
        let shaped = ShapedText::with_runs(&mut fonts, &rich, None);
        use zgx::text_layout::TextLayout;
        assert_eq!(with, shaped.size());
        assert!(
            (with.0 - without.0 - 40.).abs() < 0.5,
            "{with:?} {without:?}"
        );
        assert!(with.1 > without.1, "the line grew to hold it");
        let places = cache.inline_boxes(&mut fonts, &rich, None);
        assert_eq!(places, shaped.inline_boxes());
        let [(at, x, top)] = places[..] else {
            panic!("one box: {places:?}")
        };
        assert_eq!(at, 4);
        assert!((x - TextLayout::caret(&shaped, 4).x).abs() < 0.01);
        assert!(top.abs() < 0.01, "the tallest thing in its line: {top}");
        // Wrapped where it doesn't fit, it starts the next line.
        let narrow = TextLayout::caret(&shaped, 4).x + 20.;
        let places = cache.inline_boxes(&mut fonts, &rich, Some(narrow));
        assert!(places[0].1 < 0.01 && places[0].2 > 0., "{places:?}");
    }

    /// A box over a run of text of its own (an editor atom shown as a
    /// picture): as wide as the box whatever its text, the text after it
    /// moved over by the box, not by its text; the line grown to hold it.
    #[test]
    fn a_box_over_text_takes_its_width_not_its_texts() {
        use zgx::rich_text::{InlineBox, RichText, TextRun};
        use zgx::text_layout::TextLayout;
        let mut fonts = FontSystem::new();
        let text = "area is x^2+y^2 here";
        let run = |range: std::ops::Range<usize>| TextRun {
            range,
            font_size: 14.,
            ..Default::default()
        };
        let plain = RichText::new(text, vec![run(0..8), run(8..15), run(15..20)]).unwrap();
        let boxed = plain
            .clone()
            .with_inline_boxes(vec![InlineBox {
                width: 30.,
                height: 24.,
                baseline: 18.,
                ..InlineBox::new(8)
            }])
            .unwrap();
        let (a, b) = (
            ShapedText::with_runs(&mut fonts, &plain, None),
            ShapedText::with_runs(&mut fonts, &boxed, None),
        );
        let (start, end) = (TextLayout::caret(&b, 8).x, TextLayout::caret(&b, 15).x);
        assert!(
            (end - start - 30.).abs() < 0.5,
            "the box's width: {start} {end}"
        );
        assert!(
            (TextLayout::caret(&a, 8).x - start).abs() < 0.01,
            "it starts where its text did"
        );
        assert!(b.size().1 > a.size().1, "its line holds it");
        assert_eq!(b.inline_boxes().first().map(|p| p.0), Some(8));
    }

    /// A font feature tag a script can write (`font_features =
    /// "_ibw"`) on an ordinary padded span: it stays text, with its padding,
    /// and no box.
    #[test]
    fn review_a_private_tag_on_text_is_no_box() {
        use zgx::text_layout::FontFeatures;
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let padded = |features: FontFeatures| {
            let mut run = TextRun {
                range: 0..5,
                font_size: 14.,
                padding: [6., 0.],
                ..Default::default()
            };
            run.font.features = features;
            RichText::new("hello", vec![run]).unwrap()
        };
        let plain = padded(FontFeatures::default());
        let tagged = padded(FontFeatures::new([(*b"_ibw", 1)]));
        assert!(tagged.inline_boxes().is_empty(), "no box on text");
        assert_eq!(
            cache.measure(&mut fonts, &tagged, None),
            cache.measure(&mut fonts, &plain, None),
            "its padding kept"
        );
    }

    /// Text starting with a combining mark right after a box. The
    /// mark joins the box's grapheme; it mustn't become a second box glyph.
    #[test]
    fn review_a_combining_mark_after_a_box_is_not_a_second_box() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let rich = boxed(&[("", Some((40., 10., 10.))), ("\u{301}x", None)]);
        let without = boxed(&[("", Some((40., 10., 10.))), ("x", None)]);
        let (a, b) = (
            cache.measure(&mut fonts, &rich, None),
            cache.measure(&mut fonts, &without, None),
        );
        assert!((a.0 - b.0).abs() < 2., "one box's width: {a:?} {b:?}");
        assert_eq!(cache.inline_boxes(&mut fonts, &rich, None).len(), 1);
    }

    /// Where a box is, in a right-to-left paragraph: after the first
    /// word, so left of it.
    #[test]
    fn review_a_box_in_right_to_left_text_sits_between_its_words() {
        use zgx::text_layout::TextLayout;
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let first = "\u{5E9}\u{5DC}\u{5D5}\u{5DD} ";
        let rich = boxed(&[
            (first, None),
            ("", Some((40., 10., 10.))),
            (" \u{5E2}\u{5D5}\u{5DC}\u{5DD}", None),
        ]);
        let shaped = ShapedText::with_runs(&mut fonts, &rich, None);
        let places = cache.inline_boxes(&mut fonts, &rich, None);
        assert_eq!(places, shaped.inline_boxes());
        let [(at, x, _)] = places[..] else {
            panic!("{places:?}")
        };
        assert_eq!(at, first.len());
        let start_of_first = TextLayout::caret(&shaped, 0).x;
        let width = shaped.size().0;
        assert!(
            start_of_first > width / 2.,
            "starts at the right: {start_of_first} of {width}"
        );
        assert!(
            x + 40. <= start_of_first + 0.5,
            "left of the first word: {x}"
        );
        assert!(x > 0., "right of the last word: {x}");
    }

    /// boxes side by side keep their own sizes, and a box's offset
    /// counts the lines before it.
    #[test]
    fn review_adjacent_boxes_and_a_later_line() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let rich = boxed(&[
            ("a\n", None),
            ("", Some((30., 10., 10.))),
            ("", Some((50., 20., 20.))),
        ]);
        let places = cache.inline_boxes(&mut fonts, &rich, None);
        let [(at0, x0, _), (at1, x1, _)] = places[..] else {
            panic!("{places:?}")
        };
        assert_eq!((at0, at1), (2, 5));
        assert!(x0.abs() < 0.01 && (x1 - 30.).abs() < 0.01, "{places:?}");
    }

    /// A line clamp leaves out a box past it, as the shaped text says.
    #[test]
    fn review_a_clamped_box_is_not_listed_by_the_cache() {
        use zgx::text_layout::{TextLayout, TextOptions};
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let rich = boxed(&[("first\nsecond ", None), ("", Some((30., 10., 10.)))]).with_options(
            TextOptions {
                line_clamp: std::num::NonZeroU32::new(1),
                ..Default::default()
            },
        );
        let shaped = ShapedText::with_runs(&mut fonts, &rich, None);
        assert_eq!(shaped.inline_boxes(), Vec::new());
        assert_eq!(cache.inline_boxes(&mut fonts, &rich, None), Vec::new());
    }

    /// Two sizes whose padding marks match are still two texts.
    #[test]
    fn review_sizes_with_the_same_mark_are_apart() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let a = boxed(&[("x", None), ("", Some((1., 64., 64.)))]);
        let b = boxed(&[("x", None), ("", Some((2., 0., 0.)))]);
        assert_ne!(
            cache.measure(&mut fonts, &a, None),
            cache.measure(&mut fonts, &b, None)
        );
    }

    /// A box resized is a new text: measured and laid out at its new size.
    #[test]
    fn a_box_resized_measures_at_its_new_size() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let small = boxed(&[("a ", None), ("", Some((20., 10., 10.))), (" b", None)]);
        let large = small.with_box_sizes([(50., 10., 10.)]);
        let (a, b) = (
            cache.measure(&mut fonts, &small, None),
            cache.measure(&mut fonts, &large, None),
        );
        assert!((b.0 - a.0 - 30.).abs() < 0.5, "{a:?} {b:?}");
        assert_eq!(b, ShapedText::with_runs(&mut fonts, &large, None).size());
    }

    /// A box resized shapes no word again: those beside it come from the
    /// run cache as they were, and it is no word of its own to cache.
    #[test]
    fn a_box_resized_shapes_no_word_again() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let start = boxed(&[
            ("Ask about ", None),
            ("", Some((20., 10., 10.))),
            (" this change, and more words", None),
        ]);
        cache.layout(&mut fonts, &start, Some(200.));
        let words = fonts.shape_run_cache.len();
        assert!(words > 3, "{words}");
        for width in [30., 45., 60., 20.] {
            let resized = start.with_box_sizes([(width, 12., 9.)]);
            cache.layout(&mut fonts, &resized, Some(200.));
        }
        assert_eq!(fonts.shape_run_cache.len(), words);
    }

    /// A stream of text with a box in an early line keeps that line's
    /// shapes as it grows (the line moves to the grown text, not shaped
    /// again), and a box added at its end leaves the lines before it too.
    #[test]
    fn a_stream_with_boxes_keeps_its_earlier_lines() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let first_line = |cache: &TextCache, rich: &RichText| {
            let entry = cache.entries.get(&Key::of(rich, false).hash()).unwrap();
            let line = &entry.lines.as_ref().unwrap()[0];
            line.shape_opt().unwrap().spans[0].words.as_ptr() as usize
        };
        let start = boxed(&[
            ("Ask ", None),
            ("", Some((40., 20., 16.))),
            (" about this.\nIt grows", None),
        ]);
        cache.layout(&mut fonts, &start, Some(300.));
        let kept = first_line(&cache, &start);
        let grown = boxed(&[
            ("Ask ", None),
            ("", Some((40., 20., 16.))),
            (" about this.\nIt grows as it streams", None),
        ]);
        cache.layout(&mut fonts, &grown, Some(300.));
        assert_eq!(
            first_line(&cache, &grown),
            kept,
            "its first line moved over"
        );
        let more = boxed(&[
            ("Ask ", None),
            ("", Some((40., 20., 16.))),
            (" about this.\nIt grows as it streams ", None),
            ("", Some((30., 20., 16.))),
        ]);
        cache.layout(&mut fonts, &more, Some(300.));
        assert_eq!(first_line(&cache, &more), kept, "a box after it leaves it");
        assert_eq!(
            cache.measure(&mut fonts, &more, Some(300.)),
            ShapedText::with_runs(&mut fonts, &more, Some(300.)).size()
        );
    }

    /// A text of no words sits at its chunk's start: one made at a chunk's
    /// end was left past it when the text before it went, and measured out
    /// of bounds.
    #[test]
    fn a_text_of_no_words_measures_after_the_text_before_it_goes() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = TextCache::default();
        let before: zgx::TextStr = "a\n".into();
        let empty: zgx::TextStr = "\n".into();
        cache.measure_plain(&mut fonts, &before, 14., &font, None);
        let size = cache.measure_plain(&mut fonts, &empty, 14., &font, None);
        let entry = cache.remove(Key::plain_hash(&before, 14., &font));
        cache.retire(entry);
        // At another width: measured from its compact, not a size kept.
        let wrapped = cache.measure_plain(&mut fonts, &empty, 14., &font, Some(200.));
        assert_eq!(wrapped, size);
        let fresh = ShapedText::with_font(&mut fonts, empty.clone(), 14., Some(200.), &font);
        assert_eq!(wrapped, fresh.size());
    }

    /// Compact measurements go in chunks, and a chunk whose texts are all
    /// dropped is freed: after a burst of long texts goes, what is held is
    /// what the kept texts need, and every text measures as before.
    #[test]
    fn dropped_texts_give_back_their_chunks() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = TextCache::default();
        let held = |cache: &TextCache| -> usize {
            cache
                .slab
                .chunks
                .iter()
                .flatten()
                .map(|chunk| chunk.data.capacity() * size_of::<u32>())
                .sum()
        };
        let value = |i: usize| -> zgx::TextStr { format!("{i} ms").into() };
        let mut sizes = Vec::new();
        for i in 0..8 {
            sizes.push(cache.measure_plain(&mut fonts, &value(i), 14., &font, None));
        }
        for i in 0..40 {
            let long: zgx::TextStr =
                format!("{i} {}", "a few words of a long line ".repeat(40)).into();
            cache.layout_plain(&mut fonts, &long, 14., &font, Some(320.));
        }
        let grown = held(&cache);
        assert!(cache.slab.chunks.iter().flatten().count() > 2);
        // None drawn: past the budget for undrawn text, they are dropped.
        cache.trim([]);
        let live = cache.slab.chunks.iter().flatten().count();
        assert!(live <= 1, "{live} chunks left");
        assert!(
            held(&cache) <= grown / 4,
            "{} of {grown} bytes held",
            held(&cache)
        );
        for (i, size) in sizes.iter().enumerate() {
            assert_eq!(
                cache.measure_plain(&mut fonts, &value(i), 14., &font, None),
                *size
            );
        }
    }

    /// An interface's first layout measures every text; once most are gone,
    /// the table holding them gives back its room.
    #[test]
    fn the_table_shrinks_after_a_burst() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = TextCache::default();
        for i in 0..2000 {
            let text: zgx::TextStr = format!("row {i}").into();
            cache.layout_plain(&mut fonts, &text, 14., &font, None);
        }
        let burst = cache.entries.capacity();
        assert!(burst >= 2000);
        // None drawn: past the budget for undrawn text, they are dropped.
        cache.trim([]);
        assert!(cache.entries.len() < 1000, "{}", cache.entries.len());
        assert!(
            cache.entries.capacity() <= 2 * cache.entries.len() + 64,
            "room for {} after the burst's {burst}, holding {}",
            cache.entries.capacity(),
            cache.entries.len()
        );
    }

    /// Paragraphs laid out but not drawn (below a window's fold) keep what
    /// breaking their lines needs past a trim: measured at a new width, as
    /// a window is dragged, they are not shaped again, and measure as
    /// shaped text does. What they keep is bounded: past `UNDRAWN_MEASURED`
    /// the oldest go whole, and text on one line keeps nothing.
    #[test]
    fn undrawn_paragraphs_keep_their_breaks_past_a_trim() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = TextCache::default();
        let sentences = [
            "The build on the release branch is green again, so I tagged it.",
            "הפגישה נדחתה ליום חמישי אחר הצהריים, בשעה שלוש.",
            "Le rendez-vous est déplacé à jeudi, à quatorze heures.",
            "تم نقل الاجتماع إلى يوم الخميس بعد الظهر.",
        ];
        let paragraph = |i: usize| -> zgx::TextStr {
            let mut text = format!("{i}. ");
            for k in 0..12 {
                text.push_str(sentences[(i + k) % sentences.len()]);
                text.push(' ');
            }
            text.into()
        };
        let held =
            |cache: &TextCache, text: &str| cache.entries.values().any(|e| &*e.key.text == text);
        let label: zgx::TextStr = "a value on one line".into();
        let texts: Vec<zgx::TextStr> = (0..8).map(paragraph).collect();
        // The label first: the newest undrawn text within the budget stays
        // whole.
        for text in [&label].into_iter().chain(&texts) {
            cache.measure_plain_reach(&mut fonts, text, 15., &font, Some(480.));
        }
        // None drawn: past the budget for undrawn text, the paragraphs keep
        // their measurements alone, the label nothing.
        cache.trim([]);
        assert_eq!(cache.bytes().0, 0, "no shaped lines kept");
        assert!(!held(&cache, &label));
        let shaped = cache.shaped;
        for width in [470., 300., 1000., 41.] {
            for text in &texts {
                let size = ShapedText::with_font(&mut fonts, text.clone(), 15., Some(width), &font);
                assert_eq!(
                    cache
                        .measure_plain_reach(&mut fonts, text, 15., &font, Some(width))
                        .0,
                    size.size(),
                    "{text:?} at {width}"
                );
            }
        }
        assert_eq!(cache.shaped, shaped, "measured again without shaping");
        // Kept past the next trim too, with no lines to measure them from.
        cache.trim([]);
        assert!(texts.iter().all(|text| held(&cache, text)));
        // Bounded: the newest paragraphs' measurements stay, within the
        // budget; older ones go whole.
        for i in 8..120 {
            cache.measure_plain_reach(&mut fonts, &paragraph(i), 15., &font, Some(480.));
        }
        cache.trim([]);
        let kept: usize = cache.entries.values().map(Entry::compact_bytes).sum();
        let kept = kept + cache.slab.mixed_bytes;
        assert!(kept <= UNDRAWN_MEASURED, "{kept} bytes kept");
        assert!(held(&cache, &paragraph(119)));
        assert!(!held(&cache, &paragraph(8)));
    }

    #[test]
    fn plain_text_matches_shaped_text_with_font() {
        let mut fonts = FontSystem::new();
        let tall = FontStyle {
            line_height: LineHeight::px(27.),
            ..FontStyle::default()
        };
        let bold = FontStyle {
            weight: 700,
            ..FontStyle::default()
        };
        let texts = [
            "pid 1017",
            "12.5%",
            "a\n",
            "\n",
            "abc\ndef\n",
            "trailing\r\n",
            "tabs\tand  spaces   end ",
            "emoji 🙂 and 漢字 fall back to other fonts",
            "abc אבג xyz",
            "A longer description that wraps across several lines at narrow widths.",
        ];
        let mut cache = TextCache::default();
        for font in [FontStyle::default(), tall, bold] {
            for text in texts {
                let text: zgx::TextStr = text.into();
                for width in [None, Some(400.), Some(90.), Some(13.)] {
                    for size in [11., 14.] {
                        assert_eq!(
                            cache.measure_plain(&mut fonts, &text, size, &font, width),
                            ShapedText::with_font(&mut fonts, text.clone(), size, width, &font)
                                .size(),
                            "{text:?} at {width:?}, {size} px"
                        );
                    }
                }
            }
        }
        // Plain and rich text of the same content are prepared apart: only
        // plain text keeps the row after a final line break.
        let text: zgx::TextStr = "row\n".into();
        let rich = rich(&text, &[(text.len(), FontStyle::default(), 14.)]);
        let plain = cache.measure_plain(&mut fonts, &text, 14., &FontStyle::default(), None);
        assert_eq!(plain.1, 2. * cache.measure(&mut fonts, &rich, None).1);
    }

    /// Plain text laid out from its words is laid out as cosmic-text lays
    /// out its line: the same glyphs at the same places, in the same runs,
    /// at every width, in each alignment; and is measured the same, its
    /// min-content too. The paragraphs that qualify do take that path.
    #[test]
    fn plain_text_from_its_words_lays_out_as_its_line() {
        use zgx::text_layout::{LineHeight, TextAlign};
        let mut fonts = FontSystem::new();
        let styles = [
            FontStyle::default(),
            FontStyle {
                weight: 700,
                italic: true,
                ..FontStyle::default()
            },
            FontStyle {
                line_height: LineHeight::px(27.),
                align: TextAlign::Center,
                ..FontStyle::default()
            },
            FontStyle {
                align: TextAlign::Right,
                ..FontStyle::default()
            },
        ];
        let texts = [
            ("pid 1017", true),
            ("12.5%", true),
            ("Label 3: 1234 items", true),
            (
                "A longer description that wraps across several lines at narrow widths.",
                true,
            ),
            ("trailing spaces   ", true),
            ("  leading and  doubled  spaces", true),
            (
                "verylongwordwithoutanybreaksatallthatmustbreakbetweenglyphs",
                true,
            ),
            ("emoji 🙂 and 漢字 fall back to other fonts", true),
            ("naïve café résumé, e\u{301} combining", true),
            ("क्षत्रिय and देवनागरी", true),
            ("wrap/at/slashes and-hyphens 3.14×2", true),
            ("a -> b != c", false),
            ("tabs\tand spaces", false),
            ("abc אבג xyz", false),
            ("日本語のテキスト", false),
        ];
        let glyphs = |runs: LayoutRunIter<'_>| -> Vec<_> {
            runs.map(|run| {
                let glyphs: Vec<_> = run
                    .glyphs
                    .iter()
                    .map(|g| {
                        (
                            g.glyph_id,
                            g.font_id,
                            g.start..g.end,
                            g.x.to_bits(),
                            g.y.to_bits(),
                            g.w.to_bits(),
                            g.font_size.to_bits(),
                            g.line_height_opt.map(f32::to_bits),
                            g.x_offset.to_bits(),
                            g.y_offset.to_bits(),
                        )
                    })
                    .collect();
                let geometry = [run.line_y, run.line_top, run.line_height, run.line_w];
                (run.line_i, glyphs, geometry.map(f32::to_bits))
            })
            .collect()
        };
        let mut cache = TextCache::default();
        for font in &styles {
            for (text, qualifies) in texts {
                let text: zgx::TextStr = text.into();
                for size in [11., 14., 20.] {
                    let mut reference = crate::text::plain_buffer_unshaped(
                        &mut fonts,
                        &text,
                        size,
                        font,
                        Vec::new(),
                    );
                    for width in [
                        None,
                        Some(400.),
                        Some(120.),
                        Some(90.),
                        Some(37.),
                        Some(13.),
                        Some(5.),
                        Some(1.),
                    ] {
                        let wrap = crate::text::wrap_width(width);
                        let metrics = reference.metrics();
                        for line in &mut reference.lines {
                            line.reset_layout();
                            line.layout(
                                &mut fonts,
                                metrics.font_size,
                                wrap,
                                Wrap::WordOrGlyph,
                                Ellipsize::None,
                                None,
                                TAB_WIDTH,
                                Hinting::default(),
                            );
                        }
                        let expected = glyphs(LayoutRunIter::from_lines(
                            &reference.lines,
                            None,
                            metrics.line_height,
                            0.,
                            0,
                        ));
                        let laid = cache.layout_plain(&mut fonts, &text, size, font, width);
                        let key = laid.key();
                        assert_eq!(
                            glyphs(laid.runs(None)),
                            expected,
                            "{text:?} at {width:?}, {size} px, {font:?}"
                        );
                        assert_eq!(
                            cache.entries[&key].words.is_some(),
                            qualifies,
                            "{text:?} takes the word path: {qualifies}"
                        );
                        assert_eq!(
                            cache.measure_plain(&mut fonts, &text, size, font, width),
                            ShapedText::with_font(&mut fonts, text.clone(), size, width, font)
                                .size(),
                            "{text:?} measured at {width:?}, {size} px"
                        );
                    }
                    // (A hinted line's min-content differs from its copy's
                    // by its language hint: not this path's.)
                    if !qualifies {
                        continue;
                    }
                    let lines: zgx::TextStr = zgx::text_layout::min_content_lines(&text).into();
                    let expected =
                        ShapedText::with_font(&mut fonts, lines, size, None, font).size();
                    assert_eq!(
                        cache.min_content_plain(&mut fonts, &text, size, font),
                        expected,
                        "{text:?}'s min-content, {size} px"
                    );
                }
            }
        }
    }

    /// Rich paragraphs of runs in several fonts and sizes, meeting at the
    /// spaces between words, are laid out from their words as cosmic-text
    /// lays out their line (glyphs, their metadata and colours, runs, size);
    /// runs meeting inside a word, or apart, take the line's path.
    #[test]
    fn rich_paragraphs_from_their_words_lay_out_as_their_line() {
        use zgx::text_layout::FontFamily;
        let mut fonts = FontSystem::new();
        let body = FontStyle::default();
        let bold = FontStyle {
            weight: 700,
            ..FontStyle::default()
        };
        let code = FontStyle {
            family: FontFamily::Monospace,
            ..FontStyle::default()
        };
        let text = "Prepared text is shaped once and wrapping is arithmetic over cached advances.";
        let at = |word: &str| text.find(word).unwrap();
        // Each case's runs (end, font, size), and whether it qualifies.
        type Case = (Vec<(usize, FontStyle, f32)>, bool);
        let cases: Vec<Case> = vec![
            (vec![(text.len(), body.clone(), 14.)], true),
            (
                vec![
                    (at("shaped"), body.clone(), 14.),
                    (at("once"), bold.clone(), 14.),
                    (at("arithmetic"), body.clone(), 14.),
                    (at("over"), code.clone(), 14.),
                    (text.len(), body.clone(), 14.),
                ],
                true,
            ),
            (
                vec![
                    (at("is"), body.clone(), 22.),
                    (at("wrapping"), bold.clone(), 14.),
                    (text.len(), body.clone(), 11.),
                ],
                true,
            ),
            // Runs meeting inside a word.
            (
                vec![
                    (at("shaped") + 3, body.clone(), 14.),
                    (text.len(), bold.clone(), 14.),
                ],
                false,
            ),
        ];
        let glyphs = |runs: LayoutRunIter<'_>| -> Vec<_> {
            runs.map(|run| {
                let glyphs: Vec<_> = run
                    .glyphs
                    .iter()
                    .map(|g| {
                        (
                            g.glyph_id,
                            g.font_id,
                            g.start..g.end,
                            [g.x, g.y, g.w, g.font_size, g.x_offset, g.y_offset].map(f32::to_bits),
                            g.line_height_opt.map(f32::to_bits),
                            g.metadata,
                            g.color_opt,
                        )
                    })
                    .collect();
                let geometry = [run.line_y, run.line_top, run.line_height, run.line_w];
                (glyphs, geometry.map(f32::to_bits))
            })
            .collect()
        };
        let mut cache = TextCache::default();
        for (runs, qualifies) in cases {
            let rich = rich(text, &runs);
            let mut reference =
                crate::text::rich_buffer_unshaped(&mut fonts, &rich, false, Vec::new());
            let metrics = reference.metrics();
            for width in [None, Some(400.), Some(160.), Some(90.), Some(30.), Some(4.)] {
                let wrap = crate::text::wrap_width(width);
                for line in &mut reference.lines {
                    line.reset_layout();
                    line.layout(
                        &mut fonts,
                        metrics.font_size,
                        wrap,
                        Wrap::WordOrGlyph,
                        Ellipsize::None,
                        None,
                        TAB_WIDTH,
                        Hinting::default(),
                    );
                }
                let expected = glyphs(LayoutRunIter::from_lines(
                    &reference.lines,
                    None,
                    metrics.line_height,
                    0.,
                    0,
                ));
                let laid = cache.layout(&mut fonts, &rich, width);
                let key = laid.key();
                assert_eq!(glyphs(laid.runs(None)), expected, "{runs:?} at {width:?}");
                assert_eq!(cache.entries[&key].words.is_some(), qualifies, "{runs:?}");
                assert_eq!(
                    cache.measure(&mut fonts, &rich, width),
                    ShapedText::with_runs(&mut fonts, &rich, width).size(),
                    "{runs:?} measured at {width:?}"
                );
            }
            let measured =
                TextCache::default().measure(&mut fonts, &rich.min_content_lines(), None);
            assert_eq!(
                cache.min_content(&mut fonts, &rich),
                measured,
                "{runs:?}'s min-content"
            );
        }
    }

    /// Words no prepared text holds go at a sweep; those one holds stay.
    #[test]
    fn words_no_text_holds_go_at_a_sweep() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = words::WordCache::default();
        let mut spare = Vec::new();
        let mut words = |cache: &mut words::WordCache, text: &str| {
            let runs = [words::Run {
                end: text.len(),
                font: &font,
                size: 14.,
                span: None,
            }];
            cache
                .words(&mut fonts, text, &runs, &font, 14., &mut spare, None)
                .map(|(words, _)| words)
                .unwrap()
        };
        let held = words(&mut cache, "kept words");
        drop(words(&mut cache, "gone soon"));
        // kept, words, gone, soon and the blank between each.
        assert_eq!(cache.len(), 5);
        cache.sweep();
        assert_eq!(cache.len(), 3, "kept, words and the blank");
        drop(held);
        cache.sweep();
        assert_eq!(cache.len(), 0);
    }

    /// A word is shaped once and kept once: in the word cache, not in
    /// cosmic-text's run cache too, as a line shaped through it shapes it.
    #[test]
    fn words_are_kept_once_past_the_run_cache() {
        let mut fonts = FontSystem::new();
        let mut cache = TextCache::default();
        let font = FontStyle::default();
        let text: zgx::TextStr = "Shaped once, kept once: every word here".into();
        let measured = cache.measure_plain(&mut fonts, &text, 14., &font, Some(120.));
        assert_eq!(fonts.shape_run_cache.len(), 0);
        let shaped = ShapedText::with_font(&mut fonts, text.clone(), 14., Some(120.), &font);
        let runs = fonts.shape_run_cache.len();
        assert!(runs > 5);
        assert_eq!(measured, shaped.size());
        // What a buffer shaped is found there, not shaped again: each word
        // looked up stays past a sweep that drops those not, and none is
        // added.
        for found in [true, false] {
            let mut fonts = FontSystem::new();
            ShapedText::with_font(&mut fonts, text.clone(), 14., Some(120.), &font);
            fonts.shape_run_cache.sweep(1);
            if found {
                let mut cache = TextCache::default();
                let again = cache.measure_plain(&mut fonts, &text, 14., &font, Some(120.));
                assert_eq!(again, measured);
                assert_eq!(fonts.shape_run_cache.len(), runs);
            }
            fonts.shape_run_cache.sweep(1);
            let kept = fonts.shape_run_cache.len();
            assert_eq!(kept, if found { runs } else { 0 }, "looked up: {found}");
        }
    }

    /// Past its budget the word cache drops the words no text holds, not
    /// all: a held word stays shared, and what it keeps stays bounded.
    #[test]
    fn words_past_the_budget_keep_those_held() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = words::WordCache::default();
        let mut spare = Vec::new();
        let mut words = |cache: &mut words::WordCache, text: &str| {
            let runs = [words::Run {
                end: text.len(),
                font: &font,
                size: 14.,
                span: None,
            }];
            cache
                .words(&mut fonts, text, &runs, &font, 14., &mut spare, None)
                .map(|(words, _)| words)
                .unwrap()
        };
        let held = words(&mut cache, "kept words");
        // Long words, each new: a few hundred fill its budget.
        let mut seed = 1_u64;
        let mut most = 0;
        for _ in 0..1200 {
            let word: String = (0..60)
                .map(|_| {
                    seed = seed
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    (b'a' + (seed >> 33) as u8 % 26) as char
                })
                .collect();
            drop(words(&mut cache, &word));
            most = most.max(cache.len());
        }
        assert!(most < 1200, "it dropped words: at most {most}");
        let again = words(&mut cache, "kept words");
        for ((_, was), (_, is)) in held.words.iter().zip(&again.words) {
            assert!(std::sync::Arc::ptr_eq(was, is), "a held word stays shared");
        }
    }

    /// A text's words laid out take room for the lines they make, no more:
    /// a line's text one (a first push would make room for four), however
    /// long it stays laid out.
    #[test]
    fn laid_out_words_take_room_for_their_lines_alone() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = words::WordCache::default();
        let mut spare = Vec::new();
        let text = "a few words on a line of their own";
        let runs = [words::Run {
            end: text.len(),
            font: &font,
            size: 14.,
            span: None,
        }];
        let (mut laid, _) = cache
            .words(&mut fonts, text, &runs, &font, 14., &mut spare, None)
            .unwrap();
        laid.lay_out(None);
        assert_eq!((laid.lines.len(), laid.lines.capacity()), (1, 1));
        // Wrapped narrow, a line a word or two: as many as it makes.
        laid.lay_out(Some(60.));
        assert!(laid.lines.len() > 2, "{} lines", laid.lines.len());
        assert_eq!(laid.lines.capacity(), laid.lines.len());
    }
    /// A line's min-content measured from its copy (`min_content_copy`) is
    /// what its words give (`min_content_plain`), its kana's Han too: the
    /// copy's word of kanji alone takes the line's language.
    #[test]
    fn a_kana_lines_min_content_copy_takes_its_language() {
        let mut fonts = FontSystem::new();
        let font = FontStyle::default();
        let mut cache = TextCache::default();
        for text in [
            "日本語のテキスト",
            "漢字とかな 混じりの 文",
            "plain words only",
        ] {
            let text: zgx::TextStr = text.into();
            for size in [11., 16.] {
                let fast = cache.min_content_plain(&mut fonts, &text, size, &font);
                let copy = cache.min_content_copy(&mut fonts, &text, size, &font);
                assert_eq!(fast, copy, "{text:?} at {size}");
            }
        }
    }

    /// Whether a line may be laid out from its words, read eight bytes at a
    /// time (`plain_line`), is what a byte at a time says: each kind of
    /// byte that disqualifies, or not, at every place in a line.
    #[test]
    fn a_line_read_eight_bytes_at_a_time_is_judged_as_one_at_a_time() {
        let reference = |line: &str| {
            !line.is_empty()
                && !line.contains(['\t', '\n', '\r', '\u{1C}', '\u{1D}', '\u{1E}', '\u{AD}'])
                && cosmic_text::plain_words(line, |_, _| {})
                    == cosmic_text::line_words(line, |_, _| {})
        };
        for inserted in [
            "\t", "\n", "\r", "\u{1E}", "\u{AD}", "é", "漢", "א", " ", "x",
        ] {
            for at in 0..=40 {
                let mut line = "abcdefghij".repeat(4);
                line.insert_str(at, inserted);
                let plain = cosmic_text::plain_line(&line);
                assert_eq!(plain, reference(&line) && plain, "{inserted:?} at {at}");
                let expected = !matches!(inserted, "\t" | "\n" | "\r" | "\u{1E}" | "\u{AD}" | "א");
                assert_eq!(plain, expected, "{inserted:?} at {at}");
            }
        }
        assert!(!cosmic_text::plain_line(""));
    }

    /// A stream's paragraph in `font` laid out by `cache` after each of
    /// `chunks` appends to `start` from `more` (in turn its `sizes` in bytes,
    /// to a character's end: splitting words), at `width`: each chunk's
    /// work (`words::Work`), its runs checked against the same text laid
    /// out and measured afresh.
    fn stream_work(
        fonts: &mut FontSystem,
        font: &FontStyle,
        (start, more): (&str, &str),
        chunks: usize,
        sizes: &[usize],
        width: Option<f32>,
        skips: bool,
    ) -> Vec<words::Work> {
        let glyphs = |runs: LayoutRunIter<'_>| -> Vec<_> {
            runs.map(|run| {
                let glyphs: Vec<_> = run
                    .glyphs
                    .iter()
                    .map(|g| {
                        let at = [g.x, g.y, g.w, g.font_size].map(f32::to_bits);
                        (g.glyph_id, g.start..g.end, at, g.level.is_rtl())
                    })
                    .collect();
                let geometry = [run.line_y, run.line_top, run.line_height, run.line_w];
                (run.line_i, run.rtl, glyphs, geometry.map(f32::to_bits))
            })
            .collect()
        };
        // As a rich text node and a plain one are, each in a cache of its
        // own (a paragraph supersedes the recent texts it extends, of either
        // kind): measured (the plain one with its reach), then laid out.
        let lay = |caches: &mut [TextCache; 2], fonts: &mut FontSystem, text: &str, draw: bool| {
            let [rich_cache, plain_cache] = caches;
            let rich = rich(text, &[(text.len(), font.clone(), 14.)]);
            // Measured at its width and with none (a layout asks a text at
            // more than one), and laid out only where `draw`: a chunk not
            // drawn leaves its lines to the next.
            let sizes = [width, None].map(|width| rich_cache.measure(fonts, &rich, width));
            let rich_laid = draw.then(|| glyphs(rich_cache.layout(fonts, &rich, width).runs(None)));
            let plain: zgx::TextStr = text.into();
            let reaches = [width, None]
                .map(|width| plain_cache.measure_plain_reach(fonts, &plain, 14., font, width));
            let plain_laid = draw.then(|| {
                glyphs(
                    plain_cache
                        .layout_plain(fonts, &plain, 14., font, width)
                        .runs(None),
                )
            });
            (sizes, rich_laid, reaches, plain_laid)
        };
        let mut caches = [TextCache::default(), TextCache::default()];
        let mut text = start.to_string();
        lay(&mut caches, fonts, &text, true);
        let mut at = 0;
        (0..chunks)
            .map(|chunk| {
                let mut end = (at + sizes[chunk % sizes.len()]).min(more.len());
                while !more.is_char_boundary(end) {
                    end += 1;
                }
                text.push_str(&more[at..end]);
                at = if end == more.len() { 0 } else { end };
                words::WORK.with(|work| work.set(words::Work::default()));
                // One chunk in three not drawn (`skips`), its lines left.
                let draw = !skips || chunk % 3 != 1;
                let laid = lay(&mut caches, fonts, &text, draw);
                let work = words::WORK.with(|work| work.get());
                let fresh = lay(
                    &mut [TextCache::default(), TextCache::default()],
                    fonts,
                    &text,
                    draw,
                );
                assert_eq!(laid, fresh, "{text:?} at {width:?}, {:?}", font.align);
                work
            })
            .collect()
    }

    /// A streamed paragraph's chunk lays out what it can change, not the
    /// whole paragraph (`words::Words::lay_out`): its lines broken, glyphs
    /// placed and words carried over cost the same at 10, 100 and 1,000
    /// lines, and what it lays out is the paragraph laid out afresh.
    /// Measuring it too: it packs no compact (`prepared_words`), and is
    /// measured from the lines its new words change (`Words::measure`).
    #[test]
    fn a_streamed_chunk_lays_out_the_same_however_long_its_paragraph() {
        const STILL_GROWING: [&str; 0] = [];
        let mut fonts = FontSystem::new();
        let words = "The reply arrives a few words at a time, each chunk an append. ";
        let mut table = Vec::new();
        for lines in [10, 100, 1000] {
            // About 45 characters a line at 320.
            let start = words.repeat(lines * 45 / words.len() + 1);
            let font = FontStyle::default();
            let work = stream_work(
                &mut fonts,
                &font,
                (&start, words),
                12,
                &[24],
                Some(320.),
                false,
            );
            // The mean of the chunks after the first two.
            let n = (work.len() - 2) as f64;
            let mean =
                |f: fn(&words::Work) -> usize| work[2..].iter().map(f).sum::<usize>() as f64 / n;
            table.push((
                lines,
                [
                    mean(|w| w.lines),
                    mean(|w| w.placed),
                    mean(|w| w.copied),
                    mean(|w| w.compact),
                    mean(|w| w.measured),
                ],
            ));
        }
        eprintln!("lines: [break, placed, copied, compact, measured] a chunk");
        for row in &table {
            eprintln!("  {row:?}");
        }
        let names = ["break", "placed", "copied", "compact", "measured"];
        for (i, name) in names.iter().enumerate() {
            let (short, long) = (table[0].1[i], table[2].1[i]);
            let grows = long > 1.25 * short + 64.;
            assert_eq!(
                grows,
                STILL_GROWING.contains(name),
                "{name}: {short} a chunk at 10 lines, {long} at 1,000 (STILL_GROWING: {STILL_GROWING:?})"
            );
        }
    }

    /// A paragraph laid out from the lines of what it grew from is the
    /// paragraph laid out afresh, chunk by chunk, wherever a chunk ends (in
    /// a word, in spaces, after punctuation, a byte or thirty at a time):
    /// words, doubled spaces and a word broken between its glyphs, Chinese
    /// and Japanese, and right-to-left runs among left-to-right ones; with
    /// no wrap width, wide and narrow, aligned at the start, centred and at
    /// the right.
    #[test]
    fn a_streamed_paragraph_laid_out_from_its_lines_is_laid_out_afresh() {
        use zgx::text_layout::TextAlign;
        let mut fonts = FontSystem::new();
        let texts = [
            "Tokens stream into one paragraph, which grows (every frame)  and \"quoted\" 3.14x ok.  ",
            "short words then averyveryverylongwordthatmustbreakbetweenitsglyphs and more ",
            "流式传输的回复一次到达几个字，每一块都是追加。中文 English 混排，",
            "ストリーミングの返信は数語ずつ届きます。それぞれの塊は追加です。",
            "Hello שלום עולם world مرحبا بالعالم 123 and on ",
        ];
        let mut grown = 0;
        for text in texts {
            for align in [TextAlign::Start, TextAlign::Center, TextAlign::Right] {
                let font = FontStyle {
                    align,
                    ..FontStyle::default()
                };
                for width in [None, Some(320.), Some(60.), Some(25.)] {
                    let start = text.repeat(3);
                    let work = stream_work(
                        &mut fonts,
                        &font,
                        (&start, text),
                        30,
                        &[24, 7, 13, 1, 30],
                        width,
                        true,
                    );
                    grown += work.iter().map(|w| w.resumed).sum::<usize>();
                }
            }
        }
        assert!(grown > 0, "some chunks laid out from what they grew from");
    }

    /// A streamed paragraph whose words set different line heights (runs of
    /// 14 and 20 points in turn) measures, chunk by chunk, as afresh: each
    /// line as tall as its tallest word, wrapped, broken between glyphs, or
    /// on one line with no wrap width.
    #[test]
    fn a_streamed_paragraph_of_mixed_sizes_measures_as_afresh() {
        let mut fonts = FontSystem::new();
        let piece = "tall short averyveryverylongword then more words ";
        let mut cache = TextCache::default();
        let mut text = String::new();
        let mut grown = 0;
        for chunk in 0..40 {
            // Appended a few bytes at a time, splitting words.
            let at = (chunk * 9) % piece.len();
            text.push_str(&piece[at..(at + 9).min(piece.len())]);
            // A run a word (with its space), sized 14 and 20 in turn.
            let mut runs = Vec::new();
            let mut start = 0;
            for (n, (end, _)) in text.match_indices(' ').enumerate() {
                let size = if n % 2 == 0 { 14. } else { 20. };
                runs.push((end + 1, FontStyle::default(), size));
                start = end + 1;
            }
            if start < text.len() {
                let size = if runs.len() % 2 == 0 { 14. } else { 20. };
                runs.push((text.len(), FontStyle::default(), size));
            }
            let rich = rich(&text, &runs);
            words::WORK.with(|work| work.set(words::Work::default()));
            for width in [Some(90.), Some(40.), None] {
                let mut fresh = TextCache::default();
                assert_eq!(
                    cache.measure(&mut fonts, &rich, width),
                    fresh.measure(&mut fonts, &rich, width),
                    "{text:?} at {width:?}"
                );
            }
            grown += usize::from(words::WORK.with(|work| work.get()).measured > 0);
        }
        assert!(cache.taken > 0, "grown from its words");
        assert!(grown > 0);
    }

    /// Each "a"'s x in `text`, a line of `family` (ZgxKernSpace or
    /// ZgxKernBreak, the only face loaded) at 10 px, laid out from its words
    /// and by cosmic-text's lines.
    fn kerned_xs(family: &str, text: &str) -> (Vec<f32>, Vec<f32>) {
        let mut fonts = FontSystem::new();
        fonts.db_mut().load_font_data(match family {
            "ZgxKernSpace" => include_bytes!("../tests/fonts/ZgxKernSpace.ttf").to_vec(),
            _ => include_bytes!("../tests/fonts/ZgxKernBreak.ttf").to_vec(),
        });
        let font = FontStyle {
            family: family.into(),
            ..FontStyle::default()
        };
        let size = 10.;
        let xs = |glyphs: &mut dyn Iterator<Item = (f32, usize)>| -> Vec<f32> {
            glyphs
                .filter(|&(_, start)| text[start..].starts_with('a'))
                .map(|(x, _)| x)
                .collect()
        };
        let runs = [words::Run {
            end: text.len(),
            font: &font,
            size,
            span: None,
        }];
        let (mut laid, _) = words::WordCache::default()
            .words(&mut fonts, text, &runs, &font, size, &mut Vec::new(), None)
            .expect("a paragraph laid out from its words");
        laid.lay_out(None);
        let from_words = xs(&mut laid.lines[0].glyphs.iter().map(|g| (g.x, g.start)));
        let mut buffer = cosmic_text::Buffer::new(&mut fonts, cosmic_text::Metrics::new(size, 14.));
        buffer.set_text(
            text,
            &crate::text::attrs(&font, size),
            cosmic_text::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut fonts, false);
        let run = buffer.layout_runs().next().expect("a line");
        let from_lines = xs(&mut run.glyphs.iter().map(|g| (g.x, g.start)));
        (from_words, from_lines)
    }

    /// A face kerning a comma into the space after it (SF's ", ") has the
    /// pair kerned in a paragraph laid out from its words and in one laid
    /// out by cosmic-text's lines, as Blink shapes its runs whole: each word
    /// after ", " 200 units nearer, the words before none.
    #[test]
    fn a_face_kerning_into_a_space_kerns_its_words_into_theirs() {
        // Each "a"'s x: a 10, a comma 3 kerned 2 closer to a space 5.
        let expected = vec![0., 16., 31., 47.];
        let (from_words, from_lines) = kerned_xs("ZgxKernSpace", "a, a a, a");
        assert_eq!(from_words, expected, "laid out from its words");
        assert_eq!(from_lines, expected, "laid out by cosmic-text's lines");
    }

    /// A face kerning its hyphen into the letter after it (DejaVu Sans's
    /// "-B") has the pair kerned across the break after the hyphen, in a
    /// paragraph laid out from its words and by cosmic-text's lines, as
    /// Blink shapes the words between spaces whole: each "a" after a "-"
    /// 150 units nearer.
    #[test]
    fn a_hyphen_kerns_into_the_word_after_it() {
        // Each "a"'s x: a 10, a hyphen 4 kerned 1.5 closer to an "a", a
        // space 5.
        let expected = vec![0., 12.5, 27.5, 40.];
        // In a face kerning into a space too, and in one kerning into none,
        // whose words are looked at only where a break ends one; an en dash
        // (three bytes) as a hyphen.
        for family in ["ZgxKernSpace", "ZgxKernBreak"] {
            for text in ["a-a a-a", "a\u{2013}a a\u{2013}a", "a\u{2013}a a-a"] {
                let (from_words, from_lines) = kerned_xs(family, text);
                assert_eq!(
                    from_words, expected,
                    "{family} {text:?} laid out from its words"
                );
                assert_eq!(
                    from_lines, expected,
                    "{family} {text:?} laid out by cosmic-text's lines"
                );
            }
            // A run of hyphens breaks after its last, which kerns: 10 + 4
            // + 4 less 1.5.
            let (from_words, from_lines) = kerned_xs(family, "a--a");
            assert_eq!(from_words, [0., 16.5], "{family} laid out from its words");
            assert_eq!(
                from_lines,
                [0., 16.5],
                "{family} laid out by cosmic-text's lines"
            );
        }
    }

    /// A word shaped alone ending in a break its face kerns into nothing
    /// (ZgxKernComma's hyphen and en dash) leaves texts' words unlooked at
    /// for one (`FontSystem::broken`): only a break its face kerns
    /// (ZgxKernBreak's) has them shaped again with the word after it.
    #[test]
    fn only_a_break_its_face_kerns_has_words_looked_at_for_one() {
        let faces: [(&str, &[u8], bool); 2] = [
            (
                "ZgxKernComma",
                include_bytes!("../tests/fonts/ZgxKernComma.ttf"),
                false,
            ),
            (
                "ZgxKernBreak",
                include_bytes!("../tests/fonts/ZgxKernBreak.ttf"),
                true,
            ),
        ];
        for (family, face, kerned) in faces {
            let mut fonts = FontSystem::new();
            fonts.db_mut().load_font_data(face.to_vec());
            let font = FontStyle {
                family: family.into(),
                ..FontStyle::default()
            };
            let text = "a-a a\u{2013}a";
            let runs = [words::Run {
                end: text.len(),
                font: &font,
                size: 10.,
                span: None,
            }];
            words::WordCache::default()
                .words(&mut fonts, text, &runs, &font, 10., &mut Vec::new(), None)
                .expect("a paragraph laid out from its words");
            assert_eq!(fonts.broken(), kerned, "{family}");
        }
    }
}
