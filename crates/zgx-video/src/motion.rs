//! Time as a video's frame drives it: easings, interpolation and springs,
//! each a function of the frame alone (what `require("@video")` gives a
//! script, and a Rust composition's clock maps with).

/// An easing, from 0 to 1.
pub type Ease = fn(f64) -> f64;
/// Common easings, as `video.eases` has them.
pub mod eases {
    /// As it goes.
    pub fn linear(x: f64) -> f64 {
        x
    }
    /// Starts slowly.
    pub fn in_quad(x: f64) -> f64 {
        x * x
    }
    /// Ends slowly.
    pub fn out_quad(x: f64) -> f64 {
        1. - (1. - x) * (1. - x)
    }
    /// Starts slowly.
    pub fn in_cubic(x: f64) -> f64 {
        x * x * x
    }
    /// Ends slowly.
    pub fn out_cubic(x: f64) -> f64 {
        1. - (1. - x).powi(3)
    }
    /// Starts and ends slowly.
    pub fn in_out_cubic(x: f64) -> f64 {
        if x < 0.5 {
            4. * x * x * x
        } else {
            1. - (2. - 2. * x).powi(3) / 2.
        }
    }
    /// Ends very slowly.
    pub fn out_expo(x: f64) -> f64 {
        if x >= 1. {
            1.
        } else {
            1. - 2f64.powf(-10. * x)
        }
    }
    /// Passes its end and comes back.
    pub fn out_back(x: f64) -> f64 {
        let y = x - 1.;
        1. + 2.70158 * y * y * y + 1.70158 * y * y
    }
}

/// How [`interpolate`] goes between its points.
#[derive(Clone, Copy, Debug)]
pub struct Interpolate {
    /// Each piece's easing.
    pub ease: Ease,
    /// Hold at the ends rather than going on as the end's piece does.
    pub clamp: bool,
}
impl Default for Interpolate {
    fn default() -> Self {
        Self {
            ease: eases::linear,
            clamp: true,
        }
    }
}

/// `x` mapped from `input` (rising) to `output`, a piece at a time.
///
/// # Panics
/// Unless `input` and `output` have the same length, two or more.
pub fn interpolate(x: f64, input: &[f64], output: &[f64], options: Interpolate) -> f64 {
    assert!(
        input.len() == output.len() && input.len() >= 2,
        "interpolate takes lists of the same length, two or more"
    );
    let last = input.len() - 1;
    if options.clamp {
        if x <= input[0] {
            return output[0];
        }
        if x >= input[last] {
            return output[last];
        }
    }
    let piece = input[..last]
        .iter()
        .rposition(|at| x >= *at)
        .unwrap_or(0)
        .min(last - 1);
    let mut t = (x - input[piece]) / (input[piece + 1] - input[piece]);
    if (0. ..=1.).contains(&t) {
        t = (options.ease)(t);
    }
    output[piece] + (output[piece + 1] - output[piece]) * t
}

/// A damped spring, as a function of the frame.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    /// Where it starts.
    pub from: f64,
    /// Where it goes.
    pub to: f64,
    /// How hard it pulls.
    pub stiffness: f64,
    /// How much it slows.
    pub damping: f64,
    /// How heavy it is.
    pub mass: f64,
    /// Its speed at the start, in spans a second.
    pub velocity: f64,
    /// Frames before it starts.
    pub delay: f64,
    /// `false`: it holds at its end instead of passing it.
    pub overshoot: bool,
}
impl Default for Spring {
    fn default() -> Self {
        Self {
            from: 0.,
            to: 1.,
            stiffness: 100.,
            damping: 10.,
            mass: 1.,
            velocity: 0.,
            delay: 0.,
            overshoot: true,
        }
    }
}
/// Where `spring` is at `frame` of a `fps` video, in closed form: any frame on
/// its own, whichever came before.
pub fn spring(frame: f64, fps: f64, spring: &Spring) -> f64 {
    let t = (frame - spring.delay) / fps;
    let mut p = if t <= 0. {
        0.
    } else {
        let w = (spring.stiffness / spring.mass).sqrt();
        let z = spring.damping / (2. * (spring.stiffness * spring.mass).sqrt());
        let v = -spring.velocity;
        if z < 1. {
            let d = w * (1. - z * z).sqrt();
            let e = (-z * w * t).exp();
            1. - e * ((d * t).cos() + ((z * w - v) / d) * (d * t).sin())
        } else if z == 1. {
            1. - (-w * t).exp() * (1. + (w - v) * t)
        } else {
            let d = w * (z * z - 1.).sqrt();
            let (r1, r2) = (-z * w + d, -z * w - d);
            let a = (v - r2) / (r1 - r2);
            1. - (a * (r1 * t).exp() + (1. - a) * (r2 * t).exp())
        }
    };
    if !spring.overshoot {
        p = p.min(1.);
    }
    spring.from + (spring.to - spring.from) * p
}
