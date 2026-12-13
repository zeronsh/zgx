//! [`TextStr`]: a text node's text, as the scene and assistive technology
//! hold it.

use std::{borrow::Cow, fmt, hash::Hash, mem::ManuallyDrop, ops::Deref, ptr::NonNull, sync::Arc};

/// A word's bytes but the kind's: what a pointer's text keeps before it.
const PAD: usize = size_of::<usize>() - 1;
/// The most bytes a [`TextStr`] keeps in itself: three words but its kind
/// and length (22 on a 64-bit target).
const INLINE: usize = 3 * size_of::<usize>() - 2;

/// Text as a node holds it: in itself when short (a label, a time, a
/// count), a program's literal as it is, or a long `String` as it was made
/// (shared once cloned). As large as a `String`, and cloned without
/// allocating but for that first clone: a text node's scene entry and its
/// accessible name are one text, where each was a copy of its own.
///
/// It reads as a `str` (`Deref`), and is made from what a `String` is
/// (`From`). Two of one allocation, literal or short text are equal by
/// their words, without reading the text.
#[doc(hidden)]
pub struct TextStr(Repr);

/// Every byte is set (`_pad` is zeros, a short text's unused bytes too), so
/// a text's three words are read as they are (`words`): equal words, equal
/// texts. A pointer's text and length are where each kind keeps them, so
/// reading one asks only whether it is short (`as_str`).
#[repr(u8)]
enum Repr {
    Inline {
        len: u8,
        bytes: [u8; INLINE],
    },
    Static {
        _pad: [u8; PAD],
        text: &'static str,
    },
    /// A long `String`'s allocation, moved in: never copied until cloned.
    Owned {
        _pad: [u8; PAD],
        text: Box<str>,
    },
    /// An `Arc<str>`'s text (`Arc::into_raw`), one count of it held.
    Shared {
        _pad: [u8; PAD],
        text: NonNull<str>,
    },
}

// SAFETY: each kind holds what is `Send` and `Sync` (`Shared` an `Arc<str>`).
unsafe impl Send for TextStr {}
unsafe impl Sync for TextStr {}

impl TextStr {
    /// No text.
    pub const EMPTY: TextStr = TextStr::from_static("");

    /// `text`, kept as it is: a literal never copied.
    pub const fn from_static(text: &'static str) -> Self {
        Self(Repr::Static {
            _pad: [0; PAD],
            text,
        })
    }

    /// `text`, copied in if short, else into a shared allocation.
    pub fn new(text: &str) -> Self {
        match Self::inline(text) {
            Some(inline) => inline,
            None => Self::shared(Arc::from(text)),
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

    fn shared(text: Arc<str>) -> Self {
        // SAFETY: `into_raw` is never null.
        let text = unsafe { NonNull::new_unchecked(Arc::into_raw(text).cast_mut()) };
        Self(Repr::Shared {
            _pad: [0; PAD],
            text,
        })
    }

    /// The text.
    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            // SAFETY: made from a `str`'s first `len` bytes.
            Repr::Inline { len, bytes } => unsafe {
                std::str::from_utf8_unchecked(bytes.get_unchecked(..usize::from(*len)))
            },
            Repr::Static { text, .. } => text,
            Repr::Owned { text, .. } => text,
            // SAFETY: a count of the `Arc` is held.
            Repr::Shared { text, .. } => unsafe { text.as_ref() },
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
            Repr::Shared { .. } => self.len() + 2 * size_of::<usize>(),
            Repr::Owned { text, .. } => text.len(),
            _ => 0,
        }
    }

    /// Whether `self` and `other` are the same allocation or literal: equal
    /// without reading them (short texts are compared, as they are short).
    #[inline]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.words() == other.words()
    }

    /// Whether texts of different words are equal: a short text and a
    /// pointer's, or two allocations of one text. (Two short texts are
    /// equal only as words: their unused bytes are zeros.)
    #[inline(never)]
    fn eq_by_text(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Repr::Inline { .. }, Repr::Inline { .. }) => false,
            _ => self.as_str() == other.as_str(),
        }
    }

    /// A long `String`'s text moved into a shared allocation, where it is
    /// to be cloned again and again: each clone a count, not a copy.
    #[inline]
    pub(crate) fn share(&mut self) {
        if let Repr::Owned { text, .. } = &self.0 {
            *self = Self::shared(Arc::from(&**text));
        }
    }

    /// Its allocation, taken out of a text that is then not dropped.
    fn into_owned(self) -> Result<Box<str>, Self> {
        if !matches!(self.0, Repr::Owned { .. }) {
            return Err(self);
        }
        let this = ManuallyDrop::new(self);
        let Repr::Owned { text, .. } = &this.0 else {
            unreachable!()
        };
        // SAFETY: moved out of what is never dropped.
        Ok(unsafe { std::ptr::read(text) })
    }
}

impl Clone for TextStr {
    #[inline]
    fn clone(&self) -> Self {
        match &self.0 {
            // SAFETY: a count held is one more to hold.
            Repr::Shared { text, .. } => unsafe {
                Arc::increment_strong_count(text.as_ptr().cast_const());
            },
            Repr::Owned { text, .. } => return Self::shared(Arc::from(&**text)),
            _ => {}
        }
        // SAFETY: a short text, a literal, or a shared text counted above:
        // their words are the copy.
        unsafe { std::ptr::read(self) }
    }
}

impl Drop for TextStr {
    #[inline]
    fn drop(&mut self) {
        if let Repr::Shared { text, .. } = self.0 {
            // SAFETY: the count it holds, given back.
            drop(unsafe { Arc::from_raw(text.as_ptr().cast_const()) });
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
    /// By words first: one allocation, literal or short text.
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.words() == other.words() || self.eq_by_text(other)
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
            None => text.into_boxed_str().into(),
        }
    }
}
impl From<Box<str>> for TextStr {
    fn from(text: Box<str>) -> Self {
        match Self::inline(&text) {
            Some(inline) => inline,
            None => Self(Repr::Owned {
                _pad: [0; PAD],
                text,
            }),
        }
    }
}
impl From<Arc<str>> for TextStr {
    fn from(text: Arc<str>) -> Self {
        Self::shared(text)
    }
}
impl From<&Arc<str>> for TextStr {
    fn from(text: &Arc<str>) -> Self {
        Self::shared(text.clone())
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
        match text.into_owned() {
            Ok(owned) => owned,
            Err(text) => Box::from(text.as_str()),
        }
    }
}
impl From<TextStr> for String {
    fn from(text: TextStr) -> Self {
        Box::<str>::from(text).into()
    }
}
impl From<&TextStr> for String {
    fn from(text: &TextStr) -> Self {
        text.as_str().to_owned()
    }
}
impl From<TextStr> for Arc<str> {
    fn from(text: TextStr) -> Self {
        let text = match text.into_owned() {
            Ok(owned) => return Arc::from(owned),
            Err(text) => ManuallyDrop::new(text),
        };
        match &text.0 {
            // SAFETY: its count, moved out of what is never dropped.
            Repr::Shared { text, .. } => unsafe { Arc::from_raw(text.as_ptr().cast_const()) },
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
        let mut again = TextStr::from(String::from(&*moved));
        again.share();
        assert!(again.clone().ptr_eq(&again), "shared: cloned as a count");
        let shared = moved.clone();
        assert!(shared.clone().ptr_eq(&shared));
        assert_eq!(shared, moved);
        let back = String::from(moved);
        assert_eq!(back.as_ptr(), at, "moved back out");
        let literal = "a literal, kept as it is: never copied";
        assert!(TextStr::from_static(literal).ptr_eq(&TextStr::from_static(literal)));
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
                TextStr::from_static(text),
                TextStr::new(text),
                TextStr::from(text.to_string()),
                TextStr::from(Arc::<str>::from(text)),
                TextStr::from(text.to_string()).clone(),
            ]
        };
        let all: Vec<TextStr> = texts
            .into_iter()
            .flat_map(kinds)
            .chain([TextStr::from(&arc), TextStr::from(&arc)])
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
