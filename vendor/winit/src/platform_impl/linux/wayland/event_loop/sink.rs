//! An event loop's sink to deliver events from the Wayland event callbacks.

use std::cell::Cell;

use crate::event::{DeviceEvent, DeviceId as RootDeviceId, Event, WindowEvent};
use crate::platform_impl::platform::DeviceId as PlatformDeviceId;
use crate::window::WindowId as RootWindowId;

use super::{DeviceId, WindowId};

/// An event loop's sink to deliver events from the Wayland event callbacks
/// to the winit's user.
#[derive(Default)]
pub struct EventSink {
    pub window_events: Vec<Event<()>>,
    /// zgx patch: when the compositor says each of `window_events`' input happened, if
    /// it did (a scroll's axis events): milliseconds, on its clock.
    times: Vec<Option<u32>>,
}

thread_local! {
    /// The time of the event being handled, while its callback runs.
    static EVENT_TIME: Cell<Option<u32>> = const { Cell::new(None) };
}

/// When the compositor says the input event being handled happened
/// (milliseconds, on its clock: libinput's is `CLOCK_MONOTONIC`), if the
/// event is one that says: a scroll's.
pub(crate) fn event_time() -> Option<u32> {
    EVENT_TIME.with(Cell::get)
}

/// Runs `handle` with `time` as the event time.
pub(crate) fn handling<R>(time: Option<u32>, handle: impl FnOnce() -> R) -> R {
    let before = EVENT_TIME.with(|cell| cell.replace(time));
    let handled = handle();
    EVENT_TIME.with(|cell| cell.set(before));
    handled
}

impl EventSink {
    pub fn new() -> Self {
        Default::default()
    }

    /// Return `true` if there're pending events.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.window_events.is_empty()
    }

    /// Add new device event to a queue.
    #[inline]
    pub fn push_device_event(&mut self, event: DeviceEvent, device_id: DeviceId) {
        self.window_events.push(Event::DeviceEvent {
            event,
            device_id: RootDeviceId(PlatformDeviceId::Wayland(device_id)),
        });
        self.times.push(None);
    }

    /// Add new window event to a queue.
    #[inline]
    pub fn push_window_event(&mut self, event: WindowEvent, window_id: WindowId) {
        self.push_timed_window_event(event, window_id, None);
    }

    /// Add new window event to a queue, with when the compositor says its
    /// input happened.
    #[inline]
    pub fn push_timed_window_event(
        &mut self,
        event: WindowEvent,
        window_id: WindowId,
        time: Option<u32>,
    ) {
        self.window_events.push(Event::WindowEvent { event, window_id: RootWindowId(window_id) });
        self.times.push(time);
    }

    #[inline]
    pub fn append(&mut self, other: &mut Self) {
        self.window_events.append(&mut other.window_events);
        self.times.append(&mut other.times);
    }

    /// The events, each with its time.
    #[inline]
    pub fn drain(&mut self) -> impl Iterator<Item = (Event<()>, Option<u32>)> + '_ {
        self.window_events.drain(..).zip(self.times.drain(..))
    }
}
