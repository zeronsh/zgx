//! A composition playing live as its own view, in any zgx app: no frame is
//! drawn, so this is a page's player (no GPU to draw frames, no thread to
//! draw them on). While it plays, its frame follows the app's frames at the
//! composition's rate; what its frame drives is placed exactly at each one,
//! and what moves on the clock (`ui.tween`, a timer) moves on the app's
//! clock, so a seek leaves that where it is. A render is the frame-exact
//! picture: [`crate::Player`], where frames are drawn.
use crate::script::{Composition, Hosted, Script, Track, host};
use serde_json::Value as Json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use zgx::compose::{View, component, div, switch};
use zgx::reactive::{Runtime, Signal};
use zgx::style::Styled;
use zgx_script::Value;

/// What a preview tells: a frame shown, a composition opened, the sequences
/// shown so far changed, playing stopped, or why it couldn't go on.
#[derive(Clone, Debug)]
pub enum Event {
    /// The frame it shows now.
    Frame(u64),
    /// A composition opened.
    Opened(Box<Composition>),
    /// The sequences shown so far.
    Tracks(Vec<Track>),
    /// Playing stopped (at its end, not looping, or for an error).
    Stopped,
    /// Why it couldn't go on.
    Error(String),
}

/// A script's compositions previewed live: [`Preview::open`] one, then show
/// [`Preview::view`] and play, seek or loop it. Its state is followed where
/// it's read: the frame shown, whether it plays, why it can't, what it
/// opened and the sequences shown so far.
pub struct Preview {
    /// The frame shown.
    pub frame: Signal<u64>,
    /// Whether it plays.
    pub playing: Signal<bool>,
    /// Why it couldn't go on; none while nothing is wrong.
    pub error: Signal<Option<String>>,
    /// What it opened, as its props measure it.
    pub composition: Signal<Option<Composition>>,
    /// The sequences shown so far.
    pub tracks: Signal<Vec<Track>>,
    state: Rc<State>,
}

struct State {
    runtime: Runtime,
    script: Script,
    scale: f32,
    looping: Cell<bool>,
    /// The composition's host, while one is open.
    hosted: RefCell<Option<Hosted>>,
    /// What it last opened: the id and props, for a reload.
    asked: RefCell<Option<(String, Json)>>,
    /// Counts opens: its view shows the latest's.
    opened: Signal<u64>,
    /// Where playing counts from: a frame, and when it showed (seconds into
    /// the run). None: from the frame shown, at the next frame (a seek, a
    /// start).
    anchor: Cell<Option<(u64, f64)>>,
    /// Which playing run is current: an older one stops.
    run: Cell<u64>,
    hearer: RefCell<Option<Hearer>>,
}
/// What hears a preview.
type Hearer = Rc<dyn Fn(&Event)>;

impl Preview {
    /// A preview of `script`'s compositions in `runtime`, shown `scale`
    /// times a composition's size (a point of it, `scale` of the app's),
    /// showing nothing until one is opened.
    pub fn new(runtime: &Runtime, script: Script, scale: f32) -> Self {
        Self {
            frame: runtime.signal(0),
            playing: runtime.signal(false),
            error: runtime.signal(None),
            composition: runtime.signal(None),
            tracks: runtime.signal(Vec::new()),
            state: Rc::new(State {
                runtime: runtime.clone(),
                script,
                scale: if scale > 0. { scale } else { 1. },
                looping: Cell::new(true),
                hosted: RefCell::default(),
                asked: RefCell::default(),
                opened: runtime.signal(0),
                anchor: Cell::new(None),
                run: Cell::new(0),
                hearer: RefCell::default(),
            }),
        }
    }

    /// `f` hears what it tells, in place of what heard before.
    pub fn listen(&self, f: impl Fn(&Event) + 'static) {
        *self.state.hearer.borrow_mut() = Some(Rc::new(f));
    }

    fn tell(&self, event: Event) {
        let hearer = self.state.hearer.borrow().clone();
        if let Some(hearer) = hearer {
            hearer(&event);
        }
    }

    /// Shows composition `id` given `props` over its defaults, at `frame`:
    /// its script loaded afresh. Why not, if it can't be.
    pub fn open(&self, id: &str, props: Json, frame: u64) {
        *self.state.asked.borrow_mut() = Some((id.to_owned(), props.clone()));
        let opened = self.load(id, &props);
        let state = &self.state;
        match opened {
            Ok(composition) => {
                self.error.set(None);
                self.composition.set(Some(composition.clone()));
                self.tracks.set(Vec::new());
                state.opened.set(state.opened.with_untracked(|n| n + 1));
                self.tell(Event::Opened(Box::new(composition)));
                self.seek(frame);
            }
            Err(why) => self.fail(why),
        }
    }

    /// The script loaded for `id`, and the composition it declares so.
    fn load(&self, id: &str, props: &Json) -> Result<Composition, String> {
        let state = &self.state;
        // The last let go first: its state and tasks with it.
        drop(state.hosted.borrow_mut().take());
        let hosted = state
            .runtime
            .untracked(|| host(&state.runtime, &state.script, Some(id), props, state.scale))?;
        hosted.host.reload().map_err(|error| error.to_string())?;
        let list = hosted.told.borrow().compositions.clone();
        let composition = list.iter().find(|c| c.id == id).cloned().ok_or_else(|| {
            let names: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
            format!("no composition `{id}`; there are: {}", names.join(", "))
        })?;
        *state.hosted.borrow_mut() = Some(hosted);
        Ok(composition)
    }

    fn fail(&self, why: String) {
        self.error.set(Some(why.clone()));
        if self.playing.with_untracked(|on| *on) {
            self.playing.set(false);
            self.tell(Event::Stopped);
        }
        self.tell(Event::Error(why));
    }

    /// Loads the script again (it changed), staying at the frame it shows.
    pub fn reload(&self) {
        let asked = self.state.asked.borrow().clone();
        if let Some((id, props)) = asked {
            let frame = self.frame.with_untracked(|f| *f);
            self.open(&id, props, frame);
        }
    }

    /// Shows `frame` (held to the composition's last).
    pub fn seek(&self, frame: u64) {
        self.state.anchor.set(None);
        self.show(frame);
    }

    /// Shows `frame`: its script told, and the sequences it has shown since.
    fn show(&self, frame: u64) {
        let last = self
            .composition
            .with_untracked(|c| c.as_ref().map(|c| c.duration.saturating_sub(1)));
        let Some(last) = last else {
            return;
        };
        let frame = frame.min(last);
        let (tracks, error) = {
            let hosted = self.state.hosted.borrow();
            let Some(hosted) = hosted.as_ref() else {
                return;
            };
            hosted.frame.set(Value::Num(frame as f64));
            let tracks = hosted.told.borrow().tracks.clone();
            (tracks, hosted.host.error().with_untracked(Clone::clone))
        };
        if self.frame.with_untracked(|f| *f != frame) {
            self.frame.set(frame);
        }
        self.tell(Event::Frame(frame));
        if self.tracks.with_untracked(|was| *was != tracks) {
            self.tracks.set(tracks.clone());
            self.tell(Event::Tracks(tracks));
        }
        if let Some(why) = error {
            self.fail(why);
        }
    }

    /// Plays at the composition's rate, or stops.
    pub fn play(&self, on: bool) {
        if self.playing.with_untracked(|was| *was == on) {
            return;
        }
        // Counted afresh from the frame shown (a run's seconds start at 0).
        self.state.anchor.set(None);
        self.playing.set(on);
        if !on {
            self.tell(Event::Stopped);
        }
    }

    /// Plays again from its start at its end (on to begin with), or stops
    /// there.
    pub fn looping(&self, on: bool) {
        self.state.looping.set(on);
    }

    /// The composition shown, `scale` times its size, as it plays: nothing
    /// before one opens. Its frames follow the app's while it plays; at
    /// rest it asks for none.
    pub fn view(self: &Rc<Self>) -> View {
        let me = self.clone();
        component(move |cx| {
            // A run of frames while it plays, ended as it stops.
            if let Some(frames) = cx.try_service::<zgx::frame::FrameClock>() {
                let frames = (*frames).clone();
                let tasks = cx.tasks();
                let me = me.clone();
                let playing = me.playing.clone();
                let follow = cx.runtime().effect(move || {
                    if !playing.get() {
                        return;
                    }
                    let run = me.state.run.get() + 1;
                    me.state.run.set(run);
                    let (me, frames) = (me.clone(), frames.clone());
                    tasks.spawn(async move {
                        let start = frames.next().await.time;
                        loop {
                            let state = &me.state;
                            if state.run.get() != run || !me.playing.with_untracked(|on| *on) {
                                return;
                            }
                            let now = frames.next().await.time;
                            me.step(now.saturating_duration_since(start).as_secs_f64());
                        }
                    });
                });
                cx.retain(follow);
            }
            let me = me.clone();
            let opened = me.state.opened.clone();
            switch(
                move || opened.get(),
                move |_, _| {
                    let shown = me.state.hosted.borrow().as_ref().map(|h| h.host.view());
                    let size = me
                        .composition
                        .with_untracked(|c| c.as_ref().map(|c| (c.width, c.height)));
                    match (shown, size) {
                        (Some(view), Some((width, height))) => {
                            let scale = me.state.scale;
                            div()
                                .w(width * scale)
                                .h(height * scale)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .w(width)
                                        .h(height)
                                        .bg(zgx::scene::Color(0, 0, 0, 255))
                                        .scale(scale)
                                        .transform_origin(0., 0.)
                                        .child(view),
                                )
                        }
                        _ => div(),
                    }
                },
            )
        })
    }

    /// The frame `now` reaches while it plays: on from where playing
    /// counts, round to the start at the end while looping, else stopped
    /// at the last.
    fn step(&self, now: f64) {
        let Some((fps, duration)) = self
            .composition
            .with_untracked(|c| c.as_ref().map(|c| (c.fps, c.duration.max(1))))
        else {
            return;
        };
        let state = &self.state;
        let (from, at) = state.anchor.get().unwrap_or_else(|| {
            let anchor = (self.frame.with_untracked(|f| *f), now);
            state.anchor.set(Some(anchor));
            anchor
        });
        let mut frame = from + ((now - at).max(0.) * fps) as u64;
        if frame >= duration {
            if state.looping.get() {
                frame %= duration;
                // Counted from the start again, at the time it came round.
                let round = (duration - from) as f64 / fps;
                state.anchor.set(Some((0, at + round)));
            } else {
                self.show(duration - 1);
                self.play(false);
                return;
            }
        }
        if self.frame.with_untracked(|f| *f != frame) {
            self.show(frame);
        }
    }
}
