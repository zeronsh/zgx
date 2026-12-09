//! macOS, on the main thread (`fn main`): a deadline wakes the loop once.
//! winit's waker was a timer repeating every 0.1µs, armed again as it fired
//! and before the loop moved it to the next deadline, so the kernel queued a
//! second wake: every timed wake of an idle window ran the loop twice. Its
//! timer now fires only when set (vendor/winit's observer.rs), so polling
//! sets it each turn: this checks both, with no window (an accessory app,
//! nothing on the screen or in the Dock).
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
        #[derive(Default)]
        struct Waking {
            /// The first deadline, once launched and settled.
            from: Option<Instant>,
            deadlines: usize,
            /// Turns since the first deadline, the deadlines' own included.
            turns: usize,
            polled: Option<(usize, Instant)>,
            causes: Vec<&'static str>,
            done: Option<Result<String, String>>,
        }
        impl ApplicationHandler for Waking {
            fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
                let Some(from) = self.from else { return };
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
                if Instant::now() < from {
                    return;
                }
                self.turns += 1;
                self.causes.push(match cause {
                    StartCause::ResumeTimeReached { .. } => {
                        self.deadlines += 1;
                        "deadline"
                    }
                    StartCause::WaitCancelled { .. } => "woken",
                    StartCause::Poll => "poll",
                    StartCause::Init => "init",
                });
            }
            fn resumed(&mut self, event_loop: &ActiveEventLoop) {
                // Launching settles first: its own wakes are not counted.
                let from = Instant::now() + Duration::from_millis(500);
                self.from = Some(from);
                event_loop.set_control_flow(ControlFlow::WaitUntil(from));
            }
            fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
                if self.done.is_some() || self.from.is_none_or(|from| Instant::now() < from) {
                    return;
                }
                if self.polled.is_some() {
                    event_loop.set_control_flow(ControlFlow::Poll);
                } else if self.deadlines < DEADLINES {
                    let next = Instant::now() + Duration::from_millis(40);
                    event_loop.set_control_flow(ControlFlow::WaitUntil(next));
                } else {
                    // One turn more than the deadlines at most: a stray
                    // wake of the system's may come, a second per deadline
                    // may not.
                    if self.turns > DEADLINES + 1 {
                        self.done = Some(Err(format!(
                            "{DEADLINES} deadlines ran {} turns: {:?}",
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
            std::thread::sleep(Duration::from_secs(20));
            eprintln!("wake_once: no end after 20 s (polling stopped?)");
            std::process::exit(1);
        });
        event_loop.run_app(&mut waking).expect("the loop runs");
        match waking.done {
            Some(Ok(polled)) => println!(
                "wake_once: {DEADLINES} deadlines in {} turns; {polled}",
                waking.turns
            ),
            Some(Err(failure)) => panic!("{failure}"),
            None => panic!("the loop ended before the deadlines ran"),
        }
    }
}
