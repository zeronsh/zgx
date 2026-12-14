//! [`TextStr`]: a text node's text, as the scene and assistive technology
//! hold it.

use std::{
    borrow::Cow,
    fmt,
    hash::Hash,
    ops::Deref,
    sync::{Arc, LazyLock},
};

/// Text as a node holds it: shared, so a text node's scene entry and its
/// accessible name are one text, where each was a copy of its own. As
/// large as an `Arc<str>`, cloned as a count, and read as one.
///
/// It reads as a `str` (`Deref`), and is made from what a `String` is
/// (`From`).
#[doc(hidden)]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextStr(Arc<str>);

impl TextStr {
    /// No text: one allocation, shared by every empty text.
    #[inline]
    pub fn empty() -> Self {
        static EMPTY: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from(""));
        Self(EMPTY.clone())
    }

    /// [`TextStr::empty`] out of line: a conversion's rare case, kept from
    /// growing it past inlining.
    #[cold]
    #[inline(never)]
    fn no_text() -> Self {
        Self::empty()
    }

    /// `text`, copied into a shared allocation (none for no text).
    #[inline]
    pub fn new(text: &str) -> Self {
        if text.is_empty() {
            return Self::no_text();
        }
        Self(Arc::from(text))
    }

    /// The text.
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The bytes it holds apart from itself (with its counts), counted by
    /// each holder.
    pub fn heap_bytes(&self) -> usize {
        self.0.len() + 2 * size_of::<usize>()
    }

    /// Whether `self` and `other` are the same allocation.
    #[inline]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for TextStr {
    fn default() -> Self {
        Self::empty()
    }
}

impl Deref for TextStr {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for TextStr {
    #[inline]
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::borrow::Borrow<str> for TextStr {
    fn borrow(&self) -> &str {
        &self.0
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
    #[inline]
    fn from(text: String) -> Self {
        if text.is_empty() {
            return Self::no_text();
        }
        Self(Arc::from(text))
    }
}
impl From<Box<str>> for TextStr {
    fn from(text: Box<str>) -> Self {
        if text.is_empty() {
            return Self::no_text();
        }
        Self(Arc::from(text))
    }
}
impl From<Arc<str>> for TextStr {
    #[inline]
    fn from(text: Arc<str>) -> Self {
        Self(text)
    }
}
impl From<&Arc<str>> for TextStr {
    fn from(text: &Arc<str>) -> Self {
        Self(text.clone())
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
        text.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_shared_and_cloned_as_a_count() {
        let shared = TextStr::from("a String's text".to_string());
        assert!(shared.clone().ptr_eq(&shared), "cloned as a count");
        assert_eq!(shared, TextStr::new("a String's text"));
        assert_eq!(TextStr::empty(), TextStr::new(""));
        assert!(TextStr::empty().ptr_eq(&TextStr::default()));
        // No text allocates nothing, however it comes.
        for empty in [
            TextStr::new(""),
            String::new().into(),
            Box::<str>::from("").into(),
        ] {
            assert!(empty.ptr_eq(&TextStr::empty()));
        }
    }
}
