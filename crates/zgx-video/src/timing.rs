//! How a composition's frames become a file's, in a stage's ticks: no
//! frame drawn, so a page has it too.

/// How a composition's frames become a file's.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Frames per second of the file; the composition's if `None`.
    pub fps: Option<f64>,
    /// Frames blended into each.
    pub samples: u32,
    /// How much of a frame's time they span.
    pub shutter: f64,
}
impl Default for Timing {
    fn default() -> Self {
        Self {
            fps: None,
            samples: 1,
            shutter: 0.5,
        }
    }
}
/// [`Timing`], in a stage's ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ticks {
    /// Frames per second of the file.
    pub output_fps: f64,
    /// The stage's ticks to a frame of the file.
    pub per_frame: u32,
    /// Those drawn and blended, the first of the frame on.
    pub samples: u32,
}
impl Ticks {
    /// `timing` of a composition running at `fps`.
    pub fn of(timing: Timing, fps: f64) -> Self {
        let samples = timing.samples.max(1);
        Self {
            output_fps: timing.fps.unwrap_or(fps),
            // Samples span the shutter's share of each frame's ticks.
            per_frame: match samples {
                1 => 1,
                _ => ((f64::from(samples) / timing.shutter.clamp(0.01, 1.)).round() as u32)
                    .max(samples),
            },
            samples,
        }
    }
    /// The rate its stage runs at.
    pub fn stage_fps(&self) -> f64 {
        self.output_fps * f64::from(self.per_frame)
    }
}
