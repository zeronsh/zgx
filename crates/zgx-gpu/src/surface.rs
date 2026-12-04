//! Acquisition policy shared by the native renderer and fault-injection tests.
use crate::GpuError;

/// Result of presenting the retained target to a native window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationStatus {
    /// Presented.
    Presented,
    /// Retry on a later event-loop turn; the rendered target remains valid.
    /// Also returned when surface changes exhaust this turn's recovery budget.
    Timeout,
    /// Wait for visibility before retrying to avoid spinning a hidden window.
    Occluded,
    /// This renderer has no native surface.
    Offscreen,
}

pub(crate) enum Acquisition<T> {
    Frame(T),
    Timeout,
    Occluded,
    Lost,
    Outdated,
    /// The surface is not configured (a previous configure failed or wgpu
    /// reported `CurrentSurfaceTexture::Validation`). Reconfigure, or
    /// recreate and reconfigure, before acquiring again.
    Unconfigured,
}
pub(crate) enum Acquired<T> {
    Frame(T),
    Skipped(PresentationStatus),
}
pub(crate) trait SurfaceSource {
    type Frame;
    fn acquire(&mut self) -> Result<Acquisition<Self::Frame>, GpuError>;
    fn recreate(&mut self) -> Result<(), GpuError>;
    /// Configure the surface for presentation. Returns `Ok(true)` when the
    /// surface is ready to acquire, `Ok(false)` when configuration failed
    /// transiently (surface stays unconfigured, do not call `acquire`), or
    /// `Err` on fatal/device-lost failure.
    fn configure(&mut self) -> Result<bool, GpuError>;
}

pub(crate) fn acquire<S: SurfaceSource>(source: &mut S) -> Result<Acquired<S::Frame>, GpuError> {
    let mut recreated = false;
    let mut reconfigured_in_place = false;
    loop {
        match source.acquire()? {
            Acquisition::Frame(frame) => return Ok(Acquired::Frame(frame)),
            Acquisition::Timeout => return Ok(Acquired::Skipped(PresentationStatus::Timeout)),
            Acquisition::Occluded => return Ok(Acquired::Skipped(PresentationStatus::Occluded)),
            Acquisition::Lost => {
                if recreated {
                    break;
                }
                source.recreate()?;
                recreated = true;
                if !source.configure()? {
                    break;
                }
            }
            Acquisition::Outdated | Acquisition::Unconfigured => {
                if recreated {
                    break;
                }
                if !reconfigured_in_place && source.configure()? {
                    reconfigured_in_place = true;
                } else {
                    // Either in-place configure failed or acquisition still
                    // reported `Outdated`/`Unconfigured` after an in-place
                    // reconfigure: try one replacement surface before yielding.
                    source.recreate()?;
                    recreated = true;
                    if !source.configure()? {
                        break;
                    }
                }
            }
        }
    }
    // Another resize or surface change can race the recovery above, or surface
    // configuration may fail transiently while the native surface settles. Keep
    // the retained frame and yield to the host's bounded retry scheduler instead
    // of calling `get_current_texture` on an unconfigured surface or turning a
    // recoverable acquisition result into an application error.
    // Recreation/device-lost errors still propagate through the `?` paths above.
    Ok(Acquired::Skipped(PresentationStatus::Timeout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    struct Fake {
        outcomes: VecDeque<Result<Acquisition<u32>, GpuError>>,
        configure_outcomes: VecDeque<Result<bool, GpuError>>,
        calls: Vec<&'static str>,
        recreate_fails: bool,
    }
    impl Fake {
        fn new(outcomes: impl IntoIterator<Item = Acquisition<u32>>) -> Self {
            Self {
                outcomes: outcomes.into_iter().map(Ok).collect(),
                configure_outcomes: VecDeque::new(),
                calls: vec![],
                recreate_fails: false,
            }
        }
    }
    impl SurfaceSource for Fake {
        type Frame = u32;
        fn acquire(&mut self) -> Result<Acquisition<u32>, GpuError> {
            self.calls.push("acquire");
            self.outcomes
                .pop_front()
                .expect("unbounded acquisition retry")
        }
        fn recreate(&mut self) -> Result<(), GpuError> {
            self.calls.push("recreate");
            if self.recreate_fails {
                Err(GpuError("recreate failed".into()))
            } else {
                Ok(())
            }
        }
        fn configure(&mut self) -> Result<bool, GpuError> {
            self.calls.push("configure");
            self.configure_outcomes.pop_front().unwrap_or(Ok(true))
        }
    }
    #[test]
    fn lost_recreates_before_configuring_and_acquires_replacement() {
        let mut source = Fake::new([Acquisition::Lost, Acquisition::Frame(17)]);
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(17)));
        assert_eq!(
            source.calls,
            ["acquire", "recreate", "configure", "acquire"]
        );
    }
    #[test]
    fn outdated_preserves_surface_and_reconfigures() {
        let mut source = Fake::new([Acquisition::Outdated, Acquisition::Frame(19)]);
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(19)));
        assert_eq!(source.calls, ["acquire", "configure", "acquire"]);
    }
    #[test]
    fn skipped_frames_are_distinct_and_do_not_retry_or_configure() {
        for (outcome, expected) in [
            (Acquisition::Timeout, PresentationStatus::Timeout),
            (Acquisition::Occluded, PresentationStatus::Occluded),
        ] {
            let mut source = Fake::new([outcome]);
            assert!(
                matches!(acquire(&mut source).unwrap(), Acquired::Skipped(status) if status == expected)
            );
            assert_eq!(source.calls, ["acquire"]);
        }
    }
    #[test]
    fn recovered_surface_can_skip_then_succeed_on_a_later_call() {
        let mut source = Fake::new([
            Acquisition::Lost,
            Acquisition::Timeout,
            Acquisition::Frame(23),
        ]);
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(23)));
        assert_eq!(
            source.calls,
            ["acquire", "recreate", "configure", "acquire", "acquire"]
        );
    }
    #[test]
    fn repeated_surface_changes_yield_and_can_recover_on_a_later_turn() {
        for second in [
            Acquisition::Lost,
            Acquisition::Outdated,
            Acquisition::Unconfigured,
        ] {
            // Once a replacement surface was already created, a second surface
            // change yields `Timeout` and lets the next host turn recover.
            let mut source = Fake::new([Acquisition::Lost, second, Acquisition::Frame(29)]);
            assert!(matches!(
                acquire(&mut source).unwrap(),
                Acquired::Skipped(PresentationStatus::Timeout)
            ));
            let expected = vec!["acquire", "recreate", "configure", "acquire"];
            assert_eq!(source.calls, expected);
            assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(29)));
            assert_eq!(source.calls.len(), expected.len() + 1);
        }
        for first_unconfigured in [false, true] {
            for second in [
                Acquisition::Lost,
                Acquisition::Outdated,
                Acquisition::Unconfigured,
            ] {
                let first = if first_unconfigured {
                    Acquisition::Unconfigured
                } else {
                    Acquisition::Outdated
                };
                // An in-place reconfigure followed by another surface change
                // tries one replacement surface before yielding; if that
                // replacement also changes, yield `Timeout` and recover next turn.
                let mut source =
                    Fake::new([first, second, Acquisition::Outdated, Acquisition::Frame(29)]);
                assert!(matches!(
                    acquire(&mut source).unwrap(),
                    Acquired::Skipped(PresentationStatus::Timeout)
                ));
                let expected = vec![
                    "acquire",
                    "configure",
                    "acquire",
                    "recreate",
                    "configure",
                    "acquire",
                ];
                assert_eq!(source.calls, expected);
                assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(29)));
                assert_eq!(source.calls.len(), expected.len() + 1);
            }
        }
    }
    #[test]
    fn persistent_surface_changes_remain_bounded_on_each_host_retry() {
        let mut source = Fake::new((0..8).map(|_| Acquisition::Lost));
        for attempt in 1..=4 {
            assert!(matches!(
                acquire(&mut source).unwrap(),
                Acquired::Skipped(PresentationStatus::Timeout)
            ));
            assert_eq!(source.calls.len(), attempt * 4);
        }
        assert!(source.outcomes.is_empty());
    }
    #[test]
    fn recreation_and_acquisition_errors_propagate_without_retry() {
        let mut source = Fake::new([Acquisition::Lost]);
        source.recreate_fails = true;
        assert!(acquire(&mut source).is_err());
        assert_eq!(source.calls, ["acquire", "recreate"]);
        let mut source = Fake::new([]);
        source
            .outcomes
            .push_back(Err(GpuError("validation failed".into())));
        assert!(acquire(&mut source).is_err());
        assert_eq!(source.calls, ["acquire"]);
    }
    #[test]
    fn unconfigured_surface_reconfigures_and_acquires() {
        let mut source = Fake::new([Acquisition::Unconfigured, Acquisition::Frame(31)]);
        assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(31)));
        assert_eq!(source.calls, ["acquire", "configure", "acquire"]);
    }
    #[test]
    fn failed_configure_after_lost_skips_without_reacquiring() {
        let mut source = Fake::new([Acquisition::Lost]);
        source.configure_outcomes.push_back(Ok(false));
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert_eq!(source.calls, ["acquire", "recreate", "configure"]);
    }
    #[test]
    fn failed_configure_on_outdated_or_unconfigured_recreates_before_yielding() {
        for first in [Acquisition::Outdated, Acquisition::Unconfigured] {
            // Reconfigure fails -> recreate + reconfigure succeeds -> acquires frame.
            let mut source = Fake::new([first, Acquisition::Frame(37)]);
            source.configure_outcomes.extend([Ok(false), Ok(true)]);
            assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(37)));
            assert_eq!(
                source.calls,
                ["acquire", "configure", "recreate", "configure", "acquire"]
            );
        }
        for first in [Acquisition::Outdated, Acquisition::Unconfigured] {
            // Both configure attempts fail -> skip without calling acquire on an unconfigured surface.
            let mut source = Fake::new([first]);
            source.configure_outcomes.extend([Ok(false), Ok(false)]);
            assert!(matches!(
                acquire(&mut source).unwrap(),
                Acquired::Skipped(PresentationStatus::Timeout)
            ));
            assert_eq!(
                source.calls,
                ["acquire", "configure", "recreate", "configure"]
            );
        }
    }
    #[test]
    fn fatal_configure_error_propagates_without_retry() {
        for err in [
            GpuError::device_lost("lost"),
            GpuError("surface configuration out of memory: oom".into()),
        ] {
            let mut source = Fake::new([Acquisition::Unconfigured]);
            source.configure_outcomes.push_back(Err(err));
            assert!(acquire(&mut source).is_err());
            assert_eq!(source.calls, ["acquire", "configure"]);
        }
    }
    #[test]
    fn in_place_reconfigure_followed_by_surface_change_recreates_once_before_yielding() {
        // Acquisition reports Outdated or Unconfigured, in-place configure
        // succeeds, retry still reports Lost/Outdated/Unconfigured -> recreate
        // + configure once -> acquires replacement frame.
        for first_unconfigured in [false, true] {
            for second in [
                Acquisition::Lost,
                Acquisition::Outdated,
                Acquisition::Unconfigured,
            ] {
                let first = if first_unconfigured {
                    Acquisition::Unconfigured
                } else {
                    Acquisition::Outdated
                };
                let mut source = Fake::new([first, second, Acquisition::Frame(41)]);
                assert!(matches!(acquire(&mut source).unwrap(), Acquired::Frame(41)));
                assert_eq!(
                    source.calls,
                    [
                        "acquire",
                        "configure",
                        "acquire",
                        "recreate",
                        "configure",
                        "acquire"
                    ]
                );
            }
        }

        // If the replacement surface also reports Unconfigured, yield Timeout
        // instead of looping indefinitely.
        let mut source = Fake::new([
            Acquisition::Unconfigured,
            Acquisition::Unconfigured,
            Acquisition::Unconfigured,
        ]);
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert_eq!(
            source.calls,
            [
                "acquire",
                "configure",
                "acquire",
                "recreate",
                "configure",
                "acquire"
            ]
        );

        // If configuring the replacement fails transiently, skip without
        // acquiring from an unconfigured surface.
        let mut source = Fake::new([Acquisition::Unconfigured, Acquisition::Unconfigured]);
        source.configure_outcomes.extend([Ok(true), Ok(false)]);
        assert!(matches!(
            acquire(&mut source).unwrap(),
            Acquired::Skipped(PresentationStatus::Timeout)
        ));
        assert_eq!(
            source.calls,
            ["acquire", "configure", "acquire", "recreate", "configure"]
        );

        // Fatal configure error on the replacement propagates immediately.
        let mut source = Fake::new([Acquisition::Unconfigured, Acquisition::Unconfigured]);
        source.configure_outcomes.extend([
            Ok(true),
            Err(GpuError("surface configuration out of memory: oom".into())),
        ]);
        assert!(acquire(&mut source).is_err());
        assert_eq!(
            source.calls,
            ["acquire", "configure", "acquire", "recreate", "configure"]
        );
    }
}
