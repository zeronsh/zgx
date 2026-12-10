//! macOS, on the main thread (`fn main`): a deadline wakes the loop once.
//! winit's waker was a timer repeating every 0.1µs, armed again as it fired
//! and before the loop moved it to the next deadline, so the kernel queued a
//! second wake: every timed wake of an idle window ran the loop twice. Its
//! timer now fires only when set (vendor/winit's observer.rs), so polling
//! sets it each turn: this checks both, with no window (an accessory app,
//! nothing on the screen or in the Dock). It measures once the system
//! leaves the loop quiet: a CI Mac woke it every ~10 ms for 10 s after
//! launch, none of it the timer's. A wake of the system's while it measures
//! (not right after a deadline) starts it again from a quiet loop: a busy
//! CI Mac woke it every ~10 ms again once quiet.
fn main() {
    #[cfg(target_os = "macos")]
    {
        use std::time::{Duration, Instant};
        use winit::{
            application::ApplicationHandler,
            event::{StartCause, WindowEvent},
            event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
            platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS},
            window::WindowId,
        };
        /// Deadlines met, each a turn of its own.
        const DEADLINES: usize = 8;
        /// Turns polled after them.
        const POLLED: usize = 200;
        /// How long the system leaves the loop alone before it measures,
        /// and how long it waits for that.
        const QUIET: Duration = Duration::from_millis(300);
        const SETTLE_AT_MOST: Duration = Duration::from_secs(15);
        const APART: Duration = Duration::from_millis(40);
        #[derive(Default)]
        struct Waking {
            /// Launched, and the system's wakes while it settles.
            launched: Option<Instant>,
            settling: usize,
            /// Measurements a wake of the system's started again.
            restarts: usize,
            /// The deadlines' start, once the loop was left quiet.
            from: Option<Instant>,
            deadlines: usize,
            /// The last deadline's (the quiet one's at first), in ms from
            /// `from`.
            deadline_at: u128,
            /// Turns since the first deadline, the deadlines' own included.
            turns: usize,
            polled: Option<(usize, Instant)>,
            /// Each turn's cause and when, in ms from `from`.
            causes: Vec<(&'static str, u128)>,
            done: Option<Result<String, String>>,
        }
        impl ApplicationHandler for Waking {
            fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
                let Some(launched) = self.launched else {
                    return;
                };
                let Some(from) = self.from else {
                    // Settling: a deadline reached is `QUIET` with no wake.
                    match cause {
                        StartCause::ResumeTimeReached { .. } => self.from = Some(Instant::now()),
                        _ if launched.elapsed() > SETTLE_AT_MOST => {
                            self.done = Some(Ok(format!(
                                "not measured: the system woke it {} times in {SETTLE_AT_MOST:?} \
                                 ({} while measuring), never {QUIET:?} apart for long",
                                self.settling, self.restarts
                            )));
                            event_loop.exit();
                        }
                        _ => self.settling += 1,
                    }
                    return;
                };
                if let Some((turns, since)) = &mut self.polled {
                    *turns += 1;
                    if *turns == POLLED {
                        let took = since.elapsed();
                        self.done = Some(if took < Duration::from_secs(2) {
                            Ok(format!("{POLLED} polled turns in {took:?}"))
                        } else {
                            Err(format!("{POLLED} polled turns took {took:?}"))
                        });
                        event_loop.exit();
                    }
                    return;
                }
                let at = from.elapsed().as_millis();
                // A wake of the system's, not right after a deadline:
                // measured again from a quiet loop. The timer's second
                // wake comes at once, after a deadline.
                if let StartCause::WaitCancelled { .. } = cause
                    && at - self.deadline_at > 2
                {
                    self.restarts += 1;
                    self.from = None;
                    self.deadline_at = 0;
                    self.deadlines = 0;
                    self.turns = 0;
                    self.causes.clear();
                    return;
                }
                self.turns += 1;
                self.causes.push((
                    match cause {
                        StartCause::ResumeTimeReached { .. } => {
                            self.deadlines += 1;
                            self.deadline_at = at;
                            "deadline"
                        }
                        StartCause::WaitCancelled { .. } => "woken",
                        StartCause::Poll => "poll",
                        StartCause::Init => "init",
                    },
                    at,
                ));
            }
            fn resumed(&mut self, _: &ActiveEventLoop) {
                self.launched = Some(Instant::now());
            }
            fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
                if self.done.is_some() || self.launched.is_none() {
                    return;
                }
                let Some(from) = self.from else {
                    // Launching settles first: its own wakes are not counted.
                    let quiet = Instant::now() + QUIET;
                    event_loop.set_control_flow(ControlFlow::WaitUntil(quiet));
                    return;
                };
                if self.polled.is_some() {
                    event_loop.set_control_flow(ControlFlow::Poll);
                } else if self.deadlines < DEADLINES {
                    // Each at its own time, not moved by a stray wake.
                    let next = from + APART * (self.deadlines as u32 + 1);
                    event_loop.set_control_flow(ControlFlow::WaitUntil(next));
                } else {
                    // One turn more than the deadlines at most: a stray
                    // wake of the system's may come, a second per deadline
                    // may not.
                    if self.turns > DEADLINES + 1 {
                        self.done = Some(Err(format!(
                            "{DEADLINES} deadlines ran {} turns (cause, ms): {:?}",
                            self.turns, self.causes
                        )));
                        event_loop.exit();
                        return;
                    }
                    self.polled = Some((0, Instant::now()));
                    event_loop.set_control_flow(ControlFlow::Poll);
                }
            }
            fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
        }
        let event_loop = EventLoop::builder()
            .with_activation_policy(ActivationPolicy::Prohibited)
            .with_default_menu(false)
            .build()
            .expect("an event loop");
        let mut waking = Waking::default();
        // Not for ever, should polling stop waking the loop.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(30));
            eprintln!("wake_once: no end after 30 s (polling stopped?)");
            std::process::exit(1);
        });
        event_loop.run_app(&mut waking).expect("the loop runs");
        match waking.done {
            Some(Ok(not_measured)) if waking.from.is_none() => {
                println!("wake_once: {not_measured}")
            }
            Some(Ok(polled)) => println!(
                "wake_once: settled past {} wakes of the system's ({} while measuring); \
                 {DEADLINES} deadlines in {} turns; {polled}",
                waking.settling, waking.restarts, waking.turns
            ),
            Some(Err(failure)) => panic!("{failure}"),
            None => panic!("the loop ended before the deadlines ran"),
        }
    }
}
