// zgx: Blink's breaks between printable ASCII characters, folded into the
// tables `linebreaks` reads: same lookups, no test of its own a character.

/// zgx: whether Blink may break a line between `before` and `after`, both
/// printable ASCII, as its table of them says (`FillAscii`, read by
/// `LazyLineBreakIterator`'s fast path): after '-' and '?', and before an
/// opening bracket after punctuation, but never after '/', '.' or ':' as
/// in a URL, nor after a letter or digit. UAX #14 breaks more: after a
/// URL's '/', and after '!', '|' or '}' before a letter. Past ASCII Blink
/// asks ICU, UAX #14's rules.
pub const fn ascii_breaks(before: u8, after: u8) -> bool {
    if matches!(
        before,
        b'$' | b'\'' | b'(' | b'/' | b'0'..=b'9' | b'<' | b'@' | b'A'..=b'Z' | b'['
            | b'^'..=b'`' | b'a'..=b'z' | b'{' | 0x7F
    ) || matches!(
        after,
        b'!' | b')' | b',' | b'.' | b'/' | b':' | b';' | b'?' | b']' | b'}'
    ) {
        return false;
    }
    match before {
        b'-' => !matches!(after, b'$' | b'0'..=b'9'),
        b'?' => !matches!(after, b'"' | b'\''),
        _ => matches!(after, b'(' | b'<' | b'[' | b'{'),
    }
}

/// The printable ASCII characters around which Blink keeps a line whole
/// where UAX #14 breaks (`ascii_breaks`), in classes of the characters
/// alike on either side of such a pair: each a class of its own
/// (`BreakClass::AsciiExclamation` on), with its UAX class. The first
/// `BEFORE` come before such a pair's break, so are states of their own
/// too, after the pair table's; the rest only after it.
use BreakClass::{
    AsciiAlphabetic, AsciiCloseBrace, AsciiDollar, AsciiExclamation, AsciiHyphen,
    AsciiInfixSeparator, AsciiLessThan, AsciiNumeric, AsciiOpenPunctuation, AsciiPercent,
    AsciiPrefix, AsciiSolidus, AsciiVerticalLine,
};

const GROUPS: [(&[u8], BreakClass, BreakClass); 13] = [
    (b"!", AsciiExclamation, EX),
    (b"-", AsciiHyphen, HY),
    (b",.:;", AsciiInfixSeparator, IS),
    (b"/", AsciiSolidus, SY),
    (b"|", AsciiVerticalLine, BA),
    (b"}", AsciiCloseBrace, CL),
    (b"$", AsciiDollar, PR),
    (b"%", AsciiPercent, PO),
    (b"+\\", AsciiPrefix, PR),
    (
        b"#&*=>@ABCDEFGHIJKLMNOPQRSTUVWXYZ^_`abcdefghijklmnopqrstuvwxyz~",
        AsciiAlphabetic,
        AL,
    ),
    (b"0123456789", AsciiNumeric, NU),
    (b"([{", AsciiOpenPunctuation, OP),
    (b"<", AsciiLessThan, AL),
];
const BEFORE: usize = 9;
/// The first of the groups' classes, and the first of their states.
const FIRST_CLASS: usize = AsciiExclamation as usize;
const FIRST_STATE: usize = UAX_PAIR_TABLE.len();

const _: () = {
    let mut g = 0;
    while g < GROUPS.len() {
        assert!(GROUPS[g].1 as usize == FIRST_CLASS + g);
        g += 1;
    }
    // A state and its break bits share a byte.
    assert!(FIRST_STATE + BEFORE <= 0x40);
    assert!(FIRST_CLASS + GROUPS.len() <= 64);
};

/// Set, without `ALLOWED_BREAK_BIT`, where UAX #14 breaks and Blink keeps
/// the line whole: `linebreaks` reads it as a mandatory break that isn't
/// one, so none, and `pieces` as a glued one.
const GLUED_BIT: u8 = MANDATORY_BREAK_BIT;

impl BreakClass {
    /// zgx: the class UAX #14 gives this one's characters.
    pub const fn uax(self) -> BreakClass {
        let class = self as usize;
        if class >= FIRST_CLASS {
            GROUPS[class - FIRST_CLASS].2
        } else {
            self
        }
    }
}

/// UAX #14's classes, but the groups' characters' in theirs.
static BREAK_PROP_TRIE_DATA: [BreakClass; UAX_TRIE_DATA.len()] = {
    let mut data = UAX_TRIE_DATA;
    let mut g = 0;
    while g < GROUPS.len() {
        let mut i = 0;
        while i < GROUPS[g].0.len() {
            // Printable ASCII's data is its first two blocks, in order.
            let c = GROUPS[g].0[i] as usize;
            assert!(data[c] as u8 == GROUPS[g].2 as u8);
            data[c] = GROUPS[g].1;
            i += 1;
        }
        g += 1;
    }
    data
};

/// UAX #14's pair table, with a column for each group's class and a row for
/// each of the first `BEFORE`'s states: its UAX class's, but the state
/// after one of its characters its own, and glued (`GLUED_BIT`) where
/// Blink keeps a line whole between two groups' characters. 64 a row, so a
/// row is a shift away.
static PAIR_TABLE: [[u8; 64]; 64] = {
    let mut table = [[0; 64]; 64];
    let mut state = 0;
    while state < FIRST_STATE + BEFORE {
        let before = match state >= FIRST_STATE {
            true => Some(state - FIRST_STATE),
            false => None,
        };
        let row = match before {
            Some(g) => GROUPS[g].2 as usize,
            None => state,
        };
        let mut class = 0;
        while class < UAX_PAIR_TABLE[0].len() {
            table[state][class] = UAX_PAIR_TABLE[row][class];
            class += 1;
        }
        let mut g = 0;
        while g < GROUPS.len() {
            let uax = GROUPS[g].2 as usize;
            let mut val = UAX_PAIR_TABLE[row][uax];
            let bits = ALLOWED_BREAK_BIT | MANDATORY_BREAK_BIT;
            if g < BEFORE && (val & !bits) as usize == uax {
                val = (val & bits) | (FIRST_STATE + g) as u8;
            }
            if let Some(b) = before {
                if val & bits == ALLOWED_BREAK_BIT && !ascii_breaks(GROUPS[b].0[0], GROUPS[g].0[0])
                {
                    val = (val & !bits) | GLUED_BIT;
                }
            }
            table[state][FIRST_CLASS + g] = val;
            g += 1;
        }
        state += 1;
    }
    table
};

/// zgx: `linebreaks`, and where UAX #14 breaks but Blink keeps the line
/// whole (between printable ASCII characters: `ascii_breaks`): each break
/// with whether it is such a one, a piece glued to the next. Shaping
/// UAX #14's pieces apart keeps them in a cache of words.
pub fn pieces(s: &str) -> impl Iterator<Item = (usize, bool)> + Clone + '_ {
    s.char_indices()
        .map(|(i, c)| (i, break_property(c as u32) as u8))
        .chain(once((s.len(), eot)))
        .scan((sot, false), |state, (i, cls)| {
            let val = PAIR_TABLE[state.0 as usize][cls as usize];
            let bits = val & (ALLOWED_BREAK_BIT | MANDATORY_BREAK_BIT);
            let is_break = bits != 0 && (!state.1 || bits & MANDATORY_BREAK_BIT != 0);
            *state = (
                val & !(ALLOWED_BREAK_BIT | MANDATORY_BREAK_BIT),
                cls == BreakClass::ZeroWidthJoiner as u8,
            );
            Some((i, is_break, bits == GLUED_BIT))
        })
        .filter_map(|(i, is_break, glued)| is_break.then_some((i, glued)))
}
