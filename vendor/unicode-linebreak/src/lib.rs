//! Implementation of the Line Breaking Algorithm described in [Unicode Standard Annex #14][UAX14].
//!
//! Given an input text, locates "line break opportunities", or positions appropriate for wrapping
//! lines when displaying text.
//!
//! # Example
//!
//! ```
//! use unicode_linebreak::{linebreaks, BreakOpportunity::{Mandatory, Allowed}};
//!
//! let text = "a b \nc";
//! assert!(linebreaks(text).eq([
//!     (2, Allowed),   // May break after first space
//!     (5, Mandatory), // Must break after line feed
//!     (6, Mandatory)  // Must break at end of text, so that there always is at least one LB
//! ]));
//! ```
//!
//! [UAX14]: https://www.unicode.org/reports/tr14/

#![no_std]
#![deny(missing_docs, missing_debug_implementations)]

use core::iter::once;

/// The [Unicode version](https://www.unicode.org/versions/) conformed to.
pub const UNICODE_VERSION: (u8, u8, u8) = (15, 0, 0);

include!("shared.rs");
include!("tables.rs");
include!("blink.rs");

/// Returns the line break property of the specified code point.
///
/// # Examples
///
/// ```
/// use unicode_linebreak::{BreakClass, break_property};
/// assert_eq!(break_property(0x2CF3), BreakClass::Alphabetic);
/// ```
#[inline(always)]
pub fn break_property(codepoint: u32) -> BreakClass {
    const BMP_INDEX_LENGTH: u32 = BMP_LIMIT >> BMP_SHIFT;
    const OMITTED_BMP_INDEX_1_LENGTH: u32 = BMP_LIMIT >> SHIFT_1;

    let data_pos = if codepoint < BMP_LIMIT {
        let i = codepoint >> BMP_SHIFT;
        BREAK_PROP_TRIE_INDEX[i as usize] + (codepoint & (BMP_DATA_BLOCK_LENGTH - 1)) as u16
    } else if codepoint < BREAK_PROP_TRIE_HIGH_START {
        let i1 = codepoint >> SHIFT_1;
        let i2 = BREAK_PROP_TRIE_INDEX
            [(i1 + BMP_INDEX_LENGTH - OMITTED_BMP_INDEX_1_LENGTH) as usize]
            + ((codepoint >> SHIFT_2) & (INDEX_2_BLOCK_LENGTH - 1)) as u16;
        let i3_block = BREAK_PROP_TRIE_INDEX[i2 as usize];
        let i3_pos = ((codepoint >> SHIFT_3) & (INDEX_3_BLOCK_LENGTH - 1)) as u16;

        debug_assert!(i3_block & 0x8000 == 0, "18-bit indices are unexpected");
        let data_block = BREAK_PROP_TRIE_INDEX[(i3_block + i3_pos) as usize];
        data_block + (codepoint & (SMALL_DATA_BLOCK_LENGTH - 1)) as u16
    } else {
        return XX;
    };
    BREAK_PROP_TRIE_DATA[data_pos as usize]
}

/// Break opportunity type.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum BreakOpportunity {
    /// A line must break at this spot.
    Mandatory,
    /// A line is allowed to end at this spot.
    Allowed,
}

/// Returns an iterator over line break opportunities in the specified string.
///
/// Break opportunities are given as tuples of the byte index of the character succeeding the break
/// and the type.
///
/// Uses the default Line Breaking Algorithm with the tailoring that Complex-Context Dependent
/// (SA) characters get resolved to Ordinary Alphabetic and Symbol Characters (AL) regardless of
/// General_Category.
///
/// # Examples
///
/// ```
/// use unicode_linebreak::{linebreaks, BreakOpportunity::{Mandatory, Allowed}};
/// assert!(linebreaks("Hello world!").eq(vec![(6, Allowed), (12, Mandatory)]));
/// ```
pub fn linebreaks(s: &str) -> impl Iterator<Item = (usize, BreakOpportunity)> + Clone + '_ {
    use BreakOpportunity::{Allowed, Mandatory};

    s.char_indices()
        .map(|(i, c)| (i, break_property(c as u32) as u8))
        .chain(once((s.len(), eot)))
        .scan((sot, false), |state, (i, cls)| {
            // ZWJ is handled outside the table to reduce its size
            let val = PAIR_TABLE[state.0 as usize][cls as usize];
            let is_mandatory = val & MANDATORY_BREAK_BIT != 0;
            let is_break = val & ALLOWED_BREAK_BIT != 0 && (!state.1 || is_mandatory);
            *state = (
                val & !(ALLOWED_BREAK_BIT | MANDATORY_BREAK_BIT),
                cls == BreakClass::ZeroWidthJoiner as u8,
            );

            Some((i, is_break, is_mandatory))
        })
        .filter_map(|(i, is_break, is_mandatory)| {
            if is_break {
                Some((i, if is_mandatory { Mandatory } else { Allowed }))
            } else {
                None
            }
        })
}

/// Divides the string at the last index where further breaks do not depend on prior context.
///
/// The trivial index at `eot` is excluded.
///
/// A common optimization is to determine only the nearest line break opportunity before the first
/// character that would cause the line to become overfull, requiring backward traversal, of which
/// there are two approaches:
///
/// * Cache breaks from forward traversals
/// * Step backward and with `split_at_safe` find a pos to safely search forward from, repeatedly
///
/// # Examples
///
/// ```
/// use unicode_linebreak::{linebreaks, split_at_safe};
/// let s = "Not allowed to break within em dashes: — —";
/// let (prev, safe) = split_at_safe(s);
/// let n = prev.len();
/// assert!(linebreaks(safe).eq(linebreaks(s).filter_map(|(i, x)| i.checked_sub(n).map(|i| (i, x)))));
/// ```
pub fn split_at_safe(s: &str) -> (&str, &str) {
    let mut chars = s.char_indices().rev().scan(None, |state, (i, c)| {
        let cls = break_property(c as u32).uax();
        let is_safe_pair = state
            .replace(cls)
            .map_or(false, |prev| is_safe_pair(cls, prev)); // Reversed since iterating backwards
        Some((i, is_safe_pair))
    });
    chars.find(|&(_, is_safe_pair)| is_safe_pair);
    // Include preceding char for `linebreaks` to pick up break before match (disallowed after sot)
    s.split_at(chars.next().map_or(0, |(i, _)| i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_works() {
        assert_eq!(break_property(0xA), BreakClass::LineFeed);
        assert_eq!(break_property(0xDB80), BreakClass::Surrogate);
        assert_eq!(break_property(0xe01ef), BreakClass::CombiningMark);
        assert_eq!(break_property(0x10ffff), BreakClass::Unknown);
    }

    extern crate std;
    use std::string::String;
    use std::vec::Vec;

    /// UAX #14's breaks, from its tables as generated.
    fn uax_breaks(s: &str) -> Vec<usize> {
        let mut state = (sot, false);
        let mut breaks = Vec::new();
        let classes = s
            .char_indices()
            .map(|(i, c)| (i, break_property(c as u32).uax() as u8));
        for (i, cls) in classes.chain(once((s.len(), eot))) {
            let val = UAX_PAIR_TABLE[state.0 as usize][cls as usize];
            let is_mandatory = val & MANDATORY_BREAK_BIT != 0;
            if val & ALLOWED_BREAK_BIT != 0 && (!state.1 || is_mandatory) {
                breaks.push(i);
            }
            state = (
                val & !(ALLOWED_BREAK_BIT | MANDATORY_BREAK_BIT),
                cls == ZWJ as u8,
            );
        }
        breaks
    }

    /// zgx: between two printable ASCII characters a line breaks where
    /// both UAX #14 and Blink break it, and elsewhere where UAX #14 does;
    /// `pieces` gives UAX #14's breaks, glued where Blink keeps the line
    /// whole. Every pair, in contexts that change UAX #14's state before
    /// and after it.
    #[test]
    fn breaks_between_printable_ascii_are_blinks() {
        let before = [
            "", "a", "1", "a ", "x/", "-", "\u{5d0}", "\"", "\" ", "\u{e9}", ") ", "\u{200d}",
        ];
        let after = ["", "a", "1", " a", ".", "\u{e9}", "\u{301}", "-1"];
        let printable = |c: Option<char>| c.filter(|c| matches!(c, '!'..='~'));
        let mut checked = 0;
        for pre in before {
            for post in after {
                for a in b'!'..=b'~' {
                    for b in b'!'..=b'~' {
                        let s: String = [
                            pre,
                            &String::from(a as char),
                            &String::from(b as char),
                            post,
                        ]
                        .concat();
                        let glued = |at: usize| match (
                            printable(s[..at].chars().next_back()),
                            printable(s[at..].chars().next()),
                        ) {
                            (Some(x), Some(y)) => !ascii_breaks(x as u8, y as u8),
                            _ => false,
                        };
                        let uax = uax_breaks(&s);
                        let blink: Vec<usize> =
                            uax.iter().copied().filter(|&at| !glued(at)).collect();
                        let ours: Vec<usize> = linebreaks(&s).map(|(at, _)| at).collect();
                        assert_eq!(ours, blink, "{s:?}");
                        let pieces: Vec<(usize, bool)> = pieces(&s).collect();
                        let expected: Vec<(usize, bool)> =
                            uax.iter().map(|&at| (at, glued(at))).collect();
                        assert_eq!(pieces, expected, "{s:?}");
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 12 * 8 * 94 * 94);
    }

    /// zgx: past printable ASCII the classes are UAX #14's (only the
    /// trie's data for printable ASCII, its first two blocks, differs), and
    /// Blink's classes give their characters' UAX ones.
    #[test]
    fn classes_beyond_printable_ascii_are_uax() {
        assert_eq!(&BREAK_PROP_TRIE_INDEX[..2], &[0, 64]);
        for (i, (&ours, &uax)) in BREAK_PROP_TRIE_DATA.iter().zip(&UAX_TRIE_DATA).enumerate() {
            match ours == uax {
                true => assert_eq!(ours.uax(), ours),
                false => assert!(matches!(i as u8, b'!'..=b'~') && ours.uax() == uax, "{i}"),
            }
        }
        assert_eq!(break_property('a' as u32), BreakClass::AsciiAlphabetic);
        assert_eq!(break_property('a' as u32).uax(), BreakClass::Alphabetic);
        assert_eq!(break_property('?' as u32), BreakClass::Exclamation);
        assert_eq!(break_property(0xe9), BreakClass::Alphabetic);
    }
}
