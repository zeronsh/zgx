//! Script limits for a bench: unbounded, matching apps (`Limits::default()`),
//! so neither real runs nor CI's instruction gate (`ZGX_GATE`, under
//! cachegrind) are stopped by a time budget or pay watchdog overhead.
pub fn limits() -> zgx_script::Limits {
    zgx_script::Limits::default()
}
