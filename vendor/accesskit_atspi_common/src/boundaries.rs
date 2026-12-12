// zgx patch: AT-SPI's older text calls (`GetTextAtOffset`,
// `GetTextBeforeOffset`, `GetTextAfterOffset`) and its sentences, as GTK
// answers them: a port of GTK 3's `gtkpango.c` (`_gtk_pango_get_text_at`,
// `_before`, `_after` and the moves they make), over Unicode's word and
// sentence boundaries (UAX #29) where GTK reads Pango's. Offsets are
// characters (Unicode scalar values), as AT-SPI's are.

use unicode_segmentation::UnicodeSegmentation;

/// AT-SPI's `TextBoundaryType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Char,
    WordStart,
    WordEnd,
    SentenceStart,
    SentenceEnd,
    LineStart,
    LineEnd,
}

impl Boundary {
    pub fn from_atspi(value: u32) -> Option<Self> {
        Some(match value {
            0 => Self::Char,
            1 => Self::WordStart,
            2 => Self::WordEnd,
            3 => Self::SentenceStart,
            4 => Self::SentenceEnd,
            5 => Self::LineStart,
            6 => Self::LineEnd,
            _ => return None,
        })
    }
}

/// Which of the three calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    At,
    After,
}

/// What Pango's log attributes say at each of a text's `n + 1` positions.
struct Attrs {
    cursor: Vec<bool>,
    word_start: Vec<bool>,
    word_end: Vec<bool>,
    sentence_start: Vec<bool>,
    sentence_end: Vec<bool>,
}

impl Attrs {
    fn new(text: &str) -> Self {
        let chars = text.chars().count();
        // A byte offset's character offset (each a char boundary).
        let mut at = vec![0; text.len() + 1];
        for (index, (byte, _)) in text.char_indices().enumerate() {
            at[byte] = index;
        }
        at[text.len()] = chars;
        let mut attrs = Self {
            cursor: vec![false; chars + 1],
            word_start: vec![false; chars + 1],
            word_end: vec![false; chars + 1],
            sentence_start: vec![false; chars + 1],
            sentence_end: vec![false; chars + 1],
        };
        for (byte, _) in text.grapheme_indices(true) {
            attrs.cursor[at[byte]] = true;
        }
        attrs.cursor[chars] = true;
        for (byte, word) in text.split_word_bound_indices() {
            if word.chars().any(char::is_alphanumeric) {
                attrs.word_start[at[byte]] = true;
                attrs.word_end[at[byte + word.len()]] = true;
            }
        }
        for (byte, sentence) in text.split_sentence_bound_indices() {
            let kept = sentence.trim_end();
            if kept.is_empty() {
                continue;
            }
            let lead = kept.len() - kept.trim_start().len();
            attrs.sentence_start[at[byte + lead]] = true;
            attrs.sentence_end[at[byte + kept.len()]] = true;
        }
        attrs
    }

    fn last(&self) -> usize {
        self.cursor.len() - 1
    }

    fn move_chars(&self, mut offset: usize, count: i32) -> usize {
        self.step(&mut offset, count, &self.cursor, &self.cursor);
        offset
    }

    fn move_words(&self, mut offset: usize, count: i32) -> usize {
        self.step(&mut offset, count, &self.word_end, &self.word_start);
        offset
    }

    fn move_sentences(&self, mut offset: usize, count: i32) -> usize {
        self.step(&mut offset, count, &self.sentence_end, &self.sentence_start);
        offset
    }

    /// Pango's moves: forward to the next position `forward` marks, back
    /// to the previous one `backward` marks, `count` times.
    fn step(&self, offset: &mut usize, mut count: i32, forward: &[bool], backward: &[bool]) {
        let last = self.last();
        while count > 0 && *offset < last {
            *offset += 1;
            while *offset < last && !forward[*offset] {
                *offset += 1;
            }
            count -= 1;
        }
        while count < 0 && *offset > 0 {
            *offset -= 1;
            while *offset > 0 && !backward[*offset] {
                *offset -= 1;
            }
            count += 1;
        }
    }

    fn inside(start: &[bool], end: &[bool], offset: usize) -> bool {
        (0..=offset)
            .rev()
            .find(|&at| start[at] || end[at])
            .is_some_and(|at| start[at])
    }

    fn inside_word(&self, offset: usize) -> bool {
        Self::inside(&self.word_start, &self.word_end, offset)
    }

    fn inside_sentence(&self, offset: usize) -> bool {
        Self::inside(&self.sentence_start, &self.sentence_end, offset)
    }
}

/// The text's lines: each one's start and its end before any line or
/// paragraph separator, as Pango's lines have them.
pub fn lines_of(text: &str, starts: &[usize]) -> Vec<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::with_capacity(starts.len());
    for (index, &start) in starts.iter().enumerate() {
        let next = starts.get(index + 1).copied().unwrap_or(chars.len());
        let mut end = next.max(start);
        while end > start && matches!(chars[end - 1], '\n' | '\r' | '\u{2028}' | '\u{2029}') {
            end -= 1;
        }
        lines.push((start, end));
    }
    if lines.is_empty() {
        lines.push((0, 0));
    }
    lines
}

/// The text `side` of `offset` by `boundary`: its start and end offsets.
/// `lines` as [`lines_of`] gives them.
pub fn text_around(
    text: &str,
    lines: &[(usize, usize)],
    offset: usize,
    boundary: Boundary,
    side: Side,
) -> (usize, usize) {
    if text.is_empty() {
        return (0, 0);
    }
    if matches!(boundary, Boundary::LineStart | Boundary::LineEnd) {
        return line_around(lines, offset, boundary, side);
    }
    let attrs = Attrs::new(text);
    let last = attrs.last();
    let (mut start, mut end) = (offset.min(last), offset.min(last));
    match (side, boundary) {
        (Side::At, Boundary::Char) => end = attrs.move_chars(end, 1),
        (Side::At, Boundary::WordStart) => {
            if !attrs.word_start[start] {
                start = attrs.move_words(start, -1);
            }
            if attrs.inside_word(end) {
                end = attrs.move_words(end, 1);
            }
            while !attrs.word_start[end] && end < last {
                end = attrs.move_chars(end, 1);
            }
        }
        (Side::At, Boundary::WordEnd) => {
            if attrs.inside_word(start) && !attrs.word_start[start] {
                start = attrs.move_words(start, -1);
            }
            while !attrs.word_end[start] && start > 0 {
                start = attrs.move_chars(start, -1);
            }
            end = attrs.move_words(end, 1);
        }
        (Side::At, Boundary::SentenceStart) => {
            if !attrs.sentence_start[start] {
                start = attrs.move_sentences(start, -1);
            }
            if attrs.inside_sentence(end) {
                end = attrs.move_sentences(end, 1);
            }
            while !attrs.sentence_start[end] && end < last {
                end = attrs.move_chars(end, 1);
            }
        }
        (Side::At, Boundary::SentenceEnd) => {
            if attrs.inside_sentence(start) && !attrs.sentence_start[start] {
                start = attrs.move_sentences(start, -1);
            }
            while !attrs.sentence_end[start] && start > 0 {
                start = attrs.move_chars(start, -1);
            }
            end = attrs.move_sentences(end, 1);
        }
        (Side::Before, Boundary::Char) => start = attrs.move_chars(start, -1),
        (Side::Before, Boundary::WordStart) => {
            if !attrs.word_start[start] {
                start = attrs.move_words(start, -1);
            }
            end = start;
            start = attrs.move_words(start, -1);
        }
        (Side::Before, Boundary::WordEnd) => {
            if attrs.inside_word(start) && !attrs.word_start[start] {
                start = attrs.move_words(start, -1);
            }
            while !attrs.word_end[start] && start > 0 {
                start = attrs.move_chars(start, -1);
            }
            end = start;
            start = attrs.move_words(start, -1);
            while !attrs.word_end[start] && start > 0 {
                start = attrs.move_chars(start, -1);
            }
        }
        (Side::Before, Boundary::SentenceStart) => {
            if !attrs.sentence_start[start] {
                start = attrs.move_sentences(start, -1);
            }
            end = start;
            start = attrs.move_sentences(start, -1);
        }
        (Side::Before, Boundary::SentenceEnd) => {
            if attrs.inside_sentence(start) && !attrs.sentence_start[start] {
                start = attrs.move_sentences(start, -1);
            }
            while !attrs.sentence_end[start] && start > 0 {
                start = attrs.move_chars(start, -1);
            }
            end = start;
            start = attrs.move_sentences(start, -1);
            while !attrs.sentence_end[start] && start > 0 {
                start = attrs.move_chars(start, -1);
            }
        }
        (Side::After, Boundary::Char) => {
            start = attrs.move_chars(start, 1);
            end = attrs.move_chars(start, 1);
        }
        (Side::After, Boundary::WordStart) => {
            if attrs.inside_word(end) {
                end = attrs.move_words(end, 1);
            }
            while !attrs.word_start[end] && end < last {
                end = attrs.move_chars(end, 1);
            }
            start = end;
            if end < last {
                end = attrs.move_words(end, 1);
                while !attrs.word_start[end] && end < last {
                    end = attrs.move_chars(end, 1);
                }
            }
        }
        (Side::After, Boundary::WordEnd) => {
            end = attrs.move_words(end, 1);
            start = end;
            if end < last {
                end = attrs.move_words(end, 1);
            }
        }
        (Side::After, Boundary::SentenceStart) => {
            if attrs.inside_sentence(end) {
                end = attrs.move_sentences(end, 1);
            }
            while !attrs.sentence_start[end] && end < last {
                end = attrs.move_chars(end, 1);
            }
            start = end;
            if end < last {
                end = attrs.move_sentences(end, 1);
                while !attrs.sentence_start[end] && end < last {
                    end = attrs.move_chars(end, 1);
                }
            }
        }
        (Side::After, Boundary::SentenceEnd) => {
            end = attrs.move_sentences(end, 1);
            start = end;
            if end < last {
                end = attrs.move_sentences(end, 1);
            }
        }
        (_, Boundary::LineStart | Boundary::LineEnd) => unreachable!(),
    }
    (start, end)
}

/// GTK's `pango_layout_get_line_at`, `_before` and `_after`.
fn line_around(
    lines: &[(usize, usize)],
    offset: usize,
    boundary: Boundary,
    side: Side,
) -> (usize, usize) {
    let Some(index) = lines
        .iter()
        .position(|&(start, end)| offset >= start && offset <= end)
    else {
        let end = lines.last().map_or(0, |line| line.1);
        return (end, end);
    };
    let (start, end) = lines[index];
    let line_start = boundary == Boundary::LineStart;
    match side {
        Side::At if line_start => (start, lines.get(index + 1).map_or(end, |next| next.0)),
        Side::At => (
            index.checked_sub(1).map_or(start, |prev| lines[prev].1),
            end,
        ),
        Side::Before if index == 0 => (0, 0),
        Side::Before if line_start => (lines[index - 1].0, start),
        Side::Before => (
            index.checked_sub(2).map_or(0, |prev| lines[prev].1),
            lines[index - 1].1,
        ),
        Side::After => match lines.get(index + 1) {
            None => (end, end),
            Some(&next) if line_start => {
                (next.0, lines.get(index + 2).map_or(next.1, |after| after.0))
            }
            Some(&next) => (end, next.1),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Boundary::*, Side::*, *};

    include!("boundaries_gtk3.rs");

    const ENTRY: &str = "Hello world. Second sentence here.";
    const VIEW: &str =
        "First line of text.\nSecond line, which is a little longer than the first.\nThird.";

    fn check(text: &str, cases: &[(Side, Boundary, usize, &str, usize, usize)]) {
        let mut starts = vec![0];
        starts.extend(
            text.chars()
                .enumerate()
                .filter(|&(_, c)| c == '\n')
                .map(|(index, _)| index + 1),
        );
        let lines = lines_of(text, &starts);
        let mut wrong = Vec::new();
        for &(side, boundary, offset, want, start, end) in cases {
            let got = text_around(text, &lines, offset, boundary, side);
            let said: String = text.chars().skip(got.0).take(got.1 - got.0).collect();
            if (said.as_str(), got.0, got.1) != (want, start, end) {
                wrong.push(format!(
                    "{side:?} {boundary:?} {offset}: {said:?} {got:?}, GTK {want:?} ({start}, {end})"
                ));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {}:\n{}",
            wrong.len(),
            cases.len(),
            wrong.join("\n")
        );
    }

    #[test]
    fn a_line_of_two_sentences_is_cut_as_gtk_cuts_it() {
        check(ENTRY, ENTRY_CASES);
    }

    #[test]
    fn lines_of_a_text_area_are_cut_as_gtk_cuts_them() {
        check(VIEW, VIEW_CASES);
    }

    #[test]
    fn empty_text_has_nothing_around_it() {
        for side in [Before, At, After] {
            assert_eq!(text_around("", &[(0, 0)], 0, WordStart, side), (0, 0));
        }
    }
}
