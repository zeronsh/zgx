//! Generic code that is shared between multiple layout algorithms
pub(crate) mod alignment;
#[cfg(any(feature = "flexbox", feature = "grid"))]
pub(crate) mod shrink_to_fit;

#[cfg(feature = "content_size")]
pub(crate) mod content_size;
