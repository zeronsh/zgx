//! [`TextStr`]: a text node's text, as the scene and assistive technology
//! hold it.

use std::{borrow::Cow, fmt, hash::Hash, ops::Deref, sync::Arc};

/// The most bytes a [`TextStr`] keeps in itself.
const INLINE: usize = 22;

/// Text as a node holds it: in itself when short (a label, a time, a
/// count), a program's literal as it is, or a long `String` as it was made
/// (shared once cloned). As large as a `String`, and cloned without
/// allocating but for that first clone: a text node's scene entry and its
/// accessible name are one text, where each was a copy of its own.
///
/// It reads as a `str` (`Deref`), and is made from what a `String` is
/// (`From`).
#[doc(hidden)]
pub struct TextStr(Repr);

enum Repr {
    /// The bytes past `len` are 0, so equal texts are equal arrays.
    Inline {
        len: u8,
        bytes: [u8; INLINE],
    },
    Static(&'static str),
    /// A long `String`'s allocation, moved in: never copied until cloned.
    Owned(Box<str>),
    Shared(Arc<str>),
}

impl Clone for TextStr {
    #[inline]
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Repr::Inline { len, bytes } => Repr::Inline {
                len: *len,
                bytes: *bytes,
            },
            Repr::Static(text) => Repr::Static(text),
            Repr::Owned(text) => Repr::Shared(Arc::from(&**text)),
            Repr::Shared(text) => Repr::Shared(text.clone()),
        })
    }
}

impl TextStr {
    /// No text.
    pub const EMPTY: TextStr = TextStr(Repr::Static(""));

    /// `text`, kept as it is: a literal never copied.
    pub const fn from_static(text: &'static str) -> Self {
        Self(Repr::Static(text))
    }

    /// `text`, copied in if short, else into a shared allocation.
    pub fn new(text: &str) -> Self {
        match Self::inline(text) {
            Some(inline) => inline,
            None => Self(Repr::Shared(Arc::from(text))),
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
            Repr::Static(text) => text,
            Repr::Owned(text) => text,
            Repr::Shared(text) => text,
        }
    }

    /// The bytes it holds apart from itself: a shared text's (with its
    /// counts), counted by each holder.
    pub fn heap_bytes(&self) -> usize {
        match &self.0 {
            Repr::Shared(text) => text.len() + 2 * size_of::<usize>(),
            Repr::Owned(text) => text.len(),
            _ => 0,
        }
    }

    /// Whether `self` and `other` are the same allocation or literal: equal
    /// without reading them (short texts are compared, as they are short).
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Repr::Shared(a), Repr::Shared(b)) => Arc::ptr_eq(a, b),
            (Repr::Static(a), Repr::Static(b)) => std::ptr::eq(*a, *b),
            (Repr::Owned(a), Repr::Owned(b)) => std::ptr::eq(&**a, &**b),
            (Repr::Inline { .. }, Repr::Inline { .. }) => self == other,
            _ => false,
        }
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
    /// Short texts as arrays, one allocation or literal without reading it.
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (
                Repr::Inline { len, bytes },
                Repr::Inline {
                    len: other_len,
                    bytes: other_bytes,
                },
            ) => len == other_len && bytes == other_bytes,
            (Repr::Shared(a), Repr::Shared(b)) if Arc::ptr_eq(a, b) => true,
            (Repr::Static(a), Repr::Static(b)) if std::ptr::eq(*a, *b) => true,
            _ => self.as_str() == other.as_str(),
        }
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
    /// Short text copied in (the `String` freed), long text's allocation
    /// moved in.
    #[inline]
    fn from(text: String) -> Self {
        match Self::inline(&text) {
            Some(inline) => inline,
            None => Self(Repr::Owned(text.into_boxed_str())),
        }
    }
}
impl From<Box<str>> for TextStr {
    fn from(text: Box<str>) -> Self {
        match Self::inline(&text) {
            Some(inline) => inline,
            None => Self(Repr::Owned(text)),
        }
    }
}
impl From<Arc<str>> for TextStr {
    fn from(text: Arc<str>) -> Self {
        Self(Repr::Shared(text))
    }
}
impl From<&Arc<str>> for TextStr {
    fn from(text: &Arc<str>) -> Self {
        Self(Repr::Shared(text.clone()))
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
impl From<TextStr> for String {
    fn from(text: TextStr) -> Self {
        match text.0 {
            Repr::Owned(text) => text.into(),
            _ => text.as_str().to_owned(),
        }
    }
}
impl From<&TextStr> for String {
    fn from(text: &TextStr) -> Self {
        text.as_str().to_owned()
    }
}
impl From<TextStr> for Box<str> {
    fn from(text: TextStr) -> Self {
        match text.0 {
            Repr::Owned(text) => text,
            _ => text.as_str().into(),
        }
    }
}
impl From<TextStr> for Arc<str> {
    fn from(text: TextStr) -> Self {
        match text.0 {
            Repr::Shared(text) => text,
            Repr::Owned(text) => Arc::from(text),
            _ => Arc::from(text.as_str()),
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
        let long = "a String's text, too long to be held in itself".to_string();
        let at = long.as_ptr();
        let moved = TextStr::from(long);
        assert_eq!(moved.as_ptr(), at, "moved in, not copied");
        let shared = moved.clone();
        assert!(shared.clone().ptr_eq(&shared));
        assert_eq!(shared, moved);
        let back = String::from(moved);
        assert_eq!(back.as_ptr(), at, "moved back out");
        let literal = "a literal, kept as it is: never copied";
        assert!(TextStr::from_static(literal).ptr_eq(&TextStr::from_static(literal)));
    }
}
