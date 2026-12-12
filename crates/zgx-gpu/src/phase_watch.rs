//! Whether drawables have settled a refresh behind (`PhaseWatch`).
//!
//! A `CAMetalLayer`'s drawables come back from the window server once
//! shown. Frames that start with the pool full wait most of a refresh for
//! one in `nextDrawable`, every frame, and show a refresh later than they
//! could: the pipeline sits a frame deep and stays so (most launches of an
//! M1 Max on the `CVDisplayLink`, 2026-10-27). One frame not started gives
//! the pool a drawable back and puts frames in phase again: the host skips
//! a tick when the watch says so (`GpuRenderer::take_rephase`).
use std::time::Duration;

/// A wait for a drawable this long is the pool full, not the GPU finishing.
pub(crate) const SLOW_WAIT: Duration = Duration::from_millis(3);
/// Slow waits in a row before frames are put back in phase: a stall now
/// and then fills the pool for a frame or two and drains by itself. Three
/// in a row rephased more often for no gain (M1 Max, 2026-10-27).
pub(crate) const SLOW_RUN: u32 = 8;

/// Maximum backoff multiplier when repeated rephases do not clear waits
/// (e.g. compositor latency persistently >= 3 refreshes on translucent glass).
const MAX_BACKOFF: u32 = 64;

/// Consecutive quick frames required after a rephase before resetting backoff.
/// Skipping a tick always drains one drawable from the pool, so the single
/// frame right after a rephase is normally fast even when compositor latency
/// persistently exceeds the pool depth.
const FAST_RESET: u32 = 32;

/// Slow waits for drawables in a row.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PhaseWatch {
    slow: u32,
    fast: u32,
    backoff: u32,
    just_rephased: bool,
}
impl Default for PhaseWatch {
    fn default() -> Self {
        Self {
            slow: 0,
            fast: 0,
            backoff: 1,
            just_rephased: false,
        }
    }
}
impl PhaseWatch {
    /// One frame's wait for its drawable; whether to skip a tick now.
    pub(crate) fn observe(&mut self, wait: Duration) -> bool {
        if wait < SLOW_WAIT {
            self.slow = 0;
            self.fast = self.fast.saturating_add(1);
            if self.fast >= FAST_RESET {
                self.backoff = 1;
                self.just_rephased = false;
            }
            return false;
        }
        self.fast = 0;
        self.slow += 1;
        // If slow waits resume soon after a skipped tick (without a sustained
        // run of quick frames), skipping ticks is not putting the pool back in
        // phase (compositor latency exceeds the pool depth): back off
        // exponentially instead of injecting a 16.7 ms freeze every `SLOW_RUN`
        // frames.
        if self.just_rephased && self.slow >= 2 {
            self.backoff = (self.backoff * 2).min(MAX_BACKOFF);
            self.just_rephased = false;
        }
        if self.slow >= SLOW_RUN * self.backoff {
            self.slow = 0;
            self.just_rephased = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SLOW: Duration = Duration::from_millis(7);
    const QUICK: Duration = Duration::from_micros(80);

    #[test]
    fn a_run_of_slow_waits_asks_once_and_backs_off_if_waits_persist() {
        let mut watch = PhaseWatch::default();
        let asked: Vec<bool> = (0..SLOW_RUN * 4).map(|_| watch.observe(SLOW)).collect();
        let at: Vec<usize> = asked
            .iter()
            .enumerate()
            .filter(|(_, a)| **a)
            .map(|(i, _)| i)
            .collect();
        // First rephase after SLOW_RUN; persistent slow waits double the run to 2*SLOW_RUN.
        assert_eq!(at, [SLOW_RUN as usize - 1, SLOW_RUN as usize * 3 - 1]);
    }
    #[test]
    fn single_quick_frame_after_rephase_still_backs_off() {
        let mut watch = PhaseWatch::default();
        for _ in 0..SLOW_RUN - 1 {
            assert!(!watch.observe(SLOW));
        }
        assert!(watch.observe(SLOW));
        // Skipping a tick frees one drawable, producing one quick wait before
        // the pool fills again: backoff must still double rather than resetting.
        assert!(!watch.observe(QUICK));
        for _ in 0..SLOW_RUN * 2 - 1 {
            assert!(!watch.observe(SLOW));
        }
        assert!(watch.observe(SLOW));
    }
    #[test]
    fn sustained_quick_frames_reset_backoff() {
        let mut watch = PhaseWatch::default();
        for _ in 0..SLOW_RUN - 1 {
            assert!(!watch.observe(SLOW));
        }
        assert!(watch.observe(SLOW));
        for _ in 0..FAST_RESET {
            assert!(!watch.observe(QUICK));
        }
        for _ in 0..SLOW_RUN - 1 {
            assert!(!watch.observe(SLOW));
        }
        assert!(watch.observe(SLOW));
    }
    #[test]
    fn a_quick_wait_breaks_the_run() {
        let mut watch = PhaseWatch::default();
        for _ in 0..SLOW_RUN - 1 {
            assert!(!watch.observe(SLOW));
        }
        assert!(!watch.observe(QUICK));
        for _ in 0..SLOW_RUN - 1 {
            assert!(!watch.observe(SLOW));
        }
        assert!(watch.observe(SLOW));
    }
    #[test]
    fn quick_waits_never_ask() {
        let mut watch = PhaseWatch::default();
        assert!((0..1000).all(|_| !watch.observe(QUICK)));
    }
}
