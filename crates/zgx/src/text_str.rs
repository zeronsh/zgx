//! [`TextStr`]: a text node's text, as the scene and assistive technology
//! hold it.

use std::{borrow::Cow, fmt, hash::Hash, ops::Deref, sync::Arc};

/// A word's bytes but the kind's: what a shared text keeps before its
/// `Arc`.
const PAD: usize = size_of::<usize>() - 1;
/// The most bytes a [`TextStr`] keeps in itself: three words but its kind
/// and length (22 on a 64-bit target).
const INLINE: usize = 3 * size_of::<usize>() - 2;

/// Text as a node holds it: in itself when short (a label, a time, a
/// count), else shared. As large as a `String`, and cloned without
/// allocating: a text node's scene entry and its accessible name are one
/// text, where each was a copy of its own.
///
/// It reads as a `str` (`Deref`), and is made from what a `String` is
/// (`From`). Two of one allocation or of one short text are equal by their
/// words, without reading the text.
#[doc(hidden)]
pub struct TextStr(Repr);

/// Every byte is set (`_pad` is zeros, a short text's unused bytes too), so
/// a text's three words are read as they are (`words`): equal words, equal
/// texts. A shared text is an `Arc<str>` as it is: cloned and dropped as
/// one, in place.
#[repr(u8)]
enum Repr {
    Inline { len: u8, bytes: [u8; INLINE] },
    Shared { _pad: [u8; PAD], text: Arc<str> },
}

impl TextStr {
    /// No text.
    pub const EMPTY: TextStr = TextStr(Repr::Inline {
        len: 0,
        bytes: [0; INLINE],
    });

    /// `text`, copied in if short, else into a shared allocation.
    pub fn new(text: &str) -> Self {
        match Self::inline(text) {
            Some(inline) => inline,
            None => Arc::<str>::from(text).into(),
        }
    }

    #[inline]
    fn inline(text: &str) -> Option<Self> {
        if text.len() > INLINE {
            return None;
        }
        let mut bytes = [0; INLINE];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Some(Self(Repr::Inline {
            len: text.len() as u8,
            bytes,
        }))
    }

    /// The text.
    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            // SAFETY: made from a `str`'s first `len` bytes.
            Repr::Inline { len, bytes } => unsafe {
                std::str::from_utf8_unchecked(bytes.get_unchecked(..usize::from(*len)))
            },
            Repr::Shared { text, .. } => text,
        }
    }

    /// Its three words, every byte of which is set (`Repr`).
    #[inline(always)]
    fn words(&self) -> [usize; 3] {
        const { assert!(size_of::<TextStr>() == size_of::<[usize; 3]>()) };
        // SAFETY: as large and as aligned, and every byte set.
        unsafe { std::ptr::read((self as *const Self).cast::<[usize; 3]>()) }
    }

    /// The bytes it holds apart from itself: a shared text's (with its
    /// counts), counted by each holder.
    pub fn heap_bytes(&self) -> usize {
        match &self.0 {
            Repr::Shared { text, .. } => text.len() + 2 * size_of::<usize>(),
            Repr::Inline { .. } => 0,
        }
    }

    /// Whether `self` and `other` are the same allocation: equal without
    /// reading them (short texts are compared, as they are short).
    #[inline]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.words() == other.words()
    }
}

impl Clone for TextStr {
    /// A shared text's count, and its three words.
    #[inline]
    fn clone(&self) -> Self {
        if let Repr::Shared { text, .. } = &self.0 {
            std::mem::forget(Arc::clone(text));
        }
        // SAFETY: a short text's words are it; a shared text's are its
        // `Arc`, counted above.
        unsafe { std::ptr::read(self) }
    }
}

impl Default for TextStr {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Deref for TextStr {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for TextStr {
    #[inline]
    fn as_ref(&self) -> &str {
        self
    }
}

impl std::borrow::Borrow<str> for TextStr {
    fn borrow(&self) -> &str {
        self
    }
}

impl fmt::Debug for TextStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for TextStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl PartialEq for TextStr {
    /// By words first: one allocation or short text; else as text (two
    /// allocations of one text, or a short text and a shared one).
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.words() == other.words() || self.as_str() == other.as_str()
    }
}
impl Eq for TextStr {}
impl PartialOrd for TextStr {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for TextStr {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}
impl Hash for TextStr {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state)
    }
}
impl PartialEq<str> for TextStr {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}
impl PartialEq<&str> for TextStr {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}
impl PartialEq<String> for TextStr {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other
    }
}
impl PartialEq<TextStr> for str {
    fn eq(&self, other: &TextStr) -> bool {
        self == other.as_str()
    }
}
impl PartialEq<TextStr> for &str {
    fn eq(&self, other: &TextStr) -> bool {
        *self == other.as_str()
    }
}
impl PartialEq<TextStr> for String {
    fn eq(&self, other: &TextStr) -> bool {
        self == other.as_str()
    }
}

impl From<&str> for TextStr {
    #[inline]
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}
impl From<&mut str> for TextStr {
    fn from(text: &mut str) -> Self {
        Self::new(text)
    }
}
impl From<&String> for TextStr {
    fn from(text: &String) -> Self {
        Self::new(text)
    }
}
impl From<String> for TextStr {
    /// Short text copied in, long text into a shared allocation (as an
    /// `Arc<str>` is made from a `String`).
    #[inline]
    fn from(text: String) -> Self {
        match Self::inline(&text) {
            Some(inline) => inline,
            None => Arc::<str>::from(text).into(),
        }
    }
}
impl From<Box<str>> for TextStr {
    fn from(text: Box<str>) -> Self {
        match Self::inline(&text) {
            Some(inline) => inline,
            None => Arc::<str>::from(text).into(),
        }
    }
}
impl From<Arc<str>> for TextStr {
    #[inline]
    fn from(text: Arc<str>) -> Self {
        Self(Repr::Shared {
            _pad: [0; PAD],
            text,
        })
    }
}
impl From<&Arc<str>> for TextStr {
    fn from(text: &Arc<str>) -> Self {
        text.clone().into()
    }
}
impl From<Cow<'_, str>> for TextStr {
    fn from(text: Cow<'_, str>) -> Self {
        match text {
            Cow::Borrowed(text) => Self::new(text),
            Cow::Owned(text) => text.into(),
        }
    }
}
impl From<char> for TextStr {
    fn from(c: char) -> Self {
        Self::new(c.encode_utf8(&mut [0; 4]))
    }
}
impl From<&TextStr> for TextStr {
    fn from(text: &TextStr) -> Self {
        text.clone()
    }
}
impl From<TextStr> for Box<str> {
    fn from(text: TextStr) -> Self {
        Box::from(text.as_str())
    }
}
impl From<TextStr> for String {
    fn from(text: TextStr) -> Self {
        text.as_str().to_owned()
    }
}
impl From<&TextStr> for String {
    fn from(text: &TextStr) -> Self {
        text.as_str().to_owned()
    }
}
impl From<TextStr> for Arc<str> {
    fn from(text: TextStr) -> Self {
        match text.0 {
            Repr::Shared { text, .. } => text,
            Repr::Inline { .. } => Arc::from(text.as_str()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_as_large_as_a_string_and_short_text_is_held_in_it() {
        assert_eq!(size_of::<TextStr>(), size_of::<String>());
        assert_eq!(size_of::<Option<TextStr>>(), size_of::<String>());
        for len in 0..40 {
            let text = "é".repeat(len / 2) + &"a".repeat(len % 2);
            let made = TextStr::from(text.as_str());
            assert_eq!(made, text);
            assert_eq!(TextStr::from(text.clone()), text);
            assert_eq!(
                matches!(made.0, Repr::Inline { .. }),
                text.len() <= INLINE,
                "{len}"
            );
        }
        let shared = TextStr::from("a String's text, too long to be held in itself".to_string());
        assert!(shared.clone().ptr_eq(&shared), "cloned as a count");
    }

    /// Every kind of every text against every other: equal by their text
    /// (by words where they are one), and every count given back.
    #[test]
    fn texts_of_every_kind_are_equal_by_their_text() {
        let arc: Arc<str> = Arc::from("a text too long to be held in itself, at all");
        let texts: [&'static str; 5] = [
            "a text too long to be held in itself, at all",
            "a text too long to be held in itself, at a",
            "short",
            "shorts",
            "",
        ];
        let kinds = |text: &'static str| {
            [
                TextStr::new(text),
                TextStr::from(text.to_string()),
                TextStr::from(Arc::<str>::from(text)),
                TextStr::from(text.to_string()).clone(),
            ]
        };
        let all: Vec<TextStr> = texts
            .into_iter()
            .flat_map(kinds)
            .chain([TextStr::from(&arc), TextStr::from(&arc), TextStr::EMPTY])
            .collect();
        for x in &all {
            for y in &all {
                assert_eq!(x == y, x.as_str() == y.as_str(), "{x:?} {y:?}");
            }
            assert_eq!(&x.clone(), x);
            let (a, b, c): (Arc<str>, Box<str>, String) =
                (x.clone().into(), x.clone().into(), x.clone().into());
            assert!(*a == **x && *b == **x && c == **x);
        }
        assert_eq!(Arc::strong_count(&arc), 3);
        drop(all);
        assert_eq!(Arc::strong_count(&arc), 1, "every count given back");
    }
}
