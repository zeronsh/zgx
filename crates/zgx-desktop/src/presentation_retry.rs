//! Scheduling for retained frames that could not yet reach the native surface.
use std::time::{Duration, Instant};
use zgx_gpu::PresentationStatus;

/// The first ask whether an occluded window can be seen again, and the
/// longest between asks.
const PROBE_FIRST: Duration = Duration::from_millis(250);
const PROBE_MOST: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct Presentation {
    pending: bool,
    occluded: bool,
    timeouts: u8,
    retry_at: Option<Instant>,
    /// When to ask whether a window a present found occluded can be seen
    /// again. Windows sends nothing when a display wakes, a session unlocks
    /// or a window is uncloaked: waiting for a repaint or resize left a
    /// launch's window its background colour until the user resized it.
    probe_at: Option<Instant>,
    /// The wait before the next ask, doubling while it stays occluded.
    probe_wait: Option<Duration>,
}
impl Presentation {
    /// Preserve scene damage and stop timed presentation retries while the
    /// platform confirms that no frame can be displayed. Unknown visibility
    /// must remain drawable (notably on compositors without a visibility query).
    pub fn render_allowed(
        &mut self,
        size: (u32, u32),
        visible: Option<bool>,
        minimized: Option<bool>,
        native_occluded: bool,
    ) -> bool {
        let allowed = size.0 > 0
            && size.1 > 0
            && visible != Some(false)
            && minimized != Some(true)
            && !native_occluded
            && !self.occluded;
        if !allowed {
            self.retry_at = None;
            self.timeouts = 0;
        }
        allowed
    }

    pub fn damaged(&mut self) {
        self.pending = true;
        if self.timeouts >= 4 {
            self.timeouts = 0;
        }
    }
    pub fn expose(&mut self) {
        self.occluded = false;
        self.timeouts = 0;
        self.retry_at = None;
        self.probe_at = None;
    }
    /// The platform says the window can't be seen (minimized, on a Space not
    /// shown); it says so again when it can.
    pub fn occlude(&mut self) {
        self.occluded = true;
        self.retry_at = None;
        self.probe_at = None;
    }
    /// A present found the window can't be seen. Nothing may say when it can
    /// be again, so `probe_due` comes round to ask.
    fn occluded_present(&mut self, now: Instant) {
        self.occlude();
        let wait = *self.probe_wait.get_or_insert(PROBE_FIRST);
        self.probe_at = Some(now + wait);
    }
    /// Whether to ask now whether an occluded window can be seen again.
    pub fn probe_due(&self, now: Instant) -> bool {
        self.occluded && self.probe_at.is_some_and(|at| now >= at)
    }
    /// Still occluded: ask again later, less often each time.
    pub fn probe_again(&mut self, now: Instant) {
        let wait = self
            .probe_wait
            .map_or(PROBE_FIRST, |wait| (wait * 2).min(PROBE_MOST));
        self.probe_wait = Some(wait);
        self.probe_at = Some(now + wait);
    }
    pub fn ready(&self, now: Instant) -> bool {
        self.pending
            && !self.occluded
            && self.timeouts < 4
            && self.retry_at.is_none_or(|deadline| now >= deadline)
    }
    pub fn deadline(&self) -> Option<Instant> {
        match (self.retry_at, self.probe_at.filter(|_| self.occluded)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    pub fn completed(&mut self, status: PresentationStatus, now: Instant) {
        self.retry_at = None;
        match status {
            PresentationStatus::Presented | PresentationStatus::Offscreen => {
                self.pending = false;
                self.timeouts = 0;
                self.probe_wait = None;
            }
            PresentationStatus::Timeout => {
                self.timeouts += 1;
                if self.timeouts < 4 {
                    self.retry_at = Some(now + Duration::from_millis(16 << (self.timeouts - 1)));
                }
            }
            // (Elsewhere the platform says when it shows.)
            PresentationStatus::Occluded if cfg!(windows) => self.occluded_present(now),
            PresentationStatus::Occluded => self.occlude(),
        }
    }
}
#[cfg(test)]
mod probe_tests {
    use super::*;
    #[test]
    fn an_occluded_present_is_asked_about_less_often_until_it_shows() {
        let mut p = Presentation::default();
        let mut now = Instant::now();
        p.damaged();
        p.occluded_present(now);
        assert!(!p.ready(now) && !p.probe_due(now));
        let mut waits = vec![];
        for _ in 0..5 {
            let at = p.deadline().expect("a probe is scheduled");
            waits.push(at - now);
            now = at;
            assert!(p.probe_due(now));
            p.probe_again(now);
        }
        assert_eq!(waits[0], PROBE_FIRST);
        assert!(waits.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(*waits.last().unwrap(), PROBE_MOST);
        // Found visible: the retained frame presents, and the next occlusion
        // starts asking soon again.
        p.expose();
        assert!(p.ready(now) && p.deadline().is_none());
        p.completed(PresentationStatus::Presented, now);
        p.damaged();
        p.occluded_present(now);
        assert_eq!(p.deadline(), Some(now + PROBE_FIRST));
    }
    #[test]
    fn platform_occlusion_waits_for_the_platform() {
        let mut p = Presentation::default();
        p.occlude();
        assert_eq!(p.deadline(), None);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeout_retries_retained_frame_without_new_damage_then_sleeps() {
        let mut p = Presentation::default();
        let mut now = Instant::now();
        p.damaged();
        for _ in 0..4 {
            assert!(p.ready(now));
            p.completed(PresentationStatus::Timeout, now);
            assert!(!p.ready(now));
            if let Some(deadline) = p.deadline() {
                assert!(deadline > now);
                now = deadline;
            }
        }
        assert_eq!(p.deadline(), None);
        p.damaged();
        assert!(p.ready(now));
        p.completed(PresentationStatus::Occluded, now);
        p.expose();
        assert!(p.ready(now));
        p.completed(PresentationStatus::Presented, now);
        assert!(!p.ready(now));
        assert_eq!(p.deadline(), None);
    }
    #[test]
    fn occlusion_preserves_new_damage_until_visibility_returns() {
        let mut p = Presentation::default();
        let now = Instant::now();
        p.damaged();
        p.completed(PresentationStatus::Occluded, now);
        p.damaged();
        assert!(!p.ready(now));
        // (Windows asks: nothing says when it returns.)
        assert_eq!(p.deadline().is_some(), cfg!(windows));
        p.expose();
        assert!(p.ready(now));
        p.completed(PresentationStatus::Presented, now);
        assert!(!p.ready(now));
    }
}

#[cfg(test)]
mod visibility_tests {
    use super::*;
    use zgx::{compose::prelude::*, widgets::Ui};
    #[test]
    fn hidden_updates_preserve_damage_until_restoration() {
        let mut p = Presentation::default();
        let mut ui = Ui::new(200., 100.);
        let value = ui.signal(0);
        let read = value.clone();
        ui.mount(text_signal(move || read.get().to_string()));
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        for i in 1..100 {
            value.set(i);
            assert!(!p.render_allowed((200, 100), Some(false), Some(false), false));
        }
        assert!(p.render_allowed((200, 100), Some(true), Some(false), false));
        ui.prepare_frame();
        let frame = ui.scene.borrow_mut().flush();
        assert!(!frame.damage.is_empty());
        assert_eq!(value.get(), 99);
        assert!(ui.scene.borrow_mut().flush().is_idle());
    }
    #[test]
    fn invisible_surfaces_cancel_retry_deadlines_but_keep_pending_frame() {
        let now = Instant::now();
        for (size, visible, minimized, occluded) in [
            ((0, 100), None, None, false),
            ((100, 100), Some(false), None, false),
            ((100, 100), None, Some(true), false),
            ((100, 100), None, None, true),
        ] {
            let mut p = Presentation::default();
            p.damaged();
            p.completed(PresentationStatus::Timeout, now);
            assert!(p.deadline().is_some());
            assert!(!p.render_allowed(size, visible, minimized, occluded));
            assert_eq!(p.deadline(), None);
            assert!(p.render_allowed((100, 100), None, None, false));
            assert!(p.ready(now));
        }
    }
    #[test]
    fn redraw_cannot_override_platform_occlusion() {
        let mut p = Presentation::default();
        p.occlude();
        p.expose(); // application requests a redraw while still covered
        assert!(!p.render_allowed((100, 100), Some(true), None, true));
        assert!(p.render_allowed((100, 100), Some(true), None, false));
        p.completed(PresentationStatus::Occluded, Instant::now());
        assert!(!p.render_allowed((100, 100), None, None, false));
        p.expose();
        assert!(p.render_allowed((100, 100), None, None, false));
    }
}
