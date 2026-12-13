//! What only the script side makes, held where native code reaches too (the
//! composition registry, which zgx-c's composition calls reach): dropped
//! through a function the script side gave as it made it, so native code
//! naming the holder links none of the script engine (Luau, its C++
//! runtime) its drop would otherwise name.

use std::mem::ManuallyDrop;
use std::ops::Deref;

/// A `T` dropped by the function [`ScriptOnly::new`] gave it.
pub(crate) struct ScriptOnly<T> {
    value: ManuallyDrop<T>,
    drop: unsafe fn(&mut ManuallyDrop<T>),
}
impl<T> ScriptOnly<T> {
    /// `value`, its drop named here: only code making one (the script
    /// side) links it.
    pub(crate) fn new(value: T) -> Self {
        ScriptOnly {
            value: ManuallyDrop::new(value),
            // SAFETY: called once, as the holder drops (`Drop`).
            drop: |value| unsafe { ManuallyDrop::drop(value) },
        }
    }
}
impl<T> Deref for ScriptOnly<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}
impl<T: Clone> Clone for ScriptOnly<T> {
    fn clone(&self) -> Self {
        ScriptOnly {
            value: self.value.clone(),
            drop: self.drop,
        }
    }
}
impl<T> Drop for ScriptOnly<T> {
    fn drop(&mut self) {
        // SAFETY: once: the value isn't read again.
        unsafe { (self.drop)(&mut self.value) }
    }
}
